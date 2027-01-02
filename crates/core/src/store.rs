//! The current state, rebuilt from the events, and the rules to change it.

use crate::attached::{self, Attached};
use crate::event::{Body, Event, Folder, Id, Mark, Note, Origin, VersionId};
use crate::index::{self, Index, Question};
use crate::meaning::{self, Meanings, Model, Near, Rows};
use crate::passages::{self, Files, Inside, Learned, Reader, Seen};
use crate::secret::{Past, Secrets};
use crate::skill::Skills;
use crate::{Error, Result, invalid};
use std::collections::hash_map::Entry;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::hash::{BuildHasher, RandomState};

pub const MAX_TEXT: usize = 256 * 1024;
/// Shortest identifier ever shown.
const MIN_PREFIX: usize = 4;
/// The person, as an author.
const OWNER: &str = "owner";

/// Whether `space` is `folder` or something inside it.
pub fn inside(space: &str, folder: &str) -> bool {
    space.strip_prefix(folder).is_some_and(|rest| rest.is_empty() || (!folder.is_empty() && rest.starts_with('/')))
}

/// What a client may do. Checked before searching, so that what it cannot see
/// does not even influence the result.
#[derive(Clone, Debug)]
pub struct Access {
    pub name: String,
    pub write: bool,
    pub private: bool,
    /// Nothing means every space.
    pub spaces: Option<Vec<String>>,
}

impl Access {
    /// The person, at their own terminal.
    pub fn owner() -> Self {
        Access { name: OWNER.into(), write: true, private: true, spaces: None }
    }
    fn is_owner(&self) -> bool {
        self.name == OWNER
    }
    fn space(&self, s: &str) -> bool {
        self.spaces.as_ref().is_none_or(|list| list.iter().any(|x| inside(s, x)))
    }
    pub fn sees(&self, n: &Note) -> bool {
        (self.private || !n.private) && self.space(&n.space)
    }
}

/// A current version of a memory.
pub struct Doc {
    pub id: Id,
    pub version: VersionId,
    pub at: u64,
    pub by: String,
    pub note: Note,
    pub(crate) live: bool,
}

/// A memory to be written.
#[derive(Default, Clone, Debug)]
pub struct Draft {
    pub note: Note,
    /// Beginning of the identifier of the memory to replace.
    pub replaces: Option<String>,
    /// The files that it will have. Nothing leaves them as they are in what it
    /// replaces, or as in `note` if it has any: who changes only the text must
    /// never lose them.
    pub files: Option<Vec<Attached>>,
}

impl Draft {
    /// Exactly this note, and also without files if it has none.
    pub fn exact(mut note: Note, replaces: Option<String>) -> Draft {
        let files = Some(std::mem::take(&mut note.files));
        Draft { note, replaces, files }
    }
}

#[derive(Default, Clone, Debug)]
pub struct Filter {
    pub space: Option<String>,
    /// All of them must be present.
    pub tags: Vec<String>,
    pub since: Option<u64>,
    /// Exclusive.
    pub before: Option<u64>,
    pub origin: Option<Source>,
    pub aging: Aging,
}

/// Where the notes must have come from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Source {
    Origin(Origin),
    /// All that came from outside, whatever its author says.
    Outside,
}

impl Source {
    fn accepts(self, d: &Doc) -> bool {
        let n = &d.note;
        match self {
            Source::Outside => n.is_outside(),
            Source::Origin(o) if o.is_outside() => n.origin == Some(o),
            Source::Origin(_) if n.is_outside() => false,
            Source::Origin(Origin::Person) if d.by == OWNER && n.origin.is_none() => true,
            Source::Origin(o) => n.origin == Some(o),
        }
    }
}

/// What a search does with old notes. The time is in seconds.
#[derive(Default, Clone, Copy, Debug, PartialEq)]
pub enum Aging {
    #[default]
    Nothing,
    /// Between similar results, prefer the recent ones. After this long, half
    /// of the loss is there.
    Less(u64),
    /// Those older than this are left out.
    Hide(u64),
}

impl Filter {
    fn accepts(&self, d: &Doc) -> bool {
        self.space.as_ref().is_none_or(|s| inside(&d.note.space, s))
            && self.tags.iter().all(|t| d.note.tags.contains(t))
            && self.since.is_none_or(|t| d.at >= t)
            && self.before.is_none_or(|t| d.at < t)
            && self.origin.is_none_or(|o| o.accepts(d))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Strength {
    Strong,
    /// Only part of the question was found. The caller should say so.
    Weak,
}

pub struct Found<'a> {
    pub doc: &'a Doc,
    /// Of the text of the note, also when the best match is in a file.
    pub excerpt: &'a str,
    /// The position in `note.files` of the file with the best match, if it is
    /// not in the text of the note.
    pub file: Option<usize>,
    /// Where the match is in the text of that file, in bytes, for
    /// `Store::excerpt`. Empty if it is in its name.
    pub place: std::ops::Range<u64>,
}

/// What to do with a draft.
#[derive(Debug)]
#[allow(clippy::large_enum_variant)] // One at a time, used at once.
pub enum Plan {
    Write(Event),
    /// The very same note is already there.
    Exists(Id),
}

/// An object that live notes have.
struct Cited {
    size: u64,
    digest: [u8; 32],
    /// Each version, and the position of the file in it.
    docs: Vec<(u32, u32)>,
}

#[derive(Default)]
pub struct Store {
    pub(crate) docs: Vec<Doc>,
    /// Current versions of each memory. More than one is a conflict between
    /// devices, and both are kept until someone decides.
    heads: BTreeMap<Id, Vec<u32>>,
    forgotten: HashSet<Id>,
    /// Those to erase from the versions in the copies too.
    erased: HashSet<Id>,
    /// Versions replaced before they arrived, as may happen between devices.
    outdated: HashSet<VersionId>,
    /// How many versions each memory has had.
    versions: HashMap<Id, u32>,
    /// The look of each folder, and the clock that decides between two.
    folders: BTreeMap<String, (u64, VersionId, Folder)>,
    /// Live notes by the hash of their text, to avoid duplicates.
    same: HashMap<u64, Vec<u32>>,
    hasher: RandomState,
    pub(crate) clock: u64,
    pub(crate) index: Index,
    /// What is inside the files of the notes, and their names.
    files: Files,
    /// The notes that have each object now.
    cited: HashMap<Box<str>, Cited>,
    /// The notes that ever had each object, except the forgotten ones.
    cited_by: HashMap<Box<str>, Vec<Id>>,
    /// Only when the person turned it on.
    meaning: Option<Meanings>,
    /// Apart from the notes, and never found among them.
    pub skills: Skills,
    pub secrets: Secrets,
    marks: HashMap<Id, (u64, VersionId, Mark)>,
    /// When each note was last used, to the month.
    seen: HashMap<Id, u64>,
    choices: HashMap<String, (u64, VersionId, String)>,
}

fn is_name(s: &str) -> bool {
    s.len() <= 64 && !s.chars().any(char::is_control)
}

fn is_folder(s: &str) -> bool {
    is_name(s) && s.split('/').all(|part| !part.trim().is_empty())
}

/// What can be searched in a memory.
fn indexed(d: &Doc) -> Vec<&str> {
    let n = &d.note;
    [n.text.as_str(), n.space.as_str()].into_iter().chain(n.tags.iter().map(String::as_str)).collect()
}

/// The most that age takes from a result. One that is 12% better always wins,
/// however old.
const MAX_LOSS: f32 = 0.1;
/// How the person is and works, a space whose notes do not age.
pub const LASTING: &str = "profile";

/// What is left of the score of a note written `age` seconds ago, if half of
/// the loss comes after `half`.
pub fn freshness(age: u64, half: u64) -> f32 {
    1.0 - MAX_LOSS * age as f32 / (age as f32 + half.max(1) as f32)
}

/// Below this coverage a result is noise and is not returned.
const NOISE: f32 = 0.2;
/// With fewer notes than this, no word is rare enough to tell what matters in
/// a question, so less of it has to be found.
const FEW: f32 = 20.0;
const WEAK: f32 = 0.5;

impl Store {
    /// Applies events read from disk, in any order. Only for an empty store.
    pub fn load(&mut self, mut events: Vec<(VersionId, Event)>) {
        debug_assert!(self.docs.is_empty());
        events.sort_by_key(|(v, e)| (e.clock, *v));
        for (v, e) in events {
            self.place(v, e);
        }
        self.index.add_all(&self.docs, indexed);
        for (i, d) in self.docs.iter().enumerate() {
            if !d.live {
                self.index.remove(i as u32);
            }
        }
        let all = self.docs.iter().zip(0..).filter(|(d, _)| d.live);
        self.files.name(None, all.map(|(d, i)| (i, &d.note.files[..])));
    }

