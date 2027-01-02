//! The open vault. This process exists only between unlock and lock: closing
//! is ending it, so no key can be left behind.

use crate::clients::{Clients, OPERATIONS};
use crate::model;
use crate::record::{self, Live};
use crate::remote::{Place, Trouble, hurry};
use crate::secrets::{self, Secrets};
use crate::service::{Service, envelope, is_of};
use crate::settings::{NEVER, Settings, limit};
use crate::skills::Skills;
use paios_core::json::{Json, object};
use paios_core::{Access, Id};
use paios_platform::channel::{self, Connection, Listener};
use paios_vault::{Copier, Error, Retention, Rules, Seen};
use std::collections::{HashMap, HashSet};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime};

pub struct Limits {
    /// Closes after this long without use.
    pub idle: Duration,
    /// Closes after this long, used or not.
    pub total: Duration,
}

/// A moment that counts the time the computer spent asleep.
#[derive(Clone, Copy)]
struct Moment(Instant, SystemTime);

impl Moment {
    fn now() -> Self {
        Moment(Instant::now(), SystemTime::now())
    }
    fn elapsed(&self) -> Duration {
        self.0.elapsed().max(self.1.elapsed().unwrap_or_default())
    }
}

struct Session {
    root: PathBuf,
    service: Mutex<Option<Service>>,
    listener: Listener,
    /// The vault's folder on this machine.
    dir: PathBuf,
    limits: Limits,
    /// Until when each AI may see private notes.
    allowed: Mutex<HashMap<String, (Moment, Duration)>>,
    began: Moment,
    used: Mutex<Moment>,
    copier: Copier,
    /// One pass over the copies at a time.
    copying: Mutex<Copying>,
    /// Something was written and is not in the copies yet.
    changed: (Mutex<bool>, Condvar),
    /// How many times something changed.
    changes: AtomicU64,
    /// What the person must know, and goes along with the next answer.
    alerts: Mutex<Vec<String>>,
    /// What the AIs are doing now. Held before the service, never after.
    live: Mutex<Vec<Live>>,
    skills: Skills,
    secrets: Secrets,
}

#[derive(Default)]
struct Copying {
    seen: HashMap<Place, Seen>,
    /// How the last pass went, for each place.
    last: Vec<(Place, Result<u64, String>)>,
    /// When each remote was last updated, and how many changes there were.
    remotes: HashMap<Place, (Moment, u64)>,
    /// Said once, until it is solved.
    told: HashSet<String>,
    /// Notes that must leave the versions too. Kept here because, when the
    /// vault closes, the last pass happens without the service.
    erased: HashSet<Id>,
}

/// Waits this long after a note, to copy several at once.
const SETTLE: Duration = Duration::from_secs(20);
/// Looks this often for what other devices wrote.
const LOOK: Duration = Duration::from_secs(600);
/// A copy that fails for this long is worth a warning.
const STALE: u64 = 7 * 86400;
/// Waits this long for a vault that is closing, before opening it again.
const CLOSING: Duration = Duration::from_secs(10);
/// When each copy last went well.
const GOOD: &str = "copies.json";

#[derive(PartialEq, Clone, Copy)]
enum Why {
    /// It is time, or something was saved.
    Time,
    Asked,
    Closing,
}

