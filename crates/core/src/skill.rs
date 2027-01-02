//! Skills: folders with a `SKILL.md` that teach an AI how to do something.
//!
//! An AI follows what they say and may run what they bring, and the names in
//! them become files on a disk. So nothing enters here without being checked.

use crate::event::{Body, Event, Id, VersionId};
use crate::json::{Json, object};
use crate::store::{Access, Store};
use crate::{Error, Result, base64, invalid};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

/// What says what the skill is for, and what to do.
pub const MAIN: &str = "SKILL.md";
/// All of a skill goes in one record, which takes up to 16 MiB.
pub const MAX_SIZE: usize = 8 << 20;
pub const MAX_FILES: usize = 500;
pub const MAX_MAIN: usize = 256 << 10;
/// Windows takes 260 in all, with the folder before it.
const MAX_PATH: usize = 180;
const MAX_ABOUT: usize = 4096;
/// Proposals of the AIs that wait for the person.
const MAX_WAITING: usize = 20;

pub type Files = Vec<(String, Vec<u8>)>;

#[derive(Clone, Debug, PartialEq)]
pub struct Skill {
    name: String,
    about: String,
    files: Files,
}

impl Skill {
    /// Checks everything. The order of the files does not matter.
    pub fn new(mut files: Files) -> Result<Skill> {
        files.sort();
        if files.len() > MAX_FILES {
            return invalid(format!("more than {MAX_FILES} files"));
        }
        if files.iter().map(|(_, b)| b.len()).sum::<usize>() > MAX_SIZE {
            return invalid(format!("over {} MB", MAX_SIZE >> 20));
        }
        // How each folder and file was first written, to find those that are
        // the same in systems that ignore upper and lower case.
        let mut seen: HashMap<String, (&str, bool)> = HashMap::new();
        for (path, _) in &files {
            check_path(path)?;
            let ends = path.match_indices('/').map(|(i, _)| (i, true)).chain([(path.len(), false)]);
            for (end, folder) in ends {
                let part = &path[..end];
                let old = seen.insert(part.to_lowercase(), (part, folder));
                if old.is_some_and(|old| old != (part, folder) || !folder) {
                    return invalid(format!("two files with the same name: {}", shown(path)));
                }
            }
        }
        let Some((_, main)) = files.iter().find(|(p, _)| p == MAIN) else { return invalid("it has no SKILL.md") };
        if main.len() > MAX_MAIN {
            return invalid(format!("SKILL.md is over {} KB", MAX_MAIN >> 10));
        }
        let Ok(main) = std::str::from_utf8(main) else { return invalid("SKILL.md is not UTF-8 text") };
        let (name, about) = header(main)?;
        Ok(Skill { name, about, files })
    }

    pub fn name(&self) -> &str {
        &self.name
    }
    /// What it is for, as its author says.
    pub fn about(&self) -> &str {
        &self.about
    }
    /// In the order of their paths.
    pub fn files(&self) -> &[(String, Vec<u8>)] {
        &self.files
    }
    pub fn file(&self, path: &str) -> Option<&[u8]> {
        self.files.iter().find(|(p, _)| p == path).map(|(_, b)| &b[..])
    }
    pub fn size(&self) -> usize {
        self.files.iter().map(|(_, b)| b.len()).sum()
    }
}

/// For messages: a name from outside may try to draw on the terminal.
fn shown(s: &str) -> String {
    s.chars().take(100).flat_map(char::escape_debug).collect()
}

/// A path that is the same file in every system, and always inside.
fn check_path(path: &str) -> Result<()> {
    let bad = |why: &str| invalid(format!("{why}: {}", shown(path)));
    if path.len() > MAX_PATH || path.split('/').count() > 10 {
        return bad("path too long");
    }
    for part in path.split('/') {
        if part.is_empty() || part == "." || part == ".." {
            return bad("path out of the folder");
        }
        if part.chars().any(|c| c.is_control() || "<>:\"\\|?*".contains(c)) || part.ends_with(['.', ' ']) {
            return bad("name that not every system takes");
        }
        // Devices in Windows, whatever comes after the dot.
        let stem = part.split('.').next().unwrap_or("").trim_end().to_uppercase();
        let port =
            |p: &str| stem.strip_prefix(p).is_some_and(|n| n.chars().count() == 1 && "0123456789¹²³".contains(n));
        if ["CON", "PRN", "AUX", "NUL", "CLOCK$", "CONIN$", "CONOUT$"].contains(&&*stem) || port("COM") || port("LPT") {
            return bad("name reserved by Windows");
        }
    }
    Ok(())
}

