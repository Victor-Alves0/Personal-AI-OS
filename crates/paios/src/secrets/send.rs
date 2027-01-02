//! Sends a request with the secret already in it, through the `curl` that
//! every system brings. The secret goes by its standard input, because any
//! program can see the arguments of another.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Some AIs give up on a call after a minute.
const LIMIT: u64 = 50;
/// More than this of an answer is not even read.
const MOST: u64 = 4 << 20;

pub struct Request {
    pub method: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<String>,
}

pub struct Reply {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
    /// There was more than what was read.
    pub cut: bool,
}

impl Reply {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
    }
}

/// The one of the system, before any other with that name.
fn curl() -> PathBuf {
    let own = if cfg!(windows) {
        let root = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
        Path::new(&root).join("System32").join("curl.exe")
    } else {
        "/usr/bin/curl".into()
    };
    if own.is_file() { own } else { "curl".into() }
}

fn quoted(out: &mut String, option: &str, value: &str) {
    out.push_str(option);
    out.push_str(" = \"");
    for c in value.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{b}' => out.push_str("\\v"),
            c => out.push(c),
        }
    }
    out.push_str("\"\n");
}

fn settings(r: &Request) -> String {
    let mut s = String::new();
    quoted(&mut s, "url", &r.url);
    match r.method.as_str() {
        "HEAD" => s.push_str("head\n"),
        "GET" if r.body.is_none() => {}
        m => quoted(&mut s, "request", m),
    }
    for (k, v) in &r.headers {
        // With `;`, an empty one is sent, and not left out.
        quoted(&mut s, "header", &if v.is_empty() { format!("{k};") } else { format!("{k}: {v}") });
    }
    // Do not wait for the other side to agree to receive it.
    quoted(&mut s, "header", "Expect:");
    match &r.body {
        Some(b) => quoted(&mut s, "data-raw", b),
        None if ["POST", "PUT", "PATCH"].contains(&r.method.as_str()) => quoted(&mut s, "data-raw", ""),
        None => {}
    }
    s
}

/// `curl` without any file of settings, which must be said first.
pub fn command() -> Command {
    let mut c = Command::new(curl());
    c.arg("--disable");
    // These would say whom to believe, or write down the keys of the connection.
    for v in ["CURL_HOME", "CURL_CA_BUNDLE", "SSL_CERT_FILE", "SSL_CERT_DIR", "SSLKEYLOGFILE", "CURL_SSL_BACKEND"] {
        c.env_remove(v);
    }
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000);
    c
}

pub fn send(r: &Request) -> Result<Reply, String> {
    let mut c = command();
    // Without following to other addresses, which would receive the secret too.
    c.args(["--silent", "--show-error", "--include", "--globoff", "--path-as-is"]);
    c.args(["--proto", "=http,https", "--noproxy", "*", "--connect-timeout", "15", "--max-time", &LIMIT.to_string()]);
    c.args(["--config", "-"]);
    c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = c.spawn().map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => "curl is not installed, and it is what sends the request".into(),
        _ => format!("curl: {e}"),
    })?;
    let mut text = settings(r).into_bytes();
    let mut input = child.stdin.take().expect("piped");
    let fed = input.write_all(&text);
    paios_crypto::wipe(&mut text);
    drop(input);
    let mut errors = child.stderr.take().expect("piped");
    let errors = std::thread::spawn(move || {
        let mut all = String::new();
        let _ = errors.read_to_string(&mut all);
        all
    });
    let mut all = Vec::new();
    let read = child.stdout.take().expect("piped").take(MOST + 1).read_to_end(&mut all);
    let cut = all.len() as u64 > MOST;
    if cut {
        all.truncate(MOST as usize);
        let _ = child.kill();
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    let errors = errors.join().unwrap_or_default();
    if !cut && !status.success() {
        let line = errors.lines().next().unwrap_or("it did not say why").trim();
        return Err(format!("not sent, or no answer: {}", line.trim_start_matches("curl: ")));
    }
    fed.and(read.map(drop)).map_err(|e| format!("curl: {e}"))?;
    let (status, headers, body) = parse(&all).ok_or("the site gave an answer that makes no sense")?;
    Ok(Reply { status, headers, body, cut })
}

