//! Finds text by what it means, in the same language or in another.
//!
//! The model is a table with a vector for each piece of a word. The vector of a
//! text is the average of its pieces, and two texts are as close as the angle
//! between their vectors. Like the index, the vectors exist only in memory:
//! whoever read them could guess what the notes say.
//!
//! The figures here were measured in study 008 over many languages and none
//! depends on which one it is.

#[cfg(test)]
mod tests;
mod vocabulary;

use crate::index::{Hit, Question};
use crate::json::Json;
pub use vocabulary::{Token, Vocabulary};

/// How many numbers a vector has.
pub const DIM: usize = 256;
/// A long note is many subjects, and their average is none of them. So it is
/// compared in parts of up to this many pieces of words, and the closest speaks
/// for it.
const PART: usize = 128;
/// What being as close as possible adds to a score in which the best answer by
/// words has up to 1.
const WEIGHT: f32 = 0.5;
/// How much closer than usual a note is when it may be an answer with none of
/// the words, and when it surely is.
const NEAR: f32 = 0.25;
const VERY_NEAR: f32 = 0.4;
/// How close a note and a question are with nothing in common, and how many
/// notes that guess counts as: with few, their average says little.
const USUAL: (f32, f32) = (0.05, 20.0);

type Row = [i8; DIM];

/// Where the table of the model is. Most of it is never needed, so it may stay
/// on the disk.
pub trait Rows: Send + Sync {
    /// Reads one row, or says that it could not.
    fn read(&self, n: u32, row: &mut Row) -> bool;
}

/// The whole table in memory, to go through many notes.
pub struct Loaded {
    bytes: Vec<u8>,
    from: usize,
}

impl Loaded {
    /// `bytes` is the whole file and `from` is where the table begins.
    pub fn new(bytes: Vec<u8>, from: u64) -> Loaded {
        Loaded { bytes, from: from as usize }
    }
}

impl Rows for Loaded {
    fn read(&self, n: u32, row: &mut Row) -> bool {
        let at = (n as usize).checked_mul(DIM).and_then(|i| i.checked_add(self.from));
        let bytes = at.and_then(|i| self.bytes.get(i..i.checked_add(DIM)?));
        bytes.map(|b| row.iter_mut().zip(b).for_each(|(r, b)| *r = *b as i8)).is_some()
    }
}

/// Where the table begins in a `.safetensors` file of `size` bytes, and how many
/// rows it has, from the first bytes of the file.
pub fn table(head: &[u8], size: u64) -> Result<(u64, u32), String> {
    let wrong = || "not a table of the kind that we know".to_string();
    let (length, rest) = head.split_first_chunk::<8>().ok_or_else(wrong)?;
    let length = u64::from_le_bytes(*length);
    let text = usize::try_from(length).ok().and_then(|n| rest.get(..n)).ok_or_else(wrong)?;
    let j = Json::parse(std::str::from_utf8(text).map_err(|_| wrong())?)?;
    let t = j.get("embeddings").ok_or_else(wrong)?;
    let pair = |k: &str| match t.get(k).and_then(Json::arr) {
        Some([a, b]) => Some((a.int()?, b.int()?)),
        _ => None,
    };
    let (rows, width) = pair("shape").ok_or_else(wrong)?;
    let (from, to) = pair("data_offsets").ok_or_else(wrong)?;
    let fits = rows.checked_mul(width).is_some_and(|n| to.checked_sub(from) == Some(n))
        && (8 + length).checked_add(to).is_some_and(|end| end <= size);
    if t.get("dtype").and_then(Json::str) != Some("I8") || width != DIM as u64 || !fits {
        return Err(wrong());
    }
    Ok((8 + length + from, rows.try_into().map_err(|_| wrong())?))
}

pub struct Model {
    vocabulary: Vocabulary,
    rows: Box<dyn Rows>,
}

impl Model {
    /// `count` is how many rows the table has.
    pub fn new(vocabulary: Vocabulary, rows: Box<dyn Rows>, count: u32) -> Result<Model, String> {
        if vocabulary.len() > count as usize {
            return Err("the vocabulary and the table are not of the same model".into());
        }
        Ok(Model { vocabulary, rows })
    }

