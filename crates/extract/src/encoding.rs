//! Turns bytes of any encoding into text, and finds out which encoding it is.
//!
//! The tables in `tables/` have the characters in the order of their codes, one
//! line for each encoding or first byte. U+FFFD stands for a code without one.

use crate::input::{Res, fill};
use std::io::Read;
use std::sync::OnceLock;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Encoding {
    Utf8,
    Utf16Le,
    Utf16Be,
    /// A line of `single.txt`.
    Single(u8),
    ShiftJis,
    EucJp,
    Iso2022Jp,
    Gb18030,
    Big5,
    Uhc,
}
use Encoding::*;

const NONE: char = '\u{fffd}';

struct Singles {
    names: Vec<&'static str>,
    upper: Vec<[char; 128]>,
}

fn singles() -> &'static Singles {
    static TABLE: OnceLock<Singles> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut all = Singles { names: Vec::new(), upper: Vec::new() };
        for line in include_str!("tables/single.txt").lines() {
            let (name, chars) = line.split_once(' ').unwrap_or((line, ""));
            let mut upper = [NONE; 128];
            upper.iter_mut().zip(chars.chars()).for_each(|(to, c)| *to = c);
            all.names.push(name);
            all.upper.push(upper);
        }
        all
    })
}

/// Rows of characters for the encodings of two bytes. Zero is none.
struct Double {
    width: usize,
    chars: Vec<u16>,
}

impl Double {
    fn load(text: &str, width: usize) -> Double {
        let mut chars = Vec::new();
        for line in text.lines() {
            let start = chars.len();
            chars.extend(line.chars().map(|c| if c == NONE { 0 } else { c as u32 as u16 }));
            chars.resize(start + width, 0);
        }
        Double { width, chars }
    }

    fn get(&self, row: usize, column: usize) -> Option<char> {
        if column >= self.width {
            return None;
        }
        self.chars.get(row * self.width + column).filter(|c| **c != 0).and_then(|c| char::from_u32(*c as u32))
    }
}

macro_rules! double {
    ($name:ident, $file:literal, $width:literal) => {
        fn $name() -> &'static Double {
            static TABLE: OnceLock<Double> = OnceLock::new();
            TABLE.get_or_init(|| Double::load(include_str!($file), $width))
        }
    };
}
double!(shift_jis, "tables/shift_jis.txt", 188);
double!(gbk, "tables/gbk.txt", 190);
double!(big5, "tables/big5.txt", 157);
double!(uhc, "tables/uhc.txt", 178);

/// The encoding with this name, as web pages, mails and programs write it.
pub fn by_name(name: &str) -> Option<Encoding> {
    let name: String = name.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>().to_ascii_lowercase();
    let single = |name: &str| singles().names.iter().position(|n| *n == name).map(|i| Single(i as u8));
    Some(match name.as_str() {
        "utf8" | "unicode11utf8" => Utf8,
        // Written in ASCII to be found, so in truth it is not UTF-16.
        "utf16" | "utf16le" | "unicode" | "ucs2" => Utf16Le,
        "utf16be" => Utf16Be,
        "shiftjis" | "sjis" | "xsjis" | "mskanji" | "windows31j" | "cp932" | "ms932" | "cswindows31j" => ShiftJis,
        "eucjp" | "xeucjp" | "ujis" => EucJp,
        "iso2022jp" | "iso2022jp1" | "iso2022jp2" | "iso2022jpms" | "jis" => Iso2022Jp,
        "gb2312" | "gbk" | "gb18030" | "euccn" | "xgbk" | "cp936" | "ms936" | "gb231280" | "chinese" => Gb18030,
        "big5" | "big5hkscs" | "xxbig5" | "cnbig5" | "cp950" | "big5eten" => Big5,
        "euckr" | "ksc5601" | "ksc56011987" | "ksc56011989" | "cp949" | "uhc" | "windows949" | "ms949" | "korean" => {
            Uhc
        }
        "usascii" | "ascii" | "latin1" | "iso88591" | "l1" | "ansi" | "cp819" => return single("cp1252"),
        // Kept by the web as their supersets of Windows.
        "iso88599" | "latin5" => return single("cp1254"),
        "iso885911" | "tis620" => return single("cp874"),
        "latin2" => return single("iso88592"),
        "latin9" => return single("iso885915"),
        "iso88598i" | "iso88598e" => return single("iso88598"),
        "iso88596i" | "iso88596e" => return single("iso88596"),
        "koi8" | "koi" => return single("koi8r"),
        "macintosh" | "mac" | "xmacroman" => return single("macroman"),
        "macce" | "xmacce" => return single("maclatin2"),
        n => {
            let digits = n.trim_start_matches(|c: char| !c.is_ascii_digit());
            let windows =
                ["windows", "cp", "xcp", "ibm", "dos", "win", "ms"].iter().any(|p| n == format!("{p}{digits}"));
            return if windows {
                digits.parse().ok().and_then(by_page)
            } else {
                single(n).or_else(|| single(n.strip_prefix('x')?))
            };
        }
    })
}