/// The name that the open format allows, which is also the name of a folder.
pub fn is_name(s: &str) -> bool {
    (1..=64).contains(&s.len())
        && s.split('-').all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()))
        && check_path(s).is_ok()
}

/// The lines between the two `---` at the beginning.
fn head(text: &str) -> Option<Vec<&str>> {
    let mut lines = text.strip_prefix('\u{feff}').unwrap_or(text).lines();
    if lines.next()?.trim_end() != "---" {
        return None;
    }
    let mut out = Vec::new();
    for l in lines {
        if l.trim_end() == "---" {
            return Some(out);
        }
        out.push(l);
    }
    None
}

/// Whether the header has this field.
pub fn has_field(text: &str, name: &str) -> bool {
    head(text).is_some_and(|h| h.iter().any(|l| l.strip_prefix(name).is_some_and(|r| r.trim_start().starts_with(':'))))
}

/// Only the name and the description are understood. Everything else is for
/// the AI that uses the skill.
fn header(text: &str) -> Result<(String, String)> {
    let Some(lines) = head(text) else { return invalid("SKILL.md must begin with a header between two lines of ---") };
    let field = |name: &str| -> Result<String> {
        let here = |l: &str| l.strip_prefix(name).and_then(|r| r.trim_start().strip_prefix(':')).map(String::from);
        let mut found = lines.iter().enumerate().filter_map(|(i, l)| Some((i, here(l)?)));
        match (found.next(), found.next()) {
            (Some((i, first)), None) => {
                let more = lines[i + 1..].iter().take_while(|l| l.trim().is_empty() || l.starts_with([' ', '\t']));
                value(first.trim(), &more.map(|l| l.trim()).collect::<Vec<_>>())
                    .ok_or_else(|| Error::Invalid(format!("bad {name} in the header of SKILL.md")))
            }
            (None, _) => invalid(format!("the header of SKILL.md has no {name}")),
            _ => invalid(format!("the header of SKILL.md has {name} twice")),
        }
    };
    let (name, about) = (field("name")?, field("description")?);
    if !is_name(&name) {
        return invalid(format!("bad name {}, use lowercase letters, digits and -", shown(&name)));
    }
    if about.is_empty() || about.len() > MAX_ABOUT {
        return invalid(format!("the description takes from 1 to {MAX_ABOUT} characters"));
    }
    Ok((name, about))
}

/// A text of YAML, in any of the forms it may take.
fn value(first: &str, more: &[&str]) -> Option<String> {
    let join = |first: &str| {
        let words = [first].into_iter().chain(more.iter().copied()).flat_map(str::split_whitespace);
        words.collect::<Vec<_>>().join(" ")
    };
    if first.starts_with(['|', '>']) {
        let mark = first.split(" #").next().unwrap_or("").trim_end();
        return mark[1..].chars().all(|c| "+-123456789".contains(c)).then(|| join(""));
    }
    if let Some(q) = first.chars().next().filter(|c| "\"'".contains(*c)) {
        let all = join(first);
        let (mut out, mut it) = (String::new(), all[1..].chars().peekable());
        loop {
            match it.next()? {
                '\'' if q == '\'' && it.peek() == Some(&'\'') => out.push(it.next()?),
                c if c == q => break,
                '\\' if q == '"' => out.push(match it.next()? {
                    'n' | 't' | 'r' => ' ',
                    c @ ('"' | '\\' | '/' | ' ') => c,
                    c @ ('x' | 'u' | 'U') => {
                        let n = if c == 'x' {
                            2
                        } else if c == 'u' {
                            4
                        } else {
                            8
                        };
                        let hex: String = it.by_ref().take(n).collect();
                        char::from_u32(u32::from_str_radix(&hex, 16).ok().filter(|_| hex.len() == n)?)?
                    }
                    _ => return None,
                }),
                c => out.push(c),
            }
        }
        let rest: String = it.collect();
        return (rest.is_empty() || rest.starts_with(" #")).then(|| out.trim().into());
    }
    // Lists, maps, anchors and tags are not a text.
    if first.starts_with(['[', '{', '&', '*', '!', '%', '@', '`', '#']) {
        return None;
    }
    let all = join(first);
    Some(all.split(" #").next().unwrap_or("").trim().into())
}

