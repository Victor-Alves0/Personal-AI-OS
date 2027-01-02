//! Agent skills: kept once in the vault, and used by the AIs that the person
//! chooses. This part talks to the person, in the terminal and in the screens.

pub mod desk;
mod read;
mod service;

pub use service::Skills;

use crate::args::Args;
use crate::clients::Clients;
use crate::{Fail, Place};
use paios_core::json::{Json, object};
use paios_core::skill::{MAIN, files_json};
use paios_core::{Skill, time};
use read::Found;
use std::fmt::Write;

/// Characters that a terminal obeys, or that change what a person sees and
/// not what an AI reads.
fn is_unseen(c: char) -> bool {
    (c.is_control() && !"\n\t\r".contains(c))
        || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{e0000}'..='\u{e007f}')
}

/// A text from outside, with what it hides in sight.
pub fn visible(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.replace("\r\n", "\n").chars() {
        if is_unseen(c) || c == '\r' {
            let _ = write!(out, "{}", c.escape_unicode());
        } else {
            out.push(c);
        }
    }
    out
}

const DISK: &str = "Each AI gets a copy that any program here can read, also with the vault locked.";

fn size(n: u64) -> String {
    match n {
        0..1000 => format!("{n} bytes"),
        1000..1_000_000 => format!("{} KB", n.div_ceil(1000)),
        _ => format!("{:.1} MB", n as f64 / 1e6),
    }
}

/// What to know before accepting a skill.
fn summary(s: &Skill) -> String {
    let l = read::look(s);
    let mut out =
        format!("{}: {}\n  {} files, {}", s.name(), visible(s.about()), s.files().len(), size(s.size() as u64));
    if s.files().len() == 1 {
        out = out.replace("1 files", "1 file");
    }
    let mut list = |title: &str, paths: &[&str]| {
        if !paths.is_empty() {
            let some: Vec<String> = paths.iter().take(8).map(|p| visible(p)).collect();
            let more = paths.len().saturating_sub(8);
            let more = if more > 0 { format!(" and {more} more") } else { String::new() };
            let _ = write!(out, "\n  {title}: {}{more}", some.join(", "));
        }
    };
    list("programs", &l.programs);
    list("may have a password or key", &l.secrets);
    list("has characters that are not seen", &l.unseen);
    if l.runs {
        out.push_str("\n  Claude Code runs commands in it without asking");
    }
    if l.tools {
        out.push_str("\n  asks for tools to be used without asking you");
    }
    out
}

/// What the vault says about the skills.
fn listed(place: &Place, more: Vec<(String, Json)>) -> Result<Json, Fail> {
    Ok(Json::parse(&place.client()?.ask("skills", more)?)?)
}

fn field<'a>(j: &'a Json, k: &str) -> &'a str {
    j.get(k).and_then(Json::str).unwrap_or("")
}

fn is_true(j: &Json, k: &str) -> bool {
    j.get(k).and_then(Json::bool) == Some(true)
}

/// Asks the vault to change something, with the password if it gives more.
fn change(place: &Place, what: &str, mut fields: Vec<(String, Json)>, password: bool) -> Result<String, Fail> {
    let mut client = place.client()?;
    if password {
        fields.push(crate::password()?);
    }
    fields.push(("do".into(), what.into()));
    Ok(client.ask("skill", fields)?)
}

/// How each AI has it, in a few words.
fn states(j: &Json) -> String {
    let mut out = Vec::new();
    for a in j.get("ais").and_then(Json::arr).unwrap_or(&[]) {
        let (ai, on) = (field(a, "ai"), is_true(a, "on"));
        out.push(match field(a, "state") {
            "edited" if on => format!("{ai} (changed there: pull or push)"),
            "edited" => format!("{ai} (off, but changed there and still there: pull or push)"),
            "theirs" if on => format!("{ai} (has another with this name: pull or push)"),
            "theirs" => format!("{ai} (off here, but it has its own)"),
            "failed" => format!("{ai} ({})", field(a, "more")),
            _ if on => ai.into(),
            _ => continue,
        });
    }
    if out.is_empty() { "off".into() } else { out.join(", ") }
}