/// The encoding with this number, as Windows calls them.
pub fn by_page(page: u32) -> Option<Encoding> {
    let name = match page {
        65001 => return Some(Utf8),
        1200 => return Some(Utf16Le),
        1201 => return Some(Utf16Be),
        932 => return Some(ShiftJis),
        936 | 54936 | 20936 => return Some(Gb18030),
        949 | 51949 | 1361 => return Some(Uhc),
        950 => return Some(Big5),
        51932 | 20932 => return Some(EucJp),
        50220..=50222 => return Some(Iso2022Jp),
        20866 => "koi8r".into(),
        21866 => "koi8u".into(),
        10000 | 32768 => "macroman".into(),
        10006 => "macgreek".into(),
        10007 => "maccyrillic".into(),
        10029 => "maclatin2".into(),
        10081 => "macturkish".into(),
        20127 | 28591 | 32769 => "cp1252".into(),
        28599 => "cp1254".into(),
        28592..=28606 => format!("iso8859{}", page - 28590),
        n => format!("cp{n}"),
    };
    singles().names.iter().position(|n| *n == name).map(|i| Single(i as u8))
}

pub fn western() -> Encoding {
    by_page(1252).unwrap_or(Utf8)
}

/// One character of an encoding of one byte.
pub fn single(encoding: Encoding, byte: u8) -> Option<char> {
    if byte < 0x80 {
        return Some(byte as char);
    }
    let Single(n) = encoding else { return None };
    singles().upper.get(n as usize).map(|t| t[byte as usize - 0x80]).filter(|c| *c != NONE)
}

/// The characters of the private area that GB 18030 writes with two bytes.
const GB_PRIVATE: [(u16, u16); 13] = [
    (0xe000, 0xe76b),
    (0xe76d, 0xe7c7),
    (0xe7c9, 0xe7e6),
    (0xe7f4, 0xe814),
    (0xe816, 0xe818),
    (0xe81e, 0xe81e),
    (0xe826, 0xe826),
    (0xe82b, 0xe82c),
    (0xe831, 0xe832),
    (0xe83b, 0xe83b),
    (0xe843, 0xe843),
    (0xe854, 0xe855),
    (0xe864, 0xe864),
];

/// The codes of four bytes are, in order, the characters without one of two.
fn gb_four(place: u32) -> Option<char> {
    static TABLE: OnceLock<Vec<u16>> = OnceLock::new();
    if place >= 189_000 {
        return char::from_u32(place - 189_000 + 0x10000);
    }
    let table = TABLE.get_or_init(|| {
        let mut taken = vec![false; 0x10000];
        gbk().chars.iter().for_each(|c| taken[*c as usize] = true);
        GB_PRIVATE.iter().for_each(|(a, b)| taken[*a as usize..=*b as usize].fill(true));
        taken[0xd800..0xe000].fill(true);
        (0x80..=0xffff).filter(|c| !taken[*c as usize]).collect()
    });
    table.get(place as usize).and_then(|c| char::from_u32(*c as u32))
}

