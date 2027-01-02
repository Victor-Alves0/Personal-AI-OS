//! What a font inside a PDF says about its own glyphs, for files that do not say it.

use super::glyphs;
use crate::input::{find, u16be, u32be};
use std::collections::HashMap;

/// Text of each glyph, and of each code, as far as the font knows.
#[derive(Default)]
pub struct Known {
    pub glyphs: HashMap<u32, String>,
    pub codes: HashMap<u32, String>,
}

pub fn read(b: &[u8]) -> Known {
    let mut known = Known::default();
    match b {
        [0, 1, 0, 0, ..] | [b't', b'r', b'u', b'e', ..] => true_type(b, &mut known),
        [b'O', b'T', b'T', b'O', ..] => {
            true_type(b, &mut known);
            if let Some(cff) = table(b, b"CFF ") {
                compact(cff, &mut known);
            }
        }
        [1, _, ..] => {
            compact(b, &mut known);
        }
        _ => type1(b, &mut known),
    }
    known
}

fn table<'b>(b: &'b [u8], name: &[u8; 4]) -> Option<&'b [u8]> {
    let n = u16be(b, 4)? as usize;
    let at = (0..n).map(|i| 12 + i * 16).find(|i| b.get(*i..i + 4) == Some(name))?;
    let (from, size) = (u32be(b, at + 8)? as usize, u32be(b, at + 12)? as usize);
    b.get(from..).map(|t| &t[..size.min(t.len())])
}

fn true_type(b: &[u8], known: &mut Known) {
    let mut unicode: Option<&[u8]> = None;
    let mut others: Vec<(u16, &[u8])> = Vec::new();
    if let Some(cmap) = table(b, b"cmap") {
        for i in 0..u16be(cmap, 2).unwrap_or(0).min(64) as usize {
            let part = |k| u16be(cmap, 4 + i * 8 + k).unwrap_or(0);
            let at = u32be(cmap, 8 + i * 8).unwrap_or(0) as usize;
            let Some(t) = cmap.get(at..) else { continue };
            match (part(0), part(2)) {
                (0, _) | (3, 1 | 10) => unicode = Some(t),
                (platform, _) => others.push((platform, t)),
            }
        }
    }
    let mut names = HashMap::new();
    if let Some(post) = table(b, b"post") {
        post_names(post, &mut names);
    }
    let mut to_unicode: HashMap<u32, char> = HashMap::new();
    if let Some(t) = unicode {
        pairs(t, &mut |code, glyph| {
            if let Some(c) = char::from_u32(code).filter(|c| !c.is_control() && !matches!(code, 0xe000..0xf900)) {
                // A letter wins over the form of it that comes later.
                let old = to_unicode.entry(glyph).or_insert(c);
                if matches!(*old as u32, 0xa0 | 0xad) {
                    *old = c;
                }
            }
        });
    }
    known.glyphs = names;
    known.glyphs.extend(to_unicode.into_iter().map(|(g, c)| (g, c.to_string())));
    for (platform, t) in others {
        pairs(t, &mut |code, glyph| {
            let code = if platform == 3 { code & 0xff } else { code };
            let mac = || glyphs::by_code(glyphs::Base::Mac, code as u8).filter(|_| platform == 1 && code < 256);
            let text = known.glyphs.get(&glyph).cloned();
            // Fonts cut by programs often number their glyphs from one, in that place.
            if let Some(text) = text.or_else(|| mac().map(String::from)) {
                known.codes.entry(code).or_insert(text);
            }
        });
    }
}

/// Every code and glyph of one table of codes.
fn pairs(t: &[u8], each: &mut dyn FnMut(u32, u32)) {
    let word = |i: usize| u16be(t, i).unwrap_or(0) as usize;
    match word(0) {
        0 => (0..256).for_each(|i| {
            if let Some(g) = t.get(6 + i).filter(|g| **g != 0) {
                each(i as u32, *g as u32)
            }
        }),
        6 => {
            for i in 0..word(8) {
                match word(10 + i * 2) {
                    0 => {}
                    g => each((word(6) + i) as u32, g as u32),
                }
            }
        }
        4 => {
            let n = word(6) / 2;
            let mut left = 0x20000;
            for i in 0..n {
                let (end, start) = (word(14 + i * 2), word(16 + (n + i) * 2));
                let (delta, at) = (word(16 + (2 * n + i) * 2), 16 + (3 * n + i) * 2);
                let offset = word(at);
                for c in start..=end {
                    left -= 1;
                    if left == 0 {
                        return;
                    }
                    let g = if offset == 0 {
                        (c + delta) & 0xffff
                    } else {
                        match word(at + offset + (c - start) * 2) {
                            0 => 0,
                            g => (g + delta) & 0xffff,
                        }
                    };
                    if g != 0 && c != 0xffff {
                        each(c as u32, g as u32);
                    }
                }
            }
        }
        12 => {
            let n = u32be(t, 12).unwrap_or(0) as usize;
            let mut left = 0x40000u32;
            for g in t.get(16..).unwrap_or(b"").as_chunks::<12>().0.iter().take(n) {
                let number = |i| u32be(g, i).unwrap_or(0);
                for c in number(0)..=number(4) {
                    left -= 1;
                    if left == 0 {
                        return;
                    }
                    each(c, number(8).wrapping_add(c - number(0)));
                }
            }
        }
        _ => {}
    }
}

