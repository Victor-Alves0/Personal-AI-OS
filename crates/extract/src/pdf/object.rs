//! The values that a PDF is made of, and how they are read.

use std::io::Read;
use std::rc::Rc;

const MAX_DEPTH: u32 = 48;
/// Values in one object, as the pages of a long list.
const MAX_VALUES: usize = 2_000_000;
const MAX_STRING: usize = 16 << 20;
const MAX_NAME: usize = 1024;

/// Cheap to copy: what is big is shared.
#[derive(Debug, Clone)]
pub enum Value {
    Null,
    Bool(bool),
    Number(f64),
    Text(Rc<[u8]>),
    Name(Rc<str>),
    List(Rc<Vec<Value>>),
    Dict(Rc<Dict>),
    Stream(Rc<Stream>),
    Ref(u32),
}

#[derive(Debug, Default)]
pub struct Dict(pub Vec<(Rc<str>, Value)>);

#[derive(Debug)]
pub struct Stream {
    pub dict: Rc<Dict>,
    /// Where its bytes start in the file.
    pub at: u64,
    /// The object it is, which is part of its key when encrypted.
    pub id: (u32, u32),
}

impl Value {
    pub fn number(&self) -> Option<f64> {
        if let Value::Number(n) = self { Some(*n) } else { None }
    }
    pub fn int(&self) -> Option<i64> {
        self.number().map(|n| n as i64)
    }
    pub fn name(&self) -> &str {
        if let Value::Name(n) = self { n } else { "" }
    }
    pub fn text(&self) -> Option<&[u8]> {
        if let Value::Text(t) = self { Some(t) } else { None }
    }
    pub fn list(&self) -> &[Value] {
        if let Value::List(l) = self { l } else { &[] }
    }
    /// The dictionary, also of a stream.
    pub fn dict(&self) -> Option<&Rc<Dict>> {
        match self {
            Value::Dict(d) => Some(d),
            Value::Stream(s) => Some(&s.dict),
            _ => None,
        }
    }
    /// How many values it has inside, more or less.
    pub fn weight(&self) -> usize {
        match self {
            Value::Text(t) => 1 + t.len() / 32,
            Value::List(l) => 1 + l.iter().map(Value::weight).sum::<usize>(),
            Value::Dict(d) => d.weight(),
            Value::Stream(s) => s.dict.weight(),
            _ => 1,
        }
    }
}

impl Dict {
    pub fn get(&self, key: &str) -> &Value {
        self.0.iter().find(|(k, _)| &**k == key).map_or(&Value::Null, |(_, v)| v)
    }
    fn weight(&self) -> usize {
        1 + self.0.iter().map(|(_, v)| 2 + v.weight()).sum::<usize>()
    }
}

#[derive(Debug)]
enum Token {
    Value(Value),
    OpenList,
    CloseList,
    OpenDict,
    CloseDict,
    Word,
    Over,
}

pub struct Lexer<'r> {
    from: Box<dyn Read + 'r>,
    buf: Vec<u8>,
    at: usize,
    end: usize,
    /// Bytes given before the ones in `buf`.
    before: u64,
    /// The last word that is not a value, as an operator.
    pub word: Vec<u8>,
    values: usize,
}

pub fn is_white(b: u8) -> bool {
    matches!(b, 0 | b'\t' | b'\n' | 0x0c | b'\r' | b' ')
}
fn is_mark(b: u8) -> bool {
    matches!(b, b'(' | b')' | b'<' | b'>' | b'[' | b']' | b'{' | b'}' | b'/' | b'%')
}

