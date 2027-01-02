//! The facts written to the vault. Nothing is edited in place: every change is
//! a new event.

use crate::attached::{self, Attached};
use crate::json::{Json, object};
use crate::secret::Secret;
use crate::skill::{self, Skill, Use};
use crate::{Result, invalid};
use std::sync::Arc;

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

/// Where the content of a note came from, as its author says. These words are
/// fixed codes, the same in every language.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Origin {
    /// The person said it.
    Person,
    /// Seen in files, or in the output of commands.
    Observed,
    /// Concluded by the AI.
    Inferred,
    /// A page, or other content from outside.
    Web,
    /// Brought from a file that does not say who wrote it.
    Imported,
}

impl Origin {
    const ALL: [(&str, Origin); 5] = [
        ("person", Origin::Person),
        ("observed", Origin::Observed),
        ("inferred", Origin::Inferred),
        ("web", Origin::Web),
        ("imported", Origin::Imported),
    ];

    pub fn parse(s: &str) -> Option<Origin> {
        Self::ALL.iter().find(|(name, _)| *name == s).map(|(_, o)| *o)
    }
    pub fn text(self) -> &'static str {
        Self::ALL.iter().find(|(_, o)| *o == self).expect("all are there").0
    }
    /// Neither the person nor the AI is its source.
    pub fn is_outside(self) -> bool {
        matches!(self, Origin::Web | Origin::Imported)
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
    /// Memories that led to this one.
    pub from: Vec<Id>,
    /// What its author says. Nothing means not stated.
    pub origin: Option<Origin>,
    /// An AI made it from outside content, whatever it says in `origin`.
    /// Written down here because the notes it came from may be erased.
    pub outside: bool,
    /// In the order in which they are shown.
    pub files: Vec<Attached>,
}

impl Note {
    /// Not to be taken for something that the person stated.
    pub fn is_outside(&self) -> bool {
        self.outside || self.origin.is_some_and(Origin::is_outside)
    }
}

/// How a folder looks. A folder is the name of a space, and `a/b` is inside
/// `a`. The note says where it is, so this is never needed to read it.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Folder {
    pub name: String,
    pub icon: String,
    pub color: String,
    /// No longer wanted.
    pub gone: bool,
}

/// How the person wants a note to be treated. Apart from the note, so that an
/// edit does not lose it and an AI cannot change it.
#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub id: Id,
    /// Never counts as old.
    pub pinned: bool,
    /// Nobody edits or forgets it.
    pub locked: bool,
}