    /// Goes on reading the same table from another place.
    pub fn read_from(&mut self, rows: Box<dyn Rows>) {
        self.rows = rows;
    }

    fn vector(&self, tokens: &[Token]) -> Option<Vector> {
        self.sum(tokens).map(|s| Vector::new(&s))
    }

    /// Adds the rows of these pieces. Nothing when the table cannot be read.
    fn sum(&self, tokens: &[Token]) -> Option<[i32; DIM]> {
        let (mut sum, mut row) = ([0i32; DIM], [0; DIM]);
        for t in tokens {
            if !self.rows.read(t.piece, &mut row) {
                return None;
            }
            sum.iter_mut().zip(&row).for_each(|(s, r)| *s += i32::from(*r));
        }
        Some(sum)
    }

    /// The vector of a text taken as one. Nothing when the table cannot be read.
    pub fn embed(&self, text: &str) -> Option<Vector> {
        self.vector(&self.vocabulary.tokens(text))
    }

    /// How much a word says, in any language: little for `the` or `где`, and
    /// more for a name or a thing. It is the length of its vector, because the
    /// model was trained with the common pieces short.
    fn says(&self, word: &str) -> Option<f32> {
        let sum = self.sum(&self.vocabulary.tokens(word))?;
        Some(sum.iter().map(|n| (*n as f32).powi(2)).sum::<f32>().sqrt())
    }

    /// The parts of a note, each with the place where it is.
    fn parts(&self, text: &str) -> Option<Vec<(Part, Vector)>> {
        let tokens = self.vocabulary.tokens(text);
        let (count, mut from) = (tokens.len().div_ceil(PART), 0);
        let mut out = Vec::with_capacity(count);
        for i in 1..=count {
            let mut to = tokens.len() * i / count;
            // Not in the middle of a word, unless it is endless.
            to += tokens[to..].iter().take(PART).position(|t| t.begins).unwrap_or(0);
            if let [first, .., last] | [first @ last] = &tokens[from.min(to)..to] {
                out.push((Part { doc: NONE, from: first.from, to: last.to }, self.vector(&tokens[from..to])?));
            }
            from = from.max(to);
        }
        Some(out)
    }
}

/// A direction. Kept in 8 bits, which changes an angle by less than 0.01.
#[derive(Clone)]
pub struct Vector {
    row: Row,
    /// One over the length, or zero for a text without anything known.
    scale: f32,
}

impl Vector {
    fn new(sum: &[i32; DIM]) -> Vector {
        let most = sum.iter().map(|n| n.unsigned_abs()).max().unwrap_or(0).max(1) as f32;
        let row = sum.map(|n| (n as f32 * 127.0 / most).round() as i8);
        let length = row.iter().map(|n| i32::from(*n) * i32::from(*n)).sum::<i32>() as f32;
        Vector { row, scale: if length > 0.0 { length.sqrt().recip() } else { 0.0 } }
    }

    /// From -1 to 1, and 1 is the same direction.
    pub fn closeness(&self, other: &Vector) -> f32 {
        let dot: i32 = self.row.iter().zip(&other.row).map(|(a, b)| i32::from(i16::from(*a) * i16::from(*b))).sum();
        dot as f32 * self.scale * other.scale
    }
}

const NONE: u32 = u32::MAX;

/// A stretch of a note, in bytes.
#[derive(Clone, Copy)]
struct Part {
    doc: u32,
    from: u32,
    to: u32,
}

/// The vectors of the notes, by the same numbers as in the index.
pub struct Meanings {
    model: Model,
    parts: Vec<Part>,
    vectors: Vec<Vector>,
    /// Places left by notes that are gone.
    free: Vec<u32>,
}

/// How close each note is to a question. Only has those that may be seen.
pub struct Near {
    question: Vector,
    /// How close, in which part, and the weight of the note.
    docs: Vec<Option<(f32, u32, f32)>>,
    usual: f32,
}

