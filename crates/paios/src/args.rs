//! Command line: a command, `--name value` options and free words.

use crate::Fail;
use paios_core::json::Json;
use std::time::Duration;

const FLAGS: [&str; 10] =
    ["free", "value", "all", "no-sessions", "print", "private", "count", "read-only", "off", "everywhere"];

pub struct Args {
    pub command: String,
    pub rest: Vec<String>,
    options: Vec<(String, String)>,
}

impl Args {
    pub fn parse(all: Vec<String>) -> Result<Args, String> {
        let mut a = Args { command: String::new(), rest: Vec::new(), options: Vec::new() };
        let mut it = all.into_iter();
        while let Some(w) = it.next() {
            if w == "--" {
                a.rest.extend(it.by_ref());
            } else if matches!(w.as_str(), "--help" | "-h") {
                a.command = "help".into();
                return Ok(a);
            } else if matches!(w.as_str(), "--version" | "-V") {
                a.command = "version".into();
                return Ok(a);
            } else if let Some(o) = w.strip_prefix("--") {
                let (name, value) = match o.split_once('=') {
                    Some((n, v)) => (n.to_string(), v.to_string()),
                    None if FLAGS.contains(&o) => (o.into(), String::new()),
                    None => (o.into(), it.next().ok_or_else(|| format!("{w} needs a value"))?),
                };
                a.options.push((name, value));
            } else if a.command.is_empty() {
                a.command = w;
            } else {
                a.rest.push(w);
            }
        }
        Ok(a)
    }

    pub fn all(&mut self, name: &str) -> Vec<String> {
        self.options.extract_if(.., |(n, _)| n == name).map(|(_, v)| v).collect()
    }
    /// The last one wins.
    pub fn one(&mut self, name: &str) -> Option<String> {
        self.all(name).pop()
    }
    pub fn flag(&mut self, name: &str) -> bool {
        self.one(name).is_some()
    }
    pub fn many(&mut self, name: &str) -> Json {
        Json::Arr(self.all(name).into_iter().map(Json::Str).collect())
    }

    pub fn numbers(&mut self, names: &[&str]) -> Result<Vec<(String, Json)>, Fail> {
        let mut out = Vec::new();
        for n in names {
            if let Some(v) = self.one(n) {
                let v: u32 = v.parse().map_err(|_| Fail::Usage(format!("--{n} takes a number")))?;
                out.push((n.to_string(), (v as u64).into()));
            }
        }
        Ok(out)
    }

    /// The free words, joined.
    pub fn text(&mut self) -> Result<String, Fail> {
        let t = std::mem::take(&mut self.rest).join(" ");
        if t.is_empty() { Err(Fail::Usage(format!("{} needs something after it", self.command))) } else { Ok(t) }
    }

    /// Whatever is left was not understood, and is better refused than ignored.
    pub fn end(&self) -> Result<(), Fail> {
        match (self.options.first(), self.rest.first()) {
            (Some((n, _)), _) => Err(Fail::Usage(format!("unknown option --{n}"))),
            (_, Some(w)) => Err(Fail::Usage(format!("unexpected {w}"))),
            _ => Ok(()),
        }
    }
}

/// `30s`, `15m`, `8h` or `2d`.
pub fn duration(s: &str) -> Result<Duration, String> {
    let bad = || format!("bad time {s}, use 30s, 15m, 8h or 2d");
    let unit = s.chars().last().ok_or_else(bad)?;
    let each = match unit {
        's' => 1,
        'm' => 60,
        'h' => 3600,
        'd' => 86400,
        _ => return Err(bad()),
    };
    let n: u64 = s[..s.len() - 1].parse().map_err(|_| bad())?;
    if n == 0 || n > 1_000_000 { Err(bad()) } else { Ok(Duration::from_secs(n * each)) }
}

/// `amount=12.5`. What looks like a number is a number.
pub fn data_field(s: &str) -> Result<(String, Json), String> {
    let (k, v) =
        s.split_once('=').filter(|(k, _)| !k.is_empty()).ok_or_else(|| format!("bad data {s}, use name=value"))?;
    let value = match Json::parse(v) {
        Ok(n @ (Json::Num(_) | Json::Bool(_))) => n,
        _ => v.into(),
    };
    Ok((k.into(), value))
}
