//! The container of the old Office files: a small file system in a file.

use crate::input::{Input, Res, Stop, bad, u16le, u32le, u64le};
use std::cell::Cell;
use std::io;

const MAX_ITEMS: usize = 100_000;
const LAST: u32 = 0xffff_fffa;

pub struct Item {
    pub name: String,
    start: u32,
    size: u64,
}

pub struct Ole<'i, 'a> {
    input: &'i Input<'a>,
    /// Bits of the size of a sector.
    sector: u32,
    /// Sectors with the table of what comes after each sector.
    table: Vec<u32>,
    small_table: Vec<(u64, u64)>,
    small: Vec<(u64, u64)>,
    small_limit: u64,
    items: Vec<Item>,
    /// A chain was cut, so what is missing may be the damage.
    pub damaged: Cell<bool>,
}

/// A stream in the file, as the places where its parts are.
pub struct Stream<'i, 'a> {
    input: &'i Input<'a>,
    /// Where each part starts in the stream and in the file.
    parts: Vec<(u64, u64)>,
    pub size: u64,
    /// The last part used: most reads go on from there.
    last: Cell<usize>,
}

impl<'i, 'a> Ole<'i, 'a> {
    pub fn open(input: &'i Input<'a>) -> Res<Ole<'i, 'a>> {
        let mut h = [0; 512];
        if input.read_full(0, &mut h)? < 512 {
            return Err(Stop::Broken);
        }
        let word = |i| u32le(&h, i).unwrap_or(0);
        let sector = u16le(&h, 30).unwrap_or(0) as u32;
        if !matches!(sector, 9 | 12) {
            return Err(Stop::Broken);
        }
        let mut ole = Ole {
            input,
            sector,
            table: Vec::new(),
            small_table: Vec::new(),
            small: Vec::new(),
            small_limit: word(56).min(1 << 20) as u64,
            items: Vec::new(),
            damaged: Cell::new(false),
        };
        let most = (input.size >> (sector * 2 - 2)) as usize + 2;
        ole.table = (0..109).map(|i| word(76 + i * 4)).filter(|s| *s < LAST).collect();
        let (mut next, size) = (word(68), 1usize << sector);
        let mut b = vec![0; size];
        while next < LAST && ole.table.len() < most {
            input.read_full(ole.at(next), &mut b)?;
            let all = (0..size / 4 - 1).filter_map(|i| u32le(&b, i * 4)).filter(|s| *s < LAST);
            let before = ole.table.len();
            ole.table.extend(all);
            if ole.table.len() == before {
                break;
            }
            next = u32le(&b, size - 4).unwrap_or(LAST);
        }
        let folder = ole.chain(word(48), u64::MAX);
        let folder = Stream { input, size: folder.1, parts: folder.0, last: Cell::new(0) };
        let mut root = (LAST, 0);
        for i in 0..(folder.size / 128).min(MAX_ITEMS as u64) {
            let mut e = [0; 128];
            if folder.read_full(i * 128, &mut e)? < 128 {
                break;
            }
            let length = (u16le(&e, 64).unwrap_or(0) as usize).clamp(2, 64) - 2;
            let start = u32le(&e, 116).unwrap_or(LAST);
            let size = if sector == 9 { u32le(&e, 120).unwrap_or(0) as u64 } else { u64le(&e, 120).unwrap_or(0) };
            match e[66] {
                5 if root.0 == LAST => root = (start, size),
                2 => ole.items.push(Item { name: crate::encoding::from_utf16(&e[..length]), start, size }),
                _ => {}
            }
        }
        ole.small = ole.chain(root.0, root.1).0;
        ole.small_table = ole.chain(word(60), u64::MAX).0;
        if ole.items.is_empty() {
            return Err(Stop::Broken);
        }
        Ok(ole)
    }

    pub fn find(&self, name: &str) -> Option<&Item> {
        self.items.iter().find(|i| i.name.eq_ignore_ascii_case(name))
    }

    fn at(&self, sector: u32) -> u64 {
        (sector as u64 + 1) << self.sector
    }

