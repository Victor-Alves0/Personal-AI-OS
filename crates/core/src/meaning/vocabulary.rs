//! Splits text into the word pieces that the model knows.
//!
//! Follows step by step what the model was trained with (an uncased WordPiece
//! vocabulary with whole Chinese and Japanese words added), so that the same
//! text gives the same pieces. Nothing here depends on the language.

use crate::json::{Json, Parser};
use std::ops::Range;

/// Characters that are left out: controls, invisible marks and private use.
const GONE: &[(u32, u32)] = &[
    (0x1, 0x8),
    (0xb, 0xc),
    (0xe, 0x1f),
    (0x7f, 0x9f),
    (0xad, 0xad),
    (0x600, 0x605),
    (0x61c, 0x61c),
    (0x6dd, 0x6dd),
    (0x70f, 0x70f),
    (0x180e, 0x180e),
    (0x200b, 0x200f),
    (0x202a, 0x202e),
    (0x2060, 0x2064),
    (0x2066, 0x206f),
    (0xe000, 0xf8ff),
    (0xfeff, 0xfeff),
    (0xfff9, 0xfffb),
    (0xfffd, 0xfffd),
    (0x110bd, 0x110bd),
    (0x1bca0, 0x1bca3),
    (0x1d173, 0x1d17a),
    (0xe0001, 0xe0001),
    (0xe0020, 0xe007f),
    (0xf0000, 0xffffd),
    (0x100000, 0x10fffd),
];
/// Punctuation of every script, each a piece on its own. The standard library
/// does not tell which characters are punctuation.
const PUNCTUATION: &[(u32, u32)] = &[
    (0x21, 0x2f),
    (0x3a, 0x40),
    (0x5b, 0x60),
    (0x7b, 0x7e),
    (0xa1, 0xa1),
    (0xa7, 0xa7),
    (0xab, 0xab),
    (0xb6, 0xb7),
    (0xbb, 0xbb),
    (0xbf, 0xbf),
    (0x37e, 0x37e),
    (0x387, 0x387),
    (0x55a, 0x55f),
    (0x589, 0x58a),
    (0x5be, 0x5be),
    (0x5c0, 0x5c0),
    (0x5c3, 0x5c3),
    (0x5c6, 0x5c6),
    (0x5f3, 0x5f4),
    (0x609, 0x60a),
    (0x60c, 0x60d),
    (0x61b, 0x61b),
    (0x61e, 0x61f),
    (0x66a, 0x66d),
    (0x6d4, 0x6d4),
    (0x700, 0x70d),
    (0x7f7, 0x7f9),
    (0x830, 0x83e),
    (0x85e, 0x85e),
    (0x964, 0x965),
    (0x970, 0x970),
    (0xaf0, 0xaf0),
    (0xdf4, 0xdf4),
    (0xe4f, 0xe4f),
    (0xe5a, 0xe5b),
    (0xf04, 0xf12),
    (0xf14, 0xf14),
    (0xf3a, 0xf3d),
    (0xf85, 0xf85),
    (0xfd0, 0xfd4),
    (0xfd9, 0xfda),
    (0x104a, 0x104f),
    (0x10fb, 0x10fb),
    (0x1360, 0x1368),
    (0x1400, 0x1400),
    (0x166d, 0x166e),
    (0x169b, 0x169c),
    (0x16eb, 0x16ed),
    (0x1735, 0x1736),
    (0x17d4, 0x17d6),
    (0x17d8, 0x17da),
    (0x1800, 0x180a),
    (0x1944, 0x1945),
    (0x1a1e, 0x1a1f),
    (0x1aa0, 0x1aa6),
    (0x1aa8, 0x1aad),
    (0x1b5a, 0x1b60),
    (0x1bfc, 0x1bff),
    (0x1c3b, 0x1c3f),
    (0x1c7e, 0x1c7f),
    (0x1cc0, 0x1cc7),
    (0x1cd3, 0x1cd3),
    (0x2010, 0x2027),
    (0x2030, 0x2043),
    (0x2045, 0x2051),
    (0x2053, 0x205e),
    (0x207d, 0x207e),
    (0x208d, 0x208e),
    (0x2308, 0x230b),
    (0x2329, 0x232a),
    (0x2768, 0x2775),
    (0x27c5, 0x27c6),
    (0x27e6, 0x27ef),
    (0x2983, 0x2998),
    (0x29d8, 0x29db),
    (0x29fc, 0x29fd),
    (0x2cf9, 0x2cfc),
    (0x2cfe, 0x2cff),
    (0x2d70, 0x2d70),
    (0x2e00, 0x2e2e),
    (0x2e30, 0x2e42),
    (0x3001, 0x3003),
    (0x3008, 0x3011),
    (0x3014, 0x301f),
    (0x3030, 0x3030),
    (0x303d, 0x303d),
    (0x30a0, 0x30a0),
    (0x30fb, 0x30fb),
    (0xa4fe, 0xa4ff),
    (0xa60d, 0xa60f),
    (0xa673, 0xa673),
    (0xa67e, 0xa67e),
    (0xa6f2, 0xa6f7),
    (0xa874, 0xa877),
    (0xa8ce, 0xa8cf),
    (0xa8f8, 0xa8fa),
    (0xa8fc, 0xa8fc),
    (0xa92e, 0xa92f),
    (0xa95f, 0xa95f),
    (0xa9c1, 0xa9cd),
    (0xa9de, 0xa9df),
    (0xaa5c, 0xaa5f),
    (0xaade, 0xaadf),
    (0xaaf0, 0xaaf1),
    (0xabeb, 0xabeb),
    (0xfd3e, 0xfd3f),
    (0xfe10, 0xfe19),
    (0xfe30, 0xfe52),
    (0xfe54, 0xfe61),
    (0xfe63, 0xfe63),
    (0xfe68, 0xfe68),
    (0xfe6a, 0xfe6b),
    (0xff01, 0xff03),
    (0xff05, 0xff0a),
    (0xff0c, 0xff0f),
    (0xff1a, 0xff1b),
    (0xff1f, 0xff20),
    (0xff3b, 0xff3d),
    (0xff3f, 0xff3f),
    (0xff5b, 0xff5b),
    (0xff5d, 0xff5d),
    (0xff5f, 0xff65),
    (0x10100, 0x10102),
    (0x1039f, 0x1039f),
    (0x103d0, 0x103d0),
    (0x1056f, 0x1056f),
    (0x10857, 0x10857),
    (0x1091f, 0x1091f),
    (0x1093f, 0x1093f),
    (0x10a50, 0x10a58),
    (0x10a7f, 0x10a7f),
    (0x10af0, 0x10af6),
    (0x10b39, 0x10b3f),
    (0x10b99, 0x10b9c),
    (0x11047, 0x1104d),
    (0x110bb, 0x110bc),
    (0x110be, 0x110c1),
    (0x11140, 0x11143),
    (0x11174, 0x11175),
    (0x111c5, 0x111c9),
    (0x111cd, 0x111cd),
    (0x111db, 0x111db),
    (0x111dd, 0x111df),
    (0x11238, 0x1123d),
    (0x112a9, 0x112a9),
    (0x114c6, 0x114c6),
    (0x115c1, 0x115d7),
    (0x11641, 0x11643),
    (0x1173c, 0x1173e),
    (0x12470, 0x12474),
    (0x16a6e, 0x16a6f),
    (0x16af5, 0x16af5),
    (0x16b37, 0x16b3b),
    (0x16b44, 0x16b44),
    (0x1bc9f, 0x1bc9f),
    (0x1da87, 0x1da8b),
];
/// Chinese characters, each a word on its own.
const ALONE: &[(u32, u32)] = &[
    (0x3400, 0x4dbf),
    (0x4e00, 0x9fff),
    (0xf900, 0xfaff),
    (0x20000, 0x2a6df),
    (0x2a700, 0x2b81f),
    (0x2b920, 0x2ceaf),
    (0x2f800, 0x2fa1f),
];

