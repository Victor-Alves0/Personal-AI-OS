//! OpenDocument: text, sheets and presentations of LibreOffice and others.

use crate::input::{Res, Stop};
use crate::markup::{Event, Markup, optional};
use crate::out::Out;
use crate::zip::Zip;
use std::io::Read;

pub fn text(zip: &Zip, out: &mut Out) -> Res<()> {
    if let Ok(from) = zip.open_name("META-INF/manifest.xml") {
        let mut xml = Markup::xml(from);
        while let Ok(event) = xml.next() {
            match event {
                Event::Start if xml.name() == "encryption-data" => return Err(Stop::Protected),
                Event::Over => break,
                _ => {}
            }
        }
    }
    zip.open_name("content.xml").and_then(|from| flat(from, out))?;
    // The headers and footers of the pages.
    out.gap();
    optional(zip.open_name("styles.xml").and_then(|from| flat(from, out)))
}

/// One XML with everything, as the parts of the zip are too.
pub fn flat(from: Box<dyn Read + '_>, out: &mut Out) -> Res<()> {
    let mut xml = Markup::xml(from);
    // Text counts only inside paragraphs.
    let mut paragraphs = 0u32;
    let mut sheets = false;
    // The cell that is open: how many times it repeats, its text, and the value behind it.
    let (mut times, mut cell, mut value) = (1, String::new(), None);
    loop {
        match xml.next()? {
            Event::Start => match xml.name() {
                "p" | "h" => paragraphs += 1,
                "s" if paragraphs > 0 => {
                    let n = xml.attribute("c").and_then(|c| c.parse::<usize>().ok()).unwrap_or(1);
                    out.text(&" ".repeat(n.min(64)))?
                }
                "tab" if paragraphs > 0 => out.tab(),
                "line-break" => out.line(),
                "spreadsheet" => sheets = true,
                "table" | "page" => {
                    out.gap();
                    // In a text, the program chose the name of a table, and nobody sees it.
                    let shown = if xml.name() == "table" { sheets } else { true };
                    if let Some(name) = xml.attribute("name").filter(|n| shown && (sheets || !is_automatic(n))) {
                        out.text(&name)?;
                        out.line()
                    }
                }
                "table-cell" | "covered-table-cell" => {
                    times = xml.attribute("number-columns-repeated").and_then(|n| n.parse().ok()).unwrap_or(1usize);
                    out.open_cell();
                    cell.clear();
                    value = None;
                    for name in ["date-value", "time-value", "string-value", "boolean-value", "value"] {
                        value = value.or_else(|| xml.attribute(name));
                    }
                }
                // Who wrote each comment, and what was erased.
                "creator" | "date" if xml.prefix() == "dc" => xml.skip_element()?,
                "tracked-changes" | "creator-initials" => xml.skip_element()?,
                "scripts" | "font-face-decls" | "binary-data" | "meta" | "settings" | "automatic-styles"
                | "sender-initials" => xml.skip_element()?,
                _ => {}
            },
            Event::End => match xml.name() {
                "p" | "h" => {
                    paragraphs = paragraphs.saturating_sub(1);
                    out.line()
                }
                "table-cell" | "covered-table-cell" => {
                    if let Some(v) = value.take().filter(|_| cell.is_empty()) {
                        out.text(&v)?;
                        cell = v;
                    }
                    out.close_cell();
                    if cell.is_empty() {
                        out.skip_cells(times.saturating_sub(1))
                    } else {
                        for _ in 1..times.min(MAX_REPEATED) {
                            out.text(&cell)?;
                            out.close_cell()
                        }
                    }
                    times = 1
                }
                "table-row" => out.line(),
                "table" | "page" | "frame" => out.gap(),
                _ => {}
            },
            Event::Text if paragraphs > 0 => {
                if times > 1 && cell.len() < 1024 {
                    cell.push_str(xml.text())
                } else if cell.is_empty() {
                    cell.push('.')
                }
                out.words(xml.text())?
            }
            Event::Text => {}
            Event::Over => return Ok(()),
        }
    }
}

/// The same value in more cells than this is a fill.
const MAX_REPEATED: usize = 32;

/// A name as `page1`, which the program gave.
fn is_automatic(name: &str) -> bool {
    name.trim_end_matches(|c: char| c.is_ascii_digit()) == "page"
}