pub fn files_json(files: &[(String, Vec<u8>)]) -> Json {
    let one = |(path, bytes): &(String, Vec<u8>)| {
        let (k, v) = match std::str::from_utf8(bytes) {
            Ok(t) => ("text", t.into()),
            Err(_) => ("base64", base64::encode(bytes).into()),
        };
        object([("path", path.as_str().into()), (k, v)])
    };
    Json::Arr(files.iter().map(one).collect())
}

pub fn files_from(j: Option<&Json>) -> Result<Files> {
    let one = |f: &Json| {
        let bytes = match (f.get("text"), f.get("base64")) {
            (Some(t), None) => t.str()?.as_bytes().to_vec(),
            (None, Some(b)) => base64::decode(b.str()?)?,
            _ => return None,
        };
        (f.obj()?.len() == 2).then_some((f.get("path")?.str()?.to_string(), bytes))
    };
    let files = j.and_then(Json::arr).and_then(|a| a.iter().map(one).collect());
    files.ok_or_else(|| Error::Invalid("bad list of files".into()))
}

/// Which AIs have a skill.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Use {
    /// Of the skill.
    pub name: String,
    /// What was decided for each AI.
    pub ais: BTreeMap<String, bool>,
    /// The ones not decided, connected now or later.
    pub rest: bool,
}

impl Use {
    /// An AI that is limited to some spaces only gets what is meant for it.
    pub fn is_on(&self, ai: &Access) -> bool {
        self.ais.get(&ai.name).copied().unwrap_or(self.rest && ai.spaces.is_none())
    }
}

/// A current version of a skill.
#[derive(Clone)]
pub struct Kept {
    pub id: Id,
    pub version: VersionId,
    pub clock: u64,
    pub at: u64,
    pub by: String,
    pub waiting: bool,
    pub skill: Arc<Skill>,
}

/// The skills as they are now.
#[derive(Default)]
pub struct Skills {
    kept: Vec<Kept>,
    /// Versions replaced before they arrived.
    outdated: HashSet<VersionId>,
    uses: HashMap<String, (u64, VersionId, Use)>,
}

impl Skills {
    pub(crate) fn place(&mut self, version: VersionId, clock: u64, at: u64, by: String, body: Body) {
        match body {
            Body::Skill { .. } if self.outdated.remove(&version) => {}
            Body::Skill { id, replaces, waiting, skill } => {
                for v in replaces {
                    let before = self.kept.len();
                    self.kept.retain(|k| k.id != id || k.version != v);
                    if self.kept.len() == before {
                        self.outdated.insert(v);
                    }
                }
                self.kept.push(Kept { id, version, clock, at, by, waiting, skill });
                self.kept
                    .sort_by(|a, b| (a.skill.name(), a.clock, a.version).cmp(&(b.skill.name(), b.clock, b.version)));
            }
            Body::Use(u) => {
                if self.uses.get(&u.name).is_none_or(|(c, v, _)| (*c, *v) < (clock, version)) {
                    self.uses.insert(u.name.clone(), (clock, version, u));
                }
            }
            _ => unreachable!("only what is about skills comes here"),
        }
    }

    pub(crate) fn forget(&mut self, id: &Id) {
        self.kept.retain(|k| k.id != *id);
    }

    /// Everything with this name that the person accepted, from the oldest to
    /// the newest. Two computers may have added or changed it while apart.
    pub fn named(&self, name: &str) -> Vec<&Kept> {
        self.kept.iter().filter(|k| !k.waiting && k.skill.name() == name).collect()
    }

