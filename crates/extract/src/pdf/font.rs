//! From the bytes of a text to its letters, and how wide they are.

use super::cmap::Cmap;
use super::file::File;
use super::fontfile::{self, Known};
use super::glyphs::{self, Base};
use super::object::{Dict, Value};
use crate::encoding::{Encoding, by_name, decode, western};
use crate::input::all;
use std::rc::Rc;

const MAX_FONT: usize = 16 << 20;
const MAX_WIDTHS: usize = 200_000;

/// How the codes of a font of many glyphs say which letter they are.
enum Codes {
    /// Two bytes, the number of the glyph.
    Glyphs,
    /// The encoding of a system, written in the file only by name.
    Letters(Encoding),
    /// Two bytes of an encoding without the bit that marks them.
    Jis,
    Own(Cmap),
}

enum Kind {
    Simple {
        texts: Vec<String>,
        widths: Vec<f32>,
    },
    Wide {
        codes: Codes,
        unicode: Cmap,
        known: Known,
        places: Option<Vec<u8>>,
        widths: Vec<(u32, u32, f32)>,
        each: f32,
        latin: bool,
    },
}

pub struct Font {
    kind: Kind,
    /// From the units of a glyph to the ones of text.
    pub unit: f32,
    pub vertical: bool,
    pub weight: usize,
}

impl Font {
    pub fn read(file: &File, dict: &Dict) -> Font {
        let unicode = match file.at(dict, "ToUnicode") {
            Value::Stream(s) => file.open_stream(&s).map(Cmap::read).unwrap_or_default(),
            _ => Cmap::default(),
        };
        if file.at(dict, "Subtype").name() == "Type0" { wide(file, dict, unicode) } else { simple(file, dict, unicode) }
    }

    /// Calls `each` with the text of every code, its width, and whether it is a space of one byte.
    pub fn show(&self, text: &[u8], each: &mut dyn FnMut(&str, f32, bool)) {
        let mut s = String::new();
        match &self.kind {
            Kind::Simple { texts, widths } => {
                for b in text {
                    each(&texts[*b as usize], widths[*b as usize], *b == 32)
                }
            }
            Kind::Wide { codes, unicode, known, places, widths, each: usual, latin } => {
                let mut rest = text;
                while !rest.is_empty() {
                    let (code, n) = match codes {
                        Codes::Own(c) if c.has_spaces() => c.next(rest),
                        Codes::Letters(e) => letters(*e, rest),
                        _ => (rest.iter().take(2).fold(0, |n, b| n << 8 | *b as u32), 2),
                    };
                    let n = n.clamp(1, rest.len());
                    let bytes = &rest[..n];
                    rest = &rest[n..];
                    s.clear();
                    let glyph = match codes {
                        Codes::Glyphs => Some(code),
                        Codes::Own(c) => c.number(code).or(c.is_empty().then_some(code)),
                        _ => None,
                    };
                    if !unicode.letters(code, &mut s) {
                        match codes {
                            Codes::Letters(e) => s = decode(bytes, *e),
                            Codes::Jis => {
                                let bytes: Vec<u8> = bytes.iter().map(|b| b | 0x80).collect();
                                s = decode(&bytes, Encoding::EucJp)
                            }
                            _ => {
                                let cid = glyph.unwrap_or(0);
                                let place = match places {
                                    None => cid,
                                    Some(p) => crate::input::u16be(p, cid as usize * 2).unwrap_or(0) as u32,
                                };
                                if let Some(t) = known.glyphs.get(&place) {
                                    s.push_str(t)
                                } else if *latin && (1..95).contains(&cid) {
                                    // All the collections of Adobe start like this.
                                    s.push((cid as u8 + 31) as char)
                                }
                            }
                        }
                        s.retain(|c| c != '\u{fffd}' && !c.is_control());
                    }
                    let width = glyph.and_then(|g| {
                        let i = widths.partition_point(|w| w.0 <= g);
                        widths.get(i.checked_sub(1)?).filter(|w| g <= w.1).map(|w| w.2)
                    });
                    let half = glyph.is_none() && s.chars().all(|c| c < '\u{250}');
                    each(&s, width.unwrap_or(if half { usual / 2.0 } else { *usual }), n == 1 && code == 32)
                }
            }
        }
    }
}

/// How many bytes the next character has in an encoding.
fn letters(e: Encoding, text: &[u8]) -> (u32, usize) {
    let lead = text[0];
    let n = match e {
        Encoding::Utf16Be if matches!(lead, 0xd8..=0xdb) => 4,
        Encoding::Utf16Be => 2,
        Encoding::Utf8 => match lead {
            0xf0.. => 4,
            0xe0.. => 3,
            0xc0.. => 2,
            _ => 1,
        },
        Encoding::ShiftJis if (0xa0..0xe0).contains(&lead) => 1,
        _ if lead < 0x81 => 1,
        _ => 2,
    };
    (text.iter().take(n).fold(0, |c, b| c << 8 | *b as u32), n)
}