    /// Applies one event that is already safe on disk.
    pub fn apply(&mut self, version: VersionId, event: Event) {
        let before = self.docs.len();
        let gone = self.place(version, event);
        if let Some(d) = self.docs.get(before) {
            self.index.add(indexed(d));
            if self.meaning.as_mut().is_some_and(|m| d.live && !m.add(before as u32, &d.note.text)) {
                self.unlearn();
            }
            let model = self.meaning.as_ref().map(Meanings::model);
            let d = &self.docs[before];
            if d.live && !self.files.name(model, [(before as u32, &d.note.files[..])].into_iter()) {
                self.unlearn();
            }
        }
        self.files.unname(&gone);
        for d in gone {
            self.index.remove(d);
            if let Some(m) = &mut self.meaning {
                m.remove(d);
            }
        }
    }

    /// From now on also finds by meaning. `rows` is where to read the table
    /// afterwards. Says whether it could.
    pub fn learn(&mut self, model: Model, rows: Box<dyn Rows>) -> bool {
        let docs = self.docs.iter().zip(0..).filter(|(d, _)| d.live);
        let docs: Vec<(u32, &str)> = docs.map(|(d, i)| (i, d.note.text.as_str())).collect();
        self.meaning = Meanings::new(model, &docs);
        if let Some(m) = &mut self.meaning {
            m.read_from(rows);
        }
        // The names again, now with their meaning. Who has the texts of the
        // files gives them again: see `unread_files`.
        self.files.unlearn();
        if let Some(m) = &self.meaning {
            let named: Vec<u32> = (0..self.docs.len() as u32).filter(|d| self.has_names(*d)).collect();
            self.files.unname(&named);
            let all = named.iter().map(|d| (*d, &self.docs[*d as usize].note.files[..]));
            if !self.files.name(Some(m.model()), all) {
                self.unlearn();
            }
        }
        self.finds_meaning()
    }

    fn has_names(&self, doc: u32) -> bool {
        let d = &self.docs[doc as usize];
        d.live && !d.note.files.is_empty()
    }

    /// Back to only words.
    pub fn unlearn(&mut self) {
        self.meaning = None;
        self.files.unlearn();
    }

    /// Reads the text of a file, to learn it with `keep_file`. It is the slow
    /// part, and needs nothing more from here: other requests may be answered
    /// meanwhile, and several files may be read at once.
    pub fn reader(&self) -> Reader {
        Reader::new(self.meaning.as_ref().map(Meanings::model))
    }

    /// From now on the notes with this object are also found by what was read.
    /// The note may come before or after.
    pub fn keep_file(&mut self, object: &str, learned: Learned) {
        let lost = learned.lost;
        self.files.learn(object, learned);
        if self.meaning.is_none() || lost {
            self.unlearn();
        }
    }

    /// Reads and learns the whole text of an object, in one step.
    pub fn learn_file(&mut self, object: &str, text: &str) {
        let mut reader = self.reader();
        reader.push(text);
        self.keep_file(object, reader.finish());
    }

    /// Stops finding what is inside this object.
    pub fn forget_file(&mut self, object: &str) {
        self.files.forget(object);
    }

    /// The objects of the notes whose text was not given yet, or was given
    /// before the search by meaning was turned on. One without any text stays
    /// here until an empty one is given.
    pub fn unread_files(&self) -> impl Iterator<Item = &str> {
        let meaning = self.finds_meaning();
        let unread = move |o: &&str| self.files.knows(o).is_none_or(|learned| meaning && !learned);
        self.cited.keys().map(|o| &**o).filter(unread)
    }

    /// How many bytes of memory the search inside files takes.
    pub fn files_memory(&self) -> usize {
        self.files.memory()
    }

    /// An object of this device that a note has now, with this same content.
    pub fn object_with(&self, device: u64, size: u64, digest: &[u8; 32]) -> Option<&str> {
        let same =
            |(o, c): &(&Box<str>, &Cited)| c.size == size && c.digest == *digest && attached::device(o) == Some(device);
        self.cited.iter().filter(same).map(|(o, _)| &**o).min()
    }

    /// The notes that have this object, or had it in an earlier version. Not
    /// those that were forgotten.
    pub fn cited_by(&self, object: &str) -> &[Id] {
        self.cited_by.get(object).map_or(&[], |v| v)
    }

    /// Whether this note, or a new one, may have this object as it is. If not,
    /// it takes a copy that belongs to this device: the device that wrote the
    /// object does not know that someone else needs it.
    pub fn may_cite(&self, note: Option<&Id>, device: u64, object: &str) -> bool {
        attached::device(object) == Some(device) || note.is_some_and(|id| self.cited_by(object).contains(id))
    }

    /// No longer true if the table stops being readable.
    pub fn finds_meaning(&self) -> bool {
        self.meaning.is_some()
    }

