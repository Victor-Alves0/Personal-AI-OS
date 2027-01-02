//! What an AI program tells about a session as it goes, and where the last
//! one stopped, told to the next.
//!
//! Each program calls this at a few moments and waits for it. So it is quick,
//! never fails in front of the person, and costs the AI nothing except for
//! the profile and a few lines about the session before.

use crate::{Fail, Place};
use paios_core::json::{Json, object};
use std::io::Read;
use std::path::{Path, PathBuf};

/// A moment of a session, the same for every program.
#[derive(Debug, PartialEq)]
pub struct Moment {
    pub kind: &'static str,
    pub session: String,
    pub folder: PathBuf,
    pub prompt: String,
    pub answer: String,
    pub files: Vec<String>,
}

const MAX: u64 = 8 << 20;

const LOCKED: &str = "Personal AI OS is locked, so this session is not being recorded. Open it with: paios unlock";

pub fn run(place: &Place, client: &str) {
    let mut input = String::new();
    let read = std::io::stdin().lock().take(MAX).read_to_string(&mut input);
    let event = read.ok().and_then(|_| Json::parse(&input).ok());
    let out = event.as_ref().and_then(|e| Some((e, moment(e)?))).and_then(|(e, m)| {
        let answer = tell(place, client, &m);
        // Halfway, being locked is not news.
        (m.kind == "start" || m.kind == "again" && answer.is_some()).then(|| reply(e, answer)).flatten()
    });
    match out {
        Some(j) => println!("{j}"),
        // Antigravity wants an object every time.
        None if event.is_some_and(|e| e.get("conversationId").is_some()) => println!("{{}}"),
        None => {}
    }
}

/// Nothing means locked. An AI that is not connected gets an empty answer.
fn tell(place: &Place, client: &str, m: &Moment) -> Option<String> {
    let mut c = match place.client() {
        Ok(c) => c,
        Err(Fail::Locked) => return None,
        Err(_) => return Some(String::new()),
    };
    let text = |s: &str| Json::from(s);
    let ask = [
        ("op", text("session")),
        ("kind", text(m.kind)),
        ("session", text(&m.session)),
        ("project", project(&m.folder).into()),
        ("prompt", text(&m.prompt)),
        ("answer", text(&m.answer)),
        ("files", Json::Arr(m.files.iter().map(|f| text(f)).collect())),
    ];
    let known = c.ask("client", vec![("name".into(), client.into())]).is_ok();
    Some(if known { c.exchange(&object(ask)).and_then(Result::ok).unwrap_or_default() } else { String::new() })
}

/// What goes back at the start: to the AI, or to the person if locked.
fn reply(event: &Json, answer: Option<String>) -> Option<Json> {
    let antigravity = event.get("conversationId").is_some();
    match answer {
        Some(s) if s.is_empty() => None,
        Some(s) if antigravity => {
            let step = object([("systemMessage", object([("systemMessage", s.into())]))]);
            Some(object([("injectSteps", Json::Arr(vec![step]))]))
        }
        Some(s) => {
            let inner = object([("hookEventName", "SessionStart".into()), ("additionalContext", s.into())]);
            Some(object([("hookSpecificOutput", inner)]))
        }
        None if antigravity => None,
        None => Some(object([("systemMessage", LOCKED.into())])),
    }
}

/// Claude Code, Codex and Gemini CLI share most names. Antigravity has its own.
pub fn moment(e: &Json) -> Option<Moment> {
    let get = |k: &str| e.get(k).and_then(Json::str).unwrap_or("");
    let either = |a: &str, b: &str| if get(a).is_empty() { get(b).to_string() } else { get(a).to_string() };
    let name = either("hook_event_name", "hookEventName");
    let root = e.get("rootConversationId").and_then(Json::str).filter(|s| !s.is_empty());
    let session = root.map_or_else(|| either("session_id", "conversationId"), String::from);
    let workspace = e.get("workspacePaths").and_then(|w| w.arr()?.first()?.str());
    let folder = PathBuf::from(workspace.unwrap_or(get("cwd")));
    if session.is_empty() || folder.as_os_str().is_empty() {
        return None;
    }
    let mut m = Moment { kind: "", session, folder, prompt: String::new(), answer: String::new(), files: Vec::new() };
    m.kind = match name.as_str() {
        // Going on, the AI still has what it was told. After making room, it
        // knows what happened, but the profile may be gone.
        "SessionStart" if matches!(get("source"), "" | "startup" | "clear") => "start",
        "SessionStart" if get("source") == "compact" => "again",
        "UserPromptSubmit" | "BeforeAgent" => {
            m.prompt = get("prompt").into();
            "prompt"
        }
        "PostToolUse" | "AfterTool" => {
            m.files = edited(e, &m.folder);
            if m.files.is_empty() {
                return None;
            }
            "edit"
        }
        "Stop" | "AfterAgent" => {
            m.prompt = get("lastUserInput").into();
            m.answer = either("last_assistant_message", "prompt_response");
            "stop"
        }
        "SessionEnd" => "end",
        _ => return None,
    };
    // Sent by the program itself, not by the person.
    let machine = ["<task-notification", "<cross-session", "<teammate-message", "<system-reminder"];
    if m.kind == "prompt" && machine.iter().any(|t| m.prompt.trim_start().starts_with(t)) {
        return None;
    }
    Some(m)
}

