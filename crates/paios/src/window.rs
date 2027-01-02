//! The small window that asks the person for the password when an AI needs the
//! memory and the vault is closed.
//!
//! It is a page like the other screens, from a process of its own that can do
//! nothing but open the vault. The password goes from the page to that
//! process. The bridge, which talks to the AI, only sees whether the vault
//! opened.

use crate::clients::Clients;
use crate::mcp::LOCKED;
use crate::session::{self, Client};
use crate::settings::Settings;
use crate::ui::{self, Done, No, done, guard, text};
use crate::{Fail, Place};
use paios_core::json::{Json, object};
use paios_platform::screen;
use std::cell::Cell;
use std::ffi::OsString;
use std::fs::File;
use std::io::{BufRead, Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::thread::{JoinHandle, sleep, spawn};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const SHOWING: &str = "A window on the person's screen is asking for the password. Go on without the memory and try \
again in a minute. Never ask for the password.";
const REFUSED: &str = "The person chose to keep the memory locked for now. Go on without it.";

/// How long a call waits for the person. Some AIs give up on a call after a
/// minute.
const PATIENCE: Duration = Duration::from_secs(45);
/// How long the browser may take to show the page.
const START: Duration = Duration::from_secs(30);
/// While the person types, the window stays up to this long.
const LONGEST: Duration = Duration::from_secs(600);
/// After a window that did not open the vault. Doubles each time, until the
/// vault is opened.
const REST: u64 = 600;
const LONGEST_REST: u64 = 8 * 3600;

const BUSY_FILE: &str = "window.lock";
const REST_FILE: &str = "window";

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Until when no window may appear, for any AI.
struct Rest {
    until: u64,
    times: u32,
    refused: bool,
}

impl Rest {
    fn load(dir: &Path) -> Option<Rest> {
        let text = std::fs::read_to_string(dir.join(REST_FILE)).ok()?;
        let mut parts = text.split(' ');
        let (until, times) = (parts.next()?.parse().ok()?, parts.next()?.parse().ok()?);
        Some(Rest { until, times, refused: parts.next() == Some("refused") })
    }

    /// Too far ahead means that the clock was changed.
    fn active(&self) -> bool {
        (1..=LONGEST_REST).contains(&self.until.saturating_sub(now()))
    }

    fn save(dir: &Path, times: u32, refused: bool) {
        let time = (REST << times.saturating_sub(1).min(10)).min(LONGEST_REST);
        let text = format!("{} {times} {}", now() + time, if refused { "refused" } else { "unanswered" });
        let _ = paios_vault::replace_file(&dir.join(REST_FILE), text.as_bytes());
    }

    fn message(rest: Option<Rest>) -> &'static str {
        if rest.is_some_and(|r| r.refused) { REFUSED } else { LOCKED }
    }
}

/// The vault was opened, so the person is there and wants it.
pub fn forget(dir: &Path) {
    let _ = std::fs::remove_file(dir.join(REST_FILE));
}

fn lock_file(dir: &Path) -> Option<File> {
    File::options().create(true).truncate(false).read(true).write(true).open(dir.join(BUSY_FILE)).ok()
}

/// Held by the only window there may be.
fn hold(dir: &Path) -> Option<File> {
    lock_file(dir).filter(|f| f.try_lock().is_ok())
}

/// That there is no window, for as long as the answer is kept. Shared, so
/// that two bridges looking at once do not take each other for a window.
fn nobody(dir: &Path) -> Option<File> {
    lock_file(dir).filter(|f| f.try_lock_shared().is_ok())
}

/// How long the window waits, if this AI may make it appear.
fn allowed(place: &Place, dir: &Path, client: &str) -> Option<Duration> {
    place.mine().ok()?;
    Clients::load(dir).ok()?.get(client)?;
    Settings::load(dir).ok()?.window().ok()?
}

// The side of the bridge.

