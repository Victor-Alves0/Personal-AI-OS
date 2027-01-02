//! The skills inside the open vault.

use super::desk::{self, Order, State, Wish};
use super::{read, visible};
use crate::clients::Clients;
use crate::service::{Service, decode, list, need, now, number};
use paios_core::json::{Json, object};
use paios_core::skill::{Kept, MAIN, files_from};
use paios_core::{Access, Body, Note, Skill, text};
use std::collections::HashSet;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};

type Answer = Result<String, String>;

/// Where an AI finds them, among the spaces of the notes, and how it asks for
/// one.
const SPACE: &str = "skills";
const PREFIX: &str = "skill:";
const ROWS: usize = 30;

/// Whether it takes away, and so does not need the password.
fn is_less(r: &Json) -> bool {
    match r.get("do").and_then(Json::str) {
        Some("remove" | "reject") => true,
        Some("use") => r.get("on").and_then(Json::bool) == Some(false),
        _ => false,
    }
}

/// What the open vault does for the skills, besides keeping them.
#[derive(Default)]
pub struct Skills {
    /// One at a time in the folders of the AIs.
    busy: Mutex<()>,
    /// Said once, until it is solved.
    told: Mutex<HashSet<String>>,
}

fn guard<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Skills {
    /// Answers the person about `skills`, and does what they ask with
    /// `skill`. An AI that runs commands passes for the person, so whatever
    /// gives a skill to an AI, or changes one, takes the password.
    pub fn answer(
        &self,
        service: &Mutex<Option<Service>>,
        dir: &Path,
        r: &Json,
        check: impl Fn(&str) -> Result<(), String>,
    ) -> Answer {
        if r.get("op").and_then(Json::str) == Some("skills") {
            let settled = self.settle(service, dir, None)?;
            let clients = Clients::load(dir)?.list;
            return guard(service).as_ref().ok_or("locked")?.skills(&clients, &settled, r);
        }
        if !is_less(r) {
            check(r.get("password").and_then(Json::str).ok_or("missing password")?)?;
        }
        let clients = Clients::load(dir)?.list;
        let text = |k: &str| r.get(k).and_then(Json::str).unwrap_or("");
        let replace = text("do") == "replace";
        let done = match replace {
            true => String::new(),
            false => guard(service).as_mut().ok_or("locked")?.change_skill(&clients, r)?,
        };
        let adopt = list(r, "adopt")?;
        for name in list(r, "names")? {
            for ai in &adopt {
                self.settle(service, dir, Some((Order::Adopt, ai, &name)))?;
            }
        }
        let order = replace.then_some((Order::Replace, text("ai"), text("name")));
        let settled = self.settle(service, dir, order)?;
        let moved: Vec<String> =
            settled.moved.iter().map(|p| format!("what was there is now in {}", p.display())).collect();
        Ok(if replace { if moved.is_empty() { "done".into() } else { moved.join("\n") } } else { done })
    }

    /// Makes the folders of the AIs as the person decided.
    fn settle(
        &self,
        service: &Mutex<Option<Service>>,
        dir: &Path,
        order: Option<(Order, &str, &str)>,
    ) -> Result<desk::Settled, String> {
        let _one = guard(&self.busy);
        let clients = Clients::load(dir)?.list;
        let wishes = guard(service).as_ref().ok_or("locked")?.wishes(&clients);
        desk::settle(dir, &clients, &wishes, order)
    }

    /// The same now and then, and what the person must know about it.
    pub fn keep(&self, service: &Mutex<Option<Service>>, dir: &Path) -> Vec<String> {
        let Ok(settled) = self.settle(service, dir, None) else { return Vec::new() };
        let odd = settled.states.iter().filter_map(|((ai, name), state)| match state {
            State::Edited(_) => Some(format!("the skill {name} was changed in the folder of {ai}, see: paios skills")),
            State::Failed(e) => Some(format!("the skill {name} did not reach {ai}: {e}")),
            _ => None,
        });
        let odd: HashSet<String> = odd.collect();
        let mut told = guard(&self.told);
        let new = odd.difference(&told).cloned().collect();
        *told = odd;
        new
    }
}

fn state_json(ai: &str, state: &State, on: bool) -> Json {
    let (word, more) = match state {
        State::Off => ("off", Json::Null),
        State::On => ("on", Json::Null),
        State::Bridge => ("bridge", Json::Null),
        State::Edited(files) => ("edited", Json::Arr(files.iter().map(|f| visible(f).into()).collect())),
        State::Theirs => ("theirs", Json::Null),
        State::Failed(e) => ("failed", e.as_str().into()),
    };
    object([("ai", ai.into()), ("on", on.into()), ("state", word.into()), ("more", more)])
}

