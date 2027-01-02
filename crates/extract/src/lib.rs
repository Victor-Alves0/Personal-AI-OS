//! The type of a file and the text inside it.
//!
//! What is read here comes from strangers. So nothing in a file is trusted: it
//! is read by ranges, every table and depth has a ceiling, and the work done is
//! counted, so that a small file cannot ask for hours or for all the memory.
//! No disk, network or clock either: the caller provides the bytes.
#![forbid(unsafe_code)]

mod biff;
mod encoding;
mod epub;
mod inflate;
mod input;
mod kind;
mod mail;
mod markup;
mod number;
mod odf;
mod office;
mod ole;
mod out;
mod pdf;
mod plain;
mod ppt;
mod rtf;
mod sheet;
mod word;
mod zip;

use input::{Input, Stop};
use out::Out;
use std::io::{self, Read, Seek};

pub use kind::kind;

/// Where a file is read from. Only the ranges that are needed are asked for.
pub trait Source: Read + Seek {}
impl<T: Read + Seek + ?Sized> Source for T {}

/// How many bytes of the start of a file are enough for [`kind`].
pub const HEAD: usize = 4096;

/// Why a file gave no text. Never says what is inside the file.
#[derive(Debug)]
pub enum Trouble {
    /// There is no text in it, as in an image or a scan, or it is of a kind that is not read.
    NoText,
    /// It opens only with a password.
    Protected,
    /// It is damaged, or is not what it says it is.
    Broken,
    /// The source could not be read.
    Io(io::Error),
}

impl std::fmt::Display for Trouble {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Trouble::NoText => f.write_str("the file has no text that can be read"),
            Trouble::Protected => f.write_str("the file needs a password"),
            Trouble::Broken => f.write_str("the file is damaged"),
            Trouble::Io(e) => write!(f, "the file could not be read: {e}"),
        }
    }
}

impl std::error::Error for Trouble {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        if let Trouble::Io(e) = self { Some(e) } else { None }
    }
}

/// Sends the text of a file to `out`, in pieces, up to `limit` bytes of UTF-8.
///
/// `kind` is what [`kind()`] said, and `name` helps when the contents do not
/// tell. A damaged file gives the text that can still be read, and is `Broken`
/// only when there is none. After an `Io` error, what was already sent is right
/// but not complete.
pub fn text(
    from: &mut dyn Source,
    kind: &str,
    name: &str,
    limit: usize,
    out: &mut dyn FnMut(&str),
) -> Result<(), Trouble> {
    if limit == 0 {
        return Ok(());
    }
    let input = Input::new(from).map_err(Trouble::Io)?;
    let mut out = Out::new(out, limit);
    let result = read(&input, kind, name, &mut out);
    out.finish();
    if let Some(e) = input.failure() {
        return Err(Trouble::Io(e));
    }
    match result {
        _ if out.any => Ok(()),
        Ok(()) | Err(Stop::Enough | Stop::NoText) => Err(Trouble::NoText),
        Err(Stop::Protected) => Err(Trouble::Protected),
        Err(Stop::Broken) => Err(Trouble::Broken),
    }
}

fn read(input: &Input, said: &str, name: &str, out: &mut Out) -> Result<(), Stop> {
    let mut head = vec![0; HEAD];
    let n = input.read_full(0, &mut head)?;
    head.truncate(n);
    let said = said.split(';').next().unwrap_or("").trim().to_ascii_lowercase();
    // The contents decide: the type may come from a program that looked only at the name.
    let found = kind::signature(&head).unwrap_or("");
    match found {
        kind::ZIP => return read_zip(input, &said, out),
        kind::OLE => return read_ole(input, out),
        "application/pdf" => return pdf::text(input, out),
        "application/rtf" => return rtf::text(input, out),
        _ => {}
    }
    let all = || -> Box<dyn Read + '_> { Box::new(input.range(0, input.size)) };
    match said.as_str() {
        "application/pdf" => pdf::text(input, out),
        "application/rtf" | "text/rtf" => rtf::text(input, out),
        "text/html" | "application/xhtml+xml" | "image/svg+xml" | "application/x-fictionbook+xml" => {
            markup::html(all(), None, out)
        }
        "message/rfc822" | "multipart/related" => mail::text(input, out),
        k if k.starts_with("application/vnd.oasis.opendocument.") && k.ends_with("-flat-xml") => odf::flat(all(), out),
        k if kind::is_text(k) => plain::text(all(), k, out),
        // Said to be a document of these, but what is there is something else.
        k if kind::is_document(k) => {
            if found.is_empty() {
                // A zip may have lost its start, or have something before it.
                zip::Zip::open(input).and_then(|z| office::any(&z, k, out)).map_err(|e| e.or_broken())
            } else {
                Err(Stop::NoText)
            }
        }
        _ if found.is_empty() && kind::is_text(kind::kind(&head, name)) => plain::text(all(), "text/plain", out),
        _ => Err(Stop::NoText),
    }
}

fn read_zip(input: &Input, said: &str, out: &mut Out) -> Result<(), Stop> {
    let zip = zip::Zip::open(input)?;
    office::any(&zip, said, out)
}

fn read_ole(input: &Input, out: &mut Out) -> Result<(), Stop> {
    let ole = ole::Ole::open(input)?;
    if ole.find("EncryptedPackage").is_some() {
        return Err(Stop::Protected);
    }
    if let Some(main) = ole.find("WordDocument") {
        return word::text(&ole, main, out);
    }
    if let Some(book) = ole.find("Workbook").or_else(|| ole.find("Book")) {
        return biff::text(&ole, book, out);
    }
    if let Some(show) = ole.find("PowerPoint Document") {
        return ppt::text(&ole, show, out);
    }
    Err(if ole.damaged.get() { Stop::Broken } else { Stop::NoText })
}
