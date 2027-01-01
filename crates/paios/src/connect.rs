//! Adds the memory to the AIs installed on this computer, using the command
//! each of them offers for that.

use crate::Place;
use crate::args::Args;
use crate::clients::{Clients, describe, valid_name, widens};
use crate::{Fail, LOCKED_HINT};
use paios_core::Access;
use paios_core::json::{Json, object};
use std::io::IsTerminal;
use std::process::{Command, Stdio};

const NAME: &str = "paios";
/// The AIs we know how to configure.
const KNOWN: [&str; 2] = ["claude", "codex"];

/// On Windows, programs installed by npm are `.cmd` files.
fn program(ai: &str, arguments: &[&str]) -> Option<(bool, String)> {
    let names = if cfg!(windows) { vec![ai.to_string(), format!("{ai}.cmd")] } else { vec![ai.to_string()] };
    names.iter().find_map(|n| {
        let o = Command::new(n).args(arguments).stdin(Stdio::null()).output().ok()?;
        Some((o.status.success(), String::from_utf8_lossy(&o.stderr).trim().to_string()))
    })
}

pub fn connect(mut a: Args, place: &Place) -> Result<String, Fail> {
    let (read_only, private, spaces) = (a.flag("read-only"), a.flag("private"), a.all("space"));
    let mut names = std::mem::take(&mut a.rest);
    a.end()?;
    let dir = place.private()?;
    let found: Vec<&str> = KNOWN.into_iter().filter(|ai| program(ai, &["--version"]).is_some()).collect();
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
        let chosen = read_only || private || !spaces.is_empty();
        let base = Access { name: name.clone(), write: true, private: false, spaces: None };
        let access = match &old {
            // Connecting again must not change what was decided before.
            Some(old) if !chosen => old.clone(),
            _ => Access {
                write: !read_only,
                private,
                spaces: (!spaces.is_empty()).then(|| spaces.clone()),
                ..base.clone()
            },
        };
        // An AI can run this command. Giving more power takes a person.
        if widens(old.as_ref().unwrap_or(&base), &access) && !std::io::stdin().is_terminal() {
            return Err(Fail::Other(format!("Giving {name} more access must be done by you, in a terminal.")));
        }
        clients.set(access.clone())?;
        out.push(describe(&access));
        out.push(configure(&name, place, found.contains(&name.as_str()))?);
    }
    if place.client().is_err() {
        out.push(LOCKED_HINT.into());
    }
    Ok(out.join("\n"))
}

fn configure(name: &str, place: &Place, installed: bool) -> Result<String, Fail> {
    let text = |p: &std::path::Path| {
        p.to_str().map(String::from).ok_or_else(|| Fail::Other(format!("{} is not valid UTF-8", p.display())))
    };
    let me = text(&std::env::current_exe().map_err(|e| e.to_string())?)?;
    let (root, state) = (text(&place.root)?, text(&place.state)?);
    let bridge = ["mcp", "--client", name, "--vault", &root, "--state", &state];
    if installed {
        // Replaces an earlier connection, if there is one.
        let (remove, mut add) = match name {
            "claude" => {
                (vec!["mcp", "remove", "--scope", "user", NAME], vec!["mcp", "add", "--scope", "user", NAME, "--"])
            }
            _ => (vec!["mcp", "remove", NAME], vec!["mcp", "add", NAME, "--"]),
        };
        add.push(&me);
        add.extend(bridge);
        program(name, &remove);
        return match program(name, &add) {
            Some((true, _)) => Ok(format!("  connected, open a new {name} session to use it")),
            Some((false, e)) => Err(Fail::Other(format!("{name} refused the connection: {e}"))),
            None => Err(Fail::Other(format!("{name} could not be started"))),
        };
    }
    let server = object([("command", me.into()), ("args", Json::Arr(bridge.iter().map(|a| (*a).into()).collect()))]);
    Ok(format!("  add this to its MCP settings:\n  {}", object([("mcpServers", object([(NAME, server)]))])))
}

pub fn disconnect(mut a: Args, place: &Place) -> Result<String, Fail> {
    let name = a.text()?;
    a.end()?;
    let known = Clients::load(&place.private()?)?.remove(&name)?;
    let removed = match name.as_str() {
        "claude" => program("claude", &["mcp", "remove", "--scope", "user", NAME]),
        "codex" => program("codex", &["mcp", "remove", NAME]),
        _ => None,
    };
    match (known, removed) {
        (false, r) if !matches!(r, Some((true, _))) => Err(Fail::Other(format!("{name} was not connected"))),
        _ => Ok(format!("{name} disconnected")),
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