    pub fn waiting(&self) -> impl Iterator<Item = &Kept> {
        self.kept.iter().filter(|k| k.waiting)
    }

    /// One of each name, the newest, and whether others say something else.
    pub fn all(&self) -> Vec<(&Kept, bool)> {
        let mut out: Vec<(&Kept, bool)> = Vec::new();
        for k in self.kept.iter().filter(|k| !k.waiting) {
            match out.last_mut() {
                Some((old, conflict)) if old.skill.name() == k.skill.name() => {
                    *conflict |= old.skill != k.skill;
                    *old = k;
                }
                _ => out.push((k, false)),
            }
        }
        out
    }

    /// Nothing decided is the same as off.
    pub fn usage(&self, name: &str) -> Use {
        let of = self.uses.get(name).map(|(_, _, u)| u.clone());
        of.unwrap_or_else(|| Use { name: name.into(), ..Use::default() })
    }

    /// Whether this record still decides something.
    pub fn is_current_use(&self, version_clock: u64, u: &Use) -> bool {
        self.uses.get(&u.name).is_some_and(|(c, _, now)| *c == version_clock && now == u)
            && !self.named(&u.name).is_empty()
    }
}

impl Store {
    fn events(&self, access: &Access, now: u64, bodies: Vec<Body>) -> Vec<Event> {
        let clocks = self.clock + 1..;
        let event = |(clock, body)| Event { clock, at: now, by: access.name.clone(), body };
        clocks.zip(bodies).map(event).collect()
    }

    /// Keeps a skill, in the place of the one with the same name. Whoever
    /// calls made sure that the person wants it. `proposal` is what it was
    /// until now, if an AI proposed it.
    pub fn plan_skill(&self, skill: Skill, proposal: Option<Id>, fresh: Id, now: u64) -> Result<Vec<Event>> {
        let old = self.skills.named(skill.name());
        let mut bodies = Vec::new();
        if old.is_empty() || old.iter().any(|k| *k.skill != skill) {
            if self.is_forgotten(&fresh) || self.contains(&fresh) {
                return invalid("identifier already used, try again");
            }
            let skill = Arc::new(skill);
            // Added in two computers, it has two identifiers. Both go on: a
            // change that did not arrive yet may be about either.
            let mut ids: Vec<Id> = old.iter().map(|k| k.id).collect();
            ids.sort();
            ids.dedup();
            if ids.is_empty() {
                ids.push(fresh);
            }
            bodies.extend(ids.into_iter().map(|id| {
                let replaces = old.iter().filter(|k| k.id == id).map(|k| k.version).collect();
                Body::Skill { id, replaces, waiting: false, skill: skill.clone() }
            }));
        }
        bodies.extend(proposal.map(|id| Body::Forget { id, everywhere: false }));
        Ok(self.events(&Access::owner(), now, bodies))
    }

    /// What an AI proposes. It does nothing until the person accepts it.
    pub fn plan_proposal(&self, access: &Access, skill: Skill, fresh: Id, now: u64) -> Result<Option<Event>> {
        if !access.write {
            return Err(Error::Denied("this client is read-only"));
        }
        if self.skills.waiting().any(|k| *k.skill == skill) {
            return Ok(None);
        }
        if self.skills.waiting().count() >= MAX_WAITING {
            return invalid("too many skills already wait for the person");
        }
        let body = Body::Skill { id: fresh, replaces: Vec::new(), waiting: true, skill: Arc::new(skill) };
        Ok(self.events(access, now, vec![body]).pop())
    }

    /// Without the name, or the proposal, there is nothing to forget.
    pub fn plan_forget_skill(&self, which: impl Fn(&Kept) -> bool, now: u64) -> Vec<Event> {
        let mut ids: Vec<Id> = self.skills.kept.iter().filter(|k| which(k)).map(|k| k.id).collect();
        ids.sort();
        ids.dedup();
        let bodies = ids.into_iter().map(|id| Body::Forget { id, everywhere: false }).collect();
        self.events(&Access::owner(), now, bodies)
    }