fn guard<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    // A panic aborts the process, so nobody leaves a lock half done.
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Session {
    fn remaining(&self) -> Duration {
        let idle = self.limits.idle.saturating_sub(guard(&self.used).elapsed());
        idle.min(self.limits.total.saturating_sub(self.began.elapsed()))
    }

    /// Ends everything. `last` goes to whoever asked, once it is done.
    fn close(&self, last: Option<&mut Connection>) -> ! {
        self.listener.remove();
        // First, because a slow transfer may be holding what comes next.
        hurry();
        self.save_sessions(|_| true);
        let service = guard(&self.service).take();
        if let Some(mut s) = service {
            s.finish();
            guard(&self.copying).erased = s.erased();
            // Still holding the vault, so that nobody opens it meanwhile.
            self.copy(Why::Closing);
            drop(s);
        }
        if let Some(c) = last {
            let _ = c.send(&envelope(Ok("locked".into())));
        }
        std::process::exit(0)
    }

    /// Makes the copies equal to the vault and receives what is new in them.
    fn copy(&self, why: Why) -> String {
        let mut state = guard(&self.copying);
        *guard(&self.changed.0) = false;
        // At the end the vault was already taken away, and sealed.
        let sealed = guard(&self.service).as_mut().map_or(Ok(()), Service::seal);
        let mut found = HashSet::new();
        found.extend(sealed.and_then(|()| self.copier.check().map_err(|e| e.to_string())).err());
        let settings = Settings::load(&self.dir);
        let retention = settings.as_ref().ok().and_then(|s| s.retention().ok()).unwrap_or(Retention::DEFAULT);
        let every = |place: &Place| {
            let time = settings.as_ref().ok().map_or(place.interval(), |s| s.every(place));
            limit(time).unwrap_or(Duration::ZERO)
        };
        let folders = settings.as_ref().map(|s| s.copies.clone()).unwrap_or_default();
        if let Some(s) = guard(&self.service).as_ref() {
            state.erased = s.erased();
        }
        let erased = state.erased.clone();
        let mut last = Vec::new();
        let mut good = Good::load(&self.dir);
        for place in folders {
            let changes = self.changes.load(Relaxed);
            let folder = place.folder(&self.dir);
            if place.is_remote() && why != Why::Asked {
                let due = match (state.remotes.get(&place), why) {
                    (None, _) => true,
                    (Some((_, done)), Why::Closing) => *done != changes,
                    (Some((at, _)), _) => at.elapsed() >= every(&place),
                };
                if !due {
                    last.extend(state.last.iter().find(|(p, _)| *p == place).cloned());
                    continue;
                }
            }
            state.remotes.insert(place.clone(), (Moment::now(), changes));
            let before = match place.pull(&self.dir).and_then(|b| self.refill(&place, &folder).map(|()| b)) {
                Ok(b) => b,
                Err(t) => {
                    let (e, tell) = match t {
                        Trouble::Away(e) => (format!("not available now ({e})"), false),
                        Trouble::Tell(e) => (e, true),
                    };
                    found.extend(tell.then(|| format!("copy in {}: {e}", place.0)));
                    found.extend(good.stale(&place, &e));
                    last.push((place, Err(e)));
                    continue;
                }
            };
            let seen = state.seen.entry(place.clone()).or_default();
            // Nobody writes to the vault while one of its files is read.
            let read = |p: &Path| {
                let _quiet = guard(&self.service);
                std::fs::read(p)
            };
            let rules = Rules {
                read: &read,
                erased: &|data| is_of(data, &erased),
                erasures: erased.len() as u64,
                retention,
                now: now(),
                cites: &|_| Vec::new(),
                forgotten: &|_| None,
                limit: None,
                large: true,
                stop: &|| false,
                depot: None,
            };
            let mut result = match self.copier.run(&folder, false, seen, &rules) {
                Ok(r) => {
                    if !r.received.is_empty() {
                        self.changes.fetch_add(1, Relaxed);
                    }
                    if let (false, Some(s)) = (r.received.is_empty(), guard(&self.service).as_mut()) {
                        s.receive(r.received);
                    }
                    found.extend(r.problems.iter().map(|p| format!("copy in {}: {p}", place.0)));
                    if r.problems.is_empty() { Ok(now()) } else { Err(r.problems.join("; ")) }
                }
                // A disk left at home is not news.
                Err(Error::Away) => Err(Error::Away.to_string()),
                Err(e) => {
                    let e = e.to_string().replace(&*folder.to_string_lossy(), &place.0);
                    found.insert(format!("copy in {}: {e}", place.0));
                    Err(e)
                }
            };
            if let Err(Trouble::Away(e) | Trouble::Tell(e)) = place.push(&self.dir, &before) {
                // Not sent, so the next time must not wait.
                state.remotes.remove(&place);
                result = Err(format!("not sent ({e})"));
            }
            match &result {
                Ok(at) => good.set(&place, *at),
                Err(e) => found.extend(good.stale(&place, e)),
            }
            last.push((place, result));
        }
        good.save(&self.dir);
        state.last = last;
        guard(&self.alerts).extend(found.difference(&state.told).cloned());
        state.told = found;
        drop(state);
        self.copies()
    }

    /// A remote that was reached and has no vault is a new one, or was emptied.
    fn refill(&self, place: &Place, folder: &Path) -> Result<(), Trouble> {
        if !place.is_remote() || folder.join("vault.json").exists() {
            return Ok(());
        }
        let text = std::fs::read(self.root.join("vault.json"));
        let written = text.and_then(|t| paios_vault::replace_file(&folder.join("vault.json"), &t));
        written.map_err(|e| Trouble::Away(e.to_string()))
    }

    /// One line per copy.
    fn copies(&self) -> String {
        let line = |(place, result): &(Place, Result<u64, String>)| match result {
            Ok(at) => {
                let ago = span(Duration::from_secs(now().saturating_sub(*at)));
                format!("{}: up to date, checked {ago} ago", place.0)
            }
            Err(e) => format!("{}: {e}", place.0),
        };
        self.current(&guard(&self.copying).last).iter().map(line).collect::<Vec<_>>().join("\n")
    }

    /// How the last pass went for the places that are still copies: one may have
    /// been removed since.
    fn current(&self, last: &[(Place, Result<u64, String>)]) -> Vec<(Place, Result<u64, String>)> {
        let kept = Settings::load(&self.dir).map(|s| s.copies).unwrap_or_default();
        last.iter().filter(|(p, _)| kept.contains(p)).cloned().collect()
    }

    /// What a screen needs to know now and then. Only counts as use when the
    /// person was in front of it.
    fn look(&self, private: bool, r: &Json) -> Result<String, String> {
        if r.get("active").and_then(Json::bool) == Some(true) {
            *guard(&self.used) = Moment::now();
        }
        let hidden = !private && guard(&self.service).as_ref().is_some_and(Service::has_private);
        let erase = guard(&self.service).as_ref().map_or(String::new(), |s| s.erase_choice().into());
        let allowed = guard(&self.allowed).clone().into_keys().filter(|n| self.is_allowed(n));
        // While a slow copy is going on, its place has nothing to say.
        let last = self.copying.try_lock().map(|c| self.current(&c.last));
        let copies = last.as_ref().map_or(Json::Null, |last| {
            let one = |(place, result): &(Place, Result<u64, String>)| {
                let (k, v) = match result {
                    Ok(at) => ("at", (*at).into()),
                    Err(e) => ("error", e.as_str().into()),
                };
                object([("place", place.0.as_str().into()), (k, v)])
            };
            Json::Arr(last.iter().map(one).collect())
        });
        let state = object([
            ("changes", self.changes.load(Relaxed).into()),
            ("private", private.into()),
            ("hidden", hidden.into()),
            ("erase", erase.into()),
            ("allowed", Json::Arr(allowed.map(Json::Str).collect())),
            ("copies", copies),
        ]);
        Ok(state.to_string())
    }

    /// Copies soon after each change, and looks for news now and then.
    fn keep_copies(&self) {
        let skills = || {
            let news = self.skills.keep(&self.service, &self.dir);
            guard(&self.alerts).extend(news);
            secrets::hint(&self.service, &self.dir);
        };
        // First, because a copy may take long.
        skills();
        loop {
            self.copy(Why::Time);
            // After hearing what the other computers changed.
            if guard(&self.service).as_mut().is_some_and(|s| s.tidy(&self.dir)) {
                self.changes.fetch_add(1, Relaxed);
                *guard(&self.changed.0) = true;
            }
            skills();
            let (flag, bell) = &self.changed;
            let waiting = bell.wait_timeout_while(guard(flag), LOOK, |changed| !*changed);
            let changed = waiting.map(|(f, _)| *f).unwrap_or(false);
            if changed {
                std::thread::sleep(SETTLE);
            }
        }
    }

    /// Adds what the person must know to an answer. An AI passes it on.
    fn with_alerts(&self, answer: String) -> String {
        let alerts = std::mem::take(&mut *guard(&self.alerts));
        alerts.iter().fold(answer, |all, a| format!("{all}\n\nwarning for the person: {a}"))
    }

    /// The memory as it was on a day, from whichever copy has the nearest
    /// version, never a later one.
    fn past(&self, access: &Access, r: &Json, day: &str) -> Result<String, String> {
        let day = paios_core::time::parse(day).map(paios_core::time::date).ok_or("bad date, use YYYY-MM-DD")?;
        let copies = Settings::load(&self.dir)?.copies;
        let folders: Vec<PathBuf> = copies.iter().map(|c| c.folder(&self.dir)).collect();
        let all =
            folders.iter().flat_map(|f| paios_vault::versions(f).unwrap_or_default().into_iter().map(move |d| (d, f)));
        let best = all.filter(|(d, _)| *d <= day).max_by(|a, b| a.0.cmp(&b.0));
        let (found, folder) = best.ok_or_else(|| format!("no version from {day} or before, see: paios versions"))?;
        let (records, problems) = self.copier.past(folder, &found).map_err(|e| e.to_string())?;
        let answer = guard(&self.service).as_mut().ok_or("locked")?.answer_past(access, r, records)?;
        if r.get("op").and_then(Json::str) == Some("revert") {
            return Ok(answer);
        }
        let warnings: String = problems.iter().map(|p| format!("\nwarning: {p}")).collect();
        Ok(format!("as it was on {found}:\n{answer}{warnings}"))
    }

    fn check(&self, password: &str) -> Result<(), String> {
        let ok = match guard(&self.service).as_ref() {
            Some(s) => s.is_password(password)?,
            None => false,
        };
        if ok { Ok(()) } else { Err("wrong password".into()) }
    }

    /// Writes the sessions that changed.
    fn save_sessions(&self, which: impl Fn(&Live) -> bool) {
        let mut live = guard(&self.live);
        let keep = Settings::load(&self.dir).and_then(|s| s.sessions());
        let Ok(Some(keep)) = keep else { return live.clear() };
        let mut saved = false;
        for l in live.iter_mut().filter(|l| l.changed && !l.refused && !l.is_empty() && which(l)) {
            let Ok(access) = self.client(&l.client) else { continue };
            let Some(service) = &mut *guard(&self.service) else { return };
            match service.save_session(&access, l, keep) {
                Ok(()) => saved = true,
                // Erased by the person, or out of this AI's reach.
                Err(e) => l.refused = !e.starts_with("not saved"),
            }
        }
        if saved {
            self.changes.fetch_add(1, Relaxed);
            *guard(&self.changed.0) = true;
            self.changed.1.notify_one();
        }
    }

    /// Something happened in an AI program. At the start, tells the
    /// profile and where the last session of the same project stopped.
    fn session(&self, access: &Access, r: &Json) -> Result<String, String> {
        *guard(&self.used) = Moment::now();
        let settings = Settings::load(&self.dir)?;
        let recording = settings.sessions()?.is_some();
        let text = |k: &str| r.get(k).and_then(Json::str).unwrap_or("");
        let (session, project) = (text("session"), text("project"));
        if session.is_empty() || project.is_empty() {
            return Err("missing session or project".into());
        }
        if matches!(text("kind"), "start" | "again") {
            let recording = recording && text("kind") == "start";
            if recording {
                self.save_sessions(|l| l.project == project);
            }
            let service = guard(&self.service);
            let service = service.as_ref().ok_or("locked")?;
            let profile = settings.profile()?.then(|| service.profile(access, project)).flatten();
            let last = recording.then(|| service.last_session(access, project, session)).flatten();
            return Ok(profile.into_iter().chain(last).collect::<Vec<_>>().join("\n\n"));
        }
        if !recording {
            return Ok(String::new());
        }
        {
            let mut live = guard(&self.live);
            let same = |l: &Live| l.client == access.name && l.session == session;
            let i = live.iter().position(same).unwrap_or_else(|| {
                let mut l = Live::new(&access.name, session, project, now());
                if let Some(s) = guard(&self.service).as_ref() {
                    s.resume_session(access, &mut l);
                }
                live.push(l);
                live.len() - 1
            });
            let l = &mut live[i];
            l.private |= self.was_allowed(&access.name, l.began);
            match text("kind") {
                "prompt" => l.prompt(text("prompt"), now()),
                "stop" => l.stop(text("prompt"), text("answer"), now()),
                "edit" => {
                    let files = r.get("files").and_then(Json::arr).unwrap_or(&[]);
                    l.edit(files.iter().filter_map(|f| f.str().map(String::from)), now());
                }
                _ => {}
            }
        }
        if text("kind") == "end" {
            self.save_sessions(|l| l.session == session);
            guard(&self.live).retain(|l| l.session != session || l.client != access.name);
        }
        Ok(String::new())
    }

    /// Starts to search by meaning, or stops, as the person chose.
    fn learn(&self) -> Result<String, String> {
        let on = Settings::load(&self.dir)?.meaning()?;
        // Read first, to hold the others for less time.
        let model = if on { Some(model::open(&self.dir)?) } else { None };
        guard(&self.service).as_mut().ok_or("locked")?.learn(model)?;
        Ok(String::new())
    }

    /// Lets an AI see private notes for a while.
    fn allow(&self, r: &Json) -> Result<String, String> {
        let name = r.get("name").and_then(Json::str).unwrap_or("");
        let seconds = r.get("seconds").and_then(Json::int).ok_or("missing seconds")?;
        self.client(name)?;
        self.check(r.get("password").and_then(Json::str).ok_or("missing password")?)?;
        guard(&self.allowed).insert(name.into(), (Moment::now(), Duration::from_secs(seconds)));
        Ok(format!("{name} can see private notes for {}", span(Duration::from_secs(seconds))))
    }

    fn is_allowed(&self, name: &str) -> bool {
        guard(&self.allowed).get(name).is_some_and(|(since, time)| since.elapsed() < *time)
    }

    /// Whether it could see private notes at any time since then, even if it
    /// no longer can.
    fn was_allowed(&self, name: &str, began: u64) -> bool {
        let began = SystemTime::UNIX_EPOCH + Duration::from_secs(began);
        guard(&self.allowed).get(name).is_some_and(|(s, time)| s.1.checked_add(*time).is_none_or(|end| end >= began))
    }

    /// What this request may see. Private notes ask for the password each time,
    /// because an AI that can run commands passes for the person.
    fn access(&self, base: &Access, is_client: bool, r: &Json) -> Result<Access, String> {
        let private = match r.get("password").and_then(Json::str) {
            _ if is_client => self.is_allowed(&base.name),
            Some(p) => self.check(p).map(|()| true)?,
            // Shown before, on this same connection.
            None => base.private,
        };
        Ok(Access { private, ..base.clone() })
    }

    /// The permissions of an AI that says who it is.
    fn client(&self, name: &str) -> Result<Access, String> {
        let known = Clients::load(&self.dir)?.get(name).cloned();
        known.ok_or_else(|| format!("{name} is not connected. Ask the person to run `paios connect {name}`"))
    }

    fn serve(&self, mut c: Connection) {
        // Whoever does not say it is an AI is the person. This keeps honest
        // programs within their limits; it does not stop a malicious one,
        // which could run any command the person can.
        let mut access = Access { private: false, ..Access::owner() };
        let mut is_client = false;
        while let Ok(Some(line)) = c.receive() {
            if self.remaining().is_zero() {
                self.close(None);
            }
            let answer = match Json::parse(&line) {
                Err(e) => Err(e),
                Ok(r) => match r.get("op").and_then(Json::str) {
                    Some("client") if !is_client => {
                        match self.client(r.get("name").and_then(Json::str).unwrap_or("")) {
                            Ok(a) => {
                                (access, is_client) = (a, true);
                                Ok(String::new())
                            }
                            Err(e) => {
                                let _ = c.send(&envelope(Err(e)));
                                return;
                            }
                        }
                    }
                    Some("session") if is_client => self.session(&access, &r),
                    Some("request") if is_client => {
                        *guard(&self.used) = Moment::now();
                        self.secrets.request(&self.service, &self.dir, &access.name, &r)
                    }
                    op if is_client && !op.is_some_and(|op| OPERATIONS.contains(&op)) => {
                        Err("not allowed: only the person can do this".into())
                    }
                    Some("allow") => self.allow(&r),
                    Some("look") => self.look(access.private, &r),
                    // Shows private notes until `hide` or the end of this
                    // connection, which ends by itself when nobody uses it.
                    Some("reveal") => {
                        let secret = r.get("password").and_then(Json::str).ok_or("missing password".to_string());
                        secret.and_then(|p| self.check(p)).map(|()| {
                            access.private = true;
                            "shown".into()
                        })
                    }
                    Some("hide") => {
                        access.private = false;
                        Ok("hidden".into())
                    }
                    Some("sync") => Ok(self.copy(Why::Asked)),
                    Some("copies") => Ok(self.copies()),
                    Some("meaning") => self.learn(),
                    Some("lock") => self.close(Some(&mut c)),
                    Some("lend") => {
                        *guard(&self.used) = Moment::now();
                        self.secrets.lend(&self.service, &self.dir, &r)
                    }
                    Some(op @ ("secrets" | "secret")) => {
                        let a = self.secrets.answer(&self.service, &self.dir, &r, |p| self.check(p));
                        if op == "secret" && a.is_ok() {
                            *guard(&self.used) = Moment::now();
                            secrets::hint(&self.service, &self.dir);
                            self.saved();
                        }
                        a
                    }
                    Some(op @ ("skills" | "skill")) => {
                        let a = self.skills.answer(&self.service, &self.dir, &r, |p| self.check(p));
                        if op == "skill" {
                            *guard(&self.used) = Moment::now();
                        }
                        if op == "skill" && a.is_ok() {
                            self.saved();
                        }
                        a
                    }
                    op => {
                        // Asking for the status is not using the vault.
                        if op != Some("status") {
                            *guard(&self.used) = Moment::now();
                        }
                        let (mut wrote, mut lost) = (false, None);
                        let a = self.access(&access, is_client, &r).and_then(|access| {
                            if let (false, Some(day)) = (is_client, r.get("at").and_then(Json::str)) {
                                return self.past(&access, &r, day);
                            }
                            let aging = match op {
                                Some("search") => Settings::load(&self.dir)?.aging()?,
                                _ => Default::default(),
                            };
                            // The same for erasing more than now.
                            if op == Some("choose") {
                                let less = guard(&self.service).as_ref().is_some_and(|s| s.erases_less(&r));
                                if !less {
                                    self.check(r.get("password").and_then(Json::str).ok_or("missing password")?)?;
                                }
                            }
                            // Locking is free, and unlocking is not: an AI that
                            // runs commands passes for the person.
                            if op == Some("mark") && r.get("locked").and_then(Json::bool) == Some(false) {
                                self.check(r.get("password").and_then(Json::str).ok_or("missing password")?)?;
                            }
                            let mut service = guard(&self.service);
                            let service = service.as_mut().ok_or("locked")?;
                            service.aging = aging;
                            let (answer, used) = service.answer(&access, &r);
                            wrote = used;
                            lost = service.lost_meaning();
                            answer
                        });
                        guard(&self.alerts).extend(lost);
                        if wrote {
                            self.saved();
                        }
                        if a.is_ok()
                            && matches!(
                                op,
                                Some("remember" | "forget" | "import" | "revert" | "folder" | "mark" | "choose")
                            )
                        {
                            self.saved();
                        }
                        match op {
                            Some("status") => a.map(|a| self.with_alerts(format!("open, {a}\n{}", self.times()))),
                            Some("remember" | "search" | "read" | "query" | "forget") => a.map(|a| self.with_alerts(a)),
                            _ => a,
                        }
                    }
                },
            };
            if c.send(&envelope(answer)).is_err() {
                return;
            }
        }
    }

    /// Tells the screens, and whoever updates the copies.
    fn saved(&self) {
        self.changes.fetch_add(1, Relaxed);
        *guard(&self.changed.0) = true;
        self.changed.1.notify_one();
    }

    fn times(&self) -> String {
        let (idle, total) = (self.limits.idle, self.limits.total.saturating_sub(self.began.elapsed()));
        match (idle == NEVER, self.limits.total == NEVER) {
            (true, true) => "stays open until you lock it".into(),
            (true, false) => format!("locks in {}", span(total)),
            _ => format!("locks after {} without use", span(idle.min(total))),
        }
    }
}