fn wide(lead: u8, trail: u8, encoding: Encoding) -> Option<char> {
    let (l, t) = (lead as usize, trail as usize);
    match encoding {
        ShiftJis => {
            let row = if l >= 0xe0 { l - 0xc1 } else { l.checked_sub(0x81)? };
            shift_jis().get(row, t.checked_sub(0x40)?.checked_sub((t > 0x7f) as usize)?)
        }
        // Two rows of 94 share each first byte of Shift JIS.
        EucJp => {
            let (row, column) = (l.checked_sub(0xa1)?, t.checked_sub(0xa1)?);
            (column < 94).then(|| shift_jis().get(row / 2, row % 2 * 94 + column))?
        }
        Gb18030 if t != 0x7f => gbk().get(l.checked_sub(0x81)?, t.checked_sub(0x40)?.checked_sub((t > 0x7f) as usize)?),
        Big5 => {
            let column = if t >= 0xa1 { t - 0xa1 + 63 } else { t.checked_sub(0x40).filter(|c| *c < 63)? };
            big5().get(l.checked_sub(0x81)?, column)
        }
        Uhc => {
            let column = match trail {
                0x41..=0x5a => t - 0x41,
                0x61..=0x7a => t - 0x61 + 26,
                0x81..=0xfe => t - 0x81 + 52,
                _ => return None,
            };
            uhc().get(l.checked_sub(0x81)?, column)
        }
        _ => None,
    }
}

/// Decodes a stream: characters may be cut between two pieces.
pub struct Decoder {
    pub encoding: Encoding,
    rest: Vec<u8>,
    /// In ISO-2022-JP, two bytes for each character until the next escape.
    double: bool,
}

impl Decoder {
    pub fn new(encoding: Encoding) -> Decoder {
        Decoder { encoding, rest: Vec::new(), double: false }
    }

    pub fn decode(&mut self, bytes: &[u8], last: bool, out: &mut String) {
        let joined;
        let mut b = bytes;
        if !self.rest.is_empty() {
            self.rest.extend_from_slice(bytes);
            joined = std::mem::take(&mut self.rest);
            b = &joined;
        }
        let used = match self.encoding {
            Utf8 => utf8(b, out),
            Utf16Le => utf16(b, u16::from_le_bytes, out),
            Utf16Be => utf16(b, u16::from_be_bytes, out),
            Single(n) => {
                let upper = singles().upper.get(n as usize);
                out.extend(b.iter().map(|c| match c {
                    0..0x80 => *c as char,
                    _ => upper.map_or(NONE, |t| t[*c as usize - 0x80]),
                }));
                b.len()
            }
            Iso2022Jp => self.jis(b, out),
            _ => self.multi(b, out),
        };
        let rest = &b[used..];
        if last && !rest.is_empty() {
            out.push(NONE);
        } else {
            self.rest = rest.to_vec();
        }
    }