    fn after(&self, sector: u32) -> Option<u32> {
        let each = 1u32 << (self.sector - 2);
        let table = *self.table.get((sector / each) as usize)?;
        let mut b = [0; 4];
        let n = self.input.read_full(self.at(table) + (sector % each) as u64 * 4, &mut b).ok()?;
        (n == 4).then(|| u32::from_le_bytes(b))
    }

    /// The parts of a chain of sectors, joined when they are neighbours, and their size.
    fn chain(&self, start: u32, size: u64) -> (Vec<(u64, u64)>, u64) {
        let (mut parts, mut done, mut next): (Vec<(u64, u64)>, u64, u32) = (Vec::new(), 0, start);
        let (each, mut end) = (1u64 << self.sector, u64::MAX);
        // A chain longer than the file goes in circles.
        while next < LAST && done < size && done <= self.input.size {
            let at = self.at(next);
            if at >= self.input.size {
                self.damaged.set(true);
                break;
            }
            if at != end {
                parts.push((done, at));
            }
            end = at + each;
            done += each;
            match self.after(next) {
                Some(n) => next = n,
                None => {
                    self.damaged.set(true);
                    break;
                }
            }
        }
        (parts, done.min(size))
    }

    pub fn open_item(&self, item: &Item) -> Stream<'i, 'a> {
        let (mut parts, mut done): (Vec<(u64, u64)>, u64) = (Vec::new(), 0);
        if item.size >= self.small_limit {
            let (parts, size) = self.chain(item.start, item.size);
            return Stream { input: self.input, parts, size, last: Cell::new(0) };
        }
        let table = self.stream(&self.small_table);
        let small = self.stream(&self.small);
        let mut next = item.start;
        while next < LAST && done < item.size {
            let Some(at) = small.place(next as u64 * 64) else { break };
            parts.push((done, at.0));
            done += 64;
            let mut b = [0; 4];
            if table.read_full(next as u64 * 4, &mut b).unwrap_or(0) < 4 {
                break;
            }
            next = u32::from_le_bytes(b);
        }
        Stream { input: self.input, parts, size: done.min(item.size), last: Cell::new(0) }
    }

    fn stream(&self, parts: &[(u64, u64)]) -> Stream<'i, 'a> {
        Stream { input: self.input, parts: parts.to_vec(), size: u64::MAX, last: Cell::new(0) }
    }
}

impl Stream<'_, '_> {
    /// Where a byte of the stream is in the file, and how many come after it there.
    fn place(&self, pos: u64) -> Option<(u64, u64)> {
        if pos >= self.size {
            return None;
        }
        let mut last = self.last.get();
        let holds =
            |i: usize| self.parts.get(i).is_some_and(|p| p.0 <= pos) && self.parts.get(i + 1).is_none_or(|p| pos < p.0);
        if !holds(last) {
            last =
                if holds(last + 1) { last + 1 } else { self.parts.partition_point(|p| p.0 <= pos).checked_sub(1)? };
            self.last.set(last);
        }
        let part = self.parts.get(last)?;
        let end = self.parts.get(last + 1).map_or(self.size, |p| p.0).min(self.size);
        Some((part.1.checked_add(pos - part.0)?, end - pos))
    }

    pub fn read_full(&self, pos: u64, buf: &mut [u8]) -> io::Result<usize> {
        let mut done = 0;
        while done < buf.len() {
            let Some((at, left)) = pos.checked_add(done as u64).and_then(|p| self.place(p)) else { break };
            let n = (buf.len() - done).min(left.min(usize::MAX as u64) as usize);
            let n = self.input.read_at(at, &mut buf[done..done + n])?;
            if n == 0 {
                break;
            }
            done += n;
        }
        Ok(done)
    }

    /// Exactly `n` bytes, or an error.
    pub fn bytes(&self, pos: u64, n: usize) -> io::Result<Vec<u8>> {
        // The size was written by who made the file, so memory comes as bytes do.
        if n as u64 > self.size.saturating_sub(pos) {
            return Err(bad());
        }
        let mut b = vec![0; n];
        if self.read_full(pos, &mut b)? < n { Err(bad()) } else { Ok(b) }
    }
}
