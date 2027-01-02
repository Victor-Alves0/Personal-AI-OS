//! Finds text by words, tolerating typos and inflections.
//!
//! BM25 over an inverted index kept only in memory. Similar words are found by
//! comparing character trigrams of the *vocabulary*, not of every text: the
//! tolerance costs a few megabytes instead of hundreds.

use crate::text::terms;
use std::collections::HashMap;

pub(crate) const K1: f32 = 1.2;
pub(crate) const B: f32 = 0.75;
/// Share of trigrams two words must have in common to count as similar.
pub(crate) const SIMILAR: f32 = 0.5;
pub(crate) const MAX_SIMILAR: usize = 8;

/// Documents and how often the term appears, in increasing order, packed.
#[derive(Default)]
struct Postings {
    bytes: Vec<u8>,
    last: u32,
    count: u32,
}

impl Postings {
    fn push(&mut self, doc: u32, times: u32) {
        let gap = doc - self.last;
        // The lowest bit says that the term appears once, the usual case.
        write_varint(&mut self.bytes, (gap as u64) << 1 | u64::from(times > 1));
        if times > 1 {
            write_varint(&mut self.bytes, times as u64);
        }
        self.last = doc;
        self.count += 1;
    }

    /// Only the first document needs rewriting: the others are distances.
    fn join(&mut self, other: Postings, base: u32) {
        let mut i = 0;
        let n = read_varint(&other.bytes, &mut i);
        let first = base + (n >> 1) as u32;
        write_varint(&mut self.bytes, ((first - self.last) as u64) << 1 | n & 1);
        self.bytes.extend_from_slice(&other.bytes[i..]);
        self.last = base + other.last;
        self.count += other.count;
    }

    fn each(&self, mut f: impl FnMut(u32, u32)) {
        let (mut i, mut doc) = (0, 0u32);
        while i < self.bytes.len() {
            let n = read_varint(&self.bytes, &mut i);
            doc += (n >> 1) as u32;
            let times = if n & 1 == 1 { read_varint(&self.bytes, &mut i) as u32 } else { 1 };
            f(doc, times);
        }
    }
}

pub(crate) fn write_varint(out: &mut Vec<u8>, mut n: u64) {
    while n >= 0x80 {
        out.push(n as u8 | 0x80);
        n >>= 7;
    }
    out.push(n as u8);
}

pub(crate) fn read_varint(bytes: &[u8], i: &mut usize) -> u64 {
    let (mut n, mut shift) = (0, 0);
    loop {
        let b = bytes[*i];
        *i += 1;
        n |= ((b & 0x7f) as u64) << shift;
        if b < 0x80 {
            return n;
        }
        shift += 7;
    }
}

#[derive(Default)]
pub struct Index {
    ids: HashMap<Box<str>, u32>,
    words: Vec<(Box<str>, Postings)>,
    /// Number of terms of each document; zero once removed.
    lengths: Vec<u32>,
    live: u32,
    total: u64,
    /// Words that contain each trigram. Built on the first search that needs it.
    trigrams: HashMap<u32, Vec<u32>>,
    /// How many trigrams each word has. Zero for words without variants.
    trigram_counts: Vec<u8>,
    scratch: Vec<u32>,
}

pub struct Hit {
    pub doc: u32,
    pub score: f32,
    /// From 0 to 1: how much of the question, weighted by rarity, was found.
    pub coverage: f32,
    /// Which words of the question, one bit for each.
    pub words: u64,
}

/// The first `limit` by score. Ties go to the newest.
pub fn best(mut hits: Vec<Hit>, limit: usize) -> Vec<Hit> {
    let order = |a: &Hit, b: &Hit| b.score.total_cmp(&a.score).then(b.doc.cmp(&a.doc));
    if hits.len() > limit && limit > 0 {
        hits.select_nth_unstable_by(limit - 1, order);
    }
    hits.truncate(limit);
    hits.sort_by(order);
    hits
}

/// A question already compared with the vocabulary.
pub struct Question(pub(crate) Vec<Wanted>);

impl Question {
    /// Multiplies what each word is worth by something else that tells it,
    /// besides its rarity.
    pub fn weigh(&mut self, text: &str, weight: impl Fn(&str) -> f32) {
        for w in &mut self.0 {
            w.gain = text.get(w.place.clone()).map_or(1.0, &weight);
            w.share *= w.gain;
        }
    }
}

/// A word to look for, with the variants found in the vocabulary.
pub(crate) struct Wanted {
    pub word: String,
    /// Rarity of the word. Rare words say more.
    pub idf: f32,
    /// How much of the question it is, for the coverage.
    pub share: f32,
    /// What multiplies its score.
    pub gain: f32,
    /// Where it is in the question.
    pub place: std::ops::Range<usize>,
    pub variants: Vec<(u32, f32)>,
}