    /// Everything but the index. Returns the versions that left.
    fn place(&mut self, version: VersionId, event: Event) -> Vec<u32> {
        self.clock = self.clock.max(event.clock);
        if let Body::Put { id, .. } = &event.body {
            *self.versions.entry(*id).or_default() += 1;
        }
        if let Body::Put { id, note, .. } = &event.body
            && !self.forgotten.contains(id)
        {
            for f in &note.files {
                let notes = self.cited_by.entry(f.object.as_str().into()).or_default();
                if !notes.contains(id) {
                    notes.push(*id);
                }
            }
        }
        let gone: Vec<u32> = match event.body {
            Body::Forget { id, everywhere } => {
                self.forgotten.insert(id);
                if everywhere {
                    self.erased.insert(id);
                }
                self.skills.forget(&id);
                self.secrets.forget(&id);
                self.cited_by.retain(|_, notes| {
                    notes.retain(|n| *n != id);
                    !notes.is_empty()
                });
                self.heads.remove(&id).unwrap_or_default()
            }
            Body::Folder(f) => {
                let new = (event.clock, version);
                if self.folders.get(&f.name).is_none_or(|(clock, v, _)| (*clock, *v) < new) {
                    self.folders.insert(f.name.clone(), (new.0, new.1, f));
                }
                Vec::new()
            }
            Body::Put { id, .. } | Body::Skill { id, .. } if self.forgotten.contains(&id) => Vec::new(),
            Body::Secret(s) => {
                if !self.forgotten.contains(&s.id) {
                    self.secrets.place(version, event.clock, s);
                }
                Vec::new()
            }
            Body::Seen(ids) => {
                for id in ids {
                    let last = self.seen.entry(id).or_default();
                    *last = event.at.max(*last);
                }
                Vec::new()
            }
            Body::Choice { name, value } => {
                let new = (event.clock, version);
                if self.choices.get(&name).is_none_or(|(c, v, _)| (*c, *v) < new) {
                    self.choices.insert(name, (new.0, new.1, value));
                }
                Vec::new()
            }
            Body::Mark(m) => {
                let new = (event.clock, version);
                if self.marks.get(&m.id).is_none_or(|(c, v, _)| (*c, *v) < new) {
                    self.marks.insert(m.id, (new.0, new.1, m));
                }
                Vec::new()
            }
            Body::Used(used) => {
                self.secrets.past.push(Past { at: event.at, ai: event.by, used });
                Vec::new()
            }
            body @ (Body::Skill { .. } | Body::Use(_)) => {
                self.skills.place(version, event.clock, event.at, event.by, body);
                Vec::new()
            }
            // Its replacement came first.
            Body::Put { .. } if self.outdated.remove(&version) => Vec::new(),
            Body::Put { id, replaces, note } => {
                let heads = self.heads.entry(id).or_default();
                let gone: Vec<u32> =
                    heads.extract_if(.., |d| replaces.contains(&self.docs[*d as usize].version)).collect();
                let here = |v: &VersionId| gone.iter().any(|d| self.docs[*d as usize].version == *v);
                self.outdated.extend(replaces.iter().filter(|v| !here(v)));
                let doc = self.docs.len() as u32;
                heads.push(doc);
                self.same.entry(self.hasher.hash_one(&note.text)).or_default().push(doc);
                for (f, i) in note.files.iter().zip(0..) {
                    let new = || Cited { size: f.size, digest: f.digest, docs: Vec::new() };
                    self.cited.entry(f.object.as_str().into()).or_insert_with(new).docs.push((doc, i));
                }
                self.docs.push(Doc { id, version, at: event.at, by: event.by, note, live: true });
                gone
            }
        };
        for doc in &gone {
            let d = &mut self.docs[*doc as usize];
            d.live = false;
            let note = std::mem::take(&mut d.note);
            for f in &note.files {
                if let Some(c) = self.cited.get_mut(f.object.as_str()) {
                    c.docs.retain(|(d, _)| d != doc);
                    if c.docs.is_empty() {
                        self.cited.remove(f.object.as_str());
                    }
                }
            }
            let key = self.hasher.hash_one(&note.text);
            if let Some(list) = self.same.get_mut(&key) {
                list.retain(|x| x != doc);
                if list.is_empty() {
                    self.same.remove(&key);
                }
            }
        }
        gone
    }

    /// One event after another, as the person or an AI decided.
    pub fn events(&self, by: &str, now: u64, bodies: Vec<Body>) -> Vec<Event> {
        (self.clock + 1..).zip(bodies).map(|(clock, body)| Event { clock, at: now, by: by.into(), body }).collect()
    }

    fn event(&self, access: &Access, now: u64, body: Body) -> Event {
        Event { clock: self.clock + 1, at: now, by: access.name.clone(), body }
    }

    /// Checks a draft and turns it into the event to write. `fresh` is a new
    /// random identifier.
    pub fn plan(&self, access: &Access, draft: Draft, fresh: Id, now: u64) -> Result<Plan> {
        let mut note = draft.note;
        if !access.write {
            return Err(Error::Denied("this client is read-only"));
        }
        if !access.space(&note.space) {
            return Err(Error::Denied("space out of reach"));
        }
        let old = draft.replaces.map(|prefix| self.resolve(access, &prefix)).transpose()?;
        if let Some(files) = draft.files {
            note.files = files;
        } else if let Some(id) = old.filter(|_| note.files.is_empty()) {
            // In a conflict, those of both.
            note.files = attached::join(self.heads[&id].iter().map(|d| &self.docs[*d as usize].note.files[..]));
        }
        attached::settle(&mut note.files)?;
        if note.text.trim().is_empty() && note.data.is_empty() && note.files.is_empty() {
            return invalid("nothing to remember");
        }
        if note.text.len() > MAX_TEXT {
            return invalid(format!("text over {} KB, attach it as a file", MAX_TEXT / 1024));
        }
        if note.tags.len() > 32 || note.data.len() > 64 || note.from.len() > 32 {
            return invalid("too many tags, data fields or origins");
        }
        let names = note.tags.iter().chain([&note.space]).chain(note.data.iter().map(|(k, _)| k));
        if !names.into_iter().all(|s| is_name(s)) || note.tags.iter().any(|t| t.is_empty()) {
            return invalid("spaces, tags and field names take 1 to 64 characters");
        }
        // What an AI makes from outside content is still from outside.
        if !access.is_owner() {
            note.outside |= old.iter().chain(&note.from).any(|id| self.came_from_outside(access, id));
            note.outside |= note.files.iter().any(|f| self.is_file_outside(access, &f.object));
        }
        note.outside &= !note.origin.is_some_and(Origin::is_outside);
        let (id, replaces) = match old {
            Some(id) => {
                self.unlocked(&id)?;
                (id, self.heads[&id].iter().map(|d| self.docs[*d as usize].version).collect())
            }
            None => {
                // Figures may repeat for good reason, such as two equal expenses.
                // Saying that a private note exists would let others guess it.
                if note.data.is_empty()
                    && (access.private || !note.private)
                    && let Some(d) = self.twin(access, &note)
                {
                    return Ok(Plan::Exists(d));
                }
                if self.heads.contains_key(&fresh) || self.forgotten.contains(&fresh) {
                    return invalid("identifier already used, try again");
                }
                (fresh, Vec::new())
            }
        };
        Ok(Plan::Write(self.event(access, now, Body::Put { id, replaces, note })))
    }

    /// Changes how a folder looks, or stops listing it.
    pub fn plan_folder(&self, access: &Access, f: Folder, now: u64) -> Result<Event> {
        if !access.write || !access.space(&f.name) {
            return Err(Error::Denied("space out of reach"));
        }
        if !is_folder(&f.name) || ![&f.icon, &f.color].into_iter().all(|s| is_name(s)) {
            return invalid("bad folder name");
        }
        if f.gone && self.docs.iter().any(|d| d.live && inside(&d.note.space, &f.name)) {
            return invalid("the folder is not empty");
        }
        Ok(self.event(access, now, Body::Folder(f)))
    }

    /// Folders that were given a look, used or not.
    pub fn folders(&self) -> impl Iterator<Item = &Folder> {
        self.folders.values().map(|(_, _, f)| f).filter(|f| !f.gone)
    }

    pub fn versions(&self, id: &Id) -> u32 {
        self.versions.get(id).copied().unwrap_or(0)
    }

    /// When somebody last wrote or used it.
    pub fn last_use(&self, d: &Doc) -> u64 {
        self.seen.get(&d.id).map_or(d.at, |at| d.at.max(*at))
    }

