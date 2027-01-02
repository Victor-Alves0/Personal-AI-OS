//! Rich Text Format.

use crate::encoding::{Decoder, Encoding, by_page, western};
use crate::input::{Input, Res, Stop};
use crate::out::Out;
use std::collections::HashMap;
use std::io::{BufReader, Read};

/// Deeper groups are counted but not kept.
const MAX_DEPTH: usize = 4096;
const MAX_FONTS: usize = 10_000;

#[derive(Clone, Copy)]
struct Group {
    skip: bool,
    /// Bytes that stand for a character of `\u`, for old readers.
    after_unicode: u8,
    font: i32,
    fonts: bool,
}

/// Groups that are not text of the document.
const SKIP: &[&str] = &[
    "author",
    "bkmkend",
    "bkmkstart",
    "blipuid",
    "category",
    "colorschememapping",
    "colortbl",
    "comment",
    "company",
    "datafield",
    "datastore",
    "defchp",
    "defpap",
    "do",
    "doccomm",
    "docvar",
    "falt",
    "filetbl",
    "fldinst",
    "fontemb",
    "fontfile",
    "generator",
    "info",
    "keycode",
    "keywords",
    "latentstyles",
    "listoverridetable",
    "listtable",
    "lsdlockedexcept",
    "manager",
    "mmathPr",
    "nonesttables",
    "objclass",
    "objdata",
    "objname",
    "operator",
    "panose",
    "pict",
    "pgptbl",
    "private",
    "revtbl",
    "rsidtbl",
    "rxe",
    "sn",
    "stylesheet",
    "sv",
    "tc",
    "tcn",
    "themedata",
    "title",
    "subject",
    "upr",
    "userprops",
    "wgrffmtfilter",
    "xe",
    "xmlnstbl",
];

struct Reader<'r> {
    from: BufReader<Box<dyn Read + 'r>>,
    back: Option<u8>,
}

impl Reader<'_> {
    fn next(&mut self) -> Option<u8> {
        if let Some(b) = self.back.take() {
            return Some(b);
        }
        let mut b = [0];
        self.from.read_exact(&mut b).ok().map(|_| b[0])
    }
}

struct Text<'t, 'o> {
    out: &'t mut Out<'o>,
    /// Bytes of an old encoding, until something else comes.
    bytes: Vec<u8>,
    encoding: Encoding,
    /// The first half of a character written as two `\u`.
    half: Option<u16>,
}

impl Text<'_, '_> {
    fn flush(&mut self) -> Res<()> {
        if !self.bytes.is_empty() {
            let mut s = String::new();
            Decoder::new(self.encoding).decode(&self.bytes, true, &mut s);
            self.bytes.clear();
            self.out.text(&s)?;
        }
        Ok(())
    }

    fn byte(&mut self, b: u8, encoding: Encoding) -> Res<()> {
        if self.encoding != encoding || (self.bytes.len() > 8192 && b < 0x80) || self.bytes.len() > 16_384 {
            self.flush()?;
            self.encoding = encoding;
        }
        self.bytes.push(b);
        Ok(())
    }

    fn put(&mut self, s: &str) -> Res<()> {
        self.flush()?;
        self.out.text(s)
    }
}

