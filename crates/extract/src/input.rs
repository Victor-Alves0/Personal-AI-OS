//! Reads a file by ranges, keeps the last blocks, and counts the work done.

use crate::Source;
use std::cell::RefCell;
use std::io::{self, Read, SeekFrom};

const BLOCK: usize = 64 << 10;
const BLOCKS: usize = 24;

/// Work allowed to any file, and for each byte of it. Text stops at the limit of
/// the caller long before: this is for what gives work and no text.
const WORK: u64 = 256 << 20;
const WORK_PER_BYTE: u64 = 40;

/// Why reading stopped before the end.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Stop {
    /// The text reached the limit.
    Enough,
    NoText,
    Protected,
    Broken,
}

pub type Res<T> = Result<T, Stop>;

impl Stop {
    pub fn or_broken(self) -> Stop {
        if self == Stop::NoText { Stop::Broken } else { self }
    }
}

/// The source's own failure is kept in `Input`, so here every error means
/// that the contents are not right, or that they ask for too much work.
impl From<io::Error> for Stop {
    fn from(_: io::Error) -> Stop {
        Stop::Broken
    }
}

pub fn bad() -> io::Error {
    io::ErrorKind::InvalidData.into()
}

struct Block {
    number: u64,
    used: u64,
    data: Vec<u8>,
}

struct Inner<'a> {
    source: &'a mut dyn Source,
    at: Option<u64>,
    blocks: Vec<Block>,
    clock: u64,
    work: u64,
    failure: Option<io::Error>,
}

pub struct Input<'a> {
    inner: RefCell<Inner<'a>>,
    pub size: u64,
}

impl<'a> Input<'a> {
    pub fn new(source: &'a mut dyn Source) -> io::Result<Input<'a>> {
        let size = source.seek(SeekFrom::End(0))?;
        let work = WORK.saturating_add(size.saturating_mul(WORK_PER_BYTE));
        let inner = Inner { source, at: None, blocks: Vec::new(), clock: 0, work, failure: None };
        Ok(Input { inner: RefCell::new(inner), size })
    }

    pub fn failure(&self) -> Option<io::Error> {
        self.inner.borrow_mut().failure.take()
    }

    /// Nothing more will be read, because the source failed or the work is over.
    pub fn over(&self) -> bool {
        let inner = self.inner.borrow();
        inner.work == 0 || inner.failure.is_some()
    }

    pub fn work(&self, n: u64) -> io::Result<()> {
        self.inner.borrow_mut().work(n)
    }

    /// Reads some bytes at `pos`, none only at the end.
    pub fn read_at(&self, pos: u64, buf: &mut [u8]) -> io::Result<usize> {
        if pos >= self.size || buf.is_empty() {
            return Ok(0);
        }
        let mut inner = self.inner.borrow_mut();
        let (number, offset) = (pos / BLOCK as u64, (pos % BLOCK as u64) as usize);
        let length = (self.size - number * BLOCK as u64).min(BLOCK as u64) as usize;
        let data = inner.block(number, length)?;
        let n = buf.len().min(length - offset);
        buf[..n].copy_from_slice(&data[offset..offset + n]);
        inner.work(n as u64 + 16)?;
        Ok(n)
    }

    /// Fills `buf` unless the file ends before.
    pub fn read_full(&self, pos: u64, buf: &mut [u8]) -> io::Result<usize> {
        let mut done = 0;
        while done < buf.len() {
            match self.read_at(pos.saturating_add(done as u64), &mut buf[done..])? {
                0 => break,
                n => done += n,
            }
        }
        Ok(done)
    }

    pub fn range(&self, from: u64, to: u64) -> Range<'_, 'a> {
        Range { input: self, pos: from, end: to.min(self.size) }
    }

    /// The first place of `what` from `from` on and before `to`.
    pub fn find(&self, what: &[u8], from: u64, to: u64) -> io::Result<Option<u64>> {
        let mut buf = vec![0; BLOCK + what.len()];
        let mut pos = from;
        while pos < to {
            let want = buf.len().min((to - pos).min(usize::MAX as u64) as usize);
            let n = self.read_full(pos, &mut buf[..want])?;
            if let Some(i) = find(&buf[..n], what) {
                return Ok(Some(pos + i as u64));
            }
            if n < buf.len() {
                break;
            }
            pos += BLOCK as u64;
        }
        Ok(None)
    }
}

impl Inner<'_> {
    fn work(&mut self, n: u64) -> io::Result<()> {
        self.work = self.work.saturating_sub(n);
        if self.work == 0 { Err(bad()) } else { Ok(()) }
    }