    fn multi(&self, b: &[u8], out: &mut String) -> usize {
        let mut i = 0;
        while let Some(&lead) = b.get(i) {
            if lead < 0x80 {
                let n = b[i..].iter().position(|c| *c >= 0x80).unwrap_or(b.len() - i);
                out.push_str(std::str::from_utf8(&b[i..i + n]).unwrap_or(""));
                i += n;
                continue;
            }
            if self.encoding == ShiftJis && (0xa1..=0xdf).contains(&lead) {
                out.push(char::from_u32(0xff61 + lead as u32 - 0xa1).unwrap_or(NONE));
                i += 1;
                continue;
            }
            let Some(&trail) = b.get(i + 1) else { return i };
            if self.encoding == EucJp && lead == 0x8e && (0xa1..=0xdf).contains(&trail) {
                out.push(char::from_u32(0xff61 + trail as u32 - 0xa1).unwrap_or(NONE));
                i += 2;
                continue;
            }
            if self.encoding == EucJp && lead == 0x8f {
                // The supplement of rare characters is not in our tables.
                if b.len() < i + 3 {
                    return i;
                }
                out.push(NONE);
                i += 3;
                continue;
            }
            if self.encoding == Gb18030 && trail.is_ascii_digit() {
                let (Some(&c), Some(&d)) = (b.get(i + 2), b.get(i + 3)) else { return i };
                if lead < 0xff && (0x81..0xff).contains(&c) && d.is_ascii_digit() && lead > 0x80 {
                    let n = |x: u8, from: u8| (x - from) as u32;
                    let place = ((n(lead, 0x81) * 10 + n(trail, b'0')) * 126 + n(c, 0x81)) * 10 + n(d, b'0');
                    out.push(gb_four(place).unwrap_or(NONE));
                    i += 4;
                    continue;
                }
            }
            match wide(lead, trail, self.encoding) {
                Some(c) => {
                    out.push(c);
                    i += 2;
                }
                // A letter of ASCII after a wrong byte is kept.
                None => {
                    out.push(NONE);
                    i += if trail < 0x80 { 1 } else { 2 };
                }
            }
        }
        i
    }

    fn jis(&mut self, b: &[u8], out: &mut String) -> usize {
        let mut i = 0;
        while let Some(&c) = b.get(i) {
            if c == 0x1b {
                let Some(code) = b.get(i + 1..i + 3) else { return i };
                self.double = code[0] == b'$';
                i += if code == b"$(" { 4 } else { 3 };
                if i > b.len() {
                    return b.len();
                }
            } else if self.double && c > 0x20 {
                let Some(&d) = b.get(i + 1) else { return i };
                out.push(wide(c | 0x80, d | 0x80, EucJp).unwrap_or(NONE));
                i += 2;
            } else {
                out.push(if c < 0x80 { c as char } else { NONE });
                i += 1;
            }
        }
        i
    }
}

fn utf8(mut b: &[u8], out: &mut String) -> usize {
    let all = b.len();
    loop {
        match std::str::from_utf8(b) {
            Ok(s) => {
                out.push_str(s);
                return all;
            }
            Err(e) => {
                let (good, bad) = b.split_at(e.valid_up_to());
                out.push_str(std::str::from_utf8(good).unwrap_or(""));
                let Some(n) = e.error_len() else { return all - bad.len() };
                out.push(NONE);
                b = &bad[n..];
            }
        }
    }
}

fn utf16(b: &[u8], number: fn([u8; 2]) -> u16, out: &mut String) -> usize {
    let mut used = b.len() & !1;
    let unit = |i: usize| number([b[i], b[i + 1]]);
    // Half of a pair waits for the other half.
    if used >= 2 && (0xd800..0xdc00).contains(&unit(used - 2)) {
        used -= 2;
    }
    out.extend(char::decode_utf16((0..used).step_by(2).map(unit)).map(|c| c.unwrap_or(NONE)));
    used
}

pub fn decode(bytes: &[u8], encoding: Encoding) -> String {
    let mut out = String::new();
    Decoder::new(encoding).decode(bytes, true, &mut out);
    out
}

pub fn from_utf16(bytes: &[u8]) -> String {
    decode(bytes, Utf16Le)
}

/// A text with no more information than its bytes.
pub fn guess(bytes: &[u8]) -> String {
    decode(bytes, if std::str::from_utf8(bytes).is_ok() { Utf8 } else { detect(bytes) })
}

/// The mark that says the encoding at the start, and its length.
pub fn mark(head: &[u8]) -> Option<(Encoding, usize)> {
    match head {
        [0xef, 0xbb, 0xbf, ..] => Some((Utf8, 3)),
        [0xff, 0xfe, ..] => Some((Utf16Le, 2)),
        [0xfe, 0xff, ..] => Some((Utf16Be, 2)),
        _ => None,
    }
}

