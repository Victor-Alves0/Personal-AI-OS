//! Word before 2007: the text is in pieces, which a table puts in order.

use crate::encoding::{Encoding, by_page, decode, detect, from_utf16, western};
use crate::input::{Res, Stop, u16le, u32le};
use crate::ole::{Item, Ole, Stream};
use crate::out::Out;

/// The table of pieces has 12 bytes for each, and only edited files have many.
const MAX_TABLE: usize = 32 << 20;
const MAX_ROWS: usize = 4_000_000;
const PIECE: u64 = 32 << 10;

struct Piece {
    /// Characters, and where they are in the file.
    count: u64,
    at: u64,
    wide: bool,
}

pub fn text(ole: &Ole, item: &Item, out: &mut Out) -> Res<()> {
    let main = ole.open_item(item);
    let head = main.bytes(0, 0x60)?;
    let word = |i| u16le(&head, i).unwrap_or(0);
    let (version, flags) = (word(2), word(10));
    if !matches!(word(0), 0xa5ec | 0xa5dc | 0xa5db | 0xa59b | 0xa59c) {
        return Err(Stop::Broken);
    }
    if flags & 0x100 != 0 {
        return Err(Stop::Protected);
    }
    // Since Word 97, tables are in a stream of their own, and the text may be Unicode.
    let new = version >= 0xc1;
    let table = if new {
        let name = if flags & 0x200 != 0 { "1Table" } else { "0Table" };
        ole.find(name).or_else(|| ole.find("1Table")).or_else(|| ole.find("0Table")).map(|t| ole.open_item(t))
    } else {
        None
    };
    let table = table.as_ref().unwrap_or(&main);
    let pair = |i| -> Option<(u64, usize)> {
        let b = main.bytes(i, 8).ok()?;
        Some((u32le(&b, 0)? as u64, u32le(&b, 4)? as usize))
    };
    let mut pieces = Vec::new();
    if new || flags & 4 != 0 {
        if let Some((at, size)) = pair(if new { 0x1a2 } else { 0x160 }) {
            pieces = table.bytes(at, size.min(MAX_TABLE)).ok().and_then(|b| parse_pieces(&b, new)).unwrap_or_default();
        }
    }
    if pieces.is_empty() {
        // All in one place, as in files that were saved at once.
        let (from, to) = (u32le(&head, 0x18).unwrap_or(0) as u64, u32le(&head, 0x1c).unwrap_or(0) as u64);
        let counts = if new { 0x4c } else { 0x34 };
        let all: u64 =
            (0..8).filter(|i| new || *i != 4).map(|i| u32le(&head, counts + i * 4).unwrap_or(0) as u64).sum();
        let count = to.saturating_sub(from);
        // Two bytes for each character when there is twice the room.
        let wide = new && all > 0 && count >= all * 2;
        pieces.push(Piece { count: if wide { count / 2 } else { count }, at: from, wide });
    }
    let rows = pair(if new { 0x102 } else { 0xc0 })
        .map_or_else(Vec::new, |(at, size)| ends_of_rows(&main, table, at, size, new));
    let mut t = Text { out, rows, encoding: western(), fields: Vec::new(), cell: false, empty: true };
    if !new {
        t.encoding = old_encoding(&main, &pieces, word(6));
    }
    for p in &pieces {
        t.piece(&main, p)?;
    }
    Ok(())
}

/// The table of pieces comes after the changes that they cite.
fn parse_pieces(b: &[u8], new: bool) -> Option<Vec<Piece>> {
    let mut i = 0;
    while b.get(i) == Some(&1) {
        i += 3 + u16le(b, i + 1)? as usize;
    }
    if b.get(i) != Some(&2) {
        return None;
    }
    let size = u32le(b, i + 1)? as usize;
    let b = &b[i + 5..];
    let b = &b[..size.min(b.len())];
    let n = b.len().checked_sub(4)? / 12;
    let mut all = Vec::with_capacity(n);
    for k in 0..n {
        let (from, to) = (u32le(b, k * 4)?, u32le(b, k * 4 + 4)?);
        let at = u32le(b, (n + 1) * 4 + k * 8 + 2)?;
        let wide = new && at & 0x4000_0000 == 0;
        let at = if new && !wide { (at & 0x3fff_ffff) / 2 } else { at & 0x3fff_ffff };
        all.push(Piece { count: to.checked_sub(from)? as u64, at: at as u64, wide });
    }
    Some(all)
}

/// The languages before Unicode, by the number of the language, and then by the letters.
fn old_encoding(main: &Stream, pieces: &[Piece], language: u16) -> Encoding {
    let page = match language & 0x3ff {
        0x01 | 0x20 | 0x29 => 1256,
        0x05 | 0x0e | 0x15 | 0x18 | 0x1a | 0x1b | 0x1c | 0x24 => 1250,
        0x02 | 0x19 | 0x22 | 0x23 | 0x2f => 1251,
        0x08 => 1253,
        0x0d => 1255,
        0x11 => 932,
        0x12 => 949,
        0x04 if language == 0x404 || language == 0xc04 => 950,
        0x04 => 936,
        0x1e => 874,
        0x1f => 1254,
        0x25..=0x27 => 1257,
        0x2a => 1258,
        _ => 0,
    };
    if let Some(e) = by_page(page) {
        return e;
    }
    let mut sample = Vec::new();
    for p in pieces {
        let n = p.count.min(PIECE) as usize;
        sample.extend(main.bytes(p.at, n).unwrap_or_default());
        if sample.len() > PIECE as usize {
            break;
        }
    }
    if sample.iter().filter(|b| **b >= 0x80).count() < 20 { western() } else { detect(&sample) }
}

