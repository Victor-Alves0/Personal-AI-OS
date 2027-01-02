//! Answers requests while the vault is open.
//!
//! Answers are plain text, as short as they can be and still be useful: an AI
//! pays for every token it reads.

use crate::model::{LOST, Opened};
use crate::profile;
use crate::record::{self, Live, field};
use crate::secrets::KEPT;
use paios_core::attached;
use paios_core::event::{self, Event};
use paios_core::json::{Json, object};
use paios_core::query::{Condition, Query, plain};
use paios_core::store::{Doc, Plan};
use paios_core::{
    Access, Aging, Body, Draft, Filter, Folder, Id, Note, Origin, Secret, Source, Store, Strength, VersionId, text,
    time,
};
use paios_vault::{Random, Record, Vault};
use std::collections::{HashMap, HashSet};
use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

type Answer = Result<String, String>;

const RESULTS: usize = 5;
const EXCERPT: usize = 160;
pub(crate) const READ_BYTES: usize = 8000;
const ROWS: usize = 20;

/// A use is written only if the last one is older than this, so that reading
/// costs nearly nothing.
const USED_AGAIN: u64 = 30 * 86400;
/// A note that nobody used for this long is erased, unless the person says
/// otherwise.
const ERASE: &str = "365d";
/// How long before that the person is told.
const NOTICE: u64 = 30 * 86400;
/// Since when each note is waiting to be erased, in the vault's folder on this
/// machine.
const WAITING: &str = "old.json";

pub struct Service {
    pub(crate) vault: Vault,
    pub(crate) store: Store,
    random: Random,
    /// Something was forgotten and is still written in this device's files.
    pub(crate) erase: bool,
    /// What the notes of an import are called here, for those that cite them.
    imported: HashMap<Id, Id>,
    pub problems: Vec<String>,
    /// What the search does with old notes.
    pub aging: Aging,
    /// Since when the person has been told that each note will be erased.
    told: HashMap<Id, u64>,
    /// Whether the search should also go by meaning.
    meaning: bool,
    /// What the current request handed over.
    seen: Vec<Id>,
}

/// A session that was kept for as long as the person wanted.
fn is_spent(n: &Note, now: u64) -> bool {
    record::is_session(n) && n.until.is_some_and(|u| u <= now)
}

/// The end of it, when it is too long, tells more.
fn project_name(project: &str) -> Json {
    let extra = project.chars().count().saturating_sub(200);
    project.chars().skip(extra).collect::<String>().into()
}

pub(crate) fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

impl Service {
    pub fn open(
        root: &Path,
        state: &Path,
        copies: &[PathBuf],
        password: &[u8],
        random: Random,
    ) -> Result<Service, paios_vault::Error> {
        let (vault, opened) = Vault::open(root, state, copies, password, random)?;
        let mut problems = opened.problems;
        let events = decode(opened.records, &mut problems);
        let wrote = |(v, e): &(VersionId, Event)| match e.body {
            Body::Put { id, .. } | Body::Skill { id, .. } | Body::Secret(Secret { id, .. })
                if v.device == vault.device() =>
            {
                Some(id)
            }
            _ => None,
        };
        let mine: Vec<Id> = events.iter().filter_map(wrote).collect();
        let (now, device) = (now(), vault.device());
        let spent = events.iter().any(|(v, e)| {
            v.device == device
                && match &e.body {
                    Body::Put { note, .. } => is_spent(note, now),
                    // With some time to spare, or it would be every day.
                    Body::Used(_) => e.at + 2 * KEPT < now,
                    _ => false,
                }
        });
        let mut store = Store::default();
        store.load(events);
        let erase = spent || mine.iter().any(|id| store.is_forgotten(id));
        let mut s = Service {
            vault,
            store,
            random,
            erase,
            imported: HashMap::new(),
            problems,
            aging: Aging::Nothing,
            seen: Vec::new(),
            told: HashMap::new(),
            meaning: false,
        };
        s.erase_forgotten();
        Ok(s)
    }

    /// Removes from this device's files what was forgotten, here or elsewhere.
    fn erase_forgotten(&mut self) {
        if !std::mem::take(&mut self.erase) {
            return;
        }
        let (store, now) = (&self.store, now());
        let result = self.vault.compact(|data| {
            let event = std::str::from_utf8(data).ok().and_then(|s| Event::decode(s).ok());
            let (at, id, note) = match event {
                Some(Event { at, body: Body::Put { id, note, .. }, .. }) => (at, id, note),
                Some(Event { body: Body::Skill { id, .. }, .. }) => return !store.is_forgotten(&id),
                Some(Event { clock, body: Body::Secret(s), .. }) => {
                    return !store.is_forgotten(&s.id) && store.secrets.is_current(clock, &s);
                }
                Some(Event { clock, body: Body::Mark(m), .. }) => return store.is_current_mark(clock, &m),
                Some(Event { at, body: Body::Seen(ids), .. }) => return store.is_current_seen(at, &ids),
                Some(Event { at, body: Body::Used(_), .. }) => return at + KEPT > now,
                Some(Event { clock, body: Body::Use(u), .. }) => return store.skills.is_current_use(clock, &u),
                // What is not understood is kept.
                _ => return true,
            };
            let earlier = record::is_session(&note) && !store.is_current(&id, at, &note);
            let spent = is_spent(&note, now) && !store.is_pinned(&id) && !store.is_locked(&id);
            !store.is_forgotten(&id) && !spent && !earlier
        });
        if let Err(e) = result {
            self.erase = true;
            self.problems.push(format!("could not erase forgotten memories yet: {e}"));
        }
    }

    pub fn is_password(&self, password: &str) -> Result<bool, String> {
        self.vault.is_password(password.as_bytes()).map_err(|e| e.to_string())
    }

