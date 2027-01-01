//! The real program, from end to end.

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

struct Home(PathBuf);

impl Home {
    fn new(name: &str) -> Home {
        let h = Home::empty(name);
        assert!(h.ok("init --memory 19", "correct horse\n").contains("Vault created"));
        h
    }

    fn empty(name: &str) -> Home {
        let p = std::env::temp_dir().join(format!("paios-e2e-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        Home(p)
    }

    /// Exit code, output and errors.
    fn run(&self, args: &[&str], input: &str) -> (i32, String, String) {
        let mut c = Command::new(env!("CARGO_BIN_EXE_paios"));
        c.args(args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).env_remove("PAIOS_VAULT");
        // Never the real AIs of whoever runs the tests.
        c.env("PATH", self.0.join("bin"));
        for v in ["HOME", "XDG_DATA_HOME", "XDG_STATE_HOME", "APPDATA", "LOCALAPPDATA"] {
            c.env(v, &self.0);
        }
        let mut child = c.spawn().unwrap();
        let _ = child.stdin.take().unwrap().write_all(input.as_bytes());
        let o = child.wait_with_output().unwrap();
        let text = |b: Vec<u8>| String::from_utf8(b).unwrap().trim_end().to_string();
        (o.status.code().unwrap_or(-1), text(o.stdout), text(o.stderr))
    }

    fn ok(&self, line: &str, input: &str) -> String {
        let args: Vec<&str> = line.split(' ').collect();
        let (code, out, err) = self.run(&args, input);
        assert_eq!(code, 0, "{line}: {err}");
        out
    }

    /// Calls tools as an AI would and gives the text of each answer.
    fn mcp(&self, client: &str, calls: &[(&str, &str)]) -> Vec<String> {
        let input: String = calls
            .iter()
            .enumerate()
            .map(|(i, (tool, arguments))| {
                let params = format!(r#"{{"name":"{tool}","arguments":{arguments}}}"#);
                format!("{{\"jsonrpc\":\"2.0\",\"id\":{i},\"method\":\"tools/call\",\"params\":{params}}}\n")
            })
            .collect();
        let (code, out, err) = self.run(&["mcp", "--client", client], &input);
        assert_eq!((code, err.as_str()), (0, ""));
        let out: Vec<String> = out.lines().map(String::from).collect();
        assert_eq!(out.len(), calls.len());
        out
    }

    fn unlock(&self) -> String {
        self.ok("unlock", "correct horse\n")
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = self.run(&["lock"], "");
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn id(saved: &str) -> String {
    saved.rsplit(' ').next().unwrap().to_string()
}

#[test]
fn a_day_of_use() {
    let h = Home::new("day");
    assert_eq!(h.run(&["search", "x"], "").0, 3);
    assert_eq!(h.run(&["unlock"], "wrong one\n").2, "wrong password");
    assert_eq!(h.ok("status", ""), "locked");
    assert!(h.unlock().starts_with("open, 0 memories"));
    assert_eq!(h.unlock(), "already open");

    let coffee = id(&h.ok("remember Ana likes coffee without sugar --tag person", ""));
    assert!(h.ok("remember Ana likes coffee without sugar --tag person", "").starts_with("already saved"));
    for (n, c) in [("12.5", "food"), ("7.6", "food"), ("30", "fuel")] {
        h.ok(&format!("remember --data amount={n} --data category={c} --space money"), "");
    }
    let found = h.ok("search how does Ana take her coffee", "");
    assert!(found.contains(&coffee) && found.contains("without sugar"), "{found}");
    assert_eq!(h.ok("query --space money --sum amount --by category", ""), "food 20.1 (2)\nfuel 30 (1)");
    assert_eq!(h.ok("query --where amount>10 --count", ""), "2");

    h.ok(&format!("remember --replaces {coffee} Ana stopped drinking coffee"), "");
    assert!(!h.ok("search Ana coffee", "").contains("sugar"));
    let long = "word ".repeat(5000);
    let big = id(&h.ok("remember -", &long));
    let page = h.ok(&format!("read {big}"), "");
    assert!(page.len() < 8200 && page.contains("more bytes, from=8000]"), "{}", page.len());
    assert_eq!(h.ok("search zebra quantum", ""), "nothing found");

    // Killing the process loses nothing that was confirmed.
    #[cfg(target_os = "linux")]
    {
        let killed = Command::new("pkill").args(["-9", "-f", &format!("serve-vault {}", h.0.display())]).status();
        assert!(killed.unwrap().success());
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(h.run(&["search", "x"], "").0, 3);
        assert_eq!(h.unlock(), "open, 5 memories");
    }

    assert_eq!(h.ok(&format!("forget {coffee}"), ""), "forgotten");
    assert_eq!(h.ok("lock", ""), "locked");
    h.unlock();
    let copy = h.ok("export", "");
    assert_eq!(copy.lines().count(), 4);
    assert!(!copy.contains("coffee"));
    assert_eq!(h.run(&["search", "x", "--typo", "1"], "").0, 2);

    // A copy brought into another vault.
    let other = Home::new("other");
    other.unlock();
    assert_eq!(other.ok("import -", &format!("{copy}\n")), "4 saved");
    assert_eq!(other.ok("query --sum amount", ""), "50.1 (3)");
    assert!(other.run(&["import", "-"], "{\"text\":1}\n").2.contains("bad text"));
}

#[test]
fn closes_by_itself() {
    let h = Home::new("idle");
    h.ok("unlock --idle 1s", "correct horse\n");
    h.ok("remember something", "");
    let t = Instant::now();
    while h.run(&["search", "something"], "").0 != 3 {
        assert!(t.elapsed() < Duration::from_secs(20), "did not close");
        std::thread::sleep(Duration::from_millis(1500));
    }
    assert_eq!(h.unlock(), "open, 1 memory");
}

#[test]
fn password_change() {
    let h = Home::new("passwd");
    assert!(h.run(&["passwd", "--memory", "19"], "correct horse\nshort\n").2.contains("at least 8"));
    h.ok("passwd --memory 19", "correct horse\nbattery staple\n");
    assert_eq!(h.run(&["unlock"], "correct horse\n").2, "wrong password");
    h.ok("unlock", "battery staple\n");
}

#[test]
fn an_ai_uses_the_memory() {
    let h = Home::new("mcp");
    let search = [("search", r#"{"text":"salary"}"#)];
    assert!(h.mcp("robot", &search)[0].contains("paios unlock"));
    h.unlock();
    assert!(h.mcp("robot", &search)[0].contains("robot is not connected"));

    // An AI that we do not know how to configure gets the settings to paste.
    assert!(h.ok("connect robot", "").contains("mcpServers"));
    assert!(h.run(&["connect"], "").2.contains("No known AI"));
    h.ok("remember salary is 100 --private", "");
    h.ok("remember the salary review is in May --space work", "");
    let r = h.mcp(
        "robot",
        &[
            search[0],
            ("remember", r#"{"text":"Ana prefers tea","tags":["person"],"until":"2099-01-01"}"#),
            ("search", r#"{"text":"tea","tags":"person"}"#),
            ("search", r#"{"text":"tea","limit":"many"}"#),
            ("remember", r#"{"text":"x","until":"soon"}"#),
            ("query", r#"{"count":true}"#),
            ("search", r#"{"text":""}"#),
        ],
    );
    assert!(r[0].contains("May") && !r[0].contains("100"), "{}", r[0]);
    assert!(r[1].contains("saved") && r[2].contains("prefers tea"), "{r:?}");
    assert!(r[3].contains("isError") && r[4].contains("bad until"), "{r:?}");
    assert!(r[6].contains("prefers tea") && r[6].contains("May") && !r[6].contains("100"), "{}", r[6]);
    assert!(r[5].contains(r#""text":"2""#), "{}", r[5]);
    let tea = id(&h.ok("remember Ana prefers tea --tag person", ""));

    // Restricting needs nobody, giving more needs a person at a terminal.
    h.ok("connect robot --read-only --space work", "");
    assert_eq!(h.ok("clients", ""), "robot: only reads, only work");
    let r = h.mcp(
        "robot",
        &[
            ("remember", r#"{"text":"y"}"#),
            ("forget", &format!(r#"{{"id":"{tea}"}}"#)),
            ("read", &format!(r#"{{"ids":["{tea}"]}}"#)),
            ("search", r#"{"text":"tea"}"#),
        ],
    );
    assert!(r[..2].iter().all(|r| r.contains("read-only")), "{r:?}");
    assert!(r[2].contains("not found") && r[3].contains("nothing found"), "{r:?}");
    assert!(h.run(&["connect", "robot", "--space", "home"], "").2.contains("in a terminal"));
    h.ok("connect robot", "");
    assert!(h.ok("clients", "").contains("only work"));
    h.ok("disconnect robot", "");
    assert!(h.mcp("robot", &search)[0].contains("not connected"));
    assert!(h.ok("search tea", "").contains("prefers tea"));
}

#[cfg(unix)]
#[test]
fn configures_the_installed_ais() {
    use std::os::unix::fs::PermissionsExt;
    let h = Home::new("connect");
    let bin = h.0.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let log = h.0.join("log");
    for ai in ["claude", "codex", "agy", "gemini"] {
        std::fs::write(bin.join(ai), format!("#!/bin/sh\necho {ai} \"$@\" >> '{}'\n", log.display())).unwrap();
        std::fs::set_permissions(bin.join(ai), std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let out = h.ok("connect", "");
    assert_eq!(out.matches("  connected").count(), 4, "{out}");
    assert!(out.contains("paios unlock"));
    let log = std::fs::read_to_string(log).unwrap();
    assert!(log.contains("claude mcp add --scope user paios -- /"), "{log}");
    assert!(log.contains("gemini mcp add --scope user paios /") && log.contains("agy mcp add paios -- /"), "{log}");
    assert!(log.contains("codex mcp add paios -- /") && log.contains(" mcp --client codex --vault /"), "{log}");
}

#[test]
fn private_notes_ask_for_the_password() {
    let h = Home::new("private");
    h.unlock();
    h.ok("connect robot", "");
    let secret = id(&h.ok("remember the salary is 100 --private --tag money", ""));
    let pass = "correct horse\n";

    // Not even a command run as the person gets them without the password.
    for c in ["search salary", "query --tag money"] {
        assert_eq!(h.ok(c, ""), "nothing found outside private notes, add --private to include them");
        assert_eq!(h.run(&format!("{c} --private").split(' ').collect::<Vec<_>>(), "wrong\n").2, "wrong password");
        assert!(h.ok(&format!("{c} --private"), pass).contains("100"));
    }
    assert!(h.ok(&format!("read {secret}"), "").contains("not found"));
    assert!(h.run(&["forget", &secret], "").2.contains("not found"));
    assert_eq!(h.ok("export", ""), "");
    assert!(h.ok("export --private", pass).contains("100"));
    // Guessing the text must not confirm it.
    assert!(h.ok("remember the salary is 100 --private --tag money", "").starts_with("saved"));

    let search = [("search", r#"{"text":"salary"}"#)];
    assert!(h.mcp("robot", &search)[0].contains("paios allow robot"));
    assert_eq!(h.run(&["allow", "robot"], "wrong\n").2, "wrong password");
    assert!(h.run(&["allow", "other"], pass).2.contains("not connected"));
    assert_eq!(h.ok("allow robot --for 2s", pass), "robot can see private notes for 2 s");
    assert!(h.mcp("robot", &search)[0].contains("100"));
    assert!(h.ok("search salary", "").contains("nothing found"), "only the AI was allowed");
    std::thread::sleep(Duration::from_millis(2100));
    assert!(!h.mcp("robot", &search)[0].contains("100"));
}

#[test]
fn when_it_locks_is_a_choice() {
    let h = Home::new("config");
    assert_eq!(h.ok("config", ""), "idle 15m\nmax 8h");
    assert!(h.run(&["config", "idle", "soon"], "").2.contains("bad time"));
    h.ok("config idle never", "");
    h.ok("config max never", "");
    h.unlock();
    assert!(h.ok("status", "").contains("stays open until you lock it"));
    h.ok("lock", "");
    h.ok("config max 2d", "");
    h.unlock();
    assert!(h.ok("status", "").contains("locks in 48 h"));
    h.ok("lock", "");
    h.ok("unlock --idle 5m", "correct horse\n");
    assert!(h.ok("status", "").contains("locks after 5 min without use"));
}

#[test]
fn two_computers_share_a_folder() {
    let (a, b) = (Home::new("sync-a"), Home::empty("sync-b"));
    let shared = a.0.join("cloud");
    std::fs::create_dir_all(&shared).unwrap();
    let folder = shared.to_str().unwrap();
    assert!(a.ok("copies", "").contains("no copies yet"));
    a.unlock();
    let tea = id(&a.ok("remember Ana prefers tea", ""));
    assert!(a.ok(&format!("copy {folder}"), "").contains("up to date"));

    assert!(b.ok(&format!("restore {folder}"), "").contains("restored"));
    assert!(b.unlock().starts_with("open, 1 memory"));
    b.ok("remember Bruno prefers coffee", "");
    assert!(b.ok("sync", "").contains("up to date"));
    assert!(a.ok("sync", "").contains("up to date"));
    assert!(a.ok("search Bruno", "").contains("coffee"));

    // Closing copies by itself, and opening receives.
    a.ok(&format!("remember --replaces {tea} Ana prefers water"), "");
    a.ok("lock", "");
    b.ok("lock", "");
    b.unlock();
    assert!(b.ok("search Ana prefers", "").contains("water"));
    assert!(!b.ok("search Ana prefers", "").contains("tea"));
    assert!(b.ok("status", "").starts_with("open, 2 memories\n"), "no conflict");

    // A folder that goes away is reported and not created again.
    std::fs::rename(&shared, a.0.join("unplugged")).unwrap();
    assert!(b.ok("sync", "").contains("not available"));
    assert!(!shared.exists());
    b.ok("remember still works", "");
    let listed = b.ok("copies", "");
    b.ok(&format!("copy {} --off", listed.split(": ").next().unwrap()), "");
    assert!(b.ok("sync", "").contains("no copies yet"));
}

#[test]
fn a_forgotten_password() {
    let h = Home::empty("recover");
    let made = h.ok("init --memory 19", "correct horse\n");
    let key = made.lines().find(|l| l.matches('-').count() == 7).unwrap().trim();
    assert!(h.run(&["recover", "--memory", "19"], &format!("{}\nbattery staple\n", &key[1..])).2.contains("typing"));
    h.ok("recover --memory 19", &format!("{key}\nbattery staple\n"));
    h.ok("unlock", "battery staple\n");
    assert_eq!(h.run(&["recovery"], "correct horse\n").2, "wrong password");
    assert!(h.ok("recovery", "battery staple\n").contains("shown only now"));
    assert!(h.run(&["recover"], &format!("{key}\nsome password\n")).2.contains("not for this vault"));
}

#[test]
fn a_false_vault_is_announced_at_once() {
    let (h, fake) = (Home::empty("owner"), Home::new("owner-fake"));
    let paper = h.ok("init --memory 19", "correct horse\n");
    let code = paper.lines().map(str::trim).find(|l| l.len() == 19 && l.matches('-').count() == 3).unwrap();
    let shared = h.0.join("cloud");
    std::fs::create_dir_all(&shared).unwrap();
    h.ok("connect test", "");
    h.unlock();
    h.ok("remember Ana prefers tea", "");
    h.ok(&format!("copy {}", shared.display()), "");
    assert!(h.ok("status", "").ends_with(code));

    // Somebody swaps the copy. The next answer says so, once, and not a byte
    // of the person's notes goes there.
    std::fs::copy(vault_json(&fake), shared.join("vault.json")).unwrap();
    assert!(h.ok("sync", "").contains("not your vault"));
    let found = h.mcp("test", &[("search", r#"{"text":"tea"}"#), ("search", r#"{"text":"tea"}"#)]);
    assert!(found[0].contains("warning for the person") && found[0].contains("not your vault"), "{}", found[0]);
    assert!(!found[1].contains("warning"));

    // The vault itself is swapped.
    h.ok("lock", "");
    let good = std::fs::read(vault_json(&h)).unwrap();
    std::fs::copy(vault_json(&fake), vault_json(&h)).unwrap();
    let refused = h.run(&["unlock"], "correct horse\n");
    assert!(refused.0 == 1 && refused.2.starts_with("WARNING: this is not your vault"), "{}", refused.2);
    assert!(h.run(&["passwd"], "correct horse\nbattery staple\n").2.starts_with("WARNING"));
    assert!(h.ok("trust", "correct horse\n").contains("takes this vault as yours"));
    std::fs::write(vault_json(&h), good).unwrap();
    assert!(h.ok("trust", "correct horse\n").ends_with(code));
    h.unlock();

    // Another computer sees the same code.
    let other = Home::empty("owner-other");
    std::fs::remove_file(shared.join("vault.json")).unwrap();
    std::fs::copy(vault_json(&h), shared.join("vault.json")).unwrap();
    let restored = other.ok(&format!("restore {}", shared.display()), "");
    assert!(restored.contains(code) && restored.contains("Last written on 20"), "{restored}");
}

fn vault_json(h: &Home) -> PathBuf {
    let mut left = vec![h.0.clone()];
    while let Some(dir) = left.pop() {
        for e in std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()) {
            if e.ends_with("vault.json") && !e.starts_with(h.0.join("cloud")) {
                return e;
            }
            if e.is_dir() {
                left.push(e);
            }
        }
    }
    panic!("no vault")
}
