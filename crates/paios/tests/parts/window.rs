//! The window that asks for the password. Nothing appears on the screen of
//! whoever runs this: the browser is a script that only writes the address.

use super::*;

const SEARCH: &str =
    r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"search","arguments":{"text":"tea"}}}"#;
const TERMINAL: &str = "Ask the person to run `paios unlock` in their own terminal";

/// A computer with a screen and a browser.
pub struct Desk(pub Home);

impl Desk {
    pub fn new(name: &str) -> Desk {
        let h = Home::new(name);
        let (script, text) = if cfg!(windows) {
            ("browser.cmd", "@echo %~1>>\"%~dp0shown\"\r\n".to_string())
        } else {
            ("browser", format!("#!/bin/sh\necho \"$1\" >> '{}'\n", h.0.join("shown").display()))
        };
        std::fs::write(h.0.join(script), text).unwrap();
        #[cfg(unix)]
        std::fs::set_permissions(h.0.join(script), std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        h.ok("connect robot", "");
        h.ok("connect second", "");
        Desk(h)
    }

    pub fn command(&self, args: &[&str]) -> Command {
        let mut c = self.0.command(args);
        let browser = self.0.0.join(if cfg!(windows) { "browser.cmd" } else { "browser" });
        c.env_remove("SSH_CONNECTION").env("DISPLAY", ":none").env("BROWSER", browser);
        c
    }

    /// An AI searches for tea.
    fn search(&self, client: &str) -> String {
        let (code, out, err) = finish(self.command(&["mcp", "--client", client]), &format!("{SEARCH}\n"));
        assert_eq!((code, err.as_str()), (0, ""));
        out
    }

    pub fn shown(&self) -> Vec<String> {
        let text = std::fs::read_to_string(self.0.0.join("shown")).unwrap_or_default();
        text.lines().map(|l| l.trim().to_string()).collect()
    }

    /// The page of the window number `n`.
    pub fn page(&self, n: usize) -> Page {
        let began = Instant::now();
        loop {
            // The line may be half written.
            if let Some(a) = self.shown().get(n - 1).filter(|a| a.len() > 90) {
                assert!(a.contains("/window.html#"), "{a}");
                return Page::at(a.trim_start_matches("--app="));
            }
            assert!(began.elapsed() < Duration::from_secs(20), "no window");
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// Answered at once, without another window.
    fn quick(&self, client: &str, answer: &str) {
        let (began, before) = (Instant::now(), self.shown().len());
        let got = self.search(client);
        assert!(got.contains(answer), "{got}");
        assert!(began.elapsed() < Duration::from_secs(10), "{:?}", began.elapsed());
        assert_eq!(self.shown().len(), before, "a window appeared");
    }
}

fn holds(dir: &std::path::Path, secret: &[u8]) -> bool {
    std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).any(|p| match p.is_dir() {
        true => holds(&p, secret),
        false => std::fs::read(p).is_ok_and(|b| b.windows(secret.len()).any(|w| w == secret)),
    })
}

#[test]
fn the_person_opens_the_vault_and_the_ai_goes_on() {
    let d = Desk::new("window-open");
    d.0.unlock();
    d.0.ok("remember Ana prefers tea", "");
    d.0.ok("remember the secret tea shop --private", "");
    d.0.ok("lock", "");
    std::thread::scope(|s| {
        let answer = s.spawn(|| d.search("robot"));
        let p = d.page(1);
        assert!(p.ok(r#"{"op":"asked"}"#).contains(r#""ai":"robot""#));
        // It can do nothing else, and keeps the protections of the screens.
        for op in ["state", "notes", "settings", "create", "allow", "disconnect"] {
            p.no(&format!(r#"{{"op":"{op}"}}"#), "unknown operation");
        }
        let unlock = r#"{"op":"unlock","password":"correct horse"}"#;
        let host = &p.host;
        assert_eq!(p.send(&format!("POST /ask HTTP/1.1\r\nHost: {host}"), unlock).0, 401);
        let evil = format!("POST /ask HTTP/1.1\r\nHost: {host}\r\nX-Paios: {}\r\nOrigin: http://evil.example", p.key);
        assert_eq!(p.send(&evil, unlock).0, 403);

        p.no(r#"{"op":"unlock","password":"wrong horse"}"#, "wrong password");
        p.ok(r#"{"op":"typing"}"#);
        let other = Page { host: p.host.clone(), key: p.key.clone() };
        let wait = s.spawn(move || other.ok(r#"{"op":"wait"}"#));
        p.ok(unlock);
        assert!(wait.join().unwrap().contains("true"));
        let answer = answer.join().unwrap();
        assert!(answer.contains("prefers tea") && !answer.contains("shop"), "{answer}");
    });
    // The same limits as in the terminal.
    assert!(d.0.ok("status", "").contains("locks after 15 min without use"));
    for secret in ["correct horse", "wrong horse"] {
        assert!(!holds(&d.0.0, secret.as_bytes()), "the password is in a file");
        #[cfg(target_os = "linux")]
        for p in std::fs::read_dir("/proc").unwrap().map(|e| e.unwrap().path()) {
            // Only the processes of this test.
            let all = |f| std::fs::read(p.join(f)).map_or(String::new(), |b| String::from_utf8_lossy(&b).into_owned());
            let (arguments, environment) = (all("cmdline"), all("environ"));
            let ours = arguments.contains(d.0.0.to_str().unwrap());
            assert!(!ours || !(arguments + &environment).contains(secret), "the password is in {p:?}");
        }
    }
    d.quick("second", "prefers tea");
}

#[test]
fn one_window_at_a_time_and_a_rest_after_it() {
    let d = Desk::new("window-rest");
    std::thread::scope(|s| {
        let both = [s.spawn(|| d.search("robot")), s.spawn(|| d.search("second"))];
        let p = d.page(1);
        std::thread::sleep(Duration::from_millis(500));
        p.ok(r#"{"op":"refuse"}"#);
        p.no(r#"{"op":"unlock","password":"correct horse"}"#, "closed");
        for answer in both {
            let answer = answer.join().unwrap();
            assert!(answer.contains("chose to keep the memory locked"), "{answer}");
        }
    });
    assert_eq!(d.shown().len(), 1, "two windows");
    assert_eq!(d.0.ok("status", ""), "locked");
    d.quick("robot", "chose to keep the memory locked");
    d.quick("second", "chose to keep the memory locked");

    // Opening it in the terminal ends the rest. Nobody answers this time.
    d.0.unlock();
    d.0.ok("lock", "");
    d.0.ok("config window 1s", "");
    std::thread::scope(|s| {
        let answer = s.spawn(|| d.search("robot"));
        assert!(d.page(2).ok(r#"{"op":"wait"}"#).contains("false"));
        let answer = answer.join().unwrap();
        assert!(answer.contains(TERMINAL), "{answer}");
    });
    d.quick("second", TERMINAL);

    // Opened in the terminal with the window there.
    d.0.unlock();
    d.0.ok("lock", "");
    d.0.ok("config window 1m", "");
    std::thread::scope(|s| {
        let answer = s.spawn(|| d.search("robot"));
        let p = d.page(3);
        d.0.unlock();
        assert!(p.ok(r#"{"op":"wait"}"#).contains("true"));
        assert!(answer.join().unwrap().contains("nothing found"));
    });
}

#[test]
fn when_no_window_appears() {
    let d = Desk::new("window-none");
    d.quick("stranger", TERMINAL);
    d.0.ok("config window off", "");
    d.quick("robot", TERMINAL);
    assert!(d.0.run(&["config", "window", "1h"], "").2.contains("10m"));
    d.0.ok("config window 2m", "");

    // The start of a session only tells that it is locked.
    let start = r#"{"hook_event_name":"SessionStart","source":"startup","session_id":"a","cwd":"/"}"#;
    assert!(finish(d.command(&["hook", "--client", "robot"]), start).1.contains("locked"));

    // From another computer, without a browser, and without a screen.
    let ask = |c: Command| {
        let answer = finish(c, &format!("{SEARCH}\n")).1;
        assert!(answer.contains(TERMINAL), "{answer}");
        assert!(d.shown().is_empty());
    };
    let bridge = || d.command(&["mcp", "--client", "robot"]);
    let mut afar = bridge();
    afar.env("SSH_CONNECTION", "10.0.0.1 1 10.0.0.2 22");
    ask(afar);
    #[cfg(target_os = "linux")]
    {
        let mut blind = through_shell(&d);
        blind.env_remove("DISPLAY");
        ask(blind);
    }

    // Somebody put another vault there.
    let (fake, mine) = (Home::new("window-fake"), vault_json(&d.0));
    let good = std::fs::read(&mine).unwrap();
    d.0.unlock();
    d.0.ok("lock", "");
    std::fs::copy(vault_json(&fake), &mine).unwrap();
    d.0.ok("connect robot", "");
    ask(bridge());
    assert!(d.0.run(&["unlock"], "correct horse\n").2.contains("not your vault"));
    std::fs::write(&mine, good).unwrap();

    // Last, because it is followed by a rest.
    let mut bare = bridge();
    bare.env("BROWSER", d.0.0.join("nothing"));
    ask(bare);
    d.quick("robot", TERMINAL);
}

/// A bridge started without the variables of the screen, by a program that
/// may have them, as some AIs do.
#[cfg(target_os = "linux")]
fn through_shell(d: &Desk) -> Command {
    let bridge = d.command(&["mcp", "--client", "robot"]);
    let mut c = Command::new("/bin/sh");
    c.args(["-c", "unset DISPLAY; \"$@\"; exit $?", "sh"]).arg(bridge.get_program()).args(bridge.get_args());
    c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).env_clear();
    c.envs(bridge.get_envs().filter_map(|(k, v)| Some((k, v?))));
    c
}

#[cfg(target_os = "linux")]
#[test]
fn an_ai_that_hides_the_screen_from_the_bridge() {
    let d = Desk::new("window-parent");
    // Their usual browser is one that can show a small window.
    let bin = d.0.0.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::rename(d.0.0.join("browser"), bin.join("brave")).unwrap();
    std::fs::write(bin.join("xdg-settings"), "#!/bin/sh\necho brave-browser.desktop\n").unwrap();
    std::fs::set_permissions(bin.join("xdg-settings"), std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    std::thread::scope(|s| {
        let mut bridge = through_shell(&d);
        bridge.env_remove("BROWSER");
        let answer = s.spawn(|| finish(bridge, &format!("{SEARCH}\n")).1);
        let p = d.page(1);
        assert!(d.shown()[0].starts_with("--app=http://127.0.0.1:"));
        p.ok(r#"{"op":"unlock","password":"correct horse"}"#);
        assert!(answer.join().unwrap().contains("nothing found"));
    });
}