    /// The same words whether or not a private note would match.
    fn nothing(&self, access: &Access) -> String {
        let mut out = String::from("nothing found");
        if !access.private && self.store.has_private() {
            out.push_str(" outside private notes");
            let _ = match access.name.as_str() {
                "owner" => write!(out, ", add --private to include them"),
                name => write!(out, ", which the person can release with: paios allow {name}"),
            };
        }
        out
    }

    /// Leaves everything in order on disk, before closing.
    pub fn finish(&mut self) {
        self.erase_forgotten();
        let _ = self.seal();
    }

    /// Signs how far this device has written, for whoever reads the copies.
    pub fn seal(&mut self) -> Result<(), String> {
        self.vault.seal(now()).map_err(|e| e.to_string())
    }

    pub fn copier(&self) -> paios_vault::Copier {
        self.vault.copier()
    }

    /// Takes in what another device wrote.
    pub fn receive(&mut self, records: Vec<Record>) {
        for r in records {
            let text = String::from_utf8(r.data).map_err(|e| e.to_string());
            match text.and_then(|t| Event::decode(&t).map_err(|e| e.to_string())) {
                Ok(e) => {
                    self.erase |= matches!(e.body, Body::Forget { .. });
                    self.store.apply(VersionId { device: r.device, seq: r.seq }, e);
                }
                Err(e) => self.problems.push(format!("record {:016x}-{}: {e}", r.device, r.seq)),
            }
        }
    }

    /// The answer, and whether it left something new in the vault about what
    /// was used.
    pub fn answer(&mut self, access: &Access, request: &Json) -> (Answer, bool) {
        self.seen.clear();
        let answer = self.run(access, request);
        let (ids, now) = (std::mem::take(&mut self.seen), now());
        if ids.is_empty() {
            return (answer, false);
        }
        let mut ids: Vec<Id> = self
            .store
            .list(access, &Filter::default())
            .filter(|d| ids.contains(&d.id) && self.store.last_use(d) + USED_AGAIN < now)
            .map(|d| d.id)
            .collect();
        ids.dedup();
        // If it fails, the answer is still good.
        let wrote = !ids.is_empty() && self.write(self.store.events("paios", now, vec![Body::Seen(ids)])).is_ok();
        (answer, wrote)
    }

    pub(crate) fn run(&mut self, access: &Access, request: &Json) -> Answer {
        if let Some(answer) = self.about_skills(access, request) {
            return answer;
        }
        match request.get("op").and_then(Json::str).unwrap_or("") {
            "remember" => self.remember(access, request),
            // Some AIs search for nothing to see what there is.
            "search" if request.get("text").and_then(Json::str).is_some_and(|t| t.trim().is_empty()) => {
                self.query(access, request)
            }
            "search" => self.search(access, request),
            "read" => self.read(access, request),
            "query" => self.query(access, request),
            "forget" => self.forget(access, request),
            "history" => self.history(access, request),
            "revert" => self.revert(access, request),
            "import" => self.import(access, request),
            "export" => self.export(access, request),
            "notes" => self.notes(access, request),
            "revisions" => self.revisions(access, request),
            "folder" => self.folder(access, request),
            "mark" => self.mark(access, request),
            "old" => Ok(self.old(access)),
            "seen" => {
                let id = self.store.resolve(access, need(request, "id")?).map_err(|e| e.to_string())?;
                self.seen.push(id);
                Ok(String::new())
            }
            "choose" => self.choose(request),
            "profile" => Ok(self.profile(access, need(request, "project")?).unwrap_or_default()),
            "status" => Ok(self.status()),
            other => Err(format!("unknown operation {other}")),
        }
    }

    pub(crate) fn write(&mut self, events: Vec<Event>) -> Result<(), String> {
        let records: Vec<Vec<u8>> = events.iter().map(|e| e.encode().into_bytes()).collect();
        // First on disk, only then in memory.
        let first = self.vault.append(&records).map_err(|e| format!("not saved: {e}"))?;
        for (i, e) in events.into_iter().enumerate() {
            self.store.apply(VersionId { device: self.vault.device(), seq: first + i as u64 }, e);
        }
        Ok(())
    }

    pub(crate) fn fresh(&self) -> Result<Id, String> {
        let mut id = [0; 10];
        (self.random)(&mut id).map_err(|e| e.to_string())?;
        Ok(Id(id))
    }

    fn remember(&mut self, access: &Access, r: &Json) -> Answer {
        no_files(r)?;
        // The beginning of each identifier is enough.
        let from = list(r, "from")?;
        let from = from.iter().map(|id| self.store.resolve(access, id).map_err(|e| e.to_string()));
        let from = from.collect::<Result<Vec<_>, _>>()?;
        let fields = r.obj().unwrap_or(&[]).iter().filter(|(k, _)| k != "from").cloned().collect();
        let mut note = event::note_from(&Json::Obj(fields)).map_err(|e| e.to_string())?;
        note.from = from;
        let replaces = r.get("replaces").and_then(Json::str).map(String::from);
        if let Some(ids) = replaces.as_ref().filter(|ids| ids.contains([',', ' '])) {
            return self.join(access, ids, note);
        }
        let mut draft = Draft { note, replaces, files: None };
        self.store.author(access, &mut draft);
        let plan = self.store.plan(access, draft, self.fresh()?, now());
        match plan.map_err(|e| e.to_string())? {
            Plan::Exists(id) => Ok(format!("already saved {}", self.store.short(&id))),
            Plan::Write(e) => {
                let Body::Put { id, .. } = e.body else { unreachable!("a draft is always a put") };
                self.write(vec![e])?;
                Ok(format!("saved {}", self.store.short(&id)))
            }
        }
    }

