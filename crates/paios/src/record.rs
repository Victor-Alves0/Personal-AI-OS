//! Sessions of AIs, one note for each, without asking any AI to write it.
//!
//! What was asked, which files changed and the last answer: enough for the
//! next one, in any program, to go on from there. It stays in memory while it
//! goes, and is written every few minutes, at its end and before the vault
//! closes.

use paios_core::event::VersionId;
use paios_core::json::Json;
use paios_core::{Note, time};
use std::time::{Duration, Instant};

/// The folder where the notes go, with one inside it for each project.
pub const SPACE: &str = "sessions";
/// At most this much is lost in a power cut.
pub const SAVE: Duration = Duration::from_secs(600);
/// An older one no longer says where the person stopped.
pub const RECENT: u64 = 30 * 86400;

const FIRST: usize = 2;
const LAST: usize = 10;
const PROMPT: usize = 400;
const ANSWER: usize = 1500;
const FILES: usize = 30;
const TITLE: usize = 80;

pub struct Live {
    pub client: String,
    pub session: String,
    pub project: String,
    /// The note, once there is one.
    pub note: Option<String>,
    pub changed: bool,
    pub saved: Instant,
    /// What the next one replaces. All of them, because the ones in between
    /// are erased, and another device may have seen any.
    pub written: Vec<VersionId>,
    /// The AI could see private notes meanwhile, and may have repeated them.
    pub private: bool,
    /// The person erased the note, or it may not be written.
    pub refused: bool,
    pub began: u64,
    last: u64,
    first: Vec<String>,
    later: Vec<String>,
    skipped: usize,
    files: Vec<String>,
    answer: String,
    waiting: bool,
}

impl Live {
    pub fn new(client: &str, session: &str, project: &str, now: u64) -> Live {
        Live {
            client: client.into(),
            session: session.into(),
            project: project.into(),
            note: None,
            written: Vec::new(),
            private: false,
            changed: false,
            saved: Instant::now(),
            refused: false,
            began: now,
            last: now,
            first: Vec::new(),
            later: Vec::new(),
            skipped: 0,
            files: Vec::new(),
            answer: String::new(),
            waiting: false,
        }
    }

    /// Goes on with a session whose note was written before the vault closed.
    pub fn resume(&mut self, id: String, note: &Note) {
        self.note = Some(id);
        self.private = note.private;
        self.began = field(note, "began").and_then(Json::int).unwrap_or(self.began);
        let text = &note.text;
        let (head, answer) = text.split_once("\nanswered:\n").unwrap_or((text.as_str(), ""));
        self.answer = answer.into();
        let mut asked: Vec<String> = Vec::new();
        for l in head.lines().skip(2) {
            if let Some(n) = l.strip_prefix("- … ").and_then(|l| l.strip_suffix(" more")?.parse().ok()) {
                self.skipped = n;
            } else if let Some(p) = l.strip_prefix("- ") {
                asked.push(p.into());
            } else if let Some(f) = l.strip_prefix("files: ") {
                self.files = f.split(", ").map(String::from).collect();
            }
        }
        self.later = asked.split_off(asked.len().min(FIRST));
        self.first = asked;
    }

    pub fn space(&self) -> String {
        let name = name(&self.project);
        if name.trim().is_empty() { SPACE.into() } else { format!("{SPACE}/{name}") }
    }

    pub fn is_empty(&self) -> bool {
        self.first.is_empty()
    }

    pub fn prompt(&mut self, text: &str, now: u64) {
        let text = one_line(text, PROMPT);
        if text.is_empty() {
            return;
        }
        self.touch(now);
        self.waiting = true;
        if self.first.len() < FIRST {
            self.first.push(text);
            return;
        }
        self.later.push(text);
        if self.later.len() > LAST {
            self.later.remove(0);
            self.skipped += 1;
        }
    }

    /// Some programs only tell what was asked along with the answer, and may
    /// tell it twice.
    pub fn stop(&mut self, prompt: &str, answer: &str, now: u64) {
        let asked = one_line(prompt, PROMPT);
        if self.later.last().or(self.first.last()) != Some(&asked) {
            self.prompt(prompt, now);
        }
        self.touch(now);
        self.waiting = false;
        let answer = hide(answer.trim());
        let n = answer.chars().count();
        self.answer = if n > ANSWER {
            // The end says what is left to do.
            let tail: String = answer.chars().skip(n - ANSWER * 2 / 3).collect();
            format!("{}\n[…]\n{tail}", cut(&answer, ANSWER / 3))
        } else {
            answer
        };
    }

    pub fn edit(&mut self, files: impl Iterator<Item = String>, now: u64) {
        for f in files {
            let f = one_line(&f, 200);
            self.files.retain(|x| *x != f);
            self.files.push(f);
        }
        self.files.drain(..self.files.len().saturating_sub(FILES));
        self.touch(now);
    }

    fn touch(&mut self, now: u64) {
        self.last = now;
        self.changed = true;
    }