/// The files of the project that a tool has just changed.
fn edited(e: &Json, folder: &Path) -> Vec<String> {
    let input = e.get("tool_input").or_else(|| e.get("toolCall")?.get("args"));
    let Some(input) = input else { return Vec::new() };
    let paths = ["file_path", "notebook_path", "path", "Path"];
    let mut found: Vec<&str> = paths.iter().find_map(|k| input.get(k)?.str()).into_iter().collect();
    if let Some(patch) = input.get("command").and_then(Json::str) {
        let marks = ["*** Update File: ", "*** Add File: ", "*** Delete File: "];
        found.extend(patch.lines().filter_map(|l| marks.iter().find_map(|m| l.strip_prefix(m))));
    }
    let root = root(folder);
    let inside = |p: &str| {
        let p = Path::new(p);
        let p = if p.is_absolute() { p.strip_prefix(&root).ok()? } else { p };
        Some(p.to_str()?.replace('\\', "/"))
    };
    found.into_iter().filter_map(inside).collect()
}

/// The folder that holds the whole project, or the folder itself.
fn root(folder: &Path) -> PathBuf {
    folder.ancestors().find(|f| f.join(".git").exists()).unwrap_or(folder).into()
}

/// The same project in another folder, or on another computer, has the same
/// address. Without one, the folder is the project.
pub fn project(folder: &Path) -> String {
    let root = root(folder);
    remote(&root).unwrap_or_else(|| root.to_string_lossy().into_owned())
}

fn remote(root: &Path) -> Option<String> {
    let read = |p: PathBuf| std::fs::read_to_string(p).ok();
    let mut git = root.join(".git");
    // In a worktree, a file tells where the rest is.
    if let Some(place) = read(git.clone()).and_then(|t| Some(root.join(t.strip_prefix("gitdir:")?.trim()))) {
        git = read(place.join("commondir")).map_or(place.clone(), |c| place.join(c.trim()));
    }
    let config = read(git.join("config"))?;
    let mut lines = config.lines().map(str::trim).skip_while(|l| *l != r#"[remote "origin"]"#).skip(1);
    let url =
        lines.by_ref().take_while(|l| !l.starts_with('[')).find_map(|l| l.strip_prefix("url")?.split_once('='))?;
    address(url.1.trim())
}

/// `github.com/owner/name`, without the scheme, the user or a password.
fn address(url: &str) -> Option<String> {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    let (host, path) = match url.contains("://") {
        true => rest.split_once('/')?,
        // git@host:owner/name
        false => rest.split_once(':')?,
    };
    let host = host.rsplit_once('@').map_or(host, |(_, h)| h);
    let path = path.trim_matches('/').trim_end_matches(".git");
    // `C:\folder` is not a host.
    (host.len() > 1 && !path.is_empty()).then(|| format!("{}/{path}", host.to_lowercase()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_program() {
        let of = |s: &str| moment(&Json::parse(s).unwrap());
        let m = of(r#"{"session_id":"a","cwd":"/p","hook_event_name":"UserPromptSubmit","prompt":"fix it"}"#).unwrap();
        assert_eq!((m.kind, m.prompt.as_str()), ("prompt", "fix it"));
        let m = of(r#"{"session_id":"a","cwd":"/p","hook_event_name":"Stop","last_assistant_message":"ok"}"#).unwrap();
        assert_eq!((m.kind, m.answer.as_str()), ("stop", "ok"));
        let m = of(r#"{"session_id":"a","cwd":"/p","hook_event_name":"AfterAgent","prompt_response":"ok"}"#).unwrap();
        assert_eq!((m.kind, m.answer.as_str()), ("stop", "ok"));
        let m = of(
            r#"{"conversationId":"b","rootConversationId":"a","workspacePaths":["/p"],"cwd":"/x","hookEventName":"Stop","lastUserInput":"go"}"#,
        )
        .unwrap();
        assert_eq!((m.session.as_str(), m.folder.to_str(), m.prompt.as_str()), ("a", Some("/p"), "go"));
        let patch = r#"{"session_id":"a","cwd":"/p","hook_event_name":"PostToolUse","tool_name":"apply_patch","tool_input":{"command":"*** Begin Patch\n*** Add File: a.rs\n+x\n*** Update File: b/c.rs\n"}}"#;
        assert_eq!(of(patch).unwrap().files, ["a.rs", "b/c.rs"]);
        let m = of(r#"{"session_id":"a","cwd":"/p","hook_event_name":"SessionStart","source":"compact"}"#).unwrap();
        assert_eq!(m.kind, "again");
        for nothing in [
            r#"{"session_id":"a","cwd":"/p","hook_event_name":"SessionStart","source":"resume"}"#,
            r#"{"session_id":"a","cwd":"/p","hook_event_name":"PreCompact"}"#,
            r#"{"session_id":"a","cwd":"/p","hook_event_name":"UserPromptSubmit","prompt":"<task-notification>x"}"#,
            r#"{"cwd":"/p","hook_event_name":"Stop"}"#,
            "[]",
        ] {
            assert_eq!(of(nothing), None, "{nothing}");
        }
    }

    #[test]
    fn addresses() {
        for url in [
            "https://github.com/a/b.git",
            "https://user:secret@GitHub.com/a/b",
            "git@github.com:a/b.git",
            "ssh://git@github.com/a/b.git",
        ] {
            assert_eq!(address(url).as_deref(), Some("github.com/a/b"), "{url}");
        }
        assert_eq!(address(r"C:\repos\b"), None);
        assert_eq!(address("/srv/b.git"), None);
    }
}