impl Index {
    /// Adds the next document and returns its number.
    pub fn add<'a>(&mut self, parts: impl IntoIterator<Item = &'a str>) -> u32 {
        let doc = self.lengths.len() as u32;
        let mut found = std::mem::take(&mut self.scratch);
        found.clear();
        for part in parts {
            terms(part, |t, _, _| {
                found.push(match self.ids.get(t) {
                    Some(id) => *id,
                    None => {
                        let id = self.words.len() as u32;
                        self.ids.insert(t.into(), id);
                        self.words.push((t.into(), Postings::default()));
                        id
                    }
                })
            });
        }
        self.lengths.push(found.len() as u32);
        self.live += 1;
        self.total += found.len() as u64;
        found.sort_unstable();
        for same in found.chunk_by(|a, b| a == b) {
            self.words[same[0] as usize].1.push(doc, same.len() as u32);
        }
        self.scratch = found;
        doc
    }

    /// Adds many documents at once, sharing the work among the processors.
    pub fn add_all<T: Sync>(&mut self, docs: &[T], parts: impl Fn(&T) -> Vec<&str> + Sync) {
        let workers = std::thread::available_parallelism().map_or(1, |n| n.get()).min(8);
        let size = docs.len().div_ceil(workers).max(500);
        let parts = &parts;
        std::thread::scope(|scope| {
            let pieces: Vec<_> = docs
                .chunks(size)
                .map(|some| {
                    scope.spawn(move || {
                        let mut piece = Index::default();
                        for d in some {
                            piece.add(parts(d));
                        }
                        piece
                    })
                })
                .collect();
            for p in pieces {
                self.join(p.join().expect("indexing does not panic"));
            }
        });
    }

    /// Continues with the documents of another index.
    fn join(&mut self, other: Index) {
        let base = self.lengths.len() as u32;
        for (word, postings) in other.words {
            let id = match self.ids.get(&word) {
                Some(id) => *id,
                None => {
                    let id = self.words.len() as u32;
                    self.ids.insert(word.clone(), id);
                    self.words.push((word, Postings::default()));
                    id
                }
            };
            self.words[id as usize].1.join(postings, base);
        }
        self.lengths.extend(other.lengths);
        self.live += other.live;
        self.total += other.total;
    }

    /// The document stops being found. Its space is recovered when the vault
    /// is next opened.
    pub fn remove(&mut self, doc: u32) {
        let n = std::mem::take(&mut self.lengths[doc as usize]);
        self.total -= n as u64;
        self.live -= 1;
    }

    fn idf(&self, count: u32) -> f32 {
        let (n, c) = (self.lengths.len() as f32, count as f32);
        (1.0 + (n - c + 0.5) / (c + 0.5)).ln()
    }

    /// Splits a question into words and finds their variants.
    pub fn question(&mut self, text: &str) -> Question {
        let mut seen: Vec<(String, std::ops::Range<usize>)> = Vec::new();
        terms(text, |t, from, to| {
            if seen.len() < 64 && !seen.iter().any(|(s, _)| s == t) {
                seen.push((t.into(), from..to))
            }
        });
        self.learn_trigrams();
        let mut shared = vec![0u8; self.words.len()];
        let wanted = seen.iter().map(|(t, place)| {
            let exact = self.ids.get(t.as_str()).copied();
            // A word never seen may be the subject or just grammar. Half the
            // weight avoids doubting a good answer because of it.
            let idf = match exact {
                Some(id) => self.idf(self.words[id as usize].1.count),
                None => self.idf(0) * 0.5,
            };
            let mut variants: Vec<_> = exact.map(|id| (id, 1.0)).into_iter().collect();
            variants.extend(self.similar(t, exact, &mut shared));
            Wanted { word: t.clone(), idf, share: idf, gain: 1.0, place: place.clone(), variants }
        });
        Question(wanted.collect())
    }

    fn learn_trigrams(&mut self) {
        for id in self.trigram_counts.len()..self.words.len() {
            let w = &self.words[id].0;
            let mut count = 0;
            if has_variants(w) && w.len() <= 40 {
                let all = trigrams(w);
                count = all.len() as u8;
                for g in all {
                    self.trigrams.entry(g).or_default().push(id as u32);
                }
            }
            self.trigram_counts.push(count);
        }
    }

    /// Words of the vocabulary written almost like this one. `shared` has one
    /// zero per word, and is given back the same way.
    fn similar(&self, word: &str, exact: Option<u32>, shared: &mut [u8]) -> Vec<(u32, f32)> {
        if !has_variants(word) {
            return Vec::new();
        }
        let mine = trigrams(word);
        let mut touched = Vec::new();
        for g in &mine {
            for id in self.trigrams.get(g).map_or(&[][..], |v| v) {
                let n = &mut shared[*id as usize];
                if *n == 0 {
                    touched.push(*id);
                }
                *n += 1;
            }
        }
        let mut close = Vec::new();
        for id in touched {
            let n = std::mem::take(&mut shared[id as usize]) as f32;
            let share = 2.0 * n / (mine.len() as f32 + self.trigram_counts[id as usize] as f32);
            if share >= SIMILAR && Some(id) != exact {
                close.push((id, share * share));
            }
        }
        close.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        close.truncate(MAX_SIMILAR);
        close
    }

    /// How many terms a document has.
    pub(crate) fn average(&self) -> f32 {
        (self.total as f32 / self.live.max(1) as f32).max(1.0)
    }
    pub(crate) fn len(&self) -> usize {
        self.lengths.len()
    }
    /// A word, and in how many documents it is.
    pub(crate) fn word(&self, id: u32) -> (&str, u32) {
        let (word, postings) = &self.words[id as usize];
        (word, postings.count)
    }

    /// The best documents. `weight` multiplies the score of each one, or
    /// leaves it out.
    pub fn search(&self, question: &Question, limit: usize, weight: impl Fn(u32) -> Option<f32>) -> Vec<Hit> {
        best(self.every(question, weight), limit)
    }

    /// Every document with something of the question, in no order.
    pub fn every(&self, question: &Question, weight: impl Fn(u32) -> Option<f32>) -> Vec<Hit> {
        let whole: f32 = question.0.iter().map(|w| w.share).sum();
        let average = self.average();
        #[derive(Clone, Copy, Default)]
        struct Score {
            score: f32,
            cover: f32,
            words: u64,
            /// The word being counted, and the best its variants did.
            word: u32,
            best_score: f32,
            best_cover: f32,
        }
        let mut scores = vec![Score::default(); self.lengths.len()];
        let mut touched = Vec::new();
        for (w, number) in question.0.iter().zip(1..) {
            for (id, closeness) in &w.variants {
                let postings = &self.words[*id as usize].1;
                let (idf, cover) = (self.idf(postings.count).min(w.idf) * closeness * w.gain, w.share * closeness);
                postings.each(|doc, times| {
                    let length = self.lengths[doc as usize] as f32;
                    if length == 0.0 {
                        return;
                    }
                    let tf = times as f32;
                    let score = idf * tf * (K1 + 1.0) / (tf + K1 * (1.0 - B + B * length / average));
                    let s = &mut scores[doc as usize];
                    if s.word != number {
                        if s.word == 0 {
                            touched.push(doc);
                        }
                        (s.word, s.best_score, s.best_cover) = (number, 0.0, 0.0);
                        s.words |= 1 << (number - 1);
                    }
                    // Of the variants of a word, only the best one counts.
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
        touched
            .into_iter()
            .filter_map(|doc| {
                let s = &scores[doc as usize];
                let coverage = if whole > 0.0 { s.cover / whole } else { 0.0 };
                weight(doc).map(|w| Hit { doc, score: s.score * w, coverage, words: s.words })
            })
            .collect()
    }

    /// The stretch of `text` of up to `max` bytes that best answers.
    pub fn excerpt<'a>(&self, question: &Question, text: &'a str, max: usize) -> &'a str {
        if text.len() <= max {
            return text;
        }
        let mut weights: HashMap<&str, (f32, usize)> = HashMap::new();
        for (i, w) in question.0.iter().enumerate() {
            for (id, closeness) in &w.variants {
                weights.insert(&self.words[*id as usize].0, (w.idf * closeness, i));
            }
        }
        // Start, end, weight and which word of the question it answers.
        let mut places: Vec<(usize, usize, f32, usize)> = Vec::new();
        terms(text, |t, a, b| {
            if let Some((w, i)) = weights.get(t) {
                places.push((a, b, *w, *i));
            }
        });
        window(text, &places, max, false)
    }

    pub fn words(&self) -> usize {
        self.words.len()
    }
}

/// The stretch of `text` of up to `max` bytes with the best of these words.
/// Each has start, end, weight and which word of the question it answers.
/// Between two as good, the first one, or the shortest with `tight`.
pub(crate) fn window<'a>(text: &'a str, places: &[(usize, usize, f32, usize)], max: usize, tight: bool) -> &'a str {
    let (mut best, mut from, mut to) = (0.0, 0, 0);
    for i in 0..places.len() {
        let mut seen = 0u64;
        let (mut sum, mut end) = (0.0, places[i].1);
        for (_, b, w, t) in &places[i..] {
            if b - places[i].0 > max {
                break;
            }
            if seen & 1 << t == 0 {
                seen |= 1 << t;
                sum += w;
                end = *b;
            }
        }
        let shorter = tight && sum >= best * 0.999 && end - places[i].0 < to - from;
        if sum > best || shorter {
            (best, from, to) = (sum, places[i].0, end);
        }
    }
    // Spend what is left on context, a little more after than before.
    let spare = max.saturating_sub(to - from);
    let mut start = text.floor_char_boundary(from.saturating_sub(spare / 3));
    if start > 0 {
        // Begin at a word, when there is one before the match.
        start += text[start..from].find(char::is_whitespace).map_or(0, |i| i + 1);
        start = text.ceil_char_boundary(start);
    }
    let mut piece = crate::text::cut(&text[start..], max);
    if start + piece.len() < text.len()
        && let Some(i) = piece.rfind(char::is_whitespace).filter(|i| start + i >= to)
    {
        piece = &piece[..i];
    }
    piece.trim()
}

