//! Reads XML and HTML as a stream of tags and text, without keeping it.
//!
//! Entities that a file defines are never expanded, nor is anything outside of
//! it looked for, so a few bytes cannot become millions.

use crate::encoding::{Decoded, Encoding};
use crate::input::{Res, Stop};
use crate::out::Out;
use std::collections::HashMap;
use std::io::Read;
use std::sync::OnceLock;

/// A longer tag is not a tag.
const MAX_TAG: usize = 1 << 20;
const MAX_QUOTED: usize = 64 << 10;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Event {
    Start,
    End,
    Text,
    Over,
}

pub struct Markup<'r> {
    from: Decoded<'r>,
    html: bool,
    buf: String,
    at: usize,
    ended: bool,
    name: String,
    prefix: String,
    /// Where the attributes of the open tag are in `buf`.
    attributes: (usize, usize),
    text: String,
    /// A tag like `<a/>` ends at once.
    close: bool,
    /// Inside CDATA, or of a tag whose contents are not tags.
    until: Option<String>,
    /// Bytes read in vain because of a quote that does not end.
    vain: usize,
}

impl<'r> Markup<'r> {
    pub fn new(from: Box<dyn Read + 'r>, html: bool, said: Option<Encoding>) -> Markup<'r> {
        Markup {
            from: Decoded::new(from, said),
            html,
            buf: String::new(),
            at: 0,
            ended: false,
            name: String::new(),
            prefix: String::new(),
            attributes: (0, 0),
            text: String::new(),
            close: false,
            until: None,
            vain: 0,
        }
    }

    pub fn xml(from: Box<dyn Read + 'r>) -> Markup<'r> {
        Markup::new(from, false, None)
    }

    /// The name of the tag without its prefix. In lower case in HTML.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// What goes before the name, as `w` in `w:p`.
    pub fn prefix(&self) -> &str {
        &self.prefix
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    /// An attribute without prefix, or else with any.
    pub fn attribute(&self, name: &str) -> Option<String> {
        let mut prefixed = None;
        for (key, value) in self.attributes() {
            if key == name || (self.html && key.eq_ignore_ascii_case(name)) {
                return Some(self.decode(value));
            }
            if prefixed.is_none() && key.split_once(':').is_some_and(|(p, k)| k == name && p != "xmlns") {
                prefixed = Some(value);
            }
        }
        prefixed.map(|v| self.decode(v))
    }

    /// An attribute that has a prefix, as `r:id`.
    pub fn prefixed(&self, name: &str) -> Option<String> {
        self.attributes().find(|(k, _)| k.split_once(':').is_some_and(|(_, k)| k == name)).map(|(_, v)| self.decode(v))
    }

    fn decode(&self, value: &str) -> String {
        let mut out = String::new();
        entities(&value[..value.floor_char_boundary(MAX_QUOTED)], self.html, &mut out);
        out
    }

    pub fn attributes(&self) -> impl Iterator<Item = (&str, &str)> {
        let mut rest = self.buf.get(self.attributes.0..self.attributes.1).unwrap_or("");
        std::iter::from_fn(move || {
            let white = |c: char| c.is_ascii_whitespace();
            rest = rest.trim_start_matches(|c: char| white(c) || c == '/');
            if rest.is_empty() {
                return None;
            }
            // At least one character goes, so this always ends.
            let first = rest.chars().next().map_or(1, char::len_utf8);
            let n = rest[first..].find(|c: char| white(c) || c == '=').map_or(rest.len(), |i| i + first);
            let key = &rest[..n];
            rest = rest[n..].trim_start_matches(white);
            let Some(after) = rest.strip_prefix('=') else { return Some((key, "")) };
            let after = after.trim_start_matches(white);
            let quote = after.chars().next().filter(|c| matches!(c, '"' | '\''));
            let value;
            (value, rest) = match quote {
                Some(q) => after[1..].split_once(q).unwrap_or((&after[1..], "")),
                None => after.split_at(after.find(white).unwrap_or(after.len())),
            };
            Some((key, value))
        })
    }

    /// Reads more. False when there is no more.
    fn fill(&mut self) -> Res<bool> {
        if self.ended {
            return Ok(false);
        }
        if self.at > 0 {
            self.buf.drain(..self.at);
            self.at = 0;
        }
        self.ended = !self.from.more(&mut self.buf)?;
        Ok(true)
    }

    /// Finds `what` from `from` bytes after the current place, reading at most `max`.
    fn seek(&mut self, what: &str, from: usize, max: usize) -> Res<Option<usize>> {
        let mut from = from;
        loop {
            let rest = &self.buf.as_bytes()[self.at..];
            if let Some(i) = rest.get(from..).and_then(|r| crate::input::find(r, what.as_bytes())) {
                return Ok(Some(from + i));
            }
            from = from.max(rest.len().saturating_sub(what.len() - 1));
            if rest.len() > max || !self.fill()? {
                return Ok(None);
            }
        }
    }

    /// Goes past the next `what`, however far it is.
    fn skip(&mut self, what: &str) -> Res<()> {
        loop {
            if let Some(i) = crate::input::find(&self.buf.as_bytes()[self.at..], what.as_bytes()) {
                self.at += i + what.len();
                return Ok(());
            }
            self.at = self.buf.floor_char_boundary((self.buf.len() + 1).saturating_sub(what.len()).max(self.at));
            if !self.fill()? {
                self.at = self.buf.len();
                return Ok(());
            }
        }
    }

    /// The next tag or piece of text.
    pub fn next(&mut self) -> Res<Event> {
        if self.close {
            self.close = false;
            return Ok(Event::End);
        }
        loop {
            while self.buf.len() - self.at < 12 {
                if !self.fill()? {
                    break;
                }
            }
            if self.at >= self.buf.len() {
                return Ok(Event::Over);
            }
            if let Some(end) = self.until.take() {
                if self.contents(end)? {
                    return Ok(Event::Text);
                }
                continue;
            }
            let rest = &self.buf[self.at..];
            if !rest.starts_with('<') {
                self.plain()?;
                return Ok(Event::Text);
            }
            if rest.starts_with("<!--") {
                self.at += 4;
                // `<!-->` is also a whole one.
                if self.html && self.buf[self.at..].starts_with('>') { self.at += 1 } else { self.skip("-->")? }
            } else if rest.starts_with("<![CDATA[") {
                self.at += 9;
                self.until = Some("]]>".into());
            } else if rest.starts_with("<!") {
                self.declaration()?;
            } else if rest.starts_with("<?") {
                self.skip(if self.html { ">" } else { "?>" })?;
            } else if !rest[1..].starts_with(|c: char| c == '/' || c == '_' || c == ':' || c.is_alphabetic()) {
                self.at += 1;
                self.text.clear();
                self.text.push('<');
                return Ok(Event::Text);
            } else if let Some(event) = self.tag()? {
                return Ok(event);
            }
        }
    }

    /// Text up to the next tag, or what there is of it.
    fn plain(&mut self) -> Res<()> {
        let mut rest = &self.buf[self.at..];
        let n = match crate::input::find(rest.as_bytes(), b"<") {
            Some(n) => n,
            None => {
                // An entity may be cut here.
                let cut = rest.bytes().rev().take(40).position(|b| b == b'&').map(|i| rest.len() - 1 - i);
                match cut.filter(|i| !self.ended && !rest[*i..].contains(';')) {
                    Some(0) => {
                        self.fill()?;
                        rest = &self.buf[self.at..];
                        rest.find('<').unwrap_or(rest.len())
                    }
                    Some(i) => i,
                    None => rest.len(),
                }
            }
        };
        self.text.clear();
        entities(&rest[..n], self.html, &mut self.text);
        self.at += n;
        Ok(())
    }

    /// Text where tags do not count, up to `end`. False when it is empty.
    fn contents(&mut self, end: String) -> Res<bool> {
        let rest = &self.buf[self.at..];
        let found = if end.starts_with('<') {
            let lower = |b: &[u8]| b.len() >= end.len() && b[..end.len()].eq_ignore_ascii_case(end.as_bytes());
            let mut from = 0;
            loop {
                match rest.as_bytes()[from..].iter().position(|b| *b == b'<') {
                    Some(i) if lower(&rest.as_bytes()[from + i..]) => break Some(from + i),
                    Some(i) => from += i + 1,
                    None => break None,
                }
            }
        } else {
            crate::input::find(rest.as_bytes(), end.as_bytes())
        };
        let n = match found {
            Some(n) => n,
            None if self.ended => rest.len(),
            // The end may be cut here.
            None => rest.floor_char_boundary(rest.len().saturating_sub(end.len())),
        };
        self.text.clear();
        if end.starts_with('<') && end != "</script" && end != "</style" {
            entities(&rest[..n], true, &mut self.text);
        } else {
            self.text.push_str(&rest[..n]);
        }
        self.at += n;
        if found.is_none() {
            self.until = (!self.ended).then_some(end);
            if n == 0 && !self.fill()? {
                self.until = None;
            }
        } else if !end.starts_with('<') {
            self.at += end.len();
        }
        Ok(!self.text.is_empty())
    }

    /// `<!DOCTYPE a [ ... ]>`: nothing in it is used.
    fn declaration(&mut self) -> Res<()> {
        let (mut depth, mut quote, mut comment) = (0u32, None, false);
        self.at += 2;
        loop {
            let b = self.buf.as_bytes();
            while let Some(&c) = b.get(self.at) {
                self.at += 1;
                let back = |s: &[u8]| b[..self.at].ends_with(s);
                if comment {
                    comment = !back(b"-->");
                } else if depth > 0 && back(b"<!--") {
                    comment = true;
                } else if quote.is_some() {
                    quote = quote.filter(|q| *q != c);
                } else {
                    match c {
                        b'"' | b'\'' if !self.html => quote = Some(c),
                        b'[' => depth += 1,
                        b']' => depth = depth.saturating_sub(1),
                        b'>' if depth == 0 => return Ok(()),
                        _ => {}
                    }
                }
            }
            // Keeps a little, for what is cut.
            self.at = self.buf.len();
            if !self.fill()? {
                return Ok(());
            }
        }
    }

    fn tag(&mut self) -> Res<Option<Event>> {
        // The end of the tag, which is not a `>` between quotes.
        let (mut i, mut quote, mut found, mut equals) = (1, None, None, false);
        let max = if self.html { MAX_QUOTED } else { MAX_TAG };
        loop {
            let rest = &self.buf.as_bytes()[self.at..];
            while let Some(&c) = rest.get(i) {
                match quote {
                    Some(q) if q == c => quote = None,
                    Some(_) => {}
                    None if c == b'>' => {
                        found = Some(i);
                        break;
                    }
                    None if (c == b'"' || c == b'\'') && equals && self.vain < MAX_TAG * 16 => quote = Some(c),
                    None => {}
                }
                if !c.is_ascii_whitespace() {
                    equals = c == b'=';
                }
                i += 1;
            }
            if found.is_some() || i > max || !self.fill()? {
                break;
            }
        }
        if found.is_none() {
            self.vain += i;
            found = self.seek(">", 1, MAX_TAG)?;
        }
        let Some(n) = found else {
            // Not a tag, or cut: the file ends here.
            self.at = (self.at + MAX_TAG).min(self.buf.len());
            self.at = self.buf.ceil_char_boundary(self.at);
            return Ok(None);
        };
        let start = self.at;
        let inside = &self.buf[start + 1..start + n];
        self.at += n + 1;
        let closing = inside.starts_with('/');
        let inside = inside.trim_start_matches('/');
        let end = inside.find(|c: char| c.is_ascii_whitespace() || c == '/').unwrap_or(inside.len());
        let (prefix, name) = inside[..end].rsplit_once(':').unwrap_or(("", &inside[..end]));
        self.prefix.clear();
        self.prefix.push_str(prefix);
        self.name.clear();
        self.name.push_str(name);
        if closing {
            self.attributes = (0, 0);
            if self.html {
                self.name.make_ascii_lowercase();
            }
            return Ok(Some(Event::End));
        }
        self.attributes = (start + n - inside.len() + end, start + n);
        self.close = inside.ends_with('/');
        if self.html {
            self.name.make_ascii_lowercase();
            if !self.close && matches!(self.name.as_str(), "script" | "style" | "title" | "textarea" | "xmp") {
                self.until = Some(format!("</{}", self.name));
            }
        }
        Ok(Some(Event::Start))
    }

    /// Goes past the element that just started, and all inside it.
    pub fn skip_element(&mut self) -> Res<()> {
        let name = self.name.clone();
        let mut depth = 1u64;
        loop {
            match self.next()? {
                Event::Start if self.name == name => depth += 1,
                Event::End if self.name == name => {
                    depth -= 1;
                    if depth == 0 {
                        return Ok(());
                    }
                }
                Event::Over => return Ok(()),
                _ => {}
            }
        }
    }
}

/// Puts `text` in `out` with its entities as characters.
pub fn entities(text: &str, html: bool, out: &mut String) {
    let mut rest = text;
    while let Some(i) = crate::input::find(rest.as_bytes(), b"&") {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let end = rest.bytes().take(40).skip(1).position(|b| !b.is_ascii_alphanumeric() && b != b'#');
        let end = end.map_or(rest.len().min(40), |e| e + 1);
        let end = rest.floor_char_boundary(end);
        match entity(&rest[1..end.max(1)], html) {
            Some(c) => {
                out.push(c);
                rest = rest[end..].strip_prefix(';').unwrap_or(&rest[end..]);
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
}

fn entity(name: &str, html: bool) -> Option<char> {
    if let Some(n) = name.strip_prefix('#') {
        let n = match n.strip_prefix(['x', 'X']) {
            Some(h) => u32::from_str_radix(h, 16).ok()?,
            None => n.parse().ok()?,
        };
        if html && (0x80..0xa0).contains(&n) {
            return crate::encoding::single(crate::encoding::western(), n as u8);
        }
        return char::from_u32(n).filter(|c| *c != '\0');
    }
    match name {
        "amp" => return Some('&'),
        "lt" => return Some('<'),
        "gt" => return Some('>'),
        "quot" => return Some('"'),
        "apos" => return Some('\''),
        _ if !html => return None,
        _ => {}
    }
    static TABLE: OnceLock<HashMap<&'static str, char>> = OnceLock::new();
    let table = TABLE.get_or_init(|| {
        let line = |l: &'static str| {
            let (name, code) = l.split_once(' ')?;
            Some((name, char::from_u32(u32::from_str_radix(code.trim(), 16).ok()?)?))
        };
        include_str!("tables/entities.txt").lines().filter_map(line).collect()
    });
    table.get(name).copied()
}

/// The text that a page shows.
pub fn html(from: Box<dyn Read + '_>, said: Option<Encoding>, out: &mut Out) -> Res<()> {
    let mut page = Markup::new(from, true, said);
    let mut pre = 0u32;
    loop {
        let event = page.next()?;
        match event {
            Event::Over => return Ok(()),
            Event::Text if pre > 0 => out.text(&page.text)?,
            Event::Text => out.words(&page.text)?,
            Event::Start | Event::End => {
                let start = event == Event::Start;
                match page.name.as_str() {
                    "script" | "style" | "template" | "binary" | "metadata" if start && !page.close => {
                        page.skip_element()?
                    }
                    "br" if start => out.line(),
                    "td" | "th" => {
                        if start {
                            out.open_cell()
                        } else {
                            out.close_cell()
                        }
                    }
                    "pre" | "textarea" | "xmp" | "listing" => {
                        pre = if start { pre + 1 } else { pre.saturating_sub(1) };
                        out.gap()
                    }
                    "img" | "area" if start => {
                        if let Some(alt) = page.attribute("alt").filter(|a| !a.trim().is_empty()) {
                            out.space();
                            out.words(&alt)?;
                            out.space();
                        }
                    }
                    "p" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "title" | "table" | "ul" | "ol" | "dl"
                    | "blockquote" | "figure" | "section" | "article" | "hr" => out.gap(),
                    "div" | "tr" | "li" | "dt" | "dd" | "header" | "footer" | "main" | "nav" | "aside" | "form"
                    | "fieldset" | "legend" | "address" | "caption" | "figcaption" | "option" | "button" | "select"
                    | "details" | "summary" | "center" | "body" | "head" | "html" | "thead" | "tbody" | "tfoot"
                    | "video" | "audio" | "iframe" | "text" | "tspan" | "desc" | "v" | "text-author" | "subtitle"
                    | "epigraph" | "stanza" | "poem" | "cite" | "label" | "input" => out.line(),
                    _ => {}
                }
            }
        }
    }
}

/// Every text inside tags called `name`, one line for each.
pub fn texts(from: Box<dyn Read + '_>, name: &str, line: &[&str], out: &mut Out) -> Res<()> {
    let mut xml = Markup::xml(from);
    let mut inside = false;
    loop {
        match xml.next()? {
            Event::Start => inside = xml.name == name,
            Event::End => {
                inside = false;
                if line.contains(&xml.name.as_str()) {
                    out.line()
                }
            }
            Event::Text if inside => out.text(&xml.text)?,
            Event::Text => {}
            Event::Over => return Ok(()),
        }
    }
}

/// For parts that a document can do without: their damage is not its damage.
pub fn optional(result: Res<()>) -> Res<()> {
    match result {
        Err(Stop::Enough) => result,
        _ => Ok(()),
    }
}