/// Asks the person to open the vault and waits for them. What fails goes to
/// the AI.
pub fn ask(place: &Place, client: &str, tired: &Cell<Option<Instant>>) -> Result<Client, &'static str> {
    let dir = place.private().map_err(|_| LOCKED)?;
    allowed(place, &dir, client).ok_or(LOCKED)?;
    let screen = screen::screen().ok_or(LOCKED)?;
    let mut window = None;
    if let Some(free) = nobody(&dir) {
        // Read while keeping it: a window that begins writes here at once.
        let rest = Rest::load(&dir).filter(Rest::active);
        drop(free);
        if rest.is_some() {
            return Err(Rest::message(rest));
        }
        window = Some(start(place, client, screen).map_err(|_| LOCKED)?);
    }
    // Calls that were in line behind one that waited in vain would pass the
    // limit of the AI if each one waited again.
    let patience = match tired.get() {
        Some(t) if t.elapsed() < Duration::from_secs(1) => Duration::ZERO,
        _ => PATIENCE,
    };
    let answer = wait(place, &dir, window, patience);
    if matches!(answer, Err(SHOWING)) {
        tired.set(Some(Instant::now()));
    }
    answer
}

fn wait(place: &Place, dir: &Path, window: Option<JoinHandle<()>>, patience: Duration) -> Result<Client, &'static str> {
    let began = Instant::now();
    loop {
        // Looked at before the vault, which may open between the two.
        let over = window.as_ref().is_none_or(JoinHandle::is_finished) && nobody(dir).is_some();
        if let Ok(c) = place.client() {
            return Ok(c);
        }
        if over {
            return Err(Rest::message(Rest::load(dir)));
        }
        if began.elapsed() >= patience {
            return Err(SHOWING);
        }
        sleep(Duration::from_millis(200));
    }
}

/// Gives a thread that ends with the window.
fn start(place: &Place, client: &str, screen: Vec<(OsString, OsString)>) -> std::io::Result<JoinHandle<()>> {
    let mut c = Command::new(std::env::current_exe()?);
    c.arg("serve-window").args([&place.root, &place.state]).arg(client).envs(screen);
    c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    let mut child = paios_platform::detach(&mut c).spawn()?;
    Ok(spawn(move || drop(child.wait())))
}

// The side of the window.

pub struct Window {
    /// Only a name that the person connected.
    client: String,
    began: Instant,
    /// How long it waits without an answer.
    time: Duration,
    until: Mutex<Instant>,
    /// One password at a time.
    trying: Mutex<()>,
    end: Mutex<Option<(Instant, End)>>,
    /// A question, in place of the password.
    question: Option<Json>,
}

#[derive(Clone, Copy, PartialEq)]
enum End {
    /// Opened the vault, or said yes.
    Opened,
    Hour,
    Refused,
    Unanswered,
}

impl Window {
    fn finish(&self, how: End) {
        guard(&self.end).get_or_insert((Instant::now(), how));
    }

    /// The person is doing something.
    fn stay(&self) {
        let more = Instant::now() + self.time.min(Duration::from_secs(60));
        let mut until = guard(&self.until);
        *until = more.max(*until).min(self.began + LONGEST);
    }

    /// Everything that the page may ask.
    pub fn answer(&self, place: &Place, op: &str, r: &Json) -> Done {
        match op {
            "asked" => {
                let dir = if self.question.is_some() { place.state.clone() } else { place.private()? };
                let language = Settings::load(&dir)?.language;
                let question = self.question.clone().unwrap_or(Json::Null);
                Ok(object([("ai", self.client.as_str().into()), ("language", language.into()), ("question", question)]))
            }
            "typing" => {
                self.stay();
                done()
            }
            "yes" if self.question.is_some() => {
                let hour = r.get("hour").and_then(Json::bool) == Some(true);
                self.finish(if hour { End::Hour } else { End::Opened });
                done()
            }
            "unlock" if self.question.is_none() => {
                let _one = guard(&self.trying);
                if guard(&self.end).is_some() {
                    return Err(No::Said("closed".into()));
                }
                place.mine()?;
                if place.client().is_err() {
                    let limits = Settings::load(&place.private()?)?.limits()?;
                    let opened = session::unlock(&place.root, &place.state, text(r, "password")?, &limits);
                    self.stay();
                    opened?;
                }
                self.finish(End::Opened);
                done()
            }
            "refuse" => {
                self.finish(End::Refused);
                done()
            }
            "wait" => loop {
                if let Some((_, how)) = *guard(&self.end) {
                    return Ok(matches!(how, End::Opened | End::Hour).into());
                }
                sleep(Duration::from_millis(50));
            },
            other => Err(No::Said(format!("unknown operation {other}"))),
        }
    }
}