fn post_names(post: &[u8], names: &mut HashMap<u32, String>) {
    if u32be(post, 0) != Some(0x20000) {
        return;
    }
    let n = u16be(post, 32).unwrap_or(0) as usize;
    let mut texts: Vec<&[u8]> = Vec::new();
    let mut i = 34 + n * 2;
    while let Some(size) = post.get(i) {
        let Some(t) = post.get(i + 1..i + 1 + *size as usize) else { break };
        texts.push(t);
        i += 1 + *size as usize;
    }
    for g in 0..n {
        let k = u16be(post, 34 + g * 2).unwrap_or(0) as usize;
        // The first 258 are the ones of Mac, nearly in the order of its codes.
        let mut text = String::new();
        match k {
            3..=97 => text.push((k as u8 + 29) as char),
            98..=225 => text.extend(glyphs::by_code(glyphs::Base::Mac, k as u8 + 30)),
            _ => {
                if let Some(t) = k.checked_sub(258).and_then(|k| texts.get(k)) {
                    glyphs::by_name(&String::from_utf8_lossy(t), &mut text);
                }
            }
        }
        if !text.is_empty() {
            names.insert(g as u32, text);
        }
    }
}

/// An index of CFF: its items, and where it ends.
fn index(b: &[u8], at: usize) -> Option<(Vec<&[u8]>, usize)> {
    let n = u16be(b, at)? as usize;
    if n == 0 {
        return Some((Vec::new(), at + 2));
    }
    let size = *b.get(at + 2)? as usize;
    if !(1..=4).contains(&size) {
        return None;
    }
    let offset = |i: usize| {
        let o = b.get(at + 3 + i * size..at + 3 + (i + 1) * size)?;
        Some(o.iter().fold(0usize, |n, b| n << 8 | *b as usize))
    };
    let base = at + 2 + (n + 1) * size;
    let mut all = Vec::with_capacity(n);
    for i in 0..n {
        all.push(b.get(base + offset(i)?..base + offset(i + 1)?)?);
    }
    Some((all, base + offset(n)?))
}

/// The numbers of a dictionary of CFF, by operator.
fn dict(b: &[u8]) -> HashMap<u16, Vec<f64>> {
    let (mut all, mut values, mut i) = (HashMap::new(), Vec::new(), 0);
    while let Some(&c) = b.get(i) {
        i += 1;
        let next = |k: usize| b.get(i + k).copied().unwrap_or(0);
        match c {
            0..=21 => {
                let op = if c == 12 { 1200 + next(0) as u16 } else { c as u16 };
                i += (c == 12) as usize;
                all.insert(op, std::mem::take(&mut values));
            }
            28 => {
                values.push(i16::from_be_bytes([next(0), next(1)]) as f64);
                i += 2;
            }
            29 => {
                values.push(i32::from_be_bytes([next(0), next(1), next(2), next(3)]) as f64);
                i += 4;
            }
            30 => {
                // None of the decimal ones is used here.
                while b.get(i).is_some_and(|b| b & 15 != 15 && b >> 4 != 15) {
                    i += 1;
                }
                i += 1;
                values.push(0.0);
            }
            32..=246 => values.push(c as f64 - 139.0),
            247..=250 => {
                values.push((c as f64 - 247.0) * 256.0 + next(0) as f64 + 108.0);
                i += 1;
            }
            251..=254 => {
                values.push(-(c as f64 - 251.0) * 256.0 - next(0) as f64 - 108.0);
                i += 1;
            }
            _ => {}
        }
    }
    all
}

/// The first of the names that every CFF knows, from the one numbered 1.
const CFF_NAMES: &str = "space exclam quotedbl numbersign dollar percent ampersand quoteright parenleft parenright \
    asterisk plus comma hyphen period slash zero one two three four five six seven eight nine colon semicolon less \
    equal greater question at A B C D E F G H I J K L M N O P Q R S T U V W X Y Z bracketleft backslash bracketright \
    asciicircum underscore quoteleft a b c d e f g h i j k l m n o p q r s t u v w x y z braceleft bar braceright \
    asciitilde exclamdown cent sterling fraction yen florin section currency quotesingle quotedblleft guillemotleft \
    guilsinglleft guilsinglright fi fl endash dagger daggerdbl periodcentered paragraph bullet quotesinglbase \
    quotedblbase quotedblright guillemotright ellipsis perthousand questiondown grave acute circumflex tilde macron \
    breve dotaccent dieresis ring cedilla hungarumlaut ogonek caron emdash AE ordfeminine Lslash Oslash OE \
    ordmasculine ae dotlessi lslash oslash oe germandbls onesuperior logicalnot mu trademark Eth onehalf plusminus \
    Thorn onequarter divide brokenbar degree thorn threequarters twosuperior registered minus eth multiply \
    threesuperior copyright Aacute Acircumflex Adieresis Agrave Aring Atilde Ccedilla Eacute Ecircumflex Edieresis \
    Egrave Iacute Icircumflex Idieresis Igrave Ntilde Oacute Ocircumflex Odieresis Ograve Otilde Scaron Uacute \
    Ucircumflex Udieresis Ugrave Yacute Ydieresis Zcaron aacute acircumflex adieresis agrave aring atilde ccedilla \
    eacute ecircumflex edieresis egrave iacute icircumflex idieresis igrave ntilde oacute ocircumflex odieresis \
    ograve otilde scaron uacute ucircumflex udieresis ugrave yacute ydieresis zcaron";

