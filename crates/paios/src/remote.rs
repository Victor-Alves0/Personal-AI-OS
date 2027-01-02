//! Copies outside this computer, through programs the person already trusts:
//! `rclone` for the clouds and `git` for a private repository.
//!
//! Each one has a mirror on this computer. It is made equal to what is
//! outside, then compared with the vault like any folder, and what changed is
//! sent. Accounts and passwords stay with those programs.

use paios_vault::replace_file;
use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant, SystemTime};

/// When everything must have ended, once the vault is closing.
static END: OnceLock<Instant> = OnceLock::new();
const LIMIT: Duration = Duration::from_secs(900);
/// Shorter where the tests run.
const LIMIT_IN_A_HURRY: Duration = Duration::from_secs(if cfg!(debug_assertions) { 10 } else { 30 });

/// The vault is closing: all that is left to do outside has 30 seconds.
pub fn hurry() {
    END.get_or_init(|| Instant::now() + LIMIT_IN_A_HURRY);
}

pub enum Trouble {
    /// No network, or the program is missing. It may pass.
    Away(String),
    /// Only the person can solve it.
    Tell(String),
}

type Result<T> = std::result::Result<T, Trouble>;

enum Kind<'a> {
    Folder,
    Rclone(&'a str),
    Git(&'a str),
}

/// A folder, `rclone:REMOTE:PATH` or `git:ADDRESS`.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Place(pub String);

/// The files of a mirror and how they were.
type Snapshot = BTreeMap<String, (u64, Option<SystemTime>)>;

fn snapshot(root: &Path) -> Snapshot {
    let (mut all, mut left) = (Snapshot::new(), vec![root.to_path_buf()]);
    while let Some(dir) = left.pop() {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let (path, Ok(meta)) = (e.path(), e.metadata()) else { continue };
            if meta.is_dir() {
                left.push(path);
            } else if let Ok(name) = path.strip_prefix(root) {
                let parts: Vec<_> = name.iter().map(OsStr::to_string_lossy).collect();
                all.insert(parts.join("/"), (meta.len(), meta.modified().ok()));
            }
        }
    }
    all
}

/// Runs it without ever asking anything, and gives the exit code, the output
/// and what it complained about.
pub fn run(mut c: Command) -> Result<(i32, String, String)> {
    let name = c.get_program().to_string_lossy().into_owned();
    c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    // No window flashing on the screen.
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000);
    let mut child = c.spawn().map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => Trouble::Tell(format!("{name} is not installed")),
        _ => Trouble::Away(format!("{name}: {e}")),
    })?;
    fn read(mut from: impl Read + Send + 'static) -> std::thread::JoinHandle<String> {
        std::thread::spawn(move || {
            let mut all = Vec::new();
            let _ = from.read_to_end(&mut all);
            String::from_utf8_lossy(&all).into_owned()
        })
    }
    let (out, err) = (read(child.stdout.take().expect("piped")), read(child.stderr.take().expect("piped")));
    let (began, mut nap) = (Instant::now(), 5);
    let code = loop {
        if let Some(status) = child.try_wait().map_err(|e| Trouble::Away(e.to_string()))? {
            break status.code().unwrap_or(-1);
        }
        if began.elapsed() > LIMIT || END.get().is_some_and(|end| Instant::now() > *end) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(Trouble::Away(format!("{name} took too long")));
        }
        std::thread::sleep(Duration::from_millis(nap));
        nap = (nap * 2).min(200);
    };
    let text = |t: std::thread::JoinHandle<String>| t.join().unwrap_or_default();
    let (out, err) = (text(out), text(err));
    // The first error is the cause, and the last line is often only advice.
    let cause = |l: &&str| l.contains("rror:") || l.contains("fatal:") || l.contains("ERROR") || l.contains("denied");
    let last = err.lines().find(cause).or_else(|| err.lines().rev().find(|l| !l.trim().is_empty()));
    let last = last.unwrap_or("it failed without saying why").trim();
    Ok((code, out.trim().into(), format!("{name}: {}", last.chars().take(200).collect::<String>())))
}

fn io(e: std::io::Error) -> Trouble {
    Trouble::Away(e.to_string())
}