pub fn list(mut a: Args, place: &Place) -> Result<String, Fail> {
    let words = std::mem::take(&mut a.rest).join(" ");
    a.end()?;
    let all = listed(place, vec![("text".into(), words.into())])?;
    let mut out = String::new();
    for j in all.arr().unwrap_or(&[]) {
        if j.get("id").and_then(Json::str).is_some() {
            let _ = writeln!(out, "{} proposed by {}, see: paios skill accept {0}", field(j, "name"), field(j, "by"));
            continue;
        }
        let about = field(j, "about");
        let short: String = about.chars().take(100).collect();
        let cut = if short.len() < about.len() { "…" } else { "" };
        let conflict =
            if is_true(j, "conflict") { " [changed in two computers, see: paios skill history]" } else { "" };
        let _ = writeln!(out, "{}{conflict} {short}{cut}\n  {}", field(j, "name"), states(j));
    }
    out.pop();
    Ok(if out.is_empty() { "no skills, see: paios skill add".into() } else { out })
}

pub fn command(mut a: Args, place: &Place) -> Result<String, Fail> {
    let (to, all, print) = (a.all("to"), a.flag("all"), a.flag("print"));
    let mut words = std::mem::take(&mut a.rest).into_iter();
    a.end()?;
    let what = words.next().unwrap_or_default();
    let words: Vec<String> = words.collect();
    if (!to.is_empty() && !["add", "bring"].contains(&&*what)) || (all && what != "bring") || (print && what != "add") {
        return Err(Fail::Usage(format!("skill {what} does not take that option")));
    }
    let usage = |s: &str| Fail::Usage(format!("use: paios skill {s}"));
    let name = |w: &String| ("name".to_string(), Json::from(w.as_str()));
    match (&*what, &words[..]) {
        ("add", [from, names @ ..]) => {
            let found = read::from(from, &place.private()?)?;
            if print {
                return Ok(chosen(found, names, all)?
                    .iter()
                    .map(|(s, _)| everything(s))
                    .collect::<Vec<_>>()
                    .join("\n\n"));
            }
            save(place, chosen(found, names, all)?, to)
        }
        ("bring", names) => {
            let (names, from) = match names.iter().position(|n| n == "from") {
                Some(i) if i + 2 == names.len() => (&names[..i], Some(&names[i + 1])),
                _ => (names, None),
            };
            let mut found = read::installed();
            if let Some(ai) = from {
                found.retain(|f| f.ais.contains(ai));
            }
            if names.is_empty() && !all {
                return installed(place, &found);
            }
            if all {
                let kept = digests(place)?;
                found.retain(|f| f.skill.as_ref().is_ok_and(|s| !kept.iter().any(|(n, _)| n == s.name())));
                if found.is_empty() {
                    return Ok("nothing new".into());
                }
            }
            save(place, chosen(found, names, all)?, to)
        }
        ("show", [n, file @ ..]) if file.len() < 2 => {
            let mut f = vec![name(n)];
            f.extend(file.first().map(|p| ("file".into(), p.as_str().into())));
            let j = listed(place, f)?;
            let text = j.get("text").and_then(Json::str).unwrap_or("not text").trim_end();
            if !file.is_empty() {
                return Ok(text.into());
            }
            let paths = j.get("files").and_then(Json::arr).unwrap_or(&[]).iter().map(|f| field(f, "path"));
            let others: Vec<&str> = paths.filter(|p| *p != MAIN).collect();
            let others = if others.is_empty() { String::new() } else { format!("\n\nfiles: {}", others.join(", ")) };
            Ok(format!("{text}{others}\n\nin: {}", states(&j)))
        }
        ("on" | "off", [n, ais @ ..]) => {
            let on = what == "on";
            let ais = Json::Arr(ais.iter().map(|a| a.as_str().into()).collect());
            change(place, "use", vec![name(n), ("ais".into(), ais), ("on".into(), on.into())], on)?;
            tell(place, std::slice::from_ref(n))
        }
        ("remove", [n]) => {
            // What was changed in an AI stays there, and the person must know.
            change(place, "remove", vec![name(n)], false)?;
            let left = Clients::load(&place.private()?)?.list;
            let left = left.iter().filter(|c| read::home(&c.name).is_some_and(|d| d.join(n).join(MAIN).is_file()));
            let left: Vec<&str> = left.map(|c| c.name.as_str()).collect();
            Ok(if left.is_empty() {
                "removed".into()
            } else {
                format!("removed from the vault. {} still has its own, or one that was changed there", left.join(", "))
            })
        }
        ("accept" | "reject", [n]) => {
            let all = listed(place, vec![])?;
            let mut waiting =
                all.arr().unwrap_or(&[]).iter().filter(|j| field(j, "name") == n && !field(j, "id").is_empty());
            let j = waiting.next().ok_or_else(|| Fail::Other(format!("no AI proposed {}", visible(n))))?;
            let id = ("id".to_string(), Json::from(field(j, "id")));
            if what == "reject" {
                return change(place, "reject", vec![id], false);
            }
            let full = listed(place, vec![id.clone()])?;
            eprintln!("{}\n\nProposed by {}. {DISK}", field(&full, "text").trim_end(), field(j, "by"));
            change(place, "accept", vec![id], true)?;
            tell(place, std::slice::from_ref(n))
        }
        ("pull", [n, ai]) => {
            let found = installed_in(ai, n)?;
            save(place, vec![(found, vec![ai.clone()])], Vec::new())
        }
        ("push", [n, ai]) => {
            let f = vec![name(n), ("ai".into(), ai.as_str().into())];
            change(place, "replace", f, true)
        }
        ("history", [n]) => {
            let j = listed(place, vec![("do".into(), "history".into()), name(n)])?;
            let one = |v: &Json| {
                let changed = v.get("changed").and_then(Json::arr).unwrap_or(&[]);
                let changed: Vec<&str> = changed.iter().filter_map(Json::str).collect();
                let (n, at) = (v.get("n").and_then(Json::int), v.get("at").and_then(Json::int));
                let at = time::date(at.unwrap_or(0));
                format!("{} {at} {}", n.unwrap_or(0), changed.join(", ")).trim_end().to_string()
            };
            Ok(j.arr().unwrap_or(&[]).iter().map(one).collect::<Vec<_>>().join("\n"))
        }
        ("revert", [n, v]) => change(place, "revert", vec![name(n), crate::version(v)?], true),
        ("add", []) => Err(usage("add FOLDER|ADDRESS")),
        ("show", _) => Err(usage("show NAME [FILE]")),
        ("on" | "off", _) => Err(usage(&format!("{what} NAME [AI]..."))),
        ("remove" | "accept" | "reject" | "history", _) => Err(usage(&format!("{what} NAME"))),
        ("pull" | "push", _) => Err(usage(&format!("{what} NAME AI"))),
        ("revert", _) => Err(usage("revert NAME N")),
        _ => Err(Fail::Usage(
            "skill takes add, bring, show, on, off, remove, accept, reject, pull, push, history or revert".into(),
        )),
    }
}

