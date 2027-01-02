//! Adds the memory to the AIs installed on this computer, using the command
//! each of them offers for that.

use crate::Place;
use crate::args::Args;
use crate::clients::{Clients, describe, valid_name, widens};
use crate::{Fail, LOCKED_HINT, hooks};
use paios_core::Access;
use paios_core::json::{Json, object};
use std::io::IsTerminal;
use std::process::{Command, Stdio};

const NAME: &str = "paios";

/// The AIs that have a command to add a server: the program, the rest of the
/// command to add and to remove. What runs the bridge comes after the first.
const KNOWN: [(&str, &[&str], &[&str]); 4] = [
    ("claude", &["mcp", "add", "--scope", "user", NAME, "--"], &["mcp", "remove", "--scope", "user", NAME]),
    ("codex", &["mcp", "add", NAME, "--"], &["mcp", "remove", NAME]),
    // Google's Antigravity, for most Gemini accounts.
    ("agy", &["mcp", "add", NAME, "--"], &["mcp", "remove", NAME]),
    // Gemini CLI, now only for companies.
    ("gemini", &["mcp", "add", "--scope", "user", NAME], &["mcp", "remove", "--scope", "user", NAME]),
];

fn known(ai: &str) -> Option<&'static (&'static str, &'static [&'static str], &'static [&'static str])> {
    KNOWN.iter().find(|k| k.0 == ai)
}

/// On Windows, programs installed by npm are `.cmd` files.
fn program(ai: &str, arguments: &[&str]) -> Option<(bool, String)> {
    let names = if cfg!(windows) { vec![ai.to_string(), format!("{ai}.cmd")] } else { vec![ai.to_string()] };
    names.iter().find_map(|n| {
        let o = Command::new(n).args(arguments).stdin(Stdio::null()).output().ok()?;
        Some((o.status.success(), String::from_utf8_lossy(&o.stderr).trim().to_string()))
    })
}

pub fn connect(mut a: Args, place: &Place) -> Result<String, Fail> {
    let (read_only, spaces, sessions) = (a.flag("read-only"), a.all("space"), !a.flag("no-sessions"));
    let mut names = std::mem::take(&mut a.rest);
    a.end()?;
    let dir = place.private()?;
    let found: Vec<&str> = KNOWN.iter().map(|k| k.0).filter(|ai| program(ai, &["--version"]).is_some()).collect();
    if names.is_empty() {
        names = found.iter().map(|s| s.to_string()).collect();
        if names.is_empty() {
            return Err(Fail::Other("No known AI found here. Name yours: paios connect NAME".into()));
        }
    }
    let mut clients = Clients::load(&dir)?;
    let mut out = Vec::new();
    for name in names {
        if !valid_name(&name) {
            return Err(Fail::Usage(format!("bad name {name}, use lowercase letters, digits and -")));
        }
        let old = clients.get(&name).cloned();
        let chosen = read_only || !spaces.is_empty();
        let base = Access { name: name.clone(), write: true, private: false, spaces: None };
        let access = match &old {
            // Connecting again must not change what was decided before.
            Some(old) if !chosen => old.clone(),
            _ => Access { write: !read_only, spaces: (!spaces.is_empty()).then(|| spaces.clone()), ..base.clone() },
        };
        // An AI can run this command. Giving more power takes a person.
        if widens(old.as_ref().unwrap_or(&base), &access) && !std::io::stdin().is_terminal() {
            return Err(Fail::Other(format!("Giving {name} more access must be done by you, in a terminal.")));
        }
        clients.set(access.clone())?;
        out.push(describe(&access));
        out.push(configure(&name, place, found.contains(&name.as_str()), sessions)?);
    }
    match place.client() {
        // Gives it the skills it should have.
        Ok(mut c) => drop(c.ask("skills", vec![])),
        Err(_) => out.push(LOCKED_HINT.into()),
    }
    Ok(out.join("\n"))
}

fn configure(name: &str, place: &Place, installed: bool, sessions: bool) -> Result<String, Fail> {
    let text = |p: &std::path::Path| {
        p.to_str().map(String::from).ok_or_else(|| Fail::Other(format!("{} is not valid UTF-8", p.display())))
    };
    let me = text(&std::env::current_exe().map_err(|e| e.to_string())?)?;
    let (root, state) = (text(&place.root)?, text(&place.state)?);
    let bridge = ["mcp", "--client", name, "--vault", &root, "--state", &state];
    if installed {
        // Replaces an earlier connection, if there is one.
        let (_, add, remove) = known(name).expect("only known ones are looked for");
        let mut add = add.to_vec();
        add.push(&me);
        add.extend(bridge);
        program(name, remove);
        return match program(name, &add) {
            Some((true, _)) => {
                let hook = [&me, "hook", "--client", name, "--vault", &root, "--state", &state];
                let extra = match hooks::set(name, sessions.then_some(&hook)) {
                    Ok(_) if !sessions => "",
                    // Codex asks for it, and only the person can answer.
                    Ok(_) if name == "codex" => {
                        "\n  to record its sessions too, type /hooks in it and trust the ones of paios"
                    }
                    Ok(_) => "\n  its sessions will be recorded",
                    Err(e) => &format!("\n  but its sessions will not be recorded. {e}"),
                };
                Ok(format!("  connected, open a new {name} session to use it{extra}"))
            }
            Some((false, e)) => Err(Fail::Other(format!("{name} refused the connection: {e}"))),
            None => Err(Fail::Other(format!("{name} could not be started"))),
        };
    }
    if name == "deepseek" {
        // Its settings are a file that the person may have changed, so it is
        // not for us to rewrite. JSON is valid YAML.
        let config = object([
            ("serverName", NAME.into()),
            ("transport", "stdio".into()),
            ("command", me.into()),
            ("args", Json::Arr(bridge.iter().map(|a| (*a).into()).collect())),
        ]);
        let row =
            object([("id", "memory-paios".into()), ("name", "@deepseek-ai/dsh-mcp-client".into()), ("config", config)]);
        return Ok(format!(
            "  for DeepSeek Harness, add this line to cordis.patch.yml in its folder:\n- insert: [{row}]\n  \
             for DeepSeek inside Claude Code or Codex, connect that program instead"
        ));
    }
    let server = object([("command", me.into()), ("args", Json::Arr(bridge.iter().map(|a| (*a).into()).collect()))]);
    Ok(format!("  add this to its MCP settings:\n  {}", object([("mcpServers", object([(NAME, server)]))])))
}

pub fn disconnect(mut a: Args, place: &Place) -> Result<String, Fail> {
    let name = a.text()?;
    a.end()?;
    remove(&name, place)
}

pub fn remove(name: &str, place: &Place) -> Result<String, Fail> {
    let was = Clients::load(&place.private()?)?.remove(name)?;
    hooks::set(name, None)?;
    let left = crate::skills::desk::withdraw(&place.private()?, name)?;
    let removed = known(name).and_then(|(ai, _, remove)| program(ai, remove));
    match (was, removed) {
        (false, r) if !matches!(r, Some((true, _))) => Err(Fail::Other(format!("{name} was not connected"))),
        _ if left.is_empty() => Ok(format!("{name} disconnected")),
        _ => Ok(format!("{name} disconnected. These skills were changed there, and stay: {}", left.join(", "))),
    }
}

pub fn list(a: Args, place: &Place) -> Result<String, Fail> {
    a.end()?;
    let all = Clients::load(&place.private()?)?;
    if all.list.is_empty() {
        return Ok("no AI connected, see: paios connect".into());
    }
    Ok(all.list.iter().map(describe).collect::<Vec<_>>().join("\n"))
}