/// For whoever has the whole list of names and looks for one.
fn matches(s: &Skill, words: &[String]) -> bool {
    let all = format!("{} {}", s.name(), s.about()).to_lowercase();
    words.iter().all(|w| all.contains(w))
}

fn words(r: &Json) -> Vec<String> {
    let text = r.get("text").and_then(Json::str).unwrap_or("");
    text.to_lowercase().split_whitespace().map(String::from).collect()
}

impl Service {
    fn wishes(&self, clients: &[Access]) -> Vec<Wish> {
        let one = |(k, conflict): &(&Kept, bool)| {
            let (name, used) = (k.skill.name(), self.store.skills.usage(k.skill.name()));
            let on = clients.iter().filter(|c| used.is_on(c)).map(|c| c.name.clone()).collect();
            Wish { name: name.into(), skill: (!conflict).then(|| k.skill.clone()), on }
        };
        self.store.skills.all().iter().map(one).collect()
    }

    /// The skill with this name, or one that an AI proposed.
    fn one_skill(&self, r: &Json) -> Result<&Kept, String> {
        if let Some(id) = r.get("id").and_then(Json::str) {
            return self.store.skills.waiting().find(|k| k.id.text() == id).ok_or("it no longer waits".into());
        }
        let name = need(r, "name")?;
        self.store.skills.named(name).pop().ok_or_else(|| format!("no skill {}, see: paios skills", visible(name)))
    }

    /// Everything for a screen: all of them, or one with the text of a file.
    fn skills(&self, clients: &[Access], settled: &desk::Settled, r: &Json) -> Answer {
        if let Some(do_) = r.get("do").and_then(Json::str) {
            return match do_ {
                "history" => self.skill_history(need(r, "name")?),
                _ => Err(format!("unknown request {do_}")),
            };
        }
        let describe = |k: &Kept, conflict: bool| {
            let mut all = read::look_json(&k.skill);
            let used = self.store.skills.usage(k.skill.name());
            let ais = clients.iter().filter(|_| !k.waiting).map(|c| {
                let state = settled.states.get(&(c.name.clone(), k.skill.name().into())).unwrap_or(&State::Off);
                state_json(&c.name, state, used.is_on(c))
            });
            let more = object([
                ("id", if k.waiting { k.id.text().into() } else { Json::Null }),
                ("at", k.at.into()),
                ("by", k.by.as_str().into()),
                ("conflict", conflict.into()),
                ("rest", used.rest.into()),
                ("ais", Json::Arr(ais.collect())),
            ]);
            let Json::Obj(more) = more else { unreachable!() };
            all.extend(more);
            all
        };
        if r.get("name").is_some() || r.get("id").is_some() {
            let k = self.one_skill(r)?;
            let conflict = !k.waiting && self.store.skills.named(k.skill.name()).iter().any(|o| o.skill != k.skill);
            let path = r.get("file").and_then(Json::str).unwrap_or(MAIN);
            let bytes = k.skill.file(path).ok_or_else(|| format!("it has no {}", visible(path)))?;
            let mut all = describe(k, conflict);
            all.push(("text".into(), std::str::from_utf8(bytes).map_or(Json::Null, |t| visible(t).into())));
            return Ok(Json::Obj(all).to_string());
        }
        let words = words(r);
        let kept = self.store.skills.all();
        let waiting = self.store.skills.waiting().map(|k| (k, false));
        let all = waiting.chain(kept).filter(|(k, _)| matches(&k.skill, &words));
        Ok(Json::Arr(all.map(|(k, c)| Json::Obj(describe(k, c))).collect()).to_string())
    }

    /// Every version, from the oldest.
    fn skill_versions(&self, name: &str) -> Result<Vec<(u64, String, Arc<Skill>)>, String> {
        let ids: HashSet<_> = self.store.skills.named(name).iter().map(|k| k.id).collect();
        if ids.is_empty() {
            return Err(format!("no skill {}, see: paios skills", visible(name)));
        }
        let mut all = decode(self.vault.records().map_err(|e| e.to_string())?, &mut Vec::new());
        all.sort_by_key(|(v, e)| (e.clock, *v));
        let mut out: Vec<(u64, String, Arc<Skill>)> = Vec::new();
        for (_, e) in all {
            if let Body::Skill { id, skill, .. } = e.body
                && ids.contains(&id)
                && out.last().is_none_or(|(_, _, old)| *old != skill)
            {
                out.push((e.at, e.by, skill));
            }
        }
        Ok(out)
    }

