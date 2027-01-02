//! Finds the objects of a PDF: by its index, or by looking for them all when that is wrong.

use super::crypt::Crypt;
use super::filter::{self, Bytes};
use super::object::{Dict, Lexer, Stream, Value, is_white};
use crate::inflate::Inflate;
use crate::input::{Counted, Input, Res, Stop, all};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// What keeps the index of the biggest files under 100 MB.
const MAX_OBJECTS: usize = 3_500_000;
const MAX_PACK: usize = 64 << 20;
const MAX_CACHED: usize = 200_000;
const MAX_SECTIONS: usize = 10_000;

/// Where an object is: at a place, or inside a stream with many.
#[derive(Clone, Copy, Debug)]
enum Place {
    At(u64),
    In(u32, u32),
    Free,
}

/// A stream with many objects, without its packing.
struct Pack {
    id: u32,
    data: Rc<[u8]>,
    /// Number and place of each.
    places: Rc<Vec<(u32, u32)>>,
}

pub struct File<'i, 'a> {
    pub input: &'i Input<'a>,
    places: RefCell<HashMap<u32, Place>>,
    pub root: RefCell<Value>,
    crypt: Option<Crypt>,
    cache: RefCell<(HashMap<u32, Value>, usize)>,
    packs: RefCell<Vec<Pack>>,
    depth: Cell<u32>,
    searched: Cell<bool>,
}

impl<'i, 'a> File<'i, 'a> {
    pub fn open(input: &'i Input<'a>) -> Res<File<'i, 'a>> {
        let mut file = File {
            input,
            places: RefCell::default(),
            root: RefCell::new(Value::Null),
            crypt: None,
            cache: RefCell::default(),
            packs: RefCell::default(),
            depth: Cell::new(0),
            searched: Cell::new(false),
        };
        let mut trailer = file.index();
        if file.follow(trailer.get("Root")).dict().is_none() {
            let found = file.search();
            if trailer.0.is_empty() {
                trailer = found;
            } else {
                trailer.0.retain(|(k, _)| &**k != "Root");
                trailer.0.extend(found.0);
            }
        }
        if !matches!(trailer.get("Encrypt"), Value::Null) {
            let dict = file.flat(trailer.get("Encrypt"), 0);
            let id = file.follow(trailer.get("ID"));
            let id = id.list().first().map(|v| file.follow(v));
            let id = id.as_ref().and_then(|v| v.text()).unwrap_or(b"");
            file.crypt = Some(Crypt::open(dict.dict().ok_or(Stop::Broken)?, id)?);
            // What was read before had its texts still encrypted.
            file.cache = RefCell::default();
            file.packs = RefCell::default();
        }
        *file.root.borrow_mut() = trailer.get("Root").clone();
        Ok(file)
    }

    /// A value with the references inside it replaced, for small ones.
    fn flat(&self, v: &Value, depth: u32) -> Value {
        match self.follow(v) {
            Value::Dict(d) if depth < 5 => {
                let all = d.0.iter().take(100).map(|(k, v)| (k.clone(), self.flat(v, depth + 1))).collect();
                Value::Dict(Rc::new(Dict(all)))
            }
            v => v,
        }
    }

    /// Reads the index from the end, and the older ones that it goes on from.
    fn index(&self) -> Dict {
        let mut trailer = Dict::default();
        let from = self.input.size.saturating_sub(2048);
        let mut tail = vec![0; (self.input.size - from) as usize];
        let n = self.input.read_full(from, &mut tail).unwrap_or(0);
        let Some(at) = (0..n).rev().find(|i| tail[*i..n].starts_with(b"startxref")) else { return trailer };
        let Some(first) = Lexer::new(Box::new(&tail[at + 9..n])).int() else { return trailer };
        let (mut next, mut seen) = (vec![first], HashSet::new());
        while let Some(pos) = next.pop() {
            if !seen.insert(pos) || seen.len() > MAX_SECTIONS {
                continue;
            }
            let Some(section) = self.section(pos) else { continue };
            // In files with both, the stream goes before the older tables.
            for key in ["Prev", "XRefStm"] {
                next.extend(section.get(key).int().and_then(|n| u64::try_from(n).ok()));
            }
            for (k, v) in &section.0 {
                if matches!(trailer.get(k), Value::Null) {
                    trailer.0.push((k.clone(), v.clone()));
                }
            }
        }
        trailer
    }

