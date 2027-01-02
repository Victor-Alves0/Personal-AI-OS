//! Excel before 2007 (BIFF 5 to 8).

use crate::encoding::{Encoding, by_page, decode, from_utf16, western};
use crate::input::{Res, Stop, u16le, u32le, u64le};
use crate::number::Format;
use crate::ole::{Item, Ole, Stream};
use crate::out::Out;
use crate::sheet::cell;
use std::collections::HashMap;

const CONTINUE: u16 = 0x3c;
const END: u16 = 0x0a;
const START: u16 = 0x809;
const MAX_STRINGS: usize = 8_000_000;
const MAX_SHEETS: usize = 10_000;
const MAX_STYLES: usize = 100_000;
const MAX_NOTES: usize = 4 << 20;

struct Record {
    id: u16,
    from: u64,
    to: u64,
}

struct Book<'s, 'i, 'a> {
    stream: &'s Stream<'i, 'a>,
    /// Since Excel 97 the texts are Unicode.
    unicode: bool,
    encoding: Encoding,
    from_1904: bool,
    styles: Vec<Format>,
    /// Where each shared text starts, and how much is left of its record.
    strings: Vec<(u32, u16)>,
}

/// Reads through records that continue in the next one.
struct Long<'s, 'i, 'a> {
    stream: &'s Stream<'i, 'a>,
    at: u64,
    end: u64,
}

fn record(stream: &Stream, pos: u64) -> Option<Record> {
    let mut b = [0; 4];
    if stream.read_full(pos, &mut b).ok()? < 4 {
        return None;
    }
    Some(Record { id: u16le(&b, 0)?, from: pos + 4, to: pos + 4 + u16le(&b, 2)? as u64 })
}

impl Long<'_, '_, '_> {
    fn cross(&mut self) -> Option<()> {
        let next = record(self.stream, self.end).filter(|r| r.id == CONTINUE)?;
        (self.at, self.end) = (next.from, next.to);
        Some(())
    }

    fn bytes<const N: usize>(&mut self) -> Option<[u8; N]> {
        let mut b = [0; N];
        for b in &mut b {
            while self.at >= self.end {
                self.cross()?;
            }
            let mut one = [0];
            self.stream.read_full(self.at, &mut one).ok().filter(|n| *n == 1)?;
            self.at += 1;
            *b = one[0];
        }
        Some(b)
    }

    fn skip(&mut self, mut n: u64) -> Option<()> {
        loop {
            let k = n.min(self.end.saturating_sub(self.at));
            self.at += k;
            n -= k;
            if n == 0 {
                return Some(());
            }
            self.cross()?;
        }
    }

    /// Characters, which say again how they are written after each cut.
    fn chars(&mut self, mut n: usize, mut wide: bool, mut out: Option<&mut String>) -> Option<()> {
        while n > 0 {
            if self.at >= self.end {
                self.cross()?;
                wide = self.bytes::<1>()?[0] & 1 != 0;
            }
            let each = 1 + wide as usize;
            let k = n.min((self.end - self.at) as usize / each);
            if k == 0 {
                self.at = self.end;
                continue;
            }
            if let Some(out) = &mut out {
                let b = self.stream.bytes(self.at, k * each).ok()?;
                out.push_str(&if wide { from_utf16(&b) } else { b.iter().map(|b| *b as char).collect() });
            }
            self.at += (k * each) as u64;
            n -= k;
        }
        Some(())
    }

    /// A text with its length, its flags, and what may come with it.
    fn string(&mut self, out: Option<&mut String>) -> Option<()> {
        let n = u16::from_le_bytes(self.bytes()?);
        let flags = self.bytes::<1>()?[0];
        let runs = if flags & 8 != 0 { u16::from_le_bytes(self.bytes()?) as u64 * 4 } else { 0 };
        let more = if flags & 4 != 0 { u32::from_le_bytes(self.bytes()?) as u64 } else { 0 };
        self.chars(n as usize, flags & 1 != 0, out)?;
        self.skip(runs + more)
    }
}

pub fn text(ole: &Ole, item: &Item, out: &mut Out) -> Res<()> {
    let stream = ole.open_item(item);
    let first = record(&stream, 0).ok_or(Stop::Broken)?;
    if first.id & 0xff != 9 {
        return Err(Stop::Broken);
    }
    let b = stream.bytes(first.from, 2)?;
    let mut book = Book {
        stream: &stream,
        unicode: u16le(&b, 0) == Some(0x600),
        encoding: western(),
        from_1904: false,
        styles: Vec::new(),
        strings: Vec::new(),
    };
    let sheets = book.globals(first.to)?;
    let mut worst = if sheets.is_empty() { Err(Stop::Broken) } else { Ok(()) };
    for (name, pos) in sheets {
        out.gap();
        out.text(&name)?;
        out.line();
        match book.sheet(pos, out) {
            Err(Stop::Enough) => return Err(Stop::Enough),
            Err(e) => worst = Err(e),
            Ok(()) => {}
        }
    }
    worst
}