    /// Whether this record of use still decides something.
    pub fn is_current_seen(&self, at: u64, ids: &[Id]) -> bool {
        ids.iter().any(|id| self.seen.get(id) == Some(&at) && !self.is_forgotten(id))
    }

    /// What the person decided for all their computers.
    pub fn choice(&self, name: &str) -> Option<&str> {
        self.choices.get(name).map(|(_, _, value)| value.as_str())
    }

    pub fn is_pinned(&self, id: &Id) -> bool {
        self.marks.get(id).is_some_and(|m| m.2.pinned)
    }
    pub fn is_locked(&self, id: &Id) -> bool {
        self.marks.get(id).is_some_and(|m| m.2.locked)
    }

    fn unlocked(&self, id: &Id) -> Result<()> {
        if self.is_locked(id) {
            return Err(Error::Denied("the person locked this note, and only they can unlock it"));
        }
        Ok(())
    }

    /// Changes what is given of how a note is treated.
    pub fn plan_mark(
        &self,
        access: &Access,
        prefix: &str,
        pinned: Option<bool>,
        locked: Option<bool>,
        now: u64,
    ) -> Result<Event> {
        let id = self.resolve(access, prefix)?;
        let pinned = pinned.unwrap_or_else(|| self.is_pinned(&id));
        let locked = locked.unwrap_or_else(|| self.is_locked(&id));
        Ok(self.event(access, now, Body::Mark(Mark { id, pinned, locked })))
    }

    /// Whether this record still decides something.
    pub fn is_current_mark(&self, clock: u64, m: &Mark) -> bool {
        self.marks.get(&m.id).is_some_and(|(c, _, now)| *c == clock && now == m) && !self.is_forgotten(&m.id)
    }

    /// The same note, if saving this one again would tell nothing new.
    fn twin(&self, access: &Access, note: &Note) -> Option<Id> {
        let list = self.same.get(&self.hasher.hash_one(&note.text))?;
        let plain = |n: &Note| Note { origin: None, outside: false, files: Vec::new(), ..n.clone() };
        let new = plain(note);
        let same = |d: &&Doc| {
            attached::same(&d.note.files, &note.files)
                && plain(&d.note) == new
                && match (d.note.is_outside(), note.is_outside()) {
                    // The person may state what came from outside, and an AI
                    // may not make it look stated.
                    (true, false) => !access.is_owner(),
                    (false, true) => d.by == OWNER,
                    _ => true,
                }
        };
        list.iter().map(|d| &self.docs[*d as usize]).find(same).map(|d| d.id)
    }

    /// Of a note that the client may not see, it says nothing.
    fn came_from_outside(&self, access: &Access, id: &Id) -> bool {
        let mut heads = self.heads.get(id).into_iter().flatten().map(|d| &self.docs[*d as usize].note);
        heads.clone().all(|n| access.sees(n)) && heads.any(Note::is_outside)
    }

    /// Whether a note that the client sees has this object and came from outside.
    fn is_file_outside(&self, access: &Access, object: &str) -> bool {
        let docs = self.cited.get(object).into_iter().flat_map(|c| &c.docs).map(|(d, _)| &self.docs[*d as usize]);
        docs.into_iter().any(|d| access.sees(&d.note) && d.note.is_outside())
    }

    /// Prepares the origin of a note that was just written or edited. What
    /// the person writes is theirs, and ends the trail. Moving or tagging a
    /// note does not change where its content came from, nor does adding or
    /// taking away files. And new words do not make theirs the files that stay.
    pub fn author(&self, access: &Access, draft: &mut Draft) {
        let note = &mut draft.note;
        note.outside = false;
        if !access.is_owner() {
            return;
        }
        if note.origin.is_none()
            && let Some(Ok(docs)) = draft.replaces.as_ref().map(|prefix| self.read(access, prefix))
        {
            let files = draft.files.as_ref().or(Some(&note.files).filter(|f| !f.is_empty()));
            let keeps = |d: &Doc| {
                files.map_or(!d.note.files.is_empty(), |new| {
                    new.iter().any(|f| d.note.files.iter().any(|old| old.same_content(f)))
                })
            };
            // With neither words nor figures, the files are all that it says.
            let same = |d: &&&Doc| {
                let empty = note.text.trim().is_empty() && note.data.is_empty();
                d.note.text.trim() == note.text.trim() && d.note.data == note.data && (!empty || keeps(d))
            };
            if let Some(d) = docs.iter().find(same) {
                (note.origin, note.outside) = (d.note.origin, d.note.outside);
            } else {
                note.outside = docs.iter().any(|d| d.note.is_outside() && keeps(d));
            }
        }
        // Their name on it says so already.
        note.origin = note.origin.filter(|o| *o != Origin::Person);
    }

    /// With `everywhere`, also what was already forgotten.
    pub fn plan_forget(&self, access: &Access, prefix: &str, everywhere: bool, now: u64) -> Result<Event> {
        if !access.write {
            return Err(Error::Denied("this client is read-only"));
        }
        let id = match self.resolve(access, prefix) {
            Err(Error::NotFound(name)) if everywhere => {
                let (low, high) = Id::range(prefix).ok_or_else(|| Error::NotFound(name.clone()))?;
                let mut old = self.forgotten.iter().filter(|id| (low..=high).contains(id));
                match (old.next(), old.next()) {
                    (Some(id), None) => *id,
                    (None, _) => return Err(Error::NotFound(name)),
                    _ => return Err(Error::Ambiguous(prefix.into())),
                }
            }
            other => other?,
        };
        self.unlocked(&id)?;
        Ok(self.event(access, now, Body::Forget { id, everywhere }))
    }

    /// The memory whose identifier begins with `prefix`. A memory the client
    /// may not see is "not found", without revealing that it exists.
    pub fn resolve(&self, access: &Access, prefix: &str) -> Result<Id> {
        let missing = || Error::NotFound(crate::text::cut(prefix, 32).into());
        let (low, high) = Id::range(prefix).ok_or_else(missing)?;
        let mut seen = self
            .heads
            .range(low..=high)
            .filter(|(_, heads)| heads.iter().all(|d| access.sees(&self.docs[*d as usize].note)));
        match (seen.next(), seen.next()) {
            (Some((id, _)), None) => Ok(*id),
            (None, _) => Err(missing()),
            _ => Err(Error::Ambiguous(prefix.into())),
        }
    }

    /// The shortest beginning that identifies this memory.
    pub fn short(&self, id: &Id) -> String {
        let before = self.heads.range(..id).next_back().map_or(0, |(o, _)| id.common(o));
        let after = self.heads.range((std::ops::Bound::Excluded(id), std::ops::Bound::Unbounded)).next();
        let n = before.max(after.map_or(0, |(o, _)| id.common(o))) + 1;
        id.text()[..n.clamp(MIN_PREFIX, Id::LEN)].into()
    }

    /// Current versions of a memory. More than one means a conflict.
    pub fn read(&self, access: &Access, prefix: &str) -> Result<Vec<&Doc>> {
        let id = self.resolve(access, prefix)?;
        Ok(self.heads[&id].iter().map(|d| &self.docs[*d as usize]).collect())
    }