/// Longer runs of characters are cut, as the model expects.
const MAX_WORD: usize = 100;
/// More pieces than this is not a vocabulary that we know.
const MAX_PIECES: u64 = 1 << 20;

fn among(table: &[(u32, u32)], c: char) -> bool {
    let c = c as u32;
    table.get(table.partition_point(|(_, to)| *to < c)).is_some_and(|(from, _)| *from <= c)
}

fn is_punctuation(c: char) -> bool {
    if c.is_ascii() { c.is_ascii_punctuation() } else { among(PUNCTUATION, c) }
}

/// Finds the number of a piece. Smaller than a map with a string per piece.
#[derive(Default)]
struct Table {
    /// Number plus one, or zero where there is nothing.
    slots: Vec<u32>,
}

const SEED: u64 = 0xcbf2_9ce4_8422_2325;

fn hash(from: u64, bytes: &[u8]) -> u64 {
    bytes.iter().fold(from, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x0000_0100_0000_01b3))
}

impl Table {
    fn new(pieces: usize) -> Self {
        Table { slots: vec![0; (pieces * 2).next_power_of_two()] }
    }
    fn place(&self, hash: u64) -> usize {
        // The highest bits are the best mixed.
        (hash ^ hash >> 32) as usize & (self.slots.len() - 1)
    }
    /// There are always empty slots, so both end.
    fn put(&mut self, hash: u64, n: u32) {
        let mut i = self.place(hash);
        while self.slots[i] != 0 {
            i = (i + 1) & (self.slots.len() - 1);
        }
        self.slots[i] = n + 1;
    }
    fn find(&self, hash: u64, is: impl Fn(u32) -> bool) -> Option<u32> {
        let mut i = self.place(hash);
        while self.slots[i] != 0 {
            let n = self.slots[i] - 1;
            if is(n) {
                return Some(n);
            }
            i = (i + 1) & (self.slots.len() - 1);
        }
        None
    }
}