/// When each copy last went well, kept between sessions.
struct Good(Vec<(String, Json)>, bool);

impl Good {
    fn load(dir: &Path) -> Good {
        let j = std::fs::read_to_string(dir.join(GOOD)).ok().and_then(|t| Json::parse(&t).ok());
        Good(j.and_then(|j| j.obj().map(<[_]>::to_vec)).unwrap_or_default(), false)
    }

    fn at(&self, place: &Place) -> Option<u64> {
        self.0.iter().find(|(p, _)| *p == place.0).and_then(|(_, at)| at.int())
    }

    fn set(&mut self, place: &Place, at: u64) {
        // Once an hour is precise enough, and spares the disk.
        if self.at(place).is_none_or(|old| old + 3600 < at || old > at) {
            self.0.retain(|(p, _)| *p != place.0);
            self.0.push((place.0.clone(), at.into()));
            self.1 = true;
        }
    }

    fn stale(&self, place: &Place, e: &str) -> Option<String> {
        let days = now().saturating_sub(self.at(place)?);
        (days > STALE).then(|| format!("copy in {} not updated for {} days: {e}", place.0, days / 86400))
    }

    fn save(&self, dir: &Path) {
        if self.1 {
            let _ = paios_vault::replace_file(&dir.join(GOOD), Json::Obj(self.0.clone()).to_string().as_bytes());
        }
    }
}