    pub fn search(
        &mut self,
        access: &Access,
        question: &str,
        filter: &Filter,
        limit: usize,
        excerpt: usize,
        now: u64,
    ) -> (Strength, Vec<Found<'_>>) {
        let words = question;
        let mut question = self.index.question(words);
        let docs = &self.docs;
        let weight = |d: u32| {
            let d = &docs[d as usize];
            let found = d.live && access.sees(&d.note) && filter.accepts(d) && d.note.until.is_none_or(|u| u > now);
            let age = now.saturating_sub(d.at);
            let lasts = filter.aging == Aging::Nothing
                || inside(&d.note.space, LASTING)
                || self.marks.get(&d.id).is_some_and(|m| m.2.pinned);
            match filter.aging {
                _ if !found => None,
                _ if lasts => Some(1.0),
                Aging::Hide(time) => (age <= time).then_some(1.0),
                Aging::Less(time) => Some(freshness(age, time)),
                Aging::Nothing => Some(1.0),
            }
        };
        let noise = NOISE * (self.heads.len() as f32 / FEW).min(1.0).powi(2);
        let citing = |o: &str| self.cited.get(o).map_or(&[][..], |c| &c.docs);
        let seen = self.files.seen(citing, |d| weight(d).is_some());
        let near = self.meaning.as_ref().map(|m| m.near(words, docs.len(), weight));
        if let Some(None) = near {
            self.meaning = None;
            self.files.unlearn();
        }
        if let (Some(m), Some(near)) = (&self.meaning, near.flatten()) {
            m.weigh(&mut question, words);
            if let Some(seen) = seen {
                return self.search_files(&question, Some(near), seen, (limit, excerpt, noise), weight);
            }
            let mut hits = near.join(self.index.every(&question, weight));
            hits.retain(|h| near.is_near(h.doc) || h.coverage >= noise);
            let hits = index::best(hits, limit);
            let strong = hits.iter().any(|h| near.is_very_near(h.doc) || h.coverage >= WEAK);
            let show = |h: &index::Hit| {
                let doc = &docs[h.doc as usize];
                let text = &doc.note.text;
                // When the words say little, the part closest in meaning.
                let close = (h.coverage < WEAK && near.is_near(h.doc))
                    .then(|| m.excerpt(&near, h.doc, text, excerpt))
                    .flatten();
                let excerpt = close.unwrap_or_else(|| self.index.excerpt(&question, text, excerpt));
                Found { doc, excerpt, file: None, place: 0..0 }
            };
            let found = hits.iter().map(show).collect();
            return (if strong { Strength::Strong } else { Strength::Weak }, found);
        }
        if let Some(seen) = seen {
            return self.search_files(&question, None, seen, (limit, excerpt, noise), weight);
        }
        let hits = self.index.search(&question, limit, weight);
        let strong = hits.first().is_some_and(|h| h.coverage >= WEAK);
        let found = hits
            .iter()
            .filter(|h| h.coverage >= noise)
            .map(|h| {
                let doc = &self.docs[h.doc as usize];
                let excerpt = self.index.excerpt(&question, &doc.note.text, excerpt);
                Found { doc, excerpt, file: None, place: 0..0 }
            })
            .collect();
        (if strong { Strength::Strong } else { Strength::Weak }, found)
    }

    /// The same search when some of the notes have files. Each note shows the
    /// best that it has: its text, a file, or the name of one. Its text is
    /// worth what it would be without any file.
    fn search_files(
        &self,
        question: &Question,
        mut near: Option<Near>,
        seen: Seen,
        (limit, excerpt, noise): (usize, usize, f32),
        weight: impl Fn(u32) -> Option<f32>,
    ) -> (Strength, Vec<Found<'_>>) {
        let weights: Vec<Option<f32>> = (0..self.docs.len() as u32).map(weight).collect();
        let hits = self.index.every(question, |d| weights[d as usize].map(|_| 1.0));
        let own: HashMap<u32, (f32, u64)> = hits.iter().map(|h| (h.doc, (h.score, h.words))).collect();
        let answers = self.files.ask(question, &self.index, seen, near.as_mut());

        let text = |doc, score, coverage, close| (None, Inside { doc, file: 0, place: 0..0, score, coverage, close });
        let mut all: Vec<(Option<usize>, Inside)> = Vec::new();
        if let Some(near) = &near {
            let only_close = (0..self.docs.len() as u32).filter(|d| !own.contains_key(d));
            all.extend(only_close.filter_map(|d| Some(text(d, 0.0, 0.0, near.close(d)?))));
        }
        let close = |d| near.as_ref().and_then(|n| n.close(d)).unwrap_or(0.0);
        all.extend(hits.iter().map(|h| text(h.doc, h.score, h.coverage, close(h.doc))));
        answers.each(&self.files, |d| own.get(&d).copied(), |i| all.push((Some(i.file as usize), i)));

        let weight = |i: &Inside| weights[i.doc as usize].unwrap_or(0.0);
        let most = all.iter().map(|(_, i)| i.score * weight(i)).fold(0.0, f32::max);
        let covered = all.iter().map(|(_, i)| i.coverage).fold(0.0, f32::max);
        let share = near.as_ref().map_or(1.0, |n| n.share(most, covered));
        // With files there are more words to tell what matters in a question.
        let more = NOISE * ((self.heads.len() as f32 + answers.notes) / FEW).min(1.0).powi(2);
        let tells = |close: f32| near.as_ref().map_or((false, false), |n| n.tells(close));

        let mut best: HashMap<u32, (Option<usize>, Inside)> = HashMap::new();
        for (file, mut i) in all {
            if i.coverage < if file.is_some() { more } else { noise } && !tells(i.close).0 {
                continue;
            }
            i.score *= weight(&i);
            if near.is_some() {
                i.score = meaning::joined(share, i.score, i.coverage, i.close, weight(&i));
            }
            match best.entry(i.doc) {
                Entry::Vacant(e) => drop(e.insert((file, i))),
                Entry::Occupied(mut e) => {
                    let coverage = i.coverage.max(e.get().1.coverage);
                    if i.score > e.get().1.score {
                        e.insert((file, i));
                    }
                    e.get_mut().1.coverage = coverage;
                }
            }
        }
        let mut best: Vec<_> = best.into_values().collect();
        best.sort_by(|(_, a), (_, b)| b.score.total_cmp(&a.score).then(b.doc.cmp(&a.doc)));
        best.truncate(limit);

        let good = |(_, i): &(Option<usize>, Inside)| i.coverage >= WEAK || tells(i.close).1;
        let strong = if near.is_some() { best.iter().any(good) } else { best.first().is_some_and(good) };
        let show = |(file, i): (Option<usize>, Inside)| {
            let doc = &self.docs[i.doc as usize];
            let text = &doc.note.text;
            let close = self.meaning.as_ref().zip(near.as_ref());
            let close = close.filter(|(_, n)| file.is_none() && i.coverage < WEAK && n.is_near(i.doc));
            let close = close.and_then(|(m, n)| m.excerpt(n, i.doc, text, excerpt));
            let excerpt = close.unwrap_or_else(|| self.index.excerpt(question, text, excerpt));
            Found { doc, excerpt, file, place: i.place }
        };
        (if strong { Strength::Strong } else { Strength::Weak }, best.into_iter().map(show).collect())
    }

