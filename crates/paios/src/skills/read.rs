//! Skills that are still outside the vault: in a folder, in the AIs installed
//! here, or in a git repository. Nothing in them is ever run.

use crate::remote::{self, Trouble};
use crate::{hooks, record};
use paios_core::Skill;
use paios_core::json::{Json, object};
use paios_core::skill::{Files, MAIN, MAX_FILES, MAX_SIZE, has_field};
use std::path::{Path, PathBuf};

/// The folder where each AI looks for the skills of the person: a variable
/// that moves it, and the folders inside the home.
const HOMES: [(&str, &str, &[&str]); 5] = [
    ("claude", "CLAUDE_CONFIG_DIR", &[".claude"]),
    // It now prefers ~/.agents/skills, but other AIs read that one too, and
    // the person could not choose for each.
    ("codex", "CODEX_HOME", &[".codex"]),
    ("gemini", "", &[".gemini"]),
    ("agy", "", &[".gemini", "config"]),
    ("deepseek", "DSH_HOME", &[".dsh"]),
];

/// Where more than one AI looks. Nothing is written there.
const SHARED: &str = ".agents";

/// Nothing for an AI that has no such folder.
pub fn home(ai: &str) -> Option<PathBuf> {
    let (_, var, folders) = HOMES.iter().find(|h| h.0 == ai)?;
    Some(hooks::folder(var, folders)?.join("skills"))
}

/// What this AI also reads, besides its own folder.
pub fn shared(ai: &str) -> Option<PathBuf> {
    HOMES.iter().find(|h| h.0 == ai && ai != "claude")?;
    Some(hooks::folder("", &[SHARED])?.join("skills"))
}

/// Made by systems and programs, and of no use to a skill.
pub fn is_litter(name: &str) -> bool {
    [".git", ".DS_Store", "Thumbs.db", "desktop.ini", "__pycache__", super::desk::TEMPORARY].contains(&name)
}

/// Every file of a folder, by its path with `/`. A link or a special file is
/// an error, because it may lead anywhere.
pub fn walk(root: &Path) -> Result<Vec<(String, PathBuf)>, String> {
    let (mut out, mut left) = (Vec::new(), vec![(String::new(), root.to_path_buf())]);
    let mut folders = 0;
    while let Some((before, dir)) = left.pop() {
        for e in std::fs::read_dir(&dir).map_err(|e| e.to_string())? {
            let e = e.map_err(|e| e.to_string())?;
            let name = e.file_name().into_string().map_err(|_| "it has a name that is not UTF-8")?;
            if is_litter(&name) {
                continue;
            }
            let path = format!("{before}{name}");
            // Of the entry itself, not of where a link leads.
            let kind = e.file_type().map_err(|e| e.to_string())?;
            if kind.is_dir() {
                folders += 1;
                left.push((path + "/", e.path()));
            } else if kind.is_file() {
                out.push((path, e.path()));
            } else {
                return Err(format!("it has a link or a special file: {}", super::visible(&path)));
            }
            if out.len() > MAX_FILES || folders > MAX_FILES {
                return Err(format!("it has more than {MAX_FILES} files"));
            }
        }
    }
    out.sort();
    Ok(out)
}

/// The content of a folder, within the limits of a skill.
pub fn files(root: &Path) -> Result<Files, String> {
    use std::io::Read;
    let mut left = MAX_SIZE as u64;
    let mut out = Files::new();
    for (path, place) in walk(root)? {
        let mut bytes = Vec::new();
        let f = std::fs::File::open(&place).map_err(|e| format!("{}: {e}", super::visible(&path)))?;
        f.take(left + 1).read_to_end(&mut bytes).map_err(|e| e.to_string())?;
        left = left.checked_sub(bytes.len() as u64).ok_or_else(|| format!("it is over {} MB", MAX_SIZE >> 20))?;
        out.push((path, bytes));
    }
    Ok(out)
}

pub fn skill(root: &Path) -> Result<Skill, String> {
    Skill::new(files(root)?).map_err(|e| e.to_string())
}

