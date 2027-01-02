//! Books in EPUB: pages of HTML in the order of reading.

use crate::input::{Res, Stop};
use crate::markup::{self, Event, Markup};
use crate::office::join;
use crate::out::Out;
use crate::zip::{Zip, percent};
use std::collections::HashMap;

const MAX_ITEMS: usize = 200_000;

pub fn text(zip: &Zip, out: &mut Out) -> Res<()> {
    let mut package = String::new();
    if let Ok(from) = zip.open_name("META-INF/container.xml") {
        let mut xml = Markup::xml(from);
        while let Ok(event) = xml.next() {
            match event {
                Event::Start if xml.name() == "rootfile" => {
                    package = xml.attribute("full-path").unwrap_or_default();
                    break;
                }
                Event::Over => break,
                _ => {}
            }
        }
    }
    let locked = locked(zip);
    let (mut items, mut order): (HashMap<String, String>, Vec<String>) = (HashMap::new(), Vec::new());
    let folder = package.rsplit_once('/').map_or("", |f| f.0);
    let mut pages: Vec<String> = Vec::new();
    if let Ok(from) = zip.open_name(&package) {
        let mut xml = Markup::xml(from);
        let mut inside = false;
        while let Ok(event) = xml.next() {
            match event {
                Event::Start => match xml.name() {
                    "title" | "creator" | "subject" | "description" | "publisher" => inside = true,
                    "item" if items.len() < MAX_ITEMS => {
                        let kind = xml.attribute("media-type").unwrap_or_default();
                        if let (Some(id), Some(href)) = (xml.attribute("id"), xml.attribute("href")) {
                            if kind.contains("html") || kind.contains("dtbook") || kind.is_empty() {
                                items.insert(id, join(folder, &percent(&href)));
                            }
                        }
                    }
                    "itemref" if order.len() < MAX_ITEMS => order.extend(xml.attribute("idref")),
                    _ => {}
                },
                Event::End => {
                    inside = false;
                    out.line()
                }
                Event::Text if inside => out.words(xml.text())?,
                Event::Text => {}
                Event::Over => break,
            }
        }
        pages.extend(order.iter().filter_map(|id| items.remove(id)));
    }
    if pages.is_empty() {
        let page = |n: &&str| [".xhtml", ".html", ".htm"].iter().any(|e| n.to_ascii_lowercase().ends_with(e));
        let mut found: Vec<&str> = zip.entries.iter().map(|e| e.name.as_str()).filter(page).collect();
        found.sort_unstable();
        pages = found.into_iter().map(String::from).collect();
    }
    let mut worst = if pages.is_empty() { Err(Stop::Broken) } else { Ok(()) };
    for page in pages {
        if locked.iter().any(|l| l.eq_ignore_ascii_case(&page)) {
            worst = Err(Stop::Protected);
            continue;
        }
        out.gap();
        let result = zip.open_name(&page).and_then(|from| markup::html(from, None, out));
        match result {
            Err(Stop::Enough) => return result,
            Err(_) => worst = worst.and(result),
            Ok(()) => {}
        }
    }
    worst
}

/// The files that only the shop's own reader opens. Fonts are often among them, which is harmless.
fn locked(zip: &Zip) -> Vec<String> {
    let mut all = Vec::new();
    let Ok(from) = zip.open_name("META-INF/encryption.xml") else { return all };
    let mut xml = Markup::xml(from);
    while let Ok(event) = xml.next() {
        match event {
            Event::Start if xml.name() == "CipherReference" && all.len() < MAX_ITEMS => {
                all.extend(xml.attribute("URI").map(|u| percent(&u)))
            }
            Event::Over => break,
            _ => {}
        }
    }
    all
}