impl<'r> Lexer<'r> {
    pub fn new(from: Box<dyn Read + 'r>) -> Lexer<'r> {
        Lexer { from, buf: vec![0; 4096], at: 0, end: 0, before: 0, word: Vec::new(), values: 0 }
    }

    pub fn pos(&self) -> u64 {
        self.before + self.at as u64
    }

    #[inline]
    pub fn peek(&mut self) -> Option<u8> {
        if self.at == self.end {
            self.before += self.end as u64;
            (self.at, self.end) = (0, 0);
            self.end = self.from.read(&mut self.buf).unwrap_or(0);
            if self.end == 0 {
                // An error is the end too, and is not tried again.
                self.from = Box::new(std::io::empty());
                return None;
            }
            // Short objects need little. Long contents go faster with more.
            if self.end == self.buf.len() && self.buf.len() < 32 << 10 {
                let n = self.buf.len();
                let more = self.from.read(&mut {
                    self.buf.resize(n * 2, 0);
                    &mut self.buf[n..]
                });
                self.end += more.unwrap_or(0);
            }
        }
        Some(self.buf[self.at])
    }

    #[inline]
    pub fn next(&mut self) -> Option<u8> {
        let b = self.peek()?;
        self.at += 1;
        Some(b)
    }

    fn token(&mut self) -> Token {
        let b = loop {
            match self.next() {
                None => return Token::Over,
                Some(b'%') => while self.next().is_some_and(|b| b != b'\n' && b != b'\r') {},
                Some(b) if is_white(b) => {}
                Some(b) => break b,
            }
        };
        match b {
            b'[' => Token::OpenList,
            b']' => Token::CloseList,
            b'/' => Token::Value(Value::Name(self.name().into())),
            b'(' => Token::Value(Value::Text(self.string().into())),
            b'<' if self.peek() == Some(b'<') => {
                self.at += 1;
                Token::OpenDict
            }
            b'<' => Token::Value(Value::Text(self.hex().into())),
            b'>' if self.peek() == Some(b'>') => {
                self.at += 1;
                Token::CloseDict
            }
            b'0'..=b'9' | b'+' | b'-' | b'.' => self.number(b),
            b => {
                self.word.clear();
                self.word.push(b);
                while let Some(b) = self.peek().filter(|b| !is_white(*b) && !is_mark(*b)) {
                    self.at += 1;
                    if self.word.len() < MAX_NAME {
                        self.word.push(b);
                    }
                }
                match &self.word[..] {
                    b"true" => Token::Value(Value::Bool(true)),
                    b"false" => Token::Value(Value::Bool(false)),
                    b"null" => Token::Value(Value::Null),
                    _ => Token::Word,
                }
            }
        }
    }

    fn number(&mut self, first: u8) -> Token {
        let (mut minus, mut whole, mut scale) = (first == b'-', 0f64, 0f64);
        let mut b = first;
        loop {
            match b {
                b'0'..=b'9' => {
                    whole = whole * 10.0 + (b - b'0') as f64;
                    scale *= 10.0;
                }
                b'.' if scale == 0.0 => scale = 1.0,
                b'-' => minus = true,
                _ => {}
            }
            match self.peek() {
                Some(n @ (b'0'..=b'9' | b'.' | b'-')) => {
                    self.at += 1;
                    b = n;
                }
                _ => break,
            }
        }
        let n = if scale > 1.0 { whole / scale } else { whole };
        let n = if n.is_finite() { n } else { 0.0 };
        Token::Value(Value::Number(if minus { -n } else { n }))
    }

    fn name(&mut self) -> String {
        let mut name: Vec<u8> = Vec::new();
        while let Some(b) = self.peek().filter(|b| !is_white(*b) && !is_mark(*b)) {
            self.at += 1;
            let hex = |b: Option<u8>| b.and_then(|b| (b as char).to_digit(16));
            let mut b = b;
            if b == b'#' {
                let Some(h) = hex(self.peek()) else {
                    name.push(b);
                    continue;
                };
                self.at += 1;
                let Some(l) = hex(self.peek()) else { continue };
                self.at += 1;
                b = (h * 16 + l) as u8;
            }
            if name.len() < MAX_NAME {
                name.push(b);
            }
        }
        String::from_utf8(name).unwrap_or_else(|e| e.as_bytes().iter().map(|b| *b as char).collect())
    }

    fn string(&mut self) -> Vec<u8> {
        let (mut out, mut depth) = (Vec::new(), 1u32);
        while let Some(b) = self.next() {
            let mut b = b;
            match b {
                b'(' => depth += 1,
                b')' => {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                b'\\' => match self.next() {
                    None => break,
                    Some(b'\r') => {
                        if self.peek() == Some(b'\n') {
                            self.at += 1;
                        }
                        continue;
                    }
                    Some(b'\n') => continue,
                    Some(c @ b'0'..=b'7') => {
                        let mut n = (c - b'0') as u32;
                        for _ in 0..2 {
                            let Some(c) = self.peek().filter(|c| (b'0'..=b'7').contains(c)) else { break };
                            self.at += 1;
                            n = n * 8 + (c - b'0') as u32;
                        }
                        b = n as u8;
                    }
                    Some(b'n') => b = b'\n',
                    Some(b'r') => b = b'\r',
                    Some(b't') => b = b'\t',
                    Some(b'b') => b = 8,
                    Some(b'f') => b = 12,
                    Some(c) => b = c,
                },
                _ => {}
            }
            if out.len() < MAX_STRING {
                out.push(b);
            }
        }
        out
    }

    fn hex(&mut self) -> Vec<u8> {
        let (mut out, mut half) = (Vec::new(), None);
        while let Some(b) = self.next().filter(|b| *b != b'>') {
            let Some(d) = (b as char).to_digit(16) else { continue };
            match half.take() {
                None => half = Some(d),
                Some(h) if out.len() < MAX_STRING => out.push((h * 16 + d) as u8),
                Some(_) => {}
            }
        }
        out.extend(half.map(|h| (h * 16) as u8));
        out
    }

    /// Reads values into `out` up to a word, which stays in `word`. False at the end.
    pub fn words(&mut self, out: &mut Vec<Value>) -> bool {
        self.values = 0;
        loop {
            match self.token() {
                Token::Over => return false,
                Token::Word => return true,
                Token::CloseList | Token::CloseDict => {}
                t => {
                    if let Some(v) = self.value(t, 0) {
                        out.push(v)
                    }
                }
            }
            // No operator takes so many.
            if out.len() > 4096 {
                out.clear();
            }
        }
    }

    /// One object of the file. Leaves in `word` the word after it, if there is one.
    pub fn object(&mut self) -> Option<Value> {
        self.values = 0;
        let first = self.token();
        let mut v = self.value(first, 0)?;
        self.word.clear();
        let mut next = self.token();
        // Only what comes after a number says whether it was a reference.
        if let (Value::Number(_), Token::Value(Value::Number(_))) = (&v, &next) {
            next = self.token();
            if matches!(next, Token::Word) && self.word == b"R" {
                let mut all = vec![v, Value::Number(0.0)];
                reference(&mut all);
                v = all.pop()?;
                next = self.token();
            }
        }
        if !matches!(next, Token::Word) {
            self.word.clear();
        }
        Some(v)
    }

    /// The whole number that comes next.
    pub fn int(&mut self) -> Option<u64> {
        match self.token() {
            Token::Value(Value::Number(n)) if n >= 0.0 => Some(n as u64),
            _ => None,
        }
    }

    /// Whether the next word is this one.
    pub fn is_word(&mut self, word: &[u8]) -> bool {
        matches!(self.token(), Token::Word) && self.word == word
    }

    fn value(&mut self, t: Token, depth: u32) -> Option<Value> {
        self.values += 1;
        let list = match t {
            Token::Value(v) => return Some(v),
            Token::OpenList => true,
            Token::OpenDict => false,
            _ => return None,
        };
        let mut all = Vec::new();
        loop {
            match self.token() {
                Token::Over => break,
                Token::CloseList if list => break,
                Token::CloseDict if !list => break,
                Token::CloseList | Token::CloseDict => {}
                Token::Word if self.word == b"R" => reference(&mut all),
                // The end of the object came before the end of the list.
                Token::Word if self.word == b"endobj" || self.word == b"stream" => break,
                Token::Word => {}
                t => {
                    // Too deep: read, but not kept.
                    let v = if depth < MAX_DEPTH { self.value(t, depth + 1) } else { None };
                    if self.values < MAX_VALUES {
                        all.extend(v)
                    }
                }
            }
        }
        if list {
            all.shrink_to_fit();
            return Some(Value::List(Rc::new(all)));
        }
        let mut dict = Dict::default();
        let mut values = all.into_iter().peekable();
        while let Some(k) = values.next() {
            // What is not a name is not a key, and the next may be.
            let Value::Name(k) = k else { continue };
            dict.0.extend(values.next().map(|v| (k, v)));
        }
        Some(Value::Dict(Rc::new(dict)))
    }

    /// The data of an image among the operators, which ends at the word `EI`.
    pub fn skip_image(&mut self) {
        let mut last = [b' '; 4];
        while let Some(b) = self.next() {
            last = [last[1], last[2], last[3], b];
            if is_white(last[0]) && last[1..3] == *b"EI" && is_white(b) {
                // Two letters may also be there by chance: then what follows is not text.
                let next = &self.buf[self.at..self.end.min(self.at + 12)];
                if next.iter().all(|b| is_white(*b) || (0x20..0x7f).contains(b)) {
                    return;
                }
            }
        }
    }
}

fn reference(all: &mut Vec<Value>) {
    if let [.., Value::Number(n), Value::Number(_)] = all[..] {
        all.truncate(all.len() - 2);
        all.push(if (0.0..=u32::MAX as f64).contains(&n) { Value::Ref(n as u32) } else { Value::Null });
    }
}