type Parts = (u16, Vec<(String, String)>, Vec<u8>);

fn parse(mut all: &[u8]) -> Option<Parts> {
    loop {
        let end = all.windows(4).position(|w| w == b"\r\n\r\n")?;
        let head = String::from_utf8_lossy(&all[..end]).into_owned();
        all = &all[end + 4..];
        let mut lines = head.split("\r\n");
        let status: u16 = lines.next()?.split(' ').nth(1)?.parse().ok()?;
        // Only "go on".
        if (100..200).contains(&status) {
            continue;
        }
        let header = |l: &str| l.split_once(':').map(|(k, v)| (k.to_ascii_lowercase(), v.trim().to_string()));
        return Some((status, lines.filter_map(header).collect(), all.to_vec()));
    }
}

/// Runs a command that receives secrets in its environment. What it writes
/// goes through `clean`.
pub fn run(command: &[String], env: &[(String, String)], clean: impl Fn(&str) -> String + Sync) -> Result<i32, String> {
    let (program, arguments) = command.split_first().ok_or("which command?")?;
    let mut c = Command::new(program);
    c.args(arguments).envs(env.iter().map(|(k, v)| (k, v)));
    c.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = c.spawn().map_err(|e| format!("{program}: {e}"))?;
    let (out, err) = (child.stdout.take().expect("piped"), child.stderr.take().expect("piped"));
    std::thread::scope(|s| {
        s.spawn(|| pass(err, std::io::stderr(), &clean));
        pass(out, std::io::stdout(), &clean);
    });
    let status = child.wait().map_err(|e| e.to_string())?;
    Ok(status.code().unwrap_or(1))
}

/// A line at a time, for a secret never to be cut in two.
fn pass(from: impl Read, mut to: impl Write, clean: &impl Fn(&str) -> String) {
    use std::io::BufRead;
    let mut from = std::io::BufReader::new(from);
    let mut line = Vec::new();
    while let Ok(1..) = from.read_until(b'\n', &mut line) {
        let done = match std::str::from_utf8(&line) {
            Ok(t) => to.write_all(clean(t).as_bytes()),
            Err(_) => to.write_all(clean(&String::from_utf8_lossy(&line)).as_bytes()),
        };
        line.clear();
        if done.and_then(|()| to.flush()).is_err() {
            return;
        }
    }
}

/// A moment that counts the time the computer spent asleep.
#[derive(Clone, Copy)]
pub struct Until(Instant, std::time::SystemTime, Duration);

impl Until {
    pub fn new(time: Duration) -> Until {
        Until(Instant::now(), std::time::SystemTime::now(), time)
    }
    pub fn holds(&self) -> bool {
        self.0.elapsed().max(self.1.elapsed().unwrap_or_default()) < self.2
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_curl_reads_and_gives() {
        let r = Request {
            method: "POST".into(),
            url: "https://a.b/?c={d}".into(),
            headers: vec![("X".into(), "a\"b\\".into()), ("Y".into(), String::new())],
            body: Some("@file\n\"q\"".into()),
        };
        let s = settings(&r);
        assert_eq!(
            s,
            "url = \"https://a.b/?c={d}\"\nrequest = \"POST\"\nheader = \"X: a\\\"b\\\\\"\nheader = \"Y;\"\n\
             header = \"Expect:\"\ndata-raw = \"@file\\n\\\"q\\\"\"\n"
        );
        let (status, headers, body) =
            parse(b"HTTP/1.1 100 Continue\r\n\r\nHTTP/2 404 \r\nContent-Type: a: b\r\n\r\nx\r\n\r\ny").unwrap();
        assert_eq!((status, &headers[0].1[..], &body[..]), (404, "a: b", &b"x\r\n\r\ny"[..]));
        assert!(parse(b"nonsense").is_none());
    }
}
