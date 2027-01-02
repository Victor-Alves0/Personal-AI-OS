//! Passwords and keys that the AIs use without reading. The open vault adds
//! them to the request on its way out, and only to the sites that the person
//! chose. It hands a value over in two cases: to the person, with the
//! password, and to a command in the terminal, if the person lets it.

pub mod send;
mod talk;

pub use talk::{command, list, run};

use crate::clients::Clients;
use crate::service::{Service, need, now, number};
use crate::skills::visible;
use crate::window;
use paios_core::json::{Json, object};
use paios_core::secret::{How, TERMINAL, is_reserved, site};
use paios_core::{Body, Id, Secret, Used};
use send::{Reply, Request, Until};
use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

type Answer = Result<String, String>;

/// The AIs that have one, for the bridge to offer the tool only to them, also
/// with the vault locked.
const HINT: &str = "secrets.json";
/// What an AI reads of an answer, unless it asks for more.
const SHOWN: usize = 8000;
const MOST_SHOWN: usize = 100_000;
const BODY: usize = 256 << 10;
/// How long uses are kept.
pub const KEPT: u64 = 90 * 86400;
/// After a refusal, before asking the person again.
const REST: Duration = Duration::from_secs(300);

fn guard<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Whether this AI is offered the tool.
pub fn offered(dir: &Path, ai: &str) -> bool {
    let list = std::fs::read_to_string(dir.join(HINT)).ok().and_then(|t| Json::parse(&t).ok());
    list.is_some_and(|j| j.arr().unwrap_or(&[]).iter().any(|a| a.str() == Some(ai)))
}

/// Tells the bridge which AIs have a secret to use.
pub fn hint(service: &Mutex<Option<Service>>, dir: &Path) {
    let Some(mut ais) = guard(service).as_ref().map(|s| {
        s.store.secrets.list().iter().flat_map(|s| s.ais.keys().cloned()).filter(|a| a != TERMINAL).collect::<Vec<_>>()
    }) else {
        return;
    };
    ais.sort();
    ais.dedup();
    let text = Json::Arr(ais.into_iter().map(Json::Str).collect()).to_string();
    if std::fs::read_to_string(dir.join(HINT)).ok().as_ref() != Some(&text) {
        let _ = paios_vault::replace_file(&dir.join(HINT), text.as_bytes());
    }
}

/// What the open vault keeps about them while it is open.
#[derive(Default)]
pub struct Secrets {
    /// Released by the person for a while, by AI.
    released: Mutex<HashMap<(String, Id), Until>>,
    /// Refused a moment ago.
    refused: Mutex<HashMap<(String, Id), Until>>,
    /// One question at a time in front of the person.
    asking: Mutex<()>,
}

fn is_less(old: Option<bool>, new: Option<bool>) -> bool {
    new.is_none() || (old, new) == (Some(true), Some(false)) || old == new
}

fn mode(word: &str) -> Result<Option<bool>, String> {
    match word {
        "off" => Ok(None),
        "ask" => Ok(Some(false)),
        "free" => Ok(Some(true)),
        _ => Err("use off, ask or free".into()),
    }
}

fn word(mode: Option<bool>) -> &'static str {
    match mode {
        None => "off",
        Some(false) => "ask",
        Some(true) => "free",
    }
}

fn texts(v: &[String]) -> Json {
    Json::Arr(v.iter().map(|s| s.as_str().into()).collect())
}

