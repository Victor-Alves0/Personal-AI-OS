//! Passwords and keys that an AI uses without ever reading. The person says
//! to which addresses each one goes and in which part of the request, and the
//! AI makes the rest.

use crate::event::Used;
use crate::json::{Json, object};
use crate::{Id, Result, VersionId, base64, invalid};
use std::collections::{BTreeMap, HashMap};

const MAX_VALUE: usize = 8192;
/// Shorter ones could not be taken out of an answer without spoiling it.
const MIN_VALUE: usize = 4;
/// Stands for the terminal among the AIs, because a command does not say who
/// made it.
pub const TERMINAL: &str = "terminal";

/// Where the secret goes in a request.
#[derive(Clone, Debug, PartialEq)]
pub enum How {
    /// The name, and what comes before and after the secret.
    Header(String, String, String),
    /// A field of the address.
    Query(String),
    /// The user of a user and password.
    User(String),
}

fn is_token(s: &str) -> bool {
    (1..=64).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
}

fn is_line(s: &str, max: usize) -> bool {
    s.len() <= max && !s.chars().any(char::is_control)
}

/// Those that say to whom, or how, the request goes.
pub fn is_reserved(header: &str) -> bool {
    let h = header.to_ascii_lowercase();
    let all = ["host", "content-length", "transfer-encoding", "connection", "te", "trailer", "upgrade", "expect"];
    all.contains(&&*h) || h.starts_with("proxy-")
}

impl How {
    /// `Authorization: Bearer {}`, `?key` or `user:NAME`.
    pub fn parse(s: &str) -> Result<How> {
        let bad = || invalid("say where it goes like \"Authorization: Bearer {}\", ?key or user:NAME");
        if !is_line(s, 300) {
            return bad();
        }
        if let Some((before, after)) = s.split_once("{}") {
            let Some((name, before)) = before.split_once(':') else { return bad() };
            if !is_token(name) || is_reserved(name) || after.contains("{}") {
                return bad();
            }
            return Ok(How::Header(name.into(), before.trim_start().into(), after.into()));
        }
        match (s.strip_prefix('?'), s.strip_prefix("user:")) {
            (Some(k), _) if is_token(k) => Ok(How::Query(k.into())),
            (_, Some(u)) if !u.contains(':') => Ok(How::User(u.into())),
            _ => bad(),
        }
    }

    pub fn text(&self) -> String {
        match self {
            How::Header(name, before, after) => format!("{name}: {before}{{}}{after}"),
            How::Query(k) => format!("?{k}"),
            How::User(u) => format!("user:{u}"),
        }
    }

    pub fn header(&self, value: &str) -> Option<(String, String)> {
        match self {
            How::Header(name, before, after) => Some((name.clone(), format!("{before}{value}{after}"))),
            How::Query(_) => None,
            How::User(u) => Some(("Authorization".into(), format!("Basic {}", padded(&format!("{u}:{value}"))))),
        }
    }

    pub fn url(&self, url: &str, value: &str) -> String {
        match self {
            How::Query(k) => format!("{url}{}{k}={}", if url.contains('?') { '&' } else { '?' }, percent(value)),
            _ => url.into(),
        }
    }
}

fn padded(s: &str) -> String {
    let mut out = base64::encode(s.as_bytes());
    while !out.len().is_multiple_of(4) {
        out.push('=');
    }
    out
}

fn percent(s: &str) -> String {
    let one = |b: u8| match b {
        b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
        _ => format!("%{b:02X}"),
    };
    s.bytes().map(one).collect()
}

/// The parts of an address that decide who receives the request.
#[derive(Debug, PartialEq)]
struct Address<'a> {
    /// With the scheme, the host and the port.
    origin: String,
    path: &'a str,
}

/// Strict, because another program reads the address again, and both must
/// understand the same.
fn address(url: &str) -> Result<Address<'_>> {
    let (secure, rest) = match (url.strip_prefix("https://"), url.strip_prefix("http://")) {
        (Some(r), _) => (true, r),
        (_, Some(r)) => (false, r),
        _ => return invalid("the address must begin with https://"),
    };
    if url.len() > 8000 || !url.bytes().all(|b| (0x21..0x7f).contains(&b) && !b"\\#\"<>^`{|}".contains(&b)) {
        return invalid("the address has characters that must be written like %20, or a #");
    }
    let end = rest.find(['/', '?']).unwrap_or(rest.len());
    let (authority, rest) = rest.split_at(end);
    let (host, port) = match authority.split_once(':') {
        Some((h, p)) => (h, p.parse().ok().filter(|_| p.bytes().all(|b| b.is_ascii_digit()))),
        None => (authority, Some(if secure { 443u16 } else { 80 })),
    };
    let good = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b));
    let (Some(port), true) = (port, host.len() <= 253 && host.split('.').all(good)) else {
        return invalid("the address has a bad host");
    };
    let host = host.to_ascii_lowercase();
    if !secure && !["localhost", "127.0.0.1"].contains(&&*host) {
        return invalid("the address must begin with https://, or everybody on the way could read the secret");
    }
    let path = rest.split('?').next().unwrap_or("");
    // `..` would leave the part of the site that was allowed.
    let plain = path.to_ascii_lowercase().replace("%2e", ".");
    if plain.split(['/', ';']).any(|p| p == "." || p == "..") {
        return invalid("the address has . or .. in the path");
    }
    Ok(Address { origin: format!("{}://{host}:{port}", if secure { "https" } else { "http" }), path })
}

