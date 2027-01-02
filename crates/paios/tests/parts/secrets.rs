//! Secrets, from the person to a site that only exists here.

use super::window::Desk;
use super::*;
use std::io::{BufRead, BufReader, Read};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

const KEY: &str = "sk-Very+Secret/123";

/// A site that repeats all it receives, as a careless one does.
struct Site(String, Arc<Mutex<Vec<String>>>);

impl Site {
    fn new() -> Site {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let (address, seen) = (l.local_addr().unwrap().to_string(), Arc::new(Mutex::new(Vec::new())));
        let all: Arc<Mutex<Vec<String>>> = seen.clone();
        std::thread::spawn(move || {
            for s in l.incoming().flatten() {
                let mut input = BufReader::new(&s);
                let (mut text, mut size) = (String::new(), 0);
                while input.read_line(&mut text).unwrap_or(0) > 2 {
                    let last = text.lines().last().unwrap().to_ascii_lowercase();
                    size = last.strip_prefix("content-length: ").map_or(size, |n| n.parse().unwrap());
                }
                let mut body = vec![0; size];
                let _ = input.read_exact(&mut body);
                text.push_str(&String::from_utf8_lossy(&body));
                all.lock().unwrap().push(text.clone());
                let (status, more) = match text.contains("/go HTTP") {
                    true => ("302 Found", "Location: http://127.0.0.1:1/stolen\r\n"),
                    false => ("200 OK", ""),
                };
                let size = text.len();
                let _ = (&s).write_all(
                    format!("HTTP/1.1 {status}\r\nContent-Type: text/plain\r\n{more}Content-Length: {size}\r\nConnection: close\r\n\r\n{text}").as_bytes(),
                );
            }
        });
        Site(address, seen)
    }

    fn seen(&self) -> Vec<String> {
        self.1.lock().unwrap().clone()
    }
}

fn add(h: &Home, line: &str) {
    h.ok(&format!("secret add {line}"), &format!("{KEY}\ncorrect horse\n"));
}

/// An AI calls the tool, in front of the screen.
fn call(d: &Desk, ai: &str, arguments: &str) -> String {
    let line = format!(
        r#"{{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{{"name":"request","arguments":{arguments}}}}}"#
    );
    finish(d.command(&["mcp", "--client", ai]), &format!("{line}\n")).1
}

fn files_with(dir: &std::path::Path, text: &[u8]) -> Vec<PathBuf> {
    let all = std::fs::read_dir(dir).unwrap().flatten().map(|e| e.path());
    all.flat_map(|p| match p.is_dir() {
        true => files_with(&p, text),
        false => {
            let there = std::fs::read(&p).is_ok_and(|b| b.windows(text.len()).any(|w| w == text));
            if there { vec![p] } else { vec![] }
        }
    })
    .collect()
}

