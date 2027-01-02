//! Deflate (RFC 1951) and its zlib wrapper, as a reader.

use crate::input::bad;
use std::io::{self, Read};

const WINDOW: usize = 32 << 10;
const BUFFER: usize = WINDOW * 4;
const FAST: u32 = 10;

/// A canonical Huffman code. Short codes are found in one step.
struct Codes {
    fast: Vec<u16>,
    /// For longer ones: how many there are of each length, and the symbols in order.
    count: [u16; 16],
    symbols: Vec<u16>,
}

impl Codes {
    fn new(lengths: &[u8]) -> io::Result<Codes> {
        let mut count = [0u16; 16];
        lengths.iter().for_each(|l| count[*l as usize & 15] += 1);
        count[0] = 0;
        let mut left = 1i32;
        for n in &count[1..] {
            left = left * 2 - *n as i32;
            if left < 0 {
                return Err(bad());
            }
        }
        let (mut offsets, mut next) = ([0u16; 16], [0u32; 16]);
        for i in 1..16 {
            offsets[i] = offsets[i - 1] + count[i - 1];
            next[i] = (next[i - 1] + count[i - 1] as u32) << 1;
        }
        let mut symbols = vec![0; lengths.len()];
        let mut fast = vec![0; 1 << FAST];
        for (symbol, l) in lengths.iter().enumerate().filter(|(_, l)| **l > 0) {
            let length = *l as usize & 15;
            symbols[offsets[length] as usize] = symbol as u16;
            offsets[length] += 1;
            let code = next[length];
            next[length] += 1;
            if *l as u32 <= FAST {
                let mut i = (code.reverse_bits() >> (32 - *l as u32)) as usize;
                while i < 1 << FAST {
                    fast[i] = (symbol as u16) << 4 | *l as u16;
                    i += 1 << l;
                }
            }
        }
        Ok(Codes { fast, count, symbols })
    }
}

enum State {
    Header,
    Stored(usize),
    Coded,
    End,
}

pub struct Inflate<R> {
    from: R,
    input: Vec<u8>,
    at: usize,
    waiting: u64,
    held: u32,
    /// Zeros given after the end of the input.
    missing: u32,
    state: State,
    last: bool,
    codes: Option<(Codes, Codes)>,
    out: Vec<u8>,
    given: usize,
    failed: bool,
}

const LENGTHS: [(u16, u8); 29] = [
    (3, 0),
    (4, 0),
    (5, 0),
    (6, 0),
    (7, 0),
    (8, 0),
    (9, 0),
    (10, 0),
    (11, 1),
    (13, 1),
    (15, 1),
    (17, 1),
    (19, 2),
    (23, 2),
    (27, 2),
    (31, 2),
    (35, 3),
    (43, 3),
    (51, 3),
    (59, 3),
    (67, 4),
    (83, 4),
    (99, 4),
    (115, 4),
    (131, 5),
    (163, 5),
    (195, 5),
    (227, 5),
    (258, 0),
];

impl<R: Read> Inflate<R> {
    pub fn new(from: R) -> Inflate<R> {
        Inflate {
            from,
            input: Vec::new(),
            at: 0,
            waiting: 0,
            held: 0,
            missing: 0,
            state: State::Header,
            last: false,
            codes: None,
            out: Vec::with_capacity(BUFFER),
            given: 0,
            failed: false,
        }
    }

    /// With the two bytes of zlib first. Some writers forget them.
    pub fn zlib(from: R) -> Inflate<R> {
        let mut i = Inflate::new(from);
        if i.need(16).is_ok() {
            let (a, b) = (i.waiting as u8, (i.waiting >> 8) as u8);
            if a & 15 == 8 && (u16::from(a) << 8 | u16::from(b)) % 31 == 0 {
                i.bits(16);
            }
        }
        i
    }

