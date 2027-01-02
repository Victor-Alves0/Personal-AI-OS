//! Word and PowerPoint since 2007, and what a zip is when its type does not say.

use crate::input::{Res, Stop};
use crate::markup::{Event, Markup, optional, texts};
use crate::out::Out;
use crate::zip::Zip;
use crate::{epub, odf, sheet};
use std::collections::HashMap;
use std::io::Read;

const MAX_LINKS: usize = 200_000;

/// The text of the document in a zip, whatever it was said to be.
pub fn any(zip: &Zip, said: &str, out: &mut Out) -> Res<()> {
    if zip.find("META-INF/container.xml").is_some() && !said.contains("java") {
        return epub::text(zip, out);
    }
    if zip.find("content.xml").is_some() {
        return odf::text(zip, out);
    }
    if zip.find("EncryptedPackage").is_some() {
        return Err(Stop::Protected);
    }
    let main = links(zip, "").into_values().find(|l| l.kind == "officeDocument").map(|l| l.target);
    let starts = |from: &str| main.as_deref().is_some_and(|m| m.to_ascii_lowercase().starts_with(from));
    // Without the links, as when the end of the file is missing, the usual places.
    let has = |from: &str| main.is_none() && !zip.parts(from).is_empty();
    if starts("word/") || has("word/") {
        return word(zip, main.as_deref().unwrap_or("word/document.xml"), out);
    }
    if starts("xl/") || has("xl/") {
        return sheet::text(zip, main.as_deref().unwrap_or("xl/workbook.xml"), out);
    }
    if starts("ppt/") || has("ppt/") {
        return slides(zip, main.as_deref().unwrap_or("ppt/presentation.xml"), out);
    }
    // Some programs put the main part in a place of their own.
    if let Some(main) = main {
        let mut xml = Markup::xml(zip.open_name(&main)?);
        loop {
            match xml.next()? {
                Event::Start => match xml.name() {
                    "document" => return word(zip, &main, out),
                    "workbook" => return sheet::text(zip, &main, out),
                    "presentation" => return slides(zip, &main, out),
                    _ => break,
                },
                Event::Over => break,
                _ => {}
            }
        }
    }
    Err(Stop::NoText)
}

pub struct Link {
    /// The last word of its type, which is an address.
    pub kind: String,
    pub target: String,
}

/// What a part cites, by id. The name of the part is empty for the whole file.
pub fn links(zip: &Zip, part: &str) -> HashMap<String, Link> {
    let (folder, file) = part.rsplit_once('/').unwrap_or(("", part));
    let name = if folder.is_empty() { format!("_rels/{file}.rels") } else { format!("{folder}/_rels/{file}.rels") };
    let mut all = HashMap::new();
    let Ok(from) = zip.open_name(&name) else { return all };
    let mut xml = Markup::xml(from);
    while let Ok(event) = xml.next() {
        match event {
            Event::Start if xml.name() == "Relationship" && all.len() < MAX_LINKS => {
                if xml.attribute("TargetMode").is_some_and(|m| m == "External") {
                    continue;
                }
                let (Some(id), Some(target)) = (xml.attribute("Id"), xml.attribute("Target")) else { continue };
                let kind = xml.attribute("Type").unwrap_or_default();
                let kind = kind.rsplit('/').next().unwrap_or("").to_string();
                all.insert(id, Link { kind, target: join(folder, &target) });
            }
            Event::Over => break,
            _ => {}
        }
    }
    all
}

/// The name in the zip of something cited from a folder.
pub fn join(folder: &str, target: &str) -> String {
    let mut parts: Vec<&str> = if target.starts_with('/') { Vec::new() } else { folder.split('/').collect() };
    for p in target.split('/') {
        match p {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            p => parts.push(p),
        }
    }
    parts.retain(|p| !p.is_empty());
    parts.join("/")
}

fn word(zip: &Zip, main: &str, out: &mut Out) -> Res<()> {
    let result = zip.open_name(main).and_then(|from| story(from, out));
    if matches!(result, Err(Stop::Enough | Stop::Protected)) {
        return result;
    }
    // Notes and comments after the text that cites them. Headers only once.
    let folder = main.rsplit_once('/').map_or("", |f| f.0);
    for part in ["footnotes", "endnotes", "comments", "header", "footer", "diagrams/data", "charts/chart"] {
        for name in zip.parts(&format!("{folder}/{part}")) {
            // `comments` also finds its extensions, which have no text.
            if part == "comments" && !name.ends_with("comments.xml") {
                continue;
            }
            out.gap();
            optional(zip.open_name(name).and_then(|from| story(from, out)))?;
        }
    }
    result
}

