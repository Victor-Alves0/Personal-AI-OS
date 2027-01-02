//! Puts the text together: lines, cells and spaces, up to the limit.

use crate::input::{Res, Stop};

const PIECE: usize = 32 << 10;

pub struct Out<'a> {
    sink: &'a mut dyn FnMut(&str),
    buf: String,
    left: usize,
    /// Something that is not white space was sent.
    pub any: bool,
    /// Breaks wait here until there is text after them.
    lines: u8,
    tabs: u16,
    space: bool,
    /// The place in the line where the open cell started.
    cell: (u8, u16),
    in_cell: bool,
    at_start: bool,
}

/// More empty cells than this in a row say nothing.
const MAX_TABS: u16 = 32;

impl<'a> Out<'a> {
    pub fn new(sink: &'a mut dyn FnMut(&str), limit: usize) -> Out<'a> {
        Out {
            sink,
            buf: String::new(),
            left: limit,
            any: false,
            lines: 0,
            tabs: 0,
            space: false,
            cell: (0, 0),
            in_cell: false,
            at_start: true,
        }
    }

    fn push(&mut self, s: &str) -> Res<()> {
        if s.len() > self.left {
            self.buf.push_str(&s[..s.floor_char_boundary(self.left)]);
            self.left = 0;
            self.any |= !self.buf.trim().is_empty();
            return Err(Stop::Enough);
        }
        self.left -= s.len();
        self.buf.push_str(s);
        if self.buf.len() >= PIECE {
            self.send();
        }
        Ok(())
    }

    fn send(&mut self) {
        if !self.buf.is_empty() {
            self.any = self.any || !self.buf.trim().is_empty();
            (self.sink)(&self.buf);
            self.buf.clear();
        }
    }

    /// How much there is room for, which changes when something is written.
    pub fn left(&self) -> usize {
        self.left
    }

    pub fn finish(&mut self) {
        self.send();
    }

    /// Text exactly as it is, without the characters that control machines.
    pub fn raw(&mut self, s: &str) -> Res<()> {
        let control = |b: u8| (b < 0x20 && b != b'\n' && b != b'\t') || b == 0x7f;
        if !s.bytes().any(control) {
            return self.push(s);
        }
        let mut parts = s.split_inclusive(|c: char| c.is_ascii() && control(c as u8)).peekable();
        while let Some(part) = parts.next() {
            let end = part.len() - 1;
            match part.as_bytes()[end] {
                b if !control(b) => self.push(part)?,
                b => {
                    self.push(&part[..end])?;
                    // Old files of Mac end their lines only with this.
                    let alone = b == b'\r' && !parts.peek().is_some_and(|p| p.starts_with('\n'));
                    if b == b'\x0c' || alone {
                        self.push("\n")?
                    }
                }
            }
        }
        Ok(())
    }

    /// Text of a document. Its line breaks count, its spaces too.
    pub fn text(&mut self, s: &str) -> Res<()> {
        if !s.bytes().any(|b| b < 0x20 || b == 0x7f) {
            return self.run(s);
        }
        for part in s.split_inclusive(|c: char| c.is_ascii_control()) {
            let (rest, last) = part.split_at(part.floor_char_boundary(part.len() - 1));
            match last {
                "\n" | "\x0b" | "\x0c" => {
                    self.run(rest)?;
                    if self.lines > 0 { self.gap() } else { self.line() }
                }
                "\t" => {
                    self.run(rest)?;
                    self.tab()
                }
                l if l.starts_with(|c: char| c.is_ascii_control()) => self.run(rest)?,
                _ => self.run(part)?,
            }
        }
        Ok(())
    }

    fn run(&mut self, s: &str) -> Res<()> {
        let fresh = self.at_start || self.lines > 0;
        let s = if fresh { s.trim_start_matches([' ', '\u{feff}']) } else { s };
        if s.is_empty() {
            return Ok(());
        }
        self.breaks()?;
        self.push(s)
    }

    fn breaks(&mut self) -> Res<()> {
        if self.at_start {
            (self.at_start, self.lines) = (false, 0);
        } else if self.lines > 0 {
            let kept = self.buf.trim_end_matches(' ').len();
            self.left += self.buf.len() - kept;
            self.buf.truncate(kept);
            self.push(if self.lines == 1 { "\n" } else { "\n\n" })?;
        } else if self.tabs == 0 && self.space && !self.buf.ends_with([' ', '\n', '\t']) {
            self.push(" ")?;
        }
        for _ in 0..self.tabs.min(MAX_TABS) {
            self.push("\t")?;
        }
        (self.lines, self.tabs, self.space, self.in_cell) = (0, 0, false, false);
        Ok(())
    }

    /// Text where any white space is only a separator, as in HTML.
    pub fn words(&mut self, s: &str) -> Res<()> {
        let white = |c: char| c.is_ascii_whitespace();
        if s.starts_with(white) {
            self.space = true;
        }
        let mut first = true;
        for w in s.split(white).filter(|w| !w.is_empty()) {
            self.space |= !first;
            first = false;
            self.run(w)?;
        }
        self.space |= !first && s.ends_with(white);
        Ok(())
    }

    pub fn space(&mut self) {
        self.space = true;
    }

    pub fn tab(&mut self) {
        self.tabs = self.tabs.saturating_add(1);
    }

    pub fn line(&mut self) {
        self.lines = self.lines.max(1);
        (self.tabs, self.space) = (0, false);
    }

    /// An empty line, as between paragraphs or pages.
    pub fn gap(&mut self) {
        self.line();
        self.lines = 2;
    }

    pub fn open_cell(&mut self) {
        self.cell = (self.lines, self.tabs);
        self.in_cell = true;
    }

    /// Ends a cell: what comes next goes after a tab, in the same line.
    pub fn close_cell(&mut self) {
        if self.in_cell {
            (self.lines, self.tabs) = self.cell;
        } else {
            (self.lines, self.tabs) = (0, 0);
        }
        self.in_cell = false;
        self.space = false;
        self.tab();
    }

    /// Jumps over `n` empty cells.
    pub fn skip_cells(&mut self, n: usize) {
        self.tabs = self.tabs.saturating_add(n.min(MAX_TABS as usize) as u16);
    }
}
