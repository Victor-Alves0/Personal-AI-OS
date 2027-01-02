//! Finds what is inside the files of the notes, and finds them by their names.
//!
//! A file is cut in passages of about a page, and each one is found on its own:
//! a book answers with its best page, and is neither better nor worse for being
//! long. The text itself is not kept here, and not even its words: only a number
//! for each word, and in which passages it is, packed in pieces that never
//! change and are joined as they grow. That costs a fraction of the text, also
//! for the long tail of codes and figures, where nearly every word is new.
//!
//! What is counted to tell rare words from common ones is counted in each
//! search, and only over what the client may see.

#[cfg(test)]
mod tests;

use crate::index::{B, K1, MAX_SIMILAR, Question, SIMILAR, has_variants, read_varint, trigrams, write_varint};
use crate::index::{Index, window};
use crate::meaning::{Model, Near, Vector};
use crate::text::terms;
use std::collections::{BTreeMap, HashMap};

/// How long a passage is. A word counts two, and a pair of characters of a
/// script without spaces counts one, because words there have about two. After
/// the first number a passage ends at the end of a line, and at the second,
/// anywhere.
const PAGE: u32 = 320;
const MOST: u32 = 440;
/// More than this without a passage is not text.
const MOST_BYTES: usize = 60_000;
/// Text is read in blocks of this many bytes, and no passage is in two.
const BLOCK: usize = 256 << 10;
/// How many words of passages, and how many passages, a new piece has at most.
const ENTRIES: usize = 2 << 20;
const PASSAGES: usize = 1 << 20;
/// Pieces of about the same size are joined when there are this many, unless
/// they would take more than this: joining stops everything else.
const SAME_SIZE: usize = 4;
const MAX_PIECE: usize = 48 << 20;
/// A long file counts as this many notes when telling rare words from common
/// ones. With each passage counting as one, the subject of a book would be a
/// common word.
const AS_NOTES: f32 = 200.0;
/// A passage has many words by chance, so it has to be a little better than a
/// note.
const LESS: f32 = 0.85;
/// What the words that are only in the note, or in the name of the file, add
/// to a passage.
const AROUND: f32 = 0.5;
/// Words longer than this have no variants, as in the index.
const MAX_VARIED: usize = 40;

/// A word as a number of 40 bits. Two different words have the same one once in
/// a million million times. Those with variants come first.
fn key(word: &str) -> u64 {
    let mut h = word.len() as u64;
    for c in word.as_bytes().chunks(8) {
        let mut b = [0; 8];
        b[..c.len()].copy_from_slice(c);
        h = (h ^ u64::from_le_bytes(b)).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        h ^= h >> 32;
    }
    h = (h ^ h >> 29).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    let varied = word.len() <= MAX_VARIED && has_variants(word);
    h >> 25 | u64::from(!varied) << 39
}

/// Numbers in order, each with a few bytes, packed.
#[derive(Default)]
struct Lists {
    bytes: Vec<u8>,
    /// The key and the place of one in every `STEP`.
    steps: Vec<(u64, u32)>,
    count: u32,
    last: u64,
}

const STEP: u32 = 32;

impl Lists {
    fn push(&mut self, key: u64, body: &[u8]) {
        if self.count.is_multiple_of(STEP) {
            self.steps.push((key, self.bytes.len() as u32));
            self.last = key;
        }
        write_varint(&mut self.bytes, key - self.last);
        write_varint(&mut self.bytes, body.len() as u64);
        self.bytes.extend_from_slice(body);
        self.last = key;
        self.count += 1;
    }

    fn walk(&self, step: usize) -> Walk<'_> {
        let at = self.steps.get(step).map_or(0, |s| s.1 as usize);
        Walk { lists: self, at, next: step as u32 * STEP, key: 0 }
    }

    fn get(&self, key: u64) -> Option<&[u8]> {
        let step = self.steps.partition_point(|(k, _)| *k <= key).checked_sub(1)?;
        let (found, body) = self.walk(step).take(STEP as usize).find(|(k, _)| *k >= key)?;
        (found == key).then_some(body)
    }

    /// The key in this position.
    fn key(&self, n: u32) -> u64 {
        self.walk((n / STEP) as usize).nth((n % STEP) as usize).map_or(0, |(k, _)| k)
    }

    fn fit(&mut self) {
        self.bytes.shrink_to_fit();
        self.steps.shrink_to_fit();
    }

    fn memory(&self) -> usize {
        self.bytes.capacity() + self.steps.capacity() * size_of::<(u64, u32)>()
    }
}