/// A skill outside the vault.
#[derive(Clone)]
pub struct Found {
    /// Of the folder, when the skill cannot be read.
    pub name: String,
    pub skill: Result<Skill, String>,
    /// The AIs that have it, or nothing if it was not found in one. An empty
    /// name is the folder that several of them read.
    pub ais: Vec<String>,
}

/// What is in this folder: one skill, or several, each in its own.
fn inside(root: &Path, links: bool) -> Vec<(String, PathBuf)> {
    let name = |p: &Path| p.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned());
    if root.join(MAIN).is_file() {
        return vec![(name(root), root.into())];
    }
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(root).into_iter().flatten().flatten().map(|e| e.path()).collect();
    dirs.sort();
    // The name of a skill never begins with a dot, and programs keep their
    // own things in such folders. A link in the folder of an AI was put there
    // by the person; in a folder from outside it may lead anywhere.
    dirs.retain(|d| !name(d).starts_with('.') && (links || !d.is_symlink()) && d.join(MAIN).is_file());
    dirs.into_iter().map(|d| (name(&d), d)).collect()
}

/// The skills already in the AIs of this computer. The same one in several
/// places is one.
pub fn installed() -> Vec<Found> {
    let mut places: Vec<(String, PathBuf)> = HOMES.iter().filter_map(|h| Some((h.0.into(), home(h.0)?))).collect();
    places.extend(hooks::folder("", &[SHARED]).map(|d| (String::new(), d.join("skills"))));
    for old in ["antigravity-cli", "antigravity"] {
        places.extend(hooks::folder("", &[".gemini", old]).map(|d| ("agy".into(), d.join("skills"))));
    }
    let mut out: Vec<Found> = Vec::new();
    for (ai, place) in places {
        for (name, dir) in inside(&place, true) {
            let skill = skill(&dir);
            let same = |f: &&mut Found| match (&f.skill, &skill) {
                (Ok(a), Ok(b)) => a == b,
                (Err(_), Err(_)) => f.name == name,
                _ => false,
            };
            match out.iter_mut().find(same) {
                Some(f) if f.ais.contains(&ai) => {}
                Some(f) => f.ais.push(ai.clone()),
                None => {
                    let name = skill.as_ref().map_or(name, |s| s.name().into());
                    out.push(Found { name, skill, ais: vec![ai.clone()] });
                }
            }
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

/// What is in a folder or at the address of a repository. `scratch` is where
/// the repository may be for a moment.
pub fn from(place: &str, scratch: &Path) -> Result<Vec<Found>, String> {
    let address = place.strip_prefix("git:").or_else(|| place.starts_with("https://").then_some(place));
    let ((root, links), _gone) = match address {
        Some(a) => {
            let t = Scratch::new(scratch)?;
            (fetch(a, &t.0)?, Some(t))
        }
        None => {
            let home = place.strip_prefix("~/").or_else(|| place.strip_prefix("~\\"));
            let root = home.and_then(|rest| Some(hooks::folder("", &[])?.join(rest))).unwrap_or_else(|| place.into());
            ((root, Vec::new()), None)
        }
    };
    if !root.is_dir() {
        return Err(format!("{} is not a folder", super::visible(place)));
    }
    let mut dirs = inside(&root, false);
    // As in the repositories of many skills.
    for usual in ["skills", ".claude/skills", ".agents/skills"] {
        if dirs.is_empty() {
            let d = root.join(usual);
            dirs = if d.is_symlink() { Vec::new() } else { inside(&d, false) };
        }
    }
    if dirs.is_empty() {
        return Err(format!("there is no {MAIN} in {}", super::visible(place)));
    }
    let found = dirs.into_iter().take(MAX_FILES).map(|(folder, d)| {
        let linked = links.iter().any(|l| l.starts_with(&d));
        let skill = if linked { Err("it has a link".into()) } else { skill(&d) };
        Found { name: skill.as_ref().map_or(folder, |s| s.name().into()), skill, ais: Vec::new() }
    });
    Ok(found.collect())
}

/// A folder that goes away with whoever asked for it.
struct Scratch(PathBuf);

impl Scratch {
    fn new(dir: &Path) -> Result<Scratch, String> {
        let mut n = [0; 8];
        paios_platform::random(&mut n).map_err(|e| e.to_string())?;
        let name: String = n.iter().map(|b| format!("{b:02x}")).collect();
        let dir = dir.join(format!("skill-{name}"));
        std::fs::create_dir_all(dir.join("files")).map_err(|e| e.to_string())?;
        Ok(Scratch(dir))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Brings the last state of a repository, and gives the folder in it that the
/// address is about, and the links that came as files. Also takes the address of a folder as GitHub shows it.
fn fetch(address: &str, dir: &Path) -> Result<(PathBuf, Vec<PathBuf>), String> {
    remote::Place(format!("git:{address}")).check()?;
    let (address, branch, inner) = match address.split_once("/tree/") {
        Some((a, rest)) if a.starts_with("https://") => {
            let (branch, inner) = rest.split_once('/').unwrap_or((rest, ""));
            (a, branch, inner.trim_end_matches('/'))
        }
        _ => (address, "HEAD", ""),
    };
    let odd = |s: &str| s.starts_with('-') || s.contains([':', '+', '*', '\\']);
    if branch.is_empty() || odd(branch) || inner.split('/').any(|p| p == "..") {
        return Err("bad address".into());
    }
    let (meta, files) = (dir.join("git"), dir.join("files"));
    let git = |args: &[&str]| -> Result<String, String> {
        let mut c = std::process::Command::new("git");
        // Nothing in the repository, nor in the settings of the person, may
        // run a program or write outside.
        for s in ["core.symlinks=false", "core.protectNTFS=true", "core.protectHFS=true", "core.fsmonitor=false"] {
            c.args(["-c", s]);
        }
        c.args(["-c", "core.autocrlf=false", "-c", "gc.auto=0", "-c"]);
        c.arg(format!("core.hooksPath={}", dir.join("none").display()));
        c.arg("--git-dir").arg(&meta).arg("--work-tree").arg(&files).args(args);
        c.env("GIT_TERMINAL_PROMPT", "0").env("GIT_ALLOW_PROTOCOL", "https:ssh:file");
        c.env("GIT_SSH_COMMAND", "ssh -oBatchMode=yes -oConnectTimeout=15");
        for v in ["GIT_INDEX_FILE", "GIT_OBJECT_DIRECTORY", "GIT_NAMESPACE"] {
            c.env_remove(v);
        }
        match remote::run(c) {
            Ok((0, out, _)) => Ok(out),
            Ok((_, _, e)) | Err(Trouble::Away(e) | Trouble::Tell(e)) => Err(e),
        }
    };
    git(&["init", "-q", "--template="])?;
    std::fs::create_dir_all(meta.join("info")).map_err(|e| e.to_string())?;
    let plain = "* -text -eol -filter -ident -working-tree-encoding\n";
    std::fs::write(meta.join("info").join("attributes"), plain).map_err(|e| e.to_string())?;
    git(&["fetch", "-q", "--depth=1", "--no-tags", "--no-recurse-submodules", "--", address, branch])?;
    git(&["read-tree", "--reset", "FETCH_HEAD"])?;
    // Links come as small files, which would be a skill with a part missing.
    let listed = git(&["ls-files", "-s", "-z"])?;
    let links: Vec<&str> = listed.split('\0').filter(|l| l.starts_with("120000 ")).collect();
    let links: Vec<&str> = links.iter().filter_map(|l| Some(l.split_once('\t')?.1)).collect();
    git(&["checkout-index", "-q", "-a", "-f"])?;
    Ok((files.join(inner), links.iter().map(|l| files.join(l)).collect()))
}

/// What the person must know before accepting. It does not say whether the
/// skill is good: no program can.
pub struct Look<'a> {
    pub programs: Vec<&'a str>,
    /// Claude Code runs commands written in this way, without asking.
    pub runs: bool,
    /// It asks that tools be used without asking the person.
    pub tools: bool,
    pub secrets: Vec<&'a str>,
    /// Characters that a person does not see and an AI reads.
    pub unseen: Vec<&'a str>,
}

const PROGRAMS: &str = " sh bash zsh fish csh ksh command py pyw js mjs cjs ts mts cts rb pl php lua tcl r jl ps1 psm1 bat \
cmd vbs vbe wsf hta js jse exe com scr msi dll so dylib jar class app scpt applescript wasm elf bin run deb rpm pkg \
appimage apk ";

pub fn is_program(path: &str, bytes: &[u8]) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    let known = name.rsplit_once('.').is_some_and(|(_, e)| PROGRAMS.contains(&format!(" {} ", e.to_lowercase())));
    let starts: [&[u8]; 7] =
        [b"#!", b"\x7fELF", b"MZ", b"\xcf\xfa\xed\xfe", b"\xce\xfa\xed\xfe", b"\xca\xfe\xba\xbe", b"\0asm"];
    known || starts.iter().any(|s| bytes.starts_with(s)) || ["Makefile", "justfile"].contains(&name)
}

pub fn look(s: &Skill) -> Look<'_> {
    let main = s.file(MAIN).and_then(|b| std::str::from_utf8(b).ok()).unwrap_or("");
    let texts = || s.files().iter().filter_map(|(p, b)| Some((p.as_str(), std::str::from_utf8(b).ok()?)));
    Look {
        programs: s.files().iter().filter(|(p, b)| is_program(p, b)).map(|(p, _)| p.as_str()).collect(),
        runs: main.contains("!`") || main.contains("```!") || has_field(main, "hooks"),
        tools: has_field(main, "allowed-tools"),
        secrets: texts().filter(|(_, t)| record::hide(t) != **t).map(|(p, _)| p).collect(),
        unseen: texts().filter(|(_, t)| t.chars().any(super::is_unseen)).map(|(p, _)| p).collect(),
    }
}

/// For the screens.
pub fn look_json(s: &Skill) -> Vec<(String, Json)> {
    let l = look(s);
    let list = |v: &[&str]| Json::Arr(v.iter().map(|p| super::visible(p).into()).collect());
    let files = s.files().iter().map(|(p, b)| {
        let program = l.programs.contains(&p.as_str());
        object([("path", p.as_str().into()), ("size", (b.len() as u64).into()), ("program", program.into())])
    });
    let all = object([
        ("name", s.name().into()),
        ("about", super::visible(s.about()).into()),
        ("digest", super::desk::digest(s).into()),
        ("size", (s.size() as u64).into()),
        ("files", Json::Arr(files.collect())),
        ("runs", l.runs.into()),
        ("tools", l.tools.into()),
        ("secrets", list(&l.secrets)),
        ("unseen", list(&l.unseen)),
    ]);
    let Json::Obj(all) = all else { unreachable!() };
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_what_is_inside() {
        let s = |body: &str, more: &[(&str, &[u8])]| {
            let main = format!("---\nname: x\ndescription: y\n{body}");
            let files = [(MAIN, main.as_bytes())].into_iter().chain(more.iter().copied());
            Skill::new(files.map(|(p, b)| (p.to_string(), b.to_vec())).collect()).unwrap()
        };
        let plain = s("---\nDo `this`! And that.", &[("notes.md", b"hi"), ("a.png", b"\x89PNG")]);
        let l = look(&plain);
        assert!(l.programs.is_empty() && !l.runs && !l.tools && l.secrets.is_empty() && l.unseen.is_empty());
        let odd = s(
            "allowed-tools: Bash\n---\nNow: !`git diff`",
            &[
                ("a.PY", b""),
                ("go", b"#!/bin/sh\n"),
                ("x.dat", b"MZ\x90"),
                (".env", b"API_KEY=abc"),
                ("b.md", "a\u{202e}b".as_bytes()),
            ],
        );
        let l = look(&odd);
        assert_eq!(l.programs, ["a.PY", "go", "x.dat"]);
        assert!(l.runs && l.tools && l.secrets == [".env"] && l.unseen == ["b.md"]);
    }
}
