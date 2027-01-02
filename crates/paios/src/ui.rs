//! The screens, in the person's own browser.
//!
//! A small process answers only to this computer, hands out the page and
//! passes requests on to the vault's process. It keeps no notes and no keys,
//! and ends by itself when the page is closed.
//!
//! Any program here, and any site open in the browser, can try to talk to a
//! local port. So each request needs a key that only the page has: it gets it
//! in exchange for a ticket that is part of the address and works once.

use crate::clients::{Clients, widens};
use crate::remote::{self, Trouble};
use crate::session::{self, Client};
use crate::settings::Settings;
use crate::window::Window;
use crate::{Fail, LOCKED_HINT, Place, connect, skills};
use paios_core::Access;
use paios_core::json::{Json, object};
use paios_crypto::{PasswordCost, wipe};
use paios_platform::{channel::same, random};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// Everything the page needs. Nothing comes from the internet.
const FILES: [(&str, &str, &[u8]); 13] = [
    ("/", "text/html; charset=utf-8", include_bytes!("../ui/index.html")),
    ("/app.css", "text/css; charset=utf-8", include_bytes!("../ui/app.css")),
    ("/app.js", "text/javascript; charset=utf-8", include_bytes!("../ui/app.js")),
    ("/files.js", "text/javascript; charset=utf-8", include_bytes!("../ui/files.js")),
    ("/secrets.js", "text/javascript; charset=utf-8", include_bytes!("../ui/secrets.js")),
    ("/skills.js", "text/javascript; charset=utf-8", include_bytes!("../ui/skills.js")),
    ("/wiki.js", "text/javascript; charset=utf-8", include_bytes!("../ui/wiki.js")),
    ("/window.html", "text/html; charset=utf-8", include_bytes!("../ui/window.html")),
    ("/window.js", "text/javascript; charset=utf-8", include_bytes!("../ui/window.js")),
    ("/languages.js", "text/javascript; charset=utf-8", include_bytes!("../ui/languages.js")),
    ("/font.woff2", "font/woff2", include_bytes!("../ui/font.woff2")),
    ("/font-ext.woff2", "font/woff2", include_bytes!("../ui/font-ext.woff2")),
    ("/icon.svg", "image/svg+xml", include_bytes!("../ui/icon.svg")),
];

/// Notes may bring hostile text. Even if some of it became part of the page,
/// it could not run nor send anything out.
const HEADERS: &str = "Cache-Control: no-store\r\n\
Content-Security-Policy: default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; \
font-src 'self'; connect-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'\r\n\
Cross-Origin-Opener-Policy: same-origin\r\nCross-Origin-Resource-Policy: same-origin\r\n\
Referrer-Policy: no-referrer\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n";

/// What goes to the vault's process as it came.
const PASSED: [&str; 17] = [
    "seen",
    "choose",
    "mark",
    "secrets",
    "secret",
    "skills",
    "skill",
    "notes",
    "revisions",
    "folder",
    "remember",
    "forget",
    "revert",
    "allow",
    "reveal",
    "hide",
    "look",
];

/// An open page asks something at least once a minute.
const ALONE: Duration = Duration::from_secs(300);
const TICKET: Duration = Duration::from_secs(60);
const HEAD: u64 = 16 * 1024;
const BODY: usize = 4 << 20;
const AT_ONCE: usize = 64;

pub struct Ui {
    pub place: Place,
    /// With it, this is only the window that asks for the password.
    pub window: Option<Window>,
    /// As the browser must write it, or else a site took over some name.
    host: String,
    key: String,
    ticket: Mutex<Option<String>>,
    began: Instant,
    heard: Mutex<Instant>,
    /// One connection for the page, because private notes are shown only to
    /// the connection that gave the password.
    vault: Mutex<Option<Client>>,
    busy: AtomicUsize,
    /// Skills outside the vault, which the person is looking at.
    shelf: Mutex<skills::Shelf>,
}

pub fn guard<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn secret() -> Result<String, String> {
    let mut b = [0; 32];
    random(&mut b).map_err(|e| e.to_string())?;
    Ok(b.iter().map(|b| format!("{b:02x}")).collect())
}

