//! The type of a file, by what it has and then by its name.

use crate::encoding;
use crate::input::{find, u32le};

pub const ZIP: &str = "application/zip";
pub const OLE: &str = "application/x-ole-storage";
const UNKNOWN: &str = "application/octet-stream";

/// The MIME type of a file, from its first bytes ([`crate::HEAD`] are enough) and its name.
pub fn kind(head: &[u8], name: &str) -> &'static str {
    let by_name = by_name(name);
    if let Some(found) = signature(head) {
        // These hold other formats, and the name says which.
        return match found {
            ZIP => in_zip(head).or(by_name.filter(|k| is_zip(k))).unwrap_or(ZIP),
            OLE => by_name.filter(|k| is_ole(k)).or_else(|| in_ole(head)).unwrap_or(OLE),
            "application/gzip" | "application/ogg" | "video/mp4" | "video/x-matroska" | "video/x-ms-asf"
            | "image/tiff" => by_name.filter(|k| is_like(found, k)).unwrap_or(found),
            _ => found,
        };
    }
    if head.is_empty() {
        return by_name.unwrap_or(UNKNOWN);
    }
    if !is_written(head) {
        // The name of a text file does not make text of what is not.
        return by_name.filter(|k| !is_text(k) && !is_marked(k)).unwrap_or(UNKNOWN);
    }
    match by_name {
        Some(k) if is_text(k) && k != "text/plain" => k,
        by_name => in_text(head).or(by_name.filter(|k| *k == "text/plain")).unwrap_or("text/plain"),
    }
}

/// What the first bytes say with no doubt.
pub fn signature(head: &[u8]) -> Option<&'static str> {
    let at = |i: usize, what: &[u8]| head.get(i..).is_some_and(|h| h.starts_with(what));
    for (what, kind) in SIGNATURES {
        if at(0, what) {
            return Some(kind);
        }
    }
    let form = head.get(8..12).unwrap_or(b"");
    if at(0, b"RIFF") {
        match form {
            b"WEBP" => return Some("image/webp"),
            b"WAVE" => return Some("audio/wav"),
            b"AVI " => return Some("video/x-msvideo"),
            _ => {}
        }
    }
    if at(0, b"FORM") && matches!(form, b"AIFF" | b"AIFC") {
        return Some("audio/aiff");
    }
    if at(4, b"ftyp") {
        return Some(match form {
            b"avif" | b"avis" => "image/avif",
            b"heic" | b"heix" | b"heim" | b"heis" | b"hevc" | b"hevx" => "image/heic",
            b"mif1" | b"msf1" => {
                if find(&head[..head.len().min(64)], b"avif").is_some() {
                    "image/avif"
                } else {
                    "image/heic"
                }
            }
            b"qt  " => "video/quicktime",
            b"M4A " | b"M4B " | b"M4P " => "audio/mp4",
            [b'3', b'g', ..] => "video/3gpp",
            b"crx " => "image/x-canon-cr3",
            _ => "video/mp4",
        });
    }
    if at(4, b"moov") || at(4, b"mdat") || at(4, b"wide") {
        return Some("video/quicktime");
    }
    // Programs write things before the header, and readers accept it.
    if find(&head[..head.len().min(1024)], b"%PDF-").is_some() {
        return Some("application/pdf");
    }
    if at(257, b"ustar") {
        return Some("application/x-tar");
    }
    if at(0, b"BM") && at(6, &[0; 4]) && u32le(head, 14).is_some_and(|n| (12..=124).contains(&n)) {
        return Some("image/bmp");
    }
    if at(0, b"MZ") && !is_written(head) {
        return Some("application/vnd.microsoft.portable-executable");
    }
    if let [0xff, b, c, ..] = head {
        let layer = b >> 1 & 3;
        if b & 0xf6 == 0xf0 {
            return Some("audio/aac");
        }
        if b & 0xe0 == 0xe0 && layer != 0 && b >> 3 & 3 != 1 && c >> 4 != 15 && c >> 2 & 3 != 3 && *b != 0xfe {
            return Some("audio/mpeg");
        }
    }
    None
}

