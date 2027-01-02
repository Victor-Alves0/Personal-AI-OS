//! Asks each AI program to tell about its sessions, in the settings file that
//! it has for that. What is already there stays as it is.

use paios_core::json::{Json, object};
use std::path::{Path, PathBuf};

/// Under these names, the program calls us at each moment.
struct Program {
    ai: &'static str,
    /// Where it looks for the file: a variable that moves the folder, the
    /// folder, and the file.
    file: (&'static str, &'static [&'static str], &'static str),
    /// The moment, and which tools or ways of starting it is about.
    moments: &'static [(&'static str, &'static str)],
    /// How many of its units of time make a second.
    second: u64,
}

const PROGRAMS: [Program; 4] = [
    Program {
        ai: "claude",
        file: ("CLAUDE_CONFIG_DIR", &[".claude"], "settings.json"),
        moments: &[
            ("SessionStart", "startup|clear|compact"),
            ("UserPromptSubmit", ""),
            ("PostToolUse", "Edit|Write|NotebookEdit"),
            ("Stop", ""),
            ("SessionEnd", ""),
        ],
        second: 1,
    },
    Program {
        ai: "codex",
        file: ("CODEX_HOME", &[".codex"], "hooks.json"),
        moments: &[
            ("SessionStart", "startup|clear|compact"),
            ("UserPromptSubmit", ""),
            ("PostToolUse", "apply_patch"),
            ("Stop", ""),
            ("SessionEnd", ""),
        ],
        second: 1,
    },
    Program {
        ai: "gemini",
        file: ("", &[".gemini"], "settings.json"),
        moments: &[
            ("SessionStart", ""),
            ("BeforeAgent", ""),
            ("AfterTool", "write_file|replace"),
            ("AfterAgent", ""),
            ("SessionEnd", ""),
        ],
        second: 1000,
    },
    Program {
        ai: "agy",
        file: ("", &[".gemini", "config"], "hooks.json"),
        moments: &[("SessionStart", ""), ("PostToolUse", "write_file|edit_file"), ("Stop", "")],
        second: 1,
    },
];

const NAME: &str = "paios";

/// The folder of an AI: where a variable says, or inside the person's home.
pub fn folder(var: &str, folders: &[&str]) -> Option<PathBuf> {
    let set = |v: &str| std::env::var_os(v).filter(|v| !v.is_empty()).map(PathBuf::from);
    let moved = (!var.is_empty()).then(|| set(var)).flatten();
    let home = || set(if cfg!(windows) { "USERPROFILE" } else { "HOME" });
    moved.or_else(|| Some(folders.iter().fold(home()?, |d, f| d.join(f))))
}

impl Program {
    fn path(&self) -> Option<PathBuf> {
        let (var, folders, file) = self.file;
        Some(folder(var, folders)?.join(file))
    }

    fn handler(&self, command: &[&str], seconds: u64) -> Json {
        let mut all = vec![("type".to_string(), Json::from("command"))];
        // On Windows, each one uses another shell, with other rules.
        if cfg!(windows) && self.ai == "claude" {
            all.push(("command".into(), command[0].into()));
            all.push(("args".into(), Json::Arr(command[1..].iter().map(|a| (*a).into()).collect())));
        } else {
            let line: Vec<String> = command.iter().map(|a| quoted(a)).collect();
            all.push(("command".into(), line.join(" ").into()));
        }
        all.push(("timeout".into(), (seconds * self.second).into()));
        Json::Obj(all)
    }