/// Starts the process and gives the address of the page.
pub fn start(place: &Place) -> Result<String, String> {
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut c = Command::new(me);
    c.arg("serve-ui").args([&place.root, &place.state]);
    c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    let mut child = paios_platform::detach(&mut c).spawn().map_err(|e| e.to_string())?;
    let mut line = String::new();
    let out = child.stdout.take().expect("piped above");
    BufReader::new(out).read_line(&mut line).map_err(|e| e.to_string())?;
    let line = line.trim();
    if line.starts_with("http://") { Ok(line.into()) } else { Err(format!("could not start: {line}")) }
}

/// Runs in the new process.
pub fn run(place: Place) -> ! {
    paios_platform::harden();
    let (ui, address) = match begin(place, None) {
        Ok(x) => x,
        Err(e) => {
            println!("{e}");
            std::process::exit(1)
        }
    };
    println!("{address}");
    while guard(&ui.heard).elapsed() <= ALONE {
        std::thread::sleep(Duration::from_secs(20));
    }
    std::process::exit(0)
}

/// Starts answering, and gives the address that opens the page.
pub fn begin(place: Place, window: Option<Window>) -> Result<(Arc<Ui>, String), String> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).map_err(|e| e.to_string())?;
    let host = listener.local_addr().map_err(|e| e.to_string())?.to_string();
    let ticket = secret()?;
    let address = format!("http://{host}/{}#{ticket}", if window.is_some() { "window.html" } else { "" });
    let now = Instant::now();
    let ui = Arc::new(Ui {
        place,
        window,
        host,
        key: secret()?,
        ticket: Mutex::new(Some(ticket)),
        began: now,
        heard: Mutex::new(now),
        vault: Mutex::default(),
        busy: AtomicUsize::new(0),
        shelf: Mutex::default(),
    });
    let all = ui.clone();
    std::thread::spawn(move || {
        loop {
            let Ok((stream, _)) = listener.accept() else { continue };
            if all.busy.fetch_add(1, SeqCst) >= AT_ONCE {
                all.busy.fetch_sub(1, SeqCst);
                continue;
            }
            let ui = all.clone();
            std::thread::spawn(move || {
                let _ = ui.serve(stream);
                ui.busy.fetch_sub(1, SeqCst);
            });
        }
    });
    Ok((ui, address))
}

struct Request {
    method: String,
    path: String,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl Request {
    fn read(stream: &TcpStream) -> std::io::Result<Option<Request>> {
        let mut input = BufReader::new(stream);
        let mut head = (&mut input).take(HEAD);
        let mut line = String::new();
        head.read_line(&mut line)?;
        let mut words = line.split(' ').map(String::from);
        let (Some(method), Some(path)) = (words.next(), words.next()) else { return Ok(None) };
        let mut headers = Vec::new();
        loop {
            let mut line = String::new();
            if head.read_line(&mut line)? == 0 {
                return Ok(None);
            }
            let line = line.trim_end();
            if line.is_empty() {
                break;
            }
            let Some((k, v)) = line.split_once(':') else { return Ok(None) };
            headers.push((k.to_ascii_lowercase(), v.trim().to_string()));
        }
        let mut r = Request { method, path, headers, body: Vec::new() };
        match r.header("content-length").map(str::parse::<usize>) {
            None => {}
            Some(Ok(n)) if n <= BODY => {
                r.body = vec![0; n];
                input.read_exact(&mut r.body)?;
            }
            Some(_) => return Ok(None),
        }
        Ok(Some(r))
    }

    fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
    }
}

/// Why something was not done.
pub enum No {
    Locked,
    Said(String),
}

impl From<String> for No {
    fn from(s: String) -> No {
        No::Said(s)
    }
}

impl From<Fail> for No {
    fn from(f: Fail) -> No {
        match f {
            Fail::Locked => No::Locked,
            Fail::Usage(s) | Fail::Other(s) => No::Said(s),
        }
    }
}

impl From<Trouble> for No {
    fn from(t: Trouble) -> No {
        crate::outside(t).into()
    }
}