struct Walk<'a> {
    lists: &'a Lists,
    at: usize,
    next: u32,
    key: u64,
}

impl<'a> Iterator for Walk<'a> {
    type Item = (u64, &'a [u8]);

    fn next(&mut self) -> Option<Self::Item> {
        if self.next >= self.lists.count {
            return None;
        }
        if self.next.is_multiple_of(STEP) {
            self.key = self.lists.steps[(self.next / STEP) as usize].0;
        }
        let bytes = &self.lists.bytes;
        self.key += read_varint(bytes, &mut self.at);
        let size = read_varint(bytes, &mut self.at) as usize;
        let body = &bytes[self.at..self.at + size];
        self.at += size;
        self.next += 1;
        Some((self.key, body))
    }
}

/// In which passages a word is, and how many times, written one at a time.
#[derive(Default)]
struct Places {
    bytes: Vec<u8>,
    last: u32,
}

impl Places {
    fn clear(&mut self) {
        self.bytes.clear();
        self.last = 0;
    }
    fn push(&mut self, passage: u32, times: u32) {
        write_varint(&mut self.bytes, u64::from(passage - self.last) << 1 | u64::from(times > 1));
        if times > 1 {
            write_varint(&mut self.bytes, times.into());
        }
        self.last = passage;
    }
}

fn each_place(bytes: &[u8], mut f: impl FnMut(u32, u32)) {
    let (mut i, mut passage) = (0, 0);
    while i < bytes.len() {
        let n = read_varint(bytes, &mut i);
        passage += (n >> 1) as u32;
        f(passage, if n & 1 == 1 { read_varint(bytes, &mut i) as u32 } else { 1 });
    }
}

/// Plain numbers in increasing order, as distances.
fn each_number(bytes: &[u8], mut f: impl FnMut(u32)) {
    let (mut i, mut n) = (0, 0);
    while i < bytes.len() {
        n += read_varint(bytes, &mut i) as u32;
        f(n);
    }
}

fn pack_numbers(numbers: impl Iterator<Item = u32>, out: &mut Vec<u8>) {
    out.clear();
    let mut last = 0;
    for n in numbers {
        write_varint(out, (n - last).into());
        last = n;
    }
}

/// A stretch of a text.
#[derive(Clone, Copy)]
struct Passage {
    /// Where it begins, in the upper 48 bits, and how many bytes it has.
    place: u64,
    slot: u32,
    terms: u16,
    /// As counted for its length.
    units: u16,
}

impl Passage {
    fn place(&self) -> std::ops::Range<u64> {
        let from = self.place >> 16;
        from..from + (self.place & 0xffff)
    }
}

/// Many passages, and the words in them. Never changes, except that some of
/// its passages may be gone.
#[derive(Default)]
struct Piece {
    passages: Vec<Passage>,
    words: Lists,
    /// How many trigrams each word with variants has.
    counts: Vec<u8>,
    /// The words with variants that have each trigram, by their position.
    trigrams: Lists,
    /// One for each passage, or none at all.
    vectors: Vec<Vector>,
    gone: usize,
}

impl Piece {
    fn memory(&self) -> usize {
        self.passages.capacity() * size_of::<Passage>()
            + self.words.memory()
            + self.counts.capacity()
            + self.trigrams.memory()
            + self.vectors.capacity() * size_of::<Vector>()
    }

    /// Without the vectors, which cost nothing to join.
    fn size(&self) -> usize {
        self.memory() - self.vectors.capacity() * size_of::<Vector>()
    }