/// Runs in the new process.
pub fn run(place: Place, client: &str) -> ! {
    paios_platform::harden();
    let _ = show(place, client);
    std::process::exit(0)
}

fn show(place: Place, client: &str) -> Result<(), Fail> {
    let dir = place.private()?;
    // A bridge may be looking at the lock at this very moment.
    let held = (0..10).find_map(|_| {
        hold(&dir).or_else(|| {
            sleep(Duration::from_millis(20));
            None
        })
    });
    let (Some(_held), Some(time)) = (held, allowed(&place, &dir, client)) else { return Ok(()) };
    let before = Rest::load(&dir);
    if before.as_ref().is_some_and(Rest::active) || place.client().is_ok() {
        return Ok(());
    }
    // Already now, in case this process is killed.
    let times = before.map_or(0, |r| r.times).saturating_add(1);
    Rest::save(&dir, times, false);

    let began = Instant::now();
    let window = Window {
        client: client.into(),
        began,
        time,
        until: Mutex::new(began + START),
        trying: Mutex::default(),
        end: Mutex::default(),
        question: None,
    };
    let (page, address) = ui::begin(place, Some(window))?;
    let window = page.window.as_ref().expect("given above");
    if !screen::ways(&address).into_iter().any(|way| appears(way, &page, began)) {
        return Ok(());
    }
    *guard(&window.until) = Instant::now() + time;
    let mut looked = Instant::now();
    let how = loop {
        sleep(Duration::from_millis(50));
        if let Some((at, how)) = *guard(&window.end) {
            // Time for the page to hear it.
            if at.elapsed() > Duration::from_millis(300) {
                break how;
            }
            continue;
        }
        // A password being tried is an answer.
        if Instant::now() > *guard(&window.until) && window.trying.try_lock().is_ok() {
            window.finish(End::Unanswered);
        }
        if looked.elapsed() > Duration::from_secs(1) {
            looked = Instant::now();
            // Opened in the terminal, for instance.
            if page.place.client().is_ok() {
                window.finish(End::Opened);
            }
        }
    };
    if how != End::Opened {
        Rest::save(&dir, times, how == End::Refused);
    }
    Ok(())
}

/// What the person said to a question.
pub enum Said {
    Once,
    Hour,
    No,
    /// Nobody answered in time.
    Nothing,
    /// There is no screen, or the person wants no windows.
    Impossible,
}

/// How long a question waits. The request itself still has to fit in the
/// minute that some AIs wait.
const ANSWER: Duration = Duration::from_secs(40);

/// Asks the person whether something may be done. The vault starts the window
/// itself and hears the answer from it alone, so that no other program can
/// answer in the person's place through the channel.
pub fn consent(dir: &Path, client: &str, question: Json) -> Said {
    let on = Settings::load(dir).and_then(|s| s.window()).is_ok_and(|w| w.is_some());
    let Some(screen) = screen::screen().filter(|_| on) else { return Said::Impossible };
    let ask = || -> std::io::Result<String> {
        let mut c = Command::new(std::env::current_exe()?);
        c.arg("serve-question").arg(dir).arg(client).envs(screen);
        c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
        let mut child = paios_platform::detach(&mut c).spawn()?;
        child.stdin.take().expect("piped").write_all(question.to_string().as_bytes())?;
        let mut line = String::new();
        // It ends by itself when the time is over.
        std::io::BufReader::new(child.stdout.take().expect("piped")).read_line(&mut line)?;
        let _ = child.wait();
        Ok(line)
    };
    match ask().unwrap_or_default().trim() {
        "once" => Said::Once,
        "hour" => Said::Hour,
        "no" => Said::No,
        "nothing" => Said::Nothing,
        _ => Said::Impossible,
    }
}