    /// The first note takes the place of the others, which leave the search and
    /// can still be read. What `new` does not say stays as it was.
    fn join(&mut self, access: &Access, ids: &str, mut new: Note) -> Answer {
        let now = now();
        let mut all: Vec<(Id, Note)> = Vec::new();
        for prefix in ids.split([',', ' ']).filter(|s| !s.is_empty()) {
            let docs = self.store.read(access, prefix).map_err(|e| e.to_string())?;
            let [d] = docs[..] else { return Err(format!("{prefix} is in conflict, solve it first")) };
            if !d.note.data.is_empty() {
                return Err(format!("{prefix} has data, and only notes without it can be joined"));
            }
            if !all.iter().any(|(id, _)| *id == d.id) {
                all.push((d.id, d.note.clone()));
            }
        }
        if all.len() < 2 {
            return Err("joining takes two notes or more".into());
        }
        let first = &all[0].1;
        for (mine, old) in [(&mut new.text, &first.text), (&mut new.space, &first.space)] {
            if mine.trim().is_empty() {
                mine.clone_from(old);
            }
        }
        if new.tags.is_empty() {
            new.tags = all.iter().flat_map(|(_, n)| n.tags.clone()).collect();
            new.tags.sort();
            new.tags.dedup();
        }
        new.private |= all.iter().any(|(_, n)| n.private);
        // What still holds in one of them must not end with another.
        let valid = all.iter().map(|(_, n)| n.until).filter(|u| u.is_none_or(|u| u > now));
        new.until = new.until.or_else(|| valid.max_by_key(|u| u.unwrap_or(u64::MAX)).flatten());
        for id in first.from.iter().copied().chain(all[1..].iter().map(|(id, _)| *id)) {
            if !new.from.contains(&id) && id != all[0].0 {
                new.from.push(id);
            }
        }
        new.files = attached::join(all.iter().map(|(_, n)| &n.files[..]).chain([&new.files[..]]));
        let notes = std::iter::once((all[0].0, new))
            .chain(all.drain(1..).map(|(id, n)| (id, Note { until: Some(n.until.map_or(now, |u| u.min(now))), ..n })));
        let mut events = Vec::new();
        for (i, (id, mut note)) in notes.enumerate() {
            // What was said of the others was said by who wrote them.
            note.origin = note.origin.filter(|_| i == 0);
            let mut draft = Draft::exact(note, Some(id.text()));
            self.store.author(access, &mut draft);
            let Plan::Write(e) = self.store.plan(access, draft, id, now).map_err(|e| e.to_string())? else {
                unreachable!("a replacement is always written")
            };
            events.push(e);
        }
        let Body::Put { id, .. } = events[0].body else { unreachable!("a draft is always a put") };
        // The joined one first: an interruption may only leave too much.
        self.write(events)?;
        Ok(format!("joined in {}", self.store.short(&id)))
    }

    /// Notes that say almost the same, a group at a time.
    fn similar(&self, access: &Access, r: &Json) -> Answer {
        if !list(r, "where")?.is_empty() || r.get("sum").is_some_and(|s| *s != Json::Null) {
            return Err("by similar takes no where nor sum".into());
        }
        let filter = filter(r)?;
        let groups = self.store.similar(access, &filter, now());
        if groups.is_empty() {
            return Ok(self.nothing(access));
        }
        if r.get("count").and_then(Json::bool) == Some(true) {
            return Ok(groups.len().to_string());
        }
        let limit = number(r, "limit")?.unwrap_or(ROWS).clamp(1, 1000);
        let (mut shown, mut rows) = (Vec::new(), 0);
        for g in &groups {
            // A group is shown whole, for nobody to join part of it unaware.
            rows += g.len();
            if rows > limit && !shown.is_empty() {
                break;
            }
            let row = |d: &&Doc| {
                let excerpt = text::cut(&d.note.text, EXCERPT);
                format!("{} {}", self.store.short(&d.id), line(d.at, &d.note, excerpt, filter.space.is_none()))
            };
            shown.push(g.iter().map(row).collect::<Vec<_>>().join("\n"));
        }
        if groups.len() > shown.len() {
            shown.push(format!("[{} more]", groups.len() - shown.len()));
        }
        Ok(shown.join("\n\n"))
    }

    pub fn save_session(&mut self, access: &Access, l: &mut Live, keep: Duration) -> Result<(), String> {
        // Its own note, even if it became private meanwhile.
        let access = &Access { private: true, ..access.clone() };
        if let Some(id) = &l.note {
            l.private |= self.store.read(access, id).map_err(|e| e.to_string())?.iter().any(|d| d.note.private);
        }
        let data = vec![
            ("began".into(), l.began.into()),
            ("project".into(), project_name(&l.project)),
            ("session".into(), l.session.as_str().into()),
        ];
        let until = (keep != crate::settings::NEVER).then(|| now().saturating_add(keep.as_secs()));
        let note = Note { text: l.text(), space: l.space(), data, until, private: l.private, ..Note::default() };
        let plan = self.store.plan(access, Draft::exact(note, l.note.clone()), self.fresh()?, now());
        let Plan::Write(mut e) = plan.map_err(|e| e.to_string())? else { unreachable!("it has data") };
        let Body::Put { id, replaces, .. } = &mut e.body else { unreachable!("a draft is always a put") };
        for v in std::mem::take(&mut l.written) {
            if !replaces.contains(&v) {
                replaces.push(v);
            }
        }
        l.written.clone_from(replaces);
        self.erase |= !l.written.is_empty();
        let id = id.text();
        self.write(vec![e])?;
        (l.note, l.changed, l.saved) = (Some(id), false, std::time::Instant::now());
        Ok(())
    }

