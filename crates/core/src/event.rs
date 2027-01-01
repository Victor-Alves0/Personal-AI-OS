//! The facts written to the vault. Nothing is edited in place: every change is
//! a new event.

use crate::json::{Json, object};
use crate::{Result, invalid};

const ALPHABET: &[u8; 32] = b"0123456789abcdefghjkmnpqrstvwxyz";

/// 80 random bits. Shown by its shortest unique beginning, to save tokens.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Id(pub [u8; 10]);

impl Id {
    pub const LEN: usize = 16;

    pub fn text(&self) -> String {
        let n = self.0.iter().fold(0u128, |n, b| n << 8 | *b as u128);
        (0..Self::LEN).rev().map(|i| ALPHABET[(n >> (i * 5)) as usize & 31] as char).collect()
    }

    pub fn parse(s: &str) -> Option<Id> {
        let (low, _) = Self::range(s).filter(|_| s.len() == Self::LEN)?;
        Some(low)
    }

    /// The first and last identifiers that begin with `prefix`.
    pub fn range(prefix: &str) -> Option<(Id, Id)> {
        if prefix.is_empty() || prefix.len() > Self::LEN {
            return None;
        }
        let mut n = 0u128;
        for b in prefix.bytes() {
            let v = ALPHABET.iter().position(|a| *a == b.to_ascii_lowercase())?;
            n = n << 5 | v as u128;
        }
        let rest = (Self::LEN - prefix.len()) * 5;
        let id = |n: u128| Id(n.to_be_bytes()[6..].try_into().unwrap());
        Some((id(n << rest), id((n << rest) | ((1u128 << rest) - 1))))
    }

    /// How many characters this identifier shares with another.
    pub fn common(&self, other: &Id) -> usize {
        self.text().bytes().zip(other.text().bytes()).take_while(|(a, b)| a == b).count()
    }
}

/// Which device wrote it, and its position in that device's log.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct VersionId {
    pub device: u64,
    pub seq: u64,
}

impl VersionId {
    fn text(&self) -> String {
        format!("{:016x}-{}", self.device, self.seq)
    }
    fn parse(s: &str) -> Option<VersionId> {
        let (d, s) = s.split_once('-')?;
        Some(VersionId { device: u64::from_str_radix(d, 16).ok()?, seq: s.parse().ok()? })
    }
}