    /// One piece with the passages of many that are still wanted.
    fn join(pieces: Vec<Piece>, wanted: impl Fn(u32) -> bool) -> Piece {
        const GONE: u32 = u32::MAX;
        let mut new = Piece::default();
        let learned = pieces.iter().any(|p| !p.vectors.is_empty());
        // The new number of each passage, which keeps the order.
        let mut numbers: Vec<Vec<u32>> = Vec::with_capacity(pieces.len());
        let count = pieces.iter().map(|p| p.passages.len() - p.gone).sum();
        new.passages.reserve_exact(count);
        new.vectors.reserve_exact(if learned { count } else { 0 });
        for p in &pieces {
            let number = |(i, old): (usize, &Passage)| {
                if !wanted(old.slot) {
                    return GONE;
                }
                new.passages.push(*old);
                if learned {
                    new.vectors.push(p.vectors.get(i).cloned().unwrap_or_else(Vector::none));
                }
                new.passages.len() as u32 - 1
            };
            numbers.push(p.passages.iter().enumerate().map(number).collect());
        }
        let mut words: Vec<Vec<u32>> = pieces.iter().map(|p| vec![GONE; p.counts.len()]).collect();
        let mut places = Places::default();
        let mut old: Vec<u32> = vec![0; pieces.len()];
        merge(pieces.iter().map(|p| p.words.walk(0)).collect(), |key, found| {
            places.clear();
            for (p, body) in found {
                each_place(body, |passage, times| {
                    let n = numbers[*p][passage as usize];
                    if n != GONE {
                        places.push(n, times);
                    }
                });
            }
            let stays = !places.bytes.is_empty();
            for (p, _) in found {
                if let Some(word) = words[*p].get_mut(old[*p] as usize)
                    && stays
                {
                    *word = new.words.count;
                }
            }
            if stays {
                let (p, _) = found[0];
                if let Some(n) = pieces[p].counts.get(old[p] as usize) {
                    new.counts.push(*n);
                }
                new.words.push(key, &places.bytes);
            }
            found.iter().for_each(|(p, _)| old[*p] += 1);
        });
        let (mut with, mut packed) = (Vec::new(), Vec::new());
        merge(pieces.iter().map(|p| p.trigrams.walk(0)).collect(), |key, found| {
            with.clear();
            for (p, body) in found {
                each_number(body, |n| with.push(words[*p][n as usize]));
            }
            with.sort_unstable();
            with.dedup();
            with.pop_if(|n| *n == GONE);
            if !with.is_empty() {
                pack_numbers(with.iter().copied(), &mut packed);
                new.trigrams.push(key, &packed);
            }
        });
        new.fit();
        new
    }