impl Meanings {
    /// Learns what these notes mean, sharing the work among the processors.
    /// Nothing when the table cannot be read.
    pub fn new(model: Model, docs: &[(u32, &str)]) -> Option<Meanings> {
        let workers = std::thread::available_parallelism().map_or(1, |n| n.get()).min(8);
        let size = docs.len().div_ceil(workers).clamp(1, 256);
        let next = std::sync::atomic::AtomicUsize::new(0);
        let mut pieces: Vec<(usize, Vec<(Part, Vector)>)> = std::thread::scope(|scope| {
            // Notes have very different sizes, so each takes the next few.
            let work = || {
                let mut done = Vec::new();
                loop {
                    let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some(some) = docs.chunks(size).nth(i) else { return Some(done) };
                    let mut parts = Vec::new();
                    for (doc, text) in some {
                        parts.extend(model.parts(text)?.into_iter().map(|(p, v)| (Part { doc: *doc, ..p }, v)));
                    }
                    done.push((i, parts));
                }
            };
            let workers: Vec<_> = (0..workers).map(|_| scope.spawn(work)).collect();
            let done: Option<Vec<_>> = workers.into_iter().map(|w| w.join().expect("it does not panic")).collect();
            done.map(|d| d.into_iter().flatten().collect())
        })?;
        pieces.sort_unstable_by_key(|(i, _)| *i);
        let count = pieces.iter().map(|(_, p)| p.len()).sum();
        let (mut parts, mut vectors) = (Vec::with_capacity(count), Vec::with_capacity(count));
        for (part, vector) in pieces.into_iter().flat_map(|(_, p)| p) {
            parts.push(part);
            vectors.push(vector);
        }
        Some(Meanings { model, parts, vectors, free: Vec::new() })
    }

    /// Goes on reading the same table from another place.
    pub fn read_from(&mut self, rows: Box<dyn Rows>) {
        self.model.read_from(rows);
    }

    /// Learns one more note, or says that the table cannot be read.
    pub fn add(&mut self, doc: u32, text: &str) -> bool {
        let Some(parts) = self.model.parts(text) else { return false };
        for (part, vector) in parts {
            let part = Part { doc, ..part };
            if let Some(i) = self.free.pop() {
                (self.parts[i as usize], self.vectors[i as usize]) = (part, vector);
            } else {
                self.parts.push(part);
                self.vectors.push(vector);
            }
        }
        true
    }

    pub fn remove(&mut self, doc: u32) {
        for (i, p) in self.parts.iter_mut().enumerate().filter(|(_, p)| p.doc == doc) {
            p.doc = NONE;
            self.vectors[i] = Vector { row: [0; DIM], scale: 0.0 };
            self.free.push(i as u32);
        }
    }

    /// Compares a question with each of `count` notes. `weight` multiplies the
    /// score of each one, or leaves it out, and what is left out changes
    /// nothing in the others. Nothing when the table cannot be read.
    pub fn near(&self, question: &str, count: usize, weight: impl Fn(u32) -> Option<f32>) -> Option<Near> {
        let question = self.model.embed(question)?;
        let mut docs: Vec<_> = (0..count as u32).map(|d| weight(d).map(|w| (f32::MIN, 0, w))).collect();
        for (i, (p, v)) in self.parts.iter().zip(&self.vectors).enumerate() {
            if let Some(Some(best)) = docs.get_mut(p.doc as usize) {
                let c = question.closeness(v);
                if c > best.0 {
                    (best.0, best.1) = (c, i as u32);
                }
            }
        }
        // Those without text, such as the ones that only have figures.
        docs.iter_mut().for_each(|d| *d = d.filter(|d| d.0 > f32::MIN));
        let (sum, n) = docs.iter().flatten().fold((0.0, 0.0), |(s, n), d| (s + d.0, n + 1.0));
        Some(Near { question, usual: (sum + USUAL.0 * USUAL.1) / (n + USUAL.1), docs })
    }

    /// Makes a search by words depend on what each one says, so that finding
    /// only the little words of a question counts for little.
    pub fn weigh(&self, question: &mut Question, text: &str) {
        question.weigh(text, |word| self.model.says(word).unwrap_or(1.0).max(1.0));
    }