/// All the texts of a skill, for who wants to read it before.
fn everything(s: &Skill) -> String {
    let one = |(p, b): &(String, Vec<u8>)| match std::str::from_utf8(b) {
        Ok(t) => format!("== {}\n{}", visible(p), visible(t).trim_end()),
        Err(_) => format!("== {} ({}, not text)", visible(p), size(b.len() as u64)),
    };
    s.files().iter().map(one).collect::<Vec<_>>().join("\n\n")
}

type Chosen = Vec<(Skill, Vec<String>)>;

/// The ones asked for by name, or the only one there.
fn chosen(found: Vec<Found>, names: &[String], all: bool) -> Result<Chosen, Fail> {
    let list = |f: &[Found]| f.iter().map(|f| visible(&f.name)).collect::<Vec<_>>().join(", ");
    let picked: Vec<Found> = match names {
        [] if all || found.len() == 1 => found,
        [] => return Err(Fail::Other(format!("It has {} skills. Say which: {}", found.len(), list(&found)))),
        _ => {
            if let Some(n) = names.iter().find(|n| !found.iter().any(|f| f.name == **n)) {
                return Err(Fail::Other(format!("there is no {}, only: {}", visible(n), list(&found))));
            }
            found.into_iter().filter(|f| names.contains(&f.name)).collect()
        }
    };
    let mut out = Chosen::new();
    for f in picked {
        let skill = f.skill.map_err(|e| format!("{}: {e}", visible(&f.name)))?;
        if out.iter().any(|(s, _)| s.name() == skill.name()) {
            let n = skill.name();
            return Err(Fail::Other(format!(
                "your AIs have different ones called {n}. Say which: paios skill bring {n} from AI"
            )));
        }
        out.push((skill, f.ais));
    }
    Ok(out)
}

