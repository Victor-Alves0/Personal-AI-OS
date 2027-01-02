//! The ways in which a PDF packs its streams, as readers.

use crate::input::bad;
use std::io::{self, BufRead, BufReader, Read};

pub type Bytes<'r> = Box<dyn Read + 'r>;

/// Adds the next bytes to `out`, or nothing at the end.
trait Step {
    fn step(&mut self, out: &mut Vec<u8>) -> io::Result<()>;
}

struct Steps<S> {
    step: S,
    out: Vec<u8>,
    at: usize,
}

impl<S: Step> Read for Steps<S> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.at == self.out.len() {
            self.out.clear();
            self.at = 0;
            self.step.step(&mut self.out)?;
        }
        let n = buf.len().min(self.out.len() - self.at);
        buf[..n].copy_from_slice(&self.out[self.at..self.at + n]);
        self.at += n;
        Ok(n)
    }
}

fn steps<'r>(step: impl Step + 'r) -> Bytes<'r> {
    Box::new(Steps { step, out: Vec::new(), at: 0 })
}

const PIECE: usize = 16 << 10;

struct Byte<'r>(BufReader<Bytes<'r>>);

impl Byte<'_> {
    fn next(&mut self) -> Option<u8> {
        let b = *self.0.fill_buf().ok()?.first()?;
        self.0.consume(1);
        Some(b)
    }
}

struct Hex<'r>(Byte<'r>);

pub fn hex(from: Bytes) -> Bytes {
    steps(Hex(Byte(BufReader::new(from))))
}

impl Step for Hex<'_> {
    fn step(&mut self, out: &mut Vec<u8>) -> io::Result<()> {
        let mut half = None;
        while out.len() < PIECE {
            let Some(b) = self.0.next().filter(|b| *b != b'>') else {
                self.0 = Byte(BufReader::new(Box::new(io::empty())));
                out.extend(half.map(|h: u32| (h * 16) as u8));
                break;
            };
            let Some(d) = (b as char).to_digit(16) else { continue };
            match half.take() {
                None => half = Some(d),
                Some(h) => out.push((h * 16 + d) as u8),
            }
        }
        Ok(())
    }
}

struct Ascii85<'r>(Byte<'r>);

pub fn ascii85(from: Bytes) -> Bytes {
    let mut from = BufReader::new(from);
    // A mark that some put at the start.
    if from.fill_buf().is_ok_and(|b| b.starts_with(b"<~")) {
        from.consume(2);
    }
    steps(Ascii85(Byte(from)))
}

impl Step for Ascii85<'_> {
    fn step(&mut self, out: &mut Vec<u8>) -> io::Result<()> {
        let (mut word, mut n) = (0u32, 0);
        while out.len() < PIECE || n > 0 {
            match self.0.next() {
                Some(b'z') if n == 0 => out.extend([0; 4]),
                Some(b @ b'!'..=b'u') => {
                    word = word.wrapping_mul(85).wrapping_add((b - b'!') as u32);
                    n += 1;
                    if n == 5 {
                        out.extend(word.to_be_bytes());
                        (word, n) = (0, 0);
                    }
                }
                None | Some(b'~') => {
                    self.0 = Byte(BufReader::new(Box::new(io::empty())));
                    if n > 1 {
                        for _ in n..5 {
                            word = word.wrapping_mul(85).wrapping_add(84);
                        }
                        out.extend(&word.to_be_bytes()[..n - 1]);
                    }
                    break;
                }
                Some(_) => {}
            }
        }
        Ok(())
    }
}

struct RunLength<'r>(Byte<'r>);

pub fn run_length(from: Bytes) -> Bytes {
    steps(RunLength(Byte(BufReader::new(from))))
}

impl Step for RunLength<'_> {
    fn step(&mut self, out: &mut Vec<u8>) -> io::Result<()> {
        while out.len() < PIECE {
            match self.0.next() {
                None | Some(128) => {
                    self.0 = Byte(BufReader::new(Box::new(io::empty())));
                    break;
                }
                Some(n @ 0..=127) => out.extend((0..=n).map_while(|_| self.0.next())),
                Some(n) => {
                    let Some(b) = self.0.next() else { break };
                    out.extend(std::iter::repeat_n(b, 257 - n as usize));
                }
            }
        }
        Ok(())
    }
}

struct Lzw<'r> {
    from: Byte<'r>,
    /// Codes grow one before they must, in nearly every file.
    early: usize,
    held: u32,
    bits: u32,
    /// For each code: the one it extends, its last byte and its length.
    table: Vec<(u16, u8, u16)>,
    last: Option<u16>,
    over: bool,
}

pub fn lzw(from: Bytes<'_>, early: bool) -> Bytes<'_> {
    let table = (0..258).map(|i| (0, i as u8, 1)).collect();
    let from = Byte(BufReader::new(from));
    steps(Lzw { from, early: early as usize, held: 0, bits: 0, table, last: None, over: false })
}

impl Lzw<'_> {
    /// Puts the bytes of a code in `out`, and gives the first one.
    fn write(&self, code: u16, out: &mut Vec<u8>) -> u8 {
        let n = self.table[code as usize].2 as usize;
        let start = out.len();
        out.resize(start + n, 0);
        let mut code = code;
        for i in (start..start + n).rev() {
            let (before, b, _) = self.table[code as usize];
            out[i] = b;
            code = before;
        }
        out[start]
    }
}