    fn fit(&mut self) {
        self.passages.shrink_to_fit();
        self.words.fit();
        self.counts.shrink_to_fit();
        self.trigrams.fit();
        self.vectors.shrink_to_fit();
    }
}

/// Goes through many lists together, in the order of their keys.
fn merge<'a>(mut lists: Vec<Walk<'a>>, mut each: impl FnMut(u64, &[(usize, &'a [u8])])) {
    let mut next: Vec<_> = lists.iter_mut().map(Iterator::next).collect();
    let mut same = Vec::with_capacity(lists.len());
    while let Some(key) = next.iter().flatten().map(|(k, _)| *k).min() {
        same.clear();
        for (i, n) in next.iter_mut().enumerate() {
            if let Some((_, body)) = n.filter(|(k, _)| *k == key) {
                same.push((i, body));
                *n = lists[i].next();
            }
        }
        each(key, &same);
    }
}

/// Reads the text of a file a part at a time, and learns what to find in it.
/// The heavy part of learning a file, apart from the store for it not to wait.
pub struct Reader {
    model: Option<Model>,
    done: Vec<Piece>,
    now: Piece,
    /// Word, passage and how many times, in a single number each.
    entries: Vec<u64>,
    /// The words with variants of this piece.
    words: HashMap<u64, Box<str>>,
    slot: u32,
    waiting: String,
    /// Where `waiting` begins in the whole text.
    from: u64,
    scratch: Vec<u64>,
    lost: bool,
}

/// What was learned from a text.
pub struct Learned {
    pieces: Vec<Piece>,
    /// Also by meaning.
    meaning: bool,
    /// The table of the model could not be read.
    pub(crate) lost: bool,
}

impl Learned {
    /// How many bytes it takes in memory. Together with others, less.
    pub fn memory(&self) -> usize {
        self.pieces.iter().map(Piece::memory).sum()
    }
}

impl Reader {
    /// With a model, also finds by meaning.
    pub fn new(model: Option<&Model>) -> Reader {
        Reader {
            model: model.map(Model::at_hand),
            done: Vec::new(),
            now: Piece::default(),
            entries: Vec::new(),
            words: HashMap::new(),
            slot: 0,
            waiting: String::new(),
            from: 0,
            scratch: Vec::new(),
            lost: false,
        }
    }

    /// Goes on with the text. The parts may be cut anywhere.
    pub fn push(&mut self, mut text: &str) {
        while self.waiting.len() + text.len() >= BLOCK {
            let some = crate::text::cut(text, BLOCK.saturating_sub(self.waiting.len()));
            self.waiting.push_str(some);
            text = &text[some.len()..];
            // At the end of a line or of a word, unless it is far.
            let half = self.waiting.ceil_char_boundary(self.waiting.len() / 2);
            let last = |f: fn(char) -> bool| {
                let end = self.waiting[half..].char_indices().rfind(|(_, c)| f(*c));
                end.map(|(i, c)| half + i + c.len_utf8())
            };
            let end = last(|c| c == '\n').or_else(|| last(char::is_whitespace)).unwrap_or(self.waiting.len());
            self.take(end);
        }
        self.waiting.push_str(text);
    }

    pub fn finish(mut self) -> Learned {
        self.end();
        self.close();
        let meaning = self.model.is_some();
        Learned { pieces: self.done, meaning, lost: self.lost }
    }

    /// Ends this text, for another to begin.
    fn end(&mut self) {
        self.take(self.waiting.len());
        self.from = 0;
    }

    /// Learns the first bytes of what is waiting.
    fn take(&mut self, end: usize) {
        let text = std::mem::take(&mut self.waiting);
        let block = &text[..end];
        // Where the passage begins and ends, and its units.
        let (mut from, mut to, mut units) = (0, 0, 0);
        terms(block, |term, a, b| {
            let pair = a < to || term.chars().count() == 2 && !term.is_ascii();
            let cut = units >= MOST
                || b - from > MOST_BYTES
                || units >= PAGE && block.as_bytes().get(to..a).is_some_and(|gap| gap.contains(&b'\n'));
            if units > 0 && cut {
                self.passage(&block[from..to], from, units);
                units = 0;
            }
            if units == 0 {
                from = a;
            }
            units += if pair { 1 } else { 2 };
            to = b;
            let key = key(term);
            if key >> 39 == 0 {
                self.words.entry(key).or_insert_with(|| term.into());
            }
            self.scratch.push(key);
        });
        if units > 0 {
            self.passage(&block[from..to], from, units);
        }
        self.from += end as u64;
        self.waiting = text;
        self.waiting.drain(..end);
    }

    fn passage(&mut self, text: &str, at: usize, units: u32) {
        let n = self.now.passages.len() as u64;
        let keys = &mut self.scratch;
        self.now.passages.push(Passage {
            place: (self.from + at as u64) << 16 | text.len().min(0xffff) as u64,
            slot: self.slot,
            terms: keys.len() as u16,
            units: units as u16,
        });
        keys.sort_unstable();
        for same in keys.chunk_by(|a, b| a == b) {
            self.entries.push(same[0] << 24 | n << 4 | same.len().min(15) as u64);
        }
        keys.clear();
        if let Some(m) = &self.model {
            let vector = m.embed(text);
            self.lost |= vector.is_none();
            self.now.vectors.push(vector.unwrap_or_else(Vector::none));
        }
        if self.entries.len() >= ENTRIES || self.now.passages.len() >= PASSAGES {
            self.close();
        }
    }

    /// Packs what was read into a piece.
    fn close(&mut self) {
        if self.now.passages.is_empty() {
            return;
        }
        let mut piece = std::mem::take(&mut self.now);
        self.entries.sort_unstable();
        let mut places = Places::default();
        let mut grams: Vec<u64> = Vec::new();
        for same in self.entries.chunk_by(|a, b| a >> 24 == b >> 24) {
            let key = same[0] >> 24;
            places.clear();
            for e in same {
                places.push((e >> 4) as u32 & 0xf_ffff, *e as u32 & 15);
            }
            if let Some(word) = self.words.get(&key) {
                let all = trigrams(word);
                piece.counts.push(all.len() as u8);
                grams.extend(all.iter().map(|g| u64::from(*g) << 32 | u64::from(piece.words.count)));
            }
            piece.words.push(key, &places.bytes);
        }
        grams.sort_unstable();
        let mut packed = Vec::new();
        for same in grams.chunk_by(|a, b| a >> 32 == b >> 32) {
            pack_numbers(same.iter().map(|g| *g as u32), &mut packed);
            piece.trigrams.push(same[0] >> 32, &packed);
        }
        piece.fit();
        self.done.push(piece);
        self.entries.clear();
        self.words.clear();
    }
}

/// What a group of passages is.
#[derive(Clone, PartialEq, Debug)]
pub(crate) enum What {
    /// The text of an object.
    Text(Box<str>),
    /// The name of a file: the note and its position there.
    Name(u32, u32),
    Gone,
}

struct Slot {
    what: What,
    /// How many passages are in the pieces, wanted or not.
    passages: u32,
    meaning: bool,
}

/// Everything learned from files.
#[derive(Default)]
pub(crate) struct Files {
    pieces: Vec<Piece>,
    slots: Vec<Slot>,
    free: Vec<u32>,
    texts: HashMap<Box<str>, u32>,
    /// The slots with the names of the files of each note.
    names: HashMap<u32, Vec<u32>>,
}

impl Files {
    pub fn memory(&self) -> usize {
        let slots = self.slots.capacity() * size_of::<Slot>();
        // A text is known by 49 bytes, twice, and its place in the table.
        self.pieces.iter().map(Piece::memory).sum::<usize>() + slots + self.texts.len() * 130
    }

    /// Whether the text of this object was learned, and if also by meaning.
    pub fn knows(&self, object: &str) -> Option<bool> {
        self.texts.get(object).map(|s| self.slots[*s as usize].meaning)
    }

    fn slot(&mut self, what: What, meaning: bool) -> u32 {
        let slot = Slot { what, passages: 0, meaning };
        if let Some(n) = self.free.pop() {
            self.slots[n as usize] = slot;
            return n;
        }
        self.slots.push(slot);
        self.slots.len() as u32 - 1
    }

    /// Takes in the text of an object, in place of what was known of it.
    pub fn learn(&mut self, object: &str, mut learned: Learned) {
        self.forget(object);
        let slot = self.slot(What::Text(object.into()), learned.meaning);
        self.texts.insert(object.into(), slot);
        learned.pieces.iter_mut().flat_map(|p| &mut p.passages).for_each(|p| p.slot = slot);
        self.add(learned.pieces);
    }

    pub fn forget(&mut self, object: &str) {
        if let Some(slot) = self.texts.remove(object) {
            self.remove(&[slot]);
        }
    }

    /// Learns the names of the files of these notes. Says whether it could.
    pub fn name<'a>(
        &mut self,
        model: Option<&Model>,
        notes: impl Iterator<Item = (u32, &'a [crate::Attached])>,
    ) -> bool {
        let mut reader = None;
        for (doc, files) in notes.filter(|(_, f)| !f.is_empty()) {
            let reader = reader.get_or_insert_with(|| Reader::new(model));
            let mut slots = Vec::with_capacity(files.len());
            for (f, i) in files.iter().zip(0..) {
                reader.slot = self.slot(What::Name(doc, i), model.is_some());
                slots.push(reader.slot);
                reader.push(&f.name);
                reader.end();
            }
            self.names.insert(doc, slots);
        }
        let Some(learned) = reader.map(Reader::finish) else { return true };
        self.add(learned.pieces);
        !learned.lost
    }

    /// The names of files of notes that are gone.
    pub fn unname(&mut self, docs: &[u32]) {
        let slots: Vec<u32> = docs.iter().filter_map(|d| self.names.remove(d)).flatten().collect();
        self.remove(&slots);
    }

    /// Back to only words.
    pub fn unlearn(&mut self) {
        self.pieces.iter_mut().for_each(|p| p.vectors = Vec::new());
        self.slots.iter_mut().for_each(|s| s.meaning = false);
    }

    fn remove(&mut self, slots: &[u32]) {
        for s in slots {
            self.slots[*s as usize].what = What::Gone;
            if self.slots[*s as usize].passages == 0 {
                self.free.push(*s);
            }
        }
        if slots.iter().all(|s| self.slots[*s as usize].passages == 0) {
            return;
        }
        for i in (0..self.pieces.len()).rev() {
            let p = &mut self.pieces[i];
            p.gone = p.passages.iter().filter(|p| self.slots[p.slot as usize].what == What::Gone).count();
            if p.gone * 2 > p.passages.len() {
                let old = vec![self.pieces.swap_remove(i)];
                let new = self.join(old);
                self.pieces.extend(Some(new).filter(|p| !p.passages.is_empty()));
            }
        }
    }

    fn add(&mut self, pieces: Vec<Piece>) {
        for p in pieces.iter().flat_map(|p| &p.passages) {
            self.slots[p.slot as usize].passages += 1;
        }
        self.pieces.extend(pieces);
        // Those of each size, which goes from four to four times.
        loop {
            let mut sizes: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
            for (i, p) in self.pieces.iter().enumerate().filter(|(_, p)| p.size() < MAX_PIECE / SAME_SIZE) {
                sizes.entry(p.size().max(1).ilog2() / 2).or_default().push(i);
            }
            let Some((_, mut some)) = sizes.into_iter().find(|(_, s)| s.len() >= SAME_SIZE) else { return };
            some.truncate(SAME_SIZE);
            let old = some.iter().rev().map(|i| self.pieces.swap_remove(*i)).collect();
            let new = self.join(old);
            self.pieces.extend(Some(new).filter(|p| !p.passages.is_empty()));
        }
    }

    fn join(&mut self, old: Vec<Piece>) -> Piece {
        let slots = &mut self.slots;
        for p in old.iter().flat_map(|p| &p.passages) {
            let s = &mut slots[p.slot as usize];
            if s.what == What::Gone {
                s.passages -= 1;
                if s.passages == 0 {
                    self.free.push(p.slot);
                }
            }
        }
        // A free slot is still gone, so none of its passages stays.
        Piece::join(old, |s| slots[s as usize].what != What::Gone)
    }
}

/// Who shows each group of passages: the notes that the client may see, and the
/// position of the file in each.
pub(crate) struct Seen {
    ends: Vec<u32>,
    notes: Vec<(u32, u32)>,
}

impl Seen {
    fn of(&self, slot: u32) -> &[(u32, u32)] {
        let from = slot.checked_sub(1).map_or(0, |s| self.ends[s as usize]);
        &self.notes[from as usize..self.ends[slot as usize] as usize]
    }
}

/// What was found in a passage.
#[derive(Clone)]
pub(crate) struct Scored {
    slot: u32,
    place: std::ops::Range<u64>,
    score: f32,
    coverage: f32,
    words: u64,
    close: f32,
}

/// Something found in a file of a note.
pub(crate) struct Inside {
    pub doc: u32,
    pub file: u32,
    /// Empty when it was the name.
    pub place: std::ops::Range<u64>,
    pub score: f32,
    pub coverage: f32,
    pub close: f32,
}

/// What files say about a question.
pub(crate) struct Answers {
    seen: Seen,
    all: Vec<Scored>,
    /// How much of the question each word is, here and in the notes.
    shares: Vec<f32>,
    note_shares: Vec<f32>,
    /// How many notes the files that may be seen count as.
    pub notes: f32,
}

impl Files {
    /// Who may see what. Nothing when it is nothing at all.
    pub fn seen<'a>(&self, citing: impl Fn(&str) -> &'a [(u32, u32)], visible: impl Fn(u32) -> bool) -> Option<Seen> {
        let mut seen = Seen { ends: Vec::with_capacity(self.slots.len()), notes: Vec::new() };
        for s in &self.slots {
            match &s.what {
                What::Text(object) => seen.notes.extend(citing(object).iter().filter(|(doc, _)| visible(*doc))),
                What::Name(doc, i) => seen.notes.extend(visible(*doc).then_some((*doc, *i))),
                What::Gone => {}
            }
            seen.ends.push(seen.notes.len() as u32);
        }
        (!seen.notes.is_empty()).then_some(seen)
    }

    /// Compares a question with all that may be seen. `near` is the same
    /// question by its meaning, and learns what is usual here.
    pub fn ask(&self, question: &Question, notes: &Index, seen: Seen, mut near: Option<&mut Near>) -> Answers {
        // What each passage counts as, or nothing if it may not be seen.
        let weights: Vec<f32> = (0..self.slots.len() as u32)
            .map(|s| if seen.of(s).is_empty() { 0.0 } else { self.slots[s as usize].passages as f32 })
            .map(|n| if n > 0.0 { AS_NOTES.min(n) / n } else { 0.0 })
            .collect();
        let as_notes = weights.iter().zip(&self.slots).map(|(w, s)| w * s.passages as f32).sum::<f32>();
        let total = notes.len() as f32 + as_notes;
        let idf = |count: f32| (1.0 + (total - count + 0.5).max(0.0) / (count + 0.5)).ln();

        let most = self.pieces.iter().map(|p| p.counts.len()).max().unwrap_or(0);
        let mut shared = vec![0u8; most];
        // For each word, its rarity and the variants: where they are, how close
        // they are and how rare.
        type Variant<'a> = (Vec<(usize, &'a [u8])>, f32, f32);
        let mut words: Vec<(f32, Vec<Variant>)> = Vec::new();
        for w in &question.0 {
            let in_notes: HashMap<u64, u32> = w
                .variants
                .iter()
                .map(|(id, _)| {
                    let (word, count) = notes.word(*id);
                    (key(word), count)
                })
                .collect();
            let exact = key(&w.word);
            let look = |key: u64| {
                let found = self.pieces.iter().enumerate().filter_map(|(i, p)| Some((i, p.words.get(key)?)));
                let places: Vec<(usize, &[u8])> = found.collect();
                let mut count = 0.0;
                for (i, body) in &places {
                    let passages = &self.pieces[*i].passages;
                    each_place(body, |p, _| count += weights[passages[p as usize].slot as usize]);
                }
                (places, count, count + in_notes.get(&key).copied().unwrap_or(0) as f32)
            };
            let (places, here, count) = look(exact);
            // A word never seen counts half, as in the notes.
            let rarity = if count > 0.0 { idf(count) } else { idf(0.0) * 0.5 };
            let mut variants = Vec::new();
            if here > 0.0 {
                variants.push((places, 1.0, rarity));
            }
            let mut others = 0;
            for (key, closeness) in self.similar(&w.word, exact, &mut shared) {
                // What may not be seen does not take the place of another.
                let (places, here, count) = look(key);
                if here > 0.0 {
                    variants.push((places, closeness, idf(count).min(rarity)));
                    others += 1;
                    if others == MAX_SIMILAR {
                        break;
                    }
                }
            }
            words.push((rarity, variants));
        }

        let shares: Vec<f32> = words.iter().zip(&question.0).map(|((idf, _), w)| idf * w.gain).collect();
        let note_shares: Vec<f32> = question.0.iter().map(|w| w.share).collect();
        let whole: f32 = shares.iter().sum();
        // With files there is more to tell words apart, and the scores grow.
        // They must mean the same as those of the notes.
        let same = if whole > 0.0 { (note_shares.iter().sum::<f32>() / whole).min(1.0) } else { 0.0 };
        let average = notes.average();

        #[derive(Clone, Copy, Default)]
        struct Score {
            score: f32,
            cover: f32,
            words: u64,
            best_score: f32,
            best_cover: f32,
        }
        let mut all = Vec::new();
        for (i, piece) in self.pieces.iter().enumerate() {
            let mut scores = vec![Score::default(); piece.passages.len()];
            for (n, (_, variants)) in words.iter().enumerate() {
                let gain = question.0[n].gain;
                for (places, closeness, rarity) in variants {
                    let Some((_, body)) = places.iter().find(|(p, _)| *p == i) else { continue };
                    let (worth, cover) = (rarity * closeness * gain * same, shares[n] * closeness);
                    each_place(body, |at, times| {
                        let p = &piece.passages[at as usize];
                        if weights[p.slot as usize] == 0.0 {
                            return;
                        }
                        // A short one is as short as a note, and a full page is
                        // as long as usual.
                        let length = (f32::from(p.units) / PAGE as f32).max((f32::from(p.terms) / average).min(1.0));
                        let tf = times as f32;
                        let score = worth * tf * (K1 + 1.0) / (tf + K1 * (1.0 - B + B * length));
                        let s = &mut scores[at as usize];
                        if s.words >> n & 1 == 0 {
                            s.words |= 1 << n;
                            (s.best_score, s.best_cover) = (0.0, 0.0);
                        }
                        if score > s.best_score {
                            s.score += score - s.best_score;
                            s.best_score = score;
                        }
                        if cover > s.best_cover {
                            s.cover += cover - s.best_cover;
                            s.best_cover = cover;
                        }
                    });
                }
            }
            for (at, (p, s)) in piece.passages.iter().zip(&scores).enumerate() {
                let weight = weights[p.slot as usize];
                if weight == 0.0 {
                    continue;
                }
                let vector = piece.vectors.get(at).filter(|v| !v.is_none());
                let close = near.as_mut().zip(vector).map(|(near, v)| {
                    let close = near.question().closeness(v);
                    near.add_passage(close, weight);
                    close
                });
                if s.words != 0 || close.is_some() {
                    all.push(Scored {
                        slot: p.slot,
                        place: p.place(),
                        score: s.score * LESS,
                        coverage: if whole > 0.0 { s.cover / whole } else { 0.0 },
                        words: s.words,
                        close: close.unwrap_or(0.0),
                    });
                }
            }
        }
        Answers { seen, all, shares, note_shares, notes: as_notes }
    }