/// The places of the marks that end a row: a cell ends with the same character.
fn ends_of_rows(main: &Stream, table: &Stream, at: u64, size: usize, new: bool) -> Vec<(u64, u64)> {
    let mut rows = Vec::new();
    let Ok(b) = table.bytes(at, size.min(MAX_TABLE)) else { return rows };
    let each = if new { 4 } else { 2 };
    let Some(n) = b.len().checked_sub(4).map(|n| n / (4 + each)) else { return rows };
    for k in 0..n {
        let i = (n + 1) * 4 + k * each;
        let page = if new { u32le(&b, i).map(|p| p & 0x3f_ffff) } else { u16le(&b, i).map(u32::from) };
        let Some(Ok(page)) = page.map(|p| main.bytes(p as u64 * 512, 512)) else { continue };
        let count = page[511] as usize;
        let size = if new { 13 } else { 7 };
        for k in 0..count {
            let (Some(from), Some(to)) = (u32le(&page, k * 4), u32le(&page, k * 4 + 4)) else { break };
            let Some(&offset) = page.get((count + 1) * 4 + k * size) else { break };
            if offset != 0 && is_row_end(&page, offset as usize * 2, new) && rows.len() < MAX_ROWS {
                rows.push((from as u64, to as u64));
            }
        }
    }
    rows.sort_unstable();
    rows
}

/// Looks for "this is the end of a row" among the properties of a paragraph.
fn is_row_end(page: &[u8], i: usize, new: bool) -> bool {
    let Some(&size) = page.get(i) else { return false };
    let (from, n) = match (size, new) {
        (0, true) => (i + 2, page.get(i + 1).map_or(0, |n| *n as usize * 2)),
        (n, true) => (i + 1, n as usize * 2 - 1),
        (n, false) => (i + 1, n as usize * 2),
    };
    let b = page.get(from..(from + n).min(511)).unwrap_or(b"");
    if !new {
        return b.get(1..).unwrap_or(b"").windows(2).any(|w| w == [25, 1]);
    }
    // After the number of the style, each property says its size.
    let mut i = 2;
    while let Some(p) = u16le(b, i) {
        if p == 0x2417 {
            return b.get(i + 2) == Some(&1);
        }
        i += 2 + match p >> 13 {
            0 | 1 => 1,
            2 | 4 | 5 => 2,
            3 => 4,
            7 => 3,
            _ if p == 0xd608 => u16le(b, i + 2).unwrap_or(0) as usize + 1,
            _ => b.get(i + 2).map_or(0, |n| *n as usize) + 1,
        };
    }
    false
}

struct Text<'t, 'o> {
    out: &'t mut Out<'o>,
    rows: Vec<(u64, u64)>,
    encoding: Encoding,
    /// For each open field, whether its result has started.
    fields: Vec<bool>,
    /// The character before was the end of a cell.
    cell: bool,
    empty: bool,
}

impl Text<'_, '_> {
    fn piece(&mut self, main: &Stream, p: &Piece) -> Res<()> {
        let each = 1 + p.wide as u64;
        let (mut at, mut left) = (p.at, p.count);
        while left > 0 && at < main.size {
            let n = left.min(PIECE).min((main.size - at) / each);
            if n == 0 {
                break;
            }
            let b = main.bytes(at, (n * each) as usize)?;
            // Marks are cut out before decoding, so each place is known.
            let mut from = 0;
            for i in 0..n as usize {
                let c = if p.wide { u16le(&b, i * 2).unwrap_or(0) } else { b[i] as u16 };
                if c < 0x20 {
                    self.letters(&b[from * each as usize..i * each as usize], p.wide)?;
                    from = i + 1;
                    self.mark(c, at + i as u64 * each)?;
                }
            }
            self.letters(&b[from * each as usize..], p.wide)?;
            at += n * each;
            left -= n;
        }
        Ok(())
    }

    fn shown(&self) -> bool {
        self.fields.iter().all(|f| *f)
    }

    fn letters(&mut self, b: &[u8], wide: bool) -> Res<()> {
        if b.is_empty() || !self.shown() {
            return Ok(());
        }
        (self.cell, self.empty) = (false, false);
        let text = if wide { from_utf16(b) } else { decode(b, self.encoding) };
        self.out.text(&text)
    }

    fn mark(&mut self, c: u16, at: u64) -> Res<()> {
        match c {
            0x13 if self.fields.len() < 1000 => self.fields.push(false),
            0x14 => {
                if let Some(f) = self.fields.last_mut() {
                    *f = true
                }
            }
            0x15 => {
                self.fields.pop();
            }
            _ if !self.shown() => {}
            0x07 => {
                let i = self.rows.partition_point(|r| r.0 <= at);
                let known = i > 0 && at < self.rows[i - 1].1;
                // Without that table, two together are the end of a row.
                if known || (self.rows.is_empty() && self.cell) {
                    self.out.line();
                    self.cell = false;
                } else {
                    self.out.close_cell();
                    self.cell = true;
                }
            }
            0x09 => self.out.tab(),
            0x0b | 0x0d => self.out.line(),
            0x0c | 0x0e => self.out.gap(),
            0x1e => self.out.text("-")?,
            _ => {}
        }
        Ok(())
    }
}
