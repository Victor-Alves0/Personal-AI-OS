//! What the person does with the secrets in the terminal.

use super::send;
use crate::args::{Args, duration};
use crate::clients::Clients;
use crate::{Fail, Place};
use paios_core::json::Json;
use paios_core::secret::{How, TERMINAL};
use paios_core::{Id, Secret, time};
use std::collections::BTreeMap;

fn field<'a>(j: &'a Json, k: &str) -> &'a str {
    j.get(k).and_then(Json::str).unwrap_or("")
}

fn listed(place: &Place, more: Vec<(String, Json)>) -> Result<Vec<Json>, Fail> {
    let j = Json::parse(&place.client()?.ask("secrets", more)?)?;
    Ok(j.arr().unwrap_or(&[]).to_vec())
}

pub fn list(a: Args, place: &Place) -> Result<String, Fail> {
    a.end()?;
    let mut out = Vec::new();
    for j in listed(place, vec![])? {
        let sites: Vec<&str> = j.get("sites").and_then(Json::arr).unwrap_or(&[]).iter().filter_map(Json::str).collect();
        let ais = j.get("ais").and_then(Json::obj).unwrap_or(&[]).iter();
        let ais: Vec<String> = ais.map(|(a, m)| format!("{a} {}", m.str().unwrap_or(""))).collect();
        let mut line = field(&j, "name").to_string();
        if !field(&j, "about").is_empty() {
            line.push_str(&format!(": {}", field(&j, "about")));
        }
        if !sites.is_empty() {
            line.push_str(&format!("\n  {} in {}", sites.join(" "), field(&j, "how")));
        }
        if !field(&j, "env").is_empty() {
            line.push_str(&format!("\n  terminal: {}", field(&j, "env")));
        }
        out.push(format!("{line}\n  {}", if ais.is_empty() { "no AI is connected".into() } else { ais.join(", ") }));
    }
    Ok(if out.is_empty() { "no secrets, see: paios secret add".into() } else { out.join("\n") })
}

/// The options of `add` and `edit`.
fn options(a: &mut Args) -> Result<Vec<(String, Json)>, Fail> {
    let mut f: Vec<(String, Json)> = Vec::new();
    let how = [
        a.one("header").map(|h| if h.contains("{}") { h } else { format!("{h}: {{}}") }),
        a.one("query").map(|q| format!("?{q}")),
        a.one("user").map(|u| format!("user:{u}")),
    ];
    let mut how = how.into_iter().flatten();
    f.extend(how.next().map(|h| ("how".into(), h.into())));
    if how.next().is_some() {
        return Err(Fail::Usage("use only one of --header, --query and --user".into()));
    }
    let sites = a.all("to");
    if !sites.is_empty() {
        f.push(("sites".into(), super::texts(&sites)));
    }
    for k in ["env", "about"] {
        f.extend(a.one(k).map(|v| (k.into(), v.into())));
    }
    Ok(f)
}

fn hidden(title: &str) -> Result<Json, Fail> {
    paios_platform::password(title).map(Json::Str).map_err(|e| Fail::Other(e.to_string()))
}

