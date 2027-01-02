//! Runs the operators of a page, as far as they place text.

use super::file::File;
use super::filter::Bytes;
use super::font::Font;
use super::layout::Layout;
use super::object::{Dict, Lexer, Value};
use crate::encoding::{decode, guess, mark};
use crate::input::Res;
use crate::out::Out;
use std::collections::HashMap;
use std::io::{self, Read};
use std::rc::Rc;

const MAX_DEPTH: usize = 12;
const MAX_SAVED: usize = 1000;
const MAX_FONTS: usize = 32 << 20;
const MAX_NOTES: usize = 10_000;
/// What a drawing used inside another costs at least, or a few could call each other for hours.
const COST: u64 = 2000;

#[derive(Clone, Copy, Debug)]
pub struct Matrix([f32; 6]);

impl Matrix {
    const ONE: Matrix = Matrix([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);

    fn of(v: &[Value]) -> Option<Matrix> {
        let mut m = [0.0; 6];
        for (to, v) in m.iter_mut().zip(v.get(..6)?) {
            *to = v.number()? as f32;
        }
        Some(Matrix(m))
    }

    /// This one first, and then the other.
    fn then(&self, o: &Matrix) -> Matrix {
        let ([a, b, c, d, e, f], o) = (self.0, o.0);
        Matrix([
            a * o[0] + b * o[2],
            a * o[1] + b * o[3],
            c * o[0] + d * o[2],
            c * o[1] + d * o[3],
            e * o[0] + f * o[2] + o[4],
            e * o[1] + f * o[3] + o[5],
        ])
    }
}

#[derive(Clone)]
struct State {
    matrix: Matrix,
    font: Option<Rc<Font>>,
    size: f32,
    chars: f32,
    words: f32,
    scale: f32,
    leading: f32,
    rise: f32,
}

pub struct Pages<'f, 'i, 'a> {
    file: &'f File<'i, 'a>,
    fonts: HashMap<u32, Rc<Font>>,
    weight: usize,
    layout: Layout,
}

/// Streams that are read as one, with a space between them.
struct Joined<'i> {
    parts: Vec<Bytes<'i>>,
}

impl Read for Joined<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        while let Some(part) = self.parts.last_mut() {
            match part.read(buf) {
                Ok(n) if n > 0 => return Ok(n),
                _ => self.parts.pop(),
            };
            if let Some(b) = buf.first_mut() {
                *b = b' ';
                return Ok(1);
            }
        }
        Ok(0)
    }
}