    fn sessions<'a>(&'a self, access: &'a Access, project: &str) -> impl Iterator<Item = &'a Doc> {
        static SESSIONS: std::sync::LazyLock<Filter> =
            std::sync::LazyLock::new(|| Filter { space: Some(record::SPACE.into()), ..Filter::default() });
        let project = project_name(project);
        self.store.list(access, &SESSIONS).filter(move |d| field(&d.note, "project") == Some(&project))
    }

    /// Where the last one in this project stopped, except for this one.
    pub fn last_session(&self, access: &Access, project: &str, session: &str) -> Option<String> {
        let others =
            self.sessions(access, project).filter(|d| field(&d.note, "session").and_then(Json::str) != Some(session));
        let d = others.max_by_key(|d| d.at)?;
        let ago = now().saturating_sub(d.at);
        if ago > record::RECENT || d.note.until.is_some_and(|u| u < now()) {
            return None;
        }
        let ago = crate::session::span(Duration::from_secs(ago));
        Some(record::brief(&d.by, &ago, &self.store.short(&d.id), &d.note.text))
    }

    /// How the person likes to work. Private notes are never in it, even when
    /// released, because it is told without being asked for.
    pub fn profile(&self, access: &Access, project: &str) -> Option<String> {
        static PROFILE: std::sync::LazyLock<Filter> =
            std::sync::LazyLock::new(|| Filter { space: Some(profile::SPACE.into()), ..Filter::default() });
        let access = Access { private: false, ..access.clone() };
        let all = self.store.list(&access, &PROFILE);
        profile::tell(all.map(|d| (d, self.store.short(&d.id), d.note.text.clone() + &data(&d.note))), project, now())
    }

    /// The vault may have closed and opened in the middle of a session.
    pub fn resume_session(&self, access: &Access, l: &mut Live) {
        let same = |d: &&Doc| d.by == l.client && field(&d.note, "session").and_then(Json::str) == Some(&l.session);
        let all = Access { private: true, ..access.clone() };
        let found = self.sessions(&all, &l.project).find(same).map(|d| (d.id.text(), d.note.clone()));
        if let Some((id, note)) = found {
            l.resume(id, &note);
        }
    }

    fn forget(&mut self, access: &Access, r: &Json) -> Answer {
        let id = need(r, "id")?;
        let everywhere = r.get("everywhere").and_then(Json::bool).unwrap_or(false);
        let e = self.store.plan_forget(access, id, everywhere, now()).map_err(|e| e.to_string())?;
        self.write(vec![e])?;
        self.erase = true;
        Ok(if everywhere {
            "forgotten, also in the versions of each copy when it is next updated"
        } else {
            "forgotten"
        }
        .into())
    }

    /// After how many seconds a note is erased. Nothing means never.
    fn erase_after(&self) -> Option<u64> {
        erase_time(self.erase_choice()).ok().flatten()
    }

    pub fn erase_choice(&self) -> &str {
        self.store.choice("erase").unwrap_or(ERASE)
    }

    /// Whether this erases less than now, or the same.
    pub fn erases_less(&self, r: &Json) -> bool {
        let new = erase_time(r.get("value").and_then(Json::str).unwrap_or(""));
        new.is_ok_and(|n| n.unwrap_or(u64::MAX) >= self.erase_after().unwrap_or(u64::MAX))
    }

    fn choose(&mut self, r: &Json) -> Answer {
        let value = need(r, "value")?;
        erase_time(value)?;
        let body = Body::Choice { name: "erase".into(), value: value.into() };
        self.write(self.store.events("owner", now(), vec![body]))?;
        Ok(format!("erase {value}"))
    }

    /// When a note will be erased, if that is near. Figures keep their value,
    /// sessions have their own time, and the profile lasts.
    fn erased_on(&self, d: &Doc) -> Option<u64> {
        let end = self.store.last_use(d).saturating_add(self.erase_after()?);
        let n = &d.note;
        let stays = !n.data.is_empty()
            || !n.files.is_empty()
            || record::is_session(n)
            || paios_core::store::inside(&n.space, paios_core::store::LASTING)
            || self.store.is_pinned(&d.id)
            || self.store.is_locked(&d.id);
        if stays || end > now() + NOTICE {
            return None;
        }
        Some(end.max(self.told.get(&d.id).copied().unwrap_or_else(now) + NOTICE))
    }

    /// Erases the notes that are old and were announced for long enough. A
    /// note is only erased if it was waiting all that time, so neither an
    /// import nor a wrong clock erases anything at once.
    pub fn tidy(&mut self, dir: &Path) -> bool {
        let now = now();
        let path = dir.join(WAITING);
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        let kept = Json::parse(&text).ok().and_then(|j| j.obj().map(<[_]>::to_vec)).unwrap_or_default();
        let kept = kept.iter().filter_map(|(id, at)| Some((Id::parse(id)?, at.int()?)));
        self.told = kept.filter(|(_, at)| *at <= now).collect();
        let all = Access { private: true, ..Access::owner() };
        let waiting: Vec<(Id, u64)> =
            self.store.list(&all, &Filter::default()).filter_map(|d| self.erased_on(d).map(|on| (d.id, on))).collect();
        let (gone, left): (Vec<_>, Vec<_>) = waiting.into_iter().partition(|(_, on)| *on <= now);
        self.told = left.into_iter().map(|(id, _)| (id, self.told.get(&id).copied().unwrap_or(now))).collect();
        let mut told: Vec<_> = self.told.iter().map(|(id, at)| (id.text(), (*at).into())).collect();
        told.sort_by(|a: &(String, Json), b| a.0.cmp(&b.0));
        let new = Json::Obj(told).to_string();
        if new != text && !(text.is_empty() && self.told.is_empty()) {
            let _ = paios_vault::replace_file(&path, new.as_bytes());
        }
        if gone.is_empty() {
            return false;
        }
        let mut ids: Vec<Id> = gone.into_iter().map(|(id, _)| id).collect();
        ids.dedup();
        // The earlier versions in the copies keep them for as long as usual.
        let bodies = ids.into_iter().map(|id| Body::Forget { id, everywhere: false }).collect();
        if self.write(self.store.events("paios", now, bodies)).is_err() {
            return false;
        }
        self.erase = true;
        self.erase_forgotten();
        true
    }

