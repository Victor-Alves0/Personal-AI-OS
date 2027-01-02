//! PowerPoint before 2007: a tree of records.

use crate::encoding::from_utf16;
use crate::input::{Res, Stop, u16le, u32le};
use crate::ole::{Item, Ole, Stream};
use crate::out::Out;
use std::collections::{HashMap, HashSet};

const DOCUMENT: u16 = 1000;
const LIST: u16 = 4080;
const SLIDE_OF_LIST: u16 = 1011;
const WIDE: u16 = 4000;
const NARROW: u16 = 4008;
const MASTER: u16 = 1016;
const EDIT: u16 = 4085;
const PLACES: u16 = 6002;
const MAX_DEPTH: usize = 32;
const MAX_PLACES: usize = 4_000_000;
const PIECE: usize = 64 << 10;

#[derive(Clone, Copy)]
struct Record {
    kind: u16,
    /// It holds others.
    group: bool,
    instance: u16,
    from: u64,
    to: u64,
}

fn record(s: &Stream, pos: u64) -> Option<Record> {
    let mut b = [0; 8];
    if s.read_full(pos, &mut b).ok()? < 8 {
        return None;
    }
    let first = u16le(&b, 0)?;
    let to = (pos + 8).saturating_add(u32le(&b, 4)? as u64).min(s.size);
    Some(Record { kind: u16le(&b, 2)?, group: first & 15 == 15, instance: first >> 4, from: pos + 8, to })
}

/// Calls `each` with every record inside, going into the ones for which it says so.
fn walk(s: &Stream, from: u64, to: u64, each: &mut dyn FnMut(Record) -> Res<bool>) -> Res<()> {
    let mut ends = vec![to];
    let mut pos = from;
    while let Some(&end) = ends.last() {
        if pos >= end {
            ends.pop();
            continue;
        }
        let Some(mut r) = record(s, pos) else { return Ok(()) };
        r.to = r.to.min(end);
        if each(r)? && r.group && ends.len() < MAX_DEPTH {
            ends.push(r.to);
            pos = r.from;
        } else {
            pos = r.to.max(r.from);
        }
    }
    Ok(())
}

fn letters(s: &Stream, r: Record, out: &mut Out) -> Res<()> {
    let (mut at, mut rest) = (r.from, String::new());
    while at < r.to {
        let n = ((r.to - at) as usize).min(PIECE);
        let b = s.bytes(at, n)?;
        rest.clear();
        if r.kind == WIDE {
            rest = from_utf16(&b)
        } else {
            rest.extend(b.iter().map(|b| *b as char))
        }
        // Here a paragraph ends with a return.
        out.text(&rest.replace('\r', "\n"))?;
        at += n as u64;
    }
    out.line();
    Ok(())
}

pub fn text(ole: &Ole, item: &Item, out: &mut Out) -> Res<()> {
    let s = ole.open_item(item);
    let mut edit = None;
    if let Some(user) = ole.find("Current User") {
        let user = ole.open_item(user);
        let b = user.bytes(0, 20.min(user.size as usize)).unwrap_or_default();
        if u32le(&b, 12) == Some(0xf3d1_c4df) {
            return Err(Stop::Protected);
        }
        edit = u32le(&b, 16);
    }
    let before = out.left();
    if edit.is_some_and(|e| ordered(&s, e as u64, out).is_ok_and(|found| found)) {
        return Ok(());
    }
    if out.left() < before {
        return Err(Stop::Enough);
    }
    // All the text there is, in the order it was saved.
    walk(&s, 0, s.size, &mut |r| {
        if matches!(r.kind, WIDE | NARROW) {
            letters(&s, r, out)?;
        }
        Ok(r.kind != MASTER)
    })
}

/// Goes by the index of the last save. False when it leads nowhere.
fn ordered(s: &Stream, mut edit: u64, out: &mut Out) -> Res<bool> {
    let (mut places, mut seen): (HashMap<u32, u32>, HashSet<u64>) = (HashMap::new(), HashSet::new());
    let mut document = None;
    while seen.insert(edit) && seen.len() < 100_000 {
        let Some(r) = record(s, edit).filter(|r| r.kind == EDIT) else { break };
        let b = s.bytes(r.from, ((r.to - r.from) as usize).min(32))?;
        let number = |i| u32le(&b, i).unwrap_or(0);
        document = document.or(Some(number(16)));
        // The newest save wins over the ones before.
        if let Some(p) = record(s, number(12) as u64).filter(|p| p.kind == PLACES) {
            let mut at = p.from;
            while at + 4 <= p.to {
                let head = u32le(&s.bytes(at, 4)?, 0).unwrap_or(0);
                at += 4;
                for k in 0..head >> 20 {
                    if at + 4 > p.to || places.len() > MAX_PLACES {
                        break;
                    }
                    let place = u32le(&s.bytes(at, 4)?, 0).unwrap_or(0);
                    places.entry((head & 0xf_ffff) + k).or_insert(place);
                    at += 4;
                }
            }
        }
        edit = number(8) as u64;
        if edit == 0 {
            break;
        }
    }
    let find = |id: u32, kind: u16| {
        let at = *places.get(&id)?;
        record(s, at as u64).filter(|r| r.kind == kind || kind == 0)
    };
    let Some(document) = document.and_then(|d| find(d, DOCUMENT)) else { return Ok(false) };
    let mut slides: Vec<(u16, Record)> = Vec::new();
    // Each slide, and its text when it is kept in the list.
    let mut list = 0;
    walk(s, document.from, document.to, &mut |r| {
        match r.kind {
            LIST => list = r.instance,
            SLIDE_OF_LIST | WIDE | NARROW if slides.len() < MAX_PLACES => slides.push((list, r)),
            _ => {}
        }
        Ok(r.kind == LIST)
    })?;
    let before = out.left();
    // The slides, and then the notes. The list of masters has only examples.
    for wanted in [0, 2] {
        let all: Vec<Record> = slides.iter().filter(|(list, _)| *list == wanted).map(|s| s.1).collect();
        for slide in all.chunk_by(|_, next| next.kind != SLIDE_OF_LIST) {
            out.gap();
            // Titles are in the list, and what is in boxes is in the slide.
            for r in slide.iter().filter(|r| r.kind != SLIDE_OF_LIST) {
                letters(s, *r, out)?;
            }
            let id = s.bytes(slide[0].from, 4).ok().and_then(|b| u32le(&b, 0)).unwrap_or(0);
            if let Some(slide) = find(id, 0).filter(|r| matches!(r.kind, 1006 | 1008)) {
                walk(s, slide.from, slide.to, &mut |r| {
                    if matches!(r.kind, WIDE | NARROW) {
                        letters(s, r, out)?;
                    }
                    Ok(true)
                })?;
            }
        }
    }
    Ok(out.left() < before)
}
