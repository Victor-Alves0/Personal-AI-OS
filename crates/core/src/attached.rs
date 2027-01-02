//! Files attached to a note. The note says what they are, and what is in them
//! stays in an object of the vault, outside the record.

use crate::json::{Json, object};
use crate::{Result, base64, invalid};
use std::collections::{HashMap, HashSet};

/// So that a note fits in one record, with the longest names there may be.
pub const MAX_FILES: usize = 10_000;
/// What the systems take, in bytes.
pub const MAX_NAME: usize = 255;
/// More than any kind of file that is registered.
const MAX_KIND: usize = 255;

#[derive(Clone, Debug, PartialEq)]
pub struct Attached {
    pub name: String,
    /// Its MIME type, such as `application/pdf`.
    pub kind: String,
    pub size: u64,
    /// Where its content is: `<device>-<id>`, in 16 and 32 hexadecimal digits.
    pub object: String,
    /// Of its content.
    pub digest: [u8; 32],
}

impl Attached {
    /// The device that wrote the object, and the only one that may erase it.
    pub fn device(&self) -> Option<u64> {
        device(&self.object)
    }

    /// Whether the content is the same, wherever it is.
    pub fn same_content(&self, other: &Attached) -> bool {
        self.size == other.size && self.digest == other.digest
    }

    fn json(&self) -> Json {
        object([
            ("name", self.name.as_str().into()),
            ("type", self.kind.as_str().into()),
            ("size", self.size.into()),
            ("object", self.object.as_str().into()),
            ("digest", base64::encode(&self.digest).into()),
        ])
    }

    /// An unknown field is refused, as in the whole record.
    fn from(j: &Json) -> Option<Attached> {
        let text = |k| j.get(k).and_then(Json::str).map(String::from);
        let f = Attached {
            name: text("name")?,
            kind: text("type")?,
            size: j.get("size").and_then(Json::int)?,
            object: text("object")?,
            digest: base64::decode(j.get("digest")?.str()?)?.try_into().ok()?,
        };
        (j.obj()?.len() == 5 && f.check().is_ok()).then_some(f)
    }

    /// The name must be safe to save in any folder, whoever wrote it.
    fn check(&self) -> Result<()> {
        let n = &self.name;
        if n.trim().is_empty() || n.len() > MAX_NAME {
            return invalid(format!("the name of a file takes from 1 to {MAX_NAME} bytes"));
        }
        if n.contains(['/', '\\']) || n.chars().any(char::is_control) || n == "." || n == ".." {
            return invalid("the name of a file takes no / nor \\, no control characters, and is not . nor ..");
        }
        if self.kind.len() > MAX_KIND || !self.kind.contains('/') || self.kind.chars().any(char::is_control) {
            return invalid("bad type of file, use one such as application/pdf");
        }
        // Greater numbers are not exact in JSON.
        if self.size > 1 << 53 || self.device().is_none() {
            return invalid("bad object of a file");
        }
        Ok(())
    }
}

/// The device of `<device>-<id>`. Each object has only one way of writing it.
pub fn device(object: &str) -> Option<u64> {
    let (d, id) = object.split_once('-')?;
    let hex = |s: &str| s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
    (d.len() == 16 && id.len() == 32 && hex(d) && hex(id)).then(|| u64::from_str_radix(d, 16).ok())?
}

/// Checks the files of a note and gives each one its own name.
pub(crate) fn settle(files: &mut [Attached]) -> Result<()> {
    if files.len() > MAX_FILES {
        return invalid(format!("more than {MAX_FILES} files in a note"));
    }
    files.iter().try_for_each(Attached::check)?;
    // Some systems do not tell upper from lower case.
    let all: HashSet<String> = files.iter().map(|f| f.name.to_lowercase()).collect();
    if all.len() == files.len() {
        return Ok(());
    }
    let mut taken: HashSet<String> = HashSet::with_capacity(files.len());
    let mut next: HashMap<String, usize> = HashMap::new();
    for f in files {
        let lower = f.name.to_lowercase();
        if taken.insert(lower.clone()) {
            continue;
        }
        let n = next.entry(lower).or_insert(2);
        loop {
            let name = numbered(&f.name, *n);
            *n += 1;
            let lower = name.to_lowercase();
            // Neither one given before nor that of a file still to come.
            if !all.contains(&lower) && taken.insert(lower) {
                f.name = name;
                break;
            }
        }
    }
    Ok(())
}

/// `a.pdf` is `a (2).pdf`, cut if it gets too long.
fn numbered(name: &str, n: usize) -> String {
    let dot = name.rfind('.').filter(|i| *i > 0 && name.len() - i <= 16).unwrap_or(name.len());
    let (stem, end) = (&name[..dot], format!(" ({n}){}", &name[dot..]));
    format!("{}{end}", crate::text::cut(stem, MAX_NAME - end.len()).trim_end())
}

/// The files of several notes, each one once. The same content with another
/// name is another file.
pub fn join<'a>(notes: impl IntoIterator<Item = &'a [Attached]>) -> Vec<Attached> {
    let mut seen = HashSet::new();
    let all = notes.into_iter().flatten();
    all.filter(|f| seen.insert((&f.name, f.size, f.digest))).cloned().collect()
}