impl Place {
    fn kind(&self) -> Kind<'_> {
        if let Some(r) = self.0.strip_prefix("rclone:") {
            Kind::Rclone(r)
        } else if let Some(r) = self.0.strip_prefix("git:") {
            Kind::Git(r)
        } else {
            Kind::Folder
        }
    }

    pub fn is_remote(&self) -> bool {
        !matches!(self.kind(), Kind::Folder)
    }

    /// The least time between two updates that nobody asked for, if the person
    /// did not choose it.
    pub fn interval(&self) -> &'static str {
        match self.kind() {
            Kind::Folder => "",
            Kind::Rclone(_) => "10m",
            Kind::Git(_) => "30m",
        }
    }

    /// Refuses addresses that cannot work or that would keep a secret here.
    pub fn check(&self) -> std::result::Result<(), String> {
        let (address, like) = match self.kind() {
            Kind::Folder => return Ok(()),
            Kind::Rclone(a) => (a, "rclone:drive:memory"),
            Kind::Git(a) => (a, "git:https://github.com/you/memory"),
        };
        if address.is_empty() || address.starts_with('-') || address.chars().any(char::is_control) {
            return Err(format!("bad address, use something like {like}"));
        }
        if matches!(self.kind(), Kind::Rclone(a) if !a.contains(':')) {
            return Err(format!("missing the path after the name of the remote, like {like}"));
        }
        let user = address.split_once("://").filter(|(p, _)| p.starts_with("http")).map(|(_, r)| r);
        if user.is_some_and(|r| r.split('/').next().is_some_and(|host| host.contains('@'))) {
            return Err("leave the password out of the address, git keeps it, or use github:NAME".into());
        }
        Ok(())
    }

    /// Where its files are on this computer. `dir` is the vault's folder on
    /// this machine.
    pub fn folder(&self, dir: &Path) -> PathBuf {
        if self.is_remote() { self.base(dir).join("files") } else { PathBuf::from(&self.0) }
    }

    fn base(&self, dir: &Path) -> PathBuf {
        let mut hash = [0; 8];
        paios_crypto::blake2b(&[], self.0.as_bytes(), &mut hash);
        dir.join("remotes").join(hash.iter().map(|b| format!("{b:02x}")).collect::<String>())
    }

    /// Takes the mirror, which has nothing that is not elsewhere too.
    pub fn forget(&self, dir: &Path) {
        if self.is_remote() {
            let _ = std::fs::remove_dir_all(self.base(dir));
        }
    }

    pub fn move_to(&self, from: &Path, to: &Path) -> std::io::Result<()> {
        if !self.is_remote() {
            return Ok(());
        }
        self.forget(to);
        std::fs::create_dir_all(to.join("remotes"))?;
        std::fs::rename(self.base(from), self.base(to))
    }

    fn empty_mirror(&self, dir: &Path) -> Result<()> {
        let folder = self.folder(dir);
        if folder.exists() {
            std::fs::remove_dir_all(&folder).map_err(io)?;
        }
        std::fs::create_dir_all(&folder).map_err(io)
    }

    /// Makes the mirror equal to what is outside, and remembers how it was.
    pub fn pull(&self, dir: &Path) -> Result<Snapshot> {
        let folder = self.folder(dir);
        match self.kind() {
            Kind::Folder => return Ok(Snapshot::new()),
            Kind::Rclone(remote) => {
                std::fs::create_dir_all(&folder).map_err(io)?;
                let mut c = rclone("sync");
                c.arg(remote).arg(&folder);
                // The place may have other things of the person's.
                c.args(["--include", "/vault.json", "--include", "/log/**", "--include", "/versions/**"]);
                match run(c)? {
                    (0, ..) => {}
                    // There is no such folder yet.
                    (3, ..) => self.empty_mirror(dir)?,
                    (_, _, e) => return Err(Trouble::Away(e)),
                }
            }
            Kind::Git(address) => self.git_pull(dir, address)?,
        }
        Ok(snapshot(&folder))
    }

    /// Sends what changed in the mirror since then.
    pub fn push(&self, dir: &Path, before: &Snapshot) -> Result<()> {
        let folder = self.folder(dir);
        let after = snapshot(&folder);
        if after == *before {
            return Ok(());
        }
        match self.kind() {
            Kind::Folder => Ok(()),
            Kind::Git(address) => self.git_push(dir, address),
            Kind::Rclone(remote) => {
                let list = self.base(dir).join("list");
                let send = |verb: &str, names: Vec<&String>| {
                    if names.is_empty() {
                        return Ok(());
                    }
                    let text: String = names.iter().map(|n| format!("{n}\n")).collect();
                    replace_file(&list, text.as_bytes()).map_err(io)?;
                    let mut c = rclone(verb);
                    if verb == "copy" {
                        c.arg(&folder);
                    }
                    c.arg(remote).arg("--files-from-raw").arg(&list);
                    match run(c)? {
                        (0, ..) => Ok(()),
                        (_, _, e) => Err(Trouble::Away(e)),
                    }
                };
                let new = after.iter().filter(|(n, s)| before.get(*n) != Some(s)).map(|(n, _)| n);
                // The seals say how far the others go. If they arrived first
                // and the rest did not, the copy would look incomplete.
                let (seals, rest) = new.partition(|n| n.ends_with("/seal.json"));
                send("copy", rest)?;
                send("copy", seals)?;
                send("delete", before.keys().filter(|n| !after.contains_key(*n)).collect())
            }
        }
    }

    fn git(&self, dir: &Path) -> Command {
        let mut c = Command::new("git");
        // Nothing of the person's own settings that would change the files,
        // run programs or sign with their name.
        for setting in [
            "core.autocrlf=false",
            "core.symlinks=false",
            "core.fsmonitor=false",
            "push.gpgSign=false",
            // What was forgotten must not stay here in old commits.
            "gc.auto=50",
            "gc.pruneExpire=now",
            "core.logAllRefUpdates=false",
        ] {
            c.args(["-c", setting]);
        }
        // The account of `gh`, if nothing else in the person's settings has one.
        if self.0.starts_with("git:https://github.com/") {
            c.args(["-c", "credential.https://github.com.helper=!gh auth git-credential"]);
        }
        let none = self.base(dir).join("none");
        c.arg("-c").arg(format!("core.hooksPath={}", none.display()));
        c.arg("--git-dir").arg(self.base(dir).join("git"));
        c.arg("--work-tree").arg(self.folder(dir));
        c.env("GIT_TERMINAL_PROMPT", "0").env("GIT_ALLOW_PROTOCOL", "https:ssh:file").env("TZ", "UTC");
        c.env("GIT_SSH_COMMAND", "ssh -oBatchMode=yes -oConnectTimeout=15");
        for v in ["GIT_AUTHOR_NAME", "GIT_COMMITTER_NAME", "GIT_AUTHOR_EMAIL", "GIT_COMMITTER_EMAIL"] {
            c.env(v, "paios");
        }
        for v in ["GIT_INDEX_FILE", "GIT_OBJECT_DIRECTORY", "GIT_NAMESPACE"] {
            c.env_remove(v);
        }
        c
    }

    fn git_ok(&self, dir: &Path, args: &[&str]) -> Result<String> {
        let mut c = self.git(dir);
        c.args(args);
        match run(c)? {
            (0, out, _) => Ok(out),
            (_, _, e) => Err(Trouble::Away(e)),
        }
    }

    fn git_pull(&self, dir: &Path, address: &str) -> Result<()> {
        let folder = self.folder(dir);
        std::fs::create_dir_all(&folder).map_err(io)?;
        if is_public(dir, address) {
            return Err(Trouble::Tell(
                "this repository is public, and anybody could try to guess the password. Make it private".into(),
            ));
        }
        if !self.base(dir).join("git").join("HEAD").exists() {
            self.git_ok(dir, &["init", "-q"])?;
        }
        // Wins over the attributes that come from outside, which could run the
        // filters in the person's settings.
        let info = self.base(dir).join("git").join("info");
        std::fs::create_dir_all(&info).map_err(io)?;
        std::fs::write(info.join("attributes"), "* -text -eol -filter -ident -working-tree-encoding\n").map_err(io)?;
        let heads = self.git_ok(dir, &["ls-remote", "--heads", "--", address])?;
        if heads.is_empty() {
            let _ = self.git_ok(dir, &["update-ref", "-d", SEEN]);
            return self.empty_mirror(dir);
        }
        if !heads.lines().any(|l| l.ends_with("\trefs/heads/main")) {
            return Err(Trouble::Tell(NOT_EMPTY.into()));
        }
        let what = format!("+refs/heads/main:{SEEN}");
        self.git_ok(dir, &["fetch", "-q", "--depth=1", "--no-tags", "--", address, &what])?;
        // The repository is ours alone, or it would be written over.
        if self.git_ok(dir, &["cat-file", "-e", &format!("{SEEN}:vault.json")]).is_err() {
            return Err(Trouble::Tell(NOT_EMPTY.into()));
        }
        self.git_ok(dir, &["read-tree", "--reset", "-u", SEEN])?;
        self.git_ok(dir, &["checkout-index", "-q", "-a", "-f"])?;
        self.git_ok(dir, &["clean", "-q", "-f", "-d", "-x"]).map(|_| ())
    }

    /// A single commit without a past takes the place of the one before, or
    /// what was forgotten would stay in the repository for ever.
    fn git_push(&self, dir: &Path, address: &str) -> Result<()> {
        self.git_ok(dir, &["add", "-A", "-f", "."])?;
        let tree = self.git_ok(dir, &["write-tree"])?;
        let old = self.git_ok(dir, &["rev-parse", "-q", "--verify", SEEN]).unwrap_or_default();
        let commit = self.git_ok(dir, &["commit-tree", &tree, "-m", "Encrypted copy of a Personal AI OS vault"])?;
        // Refused if another computer wrote meanwhile: the next time solves it.
        let lease = format!("--force-with-lease=refs/heads/main:{old}");
        self.git_ok(dir, &["push", "-q", &lease, "--", address, &format!("{commit}:refs/heads/main")])?;
        self.git_ok(dir, &["update-ref", SEEN, &commit]).map(|_| ())
    }
}