/// UTF-16 without a mark: one of every two bytes repeats much more than the other.
pub fn utf16_without_mark(head: &[u8]) -> Option<Encoding> {
    let n = head.len() / 2;
    if n < 2 {
        return None;
    }
    let (mut zeros, mut breaks) = ([0, 0], [0, 0]);
    for pair in head.as_chunks::<2>().0 {
        zeros[0] += (pair[0] == 0) as usize;
        zeros[1] += (pair[1] == 0) as usize;
        breaks[0] += matches!(pair, [0, b' ' | b'\n' | b'\r'] | [0x30, 0 | 1 | 2]) as usize;
        breaks[1] += matches!(pair, [b' ' | b'\n' | b'\r', 0] | [0 | 1 | 2, 0x30]) as usize;
    }
    let found = if zeros[1] * 10 > n * 4 && zeros[0] * 20 < n {
        Utf16Le
    } else if zeros[0] * 10 > n * 4 && zeros[1] * 20 < n {
        Utf16Be
    } else if zeros[1] * 50 > n && breaks[1] * 2 > zeros[1] && breaks[1] > 4 * breaks[0] {
        Utf16Le
    } else if zeros[0] * 50 > n && breaks[0] * 2 > zeros[0] && breaks[0] > 4 * breaks[1] {
        Utf16Be
    } else {
        return None;
    };
    let text = decode(&head[..n * 2], found);
    let odd = text.chars().filter(|c| *c == NONE || (c.is_control() && !c.is_whitespace()) || *c == '\0').count();
    (odd * 50 <= n).then_some(found)
}

// Letters of each script, the most used first. Used letters count more.
const CYRILLIC: &str = "оеаинтсрвлкмдпуяыьгзбчйхжшюцщэфъёієїґўјљњћџђѓќѕ";
const GREEK: &str = "αοιετσνηυρπκμλςωάγίέόδήχθύφβξώζψϊϋΐΰ";
const HEBREW: &str = "יוהלארתבמשנםדעקחפכטגצןסזךץףװױײ";
const ARABIC: &str = "اليمنرتبودعفسهكقحجشصطخأةضزىذثغظئإءآؤپچژگں";
const THAI: &str = "านรอกเงมยลวดทสตะปบคหแจพชขใไโผซธภถศษณญฐฉฟฝฮฆฎฏฑฒฌฬฤฦ";
/// The accented letters that the languages of each encoding use the most.
const LATIN: [(u32, &str); 5] = [
    (1252, "éáãçõêíóúàâñüöäßåøæèìòùôîûëïœþð"),
    (1250, "ąęłśżźćńóěščřžýůőűăţşáíéúďťňľĺôäöüâîđ"),
    (1254, "ışğüöçİâîûŞĞÇÖÜ"),
    (1257, "āēīūšžčņļķģėųįąęõäöüłśż"),
    (1258, "ươđăâêôáàéèíóòúùạ\u{300}\u{301}\u{303}\u{309}\u{323}"),
];
/// Older encodings, and the Windows one with the same letters.
const OLDER: [(&str, u32); 8] = [
    ("cp850", 1252),
    ("macroman", 1252),
    ("iso88592", 1250),
    ("cp852", 1250),
    ("cp857", 1254),
    ("cp775", 1257),
    ("iso885913", 1257),
    ("cp437", 1252),
];