impl<'f, 'i, 'a> Pages<'f, 'i, 'a> {
    pub fn new(file: &'f File<'i, 'a>) -> Pages<'f, 'i, 'a> {
        Pages { file, fonts: HashMap::new(), weight: 0, layout: Layout::default() }
    }

    pub fn finish(&mut self, out: &mut Out) -> Res<()> {
        self.layout.finish(out)
    }

    pub fn page(&mut self, page: &Dict, resources: &Value, out: &mut Out) -> Res<()> {
        let mut parts: Vec<Value> = match self.file.at(page, "Contents") {
            Value::List(l) => l.iter().take(100_000).cloned().collect(),
            v => vec![v],
        };
        parts.reverse();
        let file = self.file;
        // Each is opened only when its turn comes: there may be thousands.
        let open = parts.into_iter().map(|v| Box::new(Later { file, value: Some(v), from: None }) as Bytes).collect();
        let empty = Rc::new(Dict::default());
        self.run(Box::new(Joined { parts: open }), resources.dict().unwrap_or(&empty), Matrix::ONE, 0, out)?;
        self.notes(page, out)?;
        self.layout.end_page(out)
    }

    /// What was written in forms, and the notes put over the page.
    fn notes(&mut self, page: &Dict, out: &mut Out) -> Res<()> {
        let list = self.file.at(page, "Annots");
        let mut texts = Vec::new();
        for v in list.list().iter().take(MAX_NOTES) {
            let note = self.file.follow(v);
            let Some(d) = note.dict() else { continue };
            let kind = self.file.at(d, "Subtype");
            if matches!(kind.name(), "Widget" | "FreeText" | "Stamp") {
                let look = self.file.at(d, "AP");
                let mut look = look.dict().map_or(Value::Null, |l| self.file.at(l, "N"));
                if let Value::Dict(states) = &look {
                    look = self.file.at(states, self.file.at(d, "AS").name());
                }
                if let Value::Stream(s) = &look {
                    let number = |v: Value, i: usize| {
                        v.list().get(i).and_then(|v| self.file.follow(v).number()).unwrap_or(0.0) as f32
                    };
                    let place = |i| number(self.file.at(d, "Rect"), i) - number(self.file.at(&s.dict, "BBox"), i);
                    let matrix = Matrix([1.0, 0.0, 0.0, 1.0, place(0), place(1)]);
                    self.form(&look, &Rc::new(Dict::default()), matrix, 1, out)?;
                    continue;
                }
            }
            let names: &[&str] = match kind.name() {
                "Widget" => &["V"],
                "Popup" | "Link" => &[],
                _ => &["Contents"],
            };
            for name in names {
                if let Some(t) = self.file.at(d, name).text() {
                    texts.push(written(t));
                }
            }
        }
        if texts.is_empty() {
            return Ok(());
        }
        self.layout.end_page(out)?;
        for t in texts {
            out.text(&t.replace('\r', "\n"))?;
            out.line();
        }
        Ok(())
    }

    fn font(&mut self, resources: &Dict, name: &str) -> Option<Rc<Font>> {
        let fonts = self.file.at(resources, "Font");
        let v = fonts.dict()?.get(name).clone();
        let id = if let Value::Ref(id) = v { Some(id) } else { None };
        if let Some(f) = id.and_then(|id| self.fonts.get(&id)) {
            return Some(f.clone());
        }
        let v = self.file.follow(&v);
        let font = Rc::new(Font::read(self.file, v.dict()?));
        let _ = self.file.input.work(COST);
        if let Some(id) = id {
            self.weight += font.weight;
            if self.weight > MAX_FONTS {
                self.fonts.clear();
                self.weight = font.weight;
            }
            self.fonts.insert(id, font.clone());
        }
        Some(font)
    }

    fn form(&mut self, form: &Value, resources: &Rc<Dict>, matrix: Matrix, depth: usize, out: &mut Out) -> Res<()> {
        let Value::Stream(s) = form else { return Ok(()) };
        if depth > MAX_DEPTH || self.file.input.work(COST).is_err() {
            return Ok(());
        }
        let own = self.file.at(&s.dict, "Matrix");
        let own: Vec<Value> = own.list().iter().take(6).map(|v| self.file.follow(v)).collect();
        let matrix = Matrix::of(&own).unwrap_or(Matrix::ONE).then(&matrix);
        let found = self.file.at(&s.dict, "Resources");
        let Some(from) = self.file.open_stream(s) else { return Ok(()) };
        self.run(from, found.dict().unwrap_or(resources), matrix, depth, out)
    }

    fn run(&mut self, from: Bytes, resources: &Rc<Dict>, matrix: Matrix, depth: usize, out: &mut Out) -> Res<()> {
        let mut lexer = Lexer::new(from);
        let mut now =
            State { matrix, font: None, size: 1.0, chars: 0.0, words: 0.0, scale: 1.0, leading: 0.0, rise: 0.0 };
        let mut saved: Vec<State> = Vec::new();
        let mut ignored = 0u64;
        let (mut line, mut text) = (Matrix::ONE, Matrix::ONE);
        let mut fonts: HashMap<Rc<str>, Option<Rc<Font>>> = HashMap::new();
        let mut marks = 0u32;
        // The open mark that says what its letters are, if there is one.
        let mut actual: Option<u32> = None;
        let mut v: Vec<Value> = Vec::new();
        while lexer.words(&mut v) {
            let n = |i: usize| v.get(i).and_then(|v| v.number()).unwrap_or(0.0) as f32;
            let last = v.last();
            match &lexer.word[..] {
                b"q" => {
                    if saved.len() < MAX_SAVED {
                        saved.push(now.clone())
                    } else {
                        ignored += 1
                    }
                }
                b"Q" => {
                    if ignored > 0 {
                        ignored -= 1
                    } else if let Some(s) = saved.pop() {
                        now = s
                    }
                }
                b"cm" => {
                    if let Some(m) = Matrix::of(&v) {
                        now.matrix = m.then(&now.matrix)
                    }
                }
                b"BT" => (line, text) = (Matrix::ONE, Matrix::ONE),
                b"Tf" => {
                    now.size = n(1);
                    if let Some(Value::Name(name)) = v.first() {
                        if fonts.len() > 1000 {
                            fonts.clear();
                        }
                        now.font = match fonts.get(name) {
                            Some(f) => f.clone(),
                            None => {
                                let f = self.font(resources, name);
                                fonts.insert(name.clone(), f.clone());
                                f
                            }
                        };
                    }
                }
                b"Tc" => now.chars = n(0),
                b"Tw" => now.words = n(0),
                b"Tz" => now.scale = n(0) / 100.0,
                b"TL" => now.leading = n(0),
                b"Ts" => now.rise = n(0),
                b"Td" | b"TD" => {
                    if lexer.word == b"TD" {
                        now.leading = -n(1);
                    }
                    line = Matrix([1.0, 0.0, 0.0, 1.0, n(0), n(1)]).then(&line);
                    text = line;
                }
                b"Tm" => {
                    if let Some(m) = Matrix::of(&v) {
                        (line, text) = (m, m);
                    }
                }
                b"T*" | b"'" | b"\"" => {
                    if lexer.word == b"\"" {
                        (now.words, now.chars) = (n(0), n(1));
                    }
                    line = Matrix([1.0, 0.0, 0.0, 1.0, 0.0, -now.leading]).then(&line);
                    text = line;
                    if let Some(t) = last.and_then(|v| v.text()) {
                        self.show(&now, &mut text, t);
                    }
                }
                b"Tj" => {
                    if let Some(t) = last.and_then(|v| v.text()) {
                        self.show(&now, &mut text, t);
                    }
                }
                b"TJ" => {
                    for v in last.map_or(&[][..], |v| v.list()) {
                        match v {
                            Value::Text(t) => self.show(&now, &mut text, t),
                            Value::Number(back) => {
                                let move_by = -*back as f32 / 1000.0 * now.size;
                                let vertical = now.font.as_ref().is_some_and(|f| f.vertical);
                                let (x, y) = if vertical { (0.0, move_by) } else { (move_by * now.scale, 0.0) };
                                text = Matrix([1.0, 0.0, 0.0, 1.0, x, y]).then(&text);
                            }
                            _ => {}
                        }
                    }
                }
                b"Do" => {
                    if let Some(Value::Name(name)) = last {
                        let all = self.file.at(resources, "XObject");
                        let form = all.dict().map_or(Value::Null, |d| self.file.at(d, name));
                        if form.dict().is_some_and(|d| self.file.at(d, "Subtype").name() == "Form") {
                            self.form(&form, resources, now.matrix, depth + 1, out)?;
                        }
                    }
                }
                b"BDC" | b"BMC" => {
                    marks = marks.saturating_add(1);
                    if actual.is_none() {
                        let d = match last {
                            Some(Value::Name(name)) if v.len() > 1 => {
                                let all = self.file.at(resources, "Properties");
                                all.dict().map_or(Value::Null, |d| self.file.at(d, name))
                            }
                            Some(v) => v.clone(),
                            None => Value::Null,
                        };
                        let said = d.dict().map(|d| self.file.at(d, "ActualText"));
                        if let Some(t) = said.as_ref().and_then(|t| t.text()) {
                            actual = Some(marks);
                            self.layout.open_actual(written(t));
                        }
                    }
                }
                b"EMC" => {
                    if actual == Some(marks) {
                        actual = None;
                        self.layout.close_actual();
                    }
                    marks = marks.saturating_sub(1);
                }
                b"ID" => lexer.skip_image(),
                _ => {}
            }
            v.clear();
            if self.layout.is_full() {
                self.layout.end_page(out)?;
            }
        }
        if actual.is_some() {
            self.layout.close_actual();
        }
        Ok(())
    }

    fn show(&mut self, now: &State, text: &mut Matrix, bytes: &[u8]) {
        let Some(font) = &now.font else { return };
        let layout = &mut self.layout;
        font.show(bytes, &mut |s, width, space| {
            let m = text.then(&now.matrix).0;
            let wide = width * font.unit * now.size;
            let more = now.chars + if space { now.words } else { 0.0 };
            // Where the next one starts, in the units of text.
            let (x, y) = if font.vertical { (0.0, -now.size - more) } else { ((wide + more) * now.scale, 0.0) };
            let end = if font.vertical { (0.0, -now.size) } else { (wide * now.scale, 0.0) };
            let (x0, y0) = (m[4] + now.rise * m[2], m[5] + now.rise * m[3]);
            let to = (x0 + end.0 * m[0] + end.1 * m[2], y0 + end.0 * m[1] + end.1 * m[3]);
            let height = (m[2] * m[2] + m[3] * m[3]).sqrt() * now.size.abs();
            let along = (m[0] * m[0] + m[1] * m[1]).sqrt() * now.size.abs();
            let size = if font.vertical { along } else { height };
            let way = if font.vertical {
                (-m[2] * now.size.signum(), -m[3] * now.size.signum())
            } else {
                (m[0] * now.size.signum(), m[1] * now.size.signum())
            };
            layout.glyph(s, (x0, y0), to, way, size);
            *text = Matrix([1.0, 0.0, 0.0, 1.0, x, y]).then(text);
        });
    }
}

/// A stream that is found only when it is read.
struct Later<'f, 'i, 'a> {
    file: &'f File<'i, 'a>,
    value: Option<Value>,
    from: Option<Bytes<'i>>,
}

impl Read for Later<'_, '_, '_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if let Some(v) = self.value.take() {
            if let Value::Stream(s) = self.file.follow(&v) {
                self.from = self.file.open_stream(&s);
            }
        }
        self.from.as_mut().map_or(Ok(0), |f| f.read(buf))
    }
}

/// A text that is for people, and not in the codes of a font.
fn written(t: &[u8]) -> String {
    match mark(t) {
        Some((e, n)) => decode(&t[n..], e),
        None => guess(t),
    }
}