    /// The same settings, with our moments put in or taken out.
    fn change(&self, old: Json, command: Option<&[&str]>) -> Result<Json, String> {
        let bad = || "it has an unexpected format".to_string();
        let Json::Obj(mut all) = old else { return Err(bad()) };
        if self.ai == "agy" {
            all.retain(|(k, _)| k != NAME);
            if let Some(c) = command {
                let moments = self.moments.iter().map(|(moment, tools)| {
                    let h = self.handler(c, 5);
                    let h = if tools.is_empty() {
                        h
                    } else {
                        object([("matcher", (*tools).into()), ("hooks", Json::Arr(vec![h]))])
                    };
                    (moment.to_string(), Json::Arr(vec![h]))
                });
                all.push((NAME.into(), Json::Obj(moments.collect())));
            }
            return Ok(Json::Obj(all));
        }
        let at = all.iter().position(|(k, _)| k == "hooks");
        let mut hooks = match at.map(|i| all[i].1.clone()) {
            None => Vec::new(),
            Some(Json::Obj(h)) => h,
            Some(_) => return Err(bad()),
        };
        for (_, groups) in &mut hooks {
            let Json::Arr(groups) = groups else { return Err(bad()) };
            groups.retain_mut(|g| {
                let Json::Obj(fields) = g else { return true };
                let Some((_, Json::Arr(list))) = fields.iter_mut().find(|(k, _)| k == "hooks") else { return true };
                let before = list.len();
                list.retain(|h| !is_ours(h));
                before == list.len() || !list.is_empty()
            });
        }
        if let Some(c) = command {
            for (moment, which) in self.moments {
                let mut group = Vec::new();
                if !which.is_empty() {
                    group.push(("matcher".to_string(), Json::from(*which)));
                }
                // The end is short in some programs, whatever we ask for.
                let seconds = if *moment == "SessionEnd" { 3 } else { 5 };
                group.push(("hooks".into(), Json::Arr(vec![self.handler(c, seconds)])));
                let group = Json::Obj(group);
                match hooks.iter_mut().find(|(k, _)| k == moment) {
                    Some((_, Json::Arr(list))) => list.push(group),
                    _ => hooks.push((moment.to_string(), Json::Arr(vec![group]))),
                }
            }
        }
        hooks.retain(|(k, v)| v.arr().is_none_or(|a| !a.is_empty()) || !self.moments.iter().any(|(m, _)| m == k));
        match (at, hooks.is_empty()) {
            (Some(i), true) => drop(all.remove(i)),
            (Some(i), false) => all[i].1 = Json::Obj(hooks),
            (None, true) => {}
            (None, false) => all.push(("hooks".into(), Json::Obj(hooks))),
        }
        Ok(Json::Obj(all))
    }
}

fn is_ours(h: &Json) -> bool {
    let command = h.get("command").and_then(Json::str).unwrap_or("");
    let first = h.get("args").and_then(Json::arr).and_then(|a| a.first()?.str());
    command.contains(NAME) && (command.contains(" hook --client ") || first == Some("hook"))
}

fn quoted(s: &str) -> String {
    if s.chars().all(|c| c.is_alphanumeric() || "/._-+:@%,".contains(c) || (cfg!(windows) && c == '\\')) {
        s.into()
    } else if cfg!(windows) {
        format!("\"{s}\"")
    } else {
        format!("'{}'", s.replace('\'', r"'\''"))
    }
}

/// Whether this AI tells us about its sessions, and so receives the profile.
pub fn has(ai: &str) -> bool {
    let program = PROGRAMS.iter().find(|p| p.ai == ai);
    let text = program.and_then(|p| std::fs::read_to_string(p.path()?).ok());
    text.and_then(|t| Json::parse(&t).ok()).is_some_and(|j| program.unwrap().change(j.clone(), None) != Ok(j))
}

/// Puts our moments in the settings of this AI, or takes them out. Nothing
/// means that it has no such thing, or that there was nothing to do.
pub fn set(ai: &str, command: Option<&[&str]>) -> Result<Option<PathBuf>, String> {
    let Some(p) = PROGRAMS.iter().find(|p| p.ai == ai) else { return Ok(None) };
    let path = p.path().ok_or("cannot find your home folder")?;
    let fail = |e: String| format!("{}: {e}", path.display());
    let text = match std::fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(fail(e.to_string())),
    };
    let old = if text.trim().is_empty() { Json::Obj(Vec::new()) } else { Json::parse(&text).map_err(fail)? };
    let new = p.change(old.clone(), command).map_err(fail)?;
    if new == old {
        return Ok(command.map(|_| path));
    }
    replace(&path, &(new.pretty() + "\n")).map_err(|e| fail(e.to_string()))?;
    Ok(Some(path))
}

/// All or nothing, with the same permissions, and through a link if the file
/// is one.
fn replace(path: &Path, text: &str) -> std::io::Result<()> {
    let path = std::fs::canonicalize(path).unwrap_or(path.into());
    let dir = path.parent().expect("a file is in a folder");
    std::fs::create_dir_all(dir)?;
    let new = dir.join(format!(".{NAME}-{}.tmp", std::process::id()));
    let write = || {
        std::fs::write(&new, text)?;
        if let Ok(m) = std::fs::metadata(&path) {
            std::fs::set_permissions(&new, m.permissions())?;
        }
        std::fs::File::options().write(true).open(&new)?.sync_all()?;
        std::fs::rename(&new, &path)
    };
    write().inspect_err(|_| drop(std::fs::remove_file(&new)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const US: [&str; 4] = ["/usr/bin/paios", "hook", "--client", "x"];

    #[test]
    fn leaves_the_rest_alone() {
        let theirs =
            r#"{"model":"m","hooks":{"Stop":[{"hooks":[{"type":"command","command":"beep"}]}],"Other":[]},"z":1}"#;
        for p in &PROGRAMS[..3] {
            let old = Json::parse(theirs).unwrap();
            let with = p.change(old.clone(), Some(&US)).unwrap();
            assert!(with.to_string().contains("beep") && with.to_string().contains("SessionStart"), "{with}");
            assert_eq!(p.change(with.clone(), Some(&US)).unwrap(), with, "twice is the same as once");
            assert_eq!(p.change(with, None).unwrap(), old);
            let empty = Json::Obj(vec![]);
            assert_eq!(p.change(p.change(empty.clone(), Some(&US)).unwrap(), None).unwrap(), empty);
            assert!(p.change(Json::parse(r#"{"hooks":[]}"#).unwrap(), Some(&US)).is_err());
        }
        let old = Json::parse(r#"{"mine":{"Stop":[{"command":"beep"}]}}"#).unwrap();
        let with = PROGRAMS[3].change(old.clone(), Some(&US)).unwrap();
        assert!(with.get(NAME).unwrap().get("Stop").is_some());
        assert_eq!(PROGRAMS[3].change(with, None).unwrap(), old);
    }

    #[test]
    #[cfg(unix)]
    fn quotes() {
        assert_eq!(quoted("/a/b-c"), "/a/b-c");
        assert_eq!(quoted("/a b/$(x)'"), r"'/a b/$(x)'\'''");
    }
}