const SIGNATURES: &[(&[u8], &str)] = &[
    (b"\x89PNG\r\n\x1a\n", "image/png"),
    (b"\xff\xd8\xff", "image/jpeg"),
    (b"GIF87a", "image/gif"),
    (b"GIF89a", "image/gif"),
    (b"II*\0", "image/tiff"),
    (b"MM\0*", "image/tiff"),
    (b"\0\0\x01\0", "image/vnd.microsoft.icon"),
    (b"8BPS", "image/vnd.adobe.photoshop"),
    (b"\0\0\0\x0cJXL \r\n\x87\n", "image/jxl"),
    (b"\xff\x0a", "image/jxl"),
    (b"\0\0\0\x0cjP  \r\n\x87\n", "image/jp2"),
    (b"PK\x03\x04", ZIP),
    (b"PK\x05\x06", ZIP),
    (b"PK\x07\x08PK\x03\x04", ZIP),
    (b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1", OLE),
    (b"{\\rtf", "application/rtf"),
    (b"\x1f\x8b", "application/gzip"),
    (b"BZh", "application/x-bzip2"),
    (b"\xfd7zXZ\0", "application/x-xz"),
    (b"7z\xbc\xaf\x27\x1c", "application/x-7z-compressed"),
    (b"Rar!\x1a\x07", "application/vnd.rar"),
    (b"\x28\xb5\x2f\xfd", "application/zstd"),
    (b"\x04\x22\x4d\x18", "application/x-lz4"),
    (b"OggS", "application/ogg"),
    (b"fLaC", "audio/flac"),
    (b"ID3", "audio/mpeg"),
    (b"MThd", "audio/midi"),
    (b"#!AMR", "audio/amr"),
    (b"\x1a\x45\xdf\xa3", "video/x-matroska"),
    (b"\0\0\x01\xba", "video/mpeg"),
    (b"\0\0\x01\xb3", "video/mpeg"),
    (b"FLV\x01", "video/x-flv"),
    (b"\x30\x26\xb2\x75\x8e\x66\xcf\x11", "video/x-ms-asf"),
    (b"%!PS", "application/postscript"),
    (b"SQLite format 3\0", "application/vnd.sqlite3"),
    (b"\x7fELF", "application/x-executable"),
    (b"\0asm", "application/wasm"),
    (b"\xca\xfe\xba\xbe", "application/java-vm"),
    (b"\xcf\xfa\xed\xfe", "application/x-mach-binary"),
    (b"wOFF", "font/woff"),
    (b"wOF2", "font/woff2"),
    (b"OTTO\0", "font/otf"),
    (b"\0\x01\0\0\0", "font/ttf"),
    (b"ttcf", "font/collection"),
];

/// A name of a file, for what the contents say only in general.
fn is_like(found: &str, k: &str) -> bool {
    match found {
        "application/gzip" => k == "application/gzip",
        "application/ogg" => matches!(k, "audio/ogg" | "video/ogg" | "audio/opus"),
        "video/mp4" => matches!(k, "audio/mp4" | "video/quicktime" | "video/3gpp"),
        "video/x-matroska" => matches!(k, "video/webm" | "audio/webm"),
        "video/x-ms-asf" => matches!(k, "video/x-ms-wmv" | "audio/x-ms-wma"),
        _ => k.starts_with("image/x-"),
    }
}

const WORD: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.document";
const EXCEL: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet";
const POWER: &str = "application/vnd.openxmlformats-officedocument.presentationml.presentation";

fn is_zip(k: &str) -> bool {
    k.starts_with("application/vnd.openxmlformats-")
        || (k.starts_with("application/vnd.oasis.opendocument.") && !k.ends_with("-flat-xml"))
        || k.ends_with(".macroenabled.12")
        || matches!(
            k,
            "application/epub+zip"
                | "application/java-archive"
                | "application/vnd.android.package-archive"
                | "application/vnd.comicbook+zip"
        )
}

fn is_ole(k: &str) -> bool {
    matches!(
        k,
        "application/msword"
            | "application/vnd.ms-excel"
            | "application/vnd.ms-powerpoint"
            | "application/vnd.ms-outlook"
    )
}

/// The kinds of documents that are not text themselves.
pub fn is_document(k: &str) -> bool {
    (is_zip(k) && !k.ends_with("archive") && !k.contains("comicbook")) || is_ole(k) || k == ZIP
}

/// What a zip holds, by the names of its first files.
fn in_zip(head: &[u8]) -> Option<&'static str> {
    // OpenDocument and EPUB say their type in a first file without compression.
    if let Some(i) = find(&head[..head.len().min(200)], b"mimetype") {
        let size = u32le(head, 18).unwrap_or(0).min(200) as usize;
        let said = head.get(i + 8..).unwrap_or(b"");
        let said = &said[..said.len().min(if size == 0 { 100 } else { size })];
        let found = TYPES
            .iter()
            .map(|t| t.1)
            .filter(|k| (k.contains("opendocument") || k.contains("epub")) && said.starts_with(k.as_bytes()))
            .max_by_key(|k| k.len());
        if found.is_some() {
            return found;
        }
    }
    // A macro or template kind has the same parts as a common one.
    let parts: [(&[u8], &str); 4] =
        [(b"word/", WORD), (b"xl/", EXCEL), (b"ppt/", POWER), (b"META-INF/container.xml", "application/epub+zip")];
    let mut from = 0;
    while let Some(i) = head.get(from..).and_then(|h| find(h, b"PK\x03\x04")) {
        let name = head.get(from + i + 30..).unwrap_or(b"");
        if let Some((_, k)) = parts.iter().find(|(p, _)| name.starts_with(p)) {
            return Some(k);
        }
        from += i + 4;
    }
    None
}