impl From<paios_vault::Error> for No {
    fn from(e: paios_vault::Error) -> No {
        No::Said(e.to_string())
    }
}

pub type Done = Result<Json, No>;

pub fn done() -> Done {
    Ok(Json::Bool(true))
}

pub fn text<'a>(r: &'a Json, k: &str) -> Result<&'a str, String> {
    r.get(k).and_then(Json::str).filter(|s| !s.is_empty()).ok_or_else(|| format!("missing {k}"))
}

/// A request may have brought the password.
fn scrub(j: Json) {
    match j {
        Json::Str(s) => wipe(&mut s.into_bytes()),
        Json::Arr(a) => a.into_iter().for_each(scrub),
        Json::Obj(o) => o.into_iter().for_each(|(_, v)| scrub(v)),
        _ => {}
    }
}

impl Ui {
    /// Whether the page is there.
    pub fn entered(&self) -> bool {
        guard(&self.ticket).is_none()
    }

    fn serve(&self, stream: TcpStream) -> std::io::Result<()> {
        stream.set_read_timeout(Some(Duration::from_secs(10)))?;
        stream.set_write_timeout(Some(Duration::from_secs(60)))?;
        let Some(mut r) = Request::read(&stream)? else { return reply(&stream, 400, "text/plain", b"") };
        // A site whose name was made to point here still says its own name.
        if r.header("host") != Some(&self.host) {
            return reply(&stream, 403, "text/plain", b"");
        }
        if r.method == "GET" {
            return match FILES.iter().find(|(path, _, _)| *path == r.path) {
                Some((_, kind, bytes)) => reply(&stream, 200, kind, bytes),
                None => reply(&stream, 404, "text/plain", b""),
            };
        }
        let home = format!("http://{}", self.host);
        if r.method != "POST" || r.path != "/ask" || r.header("origin").is_some_and(|o| o != home) {
            return reply(&stream, 403, "text/plain", b"");
        }
        let request = std::str::from_utf8(&r.body).ok().and_then(|t| Json::parse(t).ok());
        wipe(&mut r.body);
        let Some(request) = request else { return reply(&stream, 400, "text/plain", b"") };
        let op = request.get("op").and_then(Json::str).unwrap_or("");
        let (code, answer) = if op == "enter" {
            match self.enter(request.get("ticket").and_then(Json::str).unwrap_or("")) {
                Some(key) => (200, object([("ok", key.into())])),
                None => (401, Json::Null),
            }
        } else if !r.header("x-paios").is_some_and(|k| same(k.as_bytes(), self.key.as_bytes())) {
            (401, Json::Null)
        } else {
            *guard(&self.heard) = Instant::now();
            match self.answer(op, &request) {
                Ok(j) => (200, object([("ok", j)])),
                Err(No::Locked) => (423, object([("error", LOCKED_HINT.into())])),
                Err(No::Said(e)) => (200, object([("error", e.into())])),
            }
        };
        scrub(request);
        reply(&stream, code, "application/json", answer.to_string().as_bytes())
    }

    /// The key of the page, for whoever brings the ticket first.
    fn enter(&self, ticket: &str) -> Option<String> {
        let mut kept = guard(&self.ticket);
        let good = kept.as_ref().is_some_and(|t| same(t.as_bytes(), ticket.as_bytes()));
        if !good || self.began.elapsed() > TICKET {
            return None;
        }
        *kept = None;
        *guard(&self.heard) = Instant::now();
        Some(self.key.clone())
    }

    /// Passes a request on, over the connection of the page.
    fn pass(&self, r: &Json) -> Result<String, No> {
        let mut vault = guard(&self.vault);
        // The one left from before may have ended while nobody used it.
        for old in [true, false] {
            if !old || vault.is_none() {
                *vault = Some(self.place.client()?);
            }
            if let Some(answer) = vault.as_mut().and_then(|c| c.exchange(r)) {
                return Ok(answer?);
            }
            *vault = None;
        }
        Err(No::Locked)
    }