impl Secrets {
    /// Answers the person. Never gives a value without the password, and asks
    /// for it in whatever would send one somewhere else.
    pub fn answer(
        &self,
        service: &Mutex<Option<Service>>,
        dir: &Path,
        r: &Json,
        check: impl Fn(&str) -> Result<(), String>,
    ) -> Answer {
        let clients = Clients::load(dir)?;
        if r.get("op").and_then(Json::str) == Some("secrets") {
            let service = guard(service);
            let s = service.as_ref().ok_or("locked")?;
            let logged = r.get("do").and_then(Json::str) == Some("log");
            return Ok(if logged { log(s) } else { all(s, &clients) }.to_string());
        }
        let ok = || check(need(r, "password")?);
        let plain = |e: paios_core::Error| e.to_string();
        let known = |ai: &str| {
            let there = ai == TERMINAL || clients.get(ai).is_some();
            if there { Ok(()) } else { Err(format!("{} is not connected, see: paios clients", visible(ai))) }
        };
        let what = need(r, "do")?;
        let old = || {
            let name = need(r, if what == "save" { "old" } else { "name" })?;
            let service = guard(service);
            let found = service.as_ref().ok_or("locked")?.store.secrets.get(name).cloned();
            found.ok_or_else(|| format!("no secret {}, see: paios secrets", visible(name)))
        };
        match what {
            "show" => {
                ok()?;
                Ok(old()?.value)
            }
            "save" => {
                ok()?;
                let old = if r.get("old").is_some() { Some(old()?) } else { None };
                let service = &mut *guard(service);
                let service = service.as_mut().ok_or("locked")?;
                let new = made(service, r, old.as_ref())?;
                new.ais.keys().try_for_each(|ai| known(ai))?;
                if old.as_ref().is_none_or(|o| o.name != new.name) && service.store.secrets.get(&new.name).is_some() {
                    return Err(format!("there is already a secret {}", new.name));
                }
                let name = new.name.clone();
                self.put(service, old.as_ref(), new)?;
                Ok(format!("saved {name}"))
            }
            // For good, and the site may show it only once.
            "remove" => {
                ok()?;
                let old = old()?;
                let service = &mut *guard(service);
                let service = service.as_mut().ok_or("locked")?;
                let ids = service.store.secrets.ids(&old.name);
                let gone = ids.into_iter().map(|id| Body::Forget { id, everywhere: true }).collect();
                service.erase = true;
                service.write(service.store.events("owner", now(), gone))?;
                Ok(format!("removed. If it may have leaked, also change {} at the site", old.name))
            }
            "use" => {
                let (mut new, ai) = (old()?, need(r, "ai")?);
                known(ai)?;
                let want = mode(need(r, "mode")?)?;
                if !is_less(new.ais.get(ai).copied(), want) {
                    ok()?;
                }
                if ai == TERMINAL && want.is_some() && new.env.is_empty() {
                    return Err("first say in which variable, like: paios secret edit NAME --env OPENAI_API_KEY".into());
                }
                let was = new.clone();
                match want {
                    Some(free) => drop(new.ais.insert(ai.into(), free)),
                    None => drop(new.ais.remove(ai)),
                }
                let service = &mut *guard(service);
                self.put(service.as_mut().ok_or("locked")?, Some(&was), new.check().map_err(plain)?)?;
                Ok(format!("{}: {ai} {}", was.name, word(want)))
            }
            "allow" => {
                ok()?;
                let (s, ai) = (old()?, need(r, "ai")?);
                if !s.ais.contains_key(ai) {
                    return Err(format!("{} may not use it at all, see: paios secret use", visible(ai)));
                }
                let time = Duration::from_secs(r.get("seconds").and_then(Json::int).ok_or("missing seconds")?);
                guard(&self.refused).remove(&(ai.to_string(), s.id));
                guard(&self.released).insert((ai.into(), s.id), Until::new(time));
                Ok(format!("{ai} can use {} for {} without asking", s.name, crate::session::span(time)))
            }
            other => Err(format!("unknown request {other}")),
        }
    }

    /// Writes it. What changed of value or place is another secret, and the
    /// one before leaves the versions in the copies too.
    fn put(&self, service: &mut Service, old: Option<&Secret>, mut new: Secret) -> Result<(), String> {
        let mut bodies = Vec::new();
        match old {
            Some(o) if o.same_use(&new) => new.id = o.id,
            _ => new.id = service.fresh()?,
        }
        let id = new.id;
        bodies.push(Body::Secret(new));
        if let Some(o) = old {
            let before = service.store.secrets.ids(&o.name).into_iter().filter(|i| *i != id);
            bodies.extend(before.map(|id| Body::Forget { id, everywhere: true }));
        }
        service.erase = true;
        service.write(service.store.events("owner", now(), bodies))?;
        guard(&self.released).retain(|(_, i), _| *i != id);
        guard(&self.refused).clear();
        Ok(())
    }