    fn block(&mut self, number: u64, length: usize) -> io::Result<&[u8]> {
        self.clock += 1;
        if let Some(i) = self.blocks.iter().position(|b| b.number == number) {
            self.blocks[i].used = self.clock;
            return Ok(&self.blocks[i].data);
        }
        if self.failure.is_some() || self.work == 0 {
            return Err(bad());
        }
        let mut data = if self.blocks.len() < BLOCKS {
            Vec::new()
        } else {
            let oldest = (0..self.blocks.len()).min_by_key(|i| self.blocks[*i].used).unwrap_or(0);
            self.blocks.swap_remove(oldest).data
        };
        data.resize(length, 0);
        let start = number * BLOCK as u64;
        let read = (|| {
            if self.at != Some(start) {
                self.source.seek(SeekFrom::Start(start))?;
            }
            self.source.read_exact(&mut data)
        })();
        if let Err(e) = read {
            self.at = None;
            self.failure = Some(e);
            return Err(bad());
        }
        self.at = Some(start + length as u64);
        self.blocks.push(Block { number, used: self.clock, data });
        Ok(self.blocks.last().map_or(&[], |b| &b.data))
    }
}

/// A part of the file, read in order.
#[derive(Clone)]
pub struct Range<'i, 'a> {
    input: &'i Input<'a>,
    pub pos: u64,
    pub end: u64,
}

impl Read for Range<'_, '_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let left = self.end.saturating_sub(self.pos);
        let n = buf.len().min(left.min(usize::MAX as u64) as usize);
        let n = self.input.read_at(self.pos, &mut buf[..n])?;
        self.pos += n as u64;
        Ok(n)
    }
}

/// Counts what comes out of a reader as work, and may end it early.
pub struct Counted<'i, 'a, R> {
    pub input: &'i Input<'a>,
    pub from: R,
}

impl<R: Read> Read for Counted<'_, '_, R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.from.read(buf)?;
        self.input.work(n as u64)?;
        Ok(n)
    }
}

/// Reads until `buf` is full or the reader ends.
pub fn fill(from: &mut dyn Read, buf: &mut [u8]) -> io::Result<usize> {
    let mut done = 0;
    while done < buf.len() {
        match from.read(&mut buf[done..]) {
            Ok(0) => break,
            Ok(n) => done += n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            // What came before the damage is still good.
            Err(_) if done > 0 => break,
            Err(e) => return Err(e),
        }
    }
    Ok(done)
}

/// Everything a reader gives, up to `max` bytes, and up to where it breaks.
pub fn all(from: &mut dyn Read, max: usize) -> Vec<u8> {
    let mut out = Vec::new();
    let mut buf = vec![0; 32 << 10];
    while out.len() < max {
        let want = buf.len().min(max - out.len());
        match from.read(&mut buf[..want]) {
            Ok(n) if n > 0 => out.extend_from_slice(&buf[..n]),
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            _ => break,
        }
    }
    out
}

pub fn find(text: &[u8], what: &[u8]) -> Option<usize> {
    let first = *what.first()?;
    let mut from = 0;
    while let Some(i) = text.get(from..)?.iter().position(|b| *b == first) {
        if text[from + i..].starts_with(what) {
            return Some(from + i);
        }
        from += i + 1;
    }
    None
}

// Numbers at a place that may not exist: nothing, instead of a panic.
pub fn u16le(b: &[u8], i: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(i..i.checked_add(2)?)?.try_into().ok()?))
}
pub fn u32le(b: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(i..i.checked_add(4)?)?.try_into().ok()?))
}
pub fn u64le(b: &[u8], i: usize) -> Option<u64> {
    Some(u64::from_le_bytes(b.get(i..i.checked_add(8)?)?.try_into().ok()?))
}
pub fn u16be(b: &[u8], i: usize) -> Option<u16> {
    Some(u16::from_be_bytes(b.get(i..i.checked_add(2)?)?.try_into().ok()?))
}
pub fn u32be(b: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_be_bytes(b.get(i..i.checked_add(4)?)?.try_into().ok()?))
}