impl Book<'_, '_, '_> {
    /// The data of a record. It is never over 64 KB.
    fn data(&self, r: &Record) -> Res<Vec<u8>> {
        let end = r.to.min(self.stream.size);
        Ok(self.stream.bytes(r.from, end.saturating_sub(r.from) as usize)?)
    }

    /// A text whose length takes `size` bytes.
    fn string(&self, b: &[u8], size: usize) -> String {
        let n = if size == 1 { b.first().map(|n| *n as usize) } else { u16le(b, 0).map(|n| n as usize) };
        let (n, rest) = (n.unwrap_or(0), b.get(size..).unwrap_or(b""));
        if !self.unicode {
            return decode(&rest[..n.min(rest.len())], self.encoding);
        }
        let (flags, rest) = (rest.first().unwrap_or(&0), rest.get(1..).unwrap_or(b""));
        let skip = if flags & 8 != 0 { 2 } else { 0 } + if flags & 4 != 0 { 4 } else { 0 };
        let rest = rest.get(skip..).unwrap_or(b"");
        if flags & 1 != 0 {
            from_utf16(&rest[..(n * 2).min(rest.len())])
        } else {
            rest.iter().take(n).map(|b| *b as char).collect()
        }
    }

    /// Reads what is common to all sheets, and gives their names and places.
    fn globals(&mut self, mut pos: u64) -> Res<Vec<(String, u64)>> {
        let (mut sheets, mut formats, mut styles) = (Vec::new(), HashMap::new(), Vec::new());
        while let Some(r) = record(self.stream, pos) {
            pos = r.to;
            match r.id {
                0x2f => return Err(Stop::Protected),
                0x42 => {
                    let page = u16le(&self.data(&r)?, 0).unwrap_or(0) as u32;
                    self.encoding = by_page(page).unwrap_or(self.encoding);
                }
                0x22 => self.from_1904 = self.data(&r)?.first() == Some(&1),
                0x41e if formats.len() < MAX_STYLES => {
                    let b = self.data(&r)?;
                    let code = self.string(b.get(2..).unwrap_or(b""), if self.unicode { 2 } else { 1 });
                    formats.insert(u16le(&b, 0).unwrap_or(0), code);
                }
                0xe0 if styles.len() < MAX_STYLES => styles.push(u16le(&self.data(&r)?, 2).unwrap_or(0)),
                0x85 if sheets.len() < MAX_SHEETS => {
                    let b = self.data(&r)?;
                    let name = self.string(b.get(6..).unwrap_or(b""), 1);
                    sheets.push((name, u32le(&b, 0).unwrap_or(0) as u64));
                }
                0xfc => self.index(&r),
                END => break,
                _ => {}
            }
        }
        let style = |id: &u16| formats.get(id).map_or_else(|| Format::built_in(*id as u32), |c| Format::new(c));
        self.styles = styles.iter().map(style).collect();
        Ok(sheets)
    }

    fn index(&mut self, r: &Record) {
        let mut long = Long { stream: self.stream, at: r.from, end: r.to };
        let Some(b) = long.bytes::<8>() else { return };
        let count = u32le(&b, 4).unwrap_or(0) as usize;
        for _ in 0..count.min(MAX_STRINGS) {
            if long.at >= long.end && long.cross().is_none() {
                break;
            }
            let Ok(at) = u32::try_from(long.at) else { break };
            self.strings.push((at, (long.end - long.at) as u16));
            if long.string(None).is_none() {
                break;
            }
        }
    }

    fn shared(&self, i: u32) -> Option<String> {
        let (at, left) = *self.strings.get(i as usize)?;
        let mut long = Long { stream: self.stream, at: at as u64, end: at as u64 + left as u64 };
        let mut s = String::new();
        // What is there before a cut is still text.
        long.string(Some(&mut s));
        Some(s)
    }

    fn sheet(&self, start: u64, out: &mut Out) -> Res<()> {
        let first = record(self.stream, start).filter(|r| r.id & 0xff == 9).ok_or(Stop::Broken)?;
        let (mut pos, mut depth) = (first.to, 1);
        let mut notes = String::new();
        let mut place = (0u16, 0u16);
        // Whether the text of a formula comes in the next record.
        let mut waits = false;
        while let Some(r) = record(self.stream, pos) {
            pos = r.to;
            match r.id {
                // A chart inside the sheet.
                START => depth += 1,
                END => {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                0xfd | 0x204 | 0xd6 | 0x203 | 0x27e | 0xbd | 0x205 | 0x06 if depth == 1 => {
                    let b = self.data(&r)?;
                    let word = |i| u16le(&b, i).unwrap_or(0);
                    let (row, column, style) = (word(0), word(2), word(4));
                    if row != place.0 {
                        out.line();
                        place = (row, 0);
                    }
                    if column > place.1 {
                        out.skip_cells((column - place.1) as usize);
                        place.1 = column;
                    }
                    let float = |i| f64::from_bits(u64le(&b, i).unwrap_or(0));
                    waits = false;
                    let text = match r.id {
                        0xfd => u32le(&b, 6).and_then(|i| self.shared(i)).unwrap_or_default(),
                        0x204 | 0xd6 => self.string(b.get(6..).unwrap_or(b""), 2),
                        0x203 => self.number(style, float(6)),
                        0x27e => self.number(style, packed(u32le(&b, 6).unwrap_or(0))),
                        0x205 => logic(b.get(6) == Some(&1), b.get(7) == Some(&1), word(6) as u8),
                        0xbd => {
                            let mut i = 4;
                            while i + 6 <= b.len().saturating_sub(2) {
                                let n = packed(u32le(&b, i + 2).unwrap_or(0));
                                cell(&self.number(word(i), n), out)?;
                                out.tab();
                                place.1 = place.1.saturating_add(1);
                                i += 6;
                            }
                            continue;
                        }
                        _ if word(12) == 0xffff => match b.get(6) {
                            Some(0) => {
                                waits = true;
                                continue;
                            }
                            Some(1) => logic(b.get(8) != Some(&0), false, 0),
                            Some(2) => logic(false, true, b.get(8).copied().unwrap_or(0)),
                            _ => String::new(),
                        },
                        _ => self.number(style, float(6)),
                    };
                    cell(&text, out)?;
                    out.tab();
                    place.1 = place.1.saturating_add(1);
                }
                0x207 if waits => {
                    waits = false;
                    let mut text = String::new();
                    if self.unicode {
                        Long { stream: self.stream, at: r.from, end: r.to }.string(Some(&mut text));
                    } else {
                        text = self.string(&self.data(&r)?, 2);
                    }
                    cell(&text, out)?;
                    out.tab();
                    place.1 = place.1.saturating_add(1);
                }
                // The text of a comment or a box comes in the record after.
                0x1b6 if self.unicode && notes.len() < MAX_NOTES => {
                    let n = u16le(&self.data(&r)?, 10).unwrap_or(0) as usize;
                    if let (true, Some(next)) = (n > 0, record(self.stream, pos).filter(|r| r.id == CONTINUE)) {
                        let mut long = Long { stream: self.stream, at: next.from, end: next.to };
                        let wide = long.bytes::<1>().is_some_and(|b| b[0] & 1 != 0);
                        long.chars(n, wide, Some(&mut notes));
                        notes.push('\n');
                    }
                }
                0x1c if !self.unicode && notes.len() < MAX_NOTES => {
                    let b = self.data(&r)?;
                    let text = b.get(6..).unwrap_or(b"");
                    let n = u16le(&b, 4).unwrap_or(0) as usize;
                    notes.push_str(&decode(&text[..n.min(text.len())], self.encoding));
                    notes.push('\n');
                }
                _ => {}
            }
        }
        out.gap();
        out.text(&notes)
    }

    fn number(&self, style: u16, n: f64) -> String {
        match self.styles.get(style as usize) {
            Some(f) => f.show(n, self.from_1904),
            None => crate::number::plain(n),
        }
    }
}

/// A number in 30 bits: a whole one, or the top of a float, perhaps in cents.
fn packed(n: u32) -> f64 {
    let v = if n & 2 != 0 { (n as i32 >> 2) as f64 } else { f64::from_bits(((n & !3) as u64) << 32) };
    if n & 1 != 0 { v / 100.0 } else { v }
}

fn logic(value: bool, is_error: bool, code: u8) -> String {
    match (is_error, code) {
        (false, _) if value => "TRUE",
        (false, _) => "FALSE",
        (_, 0) => "#NULL!",
        (_, 7) => "#DIV/0!",
        (_, 0x0f) => "#VALUE!",
        (_, 0x17) => "#REF!",
        (_, 0x1d) => "#NAME?",
        (_, 0x24) => "#NUM!",
        _ => "#N/A",
    }
    .into()
}