    /// An AI asks what there is, or for a request to be sent.
    pub fn request(&self, service: &Mutex<Option<Service>>, dir: &Path, ai: &str, r: &Json) -> Answer {
        let text = |k: &str| r.get(k).and_then(Json::str).unwrap_or("");
        if text("secret").is_empty() {
            let service = guard(service);
            return Ok(offer(service.as_ref().ok_or("locked")?, ai));
        }
        let secret = self.find(service, ai, text("secret"))?;
        let mut request = asked(r)?;
        secret.allows(&request.url).map_err(|e| e.to_string())?;
        let header = secret.how.header(&secret.value);
        if let Some((name, _)) = &header
            && request.headers.iter().any(|(k, _)| k.eq_ignore_ascii_case(name))
        {
            return Err(format!("leave {name} out, it is where the secret goes"));
        }
        let limit = number(r, "limit")?.unwrap_or(SHOWN).min(MOST_SHOWN);
        // Everything that will be sent, for the person to decide.
        let mut all = format!("{} {}", request.method, request.url);
        for (k, v) in &request.headers {
            all.push_str(&format!("\n{k}: {v}"));
        }
        if let Some(b) = &request.body {
            all.push_str(&format!("\n\n{b}"));
        }
        self.consent(dir, ai, &[&secret], &all)?;
        // The address, without what may be private in it.
        let what = format!("{} {}", request.method, request.url.split('?').next().unwrap_or(""));
        request.headers.extend(header);
        request.url = secret.how.url(&request.url, &secret.value);
        let reply = send::send(&request);
        let result = reply.as_ref().map_or_else(|_| "no answer".into(), |r| r.status.to_string());
        note(service, ai, &secret.name, &what, &result);
        match reply {
            Ok(reply) => Ok(told(&secret, &reply, limit)),
            Err(e) => Err(secret.hide(&e)),
        }
    }

    /// A command in the terminal wants some of them. Gives their variables
    /// and values.
    pub fn lend(&self, service: &Mutex<Option<Service>>, dir: &Path, r: &Json) -> Answer {
        let (names, command, place) = (need(r, "name")?, need(r, "command")?, need(r, "place")?);
        let mut all = Vec::new();
        for name in names.split(',') {
            let s = self.find(service, TERMINAL, name.trim())?;
            if s.env.is_empty() {
                return Err(format!("{} has no variable, see: paios secret edit", s.name));
            }
            all.push(s);
        }
        let all: Vec<&Secret> = all.iter().collect();
        self.consent(dir, TERMINAL, &all, &format!("{command}\n\n{place}"))?;
        let short: String = command.chars().take(200).collect();
        for s in &all {
            note(service, TERMINAL, &s.name, &short, "given");
        }
        let one = |s: &&Secret| {
            object([
                ("name", s.name.as_str().into()),
                ("env", s.env.as_str().into()),
                ("value", s.value.as_str().into()),
            ])
        };
        Ok(Json::Arr(all.iter().map(one).collect()).to_string())
    }

    fn find(&self, service: &Mutex<Option<Service>>, ai: &str, name: &str) -> Result<Secret, String> {
        let service = guard(service);
        let found = service.as_ref().ok_or("locked")?.store.secrets.get(name).cloned();
        // The same words, or an AI would learn what it may not use.
        found.filter(|s| s.ais.contains_key(ai)).ok_or_else(|| match ai {
            TERMINAL => format!("no secret {} for the terminal, see: paios secrets", visible(name)),
            _ => format!("no secret {} that you may use. Without arguments, this lists them", visible(name)),
        })
    }

    /// Goes on only if the person lets it: before, or now in a window.
    fn consent(&self, dir: &Path, ai: &str, secrets: &[&Secret], all: &str) -> Result<(), String> {
        let key = |s: &Secret| (ai.to_string(), s.id);
        let holds = |m: &Mutex<HashMap<_, Until>>, s: &Secret| guard(m).get(&key(s)).is_some_and(Until::holds);
        let left = |s: &&&Secret| s.ais.get(ai) != Some(&true) && !holds(&self.released, s);
        let waiting: Vec<&&Secret> = secrets.iter().filter(left).collect();
        if waiting.is_empty() {
            return Ok(());
        }
        if waiting.iter().any(|s| holds(&self.refused, s)) {
            return Err("The person refused this a moment ago. Go on without it, and do not insist.".into());
        }
        let Ok(_one) = self.asking.try_lock() else {
            return Err("The person is being asked about another request. Try again in a minute.".into());
        };
        let names: Vec<&str> = waiting.iter().map(|s| s.name.as_str()).collect();
        let names = names.join(", ");
        let question = object([
            ("name", names.as_str().into()),
            ("terminal", (ai == TERMINAL).into()),
            ("text", visible(all).into()),
        ]);
        let first = waiting[0].name.as_str();
        match window::consent(dir, ai, question) {
            window::Said::Once => Ok(()),
            window::Said::Hour => {
                let mut released = guard(&self.released);
                released.extend(waiting.iter().map(|s| (key(s), Until::new(Duration::from_secs(3600)))));
                Ok(())
            }
            window::Said::No => {
                let mut refused = guard(&self.refused);
                refused.extend(waiting.iter().map(|s| (key(s), Until::new(REST))));
                Err(format!("The person did not let {names} be used. Go on without it."))
            }
            window::Said::Nothing => {
                Err("Nobody answered the question on the person's screen. Nothing was sent.".into())
            }
            window::Said::Impossible => Err(format!(
                "The person has to allow it, and a window cannot be shown. Ask them to run \
                 `paios secret allow {} {ai}` in their own terminal. Never ask for the password.",
                if first.contains(' ') { format!("\"{first}\"") } else { first.into() }
            )),
        }
    }
}

