//! The real program, from end to end.

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

struct Home(PathBuf);

impl Home {
    fn new(name: &str) -> Home {
        let p = std::env::temp_dir().join(format!("paios-e2e-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        let h = Home(p);
        assert!(h.ok("init --memory 19", "correct horse\n").contains("Vault created"));
        h
    }

    /// Exit code, output and errors.
    fn run(&self, args: &[&str], input: &str) -> (i32, String, String) {
        let mut c = Command::new(env!("CARGO_BIN_EXE_paios"));
        c.args(args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).env_remove("PAIOS_VAULT");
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
