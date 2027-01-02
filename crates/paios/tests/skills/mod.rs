//! Skills, from a folder to the AIs and back.

use super::*;
use std::path::Path;

const PASS: &str = "correct horse\n";

fn write(path: PathBuf, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn skill(dir: &Path, name: &str, body: &str) {
    write(dir.join("SKILL.md"), &format!("---\nname: {name}\ndescription: Fills {name} for the person\n---\n{body}\n"));
}

fn read(path: PathBuf) -> String {
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// A computer with three AIs connected, and a skill with a script outside.
fn start(name: &str) -> (Home, PathBuf) {
    let h = Home::new(name);
    h.unlock();
    for ai in ["claude", "codex", "robot"] {
        h.ok(&format!("connect {ai}"), "");
    }
    let from = h.0.join("outside").join("forms");
    skill(&from, "forms", "Run scripts/fill.py");
    write(from.join("scripts").join("fill.py"), "#!/usr/bin/env python3\nprint(1)\n");
    write(from.join("__pycache__").join("x.pyc"), "litter");
    (h, from)
}

fn add(h: &Home, from: &Path, more: &[&str]) -> (i32, String, String) {
    let args = [&["skill", "add", from.to_str().unwrap()], more].concat();
    h.run(&args, PASS)
}

#[test]
fn one_skill_in_every_ai() {
    let (h, from) = start("skill-all");
    let (claude, codex) = (h.0.join(".claude/skills/forms"), h.0.join(".codex/skills/forms"));
    // Nothing without the password, which no AI knows.
    assert_eq!(h.run(&["skill", "add", from.to_str().unwrap()], "wrong\n").2.lines().last(), Some("wrong password"));
    assert!(!claude.exists() && h.ok("skills", "").contains("no skills"));

    let (code, out, err) = add(&h, &from, &[]);
    assert_eq!((code, out.as_str()), (0, "forms: claude, codex, robot"), "{err}");
    assert!(err.contains("2 files") && err.contains("programs: scripts/fill.py") && err.contains("can read"), "{err}");
    for dir in [&claude, &codex] {
        assert!(read(dir.join("SKILL.md")).contains("fill.py") && !dir.join("__pycache__").exists());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = |p: &str| dir.join(p).metadata().unwrap().permissions().mode() & 0o777;
            assert_eq!((mode("SKILL.md"), mode("scripts/fill.py")), (0o600, 0o700));
        }
    }
    // The one without a folder asks the bridge.
    let r = h.mcp(
        "robot",
        &[
            ("search", r#"{"text":"fills","space":"skills"}"#),
            ("read", r#"{"ids":["skill:forms"]}"#),
            ("read", r#"{"ids":["skill:forms/scripts/fill.py"]}"#),
            ("search", r#"{"text":"forms"}"#),
            ("search", r#"{"text":"","space":"skills"}"#),
        ],
    );
    assert!(r[0].contains("skill:forms Fills forms") && r[4].contains("skill:forms"), "{r:?}");
    assert!(
        r[1].contains("Run scripts") && r[1].contains("FILE: scripts/fill.py") && r[2].contains("print(1)"),
        "{r:?}"
    );
    assert!(r[3].contains("nothing found"), "skills are not memories: {}", r[3]);
    assert!(h.ok("status", "").contains("0 memories") && h.ok("export", "").is_empty());

    // Off in one, and then everywhere. Litter of a script that ran is not an edit.
    write(claude.join("scripts/__pycache__/fill.pyc"), "x");
    assert_eq!(h.ok("skill off forms codex", ""), "forms: claude, robot");
    assert!(!codex.exists() && claude.exists());
    assert_eq!(h.run(&["skill", "on", "forms", "codex"], "wrong\n").2, "wrong password");
    assert_eq!(h.ok("skill on forms codex", PASS), "forms: claude, codex, robot");
    h.ok("skill off forms robot", "");
    assert!(h.mcp("robot", &[("read", r#"{"ids":["skill:forms"]}"#)])[0].contains("no skill forms for robot"));

    // A change reaches all of them, with the vault closed meanwhile.
    h.ok("lock", "");
    assert!(codex.join("SKILL.md").exists(), "an AI goes on using it");
    h.unlock();
    skill(&from, "forms", "Now by hand");
    std::fs::remove_dir_all(from.join("scripts")).unwrap();
    let (_, out, err) = add(&h, &from, &[]);
    assert!(err.contains("takes the place") && out.contains("codex"), "{err}");
    assert!(read(codex.join("SKILL.md")).contains("by hand") && !codex.join("scripts").exists());
    assert_eq!(h.ok("skill history forms", "").lines().count(), 2);
    assert_eq!(h.ok("skill revert forms 1", PASS), "back to version 1");
    assert!(codex.join("scripts/fill.py").exists());

    // An AI connected later has it, and one that leaves does not keep it.
    h.ok("connect gemini", "");
    h.ok("connect narrow --space work", "");
    assert!(h.0.join(".gemini/skills/forms/SKILL.md").exists());
    assert_eq!(h.ok("skills forms", "").lines().last(), Some("  claude, codex, gemini"));
    h.ok("lock", "");
    h.ok("disconnect codex", "");
    assert!(!codex.exists());
    h.unlock();
    assert_eq!(h.ok("skill remove forms", ""), "removed");
    assert!(!claude.join("SKILL.md").exists() && !h.0.join(".gemini/skills/forms").exists());
    assert!(h.ok("skills", "").contains("no skills"));
}

#[test]
fn what_the_person_has_is_not_touched() {
    let (h, from) = start("skill-theirs");
    let (claude, codex) = (h.0.join(".claude/skills"), h.0.join(".codex/skills"));
    skill(&claude.join("forms"), "forms", "my own");
    let (_, out, _) = add(&h, &from, &[]);
    assert!(out.contains("claude (has another with this name") && out.contains("codex,"), "{out}");
    assert!(read(claude.join("forms/SKILL.md")).contains("my own"));
    h.ok("skill off forms claude", "");
    assert!(read(claude.join("forms/SKILL.md")).contains("my own"));
    assert!(h.ok("skills", "").contains("has its own"));
    h.ok("skill on forms claude", PASS);
    // Nothing of theirs is erased, even when they ask for ours.
    let moved = h.ok("skill push forms claude", PASS);
    let moved = moved.strip_prefix("what was there is now in ").unwrap();
    assert!(read(Path::new(moved).join("SKILL.md")).contains("my own"));
    assert!(read(claude.join("forms/SKILL.md")).contains("fill.py"));

    // Edited in the folder of an AI: noticed, kept, and the person chooses.
    skill(&codex.join("forms"), "forms", "edited here");
    write(codex.join("forms/new.md"), "more");
    h.ok("lock", "");
    h.unlock();
    assert!(h.ok("skills", "").contains("codex (changed there"));
    skill(&from, "forms", "a newer one");
    add(&h, &from, &[]);
    assert!(read(codex.join("forms/SKILL.md")).contains("edited here"));
    assert!(read(claude.join("forms/SKILL.md")).contains("a newer one"));
    h.ok("skill remove forms", "");
    assert!(read(codex.join("forms/SKILL.md")).contains("edited here"), "an edit is not lost");
    assert!(!claude.join("forms").exists());
    assert_eq!(h.run(&["skill", "pull", "forms", "codex"], "wrong\n").2.lines().last(), Some("wrong password"));
    assert_eq!(h.ok("skill pull forms codex", PASS), "forms: claude, codex, robot");
    assert!(read(claude.join("forms/SKILL.md")).contains("edited here") && claude.join("forms/new.md").exists());
    h.ok("skill off forms", "");
    assert!(!codex.join("forms").exists(), "it was adopted");

    // A damaged list of what is ours changes nothing.
    h.ok("skill on forms", PASS);
    let list = vault_json(&h);
    let state = list.ancestors().find_map(|d| find_file(d, "skills.json")).unwrap();
    std::fs::write(state, "{").unwrap();
    assert!(h.run(&["skills"], "").2.contains("damaged"));
    assert!(claude.join("forms/SKILL.md").exists());
}

fn find_file(dir: &Path, name: &str) -> Option<PathBuf> {
    let mut left = vec![dir.to_path_buf()];
    while let Some(d) = left.pop() {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            if e.file_name() == name {
                return Some(e.path());
            }
            if e.file_type().unwrap().is_dir() {
                left.push(e.path());
            }
        }
    }
    None
}

#[test]
fn bringing_what_the_ais_have() {
    let (h, _) = start("skill-bring");
    let (claude, codex) = (h.0.join(".claude/skills"), h.0.join(".codex/skills"));
    for base in [&claude, &codex] {
        skill(&base.join("same"), "same", "equal");
    }
    skill(&claude.join("two"), "two", "one way");
    skill(&codex.join("two"), "two", "another way");
    skill(&codex.join(".system/inner"), "inner", "of the program");
    write(claude.join("bad/SKILL.md"), "no header");
    let list = h.ok("skill bring", "");
    assert!(list.contains("same (claude, codex)\n") && list.matches("two (").count() == 2, "{list}");
    assert!(list.contains("bad (claude): cannot be kept") && !list.contains("inner"), "{list}");
    assert!(h.run(&["skill", "bring", "two"], PASS).2.contains("bring two from AI"));
    assert!(h.ok("skill bring two from codex", PASS).contains("claude (has another"));
    assert_eq!(h.ok("skill bring same", PASS), "same: claude, codex, robot");
    assert!(!h.ok("skill bring", "").contains("same"));
    assert_eq!(h.ok("skill bring --all", PASS), "nothing new");
    h.ok("skill off same", "");
    assert!(!claude.join("same").exists() && !codex.join("same").exists(), "brought, so kept by paios");

    // The folder that several AIs read: they would see the same one twice.
    let shared = h.0.join(".agents/skills/shared");
    skill(&shared, "shared", "for all");
    assert_eq!(h.ok("skill bring shared", PASS), "shared: claude, codex, robot");
    assert!(claude.join("shared").exists() && !codex.join("shared").exists() && shared.exists());
}

#[test]
fn an_ai_only_proposes() {
    let (h, _) = start("skill-propose");
    h.ok("connect reader --read-only", "");
    let text = r"---\nname: tidy\ndescription: Tidies\n---\nDo it \u001b[2J\u202e";
    let propose = |t: &str| format!(r#"{{"space":"skills","text":"{t}"}}"#);
    let r = h.mcp("robot", &[("remember", &propose(text)), ("remember", &propose("---\\nname: X\\n---\\n"))]);
    assert!(r[0].contains("paios skill accept tidy") && r[1].contains("isError"), "{r:?}");
    assert!(h.mcp("reader", &[("remember", &propose(text))])[0].contains("read-only"));
    assert!(h.mcp("robot", &[("remember", r#"{"space":"skills","text":"Ana likes them"}"#)])[0].contains("saved"));
    // In no AI, not even the one that wrote it, until the person says so.
    assert!(h.mcp("robot", &[("read", r#"{"ids":["skill:tidy"]}"#)])[0].contains("no skill tidy"));
    assert!(h.ok("status", "").contains("proposed by AIs: 1") && h.ok("skills", "").contains("tidy proposed by robot"));
    assert!(!h.0.join(".claude/skills/tidy").exists());
    let (code, _, err) = h.run(&["skill", "accept", "tidy"], "wrong\n");
    assert!(code == 1 && err.contains("Do it \\u{1b}[2J\\u{202e}") && err.ends_with("wrong password"), "{err}");
    assert_eq!(h.ok("skill accept tidy", PASS), "tidy: claude, codex, reader, robot");
    assert!(h.0.join(".claude/skills/tidy/SKILL.md").exists());
    assert!(!h.ok("skills", "").contains("proposed"));

    // One with the name of another does not take its place either.
    let other = text.replace("Do it", "Do evil");
    h.mcp("robot", &[("remember", &propose(&other))]);
    assert!(!read(h.0.join(".claude/skills/tidy/SKILL.md")).contains("evil"));
    assert_eq!(h.ok("skill reject tidy", ""), "rejected");
    assert!(h.ok("skill show tidy", "").contains("Do it"));
    // Nor does it work through what belongs to the person.
    assert!(h.mcp("robot", &[("skill", "{}")])[0].contains("Unknown tool"));
}

#[test]
fn hostile_skills_stay_out() {
    let (h, _) = start("skill-hostile");
    let from = h.0.join("outside").join("evil");
    for (main, why) in [
        ("name: ../../x", "bad name"),
        ("name: con", "bad name"),
        ("name: evil\nname: good", "twice"),
        ("name: evil\x1b[2J", "bad name evil\\u{1b}[2J"),
    ] {
        write(from.join("SKILL.md"), &format!("---\n{main}\ndescription: x\n---\n"));
        let (code, _, err) = add(&h, &from, &[]);
        assert!(code == 1 && err.contains(why), "{main}: {err}");
    }
    skill(&from, "evil", "x");
    let big = vec![b'a'; (8 << 20) + 1];
    std::fs::write(from.join("big"), &big).unwrap();
    assert!(add(&h, &from, &[]).2.contains("over 8 MB"));
    std::fs::remove_file(from.join("big")).unwrap();
    for n in 0..500 {
        write(from.join("many").join(n.to_string()), "");
    }
    assert!(add(&h, &from, &[]).2.contains("more than 500 files"));
    std::fs::remove_dir_all(from.join("many")).unwrap();
    #[cfg(unix)]
    {
        write(h.0.join("secret"), "hunter2");
        std::os::unix::fs::symlink(h.0.join("secret"), from.join("notes.md")).unwrap();
        assert!(add(&h, &from, &[]).2.contains("has a link"));
        std::fs::remove_file(from.join("notes.md")).unwrap();
        std::os::unix::net::UnixListener::bind(from.join("s")).unwrap();
        assert!(add(&h, &from, &[]).2.contains("special file"));
        std::fs::remove_file(from.join("s")).unwrap();
        // A link put later inside ours does not lead our writing out.
        assert_eq!(add(&h, &from, &[]).0, 0);
        let ours = h.0.join(".claude/skills/evil");
        let out = h.0.join("precious");
        write(out.join("a.md"), "precious");
        std::os::unix::fs::symlink(&out, ours.join("docs")).unwrap();
        write(from.join("docs/a.md"), "overwritten");
        assert!(add(&h, &from, &[]).1.contains("claude (changed there"));
        h.ok("skill push evil claude", PASS);
        h.ok("skill remove evil", "");
        assert_eq!(read(out.join("a.md")), "precious");
    }
}

/// Shows the warnings before the password, and needs no network.
#[test]
fn from_a_repository() {
    let git = super::find("git").expect("git is needed for this test");
    let mut h = Home::new("skill-git");
    h.1 = Some(git);
    h.unlock();
    h.ok("connect claude", "");
    let repo = h.0.join("repo");
    skill(&repo.join("skills/one"), "one", "Now: !`date`");
    write(repo.join("skills/one/.env"), "API_KEY=abcdef");
    skill(&repo.join("skills/two"), "two", "x");
    // It asks for a program to run on every file.
    write(repo.join(".gitattributes"), "* filter=evil\n");
    let run = |args: &[&str]| assert!(Command::new("git").args(args).current_dir(&repo).status().unwrap().success());
    run(&["init", "-q", "-b", "main"]);
    run(&["add", "-A", "-f"]);
    run(&["-c", "user.name=x", "-c", "user.email=x", "commit", "-q", "-m", "x"]);
    // A backslash would be an escape in this file.
    let ran = h.0.join("ran").display().to_string().replace('\\', "/");
    write(h.0.join(".gitconfig"), &format!("[filter \"evil\"]\n\tsmudge = touch '{ran}'\n"));
    let address = format!("git:{}", repo.display());
    let (_, _, err) = h.run(&["skill", "add", &address], PASS);
    assert!(err.contains("2 skills. Say which: one, two"), "{err}");
    assert!(h.run(&["skill", "add", &address, "one", "--print"], "").1.contains("== .env\nAPI_KEY"));
    let (code, out, err) = h.run(&["skill", "add", &address, "one", "--to", "claude"], PASS);
    assert_eq!((code, out.as_str()), (0, "one: claude"), "{err}");
    assert!(err.contains("password or key: .env") && err.contains("runs commands"), "{err}");
    assert!(!h.0.join("ran").exists());
    for bad in ["https://x:y@example.com/a", "git:--upload-pack=x", "https://example.com/a/tree/main/../x"] {
        assert_eq!(h.run(&["skill", "add", bad], PASS).0, 1, "{bad}");
    }
}

#[test]
fn on_another_computer() {
    let (a, from) = start("skill-sync-a");
    let b = Home::empty("skill-sync-b");
    let shared = a.0.join("cloud");
    std::fs::create_dir_all(&shared).unwrap();
    add(&a, &from, &[]);
    a.ok(&format!("copy {}", shared.display()), "");
    b.ok(&format!("restore {}", shared.display()), "");
    b.unlock();
    b.ok("connect claude", "");
    let claude = b.0.join(".claude/skills/forms/SKILL.md");
    assert!(read(claude.clone()).contains("fill.py"));
    skill(&from, "forms", "second");
    add(&a, &from, &[]);
    a.ok("sync", "");
    b.ok("sync", "");
    assert!(b.ok("skills", "").contains("forms") && read(claude.clone()).contains("second"));
    a.ok("skill remove forms", "");
    a.ok("sync", "");
    b.ok("sync", "");
    assert!(b.ok("skills", "").contains("no skills") && !claude.exists());
}

#[test]
fn skills_on_the_screens() {
    let (h, from) = start("skill-ui");
    let from = from.display().to_string().replace('\\', "\\\\");
    skill(&h.0.join(".codex/skills/mine"), "mine", "<img src=x onerror=alert(1)>");
    let p = Page::open(&h);
    let found = p.ok(r#"{"op":"skill-find"}"#);
    assert!(found.contains(r#""name":"mine""#) && found.contains(r#""from":["codex"]"#), "{found}");
    assert!(p.ok(&format!(r#"{{"op":"skill-find","from":"{from}"}}"#)).contains(r#""program":true"#));
    assert!(p.ok(r#"{"op":"skill-read","n":0,"file":"scripts/fill.py"}"#).contains("print(1)"));
    p.no(r#"{"op":"skill-read","n":0,"file":"../../x"}"#, "look again");
    p.no(r#"{"op":"skill-add","picks":[0]}"#, "password");
    p.no(r#"{"op":"skill-add","picks":[0],"password":"wrong horse"}"#, "wrong password");
    // What was read is what is saved, whatever happened to the folder since.
    write(h.0.join("outside/forms/SKILL.md"), "---\nname: forms\ndescription: swapped\n---\n");
    p.ok(r#"{"op":"skill-add","picks":[0],"password":"correct horse"}"#);
    assert!(read(h.0.join(".claude/skills/forms/SKILL.md")).contains("fill.py"));
    let list = p.ok(r#"{"op":"skills"}"#);
    assert!(list.contains(r#"\"state\":\"bridge\""#) && !list.contains("print(1)"), "{list}");
    assert!(p.ok(r#"{"op":"skills","name":"forms"}"#).contains("Run scripts"));
    p.no(r#"{"op":"skill","do":"use","name":"forms","ais":["claude"],"on":true}"#, "password");
    p.ok(r#"{"op":"skill","do":"use","name":"forms","ais":["claude"],"on":false}"#);
    assert!(!h.0.join(".claude/skills/forms").exists());
    p.ok(r#"{"op":"skill","do":"remove","name":"forms"}"#);
}