    fn skill_history(&self, name: &str) -> Answer {
        let all = self.skill_versions(name)?;
        let one = |(i, (at, by, s)): (usize, &(u64, String, Arc<Skill>))| {
            let before = i.checked_sub(1).map(|i| &all[i].2);
            let new = s.files().iter().filter(|(p, b)| before.is_some_and(|o| o.file(p) != Some(b)));
            let gone = before.into_iter().flat_map(|o| o.files()).filter(|(p, _)| s.file(p).is_none());
            let changed = new.chain(gone).map(|(p, _)| visible(p).into()).collect();
            object([
                ("n", (i as u64 + 1).into()),
                ("at", (*at).into()),
                ("by", by.as_str().into()),
                ("changed", Json::Arr(changed)),
            ])
        };
        Ok(Json::Arr(all.iter().enumerate().map(one).collect()).to_string())
    }

    fn change_skill(&mut self, clients: &[Access], r: &Json) -> Answer {
        let plain = |e: paios_core::Error| e.to_string();
        match need(r, "do")? {
            // From the person's own hands: one or more, all or none.
            "save" => {
                let given = r.get("skills").and_then(Json::arr).ok_or("missing skills")?;
                let skills = given.iter().map(|f| Skill::new(files_from(Some(f))?)).collect::<Result<Vec<_>, _>>();
                let skills = skills.map_err(plain)?;
                let to = r.get("to").map(|_| list(r, "to")).transpose()?;
                if let Some(ai) = to.iter().flatten().find(|ai| !clients.iter().any(|c| c.name == **ai)) {
                    return Err(format!("{} is not connected, see: paios clients", visible(ai)));
                }
                for s in skills {
                    let (name, new) = (s.name().to_string(), self.store.skills.named(s.name()).is_empty());
                    let events = self.store.plan_skill(s, None, self.fresh()?, now()).map_err(plain)?;
                    self.write(events)?;
                    let mut used = self.store.skills.usage(&name);
                    match &to {
                        Some(to) => {
                            used.rest = false;
                            used.ais = to.iter().map(|ai| (ai.clone(), true)).collect();
                        }
                        None if new => (used.rest, used.ais) = (true, Default::default()),
                        None => {}
                    }
                    self.write(self.store.plan_use(used, now()))?;
                }
                Ok("saved".into())
            }
            "accept" => {
                let k = self.one_skill(r)?;
                if !k.waiting {
                    return Err("missing id".into());
                }
                let (id, skill) = (k.id, Skill::clone(&k.skill));
                let (name, new) = (skill.name().to_string(), self.store.skills.named(skill.name()).is_empty());
                let events = self.store.plan_skill(skill, Some(id), self.fresh()?, now()).map_err(plain)?;
                self.write(events)?;
                if new {
                    let used = paios_core::Use { name, rest: true, ..Default::default() };
                    self.write(self.store.plan_use(used, now()))?;
                }
                self.erase = true;
                Ok("accepted".into())
            }
            "reject" => {
                let id = self.one_skill(r).map(|k| k.id)?;
                self.write(self.store.plan_forget_skill(|k| k.waiting && k.id == id, now()))?;
                self.erase = true;
                Ok("rejected".into())
            }
            "remove" => {
                let name = self.one_skill(r)?.skill.name().to_string();
                self.write(self.store.plan_forget_skill(|k| !k.waiting && k.skill.name() == name, now()))?;
                self.erase = true;
                Ok("removed".into())
            }
            // In one AI, or in every one.
            "use" => {
                let name = self.one_skill(r)?.skill.name().to_string();
                let on = r.get("on").and_then(Json::bool).ok_or("missing on")?;
                let mut used = self.store.skills.usage(&name);
                let ais = list(r, "ais")?;
                if ais.is_empty() {
                    (used.rest, used.ais) = (on, Default::default());
                }
                for ai in ais {
                    if !clients.iter().any(|c| c.name == ai) {
                        return Err(format!("{} is not connected, see: paios clients", visible(&ai)));
                    }
                    used.ais.insert(ai, on);
                }
                self.write(self.store.plan_use(used, now()))?;
                Ok(if on { "on" } else { "off" }.into())
            }
            "revert" => {
                let mut all = self.skill_versions(need(r, "name")?)?;
                let n = number(r, "version")?.filter(|n| (1..=all.len()).contains(n));
                let n = n.ok_or_else(|| format!("it has {} versions, see: paios skill history", all.len()))?;
                let skill = Skill::clone(&all.swap_remove(n - 1).2);
                let events = self.store.plan_skill(skill, None, self.fresh()?, now()).map_err(plain)?;
                if events.is_empty() {
                    return Ok("it is already like that".into());
                }
                self.write(events)?;
                Ok(format!("back to version {n}"))
            }
            other => Err(format!("unknown request {other}")),
        }
    }

