//! A small JSON reader and writer.

use std::fmt::Write;

#[derive(Clone, Debug, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Json>),
    /// Keeps the order in which the fields were written.
    Obj(Vec<(String, Json)>),
}

/// Deeper input is refused, so that hostile text cannot exhaust the stack.
const MAX_DEPTH: usize = 64;

impl Json {
    pub fn parse(s: &str) -> Result<Json, String> {
        let mut p = Parser { s, i: 0 };
        let v = p.value(0)?;
        p.space();
        if p.i == s.len() { Ok(v) } else { Err(p.error("unexpected text after the value")) }
    }

    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Obj(fields) => fields.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }
    pub fn str(&self) -> Option<&str> {
        if let Json::Str(s) = self { Some(s) } else { None }
    }
    pub fn num(&self) -> Option<f64> {
        if let Json::Num(n) = self { Some(*n) } else { None }
    }
    /// A whole number small enough to be exact.
    pub fn int(&self) -> Option<u64> {
        self.num().filter(|n| *n >= 0.0 && n.fract() == 0.0 && *n <= 9_007_199_254_740_991.0).map(|n| n as u64)
    }
    pub fn bool(&self) -> Option<bool> {
        if let Json::Bool(b) = self { Some(*b) } else { None }
    }
    pub fn arr(&self) -> Option<&[Json]> {
        if let Json::Arr(a) = self { Some(a) } else { None }
    }
    pub fn obj(&self) -> Option<&[(String, Json)]> {
        if let Json::Obj(o) = self { Some(o) } else { None }
    }

    /// With lines and spaces, for files that people also edit.
    pub fn pretty(&self) -> String {
        let mut out = String::new();
        self.write_pretty(&mut out, 0);
        out
    }

    fn write_pretty(&self, out: &mut String, depth: usize) {
        let line = |out: &mut String, depth: usize| {
            out.push('\n');
            out.extend(std::iter::repeat_n("  ", depth));
        };
        match self {
            Json::Arr(a) if !a.is_empty() => {
                out.push('[');
                for (i, v) in a.iter().enumerate() {
                    out.push_str(if i > 0 { "," } else { "" });
                    line(out, depth + 1);
                    v.write_pretty(out, depth + 1);
                }
                line(out, depth);
                out.push(']');
            }
            Json::Obj(o) if !o.is_empty() => {
                out.push('{');
                for (i, (k, v)) in o.iter().enumerate() {
                    out.push_str(if i > 0 { "," } else { "" });
                    line(out, depth + 1);
                    write_str(k, out);
                    out.push_str(": ");
                    v.write_pretty(out, depth + 1);
                }
                line(out, depth);
                out.push('}');
            }
            other => other.write(out),
        }
    }

    fn write(&self, out: &mut String) {
        match self {
            Json::Null => out.push_str("null"),
            Json::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
            Json::Num(n) if n.is_finite() => write!(out, "{n}").unwrap(),
            Json::Num(_) => out.push_str("null"),
            Json::Str(s) => write_str(s, out),
            Json::Arr(a) => {
                out.push('[');
                for (i, v) in a.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    v.write(out);
                }
                out.push(']');
            }
            Json::Obj(o) => {
                out.push('{');
                for (i, (k, v)) in o.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    write_str(k, out);
                    out.push(':');
                    v.write(out);
                }
                out.push('}');
            }
        }
    }
}

impl std::fmt::Display for Json {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let mut out = String::new();
        self.write(&mut out);
        f.write_str(&out)
    }
}

impl From<&str> for Json {
    fn from(s: &str) -> Json {
        Json::Str(s.into())
    }
}
impl From<String> for Json {
    fn from(s: String) -> Json {
        Json::Str(s)
    }
}
impl From<u64> for Json {
    fn from(n: u64) -> Json {
        Json::Num(n as f64)
    }
}
impl From<bool> for Json {
    fn from(b: bool) -> Json {
        Json::Bool(b)
    }
}
impl From<Vec<Json>> for Json {
    fn from(a: Vec<Json>) -> Json {
        Json::Arr(a)
    }
}