    /// The stretch of a note, of up to `max` bytes, that is closest to the
    /// question.
    pub fn excerpt<'a>(&self, near: &Near, doc: u32, text: &'a str, max: usize) -> Option<&'a str> {
        if text.len() <= max {
            return Some(text);
        }
        let (_, part, _) = (*near.docs.get(doc as usize)?)?;
        let part = self.parts.get(part as usize)?;
        let text = text.get(part.from as usize..)?;
        // With what comes after, for the last words to have company.
        let text = crate::text::cut(text, (part.to - part.from) as usize + max);
        let tokens = self.model.vocabulary.tokens(text);
        let mut rows = vec![[0; DIM]; tokens.len()];
        if !tokens.iter().zip(&mut rows).all(|(t, r)| self.model.rows.read(t.piece, r)) {
            return None;
        }
        let (mut sum, mut to, mut best) = ([0i32; DIM], 0, None);
        for (from, first) in tokens.iter().enumerate() {
            while to < tokens.len() && (tokens[to].to - first.from) as usize <= max {
                sum.iter_mut().zip(&rows[to]).for_each(|(s, r)| *s += i32::from(*r));
                to += 1;
            }
            if to <= from {
                // Not even one fits.
                to = from + 1;
                continue;
            }
            if first.begins && tokens.get(to).is_none_or(|t| t.begins) {
                let c = near.question.closeness(&Vector::new(&sum));
                if best.as_ref().is_none_or(|(b, _)| c > *b) {
                    best = Some((c, &text[first.from as usize..tokens[to - 1].to as usize]));
                }
                if to == tokens.len() {
                    // From here on they only get shorter.
                    break;
                }
            }
            sum.iter_mut().zip(&rows[from]).for_each(|(s, r)| *s -= i32::from(*r));
        }
        best.map(|(_, piece)| piece)
    }
}

impl Near {
    /// Joins what was found by words with what is close in meaning.
    ///
    /// The words weigh as much as the part of the question that they found, so
    /// a name or a number still decides, and a question in another language,
    /// of which the words find almost nothing, is left to the meaning. Even
    /// more so when some note is surely close: then the few words in common
    /// are only the notes in the language of the question.
    pub fn join(&self, hits: Vec<Hit>) -> Vec<Hit> {
        let most = hits.iter().map(|h| h.score).fold(0.0, f32::max);
        let covered = hits.iter().map(|h| h.coverage).fold(0.0, f32::max);
        let top = self.docs.iter().flatten().map(|d| d.0).fold(0.0, f32::max);
        let sure = ((top - self.usual - NEAR) / (VERY_NEAR - NEAR)).clamp(0.0, 1.0);
        let share = if most > 0.0 { covered.powf(1.0 + sure) / most } else { 0.0 };
        let mut all: Vec<Option<Hit>> = Vec::new();
        for (d, doc) in self.docs.iter().zip(0..) {
            all.push(d.map(|(close, _, weight)| Hit { doc, score: WEIGHT * close * weight, coverage: 0.0 }));
        }
        for h in hits {
            if let Some(place) = all.get_mut(h.doc as usize) {
                let (close, _, weight) = self.docs[h.doc as usize].unwrap_or((0.0, 0, 1.0));
                // One with all the words is as close as can be.
                let close = close + (1.0 - close) * h.coverage.min(1.0).powi(2);
                *place = Some(Hit { score: h.score * share + WEIGHT * close * weight, ..h });
            }
        }
        all.into_iter().flatten().collect()
    }

    /// How much closer than usual a note is.
    fn more(&self, doc: u32) -> f32 {
        let d = self.docs.get(doc as usize).copied().flatten();
        d.map_or(0.0, |(close, ..)| close - self.usual)
    }

    /// Whether its meaning alone makes it an answer.
    pub fn is_near(&self, doc: u32) -> bool {
        self.more(doc) >= NEAR
    }

    /// Whether it makes it a good one.
    pub fn is_very_near(&self, doc: u32) -> bool {
        self.more(doc) >= VERY_NEAR
    }
}