pub fn text(input: &Input, out: &mut Out) -> Res<()> {
    let mut r = Reader { from: BufReader::with_capacity(32 << 10, Box::new(input.range(0, input.size))), back: None };
    let mut page = western();
    let mut fonts: HashMap<i32, Encoding> = HashMap::new();
    let mut group = Group { skip: false, after_unicode: 1, font: -1, fonts: false };
    let (mut groups, mut deeper): (Vec<Group>, u64) = (Vec::new(), 0);
    let mut ignore = 0;
    // `{\*\name`: who does not know the name skips the group.
    let mut optional = false;
    let mut t = Text { out, bytes: Vec::new(), encoding: page, half: None };
    let mut started = false;
    while let Some(b) = r.next() {
        match b {
            b'{' => {
                started = true;
                (optional, ignore) = (false, 0);
                if groups.len() < MAX_DEPTH { groups.push(group) } else { deeper += 1 }
            }
            b'}' => {
                (optional, ignore) = (false, 0);
                if deeper > 0 {
                    deeper -= 1;
                } else if let Some(g) = groups.pop() {
                    group = g;
                    if groups.is_empty() {
                        break;
                    }
                }
            }
            b'\r' | b'\n' | 0 => {}
            b'\\' => {
                let Some(c) = r.next() else { break };
                if !c.is_ascii_alphabetic() {
                    match c {
                        b'\'' => {
                            let digit = |b: Option<u8>| b.and_then(|b| (b as char).to_digit(16));
                            let (Some(h), Some(l)) = (digit(r.next()), digit(r.next())) else { continue };
                            if ignore > 0 {
                                ignore -= 1;
                            } else if !group.skip {
                                let e = fonts.get(&group.font).copied().unwrap_or(page);
                                t.byte((h * 16 + l) as u8, e)?;
                            }
                        }
                        b'*' => optional = true,
                        _ if group.skip => {}
                        b'~' => t.put("\u{a0}")?,
                        b'_' => t.put("-")?,
                        b'\n' | b'\r' => {
                            t.flush()?;
                            t.out.line()
                        }
                        b'\\' | b'{' | b'}' if ignore > 0 => ignore -= 1,
                        b'\\' | b'{' | b'}' => t.byte(c, t.encoding)?,
                        _ => {}
                    }
                    continue;
                }
                let (mut word, mut number, mut minus) = (String::from(c as char), None, false);
                let mut c = r.next();
                while let Some(b) = c.filter(u8::is_ascii_alphabetic) {
                    if word.len() < 32 {
                        word.push(b as char);
                    }
                    c = r.next();
                }
                if c == Some(b'-') {
                    minus = true;
                    c = r.next();
                }
                while let Some(b) = c.filter(u8::is_ascii_digit) {
                    number = Some(number.unwrap_or(0i64).saturating_mul(10).saturating_add((b - b'0') as i64));
                    c = r.next();
                }
                if c != Some(b' ') {
                    r.back = c;
                }
                let number = number.map(|n| if minus { -n } else { n }.clamp(i32::MIN as i64, i32::MAX as i64) as i32);
                let n = number.unwrap_or(0);
                match word.as_str() {
                    // Bytes of a picture, where braces mean nothing.
                    "bin" => {
                        let mut left = n.max(0) as u64;
                        left -= (left > 0 && r.back.take().is_some()) as u64;
                        std::io::copy(&mut (&mut r.from).take(left), &mut std::io::sink())?;
                    }
                    "ansicpg" => {
                        page = by_page(n.max(0) as u32).unwrap_or(page);
                    }
                    "mac" => page = by_page(10000).unwrap_or(page),
                    "pc" => page = by_page(437).unwrap_or(page),
                    "pca" => page = by_page(850).unwrap_or(page),
                    "fonttbl" => (group.fonts, group.skip) = (true, true),
                    "f" => group.font = n,
                    "fcharset" if group.fonts && fonts.len() < MAX_FONTS => {
                        let found = match n {
                            0 | 1 => None,
                            77 => by_page(10000),
                            128 => by_page(932),
                            129 | 130 => by_page(949),
                            134 => by_page(936),
                            136 => by_page(950),
                            161 => by_page(1253),
                            162 => by_page(1254),
                            163 => by_page(1258),
                            177 => by_page(1255),
                            178..=180 => by_page(1256),
                            186 => by_page(1257),
                            204 => by_page(1251),
                            222 => by_page(874),
                            238 => by_page(1250),
                            255 => by_page(850),
                            _ => None,
                        };
                        if let Some(e) = found {
                            fonts.insert(group.font, e);
                        } else if n == 0 {
                            fonts.insert(group.font, western());
                        }
                    }
                    "uc" => group.after_unicode = n.clamp(0, 255) as u8,
                    w if SKIP.contains(&w) => group.skip = true,
                    // The same text as the group before, but in Unicode.
                    "ud" => group.skip = false,
                    // These may be marked as optional, but have text.
                    "shptxt" | "fldrslt" | "footnote" | "annotation" | "nesttableprops" | "shpinst" => {}
                    _ if optional => group.skip = true,
                    _ if group.skip => {}
                    "u" => {
                        ignore = group.after_unicode as u32;
                        let unit = n as u16;
                        t.flush()?;
                        let half = t.half.take();
                        let units = half.into_iter().chain([unit]);
                        if (0xd800..0xdc00).contains(&unit) {
                            t.half = Some(unit);
                        } else {
                            // Symbol fonts put their signs here.
                            let s: String = char::decode_utf16(units)
                                .filter_map(|c| c.ok())
                                .filter(|c| !matches!(*c as u32, 0xf000..0xf100))
                                .collect();
                            t.out.text(&s)?;
                        }
                        optional = false;
                        continue;
                    }
                    "par" | "line" | "softline" => {
                        t.flush()?;
                        t.out.line()
                    }
                    "sect" | "page" | "softpage" => {
                        t.flush()?;
                        t.out.gap()
                    }
                    "tab" => {
                        t.flush()?;
                        t.out.tab()
                    }
                    "cell" | "nestcell" => {
                        t.flush()?;
                        t.out.close_cell()
                    }
                    "row" | "nestrow" => {
                        t.flush()?;
                        t.out.line()
                    }
                    "emdash" => t.put("—")?,
                    "endash" => t.put("–")?,
                    "emspace" | "enspace" | "qmspace" => t.put(" ")?,
                    "bullet" => t.put("•")?,
                    "lquote" => t.put("‘")?,
                    "rquote" => t.put("’")?,
                    "ldblquote" => t.put("“")?,
                    "rdblquote" => t.put("”")?,
                    _ => {}
                }
                (optional, ignore) = (false, 0);
            }
            _ if !started => return Err(Stop::Broken),
            _ if ignore > 0 => ignore -= 1,
            _ if group.skip => {}
            b'\t' => {
                t.flush()?;
                t.out.tab()
            }
            b if b < 0x80 => {
                let e = if t.bytes.is_empty() { page } else { t.encoding };
                t.byte(b, e)?
            }
            b => {
                let e = fonts.get(&group.font).copied().unwrap_or(page);
                t.byte(b, e)?
            }
        }
    }
    t.flush()
}
