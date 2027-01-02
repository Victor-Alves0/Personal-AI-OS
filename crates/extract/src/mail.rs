//! Mails (EML) and web pages saved as one file (MHTML).

use crate::encoding::{Decoded, Encoding, by_name, decode, guess};
use crate::input::{Input, Res, bad};
use crate::markup;
use crate::out::Out;
use std::io::{self, BufRead, BufReader, Read};

const MAX_LINE: usize = 64 << 10;
/// Headers over this size are cut.
const MAX_HEADERS: usize = 1 << 20;
const MAX_DEPTH: usize = 32;

/// Lines of the file. A very long one comes in pieces.
struct Lines<'r> {
    from: BufReader<Box<dyn Read + 'r>>,
    line: Vec<u8>,
    /// The line was read, and is still to be used.
    kept: bool,
    /// The line before did not end, so this one goes on from it.
    going: bool,
}

impl Lines<'_> {
    /// Puts the next line in `line`, with its end. False at the end of the file.
    fn next(&mut self) -> bool {
        if std::mem::take(&mut self.kept) {
            return true;
        }
        self.going = !self.line.is_empty() && !self.line.ends_with(b"\n");
        self.line.clear();
        while self.line.len() < MAX_LINE {
            let Ok(b) = self.from.fill_buf() else { break };
            if b.is_empty() {
                break;
            }
            let n = b.iter().position(|b| *b == b'\n').map_or(b.len(), |i| i + 1).min(MAX_LINE - self.line.len());
            self.line.extend_from_slice(&b[..n]);
            self.from.consume(n);
            if self.line.ends_with(b"\n") {
                break;
            }
        }
        !self.line.is_empty()
    }
}

#[derive(Default)]
struct Headers(Vec<(String, Vec<u8>)>);

impl Headers {
    fn read(lines: &mut Lines, ends: &[Vec<u8>]) -> Headers {
        let (mut all, mut size) = (Headers::default(), 0);
        while lines.next() {
            let line = lines.line.trim_ascii_end();
            if line.is_empty() {
                break;
            }
            if is_end(line, ends).is_some() {
                lines.kept = true;
                break;
            }
            size += line.len();
            if size > MAX_HEADERS {
                continue;
            }
            if line[0] == b' ' || line[0] == b'\t' || lines.going {
                if let Some((_, value)) = all.0.last_mut() {
                    value.extend_from_slice(line);
                }
            } else if let Some(i) = line.iter().position(|b| *b == b':') {
                let name = String::from_utf8_lossy(&line[..i]).trim().to_ascii_lowercase();
                all.0.push((name, line[i + 1..].trim_ascii().to_vec()));
            } else if !line.starts_with(b"From ") {
                // Not a header: the text started without an empty line.
                lines.kept = true;
                break;
            }
        }
        all
    }

    fn get(&self, name: &str) -> Option<&[u8]> {
        self.0.iter().find(|(n, _)| n == name).map(|(_, v)| &v[..])
    }

    /// A value, and a parameter of it, as in `text/plain; charset=utf-8`.
    fn value(&self, name: &str) -> String {
        let v = String::from_utf8_lossy(self.get(name).unwrap_or(b"")).into_owned();
        v.split(';').next().unwrap_or("").trim().to_ascii_lowercase()
    }

    fn parameter(&self, name: &str, parameter: &str) -> Option<String> {
        let value = guess(self.get(name)?);
        let (mut rest, mut long) = (value.split_once(';')?.1, String::new());
        let mut charset = None;
        // Long names come in parts: `name*0*=utf-8''a; name*1=b`.
        while !rest.is_empty() {
            let (key, after) = rest.split_once('=')?;
            let after = after.trim_start();
            let v;
            (v, rest) = match after.strip_prefix('"') {
                Some(a) => {
                    let end = a.char_indices().scan(false, |escaped, (i, c)| {
                        let end = c == '"' && !*escaped;
                        *escaped = c == '\\' && !*escaped;
                        Some((i, end))
                    });
                    let end = end.filter(|e| e.1).map(|e| e.0).next().unwrap_or(a.len());
                    (a[..end].replace("\\\"", "\""), a[end..].split_once(';').map_or("", |r| r.1))
                }
                None => {
                    let (v, r) = after.split_once(';').unwrap_or((after, ""));
                    (v.trim().to_string(), r)
                }
            };
            let key = key.trim().to_ascii_lowercase();
            if key == parameter {
                return Some(words(v.as_bytes()));
            }
            let Some(mark) = key.strip_prefix(parameter).filter(|m| m.starts_with('*')) else { continue };
            let mut v = v.as_str();
            if mark.ends_with('*') {
                let mut parts = v.splitn(3, '\'');
                if let (true, Some(c), Some(_), Some(text)) =
                    (charset.is_none(), parts.next(), parts.next(), parts.next())
                {
                    charset = Some(by_name(c).unwrap_or(Encoding::Utf8));
                    v = text;
                }
                let bytes = escaped(v.as_bytes(), b'%');
                long.push_str(&decode(&bytes, charset.unwrap_or(Encoding::Utf8)));
            } else {
                long.push_str(v);
            }
        }
        (!long.is_empty()).then_some(long)
    }
}