    pub fn plan_use(&self, u: Use, now: u64) -> Vec<Event> {
        if self.skills.usage(&u.name) == u {
            return Vec::new();
        }
        self.events(&Access::owner(), now, vec![Body::Use(u)])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(more: &[&str]) -> Result<Skill> {
        let main = (MAIN.to_string(), b"---\nname: x\ndescription: y\n---\n".to_vec());
        Skill::new(more.iter().map(|p| (p.to_string(), b"a".to_vec())).chain([main]).collect())
    }

    #[test]
    fn hostile_paths() {
        assert!(with(&["scripts/run.py", "scripts/b.py", "a b/é.md", ".env"]).is_ok());
        for bad in [
            "../x",
            "/etc/passwd",
            "a/../../x",
            "a//b",
            "./a",
            "a/.",
            "C:/x",
            "C:x",
            "a\\b",
            "a:stream",
            "nul",
            "NUL.txt",
            "con/x",
            "Com1.log",
            "com¹",
            "aux .md",
            "a.",
            "a ",
            "a\nb",
            "a\x1b[2J",
            "a?",
            "",
            "a/",
            "skill.md",
            "SKILL.md/x",
        ] {
            assert!(with(&[bad]).is_err(), "{bad:?}");
        }
        for clash in [&["a/b", "A/c"][..], &["a", "a/b"], &["a/B", "a/b"], &["É", "é"], &["a", "a"]] {
            assert!(with(clash).is_err(), "{clash:?}");
        }
        assert!(with(&["a/".repeat(11).as_str()]).is_err() && with(&["a".repeat(181).as_str()]).is_err());
        let many: Vec<String> = (0..MAX_FILES).map(|n| n.to_string()).collect();
        assert!(with(&many.iter().map(String::as_str).collect::<Vec<_>>()).is_err());
        let big =
            vec![("big".to_string(), vec![0; MAX_SIZE]), (MAIN.into(), b"---\nname: x\ndescription: y\n---".to_vec())];
        assert!(Skill::new(big).unwrap_err().to_string().contains("over 8 MB"));
    }

    #[test]
    fn headers() {
        let read = |h: &str| header(&format!("---\n{h}\n---\nbody")).map(|(n, d)| format!("{n}|{d}"));
        for (h, want) in [
            ("name: a-1\ndescription: Does: things # not this", "a-1|Does: things"),
            ("description: \"say \\\"hi\\\" \\u00e9\" # c\r\nname: 'b'\r", "b|say \"hi\" é"),
            ("name: c\ndescription: >-\n  two\n  lines\n\nlicense: x", "c|two lines"),
            ("name: d\ndescription: |\n  two\n\n  lines\nmetadata:\n  name: z", "d|two lines"),
            ("name: e\ndescription: goes\n  on", "e|goes on"),
            ("name: f\ndescription: 'it''s'", "f|it's"),
        ] {
            assert_eq!(read(h).unwrap(), want);
        }
        for bad in [
            "name: a",
            "description: b",
            "name: a\nname: b\ndescription: c",
            "name: A\ndescription: c",
            "name: a--b\ndescription: c",
            "name: -a\ndescription: c",
            "name: ../a\ndescription: c",
            "name: con\ndescription: c",
            "name: a\ndescription:",
            "name: a\ndescription: [x]",
            "name: a\ndescription: \"open",
            "name: *a\ndescription: c",
        ] {
            assert!(read(bad).is_err(), "{bad:?}");
        }
        assert!(header("name: a\ndescription: b").is_err() && header("---\nname: a\ndescription: b").is_err());
        assert!(has_field("---\nhooks:\n  x: 1\n---\n", "hooks") && !has_field("---\na: 1\n---\nhooks: x", "hooks"));
    }

    fn skill(name: &str, body: &str) -> Skill {
        let text = format!("---\nname: {name}\ndescription: d\n---\n{body}");
        Skill::new(vec![(MAIN.into(), text.into_bytes())]).unwrap()
    }

    /// Two devices, each with what it wrote, that then receive the other's.
    #[test]
    fn two_devices() {
        fn write(s: &mut Store, device: u64, seq: &mut u64, events: Vec<Event>) -> Vec<(VersionId, Event)> {
            let all: Vec<_> = events
                .into_iter()
                .map(|e| {
                    (
                        VersionId {
                            device,
                            seq: {
                                *seq += 1;
                                *seq
                            },
                        },
                        e,
                    )
                })
                .collect();
            all.iter().for_each(|(v, e)| s.apply(*v, e.clone()));
            all
        }
        let (mut a, mut b, mut na, mut nb) = (Store::default(), Store::default(), 0, 0);
        let (one, two) = (Id([1; 10]), Id([2; 10]));
        let from_a = a.plan_skill(skill("x", "same"), None, one, 5).unwrap();
        let from_a = write(&mut a, 1, &mut na, from_a);
        let from_b = b.plan_skill(skill("x", "same"), None, two, 5).unwrap();
        let from_b = write(&mut b, 2, &mut nb, from_b);
        from_b.into_iter().for_each(|(v, e)| a.apply(v, e));
        from_a.into_iter().for_each(|(v, e)| b.apply(v, e));
        assert!(a.skills.all().len() == 1 && !a.skills.all()[0].1, "the same skill twice is one");
        assert!(a.plan_skill(skill("x", "same"), None, one, 5).unwrap().is_empty());

        // Each changes it in its own way.
        let ea = a.plan_skill(skill("x", "by a"), None, one, 6).unwrap();
        let ea = write(&mut a, 1, &mut na, ea);
        let eb = b.plan_skill(skill("x", "by b"), None, two, 6).unwrap();
        let eb = write(&mut b, 2, &mut nb, eb);
        eb.iter().rev().for_each(|(v, e)| a.apply(*v, e.clone()));
        ea.iter().rev().for_each(|(v, e)| b.apply(*v, e.clone()));
        for s in [&a, &b] {
            assert!(s.skills.all().len() == 1 && s.skills.all()[0].1, "both are kept");
        }
        // And one decides.
        let e = b.plan_skill(skill("x", "both"), None, two, 7).unwrap();
        write(&mut b, 2, &mut nb, e).into_iter().for_each(|(v, e)| a.apply(v, e));
        for s in [&a, &b] {
            let all = s.skills.all();
            assert!(all.len() == 1 && !all[0].1 && *all[0].0.skill == skill("x", "both"));
        }
    }

    #[test]
    fn who_has_it() {
        let ai = |name: &str, spaces| Access { name: name.into(), write: true, private: false, spaces };
        let mut u = Use { name: "x".into(), rest: true, ..Use::default() };
        assert!(u.is_on(&ai("a", None)) && !u.is_on(&ai("narrow", Some(vec!["work".into()]))));
        u.ais = [("a".into(), false), ("narrow".into(), true)].into();
        assert!(!u.is_on(&ai("a", None)) && u.is_on(&ai("narrow", Some(vec![]))) && u.is_on(&ai("new", None)));
        assert!(!Skills::default().usage("x").is_on(&ai("a", None)), "nothing decided is off");
    }

    #[test]
    fn proposals_wait_and_do_not_pile_up() {
        let mut s = Store::default();
        let robot = Access { name: "robot".into(), ..Access::owner() };
        for n in 0..MAX_WAITING as u8 {
            let e = s.plan_proposal(&robot, skill("x", &n.to_string()), Id([n; 10]), 1).unwrap().unwrap();
            s.apply(VersionId { device: 1, seq: n as u64 }, e);
        }
        assert!(s.plan_proposal(&robot, skill("x", "0"), Id([99; 10]), 1).unwrap().is_none(), "already there");
        assert!(s.plan_proposal(&robot, skill("x", "more"), Id([99; 10]), 1).is_err());
        assert!(s.skills.all().is_empty() && s.skills.waiting().count() == MAX_WAITING);
        let reader = Access { write: false, ..robot };
        assert!(s.plan_proposal(&reader, skill("y", ""), Id([99; 10]), 1).is_err());
    }
}
