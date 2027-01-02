//! Puts the skills in the folders where the AIs look for them, and keeps
//! both equal. What `paios` did not write, or what somebody changed since, is
//! never touched without the person asking.

use super::read::{home, shared, walk};
use paios_core::json::{Json, object};
use paios_core::skill::MAIN;
use paios_core::{Access, Skill};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// What was written where, in the vault's folder on this machine.
const FILE: &str = "skills.json";
pub const TEMPORARY: &str = ".paios.tmp";

/// The files of a folder, each with the hash of its content.
type Marks = BTreeMap<String, String>;

fn hash(bytes: &[u8]) -> String {
    let mut h = [0; 16];
    paios_crypto::blake2b(&[], bytes, &mut h);
    h.iter().map(|b| format!("{b:02x}")).collect()
}

fn marks(s: &Skill) -> Marks {
    s.files().iter().map(|(p, b)| (p.clone(), hash(b))).collect()
}

/// The same for two skills only if they are equal.
pub fn digest(s: &Skill) -> String {
    hash(marks(s).iter().map(|(p, h)| format!("{h} {p}\n")).collect::<String>().as_bytes())
}

/// What was written for one AI.
struct Entry {
    dir: PathBuf,
    files: Marks,
}

/// By AI and name of the skill.
struct Written {
    path: PathBuf,
    all: BTreeMap<(String, String), Entry>,
    changed: bool,
}

impl Written {
    fn load(dir: &Path) -> Result<Written, String> {
        let path = dir.join(FILE);
        let text = match std::fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => "[]".into(),
            Err(e) => return Err(e.to_string()),
        };
        let one = |j: &Json| {
            let text = |k: &str| j.get(k).and_then(Json::str).map(String::from);
            let files = j.get("files")?.obj()?.iter().map(|(p, h)| Some((p.clone(), h.str()?.to_string())));
            let entry = Entry { dir: text("dir")?.into(), files: files.collect::<Option<_>>()? };
            Some(((text("ai")?, text("name")?), entry))
        };
        let all = Json::parse(&text).ok().and_then(|j| j.arr()?.iter().map(one).collect::<Option<_>>());
        // Without knowing what is ours, nothing may be changed.
        let all = all.ok_or_else(|| format!("{} is damaged", path.display()))?;
        Ok(Written { path, all, changed: false })
    }

    fn set(&mut self, key: (String, String), e: Entry) {
        self.changed = true;
        self.all.insert(key, e);
    }

    fn take(&mut self, key: &(String, String)) -> Option<Entry> {
        self.changed = true;
        self.all.remove(key)
    }

    fn save(&mut self) -> Result<(), String> {
        if !std::mem::take(&mut self.changed) {
            return Ok(());
        }
        let one = |((ai, name), e): (&(String, String), &Entry)| {
            let files = e.files.iter().map(|(p, h)| (p.clone(), h.as_str().into())).collect();
            object([
                ("ai", ai.as_str().into()),
                ("name", name.as_str().into()),
                ("dir", e.dir.to_string_lossy().into_owned().into()),
                ("files", Json::Obj(files)),
            ])
        };
        let all = Json::Arr(self.all.iter().map(one).collect());
        paios_vault::replace_file(&self.path, all.to_string().as_bytes()).map_err(|e| e.to_string())
    }
}

/// What is now in the folder of a skill.
enum Disk {
    Missing,
    Files(Marks),
    /// It is a link, or has one, or is too large: not as we leave it.
    Other,
}

fn look(dir: &Path) -> Disk {
    match dir.symlink_metadata() {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Disk::Missing,
        Ok(m) if m.is_dir() => {}
        _ => return Disk::Other,
    }
    marks_in(dir).map_or(Disk::Other, |m| if m.is_empty() { Disk::Missing } else { Disk::Files(m) })
}

/// Also follows a link to the folder itself, as the AIs do.
fn marks_in(dir: &Path) -> Option<Marks> {
    let mut left = 2 * paios_core::skill::MAX_SIZE as u64;
    let one = |(path, place): (String, PathBuf)| {
        left = left.checked_sub(place.metadata().ok()?.len())?;
        Some((path, hash(&std::fs::read(place).ok()?)))
    };
    walk(dir).ok()?.into_iter().map(one).collect()
}

/// How a skill is in an AI.
#[derive(Clone, PartialEq, Debug)]
pub enum State {
    Off,
    On,
    /// It has no folder for skills, and asks the bridge.
    Bridge,
    /// Ours, and changed there since.
    Edited(Vec<String>),
    /// Another with the same name, which is not ours.
    Theirs,
    Failed(String),
}

/// What the person decided about a skill.
pub struct Wish {
    pub name: String,
    /// Nothing if two computers disagree about what it says.
    pub skill: Option<Arc<Skill>>,
    /// The connected AIs that have it.
    pub on: HashSet<String>,
}

/// Something the person asked for one skill in one AI.
#[derive(Clone, Copy, PartialEq)]
pub enum Order {
    /// What is there came from the same place, and is ours from now on.
    Adopt,
    /// What is there gives way.
    Replace,
}

