//! Zip files, with zip64, data descriptors, and repair when the index is lost.

use crate::encoding;
use crate::inflate::Inflate;
use crate::input::{Counted, Input, Res, Stop, find, u16le, u32le, u64le};
use std::io::Read;

/// Documents have some thousands of parts. More are not looked at.
const MAX_ENTRIES: usize = 200_000;
const MAX_NAMES: usize = 32 << 20;

pub struct Entry {
    pub name: String,
    method: u16,
    locked: bool,
    packed: u64,
    offset: u64,
}

pub struct Zip<'i, 'a> {
    pub input: &'i Input<'a>,
    pub entries: Vec<Entry>,
}

impl<'i, 'a> Zip<'i, 'a> {
    pub fn open(input: &'i Input<'a>) -> Res<Zip<'i, 'a>> {
        let mut entries = index(input).unwrap_or_default();
        // An index that does not point at the files is as good as none.
        let good = |e: &Entry| {
            let mut b = [0; 4];
            input.read_full(e.offset, &mut b).is_ok() && b == *b"PK\x03\x04"
        };
        if !entries.first().is_some_and(good) {
            entries = scan(input)?;
        }
        if entries.is_empty() {
            return Err(Stop::Broken);
        }
        Ok(Zip { input, entries })
    }

    /// Names are compared as Windows does: some programs write them in other ways.
    pub fn find(&self, name: &str) -> Option<&Entry> {
        let name = name.trim_start_matches('/');
        self.entries.iter().find(|e| e.name == name).or_else(|| {
            self.entries.iter().find(|e| e.name.eq_ignore_ascii_case(name)).or_else(|| {
                let plain = percent(name);
                self.entries.iter().find(|e| e.name.eq_ignore_ascii_case(&plain))
            })
        })
    }

    pub fn open_entry(&self, e: &Entry) -> Res<Box<dyn Read + 'i>> {
        if e.locked {
            return Err(Stop::Protected);
        }
        let mut b = [0; 30];
        if self.input.read_full(e.offset, &mut b)? < 30 || !b.starts_with(b"PK\x03\x04") {
            return Err(Stop::Broken);
        }
        let skip = 30 + u16le(&b, 26).unwrap_or(0) as u64 + u16le(&b, 28).unwrap_or(0) as u64;
        let start = e.offset.saturating_add(skip);
        let data = self.input.range(start, start.saturating_add(e.packed));
        match e.method {
            0 => Ok(Box::new(data)),
            8 => Ok(Box::new(Counted { input: self.input, from: Inflate::new(data) })),
            _ => Err(Stop::Broken),
        }
    }

    pub fn open_name(&self, name: &str) -> Res<Box<dyn Read + 'i>> {
        self.open_entry(self.find(name).ok_or(Stop::NoText)?)
    }

    /// The names that start with `from` and are XML, in the order of their numbers.
    pub fn parts(&self, from: &str) -> Vec<&str> {
        let starts = |n: &str| n.get(..from.len()).is_some_and(|s| s.eq_ignore_ascii_case(from));
        let mut all: Vec<&str> =
            self.entries.iter().map(|e| e.name.as_str()).filter(|n| starts(n) && n.ends_with(".xml")).collect();
        all.sort_by_key(|n| (n.trim_end_matches(|c: char| !c.is_ascii_digit()).len(), *n));
        all.dedup();
        all
    }
}