    #[inline]
    fn need(&mut self, n: u32) -> io::Result<()> {
        if self.held >= n {
            return Ok(());
        }
        if let Some(b) = self.input.get(self.at..self.at + 8) {
            // Eight bytes at once: the ones that do not fit are read again later.
            let word = u64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]);
            self.waiting |= word << self.held;
            let bytes = (63 - self.held) / 8;
            self.at += bytes as usize;
            self.held += bytes * 8;
            self.waiting &= u64::MAX >> (64 - self.held);
            return Ok(());
        }
        self.need_slowly(n)
    }

    fn need_slowly(&mut self, n: u32) -> io::Result<()> {
        while self.held < n {
            if self.at == self.input.len() && self.missing == 0 {
                self.input.resize(WINDOW, 0);
                let n = crate::input::fill(&mut self.from, &mut self.input).unwrap_or(0);
                self.input.truncate(n);
                self.at = 0;
            }
            let b = match self.input.get(self.at) {
                Some(b) => {
                    self.at += 1;
                    *b
                }
                None => {
                    self.missing += 8;
                    0
                }
            };
            self.waiting |= (b as u64) << self.held;
            self.held += 8;
        }
        // The input ended before, by more than what was only looked at.
        if self.missing > self.held { Err(bad()) } else { Ok(()) }
    }

    #[inline]
    fn bits(&mut self, n: u32) -> u32 {
        let v = self.waiting & ((1 << n) - 1);
        self.waiting >>= n;
        self.held -= n;
        v as u32
    }

    fn get(&mut self, n: u32) -> io::Result<u32> {
        self.need(n)?;
        Ok(self.bits(n))
    }

    fn header(&mut self) -> io::Result<()> {
        if self.last {
            self.state = State::End;
            return Ok(());
        }
        self.last = self.get(1)? == 1;
        match self.get(2)? {
            0 => {
                self.bits(self.held % 8);
                let n = self.get(16)?;
                let check = self.get(16)?;
                if n != !check & 0xffff {
                    return Err(bad());
                }
                self.state = State::Stored(n as usize);
            }
            1 => {
                let mut l = [8; 288];
                l[144..256].fill(9);
                l[256..280].fill(7);
                self.codes = Some((Codes::new(&l)?, Codes::new(&[5; 30])?));
                self.state = State::Coded;
            }
            2 => {
                let (literals, distances) = (self.get(5)? as usize + 257, self.get(5)? as usize + 1);
                let n = self.get(4)? as usize + 4;
                let mut l = [0; 19];
                for i in &[16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15][..n] {
                    l[*i] = self.get(3)? as u8;
                }
                let codes = Codes::new(&l)?;
                let mut l = Vec::with_capacity(320);
                while l.len() < literals + distances {
                    self.need(15 + 7)?;
                    let (value, times) = match symbol(&mut self.waiting, &mut self.held, &codes)? {
                        16 => (*l.last().ok_or_else(bad)?, self.bits(2) + 3),
                        17 => (0, self.bits(3) + 3),
                        18 => (0, self.bits(7) + 11),
                        n => (n as u8, 1),
                    };
                    l.extend(std::iter::repeat_n(value, times as usize));
                }
                if l.len() > literals + distances {
                    return Err(bad());
                }
                self.codes = Some((Codes::new(&l[..literals])?, Codes::new(&l[literals..])?));
                self.state = State::Coded;
            }
            _ => return Err(bad()),
        }
        Ok(())
    }

    /// Decodes until the buffer is nearly full.
    fn run(&mut self) -> io::Result<()> {
        if self.out.len() > BUFFER - WINDOW {
            self.out.drain(..self.out.len() - WINDOW);
        }
        self.given = self.out.len();
        while self.out.len() < BUFFER - 258 {
            match self.state {
                State::End => break,
                State::Header => self.header()?,
                State::Stored(0) => self.state = State::Header,
                State::Stored(n) => {
                    if self.held >= 8 {
                        let b = self.get(8)? as u8;
                        self.out.push(b);
                        self.state = State::Stored(n - 1);
                    } else if self.at < self.input.len() {
                        let k = n.min(self.input.len() - self.at).min(BUFFER - self.out.len());
                        self.out.extend_from_slice(&self.input[self.at..self.at + k]);
                        self.at += k;
                        self.state = State::Stored(n - k);
                    } else {
                        let b = self.get(8)? as u8;
                        self.out.push(b);
                        self.state = State::Stored(n - 1);
                    }
                }
                State::Coded => {
                    let Some(codes) = self.codes.take() else { return Err(bad()) };
                    let result = self.coded(&codes);
                    self.codes = Some(codes);
                    result?;
                }
            }
        }
        Ok(())
    }

    fn coded(&mut self, (literals, distances): &(Codes, Codes)) -> io::Result<()> {
        while self.out.len() < BUFFER - 258 {
            self.need(48)?;
            let s = symbol(&mut self.waiting, &mut self.held, literals)?;
            if s < 256 {
                self.out.push(s as u8);
                continue;
            }
            if s == 256 {
                self.state = State::Header;
                break;
            }
            let (length, extra) = *LENGTHS.get(s as usize - 257).ok_or_else(bad)?;
            let length = length as usize + self.bits(extra as u32) as usize;
            let s = symbol(&mut self.waiting, &mut self.held, distances)? as u32;
            if s > 29 {
                return Err(bad());
            }
            let extra = (s / 2).saturating_sub(1);
            let distance = if s < 2 { s + 1 } else { ((2 + s % 2) << extra) + 1 } as usize;
            let distance = distance + self.bits(extra) as usize;
            let start = self.out.len().checked_sub(distance).ok_or_else(bad)?;
            if distance >= length {
                self.out.extend_from_within(start..start + length);
            } else {
                for i in start..start + length {
                    self.out.push(self.out[i]);
                }
            }
        }
        Ok(())
    }
}

#[inline]
fn symbol(bits: &mut u64, held: &mut u32, codes: &Codes) -> io::Result<u16> {
    let fast = codes.fast[*bits as usize & ((1 << FAST) - 1)];
    if fast != 0 {
        let n = fast as u32 & 15;
        *bits >>= n;
        *held -= n;
        return Ok(fast >> 4);
    }
    let (mut code, mut first, mut index) = (0i32, 0i32, 0i32);
    for length in 1..16 {
        code |= (*bits >> (length - 1)) as i32 & 1;
        let count = codes.count[length as usize] as i32;
        if code - count < first {
            *bits >>= length;
            *held = held.checked_sub(length).ok_or_else(bad)?;
            return codes.symbols.get((index + code - first) as usize).copied().ok_or_else(bad);
        }
        index += count;
        first = (first + count) << 1;
        code <<= 1;
    }
    Err(bad())
}

impl<R: Read> Read for Inflate<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.given == self.out.len() && !matches!(self.state, State::End) {
            if self.failed {
                return Err(bad());
            }
            // What came out before the damage goes first.
            self.failed = self.run().is_err();
            if self.failed && self.given == self.out.len() {
                return Err(bad());
            }
        }
        let n = buf.len().min(self.out.len() - self.given);
        buf[..n].copy_from_slice(&self.out[self.given..self.given + n]);
        self.given += n;
        Ok(n)
    }
}