/// As it is kept: a whole address, without a `/` at the end.
pub fn site(s: &str) -> Result<String> {
    let s = s.trim();
    let s = if s.contains("://") { s.to_string() } else { format!("https://{s}") };
    let s = s.trim_end_matches('/').to_string();
    address(&s)?;
    if s.contains(['?', '%', '*']) { invalid("give only the site, like api.github.com") } else { Ok(s) }
}

/// Whether the address is in this site: the very same host, and the path or
/// one below it.
fn covers(site: &str, url: &str) -> bool {
    let (Ok(s), Ok(u)) = (address(site), address(url)) else { return false };
    let under = || {
        let hidden = u.path.to_ascii_lowercase();
        !hidden.contains("%2f")
            && !hidden.contains("%5c")
            && !hidden.contains("//")
            && !hidden.contains("%25")
            && u.path.strip_prefix(s.path).is_some_and(|r| r.is_empty() || r.starts_with('/'))
    };
    s.origin == u.origin && (s.path.is_empty() || under())
}

#[derive(Clone, PartialEq)]
pub struct Secret {
    pub id: Id,
    pub name: String,
    pub value: String,
    pub how: How,
    /// Where it may go.
    pub sites: Vec<String>,
    /// The variable that a command in the terminal receives it in. Empty if it
    /// may not go to one: whoever makes the command can read it there.
    pub env: String,
    /// What it is for, which the AIs read.
    pub about: String,
    /// The AIs that may use it, and whether without asking the person.
    pub ais: BTreeMap<String, bool>,
}

/// Never with the value.
impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "Secret({} {})", self.id.text(), self.name)
    }
}

impl Secret {
    pub fn check(self) -> Result<Secret> {
        if self.name.trim().is_empty() || self.name.trim() != self.name || !is_line(&self.name, 64) {
            return invalid("the secret needs a name, in up to 64 characters");
        }
        if !(MIN_VALUE..=MAX_VALUE).contains(&self.value.len()) || !is_line(&self.value, MAX_VALUE) {
            return invalid(format!("the secret must be one line, from {MIN_VALUE} to {MAX_VALUE} characters"));
        }
        if (self.sites.is_empty() && self.env.is_empty()) || self.sites.len() > 20 {
            return invalid("say to which site it goes, like api.github.com, or in which variable of the terminal");
        }
        let plain = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
        let odd = ["PATH", "HOME", "SHELL", "IFS", "ENV", "LD_PRELOAD", "LD_LIBRARY_PATH", "BASH_ENV"];
        if !self.env.is_empty()
            && (!self.env.bytes().all(plain) || self.env.as_bytes()[0].is_ascii_digit() || self.env.len() > 64)
            || odd.contains(&&*self.env)
        {
            return invalid("bad variable, use a name like OPENAI_API_KEY");
        }
        for s in &self.sites {
            if site(s)? != *s {
                return invalid("bad site");
            }
        }
        if !is_line(&self.about, 300) {
            return invalid("the description must be one line, up to 300 characters");
        }
        Ok(self)
    }

    /// Checks who would receive it.
    pub fn allows(&self, url: &str) -> Result<()> {
        address(url)?;
        if self.sites.is_empty() {
            return invalid(format!("{} is only for the terminal", self.name));
        }
        if self.sites.iter().any(|s| covers(s, url)) {
            Ok(())
        } else {
            invalid(format!("{} only goes to {}", self.name, self.sites.join(", ")))
        }
    }

    /// Whether changing one into the other gives it to somebody else.
    pub fn same_use(&self, other: &Secret) -> bool {
        self.value == other.value && self.how == other.how && self.sites == other.sites && self.env == other.env
    }