    /// Whether this is the password, without showing anything to the page.
    fn check(&self, r: &Json) -> Result<(), No> {
        let password = text(r, "password")?;
        self.place.client()?.ask("reveal", vec![("password".into(), password.into())])?;
        Ok(())
    }

    fn answer(&self, op: &str, r: &Json) -> Done {
        let place = &self.place;
        if let Some(w) = &self.window {
            return w.answer(place, op, r);
        }
        let random = paios_platform::random;
        match op {
            "state" => self.state(),
            _ if PASSED.contains(&op) => Ok(self.pass(r)?.into()),
            "lock" => {
                let answer = self.pass(r);
                *guard(&self.vault) = None;
                answer.map(Json::Str).or_else(|no| if matches!(no, No::Locked) { done() } else { Err(no) })
            }
            "unlock" => {
                place.mine()?;
                if place.client().is_ok() {
                    return done();
                }
                let limits = Settings::load(&place.private()?)?.limits()?;
                session::unlock(&place.root, &place.state, text(r, "password")?, &limits)?;
                done()
            }
            "create" => {
                let password = text(r, "password")?;
                crate::strong(password)?;
                let cost = PasswordCost::DEFAULT;
                let key = paios_vault::create(&place.root, &place.state, password.as_bytes(), cost, random)?;
                self.paper(Some(key))
            }
            "recover" => {
                place.mine()?;
                let (key, new) = (text(r, "key")?, text(r, "new")?);
                crate::strong(new)?;
                paios_vault::recover(&place.root, key, new.as_bytes(), PasswordCost::DEFAULT, random)?;
                crate::tell_copies(place);
                done()
            }
            "password" => {
                place.mine()?;
                let (old, new) = (text(r, "password")?, text(r, "new")?);
                crate::strong(new)?;
                let cost = PasswordCost::DEFAULT;
                paios_vault::change_password(&place.root, old.as_bytes(), new.as_bytes(), cost, random)?;
                crate::tell_copies(place);
                done()
            }
            "recovery" => {
                place.mine()?;
                let key = paios_vault::change_recovery(&place.root, text(r, "password")?.as_bytes(), true, random)?;
                crate::tell_copies(place);
                self.paper(key)
            }
            "bring" => {
                let copy = self.destination(r, false)?;
                let day = r.get("at").and_then(Json::str).filter(|d| !d.is_empty());
                let restored = crate::bring(place, copy, day)?;
                Ok(object([("code", restored.code.map_or(Json::Null, Json::Str))]))
            }
            "copy" => {
                let copy = crate::add_copy(place, self.destination(r, true)?)?;
                // Filled in the background: the first time may take long.
                let other = place.client();
                std::thread::spawn(move || other.map(|mut c| c.ask("sync", vec![])));
                Ok(copy.0.into())
            }
            "uncopy" => {
                crate::remove_copy(place, remote::Place(text(r, "place")?.into()))?;
                done()
            }
            "every" => {
                let dir = place.private()?;
                let mut s = Settings::load(&dir)?;
                s.set_every(&remote::Place(text(r, "place")?.into()), text(r, "time")?)?;
                s.save(&dir)?;
                done()
            }
            "github" => Ok(crate::github::state()?),
            "signin" => Ok(crate::github::sign_in()?),
            // None, also if the program is missing: the screen says how to get it.
            "clouds" => Ok(Json::Arr(remote::clouds().unwrap_or_default().into_iter().map(Json::Str).collect())),
            "sync" => Ok(place.client()?.ask("sync", vec![])?.into()),
            "settings" => {
                let dir = place.private()?;
                let mut s = Settings::load(&dir)?;
                for (k, v) in [
                    ("idle", &mut s.idle),
                    ("max", &mut s.max),
                    ("versions", &mut s.versions),
                    ("sessions", &mut s.sessions),
                    ("profile", &mut s.profile),
                    ("aging", &mut s.aging),
                    ("old", &mut s.old),
                    ("window", &mut s.window),
                    ("language", &mut s.language),
                ] {
                    if let Some(new) = r.get(k).and_then(Json::str) {
                        *v = new.into();
                    }
                }
                s.save(&dir)?;
                done()
            }
            "meaning" => Ok(crate::model::turn(place, r.get("on").and_then(Json::bool) == Some(true))?.into()),
            "skill-find" | "skill-read" | "skill-add" => Ok(skills::page(place, &mut guard(&self.shelf), r)?),
            "ai" => self.ai(r),
            "disconnect" => Ok(connect::remove(text(r, "name")?, place)?.into()),
            other => Err(No::Said(format!("unknown operation {other}"))),
        }
    }