/// The one that an AI has now.
fn installed_in(ai: &str, name: &str) -> Result<Skill, String> {
    if !paios_core::skill::is_name(name) {
        return Err(format!("bad name {}", visible(name)));
    }
    let places = [read::home(ai), read::shared(ai)].into_iter().flatten().map(|d| d.join(name));
    let dir = places.into_iter().find(|d| d.join(MAIN).is_file());
    let skill = read::skill(&dir.ok_or_else(|| format!("{ai} has no {name}"))?)?;
    if skill.name() != name { Err(format!("it is now called {}", skill.name())) } else { Ok(skill) }
}

/// The names in the vault, and a mark of what each says.
fn digests(place: &Place) -> Result<Vec<(String, String)>, Fail> {
    let all = listed(place, vec![])?;
    let kept = all.arr().unwrap_or(&[]).iter().filter(|j| field(j, "id").is_empty());
    Ok(kept.map(|j| (field(j, "name").into(), field(j, "digest").into())).collect())
}

/// Nothing if the vault has none with this name.
fn is_same(kept: &[(String, String)], s: &Skill) -> Option<bool> {
    kept.iter().find(|(n, _)| n == s.name()).map(|(_, d)| *d == desk::digest(s))
}

fn who(ais: &[String]) -> String {
    let name = |a: &String| if a.is_empty() { "~/.agents".into() } else { a.clone() };
    ais.iter().map(name).collect::<Vec<_>>().join(", ")
}

fn installed(place: &Place, found: &[Found]) -> Result<String, Fail> {
    let kept = digests(place)?;
    let mut out = String::new();
    for f in found {
        let note = match &f.skill {
            Err(e) => format!(": cannot be kept, {e}"),
            Ok(s) => match is_same(&kept, s) {
                Some(true) => continue,
                Some(false) => ": different from the one in the vault".into(),
                None => String::new(),
            },
        };
        let _ = writeln!(out, "{} ({}){note}", visible(&f.name), who(&f.ais));
    }
    Ok(if out.is_empty() {
        "nothing new in your AIs".into()
    } else {
        out + "Bring them with: paios skill bring NAME... or --all"
    })
}

fn save_fields(skills: &Chosen, to: &[String]) -> Vec<(String, Json)> {
    let mut adopt: Vec<&String> = skills.iter().flat_map(|(_, ais)| ais).filter(|a| !a.is_empty()).collect();
    adopt.sort();
    adopt.dedup();
    let texts = |v: Vec<&str>| Json::Arr(v.into_iter().map(Json::from).collect());
    let mut f = vec![
        ("skills".to_string(), Json::Arr(skills.iter().map(|(s, _)| files_json(s.files())).collect())),
        ("names".into(), texts(skills.iter().map(|(s, _)| s.name()).collect())),
        ("adopt".into(), texts(adopt.into_iter().map(String::as_str).collect())),
    ];
    if !to.is_empty() {
        f.push(("to".into(), texts(to.iter().map(String::as_str).collect())));
    }
    f
}