    fn put(&self, id: u32, place: Place) {
        let mut places = self.places.borrow_mut();
        if places.len() < MAX_OBJECTS {
            places.entry(id).or_insert(place);
        }
    }

    fn section(&self, pos: u64) -> Option<Rc<Dict>> {
        let mut lexer = Lexer::new(Box::new(self.input.range(pos, u64::MAX)));
        if lexer.peek().is_none_or(|b| b != b'x' && !is_white(b)) {
            return self.section_stream(pos);
        }
        if !lexer.is_word(b"xref") {
            return self.section_stream(pos);
        }
        let mut values = Vec::new();
        // Lines of `place generation n`, after one of `first count`.
        let (mut id, mut left) = (0u64, 0u64);
        while lexer.words(&mut values) {
            if lexer.word == b"trailer" {
                return lexer.object()?.dict().cloned();
            }
            if let [Value::Number(first), Value::Number(count), _, _] = values[..] {
                (id, left) = (first as u64, count as u64);
            }
            let [.., Value::Number(at), Value::Number(_)] = values[..] else { return None };
            if left == 0 {
                return None;
            }
            let place = if lexer.word == b"n" && at > 0.0 { Place::At(at as u64) } else { Place::Free };
            self.put(u32::try_from(id).ok()?, place);
            (id, left) = (id + 1, left - 1);
            values.clear();
        }
        None
    }

    fn section_stream(&self, pos: u64) -> Option<Rc<Dict>> {
        let (_, v) = self.object_at(pos, false)?;
        let Value::Stream(s) = v else { return None };
        if s.dict.get("Type").name() != "XRef" {
            return None;
        }
        let widths: Vec<usize> =
            s.dict.get("W").list().iter().map(|v| v.int().unwrap_or(0).clamp(0, 8) as usize).collect();
        let [a, b, c] = widths[..] else { return None };
        if a + b + c == 0 {
            return None;
        }
        let size = s.dict.get("Size").int().unwrap_or(0) as f64;
        let mut index: Vec<u64> = s.dict.get("Index").list().iter().map(|v| v.number().unwrap_or(0.0) as u64).collect();
        if index.is_empty() {
            index = vec![0, size as u64];
        }
        let mut from = self.open_plain(&s)?;
        let mut row = vec![0; a + b + c];
        'all: for part in index.as_chunks::<2>().0 {
            for id in part[0]..part[0].saturating_add(part[1]) {
                if crate::input::fill(&mut *from, &mut row).unwrap_or(0) < row.len() {
                    break 'all;
                }
                let number = |b: &[u8]| b.iter().fold(0u64, |n, b| n << 8 | *b as u64);
                let (x, y) = (number(&row[a..a + b]), number(&row[a + b..]));
                let place = match if a == 0 { 1 } else { number(&row[..a]) } {
                    1 => Place::At(x),
                    2 => Place::In(x as u32, y as u32),
                    _ => Place::Free,
                };
                let Ok(id) = u32::try_from(id) else { break 'all };
                self.put(id, place);
            }
        }
        Some(s.dict.clone())
    }