pub struct Settled {
    pub states: BTreeMap<(String, String), State>,
    /// Folders that gave way, and where they are now.
    pub moved: Vec<PathBuf>,
}

/// Makes the folders of the AIs as the person decided. `dir` is the vault's
/// folder on this machine.
pub fn settle(
    dir: &Path,
    clients: &[Access],
    wishes: &[Wish],
    order: Option<(Order, &str, &str)>,
) -> Result<Settled, String> {
    let mut written = Written::load(dir)?;
    let mut out = Settled { states: BTreeMap::new(), moved: Vec::new() };
    let mut pairs: Vec<(String, String)> = written.all.keys().cloned().collect();
    pairs.extend(clients.iter().flat_map(|c| wishes.iter().map(|w| (c.name.clone(), w.name.clone()))));
    pairs.sort();
    pairs.dedup();
    for key in pairs {
        let (ai, name) = (&key.0, &key.1);
        let wish = wishes.iter().find(|w| w.name == *name);
        let on = wish.is_some_and(|w| w.on.contains(ai)) && clients.iter().any(|c| c.name == *ai);
        let order = order.filter(|(_, a, n)| a == ai && n == name).map(|o| o.0);
        let state = match home(ai) {
            None if on => State::Bridge,
            None => State::Off,
            // Not known what to write until the person decides.
            Some(_) if on && wish.is_some_and(|w| w.skill.is_none()) => State::On,
            Some(base) => {
                let want = wish.filter(|_| on).and_then(|w| w.skill.as_deref());
                // Two AIs whose folders are the same one, through a link.
                let twin = || {
                    let real = std::fs::canonicalize(&base).ok()?;
                    let same = |c: &&Access| {
                        c.name != *ai && home(&c.name).and_then(|h| std::fs::canonicalize(h).ok()) == Some(real.clone())
                    };
                    let twin = clients.iter().filter(same).find(|c| wish.is_some_and(|w| w.on.contains(&c.name)))?;
                    Some(twin.name.clone())
                };
                one(&mut written, &key, &base.join(name), want, order, &mut out.moved, twin)
                    .unwrap_or_else(State::Failed)
            }
        };
        out.states.insert(key, state);
    }
    written.save()?;
    Ok(out)
}

fn one(
    written: &mut Written,
    key: &(String, String),
    dir: &Path,
    want: Option<&Skill>,
    order: Option<Order>,
    moved: &mut Vec<PathBuf>,
    twin: impl Fn() -> Option<String>,
) -> Result<State, String> {
    let fail = |e: std::io::Error| format!("{}: {e}", dir.display());
    let wanted = want.map(marks);
    // The settings of the AI moved, and with them the folder.
    if written.all.get(key).is_some_and(|e| e.dir != *dir) {
        let old = written.take(key).expect("just seen");
        if let Disk::Files(now) = look(&old.dir)
            && now.iter().all(|(p, h)| old.files.get(p) == Some(h))
        {
            remove(&old.dir, old.files.keys()).map_err(fail)?;
        }
    }
    let mut disk = look(dir);
    if order == Some(Order::Replace) && !matches!(disk, Disk::Missing) {
        moved.push(set_aside(dir).map_err(fail)?);
        written.take(key);
        disk = Disk::Missing;
    }
    let ours = written.all.get(key).map(|e| e.files.clone());
    let keep = |written: &mut Written, files: Marks| {
        written.set(key.clone(), Entry { dir: dir.into(), files });
        Ok(State::On)
    };
    match (ours, want, wanted) {
        (Some(old), Some(skill), Some(new)) => {
            let Disk::Files(now) = disk else { return Ok(State::Edited(Vec::new())) };
            if now == new {
                return if old == new { Ok(State::On) } else { keep(written, new) };
            }
            // Ours are as they were, or already as they will be, if this was
            // interrupted before.
            let odd = now.iter().filter(|(p, h)| old.get(*p) != Some(h) && new.get(*p) != Some(h)).map(|(p, _)| p);
            // Without the main file, it is the first writing that did not end.
            let ended = now.contains_key(MAIN);
            let gone = old.keys().filter(|p| ended && new.contains_key(*p) && !now.contains_key(*p));
            let odd: Vec<String> = odd.chain(gone).cloned().collect();
            if !odd.is_empty() {
                return Ok(State::Edited(odd));
            }
            write(dir, skill, &now, &new).map_err(fail)?;
            keep(written, new)
        }
        (Some(old), ..) => {
            if let Some(twin) = twin() {
                let e = written.take(key).expect("it is ours");
                written.all.entry((twin, key.1.clone())).or_insert(e);
                return Ok(State::Off);
            }
            match disk {
                Disk::Missing => {}
                Disk::Files(now) => {
                    let odd: Vec<String> =
                        now.iter().filter(|(p, h)| old.get(*p) != Some(h)).map(|(p, _)| p.clone()).collect();
                    if !odd.is_empty() {
                        return Ok(State::Edited(odd));
                    }
                    remove(dir, old.keys()).map_err(fail)?;
                }
                Disk::Other => return Ok(State::Edited(Vec::new())),
            }
            written.take(key);
            Ok(State::Off)
        }
        (None, Some(skill), Some(new)) => match disk {
            Disk::Files(now) if now == new => {
                if order == Some(Order::Adopt) {
                    return keep(written, new);
                }
                Ok(State::On)
            }
            // Ours, interrupted before its last file, which is the main one.
            Disk::Files(now) if now.contains_key(MAIN) || now.iter().any(|(p, h)| new.get(p) != Some(h)) => {
                Ok(State::Theirs)
            }
            Disk::Other if marks_in(dir).is_some_and(|m| m == new) => Ok(State::On),
            Disk::Other => Ok(State::Theirs),
            _ => {
                // It would see two with the same name.
                let other = shared(&key.0).map(|d| d.join(&key.1)).filter(|d| d.join(MAIN).is_file());
                if order != Some(Order::Replace)
                    && let Some(other) = other
                {
                    return Ok(if marks_in(&other) == Some(new) { State::On } else { State::Theirs });
                }
                // Known as ours before it is there, or an interruption would
                // leave something that nobody takes away.
                let state = keep(written, new.clone());
                written.save()?;
                write(dir, skill, &Marks::new(), &new).map_err(fail)?;
                state
            }
        },
        _ => {
            let there = |d: PathBuf| d.join(MAIN).is_file();
            let own = there(dir.into()) || shared(&key.0).is_some_and(|d| there(d.join(&key.1)));
            Ok(if own { State::Theirs } else { State::Off })
        }
    }
}