pub fn object<const N: usize>(fields: [(&str, Json); N]) -> Json {
    Json::Obj(fields.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}

fn write_str(s: &str, out: &mut String) {
    out.push('"');
    let mut from = 0;
    for (i, b) in s.bytes().enumerate() {
        if b >= 0x20 && b != b'"' && b != b'\\' {
            continue;
        }
        out.push_str(&s[from..i]);
        from = i + 1;
        match b {
            b'"' => out.push_str("\\\""),
            b'\\' => out.push_str("\\\\"),
            b'\n' => out.push_str("\\n"),
            b'\t' => out.push_str("\\t"),
            b'\r' => out.push_str("\\r"),
            _ => write!(out, "\\u{b:04x}").unwrap(),
        }
    }
    out.push_str(&s[from..]);
    out.push('"');
}

/// Also reads large documents a field at a time, without keeping them whole.
pub(crate) struct Parser<'a> {
    s: &'a str,
    i: usize,
}

impl<'a> Parser<'a> {
    pub(crate) fn new(s: &'a str) -> Self {
        Parser { s, i: 0 }
    }

    /// Calls `each` with the name of every field. It must read the value.
    pub(crate) fn fields(
        &mut self,
        mut each: impl FnMut(&mut Self, String) -> Result<(), String>,
    ) -> Result<(), String> {
        self.list(b'{', b'}', |p| {
            p.space();
            let name = p.string()?;
            p.space();
            p.expect(b':')?;
            each(p, name)
        })
    }

    pub(crate) fn items(&mut self, each: impl FnMut(&mut Self) -> Result<(), String>) -> Result<(), String> {
        self.list(b'[', b']', each)
    }

    fn list(
        &mut self,
        open: u8,
        close: u8,
        mut each: impl FnMut(&mut Self) -> Result<(), String>,
    ) -> Result<(), String> {
        self.space();
        self.expect(open)?;
        self.space();
        if self.peek() == Some(close) {
            self.i += 1;
            return Ok(());
        }
        loop {
            each(self)?;
            self.space();
            if self.peek() != Some(b',') {
                return self.expect(close);
            }
            self.i += 1;
        }
    }