    /// Takes the secret out of what a site answered, in the ways in which
    /// sites repeat what they receive.
    pub fn hide(&self, text: &str) -> String {
        let v = &self.value;
        let quoted = Json::from(v.as_str()).to_string();
        let hex: String = v.bytes().map(|b| format!("{b:02x}")).collect();
        let mut forms = vec![v.clone(), quoted[1..quoted.len() - 1].into(), percent(v), percent(v).replace("%20", "+")];
        forms.push(v.replace('/', "\\/"));
        forms.push(v.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;"));
        // Inside something longer, its letters depend on where it begins.
        for skip in 0..3 {
            let code = base64::encode(&[&vec![0; skip], v.as_bytes()].concat());
            let first = [0, 2, 3][skip];
            let last = code.len() - if (skip + v.len()).is_multiple_of(3) { 0 } else { 1 };
            forms.push(code[first..last].into());
            forms.push(code[first..last].replace('+', "-").replace('/', "_"));
        }
        forms.push(hex);
        forms.retain(|f| f.len() >= MIN_VALUE);
        forms.sort_by_key(|f| std::cmp::Reverse(f.len()));
        forms.dedup();
        let mark = format!("[secret {}]", self.name);
        // Ignoring capitals changes only ASCII, so the positions are the same.
        let mut out = String::with_capacity(text.len());
        let low = text.to_ascii_lowercase();
        let forms: Vec<String> = forms.iter().map(|f| f.to_ascii_lowercase()).collect();
        let (mut at, mut kept) = (0, 0);
        let firsts: Vec<u8> = forms.iter().map(|f| f.as_bytes()[0]).collect();
        while at < low.len() {
            let found = firsts
                .contains(&low.as_bytes()[at])
                .then(|| forms.iter().find(|f| low.as_bytes()[at..].starts_with(f.as_bytes())))
                .flatten();
            match found {
                Some(f) => {
                    out.push_str(&text[kept..at]);
                    out.push_str(&mark);
                    at += f.len();
                    kept = at;
                }
                None => at += 1,
            }
        }
        out.push_str(&text[kept..]);
        out
    }

    pub(crate) fn fields(&self) -> Vec<(String, Json)> {
        let ais = self.ais.iter().map(|(ai, free)| (ai.clone(), (*free).into())).collect();
        let all = object([
            ("secret", self.id.text().into()),
            ("name", self.name.as_str().into()),
            ("value", self.value.as_str().into()),
            ("how", self.how.text().into()),
            ("sites", Json::Arr(self.sites.iter().map(|s| s.as_str().into()).collect())),
            ("env", self.env.as_str().into()),
            ("about", self.about.as_str().into()),
            ("ais", Json::Obj(ais)),
        ]);
        let Json::Obj(all) = all else { unreachable!() };
        all
    }

    pub(crate) const FIELDS: [&str; 8] = ["secret", "name", "value", "how", "sites", "env", "about", "ais"];

    pub(crate) fn from(id: Id, j: &Json) -> Result<Secret> {
        let text = |k: &str| j.get(k).and_then(Json::str).unwrap_or("").to_string();
        let sites = j.get("sites").and_then(Json::arr).unwrap_or(&[]).iter().filter_map(Json::str);
        let ais = j.get("ais").and_then(Json::obj).unwrap_or(&[]);
        let ais = ais.iter().map(|(ai, free)| Some((ai.clone(), free.bool()?))).collect::<Option<_>>();
        let Some(ais) = ais else { return invalid("bad list of AIs") };
        Secret {
            id,
            name: text("name"),
            value: text("value"),
            how: How::parse(&text("how"))?,
            sites: sites.map(String::from).collect(),
            env: text("env"),
            about: text("about"),
            ais,
        }
        .check()
    }
}

/// A use that happened.
#[derive(Clone, Debug, PartialEq)]
pub struct Past {
    pub at: u64,
    pub ai: String,
    pub used: Used,
}

/// Apart from the notes: nothing here is ever searched, read or exported.
#[derive(Default)]
pub struct Secrets {
    all: HashMap<Id, (u64, VersionId, Secret)>,
    pub past: Vec<Past>,
}

impl Secrets {
    pub(crate) fn place(&mut self, version: VersionId, clock: u64, s: Secret) {
        if self.all.get(&s.id).is_none_or(|(c, v, _)| (*c, *v) < (clock, version)) {
            self.all.insert(s.id, (clock, version, s));
        }
    }

    pub(crate) fn forget(&mut self, id: &Id) {
        self.all.remove(id);
    }

    /// One for each name. Two computers may have made the same one, and the
    /// last wins.
    pub fn list(&self) -> Vec<&Secret> {
        let mut best: BTreeMap<&str, &(u64, VersionId, Secret)> = BTreeMap::new();
        for s in self.all.values() {
            let b = best.entry(&s.2.name).or_insert(s);
            if (b.0, b.1) < (s.0, s.1) {
                *b = s;
            }
        }
        best.into_values().map(|s| &s.2).collect()
    }

