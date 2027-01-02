//! Names of glyphs, and the encodings that are built in every reader of PDF.

use crate::encoding::{by_page, single};
use std::collections::HashMap;
use std::sync::OnceLock;

/// `name code`, one in each line.
fn names() -> &'static HashMap<&'static str, char> {
    static TABLE: OnceLock<HashMap<&'static str, char>> = OnceLock::new();
    TABLE.get_or_init(|| {
        let line = |l: &'static str| {
            let (name, code) = l.split_once(' ')?;
            Some((name, char::from_u32(u32::from_str_radix(code.trim(), 16).ok()?)?))
        };
        include_str!("../tables/glyphs.txt").lines().filter_map(line).collect()
    })
}

/// The text of a glyph with this name, as the rules of Adobe say.
pub fn by_name(name: &str, out: &mut String) -> bool {
    let name = name.split('.').next().unwrap_or("");
    let before = out.len();
    for part in name.split('_').take(16) {
        one(part, out);
    }
    out.len() > before
}

fn one(name: &str, out: &mut String) {
    let mut chars = name.chars();
    if let (Some(c), None) = (chars.next(), chars.next()) {
        if c.is_ascii_alphabetic() || !c.is_ascii() {
            out.push(c);
        }
        return;
    }
    if let Some(c) = names().get(name) {
        out.push(*c);
        return;
    }
    let code = |h: &str| {
        let good = h.bytes().all(|b| b.is_ascii_hexdigit());
        good.then(|| u32::from_str_radix(h, 16).ok().and_then(char::from_u32)).flatten().filter(|c| !c.is_control())
    };
    if let Some(h) = name.strip_prefix("uni").filter(|h| h.len() >= 4 && h.is_ascii()) {
        out.extend(h.as_bytes().chunks_exact(4).filter_map(|h| code(std::str::from_utf8(h).ok()?)));
    } else if let Some(h) = name.strip_prefix('u').filter(|h| (4..=6).contains(&h.len())) {
        out.extend(code(h));
    }
}

/// The name of a sign that has a place of its own, and the same sign over a letter.
pub fn accent(text: &str) -> Option<(&'static str, char)> {
    Some(match text {
        "`" => ("grave", '\u{300}'),
        "´" => ("acute", '\u{301}'),
        "ˆ" => ("circumflex", '\u{302}'),
        "˜" => ("tilde", '\u{303}'),
        "¯" => ("macron", '\u{304}'),
        "˘" => ("breve", '\u{306}'),
        "˙" => ("dotaccent", '\u{307}'),
        "¨" => ("dieresis", '\u{308}'),
        "˚" => ("ring", '\u{30a}'),
        "˝" => ("hungarumlaut", '\u{30b}'),
        "ˇ" => ("caron", '\u{30c}'),
        "¸" => ("cedilla", '\u{327}'),
        "˛" => ("ogonek", '\u{328}'),
        _ => return None,
    })
}