    /// Looks for every `12 0 obj` in the file. Gives what stands for the trailer.
    pub fn search(&self) -> Dict {
        let mut trailer = Dict::default();
        if self.searched.replace(true) {
            return trailer;
        }
        self.places.borrow_mut().clear();
        *self.cache.borrow_mut() = Default::default();
        let mut found: HashMap<u32, Place> = HashMap::new();
        let (mut packs, mut root) = (Vec::new(), None);
        let mut buf = vec![0; 64 << 10];
        let (mut pos, mut last) = (0, 0);
        while let Ok(n) = self.input.read_full(pos, &mut buf) {
            let b = &buf[..n];
            // The end of a piece is seen again at the start of the next.
            let end = if n < buf.len() { n } else { n - 32 };
            for i in 0..end {
                match b[i] {
                    b'o' if b[i..].starts_with(b"obj") && i > 3 && b[i - 1] != b'd' => {
                        if let Some((id, at)) = heading(&b[..i]) {
                            last = id;
                            if found.len() < MAX_OBJECTS {
                                found.insert(id, Place::At(pos + at as u64));
                            }
                        }
                    }
                    b'/' if b[i..].starts_with(b"/ObjStm") && packs.len() < MAX_OBJECTS => packs.push(last),
                    b'/' if b[i..].starts_with(b"/Catalog") => root = Some(last),
                    b't' if b[i..].starts_with(b"trailer") => {
                        let at = pos + i as u64 + 7;
                        let v = Lexer::new(Box::new(self.input.range(at, u64::MAX))).object();
                        if let Some(d) = v.as_ref().and_then(|v| v.dict()) {
                            for (k, v) in &d.0 {
                                trailer.0.retain(|(o, _)| o != k);
                                trailer.0.push((k.clone(), v.clone()));
                            }
                        }
                    }
                    // The same dictionary may be in an index stream.
                    b'/' if b[i..].starts_with(b"/Encrypt ") && matches!(trailer.get("Encrypt"), Value::Null) => {
                        let at = pos + i as u64 + 8;
                        let mut words = Lexer::new(Box::new(self.input.range(at, at + 64)));
                        if let Some(id) = words.int() {
                            trailer.0.push(("Encrypt".into(), Value::Ref(id as u32)));
                        }
                    }
                    _ => {}
                }
            }
            if n < buf.len() {
                break;
            }
            // Some bytes before too, as the number goes before the word.
            pos += (end - 32) as u64;
        }
        *self.places.borrow_mut() = found;
        packs.sort_unstable();
        packs.dedup();
        for id in packs {
            let Some(pack) = self.pack(id) else { continue };
            for (i, (n, _)) in pack.1.iter().enumerate() {
                self.put(*n, Place::In(id, i as u32));
            }
        }
        if let Some(id) = root {
            trailer.0.retain(|(k, _)| &**k != "Root");
            trailer.0.push(("Root".into(), Value::Ref(id)));
        }
        if self.follow(trailer.get("Root")).dict().is_none() {
            // It may be inside a stream with others.
            let mut ids: Vec<u32> = self.places.borrow().keys().copied().collect();
            ids.sort_unstable();
            let is_root = |id: &u32| self.get(*id).dict().is_some_and(|d| d.get("Type").name() == "Catalog");
            if let Some(id) = ids.into_iter().rev().take_while(|_| !self.input.over()).find(is_root) {
                trailer.0.retain(|(k, _)| &**k != "Root");
                trailer.0.push(("Root".into(), Value::Ref(id)));
            }
        }
        trailer
    }

    /// Every object there is, for when nothing says which are the pages.
    pub fn ids(&self) -> Vec<u32> {
        let mut ids: Vec<u32> = self.places.borrow().keys().copied().collect();
        ids.sort_unstable();
        ids
    }

    /// The value, going after the references.
    pub fn follow(&self, v: &Value) -> Value {
        let mut v = v.clone();
        for _ in 0..16 {
            let Value::Ref(id) = v else { return v };
            v = self.get(id);
        }
        Value::Null
    }

    pub fn at(&self, d: &Dict, key: &str) -> Value {
        self.follow(d.get(key))
    }

    pub fn get(&self, id: u32) -> Value {
        if let Some(v) = self.cache.borrow().0.get(&id) {
            return v.clone();
        }
        // An object that needs itself to be read has no value.
        if self.depth.get() > 8 || self.input.over() {
            return Value::Null;
        }
        self.depth.set(self.depth.get() + 1);
        let mut v = self.fetch(id);
        if v.is_none() && !self.searched.get() && self.places.borrow().contains_key(&id) {
            self.search();
            v = self.fetch(id);
        }
        self.depth.set(self.depth.get() - 1);
        let v = v.unwrap_or(Value::Null);
        let mut cache = self.cache.borrow_mut();
        cache.1 += v.weight();
        if cache.1 > MAX_CACHED {
            *cache = (HashMap::new(), v.weight());
        }
        cache.0.insert(id, v.clone());
        v
    }