    pub fn get(&self, name: &str) -> Option<&Secret> {
        self.list().into_iter().find(|s| s.name == name)
    }

    /// All that have this name, to forget them.
    pub fn ids(&self, name: &str) -> Vec<Id> {
        self.all.values().filter(|s| s.2.name == name).map(|s| s.2.id).collect()
    }

    /// Whether this record still says something.
    pub fn is_current(&self, clock: u64, s: &Secret) -> bool {
        self.all.get(&s.id).is_some_and(|(c, _, now)| *c == clock && now == s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn secret(value: &str, how: &str, sites: &[&str]) -> Secret {
        let sites = sites.iter().map(|s| site(s).unwrap()).collect();
        let how = How::parse(how).unwrap();
        let (name, value, env) = ("x".into(), value.into(), String::new());
        Secret { id: Id([1; 10]), name, value, how, sites, env, about: String::new(), ais: BTreeMap::new() }
    }

    #[test]
    fn only_goes_where_the_person_said() {
        let s = secret("abcd", "Authorization: Bearer {}", &["api.example.com", "https://b.example/one/two/"]);
        for good in [
            "https://api.example.com",
            "https://API.example.com:443/x?y=z",
            "https://api.example.com?u=https://evil.com",
            "https://b.example/one/two",
            "https://b.example/one/two/x?a=../b",
        ] {
            assert!(s.allows(good).is_ok(), "{good}");
        }
        for bad in [
            "http://api.example.com/",
            "https://api.example.com.evil.com/",
            "https://evil.com/api.example.com",
            "https://api.example.com@evil.com/",
            "https://evil.com#@api.example.com/",
            "https://evil.com\\@api.example.com/",
            "https://api.example.com:444/",
            "https://api.example.com./",
            "https://x.api.example.com/",
            "https://api.example.com/a\r\nHost: evil.com",
            "https://api.example.com/a b",
            "https://[::1]/",
            "https://api.example.com:/",
            "https://api.example.com:+443/",
            "file:///etc/passwd",
            "https://b.example/",
            "https://b.example/one/twofold",
            "https://b.example/one/two/../../three",
            "https://b.example/one/two/%2E%2e/three",
            "https://b.example/one/two/..%2fthree",
            "https://b.example/one/two/..;/three",
            "https://b.example/one/two//evil",
        ] {
            assert!(s.allows(bad).is_err(), "{bad}");
        }
        for bad in ["", "*.example.com", "http://example.com", "a.com?x", "a.com/../b", "a b"] {
            assert!(site(bad).is_err(), "{bad}");
        }
        assert_eq!(site("http://localhost:80/").unwrap(), "http://localhost:80");
    }

    #[test]
    fn where_it_goes_in_the_request() {
        let h = |how: &str| How::parse(how).unwrap();
        assert_eq!(h("X-Key:{}").header("v"), Some(("X-Key".into(), "v".into())));
        assert_eq!(h("user:ana").header("open sesame").unwrap().1, "Basic YW5hOm9wZW4gc2VzYW1l");
        assert_eq!(h("user:").header("ab").unwrap().1, "Basic OmFi");
        assert_eq!(h("?key").url("https://a.b/c?d=1", "é&"), "https://a.b/c?d=1&key=%C3%A9%26");
        for how in ["Authorization: Bearer {}", "?key", "user:ana", "user:"] {
            assert_eq!(h(how).text(), how);
        }
        for bad in
            ["", "key", "{}", "Host: {}", "proxy-authorization: {}", "@file: {}", "A: {}{}", "A: {}\nB: c", "?a&b"]
        {
            assert!(How::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn leaves_no_trace_in_an_answer() {
        let value = "s3cr\"et/+k&y é";
        let s = secret(value, "user:ana", &["a.b"]);
        let json = Json::from(value).to_string();
        let hex: String = value.bytes().map(|b| format!("{b:02X}")).collect();
        for before in ["", "a", "ab", "ana:"] {
            for after in ["", "z", "zz"] {
                let code = base64::encode(format!("{before}{value}{after}").as_bytes());
                let hidden = s.hide(&code);
                assert!(hidden.contains("[secret x]") && hidden.len() < 20, "{before} {after}: {hidden}");
            }
        }
        for said in
            [value.to_string(), json, percent(value), percent(value).to_lowercase(), hex, value.to_ascii_uppercase()]
        {
            let hidden = s.hide(&format!("é {said} ü {said}"));
            assert!(hidden.starts_with("é ") && hidden.matches("[secret x]").count() == 2, "{hidden}");
            assert!(hidden.len() < 40, "{hidden}");
        }
        assert_eq!(s.hide("nothing here é"), "nothing here é");
        assert!(!format!("{s:?}").contains("s3cr"));
    }
}