    /// The notes that will be erased soon.
    fn old(&self, access: &Access) -> String {
        let all = Filter::default();
        let mut rows: Vec<(u64, String)> = self
            .store
            .list(access, &all)
            .filter_map(|d| {
                let text = line(d.at, &d.note, text::cut(&d.note.text, EXCERPT), true);
                self.erased_on(d)
                    .map(|on| (on, format!("{} until {}: {text}", self.store.short(&d.id), time::date(on))))
            })
            .collect();
        rows.sort();
        if rows.is_empty() {
            return "no note will be erased in the next 30 days".into();
        }
        rows.into_iter().map(|(_, r)| r).collect::<Vec<_>>().join("\n")
    }

    /// Pins a note, for it never to be old, or locks it against changes.
    fn mark(&mut self, access: &Access, r: &Json) -> Answer {
        let on = |k: &str| r.get(k).and_then(Json::bool);
        let (pinned, locked) = (on("pinned"), on("locked"));
        let e = self.store.plan_mark(access, need(r, "id")?, pinned, locked, now()).map_err(|e| e.to_string())?;
        self.write(vec![e])?;
        let said = [(pinned, "pinned", "not pinned"), (locked, "locked", "unlocked")];
        let said: Vec<&str> = said.into_iter().filter_map(|(v, yes, no)| v.map(|v| if v { yes } else { no })).collect();
        Ok(said.join(", "))
    }

    pub fn erased(&self) -> HashSet<Id> {
        self.store.erased().clone()
    }

    /// Every version of a note that this access may see, oldest first.
    fn all_versions(&self, access: &Access, id: &str) -> Result<(Id, Vec<Event>), String> {
        let id = self.store.resolve(access, id).map_err(|e| e.to_string())?;
        let records = self.vault.records().map_err(|e| e.to_string())?;
        let mut all = decode(records, &mut Vec::new());
        all.retain(|(_, e)| matches!(&e.body, Body::Put { id: i, note, .. } if *i == id && access.sees(note)));
        all.sort_by_key(|(v, e)| (e.clock, *v));
        Ok((id, all.into_iter().map(|(_, e)| e).collect()))
    }

    fn history(&mut self, access: &Access, r: &Json) -> Answer {
        let (_, all) = self.all_versions(access, need(r, "id")?)?;
        let mut out = String::new();
        for (i, e) in all.iter().enumerate() {
            let Body::Put { note, .. } = &e.body else { continue };
            match number(r, "version")? {
                None => {
                    let _ = writeln!(
                        out,
                        "{} by {}: {}",
                        i + 1,
                        e.by,
                        line(e.at, note, text::cut(&note.text, EXCERPT), true)
                    );
                }
                Some(n) if n == i + 1 => return Ok(note.text.clone() + &data(note)),
                Some(_) => {}
            }
        }
        out.pop();
        if out.is_empty() { Err("there is no such version".into()) } else { Ok(out) }
    }

    /// Writes a note again as it was. The versions in between stay in its history.
    fn revert(&mut self, access: &Access, r: &Json) -> Answer {
        let (id, mut all) = self.all_versions(access, need(r, "id")?)?;
        let n = number(r, "version")?.ok_or("missing version")?;
        if n == 0 || n > all.len() {
            return Err(format!("it has {} versions, see: paios history", all.len()));
        }
        let Body::Put { note, .. } = all.swap_remove(n - 1).body else { unreachable!("only versions are listed") };
        self.bring(access, id, note)
    }

    fn bring(&mut self, access: &Access, id: Id, note: Note) -> Answer {
        let replaces = self.store.contains(&id).then(|| id.text());
        if let Some(id) = &replaces {
            let heads = self.store.read(access, id).map_err(|e| e.to_string())?;
            if heads.len() == 1 && heads[0].note == note {
                return Ok("it is already like that".into());
            }
        }
        let plan = self.store.plan(access, Draft::exact(note, replaces), self.fresh()?, now());
        match plan.map_err(|e| e.to_string())? {
            Plan::Exists(id) => Ok(format!("already saved {}", self.store.short(&id))),
            Plan::Write(e) => {
                let Body::Put { id, .. } = e.body else { unreachable!("a draft is always a put") };
                self.write(vec![e])?;
                Ok(format!("brought back {}", self.store.short(&id)))
            }
        }
    }

    /// Answers about the memory as it was in these records.
    pub fn answer_past(&mut self, access: &Access, r: &Json, records: Vec<Record>) -> Answer {
        let mut past = Store::default();
        past.load(decode(records, &mut Vec::new()));
        self.aging = Aging::Nothing;
        match r.get("op").and_then(Json::str) {
            Some("revert") => {
                let found = past.read(access, need(r, "id")?).map_err(|e| e.to_string())?;
                let d = found.last().expect("a memory has at least one version");
                self.bring(access, d.id, d.note.clone())
            }
            Some("search" | "read" | "query" | "notes") => {
                std::mem::swap(&mut self.store, &mut past);
                let answer = self.run(access, r);
                std::mem::swap(&mut self.store, &mut past);
                answer
            }
            _ => Err("only search, read, query and revert take --at".into()),
        }
    }