pub struct Vocabulary {
    text: String,
    /// Where each piece is in `text`.
    spans: Vec<Range<u32>>,
    table: Table,
    /// Pieces taken whole from the text before anything else.
    whole: Table,
    /// How those begin, in order, and the length of the longest in characters.
    begins: Vec<char>,
    longest_whole: usize,
    /// In bytes.
    longest: usize,
}

/// A piece of a text, with the place it came from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Token {
    pub piece: u32,
    pub from: u32,
    pub to: u32,
    /// Whether a word begins here.
    pub begins: bool,
}

impl Vocabulary {
    /// Reads a `tokenizer.json`.
    pub fn read(source: &str) -> Result<Vocabulary, String> {
        let mut pieces: Vec<(u32, String)> = Vec::new();
        let mut whole: Vec<(u32, String)> = Vec::new();
        let (mut kind, mut lowercase) = (String::new(), false);
        let number = |v: Json| v.int().filter(|n| *n < MAX_PIECES).map(|n| n as u32).ok_or("bad number of a piece");
        let mut p = Parser::new(source);
        p.fields(|p, name| match name.as_str() {
            "added_tokens" => p.items(|p| {
                let v = p.value(0)?;
                // Marks for the model, which mean nothing in a note.
                if v.get("special").and_then(Json::bool) == Some(true) {
                    return Ok(());
                }
                let text = v.get("content").and_then(Json::str).filter(|t| !t.is_empty()).ok_or("bad piece")?;
                whole.push((number(v.get("id").cloned().unwrap_or(Json::Null))?, text.into()));
                Ok(())
            }),
            "normalizer" => {
                let v = p.value(0)?;
                let on = |k: &str| v.get(k).and_then(Json::bool);
                lowercase = on("lowercase") == Some(true) && on("strip_accents") == Some(false);
                Ok(())
            }
            "model" => p.fields(|p, name| match name.as_str() {
                "vocab" => p.fields(|p, text| {
                    pieces.push((number(p.value(0)?)?, text));
                    Ok(())
                }),
                "type" => p.value(0).map(|v| kind = v.str().unwrap_or("").into()),
                _ => p.value(0).map(drop),
            }),
            _ => p.value(0).map(drop),
        })?;
        if kind != "WordPiece" || !lowercase || pieces.is_empty() {
            return Err("not a vocabulary of the kind that we know".into());
        }
        let count = pieces.iter().chain(&whole).map(|(n, _)| *n as usize + 1).max().unwrap_or(0);
        let mut v = Vocabulary {
            text: String::with_capacity(pieces.iter().chain(&whole).map(|(_, t)| t.len()).sum()),
            spans: vec![0..0; count],
            table: Table::new(pieces.len()),
            whole: Table::new(whole.len().max(1)),
            begins: Vec::new(),
            longest_whole: whole.iter().map(|(_, t)| t.chars().count()).max().unwrap_or(0),
            longest: pieces.iter().map(|(_, t)| t.len()).max().unwrap_or(0),
        };
        for (i, (n, text)) in pieces.iter().chain(&whole).enumerate() {
            let from = v.text.len() as u32;
            v.text.push_str(text);
            v.spans[*n as usize] = from..v.text.len() as u32;
            let table = if i < pieces.len() { &mut v.table } else { &mut v.whole };
            table.put(hash(SEED, text.as_bytes()), *n);
        }
        v.begins = whole.iter().filter_map(|(_, t)| t.chars().next()).collect();
        v.begins.sort_unstable();
        v.begins.dedup();
        Ok(v)
    }