    /// Words of the files written almost like this one, the closest first.
    /// `shared` has enough zeros, and is given back the same way.
    fn similar(&self, word: &str, exact: u64, shared: &mut [u8]) -> Vec<(u64, f32)> {
        if !has_variants(word) {
            return Vec::new();
        }
        let mine = trigrams(word);
        let (mut close, mut touched) = (Vec::new(), Vec::new());
        for p in &self.pieces {
            for body in mine.iter().filter_map(|g| p.trigrams.get((*g).into())) {
                each_number(body, |w| {
                    let n = &mut shared[w as usize];
                    if *n == 0 {
                        touched.push(w);
                    }
                    *n += 1;
                });
            }
            for w in touched.drain(..) {
                let n = f32::from(std::mem::take(&mut shared[w as usize]));
                let share = 2.0 * n / (mine.len() as f32 + f32::from(p.counts[w as usize]));
                if share >= SIMILAR {
                    close.push((p.words.key(w), share * share));
                }
            }
        }
        close.retain(|(k, _)| *k != exact);
        close.sort_unstable_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        close.dedup_by_key(|(k, _)| *k);
        close
    }
}

impl Answers {
    /// What was found for each note that may be seen. `own` is what its own
    /// text has of the question: the score and the words. A passage is read
    /// with the note and the name of the file, so what they say counts too.
    pub fn each(&self, files: &Files, own: impl Fn(u32) -> Option<(f32, u64)>, mut found: impl FnMut(Inside)) {
        let part = |words: u64, shares: &[f32]| -> f32 {
            shares.iter().enumerate().filter(|(i, _)| words >> i & 1 == 1).map(|(_, s)| s).sum()
        };
        let (whole, note_whole) = (part(u64::MAX, &self.shares), part(u64::MAX, &self.note_shares));
        let is_name = |s: &Scored| matches!(files.slots[s.slot as usize].what, What::Name(..));
        let names: HashMap<(u32, u32), &Scored> =
            self.all.iter().filter(|s| s.words != 0 && is_name(s)).map(|s| (self.seen.of(s.slot)[0], s)).collect();
        for s in &self.all {
            let name = is_name(s);
            for (doc, file) in self.seen.of(s.slot) {
                let (mut score, mut coverage, mut words) = (s.score, s.coverage, s.words);
                let found_any = words != 0;
                let mut around = |more: f32, theirs: u64, shares: &[f32], whole: f32| {
                    let new = part(theirs & !words, shares);
                    if new > 0.0 {
                        score += AROUND * more * new / part(theirs, shares);
                        coverage += new / whole;
                        words |= theirs;
                    }
                };
                if found_any {
                    if let Some((score, theirs)) = own(*doc) {
                        around(score, theirs, &self.note_shares, note_whole);
                    }
                    if let Some(n) = names.get(&(*doc, *file)).filter(|_| !name) {
                        around(n.score, n.words, &self.shares, whole);
                    }
                }
                let place = if name { 0..0 } else { s.place.clone() };
                let coverage = coverage.min(1.0);
                found(Inside { doc: *doc, file: *file, place, score, coverage, close: s.close });
            }
        }
    }
}