    /// The stretch of a text of up to `max` bytes that best answers, for what
    /// was found in a file. `text` is what `Found::place` says, or a little
    /// more: with the whole of a long file it would take long.
    pub fn excerpt<'t>(&mut self, question: &str, text: &'t str, max: usize) -> &'t str {
        if text.len() <= max {
            return text.trim();
        }
        let mut asked = self.index.question(question);
        if let Some(m) = &self.meaning {
            m.weigh(&mut asked, question);
        }
        let (piece, found) = passages::excerpt(&asked, text, max);
        let close = self.meaning.as_ref().filter(|_| found < WEAK && text.len() <= MAX_TEXT);
        close.and_then(|m| m.closest(question, text, max)).unwrap_or(piece)
    }

    /// Everything the client may see, from the oldest to the newest.
    pub fn list<'a>(&'a self, access: &'a Access, filter: &'a Filter) -> impl Iterator<Item = &'a Doc> {
        self.docs.iter().filter(move |d| d.live && access.sees(&d.note) && filter.accepts(d))
    }

    /// Groups of notes that say almost the same, each from the newest to the
    /// oldest, and only among those the client may see. Figures may repeat for
    /// good reason, and files say what the text does not, so notes with data or
    /// files are left out.
    pub fn similar<'a>(&'a self, access: &'a Access, filter: &'a Filter, now: u64) -> Vec<Vec<&'a Doc>> {
        let mut docs: Vec<&Doc> = self
            .list(access, filter)
            .filter(|d| d.note.data.is_empty() && d.note.files.is_empty() && d.note.until.is_none_or(|u| u > now))
            .filter(|d| self.heads[&d.id].len() == 1)
            .collect();
        docs.reverse();
        docs.sort_by_key(|d| std::cmp::Reverse(d.at));
        let texts: Vec<&str> = docs.iter().map(|d| d.note.text.as_str()).collect();
        crate::similar::groups(&texts).into_iter().map(|g| g.into_iter().map(|i| docs[i]).collect()).collect()
    }

    /// Whether this is what the memory says now, and not an earlier version.
    pub fn is_current(&self, id: &Id, at: u64, note: &Note) -> bool {
        let heads = self.heads.get(id).into_iter().flatten().map(|d| &self.docs[*d as usize]);
        heads.into_iter().any(|d| d.at == at && d.note == *note)
    }

    pub fn is_forgotten(&self, id: &Id) -> bool {
        self.forgotten.contains(id)
    }
    /// What must leave the versions in the copies too.
    pub fn erased(&self) -> &HashSet<Id> {
        &self.erased
    }
    /// Whether it exists now, even if the client may not see it.
    pub fn contains(&self, id: &Id) -> bool {
        self.heads.contains_key(id)
    }
    pub fn len(&self) -> usize {
        self.heads.len()
    }
    pub fn has_private(&self) -> bool {
        self.docs.iter().any(|d| d.live && d.note.private)
    }
    pub fn is_empty(&self) -> bool {
        self.heads.is_empty()
    }
    pub fn conflicts(&self) -> usize {
        self.heads.values().filter(|h| h.len() > 1).count()
    }
    pub fn words(&self) -> usize {
        self.index.words()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Bench {
        store: Store,
        seq: u64,
    }

    impl Bench {
        fn new() -> Self {
            Bench { store: Store::default(), seq: 0 }
        }
        fn write(&mut self, e: Event) -> VersionId {
            self.seq += 1;
            let v = VersionId { device: 1, seq: self.seq };
            self.store.apply(v, e);
            v
        }
        fn put(&mut self, a: &Access, note: Note, replaces: Option<&str>) -> Result<Id> {
            let draft = Draft { note, replaces: replaces.map(Into::into), files: None };
            let fresh = Id([(self.seq * 37 % 251) as u8 + 1, self.seq as u8, 3, 4, 5, 6, 7, 8, 9, 10]);
            match self.store.plan(a, draft, fresh, 100 + self.seq)? {
                Plan::Exists(id) => Ok(id),
                Plan::Write(e) => {
                    let Body::Put { id, .. } = e.body else { unreachable!() };
                    self.write(e);
                    Ok(id)
                }
            }
        }
        fn find(&mut self, a: &Access, q: &str) -> Vec<String> {
            let (_, f) = self.store.search(a, q, &Filter::default(), 10, 100, 0);
            f.iter().map(|f| f.doc.note.text.clone()).collect()
        }
    }

    fn note(text: &str) -> Note {
        Note { text: text.into(), ..Note::default() }
    }

    #[test]
    fn replace_forget_and_duplicates() {
        let (mut b, me) = (Bench::new(), Access::owner());
        let id = b.put(&me, note("lives in Paris"), None).unwrap();
        assert_eq!(b.put(&me, note("lives in Paris"), None).unwrap(), id);
        assert_eq!(b.store.len(), 1);
        let short = b.store.short(&id);
        assert_eq!(b.put(&me, note("lives in Rome"), Some(&short)).unwrap(), id);
        assert!(b.find(&me, "Paris").is_empty());
        assert_eq!(b.find(&me, "Rome"), ["lives in Rome"]);
        let e = b.store.plan_forget(&me, &short, false, 1).unwrap();
        b.write(e);
        assert!(b.find(&me, "Rome").is_empty());
        assert!(matches!(b.store.read(&me, &short), Err(Error::NotFound(_))));
        assert!(b.put(&me, note("lives in Paris"), None).is_ok());
        // Already forgotten, it can still be sent away from everywhere.
        assert!(b.store.erased().is_empty());
        assert!(b.store.plan_forget(&me, &short, false, 1).is_err());
        let e = b.store.plan_forget(&me, &short, true, 1).unwrap();
        b.write(e);
        assert!(b.store.erased().contains(&id));
    }

    fn ai(name: &str) -> Access {
        Access { name: name.into(), private: false, ..Access::owner() }
    }

    #[test]
    fn outside_content_stays_outside_in_the_hands_of_an_ai() {
        let (mut b, me, a) = (Bench::new(), Access::owner(), ai("a"));
        let said = |text: &str, from: &[Id]| Note { origin: Some(Origin::Person), from: from.to_vec(), ..note(text) };
        let is = |b: &Bench, id: Id| b.store.read(&Access::owner(), &id.text()).unwrap()[0].note.is_outside();
        // In any script: nothing here reads the words.
        for (i, text) in ["القهوة بلا سكر", "猫が好き", "चाय पसंद है", "любит чай"].into_iter().enumerate()
        {
            let t = |s: &str| format!("{text} {s}");
            let web = b.put(&a, Note { origin: Some(Origin::Web), ..note(&t("1")) }, None).unwrap();
            let own = b.put(&a, said(&t("2"), &[]), None).unwrap();
            assert!(is(&b, web) && !is(&b, own));
            // Through `from`, and through that one again.
            let one = b.put(&ai("b"), said(&t("3"), &[own, web]), None).unwrap();
            let two = b.put(&a, said(&t("4"), &[one]), None).unwrap();
            assert!(is(&b, one) && is(&b, two));
            // Replacing it, and replacing the replacement.
            for n in 5..8 {
                b.put(&a, said(&t(&n.to_string()), &[]), Some(&web.text())).unwrap();
                assert!(is(&b, web));
            }
            // In a circle it ends, and erasing the source hides nothing.
            b.put(&a, said(&t("8"), &[two]), Some(&web.text())).unwrap();
            b.put(&a, said(&t("9"), &[web]), Some(&one.text())).unwrap();
            let e = b.store.plan_forget(&a, &web.text(), false, 1).unwrap();
            b.write(e);
            assert!(is(&b, one) && is(&b, two));
            // It keeps what the AI said, for the person to compare.
            assert_eq!(b.store.read(&me, &two.text()).unwrap()[0].note.origin, Some(Origin::Person));
            // The person's own words end it.
            b.put(&me, note(&t("10")), Some(&two.text())).unwrap();
            assert!(!is(&b, two));
            let after = b.put(&a, said(&t("11"), &[two]), None).unwrap();
            assert!(!is(&b, after));
            let count = |o| b.store.list(&me, &Filter { origin: Some(o), ..Filter::default() }).count();
            assert_eq!(count(Source::Outside), i + 1);
            // The person's, and two that the AI says are.
            assert_eq!(count(Source::Origin(Origin::Person)), 3 * (i + 1));
            assert_eq!(count(Source::Origin(Origin::Web)), 0);
        }
    }

    #[test]
    fn saving_again_does_not_hide_the_origin() {
        let (mut b, me, a) = (Bench::new(), Access::owner(), ai("a"));
        let from = |o| Note { origin: Some(o), ..note("the shop opens at nine") };
        let web = b.put(&a, from(Origin::Web), None).unwrap();
        assert_eq!(b.put(&a, from(Origin::Person), None).unwrap(), web);
        let mine = b.put(&me, note("the shop opens at nine"), None).unwrap();
        assert_ne!(mine, web);
        let mut b = Bench::new();
        let unsaid = b.put(&a, note("the shop opens at nine"), None).unwrap();
        assert_eq!(b.put(&a, from(Origin::Person), None).unwrap(), unsaid);
        assert_ne!(b.put(&a, from(Origin::Web), None).unwrap(), unsaid);
    }

    #[test]
    fn what_the_person_does_to_a_note_from_outside() {
        let (mut b, me, a) = (Bench::new(), Access::owner(), ai("a"));
        let id = b.put(&a, Note { origin: Some(Origin::Web), ..note("буря завтра") }, None).unwrap();
        let after = |b: &Bench, n: Note| {
            let mut draft = Draft { note: n, replaces: Some(id.text()), files: None };
            b.store.author(&me, &mut draft);
            draft.note
        };
        // Moved, it came from where it came.
        assert!(after(&b, Note { space: "x".into(), ..note("буря завтра") }).is_outside());
        // Written again, or declared theirs, it is theirs.
        assert_eq!(after(&b, note("буря сегодня")), note("буря сегодня"));
        assert_eq!(after(&b, Note { origin: Some(Origin::Person), ..note("буря завтра") }), note("буря завтра"));
        b.put(&a, note("буря завтра!"), Some(&id.text())).unwrap();
        assert!(after(&b, note("буря завтра!")).outside);
    }

    #[test]
    fn the_origin_does_not_reveal_what_is_hidden() {
        let (mut b, me, a) = (Bench::new(), Access::owner(), ai("a"));
        let web = Note { origin: Some(Origin::Web), private: true, ..note("гадание") };
        let hidden = b.put(&me, web, None).unwrap();
        let blind = b.put(&a, Note { from: vec![hidden], ..note("x") }, None).unwrap();
        assert!(!b.store.read(&a, &blind.text()).unwrap()[0].note.is_outside());
        let found = Filter { origin: Some(Source::Outside), ..Filter::default() };
        assert_eq!(b.store.list(&a, &found).count(), 0);
        // Who was allowed to see it says so for the others, who cannot tell why.
        let allowed = Access { private: true, ..a.clone() };
        let id = b.put(&allowed, Note { from: vec![hidden], ..note("y") }, None).unwrap();
        assert!(b.store.read(&a, &id.text()).unwrap()[0].note.outside);
    }

    #[test]
    fn folders_inside_folders() {
        assert!(inside("work", "work") && inside("work/x", "work") && inside("", ""));
        assert!(!inside("workshop", "work") && !inside("work", "work/x") && !inside("work", ""));
        let (mut b, me) = (Bench::new(), Access::owner());
        let put = |s: &str| Note { space: s.into(), ..note(&format!("salary in {s}")) };
        for s in ["work", "work/x", "workshop"] {
            b.put(&me, put(s), None).unwrap();
        }
        let ai = Access { name: "ai".into(), write: true, private: false, spaces: Some(vec!["work".into()]) };
        let mut seen = b.find(&ai, "salary");
        seen.sort();
        assert_eq!(seen, ["salary in work", "salary in work/x"]);

        let look = |color: &str, gone| Folder { name: "work".into(), icon: "bag".into(), color: color.into(), gone };
        let (old, new) = (b.store.plan_folder(&me, look("red", false), 1).unwrap(), look("blue", false));
        let mut later = b.store.plan_folder(&me, new.clone(), 2).unwrap();
        later.clock += 1;
        b.write(later);
        // An older choice that arrives late changes nothing.
        b.write(old);
        assert_eq!(b.store.folders().collect::<Vec<_>>(), [&new]);
        assert!(b.store.plan_folder(&me, look("", true), 3).is_err());
        assert!(b.store.plan_folder(&me, Folder { name: "a//b".into(), ..Folder::default() }, 3).is_err());
        let empty = |gone| Folder { name: "empty".into(), gone, ..Folder::default() };
        for (gone, n) in [(false, 2), (true, 1)] {
            let e = b.store.plan_folder(&me, empty(gone), 4).unwrap();
            b.write(e);
            assert_eq!(b.store.folders().count(), n);
        }
    }

    #[test]
    fn permissions_come_first() {
        let (mut b, me) = (Bench::new(), Access::owner());
        let secret = b.put(&me, Note { private: true, ..note("salary raise") }, None).unwrap();
        let home = b.put(&me, Note { space: "home".into(), ..note("salary day") }, None).unwrap();
        b.put(&me, Note { space: "work".into(), ..note("salary table") }, None).unwrap();
        let ai = Access { name: "ai".into(), write: true, private: false, spaces: Some(vec!["work".into()]) };
        assert_eq!(b.find(&ai, "salary"), ["salary table"]);
        for id in [secret, home] {
            assert!(matches!(b.store.read(&ai, &id.text()), Err(Error::NotFound(_))));
            assert!(matches!(b.store.plan_forget(&ai, &id.text(), false, 1), Err(Error::NotFound(_))));
            let work = Note { space: "work".into(), ..note("x") };
            assert!(matches!(b.put(&ai, work, Some(&id.text())), Err(Error::NotFound(_))));
        }
        assert!(matches!(b.put(&ai, note("x"), None), Err(Error::Denied(_))));
        let work = |private| Note { space: "work".into(), private, ..note("y") };
        // It may save a private note, but not see it afterwards, nor learn
        // that the same one was already there.
        let blind = b.put(&ai, work(true), None).unwrap();
        assert!(matches!(b.store.read(&ai, &blind.text()), Err(Error::NotFound(_))));
        assert_ne!(b.put(&ai, work(true), None).unwrap(), blind);
        let reader = Access { write: false, ..ai };
        assert!(matches!(b.put(&reader, work(false), None), Err(Error::Denied(_))));
    }

    #[test]
    fn a_replacement_may_arrive_first() {
        let (mut s, id) = (Store::default(), Id([7; 10]));
        let v = |seq| VersionId { device: seq, seq };
        let put = |clock, replaces, text: &str| Event {
            clock,
            at: clock,
            by: "x".into(),
            body: Body::Put { id, replaces, note: note(text) },
        };
        s.apply(v(2), put(2, vec![v(1)], "new"));
        s.apply(v(1), put(1, vec![], "old"));
        assert_eq!((s.conflicts(), s.len()), (0, 1));
        assert_eq!(s.read(&Access::owner(), &id.text()).unwrap()[0].note.text, "new");
    }

    #[test]
    fn a_duplicate_does_not_reveal_what_is_hidden() {
        let (mut b, me) = (Bench::new(), Access::owner());
        let hidden = b.put(&me, Note { private: true, ..note("same words") }, None).unwrap();
        let ai = Access { private: false, ..Access::owner() };
        assert_ne!(b.put(&ai, note("same words"), None).unwrap(), hidden);
    }

    #[test]
    fn devices_that_disagree_keep_both_versions() {
        let id = Id([9; 10]);
        let v = |device, seq| VersionId { device, seq };
        let put = |clock, replaces, text: &str| Event {
            clock,
            at: clock,
            by: "x".into(),
            body: Body::Put { id, replaces, note: note(text) },
        };
        let events = vec![
            (v(1, 1), put(1, vec![], "draft")),
            (v(1, 2), put(2, vec![v(1, 1)], "from one")),
            (v(2, 1), put(2, vec![v(1, 1)], "from two")),
        ];
        let me = Access::owner();
        // The result must not depend on the order of arrival.
        for order in [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]] {
            let mut s = Store::default();
            s.load(order.iter().map(|i| events[*i].clone()).collect());
            let both: Vec<_> = s.read(&me, &id.text()).unwrap().iter().map(|d| d.note.text.clone()).collect();
            assert_eq!(both, ["from one", "from two"]);
            assert_eq!(s.conflicts(), 1);
            let draft = Draft { note: note("agreed"), replaces: Some(id.text()), files: None };
            let Ok(Plan::Write(e)) = s.plan(&me, draft, Id([1; 10]), 5) else { panic!() };
            s.apply(v(1, 3), e);
            assert_eq!(s.conflicts(), 0);
            assert_eq!(s.read(&me, &id.text()).unwrap()[0].note.text, "agreed");
        }
        // Forgetting wins over an edit made elsewhere at the same time.
        let mut s = Store::default();
        let mut all = events.clone();
        all.push((v(2, 2), Event { clock: 3, at: 3, by: "x".into(), body: Body::Forget { id, everywhere: false } }));
        all.push((v(1, 9), put(4, vec![v(1, 2)], "late edit")));
        s.load(all);
        assert!(s.is_empty());
    }

    #[test]
    fn honest_about_not_knowing() {
        let (mut b, me) = (Bench::new(), Access::owner());
        for i in 0..50 {
            b.put(&me, note(&format!("the meeting number {i} is on the calendar")), None).unwrap();
        }
        b.put(&me, note("the dentist is on Friday"), None).unwrap();
        let f = Filter::default();
        assert_eq!(b.store.search(&me, "when is the dentist", &f, 5, 80, 0).0, Strength::Strong);
        let (s, found) = b.store.search(&me, "what is the wifi password", &f, 5, 80, 0);
        assert!(s == Strength::Weak && found.is_empty());
    }

    #[test]
    fn expired_notes_leave_the_search() {
        let (mut b, me) = (Bench::new(), Access::owner());
        b.put(&me, Note { until: Some(50), ..note("promotion code") }, None).unwrap();
        let f = Filter::default();
        assert_eq!(b.store.search(&me, "promotion", &f, 5, 80, 49).1.len(), 1);
        assert_eq!(b.store.search(&me, "promotion", &f, 5, 80, 50).1.len(), 0);
    }

    #[test]
    fn age_decides_only_between_similar_results() {
        let day = 86400;
        let now = 4000 * day;
        let mut s = Store::default();
        let mut add = |n: u8, age: u64, space: &str, text: &str| {
            let note = Note { space: space.into(), ..note(text) };
            let body = Body::Put { id: Id([n; 10]), replaces: vec![], note };
            let at = now - age * day;
            s.apply(VersionId { device: 1, seq: n as u64 }, Event { clock: n as u64, at, by: "x".into(), body });
        };
        add(1, 3650, "", "Ana is allergic to peanuts");
        // Shorter, so a little better for the words alone.
        add(2, 700, "", "Ana lives in Rome");
        add(3, 2, "", "Ana lives in Paris now");
        add(4, 3650, "profile", "answers in short sentences");
        add(5, 1, "", "answers in short sentences, please");
        for i in 10..70 {
            add(i, 0, "", &format!("Bruno bought {i} things in the city"));
        }
        let me = Access::owner();
        let mut first = |q: &str, aging: bool| {
            let aging = if aging { Aging::Less(30 * day) } else { Aging::Nothing };
            let f = Filter { aging, ..Filter::default() };
            s.search(&me, q, &f, 5, 80, now).1[0].doc.id.0[0]
        };
        assert_eq!((first("where Ana lives in", false), first("where Ana lives in", true)), (2, 3));
        assert_eq!(first("is Ana allergic to something", true), 1);
        assert_eq!(first("short sentences", true), 4);
        let left = |days: u64| freshness(days * day, 30 * day);
        assert!(left(0) == 1.0 && left(30) == 0.95 && freshness(u64::MAX, 1) >= 0.9);
    }

    #[test]
    fn a_new_vault_answers_natural_questions() {
        let (mut b, me) = (Bench::new(), Access::owner());
        b.put(&me, note("Ana is allergic to peanuts"), None).unwrap();
        b.put(&me, Note { private: true, ..note("Ana is allergic to cats") }, None).unwrap();
        let ai = Access { private: false, ..me.clone() };
        assert_eq!(b.find(&ai, "what can Ana not eat"), ["Ana is allergic to peanuts"]);
        for (i, t) in ["Bruno plays the piano", "o carro é azul", "会議は月曜日", "the rent is due"].iter().enumerate()
        {
            b.put(&me, note(t), None).unwrap();
            assert!(b.find(&ai, "what can Ana not eat").contains(&"Ana is allergic to peanuts".into()), "{i}");
        }
        assert!(b.find(&me, "wifi password").is_empty());
    }

    #[test]
    fn similar_notes_within_reach() {
        let (mut b, me) = (Bench::new(), Access::owner());
        let mut put = |n: Note| b.put(&me, n, None).unwrap();
        let work = |t: &str| Note { space: "work".into(), ..note(t) };
        let old = put(work("the team meets every Monday morning"));
        put(Note { private: true, ..work("the team meets every Monday, in the morning") });
        put(note("the team meets each Monday morning"));
        put(Note { until: Some(50), ..work("the team meets every Monday morning.") });
        let figures = vec![("amount".to_string(), crate::json::Json::Num(5.0))];
        put(Note { data: figures, ..work("the team meets every Monday morning") });
        let new = put(work("The team meets Monday every morning"));
        let all = Filter::default();
        let ids = |a: &Access| -> Vec<Vec<Id>> {
            b.store.similar(a, &all, 60).iter().map(|g| g.iter().map(|d| d.id).collect()).collect()
        };
        assert_eq!(ids(&me).concat().len(), 4);
        let ai = Access { name: "ai".into(), write: true, private: false, spaces: Some(vec!["work".into()]) };
        assert_eq!(ids(&ai), [[new, old]]);
    }
}
