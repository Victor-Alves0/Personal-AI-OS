//! The open vault. This process exists only between unlock and lock: closing
//! is ending it, so no key can be left behind.

use crate::clients::{Clients, OPERATIONS};
use crate::service::{Service, envelope, is_of};
use crate::settings::{NEVER, Settings};
use paios_core::json::{Json, object};
use paios_core::{Access, Id};
use paios_platform::channel::{self, Connection, Listener};
use paios_vault::{Copier, Error, Retention, Rules, Seen};
use std::collections::{HashMap, HashSet};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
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
    /// What the person must know, and goes along with the next answer.
    alerts: Mutex<Vec<String>>,
}

#[derive(Default)]
struct Copying {
    seen: HashMap<PathBuf, Seen>,
    /// How the last pass went, for each folder.
    last: Vec<(PathBuf, Result<u64, String>)>,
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
        let service = guard(&self.service).take();
        if let Some(mut s) = service {
            s.finish();
            guard(&self.copying).erased = s.erased();
            // Still holding the vault, so that nobody opens it meanwhile.
            self.copy();
            drop(s);
        }
        if let Some(c) = last {
            let _ = c.send(&envelope(Ok("locked".into())));
        }
        std::process::exit(0)
    }

    /// Makes the copies equal to the vault and receives what is new in them.
    fn copy(&self) -> String {
        let mut state = guard(&self.copying);
        *guard(&self.changed.0) = false;
        // At the end the vault was already taken away, and sealed.
        let sealed = guard(&self.service).as_mut().map_or(Ok(()), Service::seal);
        let mut found = HashSet::new();
        found.extend(sealed.and_then(|()| self.copier.check().map_err(|e| e.to_string())).err());
        let settings = Settings::load(&self.dir);
        let retention = settings.as_ref().ok().and_then(|s| s.retention().ok()).unwrap_or(Retention::DEFAULT);
        let folders = settings.map(|s| s.copies).unwrap_or_default();
        if let Some(s) = guard(&self.service).as_ref() {
            state.erased = s.erased();
        }
        let erased = state.erased.clone();
        let mut last = Vec::new();
        for folder in folders {
            let seen = state.seen.entry(folder.clone()).or_default();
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
            };
            let result = match self.copier.run(&folder, false, seen, &rules) {
                Ok(r) => {
                    if let (false, Some(s)) = (r.received.is_empty(), guard(&self.service).as_mut()) {
                        s.receive(r.received);
                    }
                    found.extend(r.problems.iter().map(|p| format!("copy in {}: {p}", folder.display())));
                    if r.problems.is_empty() { Ok(now()) } else { Err(r.problems.join("; ")) }
                }
                // A disk left at home is not news.
                Err(Error::Away) => Err(Error::Away.to_string()),
                Err(e) => {
                    found.insert(format!("copy in {}: {e}", folder.display()));
                    Err(e.to_string())
                }
            };
            last.push((folder, result));
        }
        state.last = last;
        guard(&self.alerts).extend(found.difference(&state.told).cloned());
        state.told = found;
        drop(state);
        self.copies()
    }

    /// One line per copy.
    fn copies(&self) -> String {
        let line = |(folder, result): &(PathBuf, Result<u64, String>)| match result {
            Ok(at) => {
                let ago = span(Duration::from_secs(now().saturating_sub(*at)));
                format!("{}: up to date, checked {ago} ago", folder.display())
            }
            Err(e) => format!("{}: {e}", folder.display()),
        };
        guard(&self.copying).last.iter().map(line).collect::<Vec<_>>().join("\n")
    }

    /// Copies soon after each change, and looks for news now and then.
    fn keep_copies(&self) {
        loop {
            self.copy();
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
        let folders = Settings::load(&self.dir)?.copies;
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

    /// What this request may see. Private notes ask for the password each time,
    /// because an AI that can run commands passes for the person.
    fn access(&self, base: &Access, is_client: bool, r: &Json) -> Result<Access, String> {
        let private = match r.get("password").and_then(Json::str) {
            _ if is_client => self.is_allowed(&base.name),
            Some(p) => self.check(p).map(|()| true)?,
            None => false,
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
                    op if is_client && !op.is_some_and(|op| OPERATIONS.contains(&op)) => {
                        Err("not allowed: only the person can do this".into())
                    }
                    Some("allow") => self.allow(&r),
                    Some("sync") => Ok(self.copy()),
                    Some("copies") => Ok(self.copies()),
                    Some("lock") => self.close(Some(&mut c)),
                    op => {
                        // Asking for the status is not using the vault.
                        if op != Some("status") {
                            *guard(&self.used) = Moment::now();
                        }
                        let a = self.access(&access, is_client, &r).and_then(|access| {
                            if let (false, Some(day)) = (is_client, r.get("at").and_then(Json::str)) {
                                return self.past(&access, &r, day);
                            }
                            let mut service = guard(&self.service);
                            service.as_mut().ok_or("locked")?.answer(&access, &r)
                        });
                        if a.is_ok() && matches!(op, Some("remember" | "forget" | "import" | "revert")) {
                            *guard(&self.changed.0) = true;
                            self.changed.1.notify_one();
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

    fn times(&self) -> String {
        let (idle, total) = (self.limits.idle, self.limits.total.saturating_sub(self.began.elapsed()));
        match (idle == NEVER, self.limits.total == NEVER) {
            (true, true) => "stays open until you lock it".into(),
            (true, false) => format!("locks in {}", span(total)),
            _ => format!("locks after {} without use", span(idle.min(total))),
        }
    }
}

fn now() -> u64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Rounded up, in the largest unit that fits.
fn span(d: Duration) -> String {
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
    let begin = || -> Result<(Service, Listener, PathBuf), String> {
        let mut password = String::new();
        std::io::stdin().lock().read_line(&mut password).map_err(|e| e.to_string())?;
        let dir = channel_dir(root, state)?;
        let copies = Settings::load(&dir)?.copies;
        let service =
            Service::open(root, state, &copies, password.trim_end_matches('\n').as_bytes(), paios_platform::random);
        let mut bytes = password.into_bytes();
        paios_crypto::wipe(&mut bytes);
        let service = service.map_err(|e| e.to_string())?;
        let listener = Listener::bind(&dir, paios_platform::random).map_err(|e| e.to_string())?;
        Ok((service, listener, dir))
    };
    let say = |a| {
        let mut out = std::io::stdout();
        let _ = writeln!(out, "{}", envelope(a)).and_then(|()| out.flush());
    };
    let (service, listener, dir) = match begin() {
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
        alerts: Mutex::default(),
    });
    let timer = session.clone();
    std::thread::spawn(move || {
        loop {
            let left = timer.remaining();
            if left.is_zero() {
                timer.close(None);
            }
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
    input.write_all(format!("{password}\n").as_bytes()).map_err(|e| e.to_string())?;
    drop(input);
    let mut line = String::new();
    let output = child.stdout.take().expect("piped above");
    std::io::BufReader::new(output).read_line(&mut line).map_err(|e| e.to_string())?;
    open_envelope(&line)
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
        self.0.send(&Json::Obj(all).to_string()).map_err(|e| e.to_string())?;
        match self.0.receive().map_err(|e| e.to_string())? {
            Some(line) => open_envelope(&line),
            None => Err("the vault was locked meanwhile".into()),
        }
    }
}