/// A letter with a sign, in one character when there is one.
pub fn with_accent(letter: char, (name, sign): (&str, char)) -> String {
    let letter = match letter {
        'ı' => 'i',
        'ȷ' => 'j',
        c => c,
    };
    match names().get(format!("{letter}{name}").as_str()) {
        Some(c) => c.to_string(),
        None => format!("{letter}{sign}"),
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Base {
    Standard,
    Windows,
    Mac,
    Symbol,
    Dingbats,
    /// Nothing known: each font has its own.
    None,
}

const STANDARD: &str = "¡¢£⁄¥ƒ§¤'“«‹›ﬁﬂ\0–†‡·\0¶•‚„”»…‰\0¿\0`´ˆ˜¯˘˙¨\0˚¸\0˝˛ˇ—\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0Æ\0ª\0\0\0\0ŁØŒº\0\0\0\0\0æ\0\0\0ı\0\0łøœß";
const SYMBOL: &str = " !∀#∃%&∋()∗+,−./0123456789:;<=>?≅ΑΒΧΔΕΦΓΗΙϑΚΛΜΝΟΠΘΡΣΤΥςΩΞΨΖ[∴]⊥_‾αβχδεφγηιϕκλμνοπθρστυϖωξψζ{|}∼";
const SYMBOL_UPPER: &str =
    "€ϒ′≤⁄∞ƒ♣♦♥♠↔←↑→↓°±″≥×∝∂•÷≠≡≈…⏐⎯↵ℵℑℜ℘⊗⊕∅∩∪⊃⊇⊄⊂⊆∈∉∠∇®©™∏√⋅¬∧∨⇔⇐⇑⇒⇓◊⟨®©™∑⎛⎜⎝⎡⎢⎣⎧⎨⎩⎪\0⟩∫⌠⎮⌡⎞⎟⎠⎤⎥⎦⎫⎬⎭";

pub fn by_code(base: Base, code: u8) -> Option<char> {
    let nth = |s: &str, from: u8| s.chars().nth(code.checked_sub(from)? as usize).filter(|c| *c != '\0');
    match base {
        Base::None => None,
        _ if code < 0x20 => None,
        Base::Windows => by_page(1252).and_then(|e| single(e, code)).or(Some('•')),
        Base::Mac => by_page(10000).and_then(|e| single(e, code)),
        Base::Standard => match code {
            0x27 => Some('’'),
            0x60 => Some('‘'),
            0x20..0x7f => Some(code as char),
            _ => nth(STANDARD, 0xa1),
        },
        Base::Symbol => nth(SYMBOL, 0x20).filter(|_| code < 0x7f).or_else(|| nth(SYMBOL_UPPER, 0xa0)),
        Base::Dingbats => match code {
            0x20 => Some(' '),
            0x25 => Some('☎'),
            0x2a => Some('☛'),
            0x2b => Some('☞'),
            0x48 => Some('★'),
            0x6c => Some('●'),
            0x6e => Some('■'),
            0x73 => Some('▲'),
            0x74 => Some('▼'),
            0x75 => Some('◆'),
            0x21..0x7f => char::from_u32(0x2700 + code as u32 - 0x20),
            _ => None,
        },
    }
}

/// Letters drawn in a form of their own, as in Arabic or `ﬁ`, and what they stand for.
pub fn plain_forms(text: &str, out: &mut String) {
    static TABLE: OnceLock<HashMap<char, &'static str>> = OnceLock::new();
    if !text.chars().any(|c| matches!(c as u32, 0xfb00..0xfe00 | 0xfe70..0xff00)) {
        return out.push_str(text);
    }
    let table = TABLE.get_or_init(|| {
        let line = |l: &'static str| {
            let (code, text) = l.split_once(' ')?;
            Some((char::from_u32(u32::from_str_radix(code, 16).ok()?)?, text))
        };
        include_str!("../tables/forms.txt").lines().filter_map(line).collect()
    });
    for c in text.chars() {
        match table.get(&c) {
            Some(s) => out.push_str(s),
            None => out.push(c),
        }
    }
}

// Widths of the fonts that files may use without carrying them, from the space to `~`.
const HELVETICA: [u16; 95] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556, 556, 556, 556, 556,
    556, 556, 556, 278, 278, 584, 584, 584, 556, 1015, 667, 667, 722, 722, 667, 611, 778, 722, 278, 500, 667, 556, 833,
    722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 278, 278, 278, 469, 556, 333, 556, 556, 500, 556,
    556, 278, 556, 556, 222, 222, 500, 222, 833, 556, 556, 556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334,
    260, 334, 584,
];
const TIMES: [u16; 95] = [
    250, 333, 408, 500, 500, 833, 778, 180, 333, 333, 500, 564, 250, 333, 250, 278, 500, 500, 500, 500, 500, 500, 500,
    500, 500, 500, 278, 278, 564, 564, 564, 444, 921, 722, 667, 667, 722, 611, 556, 722, 722, 333, 389, 722, 611, 889,
    722, 722, 556, 722, 667, 556, 611, 722, 722, 944, 722, 722, 611, 333, 278, 333, 469, 500, 333, 444, 500, 444, 500,
    444, 333, 500, 500, 278, 278, 500, 278, 778, 500, 500, 500, 500, 333, 389, 278, 500, 500, 722, 500, 500, 444, 480,
    200, 480, 541,
];

pub fn width(font: &str, c: char) -> f32 {
    let font = font.to_ascii_lowercase();
    if font.contains("courier") || font.contains("mono") {
        return 600.0;
    }
    let table = if font.contains("times") || font.contains("serif") { &TIMES } else { &HELVETICA };
    (c as usize).checked_sub(0x20).and_then(|i| table.get(i)).map_or(556.0, |w| *w as f32)
}