    fn fetch(&self, id: u32) -> Option<Value> {
        let place = *self.places.borrow().get(&id)?;
        match place {
            Place::Free => Some(Value::Null),
            Place::At(pos) => self.object_at(pos, true).filter(|(n, _)| *n == id).map(|(_, v)| v),
            Place::In(pack, i) => {
                let (data, places) = self.pack(pack)?;
                let at = places.get(i as usize).filter(|p| p.0 == id).or_else(|| places.iter().find(|p| p.0 == id))?;
                Lexer::new(Box::new(data.get(at.1 as usize..)?)).object()
            }
        }
    }

    fn pack(&self, id: u32) -> Option<(Rc<[u8]>, Rc<Vec<(u32, u32)>>)> {
        if let Some(p) = self.packs.borrow().iter().find(|p| p.id == id) {
            return Some((p.data.clone(), p.places.clone()));
        }
        // It cannot be inside another one.
        let Some(Place::At(pos)) = self.places.borrow().get(&id).copied() else { return None };
        let (_, Value::Stream(s)) = self.object_at(pos, true).filter(|(n, _)| *n == id)? else { return None };
        let data: Rc<[u8]> = all(&mut *self.open_stream(&s)?, MAX_PACK).into();
        let first = self.at(&s.dict, "First").int()? as u64;
        let count = self.at(&s.dict, "N").int()?.clamp(0, MAX_OBJECTS as i64);
        let mut places = Vec::new();
        {
            let mut lexer = Lexer::new(Box::new(&data[..]));
            for _ in 0..count {
                let (Some(n), Some(at)) = (lexer.int(), lexer.int()) else { break };
                places.push((n as u32, first.saturating_add(at).min(u32::MAX as u64) as u32));
            }
        }
        let places = Rc::new(places);
        let mut packs = self.packs.borrow_mut();
        while packs.iter().map(|p| p.data.len()).sum::<usize>() + data.len() > MAX_PACK || packs.len() > 100 {
            if packs.is_empty() {
                break;
            }
            packs.remove(0);
        }
        packs.push(Pack { id, data: data.clone(), places: places.clone() });
        Some((data, places))
    }

    /// Reads `12 0 obj ...` and gives its number too.
    fn object_at(&self, pos: u64, locked: bool) -> Option<(u32, Value)> {
        let mut lexer = Lexer::new(Box::new(self.input.range(pos, u64::MAX)));
        let id = u32::try_from(lexer.int()?).ok()?;
        let generation = lexer.int()? as u32;
        if !lexer.is_word(b"obj") {
            return None;
        }
        let v = lexer.object().unwrap_or(Value::Null);
        let id = (id, generation);
        let v = match &self.crypt {
            Some(c) if locked => unlock(c, id, &v),
            _ => v,
        };
        let Value::Dict(dict) = &v else { return Some((id.0, v)) };
        if lexer.word != b"stream" {
            return Some((id.0, v));
        }
        if lexer.peek() == Some(b'\r') {
            lexer.next();
        }
        if lexer.peek() == Some(b'\n') {
            lexer.next();
        }
        let at = pos + lexer.pos();
        Some((id.0, Value::Stream(Rc::new(Stream { dict: dict.clone(), at, id }))))
    }

