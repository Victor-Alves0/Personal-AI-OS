//! Excel since 2007.

use crate::input::{Res, Stop};
use crate::markup::{Event, Markup, optional, texts};
use crate::number::Format;
use crate::office::{Link, links};
use crate::out::Out;
use crate::zip::Zip;
use std::collections::{HashMap, VecDeque};

const MAX_SHEETS: usize = 10_000;
const MAX_STYLES: usize = 100_000;
/// A cell holds 32,767 characters.
const MAX_CELL: usize = 128 << 10;

/// The texts that the cells cite by number. They may be more than what fits in
/// memory, so only some are kept, near the last one used: programs write them
/// in the order in which the cells use them.
struct Strings<'z, 'i, 'a> {
    zip: &'z Zip<'i, 'a>,
    name: Option<String>,
    xml: Option<Markup<'i>>,
    blocks: VecDeque<Block>,
    /// How many there are, when the end was reached.
    total: Option<usize>,
    restarts: u32,
}

struct Block {
    first: usize,
    text: String,
    ends: Vec<u32>,
}

const BLOCK: usize = 4 << 20;
const BLOCK_STRINGS: usize = 200_000;
const BLOCKS: usize = 16;
/// Going back costs reading all again.
const MAX_RESTARTS: u32 = 8;

impl Strings<'_, '_, '_> {
    fn restart(&mut self) {
        self.blocks.clear();
        self.xml = self.name.as_ref().and_then(|n| self.zip.open_name(n).ok()).map(Markup::xml);
    }

    fn get(&mut self, i: usize) -> Option<&str> {
        if self.total.is_some_and(|t| i >= t) {
            return None;
        }
        if self.xml.is_none() || self.blocks.front().is_some_and(|b| i < b.first) {
            if self.restarts > MAX_RESTARTS {
                return None;
            }
            self.restarts += 1;
            self.restart();
        }
        while self.blocks.back().is_none_or(|b| i >= b.first + b.ends.len()) {
            if self.read().is_none() {
                self.total = Some(self.blocks.back().map_or(0, |b| b.first + b.ends.len()));
                return None;
            }
        }
        let b = self.blocks.iter().find(|b| i < b.first + b.ends.len())?;
        let k = i.checked_sub(b.first)?;
        let start = if k == 0 { 0 } else { b.ends[k - 1] as usize };
        b.text.get(start..b.ends[k] as usize)
    }

    /// Reads the next one.
    fn read(&mut self) -> Option<()> {
        let xml = self.xml.as_mut()?;
        loop {
            match xml.next().ok()? {
                Event::Start if xml.name() == "si" => break,
                Event::Over => return None,
                _ => {}
            }
        }
        if self.blocks.back().is_none_or(|b| b.text.len() >= BLOCK || b.ends.len() >= BLOCK_STRINGS) {
            let first = self.blocks.back().map_or(0, |b| b.first + b.ends.len());
            if self.blocks.len() == BLOCKS {
                self.blocks.pop_front();
            }
            self.blocks.push_back(Block { first, text: String::new(), ends: Vec::new() });
        }
        let b = self.blocks.back_mut()?;
        let start = b.text.len();
        let read = rich(xml, "si", |t| {
            if b.text.len() - start < MAX_CELL {
                b.text.push_str(t)
            }
        });
        b.ends.push(b.text.len() as u32);
        read.ok()
    }
}

/// The pieces of a text with formats, up to the end of `name`.
fn rich(xml: &mut Markup, name: &str, mut each: impl FnMut(&str)) -> Res<()> {
    let mut inside = false;
    loop {
        match xml.next()? {
            Event::Start => {
                inside = xml.name() == "t";
                // How to read the characters, in Japanese.
                if xml.name() == "rPh" {
                    xml.skip_element()?;
                }
            }
            Event::End if xml.name() == name => return Ok(()),
            Event::End => inside = false,
            Event::Text if inside => each(xml.text()),
            Event::Text => {}
            Event::Over => return Ok(()),
        }
    }
}

/// The format of each style.
fn styles(zip: &Zip, name: &str) -> Vec<Format> {
    let (mut custom, mut all): (HashMap<u32, String>, Vec<Format>) = (HashMap::new(), Vec::new());
    let Ok(from) = zip.open_name(name) else { return all };
    let mut xml = Markup::xml(from);
    let mut inside = false;
    while let Ok(event) = xml.next() {
        let number = |xml: &Markup| xml.attribute("numFmtId").and_then(|n| n.parse().ok());
        match event {
            Event::Start => match xml.name() {
                "numFmt" if custom.len() < MAX_STYLES => {
                    if let (Some(id), Some(code)) = (number(&xml), xml.attribute("formatCode")) {
                        custom.insert(id, code);
                    }
                }
                "cellXfs" => inside = true,
                "xf" if inside && all.len() < MAX_STYLES => {
                    let id = number(&xml).unwrap_or(0);
                    all.push(custom.get(&id).map_or_else(|| Format::built_in(id), |c| Format::new(c)));
                }
                _ => {}
            },
            Event::End if xml.name() == "cellXfs" => break,
            Event::Over => break,
            _ => {}
        }
    }
    all
}