fn now() -> u64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Rounded up, in the largest unit that fits.
pub fn span(d: Duration) -> String {
    match d.as_secs() {
        s @ 0..60 => format!("{s} s"),
        s @ 60..7200 => format!("{} min", s.div_ceil(60)),
        s @ 7200..172_800 => format!("{} h", s.div_ceil(3600)),
        s => format!("{} days", s.div_ceil(86400)),
    }
}

/// Runs in the new process. The password comes through the standard input, so
/// that it never shows up among the arguments.
pub fn run(root: &Path, state: &Path, limits: Limits) -> ! {
    paios_platform::harden();
    let begin = || -> Result<(Service, Listener, PathBuf, Option<String>), String> {
        let mut password = String::new();
        std::io::stdin().lock().read_line(&mut password).map_err(|e| e.to_string())?;
        let dir = channel_dir(root, state)?;
        let settings = Settings::load(&dir)?;
        // Meanwhile, because the password takes about as long.
        let model = (settings.meaning() == Ok(true)).then(|| {
            let dir = dir.clone();
            std::thread::spawn(move || model::open(&dir))
        });
        let copies = settings.copies;
        let folders: Vec<PathBuf> = copies.iter().map(|c| c.folder(&dir)).collect();
        let open =
            || Service::open(root, state, &folders, password.trim_end_matches('\n').as_bytes(), paios_platform::random);
        let mut service = open();
        let began = Instant::now();
        // The one that is closing no longer answers, but may still be writing
        // the last copy.
        while matches!(service, Err(Error::InUse))
            && began.elapsed() < CLOSING
            && !matches!(channel::connect(&dir), Ok(Some(_)))
        {
            std::thread::sleep(Duration::from_millis(100));
            service = open();
        }
        if matches!(service, Err(Error::WrongPassword)) && copies.iter().any(Place::is_remote) {
            // It may have been changed on another computer.
            copies.iter().for_each(|c| drop(c.pull(&dir)));
            service = open();
        }
        let mut bytes = password.into_bytes();
        paios_crypto::wipe(&mut bytes);
        let mut service = service.map_err(|e| e.to_string())?;
        // Without it, the search goes by words, and the person is told.
        let model = model.map(|m| m.join().unwrap_or_else(|_| Err(model::LOST.into())));
        let lost = model.and_then(|m| m.and_then(|m| service.learn(Some(m))).err());
        let listener = Listener::bind(&dir, paios_platform::random).map_err(|e| e.to_string())?;
        Ok((service, listener, dir, lost))
    };
    let say = |a| {
        let mut out = std::io::stdout();
        let _ = writeln!(out, "{}", envelope(a)).and_then(|()| out.flush());
    };
    let (service, listener, dir, lost) = match begin() {
        Ok(x) => x,
        Err(e) => {
            say(Err(e));
            std::process::exit(1)
        }
    };
    let status = service.status();
    let now = Moment::now();
    let copier = service.copier();
    let session = Arc::new(Session {
        root: root.into(),
        service: Mutex::new(Some(service)),
        listener,
        dir,
        limits,
        allowed: Mutex::default(),
        began: now,
        used: Mutex::new(now),
        copier,
        copying: Mutex::default(),
        changed: Default::default(),
        changes: AtomicU64::new(0),
        alerts: Mutex::new(lost.into_iter().collect()),
        live: Mutex::default(),
        skills: Skills::default(),
        secrets: Secrets::default(),
    });
    let timer = session.clone();
    std::thread::spawn(move || {
        loop {
            let left = timer.remaining();
            if left.is_zero() {
                timer.close(None);
            }
            timer.save_sessions(|l| l.saved.elapsed() >= record::SAVE);
            // Short naps, because sleeping stops counting while the computer
            // itself is asleep.
            std::thread::sleep(left.min(Duration::from_secs(60)));
        }
    });
    let copies = session.clone();
    std::thread::spawn(move || copies.keep_copies());
    say(Ok(status));
    loop {
        if let Ok(Some(c)) = session.listener.accept() {
            let s = session.clone();
            std::thread::spawn(move || s.serve(c));
        }
    }
}