    fn search(&mut self, access: &Access, r: &Json) -> Answer {
        let question = need(r, "text")?;
        let mut filter = filter(r)?;
        // Whoever gives a date wants what there was then.
        if filter.since.is_none() && filter.before.is_none() {
            filter.aging = self.aging;
        }
        let limit = number(r, "limit")?.unwrap_or(RESULTS).clamp(1, 100);
        let excerpt = number(r, "excerpt")?.unwrap_or(EXCERPT).clamp(20, 4000);
        let (strength, found) = self.store.search(access, question, &filter, limit, excerpt, now());
        if found.is_empty() {
            let old = if matches!(filter.aging, Aging::Hide(_)) {
                ". Old notes were left out, give since to reach them"
            } else {
                ""
            };
            return Ok(self.nothing(access) + old);
        }
        // A weak match is a guess, not a use.
        if strength != Strength::Weak {
            self.seen.extend(found.iter().map(|f| f.doc.id));
        }
        let rows: Vec<(Id, String)> =
            found.iter().map(|f| (f.doc.id, line(f.doc.at, &f.doc.note, f.excerpt, filter.space.is_none()))).collect();
        let mut out = String::from(if strength == Strength::Weak { "weak matches\n" } else { "" });
        for (id, row) in rows {
            let _ = writeln!(out, "{} {row}", self.store.short(&id));
        }
        out.pop();
        Ok(out)
    }

    fn read(&mut self, access: &Access, r: &Json) -> Answer {
        let ids = list(r, "ids")?;
        let ids: Vec<&str> = ids.iter().flat_map(|s| s.split([',', ' '])).filter(|s| !s.is_empty()).collect();
        if ids.is_empty() {
            return Err("missing ids".into());
        }
        let from = number(r, "from")?.unwrap_or(0);
        let mut left = number(r, "max")?.unwrap_or(READ_BYTES).clamp(100, 1 << 20);
        let mut out = String::new();
        for id in ids {
            let docs = match self.store.read(access, id) {
                Ok(d) => d,
                Err(e) => {
                    let _ = writeln!(out, "{e}");
                    continue;
                }
            };
            if docs.len() > 1 {
                let _ = writeln!(out, "conflict: {} versions, save one with replaces={id}", docs.len());
            }
            self.seen.extend(docs.iter().map(|d| d.id));
            for d in docs {
                let n = &d.note;
                let _ = write!(out, "{id} {} by {}{}", time::date(d.at), d.by, origin(d));
                for (name, value) in [("space", &n.space), ("tags", &n.tags.join(","))] {
                    if !value.is_empty() {
                        let _ = write!(out, " {name}={value}");
                    }
                }
                let origins = n.from.iter().filter(|id| self.store.resolve(access, &id.text()).is_ok());
                let origins: Vec<String> = origins.map(|id| self.store.short(id)).collect();
                if !origins.is_empty() {
                    let _ = write!(out, " from={}", origins.join(","));
                }
                if let Some(u) = n.until {
                    let _ = write!(out, " until={}", time::date(u));
                }
                out.push_str(if n.private { " private" } else { "" });
                out.push_str(&data(n));
                out.push('\n');
                let start = n.text.ceil_char_boundary(from.min(n.text.len()));
                let piece = text::cut(&n.text[start..], left);
                left -= piece.len();
                out.push_str(piece);
                let end = start + piece.len();
                if end < n.text.len() {
                    let _ = write!(out, "\n[{} more bytes, from={end}]", n.text.len() - end);
                }
                out.push('\n');
            }
        }
        out.truncate(out.trim_end().len());
        Ok(out)
    }

    fn query(&mut self, access: &Access, r: &Json) -> Answer {
        let text = |k: &str| r.get(k).and_then(Json::str).map(String::from);
        if text("by").as_deref() == Some("similar") {
            return self.similar(access, r);
        }
        let conditions = list(r, "where")?.iter().map(|c| Condition::parse(c)).collect::<Result<_, _>>();
        let q = Query {
            filter: filter(r)?,
            conditions: conditions.map_err(|e| e.to_string())?,
            sum: text("sum"),
            by: text("by"),
        };
        let count = r.get("count").and_then(Json::bool).unwrap_or(false);
        let mut out = String::new();
        if count || q.sum.is_some() || q.by.is_some() {
            for g in q.groups(&self.store, access) {
                let name = if q.by.is_some() {
                    format!("{} ", if g.name.is_empty() { "-" } else { &g.name })
                } else {
                    String::new()
                };
                let _ = match q.sum {
                    Some(_) => writeln!(out, "{name}{} ({})", g.sum, g.count),
                    None => writeln!(out, "{name}{}", g.count),
                };
            }
        } else {
            let limit = number(r, "limit")?.unwrap_or(ROWS).clamp(1, 1000);
            let mut all: Vec<&Doc> = q.matches(&self.store, access).collect();
            all.sort_by_key(|d| std::cmp::Reverse(d.at));
            self.seen.extend(all.iter().take(limit).map(|d| d.id));
            for d in all.iter().take(limit) {
                let n = text::cut(&d.note.text, EXCERPT);
                let space = q.filter.space.as_ref();
                let part = space.is_some_and(|s| s == profile::SPACE && *s != d.note.space);
                let row = line(d.at, &d.note, n, space.is_none() || part);
                let _ = writeln!(out, "{} {}{row}", self.store.short(&d.id), profile::mark(d));
            }
            if all.len() > limit {
                let _ = writeln!(out, "[{} more]", all.len() - limit);
            }
        }
        if out.is_empty() {
            return Ok(self.nothing(access));
        }
        out.pop();
        Ok(out)
    }