fn named(name: &str) -> Codes {
    let starts = |all: &[&str]| all.iter().any(|s| name.starts_with(s));
    if name.contains("UTF8") {
        Codes::Letters(Encoding::Utf8)
    } else if name.contains("UCS2") || name.contains("UTF16") {
        Codes::Letters(Encoding::Utf16Be)
    } else if name.contains("RKSJ") {
        Codes::Letters(Encoding::ShiftJis)
    } else if starts(&["GB", "GBK"]) && !name.contains("GBT") {
        Codes::Letters(Encoding::Gb18030)
    } else if starts(&["B5", "ETen", "HKscs", "HKdl", "HKm", "ETHK"]) {
        Codes::Letters(Encoding::Big5)
    } else if starts(&["KSC"]) {
        Codes::Letters(Encoding::Uhc)
    } else if starts(&["EUC"]) {
        Codes::Letters(Encoding::EucJp)
    } else if matches!(name, "H" | "V") {
        Codes::Jis
    } else {
        Codes::Glyphs
    }
}

fn font_file(file: &File, descriptor: &Dict) -> Known {
    for key in ["FontFile2", "FontFile3", "FontFile"] {
        if let Value::Stream(s) = file.at(descriptor, key) {
            if let Some(mut from) = file.open_stream(&s) {
                return fontfile::read(&all(&mut *from, MAX_FONT));
            }
        }
    }
    Known::default()
}

fn wide(file: &File, dict: &Dict, unicode: Cmap) -> Font {
    let below = file.at(dict, "DescendantFonts").list().first().map(|v| file.follow(v)).unwrap_or(Value::Null);
    let below: Rc<Dict> = below.dict().cloned().unwrap_or_default();
    let (codes, vertical) = match file.at(dict, "Encoding") {
        Value::Stream(s) => {
            let map = file.open_stream(&s).map(Cmap::read).unwrap_or_default();
            let base = map.base.clone().unwrap_or_else(|| file.at(&s.dict, "UseCMap").name().to_string());
            let vertical = map.vertical || file.at(&s.dict, "WMode").int() == Some(1);
            // One that only goes on from another is that other.
            (if map.is_empty() { named(&base) } else { Codes::Own(map) }, vertical)
        }
        v => (named(v.name()), v.name().ends_with("-V") || v.name() == "V"),
    };
    let descriptor = file.at(&below, "FontDescriptor");
    let needs = unicode.is_empty() && matches!(codes, Codes::Glyphs | Codes::Own(_));
    let known = descriptor.dict().filter(|_| needs).map(|d| font_file(file, d)).unwrap_or_default();
    let places = match file.at(&below, "CIDToGIDMap") {
        Value::Stream(s) if needs => file.open_stream(&s).map(|mut f| all(&mut *f, 128 << 10)),
        _ => None,
    };
    let info = file.at(&below, "CIDSystemInfo");
    let ordering = info.dict().map(|d| file.at(d, "Ordering"));
    let latin = ordering
        .as_ref()
        .and_then(|o| o.text())
        .is_some_and(|o| [&b"Japan1"[..], b"GB1", b"CNS1", b"Korea1", b"KR"].contains(&o));
    let mut widths = Vec::new();
    let list = file.at(&below, "W");
    let mut values = list.list().iter();
    while let (Some(first), true) = (values.next(), widths.len() < MAX_WIDTHS) {
        let Some(first) = file.follow(first).int().and_then(|n| u32::try_from(n).ok()) else { continue };
        match values.next().map(|v| file.follow(v)) {
            Some(Value::List(l)) => {
                for (i, w) in l.iter().enumerate().take(MAX_WIDTHS) {
                    let id = first.saturating_add(i as u32);
                    widths.push((id, id, file.follow(w).number().unwrap_or(0.0) as f32));
                }
            }
            Some(Value::Number(last)) => {
                let w = values.next().and_then(|v| file.follow(v).number()).unwrap_or(0.0);
                widths.push((first, last.clamp(0.0, 65535.0) as u32, w as f32));
            }
            _ => {}
        }
    }
    widths.sort_by_key(|w| w.0);
    let each = file.at(&below, "DW").number().unwrap_or(1000.0) as f32;
    let weight = 1000 + unicode.weight() + widths.len() * 12 + (known.glyphs.len() + known.codes.len()) * 60;
    Font { kind: Kind::Wide { codes, unicode, known, places, widths, each, latin }, unit: 0.001, vertical, weight }
}