    /// What an AI asks through the same operations as for notes. Nothing if
    /// it is not about skills.
    pub fn about_skills(&mut self, access: &Access, r: &Json) -> Option<Answer> {
        let text = |k: &str| r.get(k).and_then(Json::str).unwrap_or("");
        let here = text("space") == SPACE;
        match text("op") {
            "remember" if here && text("text").trim_start().starts_with("---") && access.name != "owner" => {
                Some(self.propose(access, text("text")))
            }
            "search" if here => {
                let words = words(r);
                let all = self.store.skills.all();
                let mine = all.iter().filter(|(k, _)| self.has(access, k));
                let found: Vec<_> = mine.filter(|(k, _)| matches(&k.skill, &words)).collect();
                if found.is_empty() {
                    return None;
                }
                let line = |k: &Kept| {
                    let about = k.skill.about();
                    let short = text::cut(about, 160);
                    format!("{PREFIX}{} {short}{}", k.skill.name(), if short.len() < about.len() { "…" } else { "" })
                };
                let mut out: Vec<String> = found.iter().take(ROWS).map(|(k, _)| line(k)).collect();
                if found.len() > ROWS {
                    out.push(format!("[{} more, use other words]", found.len() - ROWS));
                }
                Some(Ok(out.join("\n")))
            }
            "read" => {
                let ids = list(r, "ids").ok()?;
                let (skills, notes): (Vec<String>, Vec<String>) = ids.into_iter().partition(|i| i.starts_with(PREFIX));
                if skills.is_empty() {
                    return None;
                }
                let from = number(r, "from").ok()?.unwrap_or(0);
                let mut out: Vec<String> = skills.iter().map(|s| self.read_skill(access, s, from)).collect();
                if !notes.is_empty() {
                    let ids = Json::Arr(notes.into_iter().map(Json::Str).collect());
                    out.push(self.answer(access, &object([("op", "read".into()), ("ids", ids)])).unwrap_or_else(|e| e));
                }
                Some(Ok(out.join("\n")))
            }
            _ => None,
        }
    }

    fn has(&self, access: &Access, k: &Kept) -> bool {
        access.name == "owner" || self.store.skills.usage(k.skill.name()).is_on(access)
    }

    /// `skill:NAME`, or `skill:NAME/FILE`.
    fn read_skill(&self, access: &Access, id: &str, from: usize) -> String {
        let (name, path) = id[PREFIX.len()..].split_once('/').unwrap_or((&id[PREFIX.len()..], MAIN));
        // The same words whether or not there is one that is off.
        let Some(k) = self.store.skills.named(name).pop().filter(|k| self.has(access, k)) else {
            return format!(
                "no skill {} for {}. The person sees theirs with: paios skills",
                visible(name),
                access.name
            );
        };
        let Some(bytes) = k.skill.file(path) else { return format!("{id} not found") };
        let Ok(all) = std::str::from_utf8(bytes) else { return format!("{id} is not text, {} bytes", bytes.len()) };
        let start = all.ceil_char_boundary(from.min(all.len()));
        let piece = text::cut(&all[start..], crate::service::READ_BYTES);
        let mut out = format!("{id}\n{piece}");
        let end = start + piece.len();
        if end < all.len() {
            out.push_str(&format!("\n[{} more bytes, from={end}]", all.len() - end));
        } else if path == MAIN && k.skill.files().len() > 1 {
            let others = k.skill.files().iter().filter(|(p, _)| p != MAIN).take(50).map(|(p, _)| p.as_str());
            out.push_str(&format!("\n[files, read as {PREFIX}{name}/FILE: {}]", others.collect::<Vec<_>>().join(", ")));
        }
        out
    }

    /// Nothing reaches any AI before the person accepts it, with the password.
    fn propose(&mut self, access: &Access, text: &str) -> Answer {
        if !access.sees(&Note { space: SPACE.into(), ..Note::default() }) {
            return Err("not allowed: space out of reach".into());
        }
        let skill =
            Skill::new(vec![(MAIN.into(), text.trim_start().as_bytes().to_vec())]).map_err(|e| e.to_string())?;
        let name = skill.name().to_string();
        let plan = self.store.plan_proposal(access, skill, self.fresh()?, now()).map_err(|e| e.to_string())?;
        self.write(plan.into_iter().collect())?;
        Ok(format!("waits for the person, who can accept it with: paios skill accept {name}"))
    }
}