/// Paragraphs, tables and breaks of Word. The ones of drawings have the same names.
fn story(from: Box<dyn Read + '_>, out: &mut Out) -> Res<()> {
    let mut xml = Markup::xml(from);
    let (mut inside, mut run) = (false, 0u32);
    loop {
        match xml.next()? {
            Event::Start => {
                inside = false;
                match xml.name() {
                    "t" => inside = true,
                    "r" => run += 1,
                    "tab" if run > 0 => out.tab(),
                    "ptab" => out.tab(),
                    "br" | "cr" => out.line(),
                    "noBreakHyphen" => out.text("-")?,
                    "tc" => out.open_cell(),
                    // What was moved is also where it is now, and the fallback repeats the choice before it.
                    "moveFrom" | "Fallback" | "sectPr" | "pPrChange" | "rPrChange" => xml.skip_element()?,
                    _ => {}
                }
            }
            Event::End => {
                inside = false;
                match xml.name() {
                    "p" | "tr" => out.line(),
                    "r" => run = run.saturating_sub(1),
                    "tc" => out.close_cell(),
                    "tbl" => out.gap(),
                    _ => {}
                }
            }
            Event::Text if inside => out.text(xml.text())?,
            Event::Text => {}
            Event::Over => return Ok(()),
        }
    }
}

fn slides(zip: &Zip, main: &str, out: &mut Out) -> Res<()> {
    let folder = main.rsplit_once('/').map_or("", |f| f.0);
    let links_of_main = links(zip, main);
    let mut names: Vec<String> = Vec::new();
    if let Ok(from) = zip.open_name(main) {
        let mut xml = Markup::xml(from);
        while let Ok(event) = xml.next() {
            match event {
                Event::Start if xml.name() == "sldId" => {
                    let link = xml.prefixed("id").and_then(|id| links_of_main.get(&id));
                    names.extend(link.map(|l| l.target.clone()).filter(|_| names.len() < MAX_LINKS));
                }
                Event::Over => break,
                _ => {}
            }
        }
    }
    if names.is_empty() {
        names = zip.parts(&format!("{folder}/slides/slide")).into_iter().map(String::from).collect();
    }
    let mut worst = if names.is_empty() { Err(Stop::Broken) } else { Ok(()) };
    for name in names {
        out.gap();
        let result = zip.open_name(&name).and_then(|from| slide(from, out));
        match result {
            Err(Stop::Enough | Stop::Protected) => return result,
            Err(_) => worst = result,
            Ok(()) => {}
        }
        let mut more: Vec<Link> = links(zip, &name).into_values().collect();
        more.sort_by(|a, b| a.target.cmp(&b.target));
        for link in more {
            if matches!(link.kind.as_str(), "diagramData" | "chart" | "notesSlide" | "comments") {
                out.gap();
                let from = zip.open_name(&link.target);
                optional(from.and_then(|from| match link.kind.as_str() {
                    "comments" => texts(from, "text", &["text"], out),
                    _ => slide(from, out),
                }))?;
            }
        }
    }
    worst
}

/// The same as in Word, but the number of the slide is not text.
fn slide(from: Box<dyn Read + '_>, out: &mut Out) -> Res<()> {
    let mut xml = Markup::xml(from);
    let mut inside = false;
    loop {
        match xml.next()? {
            Event::Start => {
                inside = false;
                match xml.name() {
                    "t" => inside = true,
                    "br" => out.line(),
                    "tc" => out.open_cell(),
                    "fld" if xml.attribute("type").is_some_and(|t| t == "slidenum") => xml.skip_element()?,
                    "Fallback" => xml.skip_element()?,
                    _ => {}
                }
            }
            Event::End => {
                inside = false;
                match xml.name() {
                    "p" | "tr" => out.line(),
                    "tc" => out.close_cell(),
                    "sp" | "tbl" => out.gap(),
                    _ => {}
                }
            }
            Event::Text if inside => out.text(xml.text())?,
            Event::Text => {}
            Event::Over => return Ok(()),
        }
    }
}