/// A request that an AI made with a secret, for the person to see later.
#[derive(Clone, Debug, PartialEq)]
pub struct Used {
    pub name: String,
    /// The method and the address.
    pub what: String,
    /// What the site answered, in a few words.
    pub result: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Body {
    /// Creates a memory, or replaces the versions in `replaces`.
    Put {
        id: Id,
        replaces: Vec<VersionId>,
        note: Note,
    },
    Forget {
        id: Id,
        /// Also from the earlier versions kept in the copies.
        everywhere: bool,
    },
    /// The most recent one for each name wins.
    Folder(Folder),
    /// Creates a skill, or replaces the versions in `replaces`.
    Skill {
        id: Id,
        replaces: Vec<VersionId>,
        /// An AI proposed it, and the person did not accept it yet.
        waiting: bool,
        skill: Arc<Skill>,
    },
    /// Which AIs have a skill. The most recent one for each name wins.
    Use(Use),
    /// The most recent one for each identifier wins.
    Secret(Secret),
    Used(Used),
    /// The most recent one for each note wins.
    Mark(Mark),
    /// These notes were used. Written at most once a month for each.
    Seen(Vec<Id>),
    /// Something that the person decided for all their computers. The most
    /// recent one for each name wins.
    Choice {
        name: String,
        value: String,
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
            Body::Folder(x) => {
                put("folder", x.name.as_str().into());
                for (k, v) in [("icon", &x.icon), ("color", &x.color)] {
                    if !v.is_empty() {
                        put(k, v.as_str().into());
                    }
                }
                if x.gone {
                    put("gone", true.into());
                }
            }
            Body::Skill { id, replaces, waiting, skill } => {
                put("skill", id.text().into());
                if !replaces.is_empty() {
                    put("replaces", Json::Arr(replaces.iter().map(|v| v.text().into()).collect()));
                }
                if *waiting {
                    put("waiting", true.into());
                }
                put("files", skill::files_json(skill.files()));
            }
            Body::Secret(s) => f.append(&mut s.fields()),
            Body::Seen(ids) => put("seen", ids.iter().map(Id::text).collect::<Vec<_>>().join(",").into()),
            Body::Choice { name, value } => {
                put("choice", name.as_str().into());
                put("value", value.as_str().into());
            }
            Body::Mark(m) => {
                put("mark", m.id.text().into());
                put("pinned", m.pinned.into());
                put("locked", m.locked.into());
            }
            Body::Used(u) => {
                put("used", u.name.as_str().into());
                put("what", u.what.as_str().into());
                put("result", u.result.as_str().into());
            }
            Body::Use(u) => {
                put("use", u.name.as_str().into());
                put("ais", Json::Obj(u.ais.iter().map(|(ai, on)| (ai.clone(), (*on).into())).collect()));
                if u.rest {
                    put("rest", true.into());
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
            Body::Put { id, replaces: replaced(&j)?, note: note_from(&j)? }
        } else if let Some(id) = id("skill") {
            known.extend(["skill", "replaces", "waiting", "files"]);
            let waiting = j.get("waiting").and_then(Json::bool).unwrap_or(false);
            let skill = Arc::new(Skill::new(skill::files_from(j.get("files"))?)?);
            Body::Skill { id, replaces: replaced(&j)?, waiting, skill }
        } else if let Some(id) = id("secret") {
            known.extend(Secret::FIELDS);
            Body::Secret(Secret::from(id, &j)?)
        } else if let Some(ids) = j.get("seen").and_then(Json::str) {
            known.push("seen");
            Body::Seen(ids.split(',').filter_map(Id::parse).collect())
        } else if let Some(name) = j.get("choice").and_then(Json::str) {
            known.extend(["choice", "value"]);
            Body::Choice { name: name.into(), value: j.get("value").and_then(Json::str).unwrap_or("").into() }
        } else if let Some(id) = id("mark") {
            known.extend(["mark", "pinned", "locked"]);
            let on = |k| j.get(k).and_then(Json::bool).unwrap_or(false);
            Body::Mark(Mark { id, pinned: on("pinned"), locked: on("locked") })
        } else if let Some(name) = j.get("used").and_then(Json::str) {
            known.extend(["used", "what", "result"]);
            let text = |k| j.get(k).and_then(Json::str).unwrap_or("").to_string();
            Body::Used(Used { name: name.into(), what: text("what"), result: text("result") })
        } else if let Some(name) = j.get("use").and_then(Json::str) {
            known.extend(["use", "ais", "rest"]);
            let ais = j.get("ais").and_then(Json::obj).unwrap_or(&[]);
            let ais = ais.iter().map(|(ai, on)| Some((ai.clone(), on.bool()?))).collect::<Option<_>>();
            let Some(ais) = ais else { return invalid("bad list of AIs") };
            Body::Use(Use { name: name.into(), ais, rest: j.get("rest").and_then(Json::bool).unwrap_or(false) })
        } else if let Some(name) = j.get("folder").and_then(Json::str) {
            known.extend(["folder", "icon", "color", "gone"]);
            let text = |k| j.get(k).and_then(Json::str).unwrap_or("").to_string();
            let gone = j.get("gone").and_then(Json::bool).unwrap_or(false);
            Body::Folder(Folder { name: name.into(), icon: text("icon"), color: text("color"), gone })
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

fn replaced(j: &Json) -> Result<Vec<VersionId>> {
    let Some(v) = j.get("replaces") else { return Ok(Vec::new()) };
    let list = v.arr().unwrap_or(&[]).iter().map(|v| v.str().and_then(VersionId::parse));
    match list.collect::<Option<Vec<_>>>() {
        Some(list) if !list.is_empty() => Ok(list),
        _ => invalid("bad list of replaced versions"),
    }
}

const NOTE_FIELDS: [&str; 10] =
    ["text", "space", "tags", "data", "until", "private", "from", "origin", "outside", "files"];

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
    if !n.from.is_empty() {
        put("from", Json::Arr(n.from.iter().map(|id| id.text().into()).collect()));
    }
    if let Some(o) = n.origin {
        put("origin", o.text().into());
    }
    if n.outside {
        put("outside", true.into());
    }
    if !n.files.is_empty() {
        put("files", attached::to_json(&n.files));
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
    let ids = |v: &Json| v.arr()?.iter().map(|t| t.str().and_then(Id::parse)).collect::<Option<Vec<_>>>();
    Ok(Note {
        text: field(j, "text", Json::str)?.unwrap_or("").into(),
        space: field(j, "space", Json::str)?.unwrap_or("").into(),
        tags: field(j, "tags", tags)?.unwrap_or_default(),
        data: field(j, "data", Json::obj)?.unwrap_or(&[]).to_vec(),
        until: field(j, "until", Json::int)?,
        private: field(j, "private", Json::bool)?.unwrap_or(false),
        from: field(j, "from", ids)?.unwrap_or_default(),
        origin: field(j, "origin", |v| v.str().and_then(Origin::parse))?,
        outside: field(j, "outside", Json::bool)?.unwrap_or(false),
        files: field(j, "files", attached::from_json)?.unwrap_or_default(),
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
    use crate::attached::tests::file;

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
    fn the_origin_is_written_only_when_there_is_one() {
        // As version 0.1.0 wrote it, and as it can still read it.
        let old = r#"{"clock":1,"at":2,"by":"x","put":"7777777777777777","text":"a"}"#;
        let e = Event::decode(old).unwrap();
        assert_eq!(e.encode(), old);
        let Body::Put { id, note, .. } = e.body else { panic!() };
        assert!(note.origin.is_none() && !note.is_outside());
        for (name, o) in Origin::ALL {
            for text in ["القهوة بلا سكر", "猫が好き", "चाय पसंद है", "любит чай"]
            {
                let note = Note { text: text.into(), origin: Some(o), ..Note::default() };
                let e = Event { clock: 1, at: 2, by: "x".into(), body: Body::Put { id, replaces: vec![], note } };
                let written = e.encode();
                assert!(written.ends_with(&format!(r#","origin":"{name}"}}"#)), "{written}");
                assert_eq!(Event::decode(&written).unwrap(), e);
            }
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
            from: vec![Id([3; 10])],
            origin: Some(Origin::Inferred),
            outside: true,
            files: vec![file("договор \"1\".pdf", 7), file("猫.png", 0)],
        };
        let folder = Folder { name: "work/x".into(), icon: "bag".into(), color: "#3db4ff".into(), gone: false };
        let replaces = vec![VersionId { device: u64::MAX, seq: 3 }];
        let text = b"---\nname: a\ndescription: b\n---\n".to_vec();
        let files = vec![("SKILL.md".to_string(), text), ("x/b.bin".into(), vec![0, 255, 7])];
        let skill = Arc::new(Skill::new(files).unwrap());
        for body in [
            Body::Put { id, replaces: replaces.clone(), note },
            Body::Put { id, replaces: vec![], note: Note { text: "x".into(), ..Note::default() } },
            Body::Put { id, replaces: vec![], note: Note { files: vec![file("only.pdf", 1)], ..Note::default() } },
            Body::Forget { id, everywhere: false },
            Body::Forget { id, everywhere: true },
            Body::Folder(folder.clone()),
            Body::Skill { id, replaces: replaces.clone(), waiting: false, skill: skill.clone() },
            Body::Skill { id, replaces: vec![], waiting: true, skill },
            Body::Use(Use { name: "a".into(), ais: [("x".into(), true), ("y".into(), false)].into(), rest: true }),
            Body::Seen(vec![id, id]),
            Body::Choice { name: "erase".into(), value: "off".into() },
            Body::Mark(Mark { id, pinned: true, locked: false }),
            Body::Used(Used { name: "a".into(), what: "GET https://a.b".into(), result: "200".into() }),
            Body::Secret(Secret {
                id,
                name: "a".into(),
                value: "abcd".into(),
                how: crate::secret::How::parse("?k").unwrap(),
                sites: vec!["https://a.b".into()],
                env: "A_KEY".into(),
                about: "b".into(),
                ais: [("x".into(), true), ("y".into(), false)].into(),
            }),
            Body::Folder(Folder { gone: true, icon: String::new(), color: String::new(), ..folder }),
        ] {
            let e = Event { clock: 4, at: 5, by: "me".into(), body };
            assert_eq!(Event::decode(&e.encode()).unwrap(), e);
        }
        let note = Note { files: vec![file("a.txt", 1)], ..Note::default() };
        let e = Event { clock: 1, at: 1, by: "x".into(), body: Body::Put { id, replaces: vec![], note } };
        let good = e.encode();
        assert!(good.ends_with(&format!(
            r#""text":"","files":[{{"name":"a.txt","type":"text/plain","size":1,"object":"0000000000000001-{}","digest":"{}"}}]}}"#,
            "01".repeat(16),
            crate::base64::encode(&[1; 32])
        )));
        for (from, to) in [
            ("a.txt", "../a"),
            ("\"size\":1", "\"size\":-1"),
            ("\"size\":1", "\"size\":1,\"new\":1"),
            ("0000000000000001-", ""),
            ("\"digest\":\"", "\"digest\":\"AAAA"),
            ("\"type\"", "\"kind\""),
        ] {
            assert!(Event::decode(&good.replace(from, to)).is_err(), "{to}");
        }
        assert!(Event::decode(r#"{"clock":1,"at":1,"by":"x","forget":"7777777777777777","new":1}"#).is_err());
        assert!(
            Event::decode(r#"{"clock":1,"at":1,"by":"x","put":"7777777777777777","text":"a","origin":"new"}"#).is_err()
        );
        assert!(Event::decode(r#"{"clock":1,"at":1,"by":"x","merge":"7777777777777777"}"#).is_err());
    }
}