/// The stretch of `text`, of up to `max` bytes, with the best words of a
/// question, and how much of the question the whole text has.
pub(crate) fn excerpt<'a>(question: &Question, text: &'a str, max: usize) -> (&'a str, f32) {
    let wanted: Vec<(Vec<u32>, usize)> = question
        .0
        .iter()
        .map(|w| if has_variants(&w.word) { trigrams(&w.word) } else { Vec::new() })
        .map(|t| (t.clone(), t.len()))
        .collect();
    // The same words come many times.
    let mut known: HashMap<Box<str>, Option<(f32, usize)>> = HashMap::new();
    let (mut places, mut covers) = (Vec::new(), vec![0f32; question.0.len()]);
    terms(text, |t, from, to| {
        let compare = || {
            let mine = if has_variants(t) && t.len() <= MAX_VARIED { trigrams(t) } else { Vec::new() };
            let close = |(i, w): (usize, &crate::index::Wanted)| {
                let (theirs, count) = &wanted[i];
                let both = mine.iter().filter(|g| theirs.binary_search(g).is_ok()).count();
                let share = 2.0 * both as f32 / (mine.len() + count).max(1) as f32;
                let closeness = if w.word == t { 1.0 } else { share * share };
                (w.word == t || share >= SIMILAR).then_some((closeness, i))
            };
            let all = question.0.iter().enumerate().filter_map(close);
            all.max_by(|a, b| (a.0 * question.0[a.1].idf).total_cmp(&(b.0 * question.0[b.1].idf)))
        };
        let found = match known.get(t) {
            Some(f) => *f,
            None => *known.entry(t.into()).or_insert_with(compare),
        };
        if let Some((closeness, i)) = found {
            covers[i] = covers[i].max(closeness);
            places.push((from, to, question.0[i].idf * closeness, i));
        }
    });
    let whole: f32 = question.0.iter().map(|w| w.share).sum();
    let found: f32 = question.0.iter().zip(&covers).map(|(w, c)| w.share * c).sum();
    (window(text, &places, max, true), if whole > 0.0 { found / whole } else { 0.0 })
}