fn compact(b: &[u8], known: &mut Known) -> Option<()> {
    let (_, at) = index(b, *b.get(2)? as usize)?;
    let (tops, at) = index(b, at)?;
    let (strings, _) = index(b, at)?;
    let top = dict(tops.first()?);
    let value = |op: u16| top.get(&op).and_then(|v| v.first()).map(|n| *n as usize);
    if top.contains_key(&1230) {
        // Its glyphs have only numbers.
        return None;
    }
    let count = u16be(b, value(17)?)? as usize;
    let standard: Vec<&str> = CFF_NAMES.split_ascii_whitespace().collect();
    let text_of = |id: usize| {
        let mut text = String::new();
        match id {
            0 => {}
            1..=228 => {
                glyphs::by_name(standard.get(id - 1).unwrap_or(&""), &mut text);
            }
            _ => {
                let name = id.checked_sub(391).and_then(|i| strings.get(i)).copied().unwrap_or(b"");
                glyphs::by_name(&String::from_utf8_lossy(name), &mut text);
            }
        }
        text
    };
    let mut ids = vec![0usize];
    match value(15).unwrap_or(0) {
        0..=2 => ids.extend(1..count.min(229)),
        at => {
            let format = *b.get(at)?;
            let mut i = at + 1;
            while ids.len() < count {
                let Some(first) = u16be(b, i) else { break };
                i += 2;
                let more = match format {
                    0 => 0,
                    1 => *b.get(i)? as usize,
                    _ => u16be(b, i)? as usize,
                };
                i += format.min(2) as usize;
                ids.extend((first as usize..=first as usize + more).take(count - ids.len()));
            }
        }
    }
    let texts: Vec<String> = ids.into_iter().map(text_of).collect();
    match value(16).unwrap_or(0) {
        0 | 1 => {
            // The standard one: the codes of Adobe, by letter.
            for code in 0..=255u8 {
                if let Some(c) = glyphs::by_code(glyphs::Base::Standard, code) {
                    known.codes.entry(code as u32).or_insert(c.into());
                }
            }
        }
        at => {
            let format = *b.get(at)? & 0x7f;
            let n = *b.get(at + 1)? as usize;
            let mut glyph = 1;
            let mut put = |code: usize, glyph: usize| {
                if let Some(t) = texts.get(glyph).filter(|t| !t.is_empty()) {
                    known.codes.insert(code as u32, t.clone());
                }
            };
            for k in 0..n {
                if format == 0 {
                    put(*b.get(at + 2 + k)? as usize, k + 1);
                } else {
                    let (first, left) = (*b.get(at + 2 + k * 2)? as usize, *b.get(at + 3 + k * 2)? as usize);
                    for c in first..=first + left {
                        put(c, glyph);
                        glyph += 1;
                    }
                }
            }
        }
    }
    known.glyphs.extend((0u32..).zip(texts).filter(|(_, t)| !t.is_empty()));
    Some(())
}

/// The start of a Type 1 font is a program in clear, with lines like `dup 65 /A put`.
fn type1(b: &[u8], known: &mut Known) {
    let end = find(b, b"eexec").unwrap_or(b.len()).min(256 << 10);
    let Some(start) = find(&b[..end], b"/Encoding") else { return };
    let text = String::from_utf8_lossy(&b[start + 9..end]).replace('/', " /");
    let mut words = text.split_ascii_whitespace();
    if words.clone().next() == Some("StandardEncoding") {
        for code in 0..=255u8 {
            if let Some(c) = glyphs::by_code(glyphs::Base::Standard, code) {
                known.codes.insert(code as u32, c.into());
            }
        }
        return;
    }
    while let Some(w) = words.next() {
        match w {
            "dup" => {
                let code = words.next().and_then(|c| c.parse().ok());
                let name = words.next().and_then(|n| n.strip_prefix('/'));
                if let (Some(code @ 0..=255), Some(name)) = (code, name) {
                    let mut text = String::new();
                    if glyphs::by_name(name, &mut text) {
                        known.codes.insert(code, text);
                    }
                }
            }
            "def" | "readonly" if !known.codes.is_empty() => break,
            _ => {}
        }
    }
}