fn channel_dir(root: &Path, state: &Path) -> Result<PathBuf, String> {
    Ok(state.join(paios_vault::id(root).map_err(|e| e.to_string())?))
}

/// Starts the process that keeps the vault open.
pub fn unlock(root: &Path, state: &Path, password: &str, limits: &Limits) -> Result<String, String> {
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut command = Command::new(me);
    command
        .arg("serve-vault")
        .args([root, state])
        .args([limits.idle.as_secs().to_string(), limits.total.as_secs().to_string()])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut child = paios_platform::detach(&mut command).spawn().map_err(|e| e.to_string())?;
    let mut input = child.stdin.take().expect("piped above");
    for part in [password, "\n"] {
        input.write_all(part.as_bytes()).map_err(|e| e.to_string())?;
    }
    drop(input);
    let mut line = String::new();
    let output = child.stdout.take().expect("piped above");
    std::io::BufReader::new(output).read_line(&mut line).map_err(|e| e.to_string())?;
    // Whoever goes on running must not keep the remains of the one that ended.
    std::thread::spawn(move || child.wait());
    let status = open_envelope(&line)?;
    crate::window::forget(&channel_dir(root, state)?);
    Ok(status)
}

fn open_envelope(line: &str) -> Result<String, String> {
    let j = Json::parse(line.trim()).map_err(|_| "the vault process stopped unexpectedly".to_string())?;
    let text = |k| j.get(k).and_then(Json::str).map(String::from);
    text("ok").ok_or_else(|| text("error").unwrap_or_else(|| "unexpected answer".into()))
}

pub struct Client(Connection);

impl Client {
    /// Nothing means the vault is locked.
    pub fn connect(root: &Path, state: &Path) -> Result<Option<Client>, String> {
        Ok(channel::connect(&channel_dir(root, state)?).map_err(|e| e.to_string())?.map(Client))
    }

    pub fn ask(&mut self, op: &str, fields: Vec<(String, Json)>) -> Result<String, String> {
        let Json::Obj(mut all) = object([("op", op.into())]) else { unreachable!() };
        all.extend(fields);
        self.forward(&Json::Obj(all))
    }

    fn forward(&mut self, request: &Json) -> Result<String, String> {
        self.exchange(request).unwrap_or_else(|| Err("the vault was locked meanwhile".into()))
    }

    /// Nothing means that the other side is gone.
    pub fn exchange(&mut self, request: &Json) -> Option<Result<String, String>> {
        self.0.send(&request.to_string()).ok()?;
        Some(open_envelope(&self.0.receive().ok()??))
    }
}