/// Whether two lists have the same files, for who reads them.
pub(crate) fn same(a: &[Attached], b: &[Attached]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.name == b.name && a.same_content(b))
}

pub(crate) fn to_json(files: &[Attached]) -> Json {
    Json::Arr(files.iter().map(Attached::json).collect())
}

pub(crate) fn from_json(j: &Json) -> Option<Vec<Attached>> {
    j.arr()?.iter().map(Attached::from).collect()
}

/// Every object that a record cites, with its size. Cheap for the others, and
/// it also reads records of a kind that this version does not know: what they
/// cite must not be erased.
pub fn cites(record: &[u8]) -> Vec<(String, u64)> {
    // Inside a text the quotes have a \ before, so this is always a field.
    let Some(text) = std::str::from_utf8(record).ok().filter(|t| t.contains("\"object\"")) else { return Vec::new() };
    let Ok(j) = Json::parse(text) else { return Vec::new() };
    let files = j.get("files").and_then(Json::arr).unwrap_or(&[]);
    let one = |f: &Json| {
        let name = f.get("object").and_then(Json::str).filter(|o| device(o).is_some())?;
        Some((name.to_string(), f.get("size").and_then(Json::int)?))
    };
    files.iter().filter_map(one).collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A file whose content is told by `n`.
    pub(crate) fn file(name: &str, n: u8) -> Attached {
        let object = format!("{:016x}-{}", 1, format!("{n:02x}").repeat(16));
        Attached { name: name.into(), kind: "text/plain".into(), size: n.into(), object, digest: [n; 32] }
    }

    #[test]
    fn names_that_any_folder_takes() {
        let bad = ["", " ", ".", "..", "a/b", "a\\b", "a\nb", "a\0", "\u{85}", &"é".repeat(128)];
        for name in bad {
            assert!(settle(&mut [file(name, 1)]).is_err(), "{name:?}");
        }
        for name in ["договор.pdf", "契約書", "ملف العقد.docx", ".env", "สัญญา.xlsx", "a", "...", &"é".repeat(127)]
        {
            assert!(settle(&mut [file(name, 1)]).is_ok(), "{name}");
        }
        let with = |f: fn(&mut Attached)| {
            let mut one = file("a", 1);
            f(&mut one);
            settle(&mut [one])
        };
        assert!(with(|f| f.object = f.object.to_uppercase().replace("01", "0A")).is_err());
        assert!(with(|f| f.object.push('0')).is_err());
        assert!(with(|f| f.object = "../../etc".into()).is_err());
        assert!(with(|f| f.kind = "pdf".into()).is_err());
        assert!(with(|f| f.size = u64::MAX).is_err());
        assert!(with(|f| f.size = 1 << 53).is_ok());
    }

    #[test]
    fn each_file_gets_its_own_name() {
        let names = |given: &[&str]| -> Vec<String> {
            let mut all: Vec<_> = given.iter().map(|n| file(n, 1)).collect();
            settle(&mut all).unwrap();
            all.into_iter().map(|f| f.name).collect()
        };
        assert_eq!(names(&["a.pdf", "A.pdf", "a (2).pdf", "a.pdf"]), ["a.pdf", "A (3).pdf", "a (2).pdf", "a (4).pdf"]);
        assert_eq!(names(&["猫", "猫", ".env", ".env"]), ["猫", "猫 (2)", ".env", ".env (2)"]);
        let long = format!("{}.pdf", "ж".repeat(125));
        let two = names(&[&long, &long]);
        assert!(two[1].len() <= MAX_NAME && two[1].ends_with(" (2).pdf"), "{}", two[1]);
        // As many as there may be, all with the same name.
        let many = names(&vec!["image.png"; MAX_FILES]);
        assert_eq!(many.iter().collect::<HashSet<_>>().len(), MAX_FILES);
        assert_eq!(many[MAX_FILES - 1], "image (10000).png");
        assert!(settle(&mut vec![file("a", 1); MAX_FILES + 1]).is_err());
    }

    #[test]
    fn what_a_record_cites() {
        let files = to_json(&[file("a", 1), file("b", 2)]);
        let both = vec![(file("", 1).object, 1), (file("", 2).object, 2)];
        assert_eq!(cites(format!(r#"{{"put":"x","text":"a","files":{files}}}"#).as_bytes()), both);
        // Also in a record that only a newer version understands.
        assert_eq!(cites(format!(r#"{{"new":1,"files":{files}}}"#).as_bytes()), both);
        for other in [
            r#"{"text":"\"files\":[{\"object\":\"x\"}]"}"#,
            r#"{"skill":"x","files":[{"path":"object","text":"object"}]}"#,
            r#"{"data":{"object":"a"}}"#,
            r#"{"files":[{"object":"a","size":1}]}"#,
            r#"{"object""#,
            "",
        ] {
            assert!(cites(other.as_bytes()).is_empty(), "{other}");
        }
        assert!(cites(&[0xff, b'"']).is_empty());
    }
}