/// The most likely encoding of bytes that are not UTF-8.
pub fn detect(sample: &[u8]) -> Encoding {
    let sample = &sample[..sample.len().min(64 << 10)];
    if find_escape(sample) {
        return Iso2022Jp;
    }
    let mut best = (f64::MIN, western());
    let mut consider = |score: f64, encoding: Encoding| {
        if score > best.0 {
            best = (score, encoding);
        }
    };
    for (page, letters) in LATIN {
        if let Some(e) = by_page(page) {
            // In doubt, the one that most files have.
            consider(latin(sample, e, letters) + if page == 1252 { 0.12 } else { 0.0 }, e);
        }
    }
    for (name, like) in OLDER {
        let letters = LATIN.iter().find(|l| l.0 == like).map_or("", |l| l.1);
        if let Some(e) = by_name(name) {
            consider(latin(sample, e, letters) - 0.1, e);
        }
    }
    let scripts = [
        ("cp1251", CYRILLIC, 0.0),
        ("koi8u", CYRILLIC, 0.0),
        ("cp866", CYRILLIC, 0.0),
        ("iso88595", CYRILLIC, -0.05),
        ("maccyrillic", CYRILLIC, -0.05),
        ("cp1253", GREEK, 0.0),
        ("iso88597", GREEK, -0.02),
        ("cp737", GREEK, -0.05),
        ("cp1255", HEBREW, 0.0),
        ("cp862", HEBREW, -0.05),
        ("cp1256", ARABIC, 0.0),
        ("iso88596", ARABIC, -0.02),
        ("cp720", ARABIC, -0.05),
        ("cp874", THAI, 0.0),
    ];
    for (name, letters, prior) in scripts {
        if let Some(e) = by_name(name) {
            consider(script(sample, e, letters) + prior, e);
        }
    }
    for e in [ShiftJis, EucJp, Gb18030, Big5, Uhc] {
        consider(asian(sample, e), e);
    }
    best.1
}

fn find_escape(b: &[u8]) -> bool {
    b.windows(3).any(|w| matches!(w, [0x1b, b'$', b'B' | b'@' | b'(']))
}

/// The average, for each byte over 127, of how well it fits where it is.
fn average(sample: &[u8], mut value: impl FnMut(u8, &[u8], &[u8]) -> f64) -> f64 {
    let (mut sum, mut count) = (0.0, 0);
    for (i, b) in sample.iter().enumerate().filter(|(_, b)| **b >= 0x80) {
        sum += value(*b, &sample[..i], &sample[i + 1..]);
        count += 1;
    }
    sum / count.max(1) as f64
}

fn latin(sample: &[u8], e: Encoding, letters: &str) -> f64 {
    let values: Vec<f64> = (0x80..=0xffu8)
        .map(|b| match single(e, b) {
            None => -4.0,
            Some(c) => {
                let lower = c.to_lowercase().next().unwrap_or(c);
                match letters.chars().position(|l| l == lower) {
                    Some(p) => 1.5 - p as f64 * 0.02,
                    None if c.is_alphabetic() => -1.0,
                    None => 0.0,
                }
            }
        })
        .collect();
    let chars: Vec<Option<char>> = (0..=255).map(|b| single(e, b)).collect();
    let at = |b: Option<&u8>| b.and_then(|b| chars[*b as usize]).unwrap_or(' ');
    average(sample, |b, before, after| {
        let value = values[b as usize - 0x80];
        let c = at(Some(&b));
        let (p, n) = (at(before.last()), at(after.first()));
        if !c.is_alphabetic() && !matches!(c, '\u{300}'..='\u{36f}') {
            // Quotes, dashes and the like go at the edges of words.
            let inside = p.is_alphabetic() && n.is_alphabetic();
            return match c {
                _ if value < 0.0 => value,
                '’' => 1.0,
                '“' | '”' | '‘' | '–' | '—' | '…' | '«' | '»' | '€' | '°' | '·' | '•' | '\u{a0}' | '§' | 'º' | 'ª'
                | '¿' | '¡' | '„' | '£'
                    if !inside =>
                {
                    0.8
                }
                _ if inside || (p.is_alphabetic() && c != '®' && c != '™') => -2.0,
                _ => -0.5,
            };
        }
        let mut value = value;
        if c.is_uppercase() && p.is_lowercase() {
            value -= 3.0;
        }
        // Three accented letters in a row, or a word of only them, is another script.
        if before.len() > 1 && before[before.len() - 2..].iter().all(|b| *b >= 0x80 && at(Some(b)).is_alphabetic()) {
            value -= 4.0;
        }
        if !p.is_ascii() && p.is_alphabetic() {
            value -= 0.5;
        }
        value
    })
}