impl Step for Lzw<'_> {
    fn step(&mut self, out: &mut Vec<u8>) -> io::Result<()> {
        while out.len() < PIECE && !self.over {
            let size = match self.table.len() + self.early {
                0..512 => 9,
                512..1024 => 10,
                1024..2048 => 11,
                _ => 12,
            };
            while self.bits < size {
                let Some(b) = self.from.next() else {
                    self.over = true;
                    return Ok(());
                };
                self.held = self.held << 8 | b as u32;
                self.bits += 8;
            }
            self.bits -= size;
            let code = (self.held >> self.bits) as u16 & ((1 << size) - 1);
            match code {
                256 => {
                    self.table.truncate(258);
                    self.last = None;
                }
                257 => self.over = true,
                code => {
                    let known = (code as usize) < self.table.len();
                    let first = match self.last {
                        _ if known => self.write(code, out),
                        Some(last) if code as usize == self.table.len() => {
                            let first = self.write(last, out);
                            out.push(first);
                            first
                        }
                        _ => {
                            self.over = true;
                            return if out.is_empty() { Err(bad()) } else { Ok(()) };
                        }
                    };
                    if let Some(last) = self.last.filter(|_| self.table.len() < 4096) {
                        let length = self.table[last as usize].2 + 1;
                        self.table.push((last, first, length));
                    }
                    self.last = (self.table.len() > code as usize).then_some(code);
                }
            }
        }
        Ok(())
    }
}

/// Undoes what makes rows of numbers easier to pack.
struct Predictor<'r> {
    from: Bytes<'r>,
    png: bool,
    /// Bytes from one value to the next of the same kind.
    each: usize,
    row: Vec<u8>,
    before: Vec<u8>,
}

pub fn predictor(from: Bytes<'_>, kind: i64, colors: i64, bits: i64, columns: i64) -> Bytes<'_> {
    if kind < 2 {
        return from;
    }
    let bits = colors.clamp(1, 64) as usize * bits.clamp(1, 32) as usize;
    let row = (bits * columns.clamp(1, 1 << 20) as usize).div_ceil(8);
    let each = bits.div_ceil(8);
    steps(Predictor { from, png: kind >= 10, each, row: vec![0; row], before: vec![0; row] })
}

impl Step for Predictor<'_> {
    fn step(&mut self, out: &mut Vec<u8>) -> io::Result<()> {
        while out.len() < PIECE {
            let mut kind = [2];
            if self.png && crate::input::fill(&mut *self.from, &mut kind)? == 0 {
                break;
            }
            let n = crate::input::fill(&mut *self.from, &mut self.row)?;
            if n == 0 {
                break;
            }
            self.row[n..].fill(0);
            let (row, before, each) = (&mut self.row, &self.before, self.each);
            for i in 0..n {
                let left = if i < each { 0 } else { row[i - each] };
                let (up, corner) = (before[i], if i < each { 0 } else { before[i - each] });
                let add = match (self.png, kind[0]) {
                    (false, _) | (true, 1) => left,
                    (true, 2) => up,
                    (true, 3) => ((left as u16 + up as u16) / 2) as u8,
                    (true, 4) => {
                        let p = left as i16 + up as i16 - corner as i16;
                        let far = |x: u8| (p - x as i16).abs();
                        if far(left) <= far(up) && far(left) <= far(corner) {
                            left
                        } else if far(up) <= far(corner) {
                            up
                        } else {
                            corner
                        }
                    }
                    _ => 0,
                };
                row[i] = row[i].wrapping_add(add);
            }
            out.extend_from_slice(&row[..n]);
            std::mem::swap(&mut self.row, &mut self.before);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(mut from: Bytes) -> Vec<u8> {
        let mut out = Vec::new();
        from.read_to_end(&mut out).unwrap();
        out
    }

    #[test]
    fn known_answers() {
        assert_eq!(all(hex(Box::new(&b"48 65 6C6c 6F7>zz"[..]))), b"Hellop");
        assert_eq!(all(ascii85(Box::new(&b"87cURD]i,\"Ebo80~>"[..]))), b"Hello World!");
        assert_eq!(all(ascii85(Box::new(&b"z87cUR~>"[..]))), b"\0\0\0\0Hell");
        assert_eq!(all(run_length(Box::new(&b"\x02abc\xfed\x80zz"[..]))), b"abcddd");
        // The example of the specification.
        let packed = [0x80, 0x0b, 0x60, 0x50, 0x22, 0x0c, 0x0c, 0x85, 0x01];
        assert_eq!(all(lzw(Box::new(&packed[..]), true)), [45, 45, 45, 45, 45, 65, 45, 45, 45, 66]);
        let rows = [2, 1, 2, 3, 2, 1, 1, 1, 1, 5, 1, 1];
        assert_eq!(all(predictor(Box::new(&rows[..]), 12, 1, 8, 3)), [1, 2, 3, 2, 3, 4, 5, 6, 7]);
    }
}