/// Shows what they are, and keeps them with the person's password.
fn save(place: &Place, skills: Chosen, to: Vec<String>) -> Result<String, Fail> {
    let kept = digests(place)?;
    for (s, _) in &skills {
        eprintln!("{}", summary(s));
        if is_same(&kept, s) == Some(false) {
            eprintln!("  takes the place of the one in the vault, which stays in its history");
        }
    }
    eprintln!("{DISK}");
    let names: Vec<String> = skills.iter().map(|(s, _)| s.name().into()).collect();
    change(place, "save", save_fields(&skills, &to), true)?;
    tell(place, &names)
}

/// How these are now.
fn tell(place: &Place, names: &[String]) -> Result<String, Fail> {
    let all = listed(place, vec![])?;
    let mine = all.arr().unwrap_or(&[]).iter();
    let mine = mine.filter(|j| field(j, "id").is_empty() && names.iter().any(|n| n == field(j, "name")));
    let lines: Vec<String> = mine.map(|j| format!("{}: {}", field(j, "name"), states(j))).collect();
    Ok(lines.join("\n"))
}

/// What the page is looking at, from outside the vault. Kept here so that
/// what the person read is what is saved.
pub type Shelf = Vec<Found>;

/// What the screens ask about skills that are not in the vault yet.
pub fn page(place: &Place, shelf: &mut Shelf, r: &Json) -> Result<Json, Fail> {
    let at = |j: &Json| j.int().and_then(|n| usize::try_from(n).ok());
    let gone = || Fail::Other("look again".into());
    match field(r, "op") {
        "skill-find" => {
            shelf.clear();
            let (from, ai) = (field(r, "from").trim(), field(r, "ai"));
            *shelf = if !ai.is_empty() {
                let skill = installed_in(ai, field(r, "name"))?;
                vec![Found { name: skill.name().into(), skill: Ok(skill), ais: vec![ai.into()] }]
            } else if from.is_empty() {
                read::installed()
            } else {
                read::from(from, &place.private()?)?
            };
            let kept = digests(place)?;
            let one = |f: &Found| {
                let mut all = match &f.skill {
                    Ok(s) => read::look_json(s),
                    Err(e) => vec![("name".into(), visible(&f.name).into()), ("error".into(), e.as_str().into())],
                };
                let same = f.skill.as_ref().ok().and_then(|s| is_same(&kept, s));
                all.push(("same".into(), same.map_or(Json::Null, Json::from)));
                all.push(("from".into(), Json::Arr(f.ais.iter().map(|a| a.as_str().into()).collect())));
                Json::Obj(all)
            };
            Ok(Json::Arr(shelf.iter().map(one).collect()))
        }
        "skill-read" => {
            let found = r.get("n").and_then(at).and_then(|n| shelf.get(n)).ok_or_else(gone)?;
            let bytes = found.skill.as_ref().ok().and_then(|s| s.file(field(r, "file"))).ok_or_else(gone)?;
            Ok(std::str::from_utf8(bytes).map_or(Json::Null, |t| visible(t).into()))
        }
        _ => {
            let picks = r.get("picks").and_then(Json::arr).unwrap_or(&[]);
            let found = picks.iter().map(|n| at(n).and_then(|n| shelf.get(n)).cloned()).collect::<Option<Vec<_>>>();
            let found = found.filter(|f| !f.is_empty()).ok_or_else(gone)?;
            let mut fields = save_fields(&chosen(found, &[], true)?, &[]);
            fields.push(("password".into(), field(r, "password").into()));
            change(place, "save", fields, false)?;
            Ok(object([("saved", (picks.len() as u64).into())]))
        }
    }
}