fn script(sample: &[u8], e: Encoding, letters: &str) -> f64 {
    let count = letters.chars().count() as f64;
    let chars: Vec<Option<char>> = (0..=255).map(|b| single(e, b)).collect();
    let ours = |c: char| match c as u32 {
        0x370..0x400 => letters == GREEK,
        0x400..0x530 => letters == CYRILLIC,
        0x590..0x600 => letters == HEBREW,
        0x600..0x700 => letters == ARABIC,
        0xe00..0xe80 => letters == THAI,
        _ => false,
    };
    let at = |b: Option<&u8>| b.and_then(|b| chars[*b as usize]).unwrap_or(' ');
    average(sample, |b, before, after| {
        let Some(c) = chars[b as usize] else { return -4.0 };
        let (p, n) = (at(before.last()), at(after.first()));
        if !ours(c) {
            return if c.is_alphabetic() {
                -2.0
            } else if ours(p) && ours(n) && c != '’' {
                -1.5
            } else {
                0.0
            };
        }
        let lower = c.to_lowercase().next().unwrap_or(c);
        let mut value = match letters.chars().position(|l| l == lower) {
            Some(p) => 2.0 - 2.0 * p as f64 / count,
            // Signs of vowels, and letters of few languages.
            None if letters == THAI || letters == HEBREW || letters == ARABIC => 0.5,
            None => -0.5,
        };
        if p.is_ascii_alphabetic() || n.is_ascii_alphabetic() {
            value -= 2.0;
        }
        if c.is_uppercase() && p.is_lowercase() {
            value -= 3.0;
        }
        // Letters alone are not words.
        if !ours(p) && !ours(n) {
            value -= 1.0;
        }
        value
    })
}

fn asian(sample: &[u8], e: Encoding) -> f64 {
    let (mut sum, mut count, mut i) = (0.0, 0, 0);
    let (mut korean, mut kana, mut wides) = (0, 0, 0);
    while let Some(&lead) = sample.get(i) {
        if lead < 0x80 {
            i += 1;
            continue;
        }
        if e == ShiftJis && (0xa1..=0xdf).contains(&lead) {
            sum -= 0.5;
            count += 1;
            i += 1;
            continue;
        }
        let Some(&trail) = sample.get(i + 1) else { break };
        let c = wide(lead, trail, e);
        i += if c.is_none() && trail < 0x80 { 1 } else { 2 };
        count += 2;
        let Some(c) = c else {
            sum -= 8.0;
            continue;
        };
        wides += 1;
        sum += 2.0
            * match c as u32 {
                0x3040..0x3100 => {
                    kana += 1;
                    1.9
                }
                // Punctuation of these scripts.
                0x3001..=0x3011 | 0xff01..=0xff5e | 0x2018..=0x201d => 1.6,
                0xac00..0xd7b0 => {
                    korean += 1;
                    // The ones outside of the old standard are rare.
                    if (0xb0..=0xc8).contains(&lead) && trail >= 0xa1 { 1.7 } else { -1.0 }
                }
                0x4e00..0xa000 => match (e, lead, trail) {
                    (Gb18030, 0xb0..=0xd7, 0xa1..) => 1.5,
                    (Gb18030, 0xd8..=0xf7, 0xa1..) => 0.2,
                    (Big5, 0xa4..=0xc6, _) => 1.5,
                    (Big5, 0xc9..=0xf9, _) => 0.2,
                    (ShiftJis, 0x88..=0x97, _) => 1.4,
                    (EucJp, 0xb0..=0xcf, _) => 1.4,
                    (ShiftJis | EucJp, ..) => 0.0,
                    (Uhc, ..) => 0.2,
                    _ => -1.0,
                },
                _ => -0.5,
            };
    }
    let mut score = sum / count.max(1) as f64;
    // Each language has its own letters everywhere, which the others only quote.
    let most = |n: i32| n * 10 > wides * 7;
    score += match e {
        Uhc if most(korean) => 0.25,
        ShiftJis | EucJp if kana * 5 > wides => 0.25,
        ShiftJis | EucJp if kana * 20 < wides => -0.4,
        Gb18030 if kana * 5 > wides => -0.3,
        _ => 0.0,
    };
    score
}

