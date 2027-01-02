//! A private repository on GitHub for the copies, made and reached through
//! `gh`, which keeps the account. `github:NAME` is the short way to say it.

use crate::remote::{Place, Trouble, run};
use paios_core::json::{Json, object};
use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::channel;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

/// Where the person types the code.
const DEVICE: &str = "https://github.com/login/device";

static SIGNING: Mutex<Option<Child>> = Mutex::new(None);

fn gh(args: &[&str]) -> Command {
    let mut c = Command::new("gh");
    c.args(args).env("GH_PROMPT_DISABLED", "1").env("GH_NO_UPDATE_NOTIFIER", "1").env("NO_COLOR", "1");
    c.env("GH_HOST", "github.com").env_remove("GH_REPO");
    c
}

/// The name of the account, or nothing if nobody signed in.
fn user() -> Result<Option<String>, Trouble> {
    match run(gh(&["api", "user", "--jq", ".login"]))? {
        (0, name, _) => Ok(Some(name)),
        (4, ..) => Ok(None),
        (_, _, e) if e.contains("401") => Ok(None),
        (_, _, e) => Err(Trouble::Away(e)),
    }
}

fn is_name(s: &str) -> bool {
    let plain = |c: char| c.is_ascii_alphanumeric() || "-_.".contains(c);
    (1..=100).contains(&s.len()) && s.chars().all(plain) && !s.starts_with(['-', '.'])
}

/// The full address, if this is `github:NAME`. A repository that does not
/// exist is made, if asked, and always private.
pub fn place(place: Place, create: bool) -> Result<Place, String> {
    let Some(name) = place.0.strip_prefix("github:") else { return Ok(place) };
    if !is_name(name) {
        return Err("use letters, digits, - and _ for the name, like github:memory".into());
    }
    let words = |t: Trouble| match t {
        Trouble::Tell(e) if e.contains("not installed") => format!("{e}, get it in https://cli.github.com"),
        Trouble::Tell(e) | Trouble::Away(e) => e,
    };
    let user = user().map_err(words)?.ok_or("sign in to GitHub first: gh auth login")?;
    let full = format!("{user}/{name}");
    if create {
        // Nothing of what exists is changed here. What is public, or has other
        // things, is refused when it is opened.
        match run(gh(&["api", &format!("repos/{full}"), "--jq", ".name"])).map_err(words)? {
            (0, ..) => {}
            (_, _, e) if e.contains("404") => {
                let about = "--description=Encrypted copy of a Personal AI OS vault";
                let (code, _, e) = run(gh(&["repo", "create", &full, "--private", about])).map_err(words)?;
                if code != 0 {
                    return Err(e);
                }
            }
            (_, _, e) => return Err(e),
        }
    }
    Ok(Place(format!("git:https://github.com/{full}")))
}

/// What is missing for this to work.
pub fn state() -> Result<Json, String> {
    let has = |name: &str| {
        let mut c = Command::new(name);
        c.arg("--version");
        matches!(run(c), Ok((0, ..)))
    };
    let (git, gh) = (has("git"), has("gh"));
    let user = match if gh { user() } else { Ok(None) } {
        Ok(u) => u.map_or(Json::Null, Json::Str),
        Err(Trouble::Away(e) | Trouble::Tell(e)) => return Err(e),
    };
    Ok(object([("git", git.into()), ("gh", gh.into()), ("user", user)]))
}

/// Starts signing in, and gives the code that the person types in the page of
/// GitHub. `gh` waits for that on its own.
pub fn sign_in() -> Result<Json, String> {
    let mut signing = SIGNING.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(mut old) = signing.take() {
        let _ = old.kill();
        let _ = old.wait();
    }
    let mut c = gh(&["auth", "login", "--hostname=github.com", "--git-protocol=https", "--web", "--skip-ssh-key"]);
    // Or it may wait for a program that copies the code, before telling it.
    c.env_remove("DISPLAY").env_remove("WAYLAND_DISPLAY");
    c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped());
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000);
    let mut child = c.spawn().map_err(|e| format!("gh: {e}"))?;
    let said = BufReader::new(child.stderr.take().expect("piped"));
    let (tell, hear) = channel();
    // Reads to the end, for the program never to wait for a reader.
    std::thread::spawn(move || {
        for line in said.lines().map_while(Result::ok) {
            if let Some(code) = code(&line) {
                let _ = tell.send(code.to_string());
            }
        }
    });
    match hear.recv_timeout(Duration::from_secs(20)) {
        Ok(code) => {
            *signing = Some(child);
            Ok(object([("code", code.into()), ("address", DEVICE.into())]))
        }
        Err(_) => {
            let _ = child.kill();
            let _ = child.wait();
            Err("GitHub did not give a code. Try in the terminal: gh auth login".into())
        }
    }
}

/// `1A2B-3C4D`, inside a line.
fn code(line: &str) -> Option<&str> {
    let part = |p: &str| p.len() == 4 && p.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit());
    line.split_whitespace().find(|w| w.split_once('-').is_some_and(|(a, b)| part(a) && part(b)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_codes() {
        assert!(is_name("memory") && is_name("my-memory_2.x"));
        for bad in ["", "-x", ".git", "a/b", "a b", "ação"] {
            assert!(!is_name(bad), "{bad}");
        }
        assert_eq!(code("! First copy your one-time code: 1A2B-3C4D"), Some("1A2B-3C4D"));
        assert_eq!(code("! First copy your one-time code"), None);
        assert!(place(Place("/home/me".into()), true).is_ok_and(|p| p.0 == "/home/me"));
    }
}