/// Bytes written as `=E9`, with the sign that goes before.
fn escaped(text: &[u8], sign: u8) -> Vec<u8> {
    let (mut out, mut i) = (Vec::with_capacity(text.len()), 0);
    while let Some(&b) = text.get(i) {
        let digit = |i: usize| text.get(i).and_then(|b| (*b as char).to_digit(16));
        match (b == sign).then(|| digit(i + 1).zip(digit(i + 2))).flatten() {
            Some((h, l)) => {
                out.push((h * 16 + l) as u8);
                i += 3;
            }
            None => {
                out.push(b);
                i += 1;
            }
        }
    }
    out
}

/// Decodes base64, which may come in pieces of any size.
#[derive(Default)]
struct Base64 {
    held: u32,
    bits: u32,
}

impl Base64 {
    fn decode(&mut self, text: &[u8], out: &mut Vec<u8>) {
        for b in text {
            let v = match b {
                b'A'..=b'Z' => b - b'A',
                b'a'..=b'z' => b - b'a' + 26,
                b'0'..=b'9' => b - b'0' + 52,
                b'+' | b'-' => 62,
                b'/' | b'_' => 63,
                b'=' => {
                    self.bits = 0;
                    continue;
                }
                _ => continue,
            };
            self.held = self.held << 6 | v as u32;
            self.bits += 6;
            if self.bits >= 8 {
                self.bits -= 8;
                out.push((self.held >> self.bits) as u8);
            }
        }
    }
}

/// A header with words like `=?utf-8?B?w6k=?=`.
fn words(value: &[u8]) -> String {
    let (mut out, mut rest) = (String::new(), value);
    // Neighbours are joined before decoding: a character may be cut between two.
    let (mut open, mut bytes): (Option<Encoding>, Vec<u8>) = (None, Vec::new());
    while !rest.is_empty() {
        let start = crate::input::find(rest, b"=?").unwrap_or(rest.len());
        let word = rest.get(start + 2..).and_then(|w| {
            let mut parts = w.splitn(4, |b| *b == b'?');
            let (charset, how, text, after) = (parts.next()?, parts.next()?, parts.next()?, parts.next()?);
            let charset = String::from_utf8_lossy(charset).into_owned();
            let mut data = Vec::new();
            match how {
                b"B" | b"b" => Base64::default().decode(text, &mut data),
                b"Q" | b"q" => {
                    let spaced: Vec<u8> = text.iter().map(|b| if *b == b'_' { b' ' } else { *b }).collect();
                    data = escaped(&spaced, b'=');
                }
                _ => return None,
            }
            // Where a language may follow: `utf-8*pt`.
            Some((by_name(charset.split('*').next()?), data, after.strip_prefix(b"=")?))
        });
        let (before, next) = match &word {
            Some(_) => (&rest[..start], None),
            None => (&rest[..(start + 2).min(rest.len())], Some(&rest[(start + 2).min(rest.len())..])),
        };
        if !(before.trim_ascii().is_empty() && word.is_some()) || open.is_none() {
            out.push_str(&open.take().map_or(String::new(), |e| decode(&std::mem::take(&mut bytes), e)));
            out.push_str(&guess(before));
        }
        match word {
            Some((e, data, after)) => {
                let e = e.unwrap_or(Encoding::Utf8);
                if open.is_some_and(|o| o != e) {
                    out.push_str(&open.map_or(String::new(), |e| decode(&std::mem::take(&mut bytes), e)));
                }
                open = Some(e);
                bytes.extend(data);
                rest = after;
            }
            None => rest = next.unwrap_or(b""),
        }
    }
    out.push_str(&open.map_or(String::new(), |e| decode(&bytes, e)));
    out
}

/// Which of the open parts this line ends, and whether it was the last.
fn is_end(line: &[u8], ends: &[Vec<u8>]) -> Option<(usize, bool)> {
    let line = line.trim_ascii_end().strip_prefix(b"--")?;
    let at = ends.iter().rposition(|e| line.strip_prefix(&e[..]).is_some_and(|r| r.is_empty() || r == b"--"))?;
    Some((at, line.len() > ends[at].len()))
}

#[derive(Clone, Copy, PartialEq)]
enum Written {
    Plain,
    Quoted,
    Base64,
}

/// The contents of one part, without how they travelled.
struct Body<'l, 'r, 'e> {
    lines: &'l mut Lines<'r>,
    ends: &'e [Vec<u8>],
    written: Written,
    base64: Base64,
    /// Bytes ready to go.
    ready: Vec<u8>,
    at: usize,
    over: bool,
}