const SEEN: &str = "refs/paios/seen";
const NOT_EMPTY: &str = "this repository has other things. Use a new, private one, without even a README";

fn rclone(verb: &str) -> Command {
    let mut c = Command::new("rclone");
    c.args([verb, "-q", "--contimeout=15s", "--timeout=60s", "--retries=2", "--low-level-retries=3"]);
    c.env("RCLONE_ASK_PASSWORD", "false");
    c
}

/// The names that `rclone config` created.
pub fn clouds() -> Result<Vec<String>> {
    let mut c = Command::new("rclone");
    c.arg("listremotes").env("RCLONE_ASK_PASSWORD", "false");
    match run(c)? {
        (0, out, _) => Ok(out.lines().map(|l| l.trim_end_matches(':').into()).collect()),
        (_, _, e) => Err(Trouble::Away(e)),
    }
}

/// Whether anybody can read it: asks without any of the person's accounts.
fn is_public(dir: &Path, address: &str) -> bool {
    let github = ["git@github.com:", "ssh://git@github.com/"].iter().find_map(|p| address.strip_prefix(p));
    let address = match github {
        Some(path) => format!("https://github.com/{path}"),
        None if address.starts_with("https://") => address.into(),
        None => return false,
    };
    let mut c = Command::new("git");
    c.args(["-c", "credential.helper=", "ls-remote", "-q", "--", &address]);
    c.env("GIT_TERMINAL_PROMPT", "0").env("GIT_CONFIG_NOSYSTEM", "1").env("GIT_ASKPASS", "");
    c.env("GIT_CONFIG_GLOBAL", dir.join("none")).env("HOME", dir).env("USERPROFILE", dir);
    for v in ["SSH_ASKPASS", "GITHUB_TOKEN", "GH_TOKEN", "NETRC"] {
        c.env_remove(v);
    }
    c.current_dir(dir);
    matches!(run(c), Ok((0, ..)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses() {
        let ok = |s: &str| Place(s.into()).check().is_ok();
        for good in ["/home/me/copy", "rclone:drive:memory", "git:https://github.com/a/b", "git:git@github.com:a/b.git"]
        {
            assert!(ok(good), "{good}");
        }
        for bad in ["rclone:", "rclone:drive", "git:", "git:--upload-pack=x", "git:https://token@github.com/a/b"] {
            assert!(!ok(bad), "{bad}");
        }
    }
}