    /// The bytes of a stream as they are in the file.
    fn raw(&self, s: &Stream) -> Option<Bytes<'i>> {
        let said = self.at(&s.dict, "Length").int().and_then(|n| u64::try_from(n).ok());
        let end = said.and_then(|n| s.at.checked_add(n)).filter(|end| {
            let mut b = [0; 16];
            let n = self.input.read_full(*end, &mut b).unwrap_or(0);
            let b = &b[..n];
            let start = b.iter().position(|b| !is_white(*b)).unwrap_or(n);
            b[start..].starts_with(b"endst") || b[start..].starts_with(b"endobj")
        });
        let end = match end {
            Some(end) => end,
            None => self.input.find(b"endstream", s.at, self.input.size).ok()?.unwrap_or(self.input.size),
        };
        Some(Box::new(self.input.range(s.at, end)))
    }

    fn open_plain(&self, s: &Stream) -> Option<Bytes<'i>> {
        self.unpack(s, self.raw(s)?)
    }

    /// The contents of a stream. None for images, that are packed in their own ways.
    pub fn open_stream(&self, s: &Stream) -> Option<Bytes<'i>> {
        let mut from = self.raw(s)?;
        let own = self.at(&s.dict, "Type").name() == "XRef"
            || self.follow(self.at(&s.dict, "Filter").list().first().unwrap_or(&Value::Null)).name() == "Crypt"
            || self.at(&s.dict, "Filter").name() == "Crypt";
        if let Some(c) = self.crypt.as_ref().filter(|_| !own) {
            from = c.stream(s.id, from);
        }
        self.unpack(s, from)
    }

    fn unpack(&self, s: &Stream, mut from: Bytes<'i>) -> Option<Bytes<'i>> {
        let either = |a: &str, b: &str| match self.at(&s.dict, a) {
            Value::Null => self.at(&s.dict, b),
            v => v,
        };
        let (filters, options) = (either("Filter", "F"), either("DecodeParms", "DP"));
        let one = |v: &Value| match v {
            Value::List(l) => l.iter().take(16).map(|v| self.follow(v)).collect(),
            Value::Null => Vec::new(),
            v => vec![v.clone()],
        };
        let options: Vec<Value> = one(&options);
        for (i, f) in one(&filters).iter().enumerate() {
            let o = options.get(i).and_then(|o| o.dict().cloned()).unwrap_or_default();
            let int = |k: &str, or: i64| self.at(&o, k).int().unwrap_or(or);
            let predict = |from: Bytes<'i>| {
                filter::predictor(
                    from,
                    int("Predictor", 1),
                    int("Colors", 1),
                    int("BitsPerComponent", 8),
                    int("Columns", 1),
                )
            };
            from = match f.name() {
                "FlateDecode" | "Fl" => predict(Box::new(Inflate::zlib(from))),
                "LZWDecode" | "LZW" => predict(filter::lzw(from, int("EarlyChange", 1) != 0)),
                "ASCII85Decode" | "A85" => filter::ascii85(from),
                "ASCIIHexDecode" | "AHx" => filter::hex(from),
                "RunLengthDecode" | "RL" => filter::run_length(from),
                "Crypt" => from,
                _ => return None,
            };
            from = Box::new(Counted { input: self.input, from });
        }
        Some(from)
    }
}

/// The texts of an encrypted file are encrypted one by one.
fn unlock(c: &Crypt, id: (u32, u32), v: &Value) -> Value {
    match v {
        Value::Text(t) => Value::Text(c.string(id, t).into()),
        Value::List(l) => Value::List(Rc::new(l.iter().map(|v| unlock(c, id, v)).collect())),
        Value::Dict(d) => Value::Dict(Rc::new(Dict(d.0.iter().map(|(k, v)| (k.clone(), unlock(c, id, v))).collect()))),
        v => v.clone(),
    }
}

/// The number in `12 0 ` and where it starts, before the word `obj`.
fn heading(b: &[u8]) -> Option<(u32, usize)> {
    let back = |end: usize, fits: fn(u8) -> bool| (0..end).rev().take(12).take_while(|i| fits(b[*i])).last();
    let digit = |b: u8| b.is_ascii_digit();
    let end = back(b.len(), is_white).unwrap_or(b.len());
    let generation = back(end, digit)?;
    let end = back(generation, is_white)?;
    let start = back(end, digit)?;
    Some((std::str::from_utf8(&b[start..end]).ok()?.parse().ok()?, start))
}