impl Read for Body<'_, '_, '_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        while self.at == self.ready.len() {
            if self.over || !self.lines.next() {
                self.over = true;
                return Ok(0);
            }
            if !self.lines.going && is_end(&self.lines.line, self.ends).is_some() {
                self.lines.kept = true;
                self.over = true;
                return Ok(0);
            }
            self.ready.clear();
            self.at = 0;
            let line = &self.lines.line;
            match self.written {
                Written::Plain => self.ready.extend_from_slice(line),
                Written::Base64 => self.base64.decode(line, &mut self.ready),
                Written::Quoted => {
                    let text = line.trim_ascii_end();
                    self.ready = escaped(text, b'=');
                    if text.ends_with(b"=") {
                        self.ready.pop();
                    } else if line.ends_with(b"\n") {
                        self.ready.push(b'\n');
                    }
                }
            }
        }
        let n = buf.len().min(self.ready.len() - self.at);
        buf[..n].copy_from_slice(&self.ready[self.at..self.at + n]);
        self.at += n;
        Ok(n)
    }
}

/// A part that holds others.
struct Holder {
    /// Only one of its parts is shown, as they all say the same.
    choice: bool,
    /// The part being read gave text, and one before it did.
    now: bool,
    shown: bool,
}

pub fn text(input: &Input, out: &mut Out) -> Res<()> {
    let from: Box<dyn Read> = Box::new(input.range(0, input.size));
    let mut lines =
        Lines { from: BufReader::with_capacity(64 << 10, from), line: Vec::new(), kept: false, going: false };
    let (mut ends, mut holders): (Vec<Vec<u8>>, Vec<Holder>) = (Vec::new(), Vec::new());
    let mut message = true;
    loop {
        let headers = Headers::read(&mut lines, &ends);
        if message {
            if headers.0.is_empty() && ends.is_empty() {
                return Err(bad().into());
            }
            out.gap();
            for name in ["from", "to", "cc", "bcc", "date", "subject"] {
                for (_, value) in headers.0.iter().filter(|(n, _)| n == name) {
                    let value = words(value);
                    if !value.trim().is_empty() {
                        out.text(&format!("{}{}: ", name[..1].to_uppercase(), &name[1..]))?;
                        out.words(&value)?;
                        out.line();
                    }
                }
            }
            out.gap();
        }
        message = false;
        let mut kind = headers.value("content-type");
        let boundary = headers.parameter("content-type", "boundary");
        if kind.is_empty() || !kind.contains('/') {
            kind = "text/plain".into();
        }
        if let Some(b) = boundary.filter(|b| kind.starts_with("multipart/") && !b.is_empty() && ends.len() < MAX_DEPTH)
        {
            ends.push(b.trim_end().as_bytes().to_vec());
            holders.push(Holder { choice: kind == "multipart/alternative", now: false, shown: false });
        } else if kind == "message/rfc822" && holders.len() < MAX_DEPTH {
            message = true;
            continue;
        } else {
            let file =
                headers.parameter("content-disposition", "filename").or(headers.parameter("content-type", "name"));
            let attached = headers.value("content-disposition") == "attachment";
            let written = match headers.value("content-transfer-encoding").as_str() {
                "base64" => Written::Base64,
                "quoted-printable" => Written::Quoted,
                _ => Written::Plain,
            };
            let said = headers.parameter("content-type", "charset").and_then(|c| by_name(&c));
            if let Some(name) = file.filter(|n| attached || !n.is_empty()) {
                out.gap();
                out.words(&name)?;
                out.line();
            }
            // The plain one goes first, and the others are for programs that can show them.
            let again = holders.iter().any(|h| h.choice && h.shown);
            let before = out.left();
            let body = Box::new(Body {
                lines: &mut lines,
                ends: &ends,
                written,
                base64: Base64::default(),
                ready: Vec::new(),
                at: 0,
                over: false,
            });
            if !again && matches!(kind.as_str(), "text/html" | "application/xhtml+xml") {
                out.gap();
                markup::html(body, said, out)?;
            } else if !again && (kind.starts_with("text/") || kind == "application/json") && kind != "text/css" {
                out.gap();
                let (mut from, mut buf, mut more) = (Decoded::new(body, said), String::new(), true);
                while more {
                    more = from.more(&mut buf)?;
                    out.text(&buf)?;
                    buf.clear();
                }
            }
            if out.left() < before {
                holders.iter_mut().for_each(|h| h.now = true);
            }
        }
        // Goes to the start of the next part.
        loop {
            if !lines.next() {
                return Ok(());
            }
            let Some((at, last)) = is_end(&lines.line, &ends).filter(|_| !lines.going) else { continue };
            ends.truncate(at + 1);
            holders.truncate(at + 1);
            holders[at].shown |= std::mem::take(&mut holders[at].now);
            if !last {
                break;
            }
            ends.pop();
            holders.pop();
            if ends.is_empty() {
                return Ok(());
            }
        }
    }
}