/// Reads a stream of bytes as text, finding out the encoding when it must.
pub struct Decoded<'r> {
    from: Box<dyn Read + 'r>,
    /// What the file, or who sent it, says.
    pub said: Option<Encoding>,
    decoder: Option<Decoder>,
    started: bool,
    over: bool,
    buf: Vec<u8>,
}

impl<'r> Decoded<'r> {
    pub fn new(from: Box<dyn Read + 'r>, said: Option<Encoding>) -> Decoded<'r> {
        Decoded { from, said, decoder: None, started: false, over: false, buf: vec![0; 64 << 10] }
    }

    /// Adds the next piece to `out`. False at the end.
    pub fn more(&mut self, out: &mut String) -> Res<bool> {
        if self.over {
            return Ok(false);
        }
        let n = match fill(&mut *self.from, &mut self.buf) {
            Ok(n) => n,
            Err(e) => {
                self.over = true;
                return Err(e.into());
            }
        };
        self.over = n < self.buf.len();
        let mut b = &self.buf[..n];
        if !self.started {
            self.started = true;
            if let Some((e, n)) = mark(b) {
                self.decoder = Some(Decoder::new(e));
                b = &b[n..];
            } else if let Some(e) = utf16_without_mark(&b[..b.len().min(4096)]) {
                self.decoder = Some(Decoder::new(e));
            } else {
                self.said = self.said.or_else(|| declared(&b[..b.len().min(2048)]));
            }
        }
        if self.decoder.is_none() {
            if b.is_ascii() && !find_escape(b) {
                out.push_str(std::str::from_utf8(b).unwrap_or(""));
                return Ok(!self.over);
            }
            self.decoder = Some(Decoder::new(choose(b, self.said)));
        }
        if let Some(d) = &mut self.decoder {
            d.decode(b, self.over, out);
        }
        Ok(!self.over)
    }
}

/// UTF-8 is hard to confuse, so it goes first. Then what was said, if it fits.
fn choose(b: &[u8], said: Option<Encoding>) -> Encoding {
    let (mut wrong, mut right, mut rest) = (0, 0, b);
    while let Err(e) = std::str::from_utf8(rest) {
        let Some(n) = e.error_len() else { break };
        right += rest[..e.valid_up_to()].iter().filter(|b| **b >= 0xc0).count();
        wrong += 1;
        rest = &rest[e.valid_up_to() + n..];
    }
    right += rest.iter().filter(|b| **b >= 0xc0).count();
    if right > wrong * 10 {
        return Utf8;
    }
    match said {
        Some(Utf8 | Utf16Le | Utf16Be) | None => detect(b),
        // Many call Latin 1 whatever they have.
        Some(e) if e == western() => {
            let found = detect(b);
            let latin =
                LATIN.iter().any(|l| by_page(l.0) == Some(found)) || OLDER.iter().any(|o| by_name(o.0) == Some(found));
            if latin { e } else { found }
        }
        Some(e) => e,
    }
}

/// The encoding that the start of an HTML or XML file says.
fn declared(head: &[u8]) -> Option<Encoding> {
    let head = String::from_utf8_lossy(head).to_ascii_lowercase();
    let value = |after: &str| -> Option<Encoding> {
        let (_, rest) = head.split_once(after)?;
        let rest = rest.trim_start().strip_prefix('=')?.trim_start_matches([' ', '"', '\'']);
        by_name(rest.split(['"', '\'', ' ', ';', '>', '?', '/']).next()?)
    };
    if head.trim_start().starts_with("<?xml") {
        if let Some(e) = value("encoding") {
            return Some(e);
        }
    }
    if head.contains("<meta") { value("charset") } else { None }
}