pub fn text(zip: &Zip, main: &str, out: &mut Out) -> Res<()> {
    let folder = main.rsplit_once('/').map_or("", |f| f.0);
    let found = links(zip, main);
    let of_kind = |kind: &str| found.values().find(|l| l.kind == kind).map(|l| l.target.clone());
    let mut sheets: Vec<(String, String)> = Vec::new();
    let mut from_1904 = false;
    if let Ok(from) = zip.open_name(main) {
        let mut xml = Markup::xml(from);
        while let Ok(event) = xml.next() {
            match event {
                Event::Start if xml.name() == "workbookPr" => {
                    from_1904 = xml.attribute("date1904").is_some_and(|v| v == "1" || v == "true")
                }
                Event::Start if xml.name() == "sheet" && sheets.len() < MAX_SHEETS => {
                    let link = xml.prefixed("id").and_then(|id| found.get(&id));
                    sheets.extend(link.map(|l| (xml.attribute("name").unwrap_or_default(), l.target.clone())))
                }
                Event::Over => break,
                _ => {}
            }
        }
    }
    if sheets.is_empty() {
        let parts = zip.parts(&format!("{folder}/worksheets/"));
        sheets = parts.into_iter().map(|p| (String::new(), p.to_string())).collect();
    }
    let styles = styles(zip, &of_kind("styles").unwrap_or_else(|| format!("{folder}/styles.xml")));
    let name = of_kind("sharedStrings").unwrap_or_else(|| format!("{folder}/sharedStrings.xml"));
    let name = zip.find(&name).map(|e| e.name.clone());
    let mut strings = Strings { zip, name, xml: None, blocks: VecDeque::new(), total: None, restarts: 0 };
    let mut worst = if sheets.is_empty() { Err(Stop::Broken) } else { Ok(()) };
    for (name, part) in sheets {
        out.gap();
        out.text(&name)?;
        out.line();
        let result = zip.open_name(&part).and_then(|from| {
            let mut sheet = Sheet { xml: Markup::xml(from), strings: &mut strings, styles: &styles, from_1904 };
            sheet.cells(out)
        });
        match result {
            Err(Stop::Enough | Stop::Protected) => return result,
            Err(_) => worst = result,
            Ok(()) => {}
        }
        let mut more: Vec<Link> = links(zip, &part).into_values().collect();
        more.sort_by(|a, b| a.target.cmp(&b.target));
        for link in more {
            let (name, lines): (&str, &[&str]) = match link.kind.as_str() {
                "comments" => ("t", &["comment"]),
                "threadedComment" => ("text", &["text"]),
                "drawing" => ("t", &["p"]),
                _ => continue,
            };
            out.gap();
            optional(zip.open_name(&link.target).and_then(|from| texts(from, name, lines, out)))?;
        }
    }
    worst
}

struct Sheet<'s, 'z, 'i, 'a> {
    xml: Markup<'i>,
    strings: &'s mut Strings<'z, 'i, 'a>,
    styles: &'s [Format],
    from_1904: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Number,
    Shared,
    Text,
    Bool,
}

impl Sheet<'_, '_, '_, '_> {
    fn cells(&mut self, out: &mut Out) -> Res<()> {
        let (mut column, mut kind, mut style) = (0usize, Kind::Number, 0usize);
        let (mut value, mut inside) = (String::new(), false);
        loop {
            match self.xml.next()? {
                Event::Start => match self.xml.name() {
                    "c" => {
                        value.clear();
                        (kind, style) = (Kind::Number, 0);
                        let mut at = None;
                        for (k, v) in self.xml.attributes() {
                            match k {
                                "r" => at = place(v),
                                "s" => style = v.parse().unwrap_or(0),
                                "t" => {
                                    kind = match v {
                                        "s" => Kind::Shared,
                                        "b" => Kind::Bool,
                                        "n" => Kind::Number,
                                        _ => Kind::Text,
                                    }
                                }
                                _ => {}
                            }
                        }
                        if let Some(at) = at.filter(|at| *at > column) {
                            out.skip_cells(at - column);
                            column = at;
                        }
                    }
                    "v" => inside = true,
                    "is" => rich(&mut self.xml, "is", |t| {
                        if value.len() < MAX_CELL {
                            value.push_str(t)
                        }
                    })?,
                    _ => {}
                },
                Event::End => match self.xml.name() {
                    "v" => inside = false,
                    "c" => {
                        if !value.is_empty() {
                            let shown;
                            let text = match kind {
                                Kind::Text => &value,
                                Kind::Bool if value.trim() == "0" => "FALSE",
                                Kind::Bool => "TRUE",
                                Kind::Shared => {
                                    value.trim().parse().ok().and_then(|i| self.strings.get(i)).unwrap_or("")
                                }
                                Kind::Number => match value.trim().parse::<f64>() {
                                    Ok(n) => {
                                        shown = match self.styles.get(style) {
                                            Some(f) => f.show(n, self.from_1904),
                                            None => crate::number::plain(n),
                                        };
                                        &shown
                                    }
                                    Err(_) => &value,
                                },
                            };
                            cell(text, out)?;
                        }
                        out.tab();
                        column += 1;
                    }
                    "row" => {
                        out.line();
                        column = 0;
                    }
                    "sheetData" => return Ok(()),
                    _ => {}
                },
                Event::Text if inside && value.len() < MAX_CELL => value.push_str(self.xml.text()),
                Event::Text => {}
                Event::Over => return Ok(()),
            }
        }
    }
}

/// A cell stays in one line.
pub fn cell(text: &str, out: &mut Out) -> Res<()> {
    if text.contains(['\n', '\r', '\t']) { out.words(text) } else { out.text(text) }
}

/// The column of a cell like `AB12`, from zero.
fn place(name: &str) -> Option<usize> {
    let letters = name.bytes().take_while(u8::is_ascii_alphabetic).take(4);
    let n = letters.fold(0, |n, b| n * 26 + (b.to_ascii_uppercase() - b'A') as usize + 1);
    n.checked_sub(1)
}