fn in_ole(head: &[u8]) -> Option<&'static str> {
    let has = |s: &str| {
        let wide: Vec<u8> = s.bytes().flat_map(|b| [b, 0]).collect();
        find(head, &wide).is_some()
    };
    if has("WordDocument") {
        Some("application/msword")
    } else if has("Workbook") {
        Some("application/vnd.ms-excel")
    } else if has("PowerPoint Document") {
        Some("application/vnd.ms-powerpoint")
    } else {
        None
    }
}

/// Letters, and not the bytes of a program or a picture.
fn is_written(head: &[u8]) -> bool {
    if encoding::mark(head).is_some() || encoding::utf16_without_mark(head).is_some() {
        return true;
    }
    let odd = |b: &u8| (*b < 0x20 && !matches!(*b, b'\t' | b'\n' | b'\r' | 0x0c | 0x1b | 0x08 | 0x1a)) || *b == 0x7f;
    if head.contains(&0) || head.iter().filter(|b| odd(b)).count() > 1 + head.len() / 200 {
        return false;
    }
    // Without control characters, but is it an encoding of letters?
    let high = head.iter().filter(|b| **b >= 0x80).count();
    let cut = |e: std::str::Utf8Error| e.error_len().is_none();
    high * 10 < head.len() * 3 || std::str::from_utf8(head).map_or_else(cut, |_| true) || {
        let text = encoding::decode(head, encoding::detect(head));
        text.chars().filter(|c| *c == '\u{fffd}').count() * 50 <= text.chars().count()
    }
}

/// What kind of text it is.
fn in_text(head: &[u8]) -> Option<&'static str> {
    let text = match encoding::mark(head) {
        Some((e, n)) => encoding::decode(&head[n..], e),
        None => match encoding::utf16_without_mark(head) {
            Some(e) => encoding::decode(head, e),
            None => String::from_utf8_lossy(head).into_owned(),
        },
    };
    let text = text.trim_start();
    let starts = |what: &str| text.get(..what.len()).is_some_and(|t| t.eq_ignore_ascii_case(what));
    let root = |name: &str| {
        text.find(&format!("<{name}"))
            .and_then(|i| text.as_bytes().get(i + 1 + name.len()))
            .is_some_and(|b| b.is_ascii_whitespace() || *b == b'>')
    };
    if starts("<!doctype html") || starts("<html") || starts("<head") || starts("<body") {
        return Some("text/html");
    }
    if starts("<svg") {
        return Some("image/svg+xml");
    }
    if starts("<?xml") || starts("<!doctype") || starts("<!--") {
        return Some(if root("svg") {
            "image/svg+xml"
        } else if root("html") {
            "text/html"
        } else if root("FictionBook") {
            "application/x-fictionbook+xml"
        } else if text.contains("opendocument.text") && root("office:document") {
            "application/vnd.oasis.opendocument.text-flat-xml"
        } else if text.contains("opendocument.spreadsheet") && root("office:document") {
            "application/vnd.oasis.opendocument.spreadsheet-flat-xml"
        } else if text.contains("opendocument.presentation") && root("office:document") {
            "application/vnd.oasis.opendocument.presentation-flat-xml"
        } else if starts("<?xml") {
            "application/xml"
        } else {
            return None;
        });
    }
    if starts("BEGIN:VCARD") {
        return Some("text/vcard");
    }
    if starts("BEGIN:VCALENDAR") {
        return Some("text/calendar");
    }
    if is_mail(text) {
        return Some("message/rfc822");
    }
    None
}

