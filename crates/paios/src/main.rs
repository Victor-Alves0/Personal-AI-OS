//! `paios`: one memory for all your AIs.
#![forbid(unsafe_code)]

mod args;
mod clients;
mod connect;
mod github;
mod hook;
mod hooks;
mod mcp;
mod model;
mod profile;
mod record;
mod remote;
mod secrets;
mod service;
mod session;
mod settings;
mod skills;
mod ui;
mod window;

use args::{Args, data_field, duration};
use paios_core::Origin;
use paios_core::json::Json;
use paios_core::time;
use paios_crypto::{PasswordCost, wipe};
use remote::Trouble;
use session::{Client, Limits};
use settings::{Settings, limit};
use std::io::{BufRead, IsTerminal, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const HELP: &str = "\
paios: one memory for all your AIs

  paios init [--memory MIB]              create the vault
  paios unlock [--idle 15m] [--max 8h]   open it with the password
  paios config [idle|max TIME]           when it locks by itself: 30m, 8h, 2d, never
  paios lock                             close it now
  paios status
  paios passwd                           change the password
  paios recover                          new password, with the recovery key
  paios recovery [--off]                 make another recovery key, or have none

  paios ui [--print]                     see and change everything in the browser.
                                         --print only tells the address

  paios connect [AI]...                  give the memory to claude, codex, agy,
                [--read-only] [--space S]...     gemini, deepseek or another.
                [--no-sessions]                  Also records its sessions, so that
                                                 the next AI knows where you stopped
  paios profile                          what every AI is told, in this folder, about
                                         how you work. Add to it with --space profile,
                                         or profile/PROJECT, and stop telling it with:
                                         paios config profile off
  paios allow AI [--for 10m]             let it see private notes for a while
  paios clients                          who is connected
  paios disconnect AI

  paios copy PLACE [--off]               keep an encrypted copy there, and receive
                                         what other devices put in it. PLACE is a
                                         folder, rclone:REMOTE:PATH for a cloud,
                                         github:NAME, which creates the private
                                         repository if there is none, or git:ADDRESS
  paios copy PLACE --every 30m           how often a cloud or a repository is updated
                                         while the vault is open: 10m or more, or
                                         never, for only when it opens and closes
  paios copies                           where they are and how they are
  paios sync                             update them now
  paios versions                         the days kept in the copies. search, read,
                                         query and restore take one with --at DATE
  paios config versions 7/4/12           how many days, weeks and months, or off
  paios config sessions 90d              how long sessions are kept, never to erase
                                         them, or off to stop recording
  paios config aging less|hide|off       in the search, old notes weigh a little less,
                                         are left out, or are like the others
  paios config old 30d                   after how long a note is old
  paios config erase 365d|off            erases a note that nobody used for this long,
                                         in all your computers. Never the pinned, the
                                         locked, the profile or those with figures
  paios old                              those to be erased in the next 30 days
  paios pin ID           [--off]         this note never gets old
  paios protect ID       [--off]         nobody edits or forgets it, not even an AI.
                                         --off asks for the password
  paios config window 2m                 how long the window that asks for the
                                         password waits when an AI needs the
                                         memory, or off to never show it
  paios config meaning on|off            the search also finds by meaning, across
                                         languages. on downloads a public model of
                                         76 MB, and nothing of yours is sent
  paios restore PLACE    [--at DATE]     bring the vault from a copy
  paios trust                            accept the vault that is in the folder
                                         now, after the warning that it is not yours

  paios remember TEXT|-  [--space S] [--tag T]... [--data K=V]...
                         [--until DATE] [--private] [--replaces ID] [--from ID]...
                         [--origin person|observed|inferred|web|imported]
  paios search TEXT      [--space S] [--tag T]... [--since DATE] [--before DATE]
                         [--limit 5] [--excerpt 160] [--origin O|outside]
  paios read ID...       [--from BYTE] [--max 8000]
  paios query            [--space S] [--tag T]... [--since DATE] [--before DATE]
                         [--where K=V]... [--count] [--sum K]
                         [--by K|tag|space|month|year] [--limit 20]
                         [--origin O|outside]
  paios similar          [--space S] [--tag T]... [--limit 20]  notes that say
                                         almost the same, in groups
  paios join ID ID...    [--text TEXT|-] the first one stays, the others leave the
                                         search. read and revert still reach them
  paios forget ID        [--everywhere]  also from the earlier versions of the copies
  paios history ID       [N]             the versions of a note, or one of them
  paios revert ID        N | --at DATE   take a note back to one of them, even if
                                         it was forgotten since

  paios skills [WORDS]                   the skills of your AIs, kept once
  paios skill add FOLDER|ADDRESS [NAME]... [--to AI]... [--print]
                                         shows what it has, and gives it to every
                                         connected AI, or only to some. --print
                                         shows all its text and adds nothing
  paios skill bring [NAME]... [--all]    those already in your AIs
  paios skill on|off NAME [AI]...        who uses it
  paios skill show NAME [FILE]
  paios skill remove NAME
  paios skill accept|reject NAME         what an AI proposed
  paios skill pull|push NAME AI          when it was changed in the folder of an
                                         AI: keep that, or go back to the vault's
  paios skill history NAME               its versions
  paios skill revert NAME N

  paios secrets                          passwords and keys that the AIs use without
                                         reading, where each goes and who uses it
  paios secret add NAME --to SITE... [--header NAME | --query NAME | --user NAME]
                   [--env VARIABLE] [--about TEXT] [--ai AI]... [--free]
                                         goes only to those sites, in the header
                                         Authorization if you say nothing. Each use
                                         asks you first, unless --free
  paios secret edit NAME [--value] [the same options]
  paios secret use NAME AI|terminal off|ask|free
  paios secret allow NAME AI [--for 1h]  without asking, for a while
  paios secret show|remove NAME
  paios secret log                       what they were used for
  paios run NAME[,NAME] -- COMMAND       a command that receives them in --env. It can
                                         read them, so it needs: secret use NAME terminal

  paios import FILE|-    one JSON note per line: {\"text\":\"...\"}
  paios export           the same format, NOT encrypted, to the output

Private notes are left out of search, read, query, forget and export, unless
--private is given, which asks for the password.
A space may be inside another, like work/garden: asking for work brings both.
Dates are YYYY-MM-DD, in UTC. The vault folder can be set with --vault or PAIOS_VAULT.";

/// The vault is closed. Programs can tell it apart from other errors.
const LOCKED: u8 = 3;

const LOCKED_HINT: &str = "The vault is locked. Open it with: paios unlock";

const NO_COPIES: &str = "no copies yet, see: paios copy";

enum Fail {
    Usage(String),
    Locked,
    Other(String),
}

impl From<String> for Fail {
    fn from(s: String) -> Fail {
        Fail::Other(s)
    }
}

fn main() -> ExitCode {
    let all: Vec<String> = match std::env::args_os().skip(1).map(|a| a.into_string()).collect() {
        Ok(a) => a,
        Err(_) => {
            eprintln!("arguments must be UTF-8");
            return ExitCode::from(2);
        }
    };
    if let [cmd, root, state, idle, total] = &all[..]
        && cmd == "serve-vault"
    {
        let seconds = |s: &str| std::time::Duration::from_secs(s.parse().unwrap_or(0));
        let limits = Limits { idle: seconds(idle), total: seconds(total) };
        session::run(Path::new(root), Path::new(state), limits)
    }
    if let [cmd, root, state] = &all[..]
        && cmd == "serve-ui"
    {
        ui::run(Place { root: root.into(), state: state.into() })
    }
    if let [cmd, dir, client] = &all[..]
        && cmd == "serve-question"
    {
        window::question(Path::new(dir), client)
    }
    if let [cmd, root, state, client] = &all[..]
        && cmd == "serve-window"
    {
        window::run(Place { root: root.into(), state: state.into() }, client)
    }
    match run(all) {
        Ok(text) => {
            // A closed pipe, as in `paios export | head`, is not an error.
            let _ = writeln!(std::io::stdout(), "{text}");
            ExitCode::SUCCESS
        }
        Err(Fail::Usage(m)) => {
            eprintln!("{m}\nSee: paios help");
            ExitCode::from(2)
        }
        Err(Fail::Locked) => {
            eprintln!("{LOCKED_HINT}");
            ExitCode::from(LOCKED)
        }
        Err(Fail::Other(m)) => {
            eprintln!("{m}");
            ExitCode::FAILURE
        }
    }
}

struct Place {
    root: PathBuf,
    state: PathBuf,
}

impl Place {
    /// The vault's folder on this machine.
    fn private(&self) -> Result<PathBuf, Fail> {
        self.exists()?;
        Ok(self.state.join(paios_vault::id(&self.root).map_err(|e| e.to_string())?))
    }

    fn exists(&self) -> Result<(), Fail> {
        if !self.root.join("vault.json").exists() {
            return Err(Fail::Other(format!(
                "There is no vault in {}. Create one with: paios init",
                self.root.display()
            )));
        }
        Ok(())
    }

    /// Refuses a vault put in the place of the person's own, before asking
    /// for the password.
    fn mine(&self) -> Result<(), Fail> {
        self.exists()?;
        match paios_vault::check_owner(&self.root, &self.state) {
            Err(e @ paios_vault::Error::NotYours(_)) => {
                Err(Fail::Other(format!("WARNING: {e}.\nIf you put it there yourself: paios trust")))
            }
            // Anything else may still be repaired while opening.
            _ => Ok(()),
        }
    }

    fn client(&self) -> Result<Client, Fail> {
        self.exists()?;
        Client::connect(&self.root, &self.state)?.ok_or(Fail::Locked)
    }
}

fn run(all: Vec<String>) -> Result<String, Fail> {
    let mut a = Args::parse(all).map_err(Fail::Usage)?;
    let io = |e: std::io::Error| Fail::Other(e.to_string());
    let chosen = a.one("vault").or_else(|| std::env::var("PAIOS_VAULT").ok().filter(|v| !v.is_empty()));
    let root = match chosen {
        Some(v) => std::path::absolute(v).map_err(io)?,
        None => paios_platform::vault_dir().map_err(io)?,
    };
    let place = Place { root, state: paios_platform::state_dir().map_err(io)? };
    match a.command.clone().as_str() {
        "help" | "" => Ok(HELP.into()),
        "version" => Ok(format!("paios {}", env!("CARGO_PKG_VERSION"))),
        "init" => init(&mut a, &place),
        "unlock" => unlock(&mut a, &place),
        "ui" => {
            let print = a.flag("print");
            a.end()?;
            let address = ui::start(&place)?;
            if !print && paios_platform::browse(&address).is_ok() {
                return Ok("open in the browser".into());
            }
            Ok(format!("Open this address within a minute. It works once:\n{address}"))
        }
        "passwd" => passwd(a, &place),
        "recover" => recover(a, &place),
        "recovery" => recovery(a, &place),
        "lock" => {
            a.end()?;
            match place.client() {
                Ok(mut c) => Ok(c.ask("lock", vec![])?),
                Err(Fail::Locked) => Ok("locked".into()),
                Err(e) => Err(e),
            }
        }
        "status" => {
            a.end()?;
            match place.client() {
                Ok(mut c) => {
                    let code = paios_vault::code(&place.root).map_or(String::new(), |c| format!("\nvault code {c}"));
                    Ok(c.ask("status", vec![])? + &code)
                }
                Err(Fail::Locked) => Ok("locked".into()),
                Err(e) => Err(e),
            }
        }
        "connect" => connect::connect(a, &place),
        "profile" => {
            a.end()?;
            if !Settings::load(&place.private()?)?.profile()? {
                return Ok("off, no AI is told. Turn it on with: paios config profile on".into());
            }
            let project = hook::project(&std::env::current_dir().map_err(io)?);
            let told = place.client()?.ask("profile", vec![("project".into(), project.into())])?;
            Ok(if told.is_empty() { "empty. Add with: paios remember TEXT --space profile".into() } else { told })
        }
        "allow" => {
            let time = duration(&a.one("for").unwrap_or_else(|| "10m".into())).map_err(Fail::Usage)?;
            let name = a.text()?;
            a.end()?;
            let mut client = place.client()?;
            let f = vec![("name".into(), name.into()), ("seconds".into(), time.as_secs().into()), password()?];
            Ok(client.ask("allow", f)?)
        }
        "copy" => copy(a, &place),
        "copies" => {
            a.end()?;
            let folders = Settings::load(&place.private()?)?.copies;
            if folders.is_empty() {
                return Ok(NO_COPIES.into());
            }
            match place.client() {
                Ok(mut c) => Ok(c.ask("copies", vec![])?),
                _ => Ok(folders.iter().map(|f| f.0.clone()).collect::<Vec<_>>().join("\n")),
            }
        }
        "sync" => {
            a.end()?;
            let report = place.client()?.ask("sync", vec![])?;
            Ok(if report.is_empty() { NO_COPIES.into() } else { report })
        }
        "restore" => restore(a, &place),
        "versions" => {
            a.end()?;
            let folders = Settings::load(&place.private()?)?.copies;
            let dir = place.private()?;
            let days = |f: &remote::Place| match paios_vault::versions(&f.folder(&dir)) {
                Ok(days) if days.is_empty() => format!("{}: none yet", f.0),
                Ok(days) => format!("{}: {}", f.0, days.join(" ")),
                Err(e) => format!("{}: {e}", f.0),
            };
            Ok(if folders.is_empty() {
                NO_COPIES.into()
            } else {
                folders.iter().map(days).collect::<Vec<_>>().join("\n")
            })
        }
        "history" => {
            let private = a.flag("private");
            let mut words = std::mem::take(&mut a.rest).into_iter();
            let id = words.next().ok_or_else(|| Fail::Usage("history of which memory?".into()))?;
            let mut f = vec![("id".into(), id.into())];
            f.extend(words.next().map(|n| version(&n)).transpose()?);
            a.rest = words.collect();
            a.end()?;
            Ok(ask(&place, "history", f, private)?)
        }
        "revert" => {
            let (private, at) = (a.flag("private"), at(&mut a));
            let mut words = std::mem::take(&mut a.rest).into_iter();
            let (id, n) = (words.next(), words.next());
            a.rest = words.collect();
            a.end()?;
            let mut f = match (id, &n, at.is_none()) {
                (Some(id), Some(n), true) => vec![("id".into(), id.into()), version(n)?],
                (Some(id), None, false) => vec![("id".into(), id.into())],
                _ => return Err(Fail::Usage("revert takes an ID, and a version or --at DATE".into())),
            };
            f.extend(at);
            Ok(ask(&place, "revert", f, private)?)
        }
        "trust" => {
            a.end()?;
            place.exists()?;
            let password = paios_platform::password("Password of this vault").map_err(io)?;
            let code = paios_vault::trust(&place.root, &place.state, password.as_bytes());
            forget_text(password);
            Ok(format!("This computer now takes this vault as yours. Its code: {}", code.map_err(|e| e.to_string())?))
        }
        "config" => config(a, &place),
        "secrets" => secrets::list(a, &place),
        "secret" => secrets::command(a, &place),
        "run" => secrets::run(a, &place),
        "skills" => skills::list(a, &place),
        "skill" => skills::command(a, &place),
        "disconnect" => connect::disconnect(a, &place),
        "clients" => connect::list(a, &place),
        "mcp" => {
            let client = a.one("client").ok_or_else(|| Fail::Usage("mcp needs --client NAME".into()))?;
            // AIs do not pass on every variable that the folder depends on.
            let state = a.one("state").map_or(place.state, PathBuf::from);
            a.end()?;
            mcp::run(&place.root, &state, &client).map_err(io)?;
            std::process::exit(0)
        }
        "hook" => {
            let client = a.one("client").ok_or_else(|| Fail::Usage("hook needs --client NAME".into()))?;
            let state = a.one("state").map_or(place.state, PathBuf::from);
            a.end()?;
            hook::run(&Place { root: place.root, state }, &client);
            std::process::exit(0)
        }
        "remember" => remember(a, &place),
        "search" => {
            let mut f = filters(&mut a);
            f.extend(at(&mut a));
            f.extend(a.numbers(&["limit", "excerpt"])?);
            let private = a.flag("private");
            f.push(("text".into(), a.text()?.into()));
            a.end()?;
            Ok(ask(&place, "search", f, private)?)
        }
        "read" => {
            let mut f = a.numbers(&["from", "max"])?;
            f.extend(at(&mut a));
            let private = a.flag("private");
            let ids = std::mem::take(&mut a.rest);
            if ids.is_empty() {
                return Err(Fail::Usage("which memory?".into()));
            }
            f.push(("ids".into(), Json::Arr(ids.into_iter().map(Json::Str).collect())));
            a.end()?;
            Ok(ask(&place, "read", f, private)?)
        }
        "query" => {
            let mut f = filters(&mut a);
            f.extend(at(&mut a));
            f.extend(a.numbers(&["limit"])?);
            let private = a.flag("private");
            f.push(("where".into(), a.many("where")));
            f.push(("count".into(), a.flag("count").into()));
            for k in ["sum", "by"] {
                f.extend(a.one(k).map(|v| (k.to_string(), v.into())));
            }
            a.end()?;
            Ok(ask(&place, "query", f, private)?)
        }
        "similar" => {
            let mut f = filters(&mut a);
            f.extend(at(&mut a));
            f.extend(a.numbers(&["limit"])?);
            f.push(("by".into(), "similar".into()));
            let private = a.flag("private");
            a.end()?;
            Ok(ask(&place, "query", f, private)?)
        }
        "join" => {
            let (ids, private) = (std::mem::take(&mut a.rest), a.flag("private"));
            let text = a.one("text").map(typed).transpose()?;
            a.end()?;
            if ids.len() < 2 {
                return Err(Fail::Usage("join takes two notes or more".into()));
            }
            let mut f = vec![("replaces".into(), ids.join(",").into())];
            f.extend(text.map(|t| ("text".into(), t.into())));
            Ok(ask(&place, "remember", f, private)?)
        }
        "forget" => {
            let (id, private, everywhere) = (a.text()?, a.flag("private"), a.flag("everywhere"));
            a.end()?;
            let f = vec![("id".into(), id.into()), ("everywhere".into(), everywhere.into())];
            Ok(ask(&place, "forget", f, private)?)
        }
        "old" => {
            let private = a.flag("private");
            a.end()?;
            Ok(ask(&place, "old", vec![], private)?)
        }
        command @ ("pin" | "protect") => {
            let (id, private, off) = (a.text()?, a.flag("private"), a.flag("off"));
            a.end()?;
            let k = if command == "pin" { "pinned" } else { "locked" };
            let f = vec![("id".into(), id.into()), (k.into(), (!off).into())];
            Ok(ask(&place, "mark", f, private || (off && k == "locked"))?)
        }
        "import" => import(a, &place),
        "export" => {
            let private = a.flag("private");
            a.end()?;
            let (mut c, mut from) = (place.client()?, 0u64);
            let secret = if private { Some(password()?) } else { None };
            if !private {
                eprintln!("Private notes are left out, add --private to include them.");
            }
            let mut out = std::io::stdout().lock();
            loop {
                let text =
                    c.ask("export", secret.clone().into_iter().chain([("from".into(), from.into())]).collect())?;
                let (next, notes) = text.split_once('\n').unwrap_or(("end", ""));
                out.write_all(notes.as_bytes()).map_err(io)?;
                match next.parse() {
                    Ok(n) => from = n,
                    Err(_) => std::process::exit(out.flush().is_err() as i32),
                }
            }
        }
        other => Err(Fail::Usage(format!("unknown command: {other}"))),
    }
}

/// The day asked for, if any.
fn at(a: &mut Args) -> Option<(String, Json)> {
    a.one("at").map(|day| ("at".into(), day.into()))
}

fn version(n: &str) -> Result<(String, Json), Fail> {
    let n: u32 = n.parse().map_err(|_| Fail::Usage("the version is a number, see: paios history ID".into()))?;
    Ok(("version".into(), u64::from(n).into()))
}

fn password() -> Result<(String, Json), Fail> {
    let p = paios_platform::password("Password").map_err(|e| Fail::Other(e.to_string()))?;
    Ok(("password".into(), p.into()))
}

fn ask(place: &Place, op: &str, mut fields: Vec<(String, Json)>, private: bool) -> Result<String, Fail> {
    let mut client = place.client()?;
    if private {
        fields.push(password()?);
    }
    Ok(client.ask(op, fields)?)
}

fn config(mut a: Args, place: &Place) -> Result<String, Fail> {
    let words = std::mem::take(&mut a.rest);
    a.end()?;
    // In the vault, because it must be the same in every computer.
    if let [name, value] = &words[..]
        && name == "erase"
    {
        let mut c = place.client()?;
        let f = || vec![("value".into(), value.as_str().into())];
        return match c.ask("choose", f()) {
            Err(e) if e == "missing password" => Ok(c.ask("choose", f().into_iter().chain([password()?]).collect())?),
            other => Ok(other?),
        };
    }
    let dir = place.private()?;
    let mut s = Settings::load(&dir)?;
    if let [name, value] = &words[..]
        && name == "meaning"
    {
        s.meaning.clone_from(value);
        return model::turn(place, s.meaning().map_err(Fail::Usage)?);
    }
    match &words[..] {
        [] => return Ok(s.to_string()),
        [name, value] if name == "idle" => s.idle = value.clone(),
        [name, value] if name == "max" => s.max = value.clone(),
        [name, value] if matches!(name.as_str(), "versions" | "sessions" | "profile" | "aging" | "old" | "window") => {
            *(match name.as_str() {
                "versions" => &mut s.versions,
                "sessions" => &mut s.sessions,
                "profile" => &mut s.profile,
                "aging" => &mut s.aging,
                "old" => &mut s.old,
                _ => &mut s.window,
            }) = value.clone();
            s.save(&dir).map_err(Fail::Usage)?;
            return Ok(s.to_string());
        }
        _ => {
            return Err(Fail::Usage(
                "config takes idle, max, versions, sessions, profile, aging, old, erase, window or meaning, and a value".into(),
            ));
        }
    }
    s.save(&dir).map_err(Fail::Usage)?;
    Ok(format!("{s}\nvalid from the next unlock"))
}

/// What went wrong outside, in words.
fn outside(t: Trouble) -> Fail {
    let (Trouble::Away(e) | Trouble::Tell(e)) = t;
    Fail::Other(e)
}

/// A place for copies, as it was written.
fn destination(a: &mut Args, create: bool) -> Result<remote::Place, Fail> {
    let place = remote::Place(a.text()?);
    a.end()?;
    let place = github::place(place, create)?;
    place.check().map_err(Fail::Usage)?;
    Ok(place)
}

fn name(folder: &Path) -> Result<remote::Place, Fail> {
    let name = folder.to_str().ok_or_else(|| Fail::Other("the folder must have a valid UTF-8 name".into()))?;
    Ok(remote::Place(name.into()))
}

fn copy(mut a: Args, place: &Place) -> Result<String, Fail> {
    let off = a.flag("off");
    let every = a.one("every");
    let copy = destination(&mut a, !off)?;
    if off {
        remove_copy(place, copy)?;
        return Ok("no longer updated, its files were left there".into());
    }
    if let Some(time) = &every {
        // Checked before anything is sent.
        Settings::load(&place.private()?)?.set_every(&copy, time).map_err(Fail::Usage)?;
    }
    let copy = add_copy(place, copy)?;
    if let Some(time) = every {
        let dir = place.private()?;
        let mut s = Settings::load(&dir)?;
        s.set_every(&copy, &time)?;
        s.save(&dir)?;
    }
    match place.client() {
        Ok(mut c) => Ok(c.ask("sync", vec![])?),
        _ => Ok(format!("{}: will be filled at the next unlock", copy.0)),
    }
}

fn remove_copy(place: &Place, mut copy: remote::Place) -> Result<(), Fail> {
    let dir = place.private()?;
    let mut s = Settings::load(&dir)?;
    let before = s.copies.len();
    if !s.copies.contains(&copy) && !copy.is_remote() {
        copy = name(&std::path::absolute(&copy.0).map_err(|e| e.to_string())?)?;
    }
    s.copies.retain(|c| *c != copy);
    if s.copies.len() == before {
        return Err(Fail::Other(format!("{} is not a copy, see: paios copies", copy.0)));
    }
    s.save(&dir)?;
    copy.forget(&dir);
    Ok(())
}

/// Checks and prepares the place, and gives its full name.
fn add_copy(place: &Place, mut copy: remote::Place) -> Result<remote::Place, Fail> {
    place.mine()?;
    let dir = place.private()?;
    let mut s = Settings::load(&dir)?;
    let prepare =
        |folder: &Path| paios_vault::prepare_copy(&place.root, folder).map_err(|e| Fail::Other(e.to_string()));
    if copy.is_remote() {
        // Tried in full now, to fail while the person is looking.
        let before = copy.pull(&dir).map_err(outside)?;
        prepare(&copy.folder(&dir))?;
        copy.push(&dir, &before).map_err(outside)?;
    } else {
        copy = name(&prepare(Path::new(&copy.0))?)?;
    }
    if !s.copies.contains(&copy) {
        s.copies.push(copy.clone());
        s.save(&dir)?;
    }
    Ok(copy)
}

fn restore(mut a: Args, place: &Place) -> Result<String, Fail> {
    let day = a.one("at");
    let copy = destination(&mut a, false)?;
    let paios_vault::Restored { code, at, .. } = bring(place, copy, day.as_deref())?;
    let signed = match code {
        Some(code) => format!("Vault code: {code}. It must be the one you wrote down."),
        None => "WARNING: vault.json was altered or damaged in that copy.".into(),
    };
    let from = at.map_or(String::new(), |at| format!("Last written on {}, in UTC.\n", time::date(at)));
    Ok(format!(
        "Vault restored in {}\n{from}{signed}\nOpen it, with the same password: paios unlock",
        place.root.display()
    ))
}

/// Brings the vault from a copy to this computer.
fn bring(place: &Place, mut copy: remote::Place, day: Option<&str>) -> Result<paios_vault::Restored, Fail> {
    let incoming = place.state.join("incoming");
    if copy.is_remote() {
        copy.forget(&incoming);
        copy.pull(&incoming).map_err(outside)?;
    }
    let restored = paios_vault::restore(&copy.folder(&incoming), &place.root, day).map_err(|e| e.to_string())?;
    // From now on, both computers meet in that place. Except for an earlier
    // state, which would receive everything since.
    let dir = place.private()?;
    if day.is_some() {
        copy.forget(&incoming);
    } else {
        copy.move_to(&incoming, &dir).map_err(|e| e.to_string())?;
        let mut s = Settings::load(&dir)?;
        if !copy.is_remote() {
            copy = name(&restored.folder)?;
        }
        if !s.copies.contains(&copy) {
            s.copies.push(copy);
            s.save(&dir)?;
        }
    }
    Ok(restored)
}

fn filters(a: &mut Args) -> Vec<(String, Json)> {
    let mut f = vec![("tags".to_string(), a.many("tag"))];
    for k in ["space", "since", "before", "origin"] {
        f.extend(a.one(k).map(|v| (k.to_string(), v.into())));
    }
    f
}

fn strong(password: &str) -> Result<(), String> {
    if password.chars().count() < 8 {
        return Err("Use at least 8 characters. Four or more random words are a good choice.".into());
    }
    Ok(())
}

fn new_password() -> Result<String, Fail> {
    let ask = |p| paios_platform::password(p).map_err(|e| Fail::Other(e.to_string()));
    let first = ask("New password")?;
    strong(&first)?;
    if std::io::stdin().is_terminal() && ask("Repeat it")? != first {
        return Err(Fail::Other("The passwords are different.".into()));
    }
    Ok(first)
}

fn forget_text(s: String) {
    wipe(&mut s.into_bytes());
}

fn cost(a: &mut Args) -> Result<PasswordCost, Fail> {
    let Some(m) = a.one("memory") else { return Ok(PasswordCost::DEFAULT) };
    // OWASP sets 19 MiB as the minimum.
    match m.parse::<u32>() {
        Ok(m @ 19..=4096) => Ok(PasswordCost { memory_kib: m * 1024, ..PasswordCost::DEFAULT }),
        _ => Err(Fail::Usage("--memory takes from 19 to 4096 MiB".into())),
    }
}

fn init(a: &mut Args, place: &Place) -> Result<String, Fail> {
    let cost = cost(a)?;
    a.end()?;
    if place.root.join("vault.json").exists() {
        return Err(Fail::Other(format!("There is already a vault in {}.", place.root.display())));
    }
    if std::io::stdin().is_terminal() {
        eprintln!("Nobody else can open the vault. You will also get a recovery key.");
    }
    let password = new_password()?;
    let made = paios_vault::create(&place.root, &place.state, password.as_bytes(), cost, paios_platform::random);
    forget_text(password);
    let key = made.map_err(|e| e.to_string())?;
    Ok(format!("Vault created in {}\n\n{}\n\nOpen it with: paios unlock", place.root.display(), on_paper(&key, place)))
}

fn unlock(a: &mut Args, place: &Place) -> Result<String, Fail> {
    place.mine()?;
    let Limits { idle, total } = Settings::load(&place.private()?)?.limits()?;
    let time = |v: Option<String>, default| v.map_or(Ok(default), |v| limit(&v)).map_err(Fail::Usage);
    let limits = Limits { idle: time(a.one("idle"), idle)?, total: time(a.one("max"), total)? };
    a.end()?;
    match place.client() {
        Ok(_) => return Ok("already open".into()),
        Err(Fail::Locked) => {}
        Err(e) => return Err(e),
    }
    let password = paios_platform::password("Password").map_err(|e| e.to_string())?;
    let result = session::unlock(&place.root, &place.state, &password, &limits);
    forget_text(password);
    Ok(format!("open, {}", result?))
}

fn passwd(mut a: Args, place: &Place) -> Result<String, Fail> {
    let cost = cost(&mut a)?;
    a.end()?;
    place.mine()?;
    let old = paios_platform::password("Current password").map_err(|e| e.to_string())?;
    let new = new_password()?;
    let r = paios_vault::change_password(&place.root, old.as_bytes(), new.as_bytes(), cost, paios_platform::random);
    forget_text(old);
    forget_text(new);
    r.map_err(|e| e.to_string())?;
    tell_copies(place);
    Ok("Password changed. Copies made before still open with the old one.".into())
}

fn on_paper(key: &str, place: &Place) -> String {
    let code = paios_vault::code(&place.root).unwrap_or_default();
    format!(
        "Recovery key, shown only now:\n\n    {key}\n\n\
         Vault code, not a secret, which tells your vault from a false one:\n\n    {code}\n\n\
         Write both on paper and keep them away from this computer. Whoever has\n\
         the key and a copy of the vault can read everything. Without the key, a\n\
         forgotten password means losing the vault."
    )
}

/// An open vault takes a new header to the copies now.
fn tell_copies(place: &Place) {
    let _ = place.client().map(|mut c| c.ask("sync", vec![]));
}

fn recover(mut a: Args, place: &Place) -> Result<String, Fail> {
    let cost = cost(&mut a)?;
    a.end()?;
    place.mine()?;
    // Shown while typed: it is long, and it was copied from paper.
    if std::io::stdin().is_terminal() {
        eprint!("Recovery key: ");
    }
    let mut key = String::new();
    std::io::stdin().read_line(&mut key).map_err(|e| e.to_string())?;
    let new = new_password()?;
    let r = paios_vault::recover(&place.root, &key, new.as_bytes(), cost, paios_platform::random);
    forget_text(key);
    forget_text(new);
    r.map_err(|e| e.to_string())?;
    tell_copies(place);
    Ok("New password set. The recovery key is still the same.\nOpen the vault with: paios unlock".into())
}

fn recovery(mut a: Args, place: &Place) -> Result<String, Fail> {
    let off = a.flag("off");
    a.end()?;
    place.mine()?;
    let password = paios_platform::password("Password").map_err(|e| e.to_string())?;
    let r = paios_vault::change_recovery(&place.root, password.as_bytes(), !off, paios_platform::random);
    forget_text(password);
    let key = r.map_err(|e| e.to_string())?;
    tell_copies(place);
    Ok(match key {
        Some(key) => format!("The recovery key before this one no longer works.\n\n{}", on_paper(&key, place)),
        None => "No recovery key now. A forgotten password means losing the vault.".into(),
    })
}

fn remember(mut a: Args, place: &Place) -> Result<String, Fail> {
    let mut f = Vec::new();
    for (flag, key) in [("space", "space"), ("replaces", "replaces")] {
        f.extend(a.one(flag).map(|v| (key.to_string(), v.into())));
    }
    if let Some(d) = a.one("until") {
        let t = time::parse(&d).ok_or_else(|| Fail::Usage(format!("bad date {d}, use YYYY-MM-DD")))?;
        f.push(("until".into(), t.into()));
    }
    if let Some(o) = a.one("origin") {
        if Origin::parse(&o).is_none() {
            return Err(Fail::Usage("--origin takes person, observed, inferred, web or imported".into()));
        }
        f.push(("origin".into(), o.into()));
    }
    f.push(("private".into(), a.flag("private").into()));
    f.push(("tags".into(), a.many("tag")));
    f.push(("from".into(), a.many("from")));
    let mut data = Vec::new();
    for d in a.all("data") {
        data.push(data_field(&d).map_err(Fail::Usage)?);
    }
    let text = match a.rest.len() {
        0 if !data.is_empty() => String::new(),
        _ => a.text()?,
    };
    a.end()?;
    f.push(("data".into(), Json::Obj(data)));
    let mut client = place.client()?;
    f.push(("text".into(), typed(text)?.into()));
    Ok(client.ask("remember", f)?)
}

/// A dash means that the text comes through the input.
fn typed(text: String) -> Result<String, Fail> {
    if text != "-" {
        return Ok(text);
    }
    let mut s = String::new();
    std::io::stdin().read_to_string(&mut s).map_err(|e| e.to_string())?;
    Ok(s.trim_end().into())
}

fn import(mut a: Args, place: &Place) -> Result<String, Fail> {
    let path = a.text()?;
    a.end()?;
    let mut client = place.client()?;
    let input: Box<dyn BufRead> = if path == "-" {
        Box::new(std::io::stdin().lock())
    } else {
        Box::new(std::io::BufReader::new(std::fs::File::open(&path).map_err(|e| format!("{path}: {e}"))?))
    };
    let (mut saved, mut skipped, mut batch, mut size) = (0u64, 0u64, Vec::new(), 0);
    let mut send = |batch: &mut Vec<Json>, done: usize| -> Result<(), Fail> {
        let r = client.ask("import", vec![("notes".into(), Json::Arr(std::mem::take(batch)))]);
        let r = r.map_err(|e| format!("{e} (in the group ending at line {done}; the previous groups were saved)"))?;
        let (a, b) = r.split_once(' ').unwrap_or(("0", "0"));
        saved += a.parse::<u64>().unwrap_or(0);
        skipped += b.parse::<u64>().unwrap_or(0);
        Ok(())
    };
    let mut n = 0;
    for line in input.lines() {
        let line = line.map_err(|e| e.to_string())?;
        n += 1;
        if line.trim().is_empty() {
            continue;
        }
        size += line.len();
        batch.push(Json::parse(&line).map_err(|e| format!("line {n}: {e}"))?);
        if batch.len() >= 1000 || size > 4 << 20 {
            send(&mut batch, n)?;
            size = 0;
        }
    }
    if !batch.is_empty() {
        send(&mut batch, n)?;
    }
    let again = if skipped > 0 { format!(", {skipped} were already there") } else { String::new() };
    Ok(format!("{saved} saved{again}"))
}