/// Short words, numbers and character pairs have no useful neighbours: 2026 is
/// not "almost" 2027.
pub(crate) fn has_variants(word: &str) -> bool {
    word.chars().count() >= 4 && !word.bytes().any(|b| b.is_ascii_digit())
}

pub(crate) fn trigrams(word: &str) -> Vec<u32> {
    let mut g = Vec::with_capacity(word.len());
    let (mut a, mut b) = (' ', ' ');
    for c in word.chars().chain([' ']) {
        if b != ' ' || a != ' ' || c != ' ' {
            // Mixing three letters in 32 bits may collide; it only costs a
            // slightly worse guess.
            let n = (a as u32).wrapping_mul(0x9e37_79b1) ^ (b as u32).wrapping_mul(0x85eb_ca77) ^ (c as u32);
            g.push(n);
        }
        (a, b) = (b, c);
    }
    g.sort_unstable();
    g.dedup();
    g
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(ix: &mut Index, q: &str) -> Vec<u32> {
        {
            let q = ix.question(q);
            ix.search(&q, 10, |_| Some(1.0))
        }
        .iter()
        .map(|h| h.doc)
        .collect()
    }

    #[test]
    fn finds_words_variants_and_scripts() {
        let mut ix = Index::default();
        for t in [
            "The database migration failed on Tuesday",
            "Ana prefers coffee without sugar",
            "会議は東京で行われます",
            "Der Server läuft auf Port 8080",
        ] {
            ix.add([t]);
        }
        assert_eq!(found(&mut ix, "coffee"), [1]);
        assert_eq!(found(&mut ix, "migratoin databse"), [0]);
        assert_eq!(found(&mut ix, "東京"), [2]);
        assert_eq!(found(&mut ix, "lauft"), [3]);
        assert_eq!(found(&mut ix, "8081"), [0u32; 0]);
        let q = ix.question("coffee");
        assert!(ix.search(&q, 10, |_| None).is_empty());
        let q = ix.question("coffee zzzzqqqq wwwwkkkk");
        let h = ix.search(&q, 1, |_| Some(1.0));
        assert!(h[0].coverage < 0.5);
        ix.remove(1);
        assert!(found(&mut ix, "coffee").is_empty());
    }

    #[test]
    fn together_or_one_by_one_is_the_same() {
        let docs: Vec<String> = (0..3000u32).map(|i| format!("common w{} w{} w{0}", i % 7, i * i % 101)).collect();
        let (mut a, mut b) = (Index::default(), Index::default());
        for ix in [&mut a, &mut b] {
            ix.add(["common first"]);
        }
        a.add_all(&docs, |d| vec![d.as_str()]);
        for d in &docs {
            b.add([d.as_str()]);
        }
        for q in ["common", "w3 w50", "w6", "first"] {
            let run = |ix: &mut Index| {
                let q = ix.question(q);
                ix.search(&q, 5000, |_| Some(1.0)).iter().map(|h| (h.doc, h.score.to_bits())).collect::<Vec<_>>()
            };
            assert_eq!(run(&mut a), run(&mut b));
        }
    }

    #[test]
    fn long_documents_and_repeats() {
        let mut ix = Index::default();
        ix.add(["cat cat cat dog"]);
        for _ in 0..500 {
            ix.add(["bird"]);
        }
        ix.add(["cat bird bird bird bird bird bird"]);
        assert_eq!(found(&mut ix, "cat"), [0, 501]);
    }

    #[test]
    fn excerpt_shows_the_answer() {
        let mut ix = Index::default();
        let t = format!("{} the secret ingredient is cinnamon {}", "filler ".repeat(100), "日本語 ".repeat(100));
        ix.add([t.as_str()]);
        for max in [30, 60, 120] {
            let q = ix.question("which ingredient");
            let e = ix.excerpt(&q, &t, max);
            assert!(e.contains("ingredient") && e.len() <= max, "{e}");
        }
        let q = ix.question("nothing");
        assert!(ix.excerpt(&q, &t, 50).len() <= 50);
    }
}