/// Starts with the headers of a mail, at least two of the known ones.
fn is_mail(text: &str) -> bool {
    let mut known = 0;
    for line in text.lines().take(40) {
        if line.is_empty() {
            break;
        }
        if line.starts_with([' ', '\t']) {
            continue;
        }
        let Some((name, _)) = line.split_once(':') else { return known > 2 };
        if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
            return false;
        }
        let name = name.to_ascii_lowercase();
        known += matches!(
            name.as_str(),
            "from"
                | "to"
                | "subject"
                | "date"
                | "received"
                | "return-path"
                | "message-id"
                | "mime-version"
                | "delivered-to"
                | "content-type"
        ) as usize
            // Nobody writes these by hand.
            + matches!(name.as_str(), "received" | "return-path" | "message-id" | "mime-version" | "delivered-to")
                as usize;
    }
    known > 2
}

/// Text that is read as it is.
pub fn is_text(k: &str) -> bool {
    (k.starts_with("text/") && k != "text/html" && k != "text/rtf")
        || matches!(
            k,
            "application/json"
                | "application/xml"
                | "application/yaml"
                | "application/toml"
                | "application/sql"
                | "application/javascript"
                | "application/x-ndjson"
                | "application/x-sh"
                | "application/x-subrip"
                | "application/geo+json"
                | "application/gpx+xml"
                | "application/vnd.google-earth.kml+xml"
                | "application/x-ipynb+json"
                | "application/mbox"
                | "application/x-tex"
        )
        || (k.starts_with("application/") && (k.ends_with("+json") || k.ends_with("+xml")) && !is_marked(k))
}

/// Text with marks that are taken out.
fn is_marked(k: &str) -> bool {
    matches!(
        k,
        "text/html"
            | "application/xhtml+xml"
            | "image/svg+xml"
            | "application/x-fictionbook+xml"
            | "application/rtf"
            | "message/rfc822"
            | "multipart/related"
    ) || k.ends_with("-flat-xml")
}

fn by_name(name: &str) -> Option<&'static str> {
    let (_, end) = name.rsplit_once('.')?;
    let end = end.trim().to_ascii_lowercase();
    TYPES.iter().find(|(ends, _)| ends.split(' ').any(|e| e == end)).map(|t| t.1)
}