    /// One more than the highest number of a piece.
    pub fn len(&self) -> usize {
        self.spans.len()
    }
    pub fn is_empty(&self) -> bool {
        self.spans.is_empty()
    }

    fn piece(&self, n: u32) -> &str {
        let s = &self.spans[n as usize];
        &self.text[s.start as usize..s.end as usize]
    }

    /// The longest whole piece at the beginning of `text`.
    fn whole_at(&self, text: &str) -> Option<(u32, usize)> {
        let first = text.chars().next()?;
        self.begins.binary_search(&first).ok()?;
        let (mut h, mut best, mut done) = (SEED, None, 0);
        for (i, c) in text.char_indices().take(self.longest_whole) {
            let end = i + c.len_utf8();
            h = hash(h, &text.as_bytes()[done..end]);
            done = end;
            if let Some(n) = self.whole.find(h, |n| self.piece(n) == &text[..end]) {
                best = Some((n, end));
            }
        }
        best
    }

    /// The pieces of a text, in order.
    pub fn tokens(&self, text: &str) -> Vec<Token> {
        let mut out = Vec::new();
        let mut word = Word::default();
        let mut i = 0;
        while let Some(c) = text[i..].chars().next() {
            if let Some((piece, size)) = self.whole_at(&text[i..]) {
                self.split(&mut word, &mut out);
                out.push(Token { piece, from: i as u32, to: (i + size) as u32, begins: true });
                i += size;
                continue;
            }
            let end = i + c.len_utf8();
            if c.is_ascii_alphanumeric() {
                self.add(&mut word, c.to_ascii_lowercase(), i, end, &mut out);
            } else if among(GONE, c) || c == '\0' {
                // As if it were not there.
            } else if c.is_whitespace() {
                self.split(&mut word, &mut out);
            } else {
                let alone = among(ALONE, c);
                if alone {
                    self.split(&mut word, &mut out);
                }
                for c in c.to_lowercase() {
                    if is_punctuation(c) {
                        self.split(&mut word, &mut out);
                        word.push(c, i, end);
                        self.split(&mut word, &mut out);
                    } else {
                        self.add(&mut word, c, i, end, &mut out);
                    }
                }
                if alone {
                    self.split(&mut word, &mut out);
                }
            }
            i = end;
        }
        self.split(&mut word, &mut out);
        out
    }

    fn add(&self, word: &mut Word, c: char, from: usize, to: usize, out: &mut Vec<Token>) {
        word.push(c, from, to);
        if word.ends.len() == MAX_WORD {
            self.split(word, out);
        }
    }

    /// Takes the longest pieces from the beginning of the word on. A word with
    /// a part that the vocabulary lacks gives nothing.
    fn split(&self, word: &mut Word, out: &mut Vec<Token>) {
        let kept = out.len();
        let bytes = word.text.as_bytes();
        let mut start = 0;
        while start < word.ends.len() {
            let from = if start == 0 { 0 } else { word.ends[start - 1].0 as usize };
            let prefix = if start == 0 { "" } else { "##" };
            word.hashes.clear();
            let (mut h, mut done) = (hash(SEED, prefix.as_bytes()), from);
            for (end, ..) in &word.ends[start..] {
                let end = *end as usize;
                if end - from + prefix.len() > self.longest {
                    break;
                }
                h = hash(h, &bytes[done..end]);
                done = end;
                word.hashes.push(h);
            }
            let found = word.hashes.iter().enumerate().rev().find_map(|(i, h)| {
                let text = &word.text[from..word.ends[start + i].0 as usize];
                self.table.find(*h, |n| self.piece(n).strip_prefix(prefix) == Some(text)).map(|n| (n, start + i))
            });
            let Some((piece, last)) = found else {
                out.truncate(kept);
                break;
            };
            out.push(Token { piece, from: word.ends[start].1, to: word.ends[last].2, begins: start == 0 });
            start = last + 1;
        }
        word.text.clear();
        word.ends.clear();
    }
}

/// A word being read, already in lower case.
#[derive(Default)]
struct Word {
    text: String,
    /// Where each character ends here, and where it began and ended in the
    /// original.
    ends: Vec<(u32, u32, u32)>,
    hashes: Vec<u64>,
}

impl Word {
    fn push(&mut self, c: char, from: usize, to: usize) {
        self.text.push(c);
        self.ends.push((self.text.len() as u32, from as u32, to as u32));
    }
}