pub fn command(mut a: Args, place: &Place) -> Result<String, Fail> {
    let mut words = std::mem::take(&mut a.rest).into_iter();
    let what = words.next().unwrap_or_default();
    let words: Vec<String> = words.collect();
    let change = |what: &str, mut f: Vec<(String, Json)>| -> Result<String, Fail> {
        f.push(("do".into(), what.into()));
        Ok(place.client()?.ask("secret", f)?)
    };
    let named = |n: &str| ("name".to_string(), Json::from(n));
    match (&*what, &words[..]) {
        ("add", [name]) => {
            let mut f = options(&mut a)?;
            let (chosen, free) = (a.all("ai"), a.flag("free"));
            a.end()?;
            place.client()?;
            let has = |k: &str| f.iter().any(|(n, _)| n == k);
            if !has("sites") && !has("env") {
                return Err(Fail::Usage("say where it goes, with --to SITE or --env VARIABLE".into()));
            }
            // By default every AI may ask for it, and the person decides each time.
            let ais = match chosen.is_empty() {
                true => Clients::load(&place.private()?)?.list.into_iter().map(|c| c.name).collect(),
                false => chosen,
            };
            let mode = if free { "free" } else { "ask" };
            f.push(("ais".into(), Json::Obj(ais.into_iter().map(|a| (a, mode.into())).collect())));
            f.extend([named(name), ("value".into(), hidden("Secret")?), crate::password()?]);
            let done = change("save", f)?;
            Ok(format!("{done}\nAn AI that was already open only sees it when it is opened again."))
        }
        ("edit", [name]) => {
            let (mut f, new) = (options(&mut a)?, a.flag("value"));
            a.end()?;
            place.client()?;
            if new {
                f.push(("value".into(), hidden("Secret")?));
            }
            if f.is_empty() {
                return Err(Fail::Usage("say what changes: --value, --to, --header, --env, --about".into()));
            }
            f.extend([("old".into(), name.as_str().into()), crate::password()?]);
            change("save", f)
        }
        ("remove", [name]) => {
            a.end()?;
            place.client()?;
            change("remove", vec![named(name), crate::password()?])
        }
        ("show", [name]) => {
            a.end()?;
            place.client()?;
            change("show", vec![named(name), crate::password()?])
        }
        ("use", [name, ai, mode]) => {
            a.end()?;
            let all = listed(place, vec![])?;
            let now = all.iter().find(|j| field(j, "name") == name);
            let now = now.and_then(|j| j.get("ais")).map_or("off", |j| field(j, ai));
            let less = mode == "off" || now == mode || (now, &**mode) == ("free", "ask");
            let mut f = vec![named(name), ("ai".into(), ai.as_str().into()), ("mode".into(), mode.as_str().into())];
            if !less {
                f.push(crate::password()?);
            }
            change("use", f)
        }
        ("allow", [name, ai]) => {
            let time = duration(&a.one("for").unwrap_or_else(|| "1h".into())).map_err(Fail::Usage)?;
            a.end()?;
            place.client()?;
            let f = vec![named(name), ("ai".into(), ai.as_str().into()), ("seconds".into(), time.as_secs().into())];
            change("allow", f.into_iter().chain([crate::password()?]).collect())
        }
        ("log", []) => {
            a.end()?;
            let one = |j: &Json| {
                let day = time::date(j.get("at").and_then(Json::int).unwrap_or(0));
                format!("{day} {} {}: {} ({})", field(j, "ai"), field(j, "name"), field(j, "what"), field(j, "result"))
            };
            let all: Vec<String> = listed(place, vec![("do".into(), "log".into())])?.iter().map(one).collect();
            Ok(if all.is_empty() { "never used".into() } else { all.join("\n") })
        }
        _ => Err(Fail::Usage("use: paios secret add|edit|remove|show|use|allow NAME, or paios secret log".into())),
    }
}

/// Runs a command that receives the secrets in its environment.
pub fn run(mut a: Args, place: &Place) -> Result<String, Fail> {
    let words = std::mem::take(&mut a.rest);
    a.end()?;
    let [names, command @ ..] = &words[..] else { return Err(Fail::Usage("use: paios run NAME -- COMMAND".into())) };
    if command.is_empty() {
        return Err(Fail::Usage("use: paios run NAME -- COMMAND".into()));
    }
    let quoted = |w: &String| {
        let plain = |c: char| c.is_alphanumeric() || "-_./:=,@%+\\".contains(c);
        if !w.is_empty() && w.chars().all(plain) { w.clone() } else { format!("'{}'", w.replace('\'', "'\\''")) }
    };
    let shown: Vec<String> = command.iter().map(quoted).collect();
    let dir = std::env::current_dir().map_err(|e| Fail::Other(e.to_string()))?;
    let f = vec![
        ("name".into(), names.as_str().into()),
        ("command".into(), shown.join(" ").into()),
        ("place".into(), dir.display().to_string().into()),
    ];
    let given = Json::parse(&place.client()?.ask("lend", f)?)?;
    let one = |j: &Json| Secret {
        id: Id([0; 10]),
        name: field(j, "name").into(),
        value: field(j, "value").into(),
        how: How::Query(String::new()),
        sites: Vec::new(),
        env: field(j, "env").into(),
        about: String::new(),
        ais: BTreeMap::from([(TERMINAL.into(), false)]),
    };
    let secrets: Vec<Secret> = given.arr().unwrap_or(&[]).iter().map(one).collect();
    let env: Vec<(String, String)> = secrets.iter().map(|s| (s.env.clone(), s.value.clone())).collect();
    let clean = |t: &str| secrets.iter().fold(t.to_string(), |t, s| s.hide(&t));
    let code = send::run(command, &env, clean).map_err(Fail::Other)?;
    std::process::exit(code)
}