fn note(service: &Mutex<Option<Service>>, ai: &str, name: &str, what: &str, result: &str) {
    let used = Used { name: name.into(), what: visible(what), result: result.into() };
    if let Some(s) = guard(service).as_mut() {
        let _ = s.write(s.store.events(ai, now(), vec![Body::Used(used)]));
    }
}

/// From what the person gave. What is missing stays as it was.
fn made(service: &Service, r: &Json, old: Option<&Secret>) -> Result<Secret, String> {
    let plain = |e: paios_core::Error| e.to_string();
    let text = |k: &str| r.get(k).and_then(Json::str).map(String::from);
    let or = |k: &str, get: fn(&Secret) -> &String| text(k).or_else(|| old.map(|o| get(o).clone())).unwrap_or_default();
    let how = match (text("how"), old) {
        (Some(h), _) => How::parse(&h).map_err(plain)?,
        (None, Some(o)) => o.how.clone(),
        (None, None) => How::parse("Authorization: Bearer {}").map_err(plain)?,
    };
    let sites = match (r.get("sites"), old) {
        (None, Some(o)) => o.sites.clone(),
        _ => {
            let all = crate::service::list(r, "sites")?;
            let all = all.iter().filter(|s| !s.trim().is_empty()).map(|s| site(s).map_err(plain));
            all.collect::<Result<Vec<_>, _>>()?
        }
    };
    let ais = match (r.get("ais").and_then(Json::obj), old) {
        (Some(all), _) => {
            let one = |(ai, m): &(String, Json)| match mode(m.str().unwrap_or("")) {
                Ok(m) => m.map(|free| Ok((ai.clone(), free))),
                Err(e) => Some(Err(e)),
            };
            all.iter().filter_map(one).collect::<Result<BTreeMap<_, _>, _>>()?
        }
        (None, o) => o.map(|o| o.ais.clone()).unwrap_or_default(),
    };
    let value = text("value").filter(|v| !v.is_empty()).or_else(|| old.map(|o| o.value.clone())).unwrap_or_default();
    let s = Secret {
        id: service.fresh()?,
        name: or("name", |o| &o.name),
        value,
        how,
        sites,
        env: or("env", |o| &o.env),
        about: or("about", |o| &o.about),
        ais,
    };
    if s.ais.contains_key(TERMINAL) && s.env.is_empty() {
        return Err("for the terminal, say in which variable, like OPENAI_API_KEY".into());
    }
    s.check().map_err(plain)
}

/// For the person: everything but the values.
fn all(s: &Service, clients: &Clients) -> Json {
    let one = |x: &Secret| {
        let mut ais: Vec<&str> = clients.list.iter().map(|c| c.name.as_str()).collect();
        if !x.env.is_empty() {
            ais.push(TERMINAL);
        }
        let ais = ais.into_iter().map(|a| (a.to_string(), word(x.ais.get(a).copied()).into())).collect();
        object([
            ("name", x.name.as_str().into()),
            ("about", x.about.as_str().into()),
            ("how", x.how.text().into()),
            ("sites", texts(&x.sites)),
            ("env", x.env.as_str().into()),
            ("ais", Json::Obj(ais)),
        ])
    };
    Json::Arr(s.store.secrets.list().into_iter().map(one).collect())
}

/// The last uses, from the newest.
fn log(s: &Service) -> Json {
    let mut past: Vec<_> = s.store.secrets.past.iter().filter(|p| p.at + KEPT > now()).collect();
    past.sort_by_key(|p| std::cmp::Reverse(p.at));
    let one = |p: &paios_core::secret::Past| {
        object([
            ("at", p.at.into()),
            ("ai", p.ai.as_str().into()),
            ("name", p.used.name.as_str().into()),
            ("what", p.used.what.as_str().into()),
            ("result", p.used.result.as_str().into()),
        ])
    };
    Json::Arr(past.into_iter().take(200).map(one).collect())
}