/// What the person or the AI wanted to keep.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Note {
    pub text: String,
    /// Keeps subjects or projects apart. Empty is the general space.
    pub space: String,
    pub tags: Vec<String>,
    /// Figures to filter and add up, such as `{"amount":12,"category":"food"}`.
    pub data: Vec<(String, Json)>,
    /// After this moment the note is no longer true and leaves the search.
    pub until: Option<u64>,
    /// Never handed to a client without that permission.
    pub private: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Body {
    /// Creates a memory, or replaces the versions in `replaces`.
    Put { id: Id, replaces: Vec<VersionId>, note: Note },
    Forget {
        id: Id,
        /// Also from the earlier versions kept in the copies.
        everywhere: bool,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    /// Greater than every event its author had seen. Orders devices without
    /// trusting their clocks.
    pub clock: u64,
    /// Seconds since 1970.
    pub at: u64,
    /// Who wrote it.
    pub by: String,
    pub body: Body,
}

impl Event {
    pub fn encode(&self) -> String {
        let mut f: Vec<(String, Json)> = Vec::new();
        let mut put = |k: &str, v: Json| f.push((k.into(), v));
        put("clock", self.clock.into());
        put("at", self.at.into());
        put("by", self.by.as_str().into());
        match &self.body {
            Body::Put { id, replaces, note } => {
                put("put", id.text().into());
                if !replaces.is_empty() {
                    put("replaces", Json::Arr(replaces.iter().map(|v| v.text().into()).collect()));
                }
                f.append(&mut note_fields(note));
            }
            Body::Forget { id, everywhere } => {
                put("forget", id.text().into());
                if *everywhere {
                    put("everywhere", true.into());
                }
            }
        }
        Json::Obj(f).to_string()
    }

    /// Unknown fields are refused: dropping them in silence would lose data
    /// written by a newer version.
    pub fn decode(s: &str) -> Result<Event> {
        let j = Json::parse(s).map_err(crate::Error::Invalid)?;
        let id = |k| j.get(k).and_then(Json::str).and_then(Id::parse);
        let mut known = vec!["clock", "at", "by"];
        let body = if let Some(id) = id("forget") {
            known.extend(["forget", "everywhere"]);
            Body::Forget { id, everywhere: j.get("everywhere").and_then(Json::bool).unwrap_or(false) }
        } else if let Some(id) = id("put") {
            known.extend(["put", "replaces"]);
            known.extend(NOTE_FIELDS);
            let replaces = match j.get("replaces") {
                None => Vec::new(),
                Some(v) => {
                    let list = v.arr().unwrap_or(&[]).iter().map(|v| v.str().and_then(VersionId::parse));
                    match list.collect::<Option<Vec<_>>>() {
                        Some(list) if !list.is_empty() => list,
                        _ => return invalid("bad list of replaced versions"),
                    }
                }
            };
            Body::Put { id, replaces, note: note_from(&j)? }
        } else {
            return invalid("unknown kind of event, written by a newer version?");
        };
        if let Some((k, _)) = j.obj().unwrap_or(&[]).iter().find(|(k, _)| !known.contains(&k.as_str())) {
            return invalid(format!("unknown field {k}, written by a newer version?"));
        }
        match (j.get("clock").and_then(Json::int), j.get("at").and_then(Json::int), j.get("by").and_then(Json::str)) {
            (Some(clock), Some(at), Some(by)) => Ok(Event { clock, at, by: by.into(), body }),
            _ => invalid("incomplete event"),
        }
    }
}

const NOTE_FIELDS: [&str; 6] = ["text", "space", "tags", "data", "until", "private"];

/// Empty fields are left out.
pub fn note_fields(n: &Note) -> Vec<(String, Json)> {
    let mut f: Vec<(String, Json)> = Vec::new();
    let mut put = |k: &str, v: Json| f.push((k.into(), v));
    put("text", n.text.as_str().into());
    if !n.space.is_empty() {
        put("space", n.space.as_str().into());
    }
    if !n.tags.is_empty() {
        put("tags", Json::Arr(n.tags.iter().map(|t| t.as_str().into()).collect()));
    }
    if !n.data.is_empty() {
        put("data", Json::Obj(n.data.clone()));
    }
    if let Some(u) = n.until {
        put("until", u.into());
    }
    if n.private {
        put("private", true.into());
    }
    f
}

pub fn note_from(j: &Json) -> Result<Note> {
    fn field<'a, T>(j: &'a Json, k: &str, get: impl Fn(&'a Json) -> Option<T>) -> Result<Option<T>> {
        match j.get(k) {
            None | Some(Json::Null) => Ok(None),
            Some(v) => get(v).map(Some).ok_or_else(|| crate::Error::Invalid(format!("bad {k}"))),
        }
    }
    let tags = |v: &Json| v.arr()?.iter().map(|t| t.str().map(String::from)).collect::<Option<Vec<_>>>();
    Ok(Note {
        text: field(j, "text", Json::str)?.unwrap_or("").into(),
        space: field(j, "space", Json::str)?.unwrap_or("").into(),
        tags: field(j, "tags", tags)?.unwrap_or_default(),
        data: field(j, "data", Json::obj)?.unwrap_or(&[]).to_vec(),
        until: field(j, "until", Json::int)?,
        private: field(j, "private", Json::bool)?.unwrap_or(false),
    })
}

/// A memory as plain JSON, for backups readable without this program.
pub fn export(id: &Id, at: u64, by: &str, note: &Note) -> Json {
    let Json::Obj(mut f) = object([("id", id.text().into()), ("at", at.into()), ("by", by.into())]) else {
        unreachable!()
    };
    f.append(&mut note_fields(note));
    Json::Obj(f)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids() {
        let id = Id([0xff, 1, 2, 3, 4, 5, 6, 7, 8, 9]);
        assert_eq!(Id::parse(&id.text()), Some(id));
        let (a, b) = Id::range(&id.text()[..5]).unwrap();
        assert!(a <= id && id <= b);
        for bad in ["", "u", "é", "00000000000000000"] {
            assert!(Id::range(bad).is_none());
        }
    }

    #[test]
    fn events_round_trip() {
        let id = Id([7; 10]);
        let note = Note {
            text: "a\n\"b\" 日本".into(),
            space: "work".into(),
            tags: vec!["x".into()],
            data: vec![("amount".into(), Json::Num(1.5))],
            until: Some(9),
            private: true,
        };
        let replaces = vec![VersionId { device: u64::MAX, seq: 3 }];
        for body in [
            Body::Put { id, replaces, note },
            Body::Put { id, replaces: vec![], note: Note { text: "x".into(), ..Note::default() } },
            Body::Forget { id, everywhere: false },
            Body::Forget { id, everywhere: true },
        ] {
            let e = Event { clock: 4, at: 5, by: "me".into(), body };
            assert_eq!(Event::decode(&e.encode()).unwrap(), e);
        }
        assert!(Event::decode(r#"{"clock":1,"at":1,"by":"x","forget":"7777777777777777","new":1}"#).is_err());
        assert!(Event::decode(r#"{"clock":1,"at":1,"by":"x","merge":"7777777777777777"}"#).is_err());
    }
}