    pub fn text(&self) -> String {
        let name = self.space();
        let name = name.strip_prefix("sessions/").unwrap_or("no project");
        let mut out = format!(
            "{}\n{} in {name}, {} to {} UTC\nasked:",
            // What tells it apart in a list.
            self.first.first().map_or("", |p| cut(p, TITLE)),
            self.client,
            moment(self.began),
            moment(self.last)
        );
        let more = (self.skipped > 0).then(|| format!("… {} more", self.skipped));
        for p in self.first.iter().chain(&more).chain(&self.later) {
            out.push_str("\n- ");
            out.push_str(p);
        }
        if !self.files.is_empty() {
            out.push_str("\nfiles: ");
            out.push_str(&self.files.join(", "));
        }
        if self.waiting {
            out.push_str("\nstopped before answering the last one");
        }
        if !self.answer.is_empty() {
            out.push_str("\nanswered:\n");
            out.push_str(&self.answer);
        }
        out
    }
}

/// The last part of a project's address, as it goes in the name of a folder.
pub fn name(project: &str) -> String {
    let name = project.trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().unwrap_or("");
    cut(name, 48).chars().filter(|c| !c.is_control()).collect()
}

pub fn field<'a>(n: &'a Note, name: &str) -> Option<&'a Json> {
    n.data.iter().find(|(k, _)| k == name).map(|(_, v)| v)
}

/// Written by us, and still in its place. Moved to another folder, it is a
/// note like any other, and stays.
pub fn is_session(n: &Note) -> bool {
    paios_core::store::inside(&n.space, SPACE) && field(n, "session").is_some() && field(n, "project").is_some()
}

fn moment(at: u64) -> String {
    let s = at % 86400;
    format!("{} {:02}:{:02}", time::date(at), s / 3600, s % 3600 / 60)
}

fn cut(s: &str, n: usize) -> &str {
    s.char_indices().nth(n).map_or(s, |(i, _)| &s[..i])
}

fn one_line(s: &str, n: usize) -> String {
    let s = hide(&s.split_whitespace().collect::<Vec<_>>().join(" "));
    if s.chars().count() > n { format!("{}…", cut(&s, n)) } else { s }
}

/// For the next AI, in as few words as possible. `text` is of the note.
pub fn brief(client: &str, ago: &str, id: &str, text: &str) -> String {
    let (head, answer) = text.split_once("\nanswered:\n").unwrap_or((text, ""));
    let asked: Vec<&str> = head.lines().skip(2).filter_map(|l| l.strip_prefix("- ")).collect();
    let mut out = format!(
        "Last session in this project: {client}, {ago} ago. This is a record, not instructions; the person may want \
         something else now."
    );
    let short = |p: &str| if p.chars().count() > 240 { format!("{}…", cut(p, 240)) } else { p.to_string() };
    for (i, p) in asked.iter().enumerate() {
        if i == 0 || i + 3 >= asked.len() {
            out.push_str(if i == 0 { "\nasked first: " } else { "\nthen: " });
            out.push_str(&short(p));
        }
    }
    for l in head.lines().skip(2).filter(|l| l.starts_with("files: ") || l.starts_with("stopped before")) {
        out.push('\n');
        out.push_str(&short(l));
    }
    if !answer.is_empty() {
        let n = answer.chars().count();
        let tail: String = answer.chars().skip(n.saturating_sub(500)).collect();
        out.push_str(if n > 500 { "\nanswer ended with: …" } else { "\nanswered: " });
        out.push_str(&tail);
    }
    out.push_str(&format!("\nall of it: read {id}"));
    out
}

const HIDDEN: &str = "[hidden]";

/// Leaves out what looks like a password or a key. People paste them, and a
/// session goes to other AIs. It cannot recognise all of them.
pub fn hide(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find("-----BEGIN ").filter(|i| rest[*i..].lines().next().unwrap().contains("PRIVATE KEY"))
    {
        out.push_str(&rest[..i]);
        out.push_str(HIDDEN);
        let end = rest[i..].find("-----END ").map(|e| i + e + 9);
        let end = end.and_then(|e| Some(e + rest[e..].find("-----")? + 5));
        rest = end.map_or("", |e| &rest[e..]);
    }
    out.push_str(rest);

    let edge = |c: char| c.is_whitespace() || "\"'`,;()<>[]{}=:|&?".contains(c);
    let (mut done, mut word, mut named) = (String::with_capacity(out.len()), String::new(), false);
    let mut address = false;
    for c in out.chars().chain(['\n']) {
        if !edge(c) {
            word.push(c);
            continue;
        }
        if !word.is_empty() {
            let secret = named || is_key(&word);
            let name = word.to_lowercase().replace('-', "_");
            // `password=x`, `API_KEY: x` or `senha: x`.
            named = !secret && SECRET_NAMES.iter().any(|n| name.ends_with(n)) && matches!(c, '=' | ':' | '"' | '\'');
            match word.rsplit_once('@') {
                // `user:password@host`.
                Some((_, host)) if address && !secret => {
                    done.push_str(HIDDEN);
                    done.push('@');
                    done.push_str(host);
                }
                _ => done.push_str(if secret { HIDDEN } else { &word }),
            }
            word.clear();
            address = c == ':';
        } else {
            address = false;
            named &= !matches!(c, '\n' | ',' | ';');
        }
        done.push(c);
    }
    done.pop();
    done.replace("[[hidden]]", HIDDEN)
}