/// `a%20b` is `a b`.
pub fn percent(name: &str) -> String {
    let b = name.as_bytes();
    let (mut out, mut i) = (Vec::new(), 0);
    while i < b.len() {
        let code =
            (b[i] == b'%').then(|| name.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())).flatten();
        out.push(code.unwrap_or(b[i]));
        i += if code.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn name(bytes: &[u8]) -> String {
    let name = encoding::guess(bytes).replace('\\', "/");
    name.trim_start_matches('/').to_string()
}

fn index(input: &Input) -> Option<Vec<Entry>> {
    // The end record is followed only by a comment of up to 64 KB.
    let from = input.size.saturating_sub(65_557);
    let mut tail = vec![0; (input.size - from) as usize];
    input.read_full(from, &mut tail).ok()?;
    let at = (0..tail.len().saturating_sub(21)).rev().find(|i| tail[*i..].starts_with(b"PK\x05\x06"))?;
    let end = &tail[at..];
    let mut size = u32le(end, 12)? as u64;
    let mut offset = u32le(end, 16)? as u64;
    let mut place = from + at as u64;
    if let Some(l) = at.checked_sub(20).map(|i| &tail[i..]).filter(|l| l.starts_with(b"PK\x06\x07")) {
        let big = u64le(l, 8)?;
        let mut b = [0; 56];
        input.read_full(big, &mut b).ok()?;
        if b.starts_with(b"PK\x06\x06") {
            size = u64le(&b, 40)?;
            offset = u64le(&b, 48)?;
            place = big;
        }
    }
    // Something may have been written before the whole file.
    let start = place.checked_sub(size)?;
    let moved = start.checked_sub(offset)?;
    let mut entries = Vec::new();
    let (mut pos, mut names) = (start, 0);
    let mut b = vec![0; 46 + 3 * 65_535];
    while pos < place && entries.len() < MAX_ENTRIES && names < MAX_NAMES {
        if input.read_full(pos, &mut b[..46]).ok()? < 46 || !b.starts_with(b"PK\x01\x02") {
            break;
        }
        let (n, x, c) = (u16le(&b, 28)? as usize, u16le(&b, 30)? as usize, u16le(&b, 32)? as usize);
        input.read_full(pos + 46, &mut b[46..46 + n + x]).ok()?;
        let mut e = Entry {
            name: name(&b[46..46 + n]),
            method: u16le(&b, 10)?,
            locked: u16le(&b, 8)? & 1 != 0,
            packed: u32le(&b, 20)? as u64,
            offset: u32le(&b, 42)? as u64,
        };
        let plain = u32le(&b, 24)?;
        let mut extra = &b[46 + n..46 + n + x];
        while let (Some(id), Some(length)) = (u16le(extra, 0), u16le(extra, 2)) {
            let Some(data) = extra.get(4..4 + length as usize) else { break };
            if id == 1 {
                let mut i = if plain == u32::MAX { 8 } else { 0 };
                if e.packed == u32::MAX as u64 {
                    e.packed = u64le(data, i).unwrap_or(e.packed);
                    i += 8;
                }
                if e.offset == u32::MAX as u64 {
                    e.offset = u64le(data, i).unwrap_or(e.offset);
                }
            }
            extra = &extra[4 + length as usize..];
        }
        e.offset = e.offset.saturating_add(moved);
        names += n;
        entries.push(e);
        pos += (46 + n + x + c) as u64;
    }
    Some(entries)
}

/// Looks for the header that goes before each file.
fn scan(input: &Input) -> Res<Vec<Entry>> {
    let mut entries: Vec<Entry> = Vec::new();
    let (mut pos, mut names) = (0, 0);
    while let Some(at) = input.find(b"PK\x03\x04", pos, input.size)? {
        pos = at + 4;
        let mut b = [0; 30];
        if input.read_full(at, &mut b)? < 30 {
            break;
        }
        let word = |i: usize| u16le(&b, i).unwrap_or(0);
        let (flags, method) = (word(6), word(8));
        if let Some(last) = entries.last_mut().filter(|e| e.packed == u64::MAX && e.method == 0) {
            last.packed = at - last.offset;
        }
        let mut n = vec![0; word(26) as usize];
        input.read_full(at + 30, &mut n)?;
        if n.is_empty() || find(&n, b"\0").is_some() || (method != 0 && method != 8) {
            continue;
        }
        let packed = u32le(&b, 18).unwrap_or(0) as u64;
        // The size comes after the data. Deflate knows where it ends.
        let unknown = flags & 8 != 0 || packed == u32::MAX as u64;
        if !unknown && at + 30 + packed <= input.size {
            pos = at + 30 + packed;
        }
        names += n.len();
        entries.push(Entry {
            name: name(&n),
            method,
            locked: flags & 1 != 0,
            packed: if unknown { u64::MAX } else { packed },
            offset: at,
        });
        if entries.len() >= MAX_ENTRIES || names > MAX_NAMES {
            break;
        }
    }
    Ok(entries)
}