fn simple(file: &File, dict: &Dict, unicode: Cmap) -> Font {
    let name = file.at(dict, "BaseFont");
    let name = name.name().split_once('+').map_or(name.name(), |n| n.1).to_string();
    let descriptor = file.at(dict, "FontDescriptor");
    let encoding = file.at(dict, "Encoding");
    let subtype = file.at(dict, "Subtype");
    let base = |n: &str| match n {
        "WinAnsiEncoding" => Some(Base::Windows),
        "MacRomanEncoding" => Some(Base::Mac),
        "StandardEncoding" => Some(Base::Standard),
        _ => None,
    };
    let said = base(encoding.name()).or_else(|| encoding.dict().and_then(|d| base(file.at(d, "BaseEncoding").name())));
    let first = file.at(dict, "FirstChar").int().unwrap_or(0);
    let list = file.at(dict, "Widths");
    // What ToUnicode forgets, and no encoding says, is in the font.
    let forgets = || {
        let used = (first..256).zip(list.list()).filter(|(_, w)| file.follow(w).number() != Some(0.0));
        used.into_iter().any(|(code, _)| !unicode.letters(code as u32, &mut String::new()))
    };
    let needs = unicode.is_empty() || (matches!(encoding, Value::Null) && forgets());
    let known = descriptor.dict().filter(|_| needs).map(|d| font_file(file, d)).unwrap_or_default();
    let usual = if name.contains("Symbol") && !name.contains("Segoe") {
        Base::Symbol
    } else if name.contains("Dingbats") {
        Base::Dingbats
    } else if subtype.name() == "Type3" || name.contains("Wingdings") || name.contains("Webdings") {
        Base::None
    } else if subtype.name() == "TrueType" {
        Base::Windows
    } else {
        Base::Standard
    };
    let mut names: Vec<Option<Rc<str>>> = vec![None; 256];
    if let Some(d) = encoding.dict() {
        let mut code = 0usize;
        for v in file.at(d, "Differences").list() {
            match file.follow(v) {
                Value::Number(n) => code = n.clamp(0.0, 256.0) as usize,
                Value::Name(n) => {
                    if let Some(to) = names.get_mut(code) {
                        *to = Some(n);
                    }
                    code += 1;
                }
                _ => {}
            }
        }
    }
    let old = by_name(&page_of(&name)).unwrap_or(western());
    let texts: Vec<String> = (0..=255u8)
        .map(|code| {
            let mut s = String::new();
            if unicode.letters(code as u32, &mut s) {
                return s;
            }
            if let Some(n) = &names[code as usize] {
                glyphs::by_name(n, &mut s);
                if s.is_empty() {
                    s.extend(known.codes.get(&(code as u32)).cloned());
                }
                return s;
            }
            let own = known.codes.get(&(code as u32));
            match said {
                // The program in the font knows better than what is usual.
                None if own.is_some() => s.extend(own.cloned()),
                None if !known.codes.is_empty() && usual != Base::Standard => {}
                Some(Base::Windows) if code >= 0x80 && old != western() => s.extend(crate::encoding::single(old, code)),
                _ => s.extend(glyphs::by_code(said.unwrap_or(usual), code)),
            }
            s
        })
        .collect();
    let missing = descriptor.dict().and_then(|d| file.at(d, "MissingWidth").number());
    let widths = (0..256i64)
        .map(|code| {
            let w = usize::try_from(code - first).ok().and_then(|i| list.list().get(i));
            match w.and_then(|v| file.follow(v).number()).or(missing.filter(|_| !list.list().is_empty())) {
                Some(w) => w as f32,
                None => texts[code as usize].chars().next().map_or(0.0, |c| glyphs::width(&name, c)),
            }
        })
        .collect();
    let matrix = file.at(dict, "FontMatrix");
    let unit = match (subtype.name(), matrix.list().first().and_then(|v| v.number())) {
        ("Type3", Some(n)) => n as f32,
        _ => 0.001,
    };
    Font { kind: Kind::Simple { texts, widths }, unit, vertical: false, weight: 20_000 }
}

/// Old programs wrote other alphabets as if they were Western, in fonts with a name like `Arial,Cyr`.
fn page_of(name: &str) -> String {
    let name = name.trim_end_matches("Bold").trim_end_matches(['-', ',']);
    let pages = [("Cyr", 1251), ("CYR", 1251), ("CE", 1250), ("Greek", 1253), ("Tur", 1254), ("Baltic", 1257)];
    pages.iter().find(|(e, _)| name.ends_with(e)).map_or(String::new(), |p| format!("cp{}", p.1))
}