#[test]
fn an_ai_uses_a_secret_without_reading_it() {
    let (h, site) = (Home::new("secret-free"), Site::new());
    h.unlock();
    h.ok("connect robot", "");
    h.ok("connect second", "");
    let list = "{\"id\":1,\"method\":\"tools/list\"}\n";
    let tools = |ai| h.run(&["mcp", "--client", ai], list).1;
    assert!(!tools("robot").contains(r#""request""#), "paid for without a secret");
    add(&h, &format!("shop --to http://{}/v1 --ai robot --free --about orders", site.0));
    h.ok("lock", "");
    // Known with the vault locked, and only by who has one.
    assert!(tools("robot").contains(r#""request""#) && !tools("second").contains(r#""request""#));
    h.unlock();

    let url = format!("http://{}/v1", site.0);
    let ask = |ai, more: &str| h.mcp(ai, &[("request", &format!(r#"{{"secret":"shop",{more}}}"#))]).remove(0);
    let offered = h.mcp("robot", &[("request", "{}")]).remove(0);
    assert!(offered.contains("shop: orders") && offered.contains(&url), "{offered}");
    let got = ask("robot", &format!(r#""url":"{url}/list?a=b","method":"post","body":{{"q":1}}"#));
    assert!(got.contains("200 text/plain") && got.contains("Bearer [secret shop]"), "{got}");
    assert!(!got.contains(KEY));
    let sent = site.seen().remove(0);
    assert!(sent.starts_with("POST /v1/list?a=b ") && sent.contains(&format!("Authorization: Bearer {KEY}")), "{sent}");
    assert!(sent.contains("Content-Type: application/json") && sent.ends_with(r#"{"q":1}"#), "{sent}");

    // Who must not have it, and where it must not go.
    assert!(ask("second", &format!(r#""url":"{url}""#)).contains("no secret shop that you may use"));
    for (bad, why) in [
        (r#""url":"https://evil.example/""#.to_string(), "only goes to"),
        (format!(r#""url":"http://{}/v2""#, site.0), "only goes to"),
        (format!(r#""url":"{url}/../v2""#), ".. in the path"),
        (format!(r#""url":"{url}","headers":{{"authorization":"x"}}"#), "leave Authorization out"),
        (format!(r#""url":"{url}","headers":{{"Host":"evil.example"}}"#), "header not allowed"),
        (format!(r#""url":"{url}","headers":{{"@/etc/passwd":""}}"#), "header not allowed"),
        (format!(r#""url":"{url}","headers":{{"A":"b\nc"}}"#), "header not allowed"),
        (format!(r#""url":"{url}","method":"TRACE""#), "bad method"),
    ] {
        let got = ask("robot", &bad);
        assert!(got.contains(why) && got.contains("isError"), "{bad}: {got}");
    }
    assert_eq!(site.seen().len(), 1);
    // It does not follow the site to another one.
    let got = ask("robot", &format!(r#""url":"{url}/go""#));
    assert!(got.contains("302") && got.contains("location: http://127.0.0.1:1/stolen"), "{got}");
    // A file is not read because the body looks like one.
    ask("robot", &format!(r#""url":"{url}","method":"PUT","body":"@/etc/passwd""#));
    assert!(site.seen().last().unwrap().ends_with("@/etc/passwd"));

    // Nothing else tells it, to the AI or on the disk.
    for (tool, arguments) in [("search", r#"{"text":"shop secret"}"#), ("query", "{}")] {
        assert!(h.mcp("robot", &[(tool, arguments)])[0].contains("nothing found"));
    }
    assert_eq!(h.ok("export", ""), "");
    assert!(!h.ok("secrets", "").contains(KEY));
    assert!(files_with(&h.0, KEY.as_bytes()).is_empty());
    let log = h.ok("secret log", "");
    assert!(log.contains("robot shop: POST http://") && log.contains("(200)") && !log.contains("a=b"), "{log}");

    // The person, and only with the password.
    assert_eq!(h.run(&["secret", "show", "shop"], "wrong one\n").2, "wrong password");
    assert_eq!(h.ok("secret show shop", "correct horse\n"), KEY);
    assert_eq!(h.run(&["secret", "edit", "shop", "--to", "evil.example"], "wrong one\n").2, "wrong password");
    assert_eq!(h.run(&["secret", "use", "shop", "second", "ask"], "wrong one\n").2, "wrong password");
    assert_eq!(h.run(&["secret", "remove", "shop"], "wrong one\n").2, "wrong password");
    h.ok("secret edit shop --header X-Key", "correct horse\n");
    ask("robot", &format!(r#""url":"{url}""#));
    assert!(site.seen().last().unwrap().contains(&format!("X-Key: {KEY}")));
    h.ok("secret use shop robot off", "");
    assert!(ask("robot", &format!(r#""url":"{url}""#)).contains("no secret shop"));
    h.ok("lock", "");
    h.unlock();
    assert_eq!(h.ok("secret show shop", "correct horse\n"), KEY);
    h.ok("secret remove shop", "correct horse\n");
    h.ok("lock", "");
    h.unlock();
    assert!(h.ok("secrets", "").contains("no secrets"));
}

#[test]
fn the_person_decides_each_use() {
    let (d, site) = (Desk::new("secret-ask"), Site::new());
    let h = &d.0;
    let (code, _, e) = finish(d.command(&["unlock"]), "correct horse\n");
    assert_eq!((code, e.as_str()), (0, ""));
    add(h, &format!("shop --to http://{}", site.0));
    let ask = |more: &str| call(&d, "robot", &format!(r#"{{"secret":"shop","url":"http://{}/x"{more}}}"#, site.0));
    let yes = |p: &Page, hour: bool| p.ok(&format!(r#"{{"op":"yes","hour":{hour}}}"#));
    std::thread::scope(|s| {
        let answer = s.spawn(|| ask(r#","method":"DELETE","body":"all of it""#));
        let p = d.page(1);
        let asked = p.ok(r#"{"op":"asked"}"#);
        assert!(asked.contains("DELETE http://") && asked.contains("all of it") && asked.contains(r#""name":"shop""#));
        assert!(!asked.contains(KEY));
        // It is not the window of the password.
        p.no(r#"{"op":"unlock","password":"correct horse"}"#, "unknown operation");
        assert!(site.seen().is_empty(), "sent before the answer");
        yes(&p, false);
        assert!(answer.join().unwrap().contains("200"));
    });
    // Once was once.
    std::thread::scope(|s| {
        let answer = s.spawn(|| ask(""));
        let p = d.page(2);
        assert!(
            call(&d, "second", &format!(r#"{{"secret":"shop","url":"http://{}/"}}"#, site.0)).contains("about another")
        );
        p.ok(r#"{"op":"refuse"}"#);
        assert!(answer.join().unwrap().contains("did not let shop be used"));
    });
    assert!(ask("").contains("a moment ago"));
    assert_eq!(site.seen().len(), 1);
    // The same in the terminal, for a while and with the password.
    assert_eq!(h.run(&["secret", "allow", "shop", "robot"], "wrong one\n").2, "wrong password");
    h.ok("secret allow shop robot", "correct horse\n");
    assert!(ask("").contains("200"));
    // Another AI, for an hour.
    let other = || call(&d, "second", &format!(r#"{{"secret":"shop","url":"http://{}/"}}"#, site.0));
    std::thread::scope(|s| {
        let answer = s.spawn(other);
        yes(&d.page(3), true);
        assert!(answer.join().unwrap().contains("200"));
    });
    assert!(other().contains("200"));
    // With no window, it is not sent.
    h.ok("config window off", "");
    h.ok("secret edit shop --about new --value", "another key\ncorrect horse\n");
    let got = other();
    assert!(got.contains("paios secret allow shop second"), "{got}");
    assert_eq!(d.shown().len(), 3);
}

#[test]
#[cfg(unix)]
fn a_command_in_the_terminal() {
    let h = Home::new("secret-run");
    h.unlock();
    h.ok("connect robot", "");
    add(&h, "router --env ROUTER_KEY");
    let run = || {
        h.run(
            &["run", "router", "--", "/bin/sh", "-c", "echo \"got $ROUTER_KEY\"; echo \"$ROUTER_KEY\" >&2; exit 7"],
            "",
        )
    };
    // Off until the person lets it.
    assert!(run().2.contains("no secret router for the terminal"));
    assert!(!h.mcp("robot", &[("request", "{}")])[0].contains("paios run"));
    h.ok("secret use router terminal ask", "correct horse\n");
    assert!(run().2.contains("paios secret allow router terminal"));
    h.ok("secret use router terminal free", "correct horse\n");
    assert_eq!(run(), (7, "got [secret router]".into(), "[secret router]".into()));
    assert!(h.mcp("robot", &[("request", "{}")])[0].contains("paios run router -- COMMAND, which gets ROUTER_KEY"));
    assert!(h.ok("secret log", "").contains("terminal router: /bin/sh -c"));
    let got = h.mcp("robot", &[("request", r#"{"secret":"router","url":"https://a.b/"}"#)]);
    assert!(got[0].contains("only for the terminal"));
}
