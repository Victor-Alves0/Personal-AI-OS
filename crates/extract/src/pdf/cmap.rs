//! Tables from the codes of a font to text, or to its glyphs.

use super::object::{Lexer, Value};
use crate::encoding::{Decoder, Encoding};
use std::io::Read;

const MAX_RANGES: usize = 300_000;
const MAX_TEXT: usize = 8 << 20;

#[derive(Clone, Copy, Debug)]
enum To {
    /// A piece of `text`, whose last letter grows with the code.
    Text(u32, u16),
    Number(u32),
}

#[derive(Default, Debug)]
pub struct Cmap {
    /// Bytes, first and last of each group of codes.
    spaces: Vec<(u8, u32, u32)>,
    ranges: Vec<(u32, u32, To)>,
    text: String,
    pub vertical: bool,
    /// The name of another one that this one goes on from.
    pub base: Option<String>,
}

fn code(v: &Value) -> Option<(u32, u8)> {
    let t = v.text()?;
    let t = &t[t.len().saturating_sub(4)..];
    Some((t.iter().fold(0, |n, b| n << 8 | *b as u32), t.len() as u8))
}

impl Cmap {
    pub fn read(from: Box<dyn Read + '_>) -> Cmap {
        let mut map = Cmap::default();
        let mut lexer = Lexer::new(from);
        let mut values: Vec<Value> = Vec::new();
        while lexer.words(&mut values) {
            match &lexer.word[..] {
                b"endcodespacerange" => {
                    for v in values.as_chunks::<2>().0 {
                        if let (Some((a, n)), Some((b, _))) = (code(&v[0]), code(&v[1])) {
                            if map.spaces.len() < 256 {
                                map.spaces.push((n, a, b));
                            }
                        }
                    }
                }
                b"endbfchar" => {
                    for v in values.as_chunks::<2>().0 {
                        if let Some((a, _)) = code(&v[0]) {
                            map.text(a, a, &v[1]);
                        }
                    }
                }
                b"endbfrange" => {
                    for v in values.as_chunks::<3>().0 {
                        let (Some((a, _)), Some((b, _))) = (code(&v[0]), code(&v[1])) else { continue };
                        if let Value::List(l) = &v[2] {
                            for (i, v) in l.iter().enumerate().take(0x10000) {
                                map.text(a.saturating_add(i as u32), a.saturating_add(i as u32), v);
                            }
                        } else {
                            map.text(a, b, &v[2]);
                        }
                    }
                }
                b"endcidrange" => {
                    for v in values.as_chunks::<3>().0 {
                        if let (Some((a, _)), Some((b, _)), Some(n)) = (code(&v[0]), code(&v[1]), v[2].int()) {
                            map.add(a, b, To::Number(n as u32));
                        }
                    }
                }
                b"endcidchar" => {
                    for v in values.as_chunks::<2>().0 {
                        if let (Some((a, _)), Some(n)) = (code(&v[0]), v[1].int()) {
                            map.add(a, a, To::Number(n as u32));
                        }
                    }
                }
                b"usecmap" => map.base = values.last().map(|v| v.name().to_string()),
                b"def" => {
                    if let [.., Value::Name(k), Value::Number(n)] = &values[..] {
                        map.vertical |= &**k == "WMode" && *n == 1.0;
                    }
                }
                // Long lists come in pieces, and words inside them do not end them.
                b"begincodespacerange" | b"beginbfchar" | b"beginbfrange" | b"begincidrange" | b"begincidchar" => {}
                _ => {
                    // Values may be before an operator that is not known.
                    if values.len() < 4096 && lexer.word.len() < 3 {
                        continue;
                    }
                }
            }
            values.clear();
        }
        // The last one said wins, and overlaps are rare.
        map.ranges.sort_by_key(|r| r.0);
        map
    }

    fn add(&mut self, a: u32, b: u32, to: To) {
        if a <= b && self.ranges.len() < MAX_RANGES {
            self.ranges.push((a, b, to));
        }
    }

    fn text(&mut self, a: u32, b: u32, to: &Value) {
        let start = self.text.len();
        if start > MAX_TEXT {
            return;
        }
        match to {
            Value::Text(t) => {
                let t = &t[..t.len().min(512)];
                // One byte alone is a letter too, for some writers.
                if let [b] = t {
                    self.text.push(*b as char);
                } else {
                    Decoder::new(Encoding::Utf16Be).decode(t, true, &mut self.text);
                }
            }
            Value::Name(n) => {
                super::glyphs::by_name(n, &mut self.text);
            }
            _ => return,
        }
        self.add(a, b, To::Text(start as u32, (self.text.len() - start) as u16));
    }

    pub fn is_empty(&self) -> bool {
        self.ranges.is_empty()
    }

    pub fn weight(&self) -> usize {
        self.ranges.len() * 16 + self.text.len()
    }

    fn range(&self, code: u32) -> Option<(u32, To)> {
        let i = self.ranges.partition_point(|r| r.0 <= code);
        let (a, b, to) = *self.ranges.get(i.checked_sub(1)?)?;
        (code <= b).then_some((code - a, to))
    }

    pub fn number(&self, code: u32) -> Option<u32> {
        match self.range(code)? {
            (i, To::Number(n)) => Some(n.saturating_add(i)),
            _ => None,
        }
    }

    /// Adds the text of a code. False when it has none.
    pub fn letters(&self, code: u32, out: &mut String) -> bool {
        let Some((i, To::Text(at, n))) = self.range(code) else { return false };
        let text = &self.text[at as usize..at as usize + n as usize];
        let good =
            |c: char| c != '\u{fffd}' && !c.is_control() && !matches!(c as u32, 0xe000..0xf900 | 0xfff0..=0xffff);
        let Some(last) = text.chars().next_back() else { return false };
        if !text.chars().all(good) {
            return false;
        }
        out.push_str(&text[..text.len() - last.len_utf8()]);
        out.extend(char::from_u32((last as u32).saturating_add(i)));
        true
    }

    /// The next code of a text, and how many bytes it has.
    pub fn next(&self, text: &[u8]) -> (u32, usize) {
        let mut code = 0;
        for (i, b) in text.iter().take(4).enumerate() {
            code = code << 8 | *b as u32;
            let n = i as u32 + 1;
            // Each byte has its own limits.
            let fits = |(size, a, z): &(u8, u32, u32)| {
                *size as u32 == n
                    && (0..n).all(|k| {
                        let byte = |v: u32| v >> (8 * k) & 255;
                        (byte(*a)..=byte(*z)).contains(&byte(code))
                    })
            };
            if self.spaces.iter().any(fits) {
                return (code, i + 1);
            }
        }
        let n = self.spaces.iter().map(|s| s.0 as usize).min().unwrap_or(2).clamp(1, text.len().max(1));
        (text.iter().take(n).fold(0, |c, b| c << 8 | *b as u32), n)
    }

    pub fn has_spaces(&self) -> bool {
        !self.spaces.is_empty()
    }
}