    /// Takes many notes at once, saving them with a single disk write.
    fn import(&mut self, access: &Access, r: &Json) -> Answer {
        let notes = r.get("notes").and_then(Json::arr).ok_or("missing notes")?;
        let mut events = Vec::new();
        let mut skipped = 0;
        for (i, j) in notes.iter().enumerate() {
            let fail = |e: paios_core::Error| format!("note {}: {e}", i + 1);
            no_files(j).map_err(|e| format!("note {}: {e}", i + 1))?;
            let mut note = event::note_from(j).map_err(fail)?;
            note.from = note.from.iter().filter_map(|id| self.imported.get(id).copied()).collect();
            let by = j.get("by").and_then(Json::str).filter(|b| b.len() <= 64);
            // An export tells who wrote each note. A file that tells neither
            // that nor the origin must not pass for the person's words.
            if by.is_none() && !note.is_outside() {
                note.origin = note.origin.or(Some(Origin::Imported));
            }
            let old = j.get("id").and_then(Json::str).and_then(Id::parse);
            let at = j.get("at").and_then(Json::int).unwrap_or_else(now);
            match self.store.plan(access, Draft::exact(note, None), self.fresh()?, at).map_err(fail)? {
                Plan::Exists(id) => {
                    self.imported.extend(old.map(|old| (old, id)));
                    skipped += 1;
                }
                Plan::Write(mut e) => {
                    if let Some(by) = by {
                        e.by = by.into();
                    }
                    if let (Some(old), Body::Put { id, .. }) = (old, &e.body) {
                        self.imported.insert(old, *id);
                    }
                    events.push(e);
                }
            }
        }
        let n = events.len();
        if n > 0 {
            self.write(events)?;
        }
        Ok(format!("{n} {skipped}"))
    }

    /// One note per line, from the position `from` on. The first line is the
    /// next position, or `end`.
    fn export(&mut self, access: &Access, r: &Json) -> Answer {
        let from = number(r, "from")?.unwrap_or(0);
        let all = Filter::default();
        let mut rest = self.store.list(access, &all).skip(from).peekable();
        let (mut out, mut n) = (String::new(), from);
        while out.len() < 1 << 20
            && let Some(d) = rest.next()
        {
            let _ = writeln!(out, "{}", event::export(&d.id, d.at, &d.by, &d.note));
            n += 1;
        }
        let next = if rest.peek().is_some() { n.to_string() } else { "end".into() };
        Ok(format!("{next}\n{out}"))
    }

    /// Everything there is to show, a part at a time, like `export`. Each note
    /// also tells how many versions it has had, in `v`.
    fn notes(&mut self, access: &Access, r: &Json) -> Answer {
        let from = number(r, "from")?.unwrap_or(0);
        let all = Filter::default();
        let (mut out, mut n) = (String::new(), from);
        if from == 0 {
            for f in self.store.folders() {
                let f = [("folder", &f.name), ("icon", &f.icon), ("color", &f.color)];
                let _ = writeln!(out, "{}", object(f.map(|(k, v)| (k, v.as_str().into()))));
            }
        }
        let mut rest = self.store.list(access, &all).skip(from).peekable();
        while out.len() < 1 << 20
            && let Some(d) = rest.next()
        {
            let Json::Obj(mut f) = event::export(&d.id, d.at, &d.by, &d.note) else { unreachable!() };
            f.push(("v".into(), u64::from(self.store.versions(&d.id)).into()));
            if let Some(on) = self.erased_on(d) {
                f.push(("erase".into(), on.into()));
            }
            for (k, on) in [("pinned", self.store.is_pinned(&d.id)), ("locked", self.store.is_locked(&d.id))] {
                if on {
                    f.push((k.into(), true.into()));
                }
            }
            let _ = writeln!(out, "{}", Json::Obj(f));
            n += 1;
        }
        let next = if rest.peek().is_some() { n.to_string() } else { "end".into() };
        Ok(format!("{next}\n{out}"))
    }

    /// Every version of a note, whole, oldest first, one per line.
    fn revisions(&mut self, access: &Access, r: &Json) -> Answer {
        let (_, all) = self.all_versions(access, need(r, "id")?)?;
        let lines = all.iter().filter_map(|e| match &e.body {
            Body::Put { id, note, .. } => Some(event::export(id, e.at, &e.by, note).to_string()),
            _ => None,
        });
        Ok(lines.collect::<Vec<_>>().join("\n"))
    }

    fn folder(&mut self, access: &Access, r: &Json) -> Answer {
        let text = |k: &str| r.get(k).and_then(Json::str).unwrap_or("").to_string();
        let gone = r.get("gone").and_then(Json::bool).unwrap_or(false);
        let f = Folder { name: need(r, "name")?.into(), icon: text("icon"), color: text("color"), gone };
        let e = self.store.plan_folder(access, f, now()).map_err(|e| e.to_string())?;
        self.write(vec![e])?;
        Ok("saved".into())
    }

    /// The search also goes by meaning, or nothing for only by words.
    pub fn learn(&mut self, model: Option<Opened>) -> Result<(), String> {
        self.meaning = false;
        self.store.unlearn();
        if let Some(Opened { model, rows }) = model {
            self.meaning = self.store.learn(model, rows);
            return if self.meaning { Ok(()) } else { Err(LOST.into()) };
        }
        Ok(())
    }

    /// Says once that the search is back to words.
    pub fn lost_meaning(&mut self) -> Option<String> {
        let lost = self.meaning && !self.store.finds_meaning();
        self.meaning &= !lost;
        lost.then(|| LOST.into())
    }

    pub fn has_private(&self) -> bool {
        self.store.has_private()
    }

    pub fn status(&self) -> String {
        let n = self.store.len();
        let mut out = format!("{n} {}", if n == 1 { "memory" } else { "memories" });
        if self.store.conflicts() > 0 {
            let _ = write!(out, ", {} in conflict", self.store.conflicts());
        }
        let owner = Access { private: true, ..Access::owner() };
        match self.store.list(&owner, &Filter::default()).filter(|d| self.erased_on(d).is_some()).count() {
            0 => {}
            n => drop(write!(out, "\nold notes to be erased soon: {n}, see: paios old")),
        }
        match self.store.skills.waiting().count() {
            0 => {}
            n => drop(write!(out, "\nskills proposed by AIs: {n}, see: paios skills")),
        }
        for p in &self.problems {
            let _ = write!(out, "\nwarning: {p}");
        }
        out
    }
}