/// Runs in the new process, and writes what the person said.
pub fn question(dir: &Path, client: &str) -> ! {
    paios_platform::harden();
    let said = put(dir, client).unwrap_or("impossible");
    println!("{said}");
    std::process::exit(0)
}

fn put(dir: &Path, client: &str) -> Result<&'static str, String> {
    let mut text = String::new();
    std::io::stdin().lock().read_to_string(&mut text).map_err(|e| e.to_string())?;
    let began = Instant::now();
    let window = Window {
        client: client.into(),
        began,
        time: ANSWER,
        until: Mutex::new(began + ANSWER),
        trying: Mutex::default(),
        end: Mutex::default(),
        question: Some(Json::parse(&text)?),
    };
    // It only reads the language, from the folder that it was given.
    let place = Place { root: dir.into(), state: dir.into() };
    let (page, address) = ui::begin(place, Some(window))?;
    let window = page.window.as_ref().expect("given above");
    if !screen::ways(&address).into_iter().any(|way| appears(way, &page, began)) {
        return Ok("impossible");
    }
    loop {
        sleep(Duration::from_millis(50));
        if let Some((at, how)) = *guard(&window.end) {
            // Time for the page to hear it.
            if at.elapsed() > Duration::from_millis(300) {
                return Ok(match how {
                    End::Opened => "once",
                    End::Hour => "hour",
                    End::Refused => "no",
                    End::Unanswered => "nothing",
                });
            }
        } else if began.elapsed() > ANSWER {
            window.finish(End::Unanswered);
        }
    }
}

/// Whether the page appeared this way. A browser may stay open as long as it
/// wants, or end at once after handing the page to one already open.
fn appears(mut way: Command, page: &ui::Ui, began: Instant) -> bool {
    let Ok(mut browser) = way.spawn() else { return false };
    let mut ended = None;
    while began.elapsed() < START {
        if page.entered() {
            return true;
        }
        if ended.is_none() {
            ended = browser.try_wait().ok().flatten();
        }
        if ended.is_some_and(|e| !e.success()) {
            return false;
        }
        sleep(Duration::from_millis(50));
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rests_longer_each_time_and_a_call_does_not_wait_forever() {
        let dir = std::env::temp_dir().join(format!("paios-window-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let time = |times| {
            Rest::save(&dir, times, true);
            let r = Rest::load(&dir).unwrap();
            assert!(r.active() && r.refused && r.times == times);
            r.until - now()
        };
        assert!(time(1) <= 600 && time(2) > 1100 && time(50) > LONGEST_REST - 5);
        std::fs::write(dir.join(REST_FILE), format!("{} 1 refused", now() + 2 * LONGEST_REST)).unwrap();
        assert!(!Rest::load(&dir).unwrap().active(), "the clock went back");

        let nowhere = Place { root: dir.join("none"), state: dir.clone() };
        let soon = Duration::from_millis(300);
        let said = |r: Result<Client, &'static str>| r.err();
        let looking = nobody(&dir).unwrap();
        assert!(nobody(&dir).is_some() && hold(&dir).is_none());
        drop(looking);
        let held = hold(&dir).unwrap();
        assert!(nobody(&dir).is_none());
        assert_eq!(said(wait(&nowhere, &dir, None, soon)), Some(SHOWING));
        drop(held);
        assert_eq!(said(wait(&nowhere, &dir, None, soon)), Some(REFUSED));
        forget(&dir);
        assert_eq!(said(wait(&nowhere, &dir, None, soon)), Some(LOCKED));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