/// Writes what differs. The main file goes last, because a folder without it
/// is not a skill yet. `look` made sure that there are no links inside.
fn write(dir: &Path, skill: &Skill, now: &Marks, new: &Marks) -> std::io::Result<()> {
    paios_vault::private_dir(dir)?;
    let (main, rest): (Vec<_>, Vec<_>) = skill.files().iter().partition(|(p, _)| p == MAIN);
    for (path, bytes) in rest.into_iter().filter(|(p, _)| now.get(p) != new.get(p)) {
        put(&dir.join(path), bytes)?;
    }
    remove(dir, now.keys().filter(|p| !new.contains_key(*p)))?;
    main.into_iter().filter(|(p, _)| now.get(p) != new.get(p)).try_for_each(|(p, b)| put(&dir.join(p), b))
}

fn put(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let folder = path.parent().expect("it is in the folder of the skill");
    paios_vault::private_dir(folder)?;
    let new = folder.join(TEMPORARY);
    let _ = std::fs::remove_file(&new);
    let mut f = paios_vault::private_file(&new)?;
    f.write_all(bytes)?;
    // Scripts say which program runs them, and some are called by their name.
    #[cfg(unix)]
    if bytes.starts_with(b"#!") || bytes.starts_with(b"\x7fELF") {
        f.set_permissions(std::os::unix::fs::PermissionsExt::from_mode(0o700))?;
    }
    drop(f);
    std::fs::rename(&new, path)
}

/// Takes these files, and the folders that became empty.
fn remove<'a>(dir: &Path, files: impl Iterator<Item = &'a String>) -> std::io::Result<()> {
    let mut folders = vec![dir.to_path_buf()];
    // The main one first: without it, it is no longer a skill.
    let mut files: Vec<&String> = files.collect();
    files.sort_by_key(|p| *p != MAIN);
    for path in files {
        match std::fs::remove_file(dir.join(path)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
        folders.extend(path.match_indices('/').map(|(i, _)| dir.join(&path[..i])));
    }
    folders.sort_by_key(|f| std::cmp::Reverse(f.as_os_str().len()));
    folders.dedup();
    for f in folders {
        let _ = std::fs::remove_dir(f);
    }
    Ok(())
}

/// Out of the folder where the AI looks, beside it. Nothing of the person's is
/// erased.
fn set_aside(dir: &Path) -> std::io::Result<PathBuf> {
    let base = dir.parent().and_then(Path::parent).expect("it is in the folder of an AI").join("skills-replaced");
    paios_vault::private_dir(&base)?;
    let name = dir.file_name().expect("a skill has a name").to_string_lossy();
    let free = (1..).map(|n| base.join(format!("{name}-{n}"))).find(|p| p.symlink_metadata().is_err());
    let free = free.expect("there is always another number");
    std::fs::rename(dir, &free)?;
    Ok(free)
}

/// Takes what was written for an AI that is no longer connected, even with
/// the vault closed.
pub fn withdraw(dir: &Path, ai: &str) -> Result<Vec<String>, String> {
    let mut written = Written::load(dir)?;
    let keys: Vec<_> = written.all.keys().filter(|(a, _)| a == ai).cloned().collect();
    let mut left = Vec::new();
    for key in keys {
        let at = written.all[&key].dir.clone();
        match one(&mut written, &key, &at, None, None, &mut Vec::new(), || None) {
            Ok(State::Off | State::Theirs) => {}
            _ => left.push(at.display().to_string()),
        }
    }
    written.save()?;
    Ok(left)
}