/// `365d` or `off`, in seconds.
fn erase_time(s: &str) -> Result<Option<u64>, String> {
    if s == "off" {
        return Ok(None);
    }
    let time = crate::args::duration(s)?.as_secs();
    if time < 60 * 86400 { Err("erase old notes after 60d or more, or off".into()) } else { Ok(Some(time)) }
}

/// Turns records into events, on every processor.
pub(crate) fn decode(records: Vec<Record>, problems: &mut Vec<String>) -> Vec<(VersionId, Event)> {
    let workers = std::thread::available_parallelism().map_or(1, |n| n.get()).min(8);
    let size = records.len().div_ceil(workers).max(500);
    let decoded: Vec<_> = std::thread::scope(|scope| {
        let decode = |r: &Record| {
            Event::decode(std::str::from_utf8(&r.data).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
        };
        let pieces: Vec<_> =
            records.chunks(size).map(|some| scope.spawn(move || some.iter().map(decode).collect::<Vec<_>>())).collect();
        pieces.into_iter().flat_map(|p| p.join().expect("decoding does not panic")).collect()
    });
    let mut events = Vec::with_capacity(records.len());
    for (r, event) in records.into_iter().zip(decoded) {
        match event {
            Ok(e) => events.push((VersionId { device: r.device, seq: r.seq }, e)),
            Err(e) => problems.push(format!("record {:016x}-{}: {e}", r.device, r.seq)),
        }
    }
    events
}

/// Whether a record is a version of one of these notes.
pub fn is_of(data: &[u8], ids: &HashSet<Id>) -> bool {
    let event = std::str::from_utf8(data).ok().and_then(|s| Event::decode(s).ok());
    matches!(event, Some(Event { body: Body::Put { id, .. } | Body::Skill { id, .. } | Body::Secret(Secret { id, .. }), .. }) if ids.contains(&id))
}

/// Where a note came from, as its author says, and never as a fact.
fn origin(d: &Doc) -> String {
    let owner = d.by == "owner";
    match (d.note.origin, d.note.outside) {
        (Some(o), true) if !owner => format!(" origin=outside ({} says {})", d.by, o.text()),
        (_, true) => " origin=outside".into(),
        (Some(o), false) if !owner => format!(" origin={}, according to {}", o.text(), d.by),
        (Some(o), false) => format!(" origin={}", o.text()),
        (None, false) => String::new(),
    }
}

/// Date, space and text of a result, in one line.
fn line(at: u64, note: &Note, excerpt: &str, show_space: bool) -> String {
    let mut out = time::date(at);
    if note.is_outside() {
        out.push_str(" [outside]");
    }
    if show_space && !note.space.is_empty() {
        let _ = write!(out, " {}:", note.space);
    }
    out.push_str(&data(note));
    for (i, word) in excerpt.split_whitespace().enumerate() {
        out.push_str(if i == 0 && out.ends_with(' ') { "" } else { " " });
        out.push_str(word);
    }
    // Tells whether reading the whole note is worth it, and what it costs.
    if excerpt.len() < note.text.trim().len() {
        let _ = write!(out, " [{} bytes]", note.text.len());
    }
    out
}

fn data(note: &Note) -> String {
    // Of no use to who reads, and every word is paid for.
    if record::is_session(note) {
        return String::new();
    }
    note.data.iter().map(|(k, v)| format!(" {k}={}", plain(v))).collect()
}

pub(crate) fn need<'a>(r: &'a Json, k: &str) -> Result<&'a str, String> {
    r.get(k).and_then(Json::str).filter(|s| !s.trim().is_empty()).ok_or_else(|| format!("missing {k}"))
}

pub(crate) fn number(r: &Json, k: &str) -> Result<Option<usize>, String> {
    match r.get(k) {
        None => Ok(None),
        Some(v) => v.int().map(|n| Some(n as usize)).ok_or_else(|| format!("bad {k}")),
    }
}

/// Who asks may not say by itself which object a note has: it could be that of
/// a note that it does not see.
fn no_files(r: &Json) -> Result<(), String> {
    if r.get("files").is_some() { Err("files cannot be given here yet".into()) } else { Ok(()) }
}

/// A single text counts as a list of one.
pub(crate) fn list(r: &Json, k: &str) -> Result<Vec<String>, String> {
    let all = match r.get(k) {
        None => Some(Vec::new()),
        Some(Json::Str(s)) => Some(vec![s.clone()]),
        Some(v) => v.arr().and_then(|a| a.iter().map(|v| v.str().map(String::from)).collect()),
    };
    all.ok_or_else(|| format!("bad {k}, use a list of texts"))
}

fn filter(r: &Json) -> Result<Filter, String> {
    let day = |k: &str| match r.get(k).and_then(Json::str) {
        None => Ok(None),
        Some(s) => time::parse(s).map(Some).ok_or_else(|| format!("bad {k}, use YYYY-MM-DD")),
    };
    Ok(Filter {
        space: r.get("space").and_then(Json::str).map(String::from),
        tags: list(r, "tags")?,
        since: day("since")?,
        before: day("before")?,
        origin: match r.get("origin").and_then(Json::str) {
            None => None,
            Some("outside") => Some(Source::Outside),
            Some(o) => Some(Source::Origin(Origin::parse(o).ok_or("bad origin")?)),
        },
        aging: Aging::Nothing,
    })
}

/// The envelope that travels through the channel.
pub fn envelope(a: Answer) -> String {
    match a {
        Ok(t) => object([("ok", t.into())]),
        Err(t) => object([("error", t.into())]),
    }
    .to_string()
}