    fn destination(&self, r: &Json, create: bool) -> Result<remote::Place, No> {
        let place = crate::github::place(remote::Place(text(r, "place")?.trim().into()), create)?;
        place.check()?;
        Ok(place)
    }

    /// What must go to paper.
    fn paper(&self, key: Option<String>) -> Done {
        let code = paios_vault::code(&self.place.root)?;
        Ok(object([("key", key.map_or(Json::Null, Json::Str)), ("code", code.into())]))
    }

    /// Changes what an AI may do. More than it had takes the password.
    fn ai(&self, r: &Json) -> Done {
        let name = text(r, "name")?;
        let mut all = Clients::load(&self.place.private()?)?;
        let old = all.get(name).cloned().ok_or_else(|| format!("{name} is not connected"))?;
        let spaces = match r.get("spaces") {
            None | Some(Json::Null) => None,
            Some(v) => {
                let list =
                    v.arr().and_then(|a| a.iter().map(|s| s.str().map(String::from)).collect::<Option<Vec<_>>>());
                Some(list.ok_or("bad spaces".to_string())?)
            }
        };
        let write = r.get("write").and_then(Json::bool).ok_or("missing write".to_string())?;
        let new = Access { write, spaces, ..old.clone() };
        if widens(&old, &new) {
            self.check(r)?;
        }
        all.set(new)?;
        done()
    }

    fn state(&self) -> Done {
        let place = &self.place;
        let version = ("version", env!("CARGO_PKG_VERSION").into());
        if !place.root.join("vault.json").exists() {
            return Ok(object([("vault", false.into()), version]));
        }
        let warning = match place.mine() {
            Err(Fail::Other(e)) => e.into(),
            _ => Json::Null,
        };
        let dir = place.private()?;
        let s = Settings::load(&dir)?;
        let texts = |list: &[String]| Json::Arr(list.iter().map(|t| t.as_str().into()).collect());
        let ais = Clients::load(&dir)?.list.into_iter().map(|a| {
            let spaces = a.spaces.as_deref().map_or(Json::Null, texts);
            object([("name", a.name.into()), ("write", a.write.into()), ("spaces", spaces)])
        });
        let mut days: Vec<String> =
            s.copies.iter().flat_map(|c| paios_vault::versions(&c.folder(&dir)).unwrap_or_default()).collect();
        days.sort();
        days.dedup();
        let every = Json::Arr(s.copies.iter().map(|c| s.every(c).into()).collect());
        let copies: Vec<String> = s.copies.iter().map(|c| c.0.clone()).collect();
        Ok(object([
            ("vault", true.into()),
            ("open", place.client().is_ok().into()),
            ("warning", warning),
            ("code", paios_vault::code(&place.root).map_or(Json::Null, Json::Str)),
            ("idle", s.idle.into()),
            ("max", s.max.into()),
            ("versions", s.versions.into()),
            ("sessions", s.sessions.into()),
            ("profile", s.profile.into()),
            ("aging", s.aging.into()),
            ("old", s.old.into()),
            ("window", s.window.into()),
            ("meaning", s.meaning.into()),
            ("language", s.language.into()),
            ("ais", Json::Arr(ais.collect())),
            ("copies", texts(&copies)),
            ("every", every),
            ("days", texts(&days)),
            version,
        ]))
    }
}

fn reply(mut s: &TcpStream, code: u16, kind: &str, body: &[u8]) -> std::io::Result<()> {
    let head = format!("HTTP/1.1 {code} -\r\nContent-Type: {kind}\r\nContent-Length: {}\r\n{HEADERS}\r\n", body.len());
    s.write_all(head.as_bytes())?;
    s.write_all(body)?;
    s.flush()
}