/// For an AI: what it may use.
fn offer(s: &Service, ai: &str) -> String {
    let mut out = Vec::new();
    for x in s.store.secrets.list() {
        let about = if x.about.is_empty() { String::new() } else { format!(": {}", x.about) };
        let asks = |who| if x.ais.get(who) == Some(&false) { ", asks the person" } else { "" };
        let mut ways = Vec::new();
        if x.ais.contains_key(ai) && !x.sites.is_empty() {
            ways.push(format!("\n  {}{}", x.sites.join(" "), asks(ai)));
        }
        if x.ais.contains_key(ai) && x.ais.contains_key(TERMINAL) {
            let name = if x.name.contains(' ') { format!("\"{}\"", x.name) } else { x.name.clone() };
            ways.push(format!("\n  terminal: paios run {name} -- COMMAND, which gets {}{}", x.env, asks(TERMINAL)));
        }
        if !ways.is_empty() {
            out.push(format!("{}{about}{}", x.name, ways.concat()));
        }
    }
    if out.is_empty() {
        "no secrets for you, the person adds them with: paios secret add".into()
    } else {
        out.join("\n")
    }
}

/// The request as the AI made it, without the secret.
fn asked(r: &Json) -> Result<Request, String> {
    let method = r.get("method").and_then(Json::str).unwrap_or("GET").to_ascii_uppercase();
    if !["GET", "HEAD", "POST", "PUT", "PATCH", "DELETE"].contains(&&*method) {
        return Err("bad method".into());
    }
    let mut headers = Vec::new();
    for (k, v) in r.get("headers").and_then(Json::obj).unwrap_or(&[]) {
        let v = v.str().ok_or("each header is a text")?;
        let name = !k.is_empty() && k.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b));
        if !name || is_reserved(k) || v.chars().any(char::is_control) {
            return Err(format!("header not allowed: {}", visible(k)));
        }
        headers.push((k.clone(), v.trim().to_string()));
    }
    let (body, json) = match r.get("body") {
        None | Some(Json::Null) => (None, false),
        Some(Json::Str(s)) => (Some(s.clone()), Json::parse(s).is_ok()),
        // Some AIs give the object itself.
        Some(j) => (Some(j.to_string()), true),
    };
    if body.as_ref().is_some_and(|b| b.len() > BODY || b.contains('\0')) {
        return Err(format!("the body must be text, up to {} KB", BODY >> 10));
    }
    if body.is_some() && !headers.iter().any(|(k, _)| k.eq_ignore_ascii_case("content-type")) {
        headers.push(("Content-Type".into(), if json { "application/json" } else { "text/plain" }.into()));
    }
    Ok(Request { method, url: need(r, "url")?.into(), headers, body })
}

/// The answer, as short as it can be.
fn told(secret: &Secret, reply: &Reply, limit: usize) -> String {
    let mut out = reply.status.to_string();
    if let Some(kind) = reply.header("content-type") {
        out.push_str(&format!(" {}", kind.split(';').next().unwrap_or("")));
    }
    for k in ["location", "link", "retry-after"] {
        if let Some(v) = reply.header(k) {
            out.push_str(&format!("\n{k}: {v}"));
        }
    }
    let mut out = secret.hide(&out);
    // A letter may have been cut at the end.
    let text = match std::str::from_utf8(&reply.body) {
        Ok(t) => Some(t),
        Err(e) if reply.cut && e.error_len().is_none() => std::str::from_utf8(&reply.body[..e.valid_up_to()]).ok(),
        Err(_) => None,
    };
    let Some(text) = text else { return format!("{out}\n[{} bytes that are not text]", reply.body.len()) };
    if !text.is_empty() {
        // Before cutting, or half of a secret could stay.
        let text = secret.hide(text);
        let shown = paios_core::text::cut(&text, limit);
        out.push_str(&format!("\n\n{shown}"));
        if shown.len() < text.len() || reply.cut {
            let more = if reply.cut { "a lot".into() } else { format!("{} bytes", text.len() - shown.len()) };
            out.push_str(&format!("\n[{more} more, ask for less or use limit]"));
        }
    }
    out
}
