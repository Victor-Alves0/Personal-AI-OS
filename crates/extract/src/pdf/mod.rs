//! PDF: the text of each page, in the order of reading as well as it can be known.

mod cmap;
mod crypt;
mod file;
mod filter;
mod font;
mod fontfile;
mod glyphs;
mod layout;
mod object;
mod page;

use crate::input::{Input, Res, Stop};
use crate::out::Out;
use file::File;
use object::{Dict, Value};
use std::collections::HashSet;
use std::rc::Rc;

/// Pages waiting to be read, which a file with cycles would make grow for ever.
const MAX_WAITING: usize = 4_000_000;

pub fn text(input: &Input, out: &mut Out) -> Res<()> {
    let file = File::open(input)?;
    let mut pages = page::Pages::new(&file);
    let mut count = walk(&file, &mut pages, out)?;
    if count == 0 && !input.over() {
        // The list of pages is lost, but they may be there.
        file.search();
        count = walk(&file, &mut pages, out)?;
        if count == 0 {
            for id in file.ids() {
                if input.over() {
                    break;
                }
                let v = file.get(id);
                if let Some(d) = v.dict().filter(|d| d.get("Type").name() == "Page") {
                    pages.page(d, &file.at(d, "Resources"), out)?;
                    count += 1;
                }
            }
        }
    }
    pages.finish(out)?;
    if count == 0 || (input.over() && out.left() > 0) { Err(Stop::Broken) } else { Ok(()) }
}

/// Goes by the tree of pages, in order. Gives how many there are.
fn walk(file: &File, pages: &mut page::Pages, out: &mut Out) -> Res<u64> {
    let root = file.follow(&file.root.borrow().clone());
    let Some(first) = root.dict().map(|d| d.get("Pages").clone()) else { return Ok(0) };
    let mut seen: HashSet<u32> = HashSet::new();
    let mut count = 0;
    // What is next goes at the end. The resources may be said once for many pages.
    let mut next: Vec<(Value, Value)> = vec![(first, Value::Null)];
    while let Some((v, resources)) = next.pop() {
        if let Value::Ref(id) = v {
            if !seen.insert(id) {
                continue;
            }
        }
        if file.input.over() {
            break;
        }
        let v = file.follow(&v);
        let Some(d) = v.dict() else { continue };
        let resources = match file.at(d, "Resources") {
            Value::Null => resources,
            r => r,
        };
        let kids = file.at(d, "Kids");
        if let Value::List(kids) = &kids {
            if next.len() + kids.len() < MAX_WAITING {
                next.extend(kids.iter().rev().map(|k| (k.clone(), resources.clone())));
            }
        } else if is_page(d) {
            pages.page(d, &resources, out)?;
            count += 1;
        }
    }
    Ok(count)
}

fn is_page(d: &Rc<Dict>) -> bool {
    d.get("Type").name() == "Page" || !matches!(d.get("Contents"), Value::Null)
}
