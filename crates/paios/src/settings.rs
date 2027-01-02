//! Choices of this computer, kept outside the vault.

use crate::args::duration;
use crate::remote::Place;
use crate::session::Limits;
use paios_core::Aging;
use paios_core::json::{Json, object};
use paios_vault::Retention;
use std::path::Path;
use std::time::Duration;

const FILE: &str = "settings.json";

/// Whole seconds, as they are handed to the process of the vault.
pub const NEVER: Duration = Duration::from_secs(u64::MAX);

/// `15m`, `8h`, `2d` or `never`.
pub fn limit(s: &str) -> Result<Duration, String> {
    if s == "never" { Ok(NEVER) } else { duration(s) }
}

pub struct Settings {
    pub idle: String,
    pub max: String,
    /// How many daily, weekly and monthly versions the copies keep.
    pub versions: String,
    /// Places that receive an encrypted copy.
    pub copies: Vec<Place>,
    /// How often some of them are updated, when the person chose it.
    pub every: Vec<(Place, String)>,
    /// Of the screens. Empty is the one of the browser.
    pub language: String,
    /// How long the record of a session is kept.
    pub sessions: String,
    /// Whether every AI is told the profile: `on` or `off`.
    pub profile: String,
    /// What the search does with old notes: `less`, `hide` or `off`.
    pub aging: String,
    /// After how long a note is old.
    pub old: String,
    /// How long the window that asks for the password waits.
    pub window: String,
    /// Whether the search also goes by meaning, with a model that is
    /// downloaded: `on` or `off`.
    pub meaning: String,
}

impl Settings {
    pub fn load(dir: &Path) -> Result<Settings, String> {
        let path = dir.join(FILE);
        let j = match std::fs::read_to_string(&path) {
            Ok(t) => Json::parse(&t).map_err(|e| format!("{}: {e}", path.display()))?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Json::Null,
            Err(e) => return Err(e.to_string()),
        };
        let get = |k: &str, default: &str| j.get(k).and_then(Json::str).unwrap_or(default).to_string();
        let copies = j.get("copies").and_then(Json::arr).unwrap_or(&[]);
        let copies = copies.iter().filter_map(|c| c.str().map(|c| Place(c.into()))).collect();
        let every = j.get("every").and_then(Json::obj).unwrap_or(&[]);
        let every = every.iter().filter_map(|(p, t)| Some((Place(p.clone()), t.str()?.into()))).collect();
        Ok(Settings {
            idle: get("idle", "15m"),
            max: get("max", "8h"),
            versions: get("versions", "7/4/12"),
            copies,
            every,
            language: get("language", ""),
            sessions: get("sessions", "90d"),
            profile: get("profile", "on"),
            aging: get("aging", "less").replace("on", "less"),
            old: get("old", "30d"),
            window: get("window", "2m"),
            meaning: get("meaning", "off"),
        })
    }

    pub fn save(&self, dir: &Path) -> Result<(), String> {
        self.limits()?;
        self.retention()?;
        self.sessions()?;
        self.profile()?;
        self.aging()?;
        self.window()?;
        self.meaning()?;
        let copies = Json::Arr(self.copies.iter().map(|c| c.0.as_str().into()).collect());
        let kept = self.every.iter().filter(|(p, _)| self.copies.contains(p));
        let every = Json::Obj(kept.map(|(p, t)| (p.0.clone(), t.as_str().into())).collect());
        let j = object([
            ("idle", self.idle.as_str().into()),
            ("max", self.max.as_str().into()),
            ("versions", self.versions.as_str().into()),
            ("copies", copies),
            ("every", every),
            ("language", self.language.as_str().into()),
            ("sessions", self.sessions.as_str().into()),
            ("profile", self.profile.as_str().into()),
            ("aging", self.aging.as_str().into()),
            ("old", self.old.as_str().into()),
            ("window", self.window.as_str().into()),
            ("meaning", self.meaning.as_str().into()),
        ]);
        paios_vault::replace_file(&dir.join(FILE), j.to_string().as_bytes()).map_err(|e| e.to_string())
    }

    /// How often a place outside this computer is updated by itself.
    pub fn every<'a>(&'a self, place: &Place) -> &'a str {
        self.every.iter().find(|(p, _)| p == place).map_or(place.interval(), |(_, t)| t)
    }

    pub fn set_every(&mut self, place: &Place, time: &str) -> Result<(), String> {
        if !place.is_remote() {
            return Err("a folder is always updated at once".into());
        }
        if limit(time)?.as_secs() < 600 {
            return Err("use 10m or more, or never for only when the vault opens and closes".into());
        }
        self.every.retain(|(p, _)| p != place);
        self.every.push((place.clone(), time.into()));
        Ok(())
    }

    pub fn retention(&self) -> Result<Retention, String> {
        if self.versions == "off" {
            return Ok(Retention::NONE);
        }
        let parts: Option<Vec<usize>> =
            self.versions.split('/').map(|n| n.parse().ok().filter(|n| *n < 1000)).collect();
        match parts.as_deref() {
            Some([days, weeks, months]) if days + weeks + months > 0 => {
                Ok(Retention { days: *days, weeks: *weeks, months: *months })
            }
            _ => Err(format!("bad versions {}, use DAYS/WEEKS/MONTHS, like 7/4/12, or off", self.versions)),
        }
    }

    /// Nothing means that sessions are not recorded.
    pub fn sessions(&self) -> Result<Option<Duration>, String> {
        if self.sessions == "off" { Ok(None) } else { limit(&self.sessions).map(Some) }
    }

    pub fn profile(&self) -> Result<bool, String> {
        match self.profile.as_str() {
            "on" => Ok(true),
            "off" => Ok(false),
            other => Err(format!("bad profile {other}, use on or off")),
        }
    }

    pub fn meaning(&self) -> Result<bool, String> {
        match self.meaning.as_str() {
            "on" => Ok(true),
            "off" => Ok(false),
            other => Err(format!("bad meaning {other}, use on or off")),
        }
    }

    pub fn aging(&self) -> Result<Aging, String> {
        let time = duration(&self.old)?.as_secs();
        if time < 86400 {
            return Err("a note is old after 1d or more".into());
        }
        match self.aging.as_str() {
            "less" | "on" => Ok(Aging::Less(time)),
            "hide" => Ok(Aging::Hide(time)),
            "off" => Ok(Aging::Nothing),
            other => Err(format!("bad aging {other}, use less, hide or off")),
        }
    }

    /// Nothing means that no window is shown.
    pub fn window(&self) -> Result<Option<Duration>, String> {
        if self.window == "off" {
            return Ok(None);
        }
        let most = Duration::from_secs(600);
        let time = duration(&self.window)?;
        if (1..=most.as_secs()).contains(&time.as_secs()) {
            Ok(Some(time))
        } else {
            Err("the window waits up to 10m, or off".into())
        }
    }

    pub fn limits(&self) -> Result<Limits, String> {
        Ok(Limits { idle: limit(&self.idle)?, total: limit(&self.max)? })
    }
}

impl std::fmt::Display for Settings {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let Settings { idle, max, versions, sessions, profile, aging, old, window, meaning, .. } = self;
        write!(f, "idle {idle}\nmax {max}\nversions {versions}\nsessions {sessions}\n")?;
        write!(f, "profile {profile}\naging {aging}\nold {old}\nwindow {window}\nmeaning {meaning}")
    }
}
