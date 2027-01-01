//! Which AIs are connected, and what each one may do.
//!
//! Kept on this machine, outside the vault, because a program installed here
//! says nothing about the other computers.

use paios_core::Access;
use paios_core::json::{Json, object};
use std::path::{Path, PathBuf};

/// What a client may ask for. Locking, importing and exporting belong to the
/// person.
pub const OPERATIONS: [&str; 5] = ["remember", "search", "read", "query", "forget"];

pub struct Clients {
    path: PathBuf,
    pub list: Vec<Access>,
}

pub fn valid_name(name: &str) -> bool {
    (1..=32).contains(&name.len())
        && name != "owner"
        && name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

impl Clients {
    /// `dir` is the vault's private folder on this machine.
    pub fn load(dir: &Path) -> Result<Clients, String> {
        let path = dir.join("clients.json");
        let text = match std::fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Clients { path, list: Vec::new() }),
            Err(e) => return Err(e.to_string()),
        };
        let list = Json::parse(&text).ok().and_then(|j| j.obj()?.iter().map(read).collect::<Option<Vec<_>>>());
        // Guessing permissions would be worse than refusing.
        let list = list.ok_or_else(|| format!("{} is damaged", path.display()))?;
        Ok(Clients { path, list })
    }

    pub fn get(&self, name: &str) -> Option<&Access> {
        self.list.iter().find(|a| a.name == name)
    }

    pub fn set(&mut self, access: Access) -> Result<(), String> {
        self.list.retain(|a| a.name != access.name);
        self.list.push(access);
        self.list.sort_by(|a, b| a.name.cmp(&b.name));
        self.save()
    }

    pub fn remove(&mut self, name: &str) -> Result<bool, String> {
        let before = self.list.len();
        self.list.retain(|a| a.name != name);
        self.save()?;
        Ok(self.list.len() < before)
    }

    fn save(&self) -> Result<(), String> {
        let all = self.list.iter().map(|a| {
            let spaces =
                a.spaces.as_ref().map_or(Json::Null, |s| Json::Arr(s.iter().map(|s| s.as_str().into()).collect()));
            (a.name.clone(), object([("write", a.write.into()), ("private", a.private.into()), ("spaces", spaces)]))
        });
        let text = Json::Obj(all.collect()).to_string();
        paios_vault::replace_file(&self.path, text.as_bytes()).map_err(|e| e.to_string())
    }
}

fn read((name, j): &(String, Json)) -> Option<Access> {
    let spaces = match j.get("spaces")? {
        Json::Null => None,
        v => Some(v.arr()?.iter().map(|s| s.str().map(String::from)).collect::<Option<Vec<_>>>()?),
    };
    Some(Access { name: name.clone(), write: j.get("write")?.bool()?, private: j.get("private")?.bool()?, spaces })
}

/// Whether `new` allows anything that `old` does not.
pub fn widens(old: &Access, new: &Access) -> bool {
    let spaces = match (&old.spaces, &new.spaces) {
        (None, _) => false,
        (Some(_), None) => true,
        (Some(old), Some(new)) => new.iter().any(|s| !old.contains(s)),
    };
    spaces || (new.write && !old.write) || (new.private && !old.private)
}

pub fn describe(a: &Access) -> String {
    let spaces = match &a.spaces {
        None => "every space".into(),
        Some(s) => format!("only {}", s.join(", ")),
    };
    let write = if a.write { "reads and writes" } else { "only reads" };
    let private = if a.private { ", private notes included" } else { ", except private notes" };
    format!("{}: {write}, {spaces}{private}", a.name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_more_power_widens() {
        let a = |write, private, spaces: Option<&[&str]>| Access {
            name: "x".into(),
            write,
            private,
            spaces: spaces.map(|s| s.iter().map(|s| s.to_string()).collect()),
        };
        let base = a(true, false, None);
        assert!(!widens(&base, &a(false, false, Some(&["work"]))));
        assert!(!widens(&base, &base));
        assert!(widens(&base, &a(true, true, None)));
        let narrow = a(false, false, Some(&["work"]));
        assert!(widens(&narrow, &base));
        assert!(widens(&narrow, &a(false, false, Some(&["work", "home"]))));
        assert!(widens(&narrow, &a(true, false, Some(&["work"]))));
    }

    #[test]
    fn names() {
        assert!(valid_name("claude") && valid_name("my-ai-2"));
        for bad in ["", "owner", "A", "a b", "a/b", &"a".repeat(33)] {
            assert!(!valid_name(bad), "{bad}");
        }
    }
}