/// Ends of names, and their types.
const TYPES: &[(&str, &str)] = &[
    ("txt text log ini cfg conf properties env nfo lst diff patch srt sub ass po pot", "text/plain"),
    (
        "rs go c h cc cpp cxx hpp java kt kts swift py rb pl pm php lua r jl scala hs ml ex exs erl clj dart cs vb fs",
        "text/plain",
    ),
    (
        "m mm asm s sh bash zsh fish bat cmd ps1 psm1 mk cmake gradle dockerfile tf proto graphql vue svelte ts tsx jsx",
        "text/plain",
    ),
    ("md markdown mdown mkd", "text/markdown"),
    ("csv", "text/csv"),
    ("tsv tab", "text/tab-separated-values"),
    ("json jsonl ndjson webmanifest map", "application/json"),
    ("geojson", "application/geo+json"),
    ("ipynb", "application/x-ipynb+json"),
    ("html htm shtml", "text/html"),
    ("xhtml xht", "application/xhtml+xml"),
    ("xml xsd xsl xslt rss atom plist opml", "application/xml"),
    ("gpx", "application/gpx+xml"),
    ("kml", "application/vnd.google-earth.kml+xml"),
    ("yaml yml", "application/yaml"),
    ("toml", "application/toml"),
    ("sql", "application/sql"),
    ("js mjs cjs", "text/javascript"),
    ("css", "text/css"),
    ("vtt", "text/vtt"),
    ("ics ifb", "text/calendar"),
    ("vcf vcard", "text/vcard"),
    ("tex latex bib sty", "application/x-tex"),
    ("rst adoc asciidoc org textile", "text/plain"),
    ("fb2", "application/x-fictionbook+xml"),
    ("rtf", "application/rtf"),
    ("eml", "message/rfc822"),
    ("mht mhtml", "multipart/related"),
    ("mbox", "application/mbox"),
    ("pdf", "application/pdf"),
    ("ps eps", "application/postscript"),
    ("doc dot", "application/msword"),
    ("xls xlt xla", "application/vnd.ms-excel"),
    ("ppt pps pot", "application/vnd.ms-powerpoint"),
    ("msg", "application/vnd.ms-outlook"),
    ("docx", WORD),
    ("dotx", "application/vnd.openxmlformats-officedocument.wordprocessingml.template"),
    ("docm", "application/vnd.ms-word.document.macroenabled.12"),
    ("dotm", "application/vnd.ms-word.template.macroenabled.12"),
    ("xlsx", EXCEL),
    ("xltx", "application/vnd.openxmlformats-officedocument.spreadsheetml.template"),
    ("xlsm", "application/vnd.ms-excel.sheet.macroenabled.12"),
    ("xltm", "application/vnd.ms-excel.template.macroenabled.12"),
    ("xlam", "application/vnd.ms-excel.addin.macroenabled.12"),
    ("xlsb", "application/vnd.ms-excel.sheet.binary.macroenabled.12"),
    ("pptx", POWER),
    ("potx", "application/vnd.openxmlformats-officedocument.presentationml.template"),
    ("ppsx", "application/vnd.openxmlformats-officedocument.presentationml.slideshow"),
    ("pptm", "application/vnd.ms-powerpoint.presentation.macroenabled.12"),
    ("potm", "application/vnd.ms-powerpoint.template.macroenabled.12"),
    ("ppsm", "application/vnd.ms-powerpoint.slideshow.macroenabled.12"),
    ("odt", "application/vnd.oasis.opendocument.text"),
    ("ott", "application/vnd.oasis.opendocument.text-template"),
    ("odm", "application/vnd.oasis.opendocument.text-master"),
    ("ods", "application/vnd.oasis.opendocument.spreadsheet"),
    ("ots", "application/vnd.oasis.opendocument.spreadsheet-template"),
    ("odp", "application/vnd.oasis.opendocument.presentation"),
    ("otp", "application/vnd.oasis.opendocument.presentation-template"),
    ("odg", "application/vnd.oasis.opendocument.graphics"),
    ("fodt", "application/vnd.oasis.opendocument.text-flat-xml"),
    ("fods", "application/vnd.oasis.opendocument.spreadsheet-flat-xml"),
    ("fodp", "application/vnd.oasis.opendocument.presentation-flat-xml"),
    ("epub", "application/epub+zip"),
    ("jar", "application/java-archive"),
    ("apk", "application/vnd.android.package-archive"),
    ("cbz", "application/vnd.comicbook+zip"),
    ("zip", ZIP),
    ("gz tgz", "application/gzip"),
    ("bz2", "application/x-bzip2"),
    ("xz", "application/x-xz"),
    ("7z", "application/x-7z-compressed"),
    ("rar", "application/vnd.rar"),
    ("zst", "application/zstd"),
    ("tar", "application/x-tar"),
    ("iso", "application/x-iso9660-image"),
    ("png apng", "image/png"),
    ("jpg jpeg jpe jfif", "image/jpeg"),
    ("gif", "image/gif"),
    ("webp", "image/webp"),
    ("avif", "image/avif"),
    ("heic heif", "image/heic"),
    ("bmp dib", "image/bmp"),
    ("ico", "image/vnd.microsoft.icon"),
    ("tif tiff", "image/tiff"),
    ("dng", "image/x-adobe-dng"),
    ("nef", "image/x-nikon-nef"),
    ("cr2", "image/x-canon-cr2"),
    ("arw", "image/x-sony-arw"),
    ("svg", "image/svg+xml"),
    ("psd", "image/vnd.adobe.photoshop"),
    ("jxl", "image/jxl"),
    ("jp2", "image/jp2"),
    ("mp3", "audio/mpeg"),
    ("wav", "audio/wav"),
    ("flac", "audio/flac"),
    ("ogg oga", "audio/ogg"),
    ("opus", "audio/opus"),
    ("aac", "audio/aac"),
    ("m4a m4b", "audio/mp4"),
    ("weba", "audio/webm"),
    ("wma", "audio/x-ms-wma"),
    ("aif aiff", "audio/aiff"),
    ("mid midi", "audio/midi"),
    ("amr", "audio/amr"),
    ("mp4 m4v", "video/mp4"),
    ("webm", "video/webm"),
    ("mkv", "video/x-matroska"),
    ("mov qt", "video/quicktime"),
    ("avi", "video/x-msvideo"),
    ("wmv", "video/x-ms-wmv"),
    ("mpg mpeg", "video/mpeg"),
    ("flv", "video/x-flv"),
    ("3gp 3g2", "video/3gpp"),
    ("ogv", "video/ogg"),
    ("ttf", "font/ttf"),
    ("otf", "font/otf"),
    ("woff", "font/woff"),
    ("woff2", "font/woff2"),
    ("exe dll msi", "application/vnd.microsoft.portable-executable"),
    ("wasm", "application/wasm"),
    ("sqlite sqlite3 db", "application/vnd.sqlite3"),
];