    fn error(&self, m: &str) -> String {
        format!("JSON: {m} at byte {}", self.i)
    }
    fn peek(&self) -> Option<u8> {
        self.s.as_bytes().get(self.i).copied()
    }
    fn space(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\n' | b'\t' | b'\r')) {
            self.i += 1;
        }
    }
    fn expect(&mut self, b: u8) -> Result<(), String> {
        if self.peek() == Some(b) {
            self.i += 1;
            Ok(())
        } else {
            Err(self.error(&format!("expected '{}'", b as char)))
        }
    }

    pub(crate) fn value(&mut self, depth: usize) -> Result<Json, String> {
        if depth > MAX_DEPTH {
            return Err(self.error("nested too deep"));
        }
        self.space();
        match self.peek() {
            Some(b'{') => {
                self.i += 1;
                let mut o = Vec::new();
                self.space();
                if self.peek() == Some(b'}') {
                    self.i += 1;
                    return Ok(Json::Obj(o));
                }
                loop {
                    self.space();
                    let k = self.string()?;
                    self.space();
                    self.expect(b':')?;
                    if o.iter().any(|(old, _)| *old == k) {
                        return Err(self.error("repeated field"));
                    }
                    o.push((k, self.value(depth + 1)?));
                    self.space();
                    if self.peek() == Some(b',') {
                        self.i += 1;
                    } else {
                        self.expect(b'}')?;
                        return Ok(Json::Obj(o));
                    }
                }
            }
            Some(b'[') => {
                self.i += 1;
                let mut a = Vec::new();
                self.space();
                if self.peek() == Some(b']') {
                    self.i += 1;
                    return Ok(Json::Arr(a));
                }
                loop {
                    a.push(self.value(depth + 1)?);
                    self.space();
                    if self.peek() == Some(b',') {
                        self.i += 1;
                    } else {
                        self.expect(b']')?;
                        return Ok(Json::Arr(a));
                    }
                }
            }
            Some(b'"') => self.string().map(Json::Str),
            Some(b'-' | b'0'..=b'9') => self.number(),
            _ => {
                for (word, v) in [("null", Json::Null), ("true", Json::Bool(true)), ("false", Json::Bool(false))] {
                    if self.s.as_bytes()[self.i..].starts_with(word.as_bytes()) {
                        self.i += word.len();
                        return Ok(v);
                    }
                }
                Err(self.error("expected a value"))
            }
        }
    }

    fn digits(&mut self) -> Result<(), String> {
        let from = self.i;
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.i += 1;
        }
        if self.i == from { Err(self.error("expected a digit")) } else { Ok(()) }
    }

    fn number(&mut self) -> Result<Json, String> {
        let from = self.i;
        if self.peek() == Some(b'-') {
            self.i += 1;
        }
        let zero = self.peek() == Some(b'0');
        let start = self.i;
        self.digits()?;
        if zero && self.i - start > 1 {
            return Err(self.error("number with a leading zero"));
        }
        if self.peek() == Some(b'.') {
            self.i += 1;
            self.digits()?;
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.i += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.i += 1;
            }
            self.digits()?;
        }
        let n: f64 = self.s[from..self.i].parse().map_err(|_| self.error("bad number"))?;
        if n.is_finite() { Ok(Json::Num(n)) } else { Err(self.error("number too large")) }
    }

    fn hex4(&mut self) -> Result<u32, String> {
        let h = self.s.get(self.i..self.i + 4).filter(|h| h.bytes().all(|b| b.is_ascii_hexdigit()));
        let n = h.and_then(|h| u32::from_str_radix(h, 16).ok()).ok_or_else(|| self.error("bad \\u escape"))?;
        self.i += 4;
        Ok(n)
    }

    fn string(&mut self) -> Result<String, String> {
        self.expect(b'"')?;
        let mut out = String::new();
        loop {
            let from = self.i;
            while matches!(self.peek(), Some(b) if b >= 0x20 && b != b'"' && b != b'\\') {
                self.i += 1;
            }
            out.push_str(&self.s[from..self.i]);
            match self.peek() {
                Some(b'"') => {
                    self.i += 1;
                    return Ok(out);
                }
                Some(b'\\') => {
                    self.i += 1;
                    let b = self.peek();
                    self.i += 1;
                    out.push(match b {
                        Some(c @ (b'"' | b'\\' | b'/')) => c as char,
                        Some(b'n') => '\n',
                        Some(b't') => '\t',
                        Some(b'r') => '\r',
                        Some(b'b') => '\u{8}',
                        Some(b'f') => '\u{c}',
                        Some(b'u') => {
                            let mut n = self.hex4()?;
                            if (0xd800..0xdc00).contains(&n) && self.s.as_bytes()[self.i..].starts_with(b"\\u") {
                                self.i += 2;
                                let low = self.hex4()?;
                                if !(0xdc00..0xe000).contains(&low) {
                                    return Err(self.error("broken surrogate pair"));
                                }
                                n = 0x10000 + ((n - 0xd800) << 10) + (low - 0xdc00);
                            }
                            char::from_u32(n).ok_or_else(|| self.error("broken surrogate pair"))?
                        }
                        _ => {
                            self.i = self.i.min(self.s.len());
                            return Err(self.error("bad escape"));
                        }
                    });
                }
                _ => return Err(self.error("unfinished text")),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        for s in [
            r#"{"a":[1,-2.5,true,null],"b":{"c":"x\"\\\n\u0001"},"":""}"#,
            r#""日本語 😀 ñ""#,
            "[]",
            "{}",
            "12345678901",
        ] {
            assert_eq!(Json::parse(s).unwrap().to_string(), s);
        }
        assert_eq!(Json::parse(r#""\ud83d\ude00""#).unwrap().str(), Some("😀"));
    }

    #[test]
    fn refuses_bad_input() {
        for s in [
            "",
            "{",
            "[1,]",
            "{\"a\"}",
            "01",
            "1.",
            "nul",
            "\"a",
            "\"\\",
            "\"\\x\"",
            "\"\\u12\"",
            "\"\\u+123\"",
            "\"\\ud800\"",
            "\"\\ud800\\u0041\"",
            "1 2",
            "1e999",
            "{\"a\":1,\"a\":2}",
            "\"\n\"",
            "\"\\é\"",
            "é",
        ] {
            assert!(Json::parse(s).is_err(), "{s}");
        }
        assert!(Json::parse(&"[".repeat(100_000)).is_err());
    }

    #[test]
    fn never_panics_on_damaged_input() {
        let s = r#"{"a":[1,-2.5e3,"é\u00e9\ud83d\ude00"],"b":null}"#;
        for i in 0..s.len() {
            for b in [0u8, b'"', b'\\', b'{', 0xff, b'9'] {
                let mut v = s.as_bytes().to_vec();
                v[i] = b;
                let _ = Json::parse(&String::from_utf8_lossy(&v));
            }
            let _ = Json::parse(&String::from_utf8_lossy(&s.as_bytes()[..i]));
        }
    }
}