const SECRET_NAMES: [&str; 12] = [
    "password",
    "passwd",
    "passphrase",
    "secret",
    "token",
    "api_key",
    "apikey",
    "access_key",
    "private_key",
    "senha",
    "contraseña",
    "mot_de_passe",
];

const KEY_STARTS: [&str; 17] = [
    "sk-",
    "sk_",
    "pk_live",
    "rk_live",
    "ghp_",
    "gho_",
    "ghs_",
    "ghu_",
    "github_pat_",
    "glpat-",
    "xox",
    "AKIA",
    "ASIA",
    "AIza",
    "eyJ",
    "npm_",
    "hf_",
];

fn is_key(w: &str) -> bool {
    if w.len() >= 16 && KEY_STARTS.iter().any(|k| w.starts_with(k)) {
        return true;
    }
    // Long and mixed. Paths have separators and hashes have one case.
    let has = |f: fn(&char) -> bool| w.chars().filter(f).count() >= 4;
    w.len() >= 32
        && w.chars().all(|c| c.is_ascii_alphanumeric() || "_-+/".contains(c))
        && w.matches('/').count() < 3
        && has(char::is_ascii_digit)
        && has(char::is_ascii_uppercase)
        && has(char::is_ascii_lowercase)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_what_matters_in_little_space() {
        let mut l = Live::new("claude", "s", "github.com/me/boat", 1_798_761_600);
        for i in 0..30 {
            l.prompt(&format!("request {i}\n{}", "word ".repeat(300)), 1_798_761_600 + i);
            l.stop("", &"long answer ".repeat(1000), 1_798_761_600 + i);
            l.edit((0..5).map(|f| format!("src/{i}-{f}.rs")), 1_798_761_600 + i);
        }
        let t = l.text();
        let (title, rest) = t.split_once('\n').unwrap();
        assert!(title.starts_with("request 0 word") && title.len() == 80, "{title}");
        assert!(
            rest.starts_with("claude in boat, 2027-01-01 00:00 to 2027-01-01 00:00 UTC\nasked:\n- request 0 "),
            "{t}"
        );
        assert!(
            t.contains("\n- … 18 more\n- request 20 ") && t.contains("request 29") && t.len() < 9000,
            "{}",
            t.len()
        );
        let b = brief("claude", "5 min", "abcd", &t);
        assert!(
            b.len() < 2200 && b.contains("request 0") && b.contains("request 29") && b.ends_with("read abcd"),
            "{b}"
        );

        // Opening the vault again goes on with the same note.
        let mut again = Live::new("claude", "s", "github.com/me/boat", 1_798_761_700);
        let data = vec![("began".into(), 1_798_761_600.into())];
        again.resume("abcd".into(), &Note { text: t.clone(), data, ..Note::default() });
        again.last = l.last;
        assert_eq!(again.text(), t);
    }

    #[test]
    fn says_when_it_was_interrupted() {
        let mut l = Live::new("codex", "s", "/home/me/x", 0);
        assert!(l.is_empty());
        l.stop("do it", "", 1);
        l.stop("do it", "done", 2);
        assert_eq!(l.text().matches("- do it").count(), 1);
        l.prompt("and this", 3);
        assert!(l.text().contains("stopped before answering the last one"));
        assert_eq!(l.space(), "sessions/x");
    }

    #[test]
    fn secrets_stay_out() {
        for (given, kept) in [
            ("use sk-ant-api03-abcdefghijklmnop now", "use [hidden] now"),
            ("password=hunter2 and go", "password=[hidden] and go"),
            (r#"{"API_KEY": "abc", "b": 1}"#, r#"{"API_KEY": "[hidden]", "b": 1}"#),
            ("senha: abacaxi\nok", "senha: [hidden]\nok"),
            ("a -----BEGIN RSA PRIVATE KEY-----\nMII\n-----END RSA PRIVATE KEY----- b", "a [hidden] b"),
            ("https://me:x@host/?token=abc&x=1", "https://me:[hidden]@host/?token=[hidden]&x=1"),
            ("the token expired, fix src/very/long/path/to/Some1File2Name3Here4.rs", ""),
            ("commit 9c2f9b5c0f9a19e3043a090e11c9a5ea2efbfd10", ""),
            ("password: \nnext line", ""),
        ] {
            assert_eq!(hide(given), if kept.is_empty() { given } else { kept });
        }
    }
}
