//! The model of the search by meaning: downloaded when the person turns it on,
//! checked, and kept only on this computer, outside the vault and its copies.
//!
//! What leaves the computer is a request for two public files, the same for
//! everybody. Notes and questions are never sent.

use crate::secrets::send;
use crate::settings::Settings;
use crate::{Fail, Place};
use paios_core::meaning::{DIM, Loaded, Model, Rows, Vocabulary, table};
use std::fs::File;
use std::io::{IsTerminal, Read, Seek, SeekFrom};
use std::path::Path;
use std::process::Stdio;
use std::sync::Mutex;

/// This version and no other, whatever is published there later. MIT license.
const SOURCE: &str =
    "https://huggingface.co/minishlab/blink-multilingual-64M-int8/resolve/6221f95907a4522e78e9e7663ec65bf86edcffa7";
const FOLDER: &str = "model";
const WORDS: &str = "tokenizer.json";
const TABLE: &str = "model.safetensors";

pub const LOST: &str = "the model of the search by meaning is missing or damaged, so the search goes only by words. \
                        To bring it again: paios config meaning on";

struct Public {
    name: &'static str,
    size: u64,
    /// In SHA-512, which `crates/crypto` already has.
    sha512: &'static str,
}

/// Their SHA-256, to compare with what the site shows, begin with ef35c27d and
/// 728507cf.
const FILES: [Public; 2] = [
    Public {
        name: WORDS,
        size: 11_647_800,
        sha512: "cad877dd1a879482433447fa58be9d25e98824804b8fa05d13ddb578ffcfc361\
                 61425f86d6e9ccd0c0d43a386817b7307bab4157d860123a6a09c7fa48968a99",
    },
    Public {
        name: TABLE,
        size: 64_000_088,
        sha512: "64546234f612c4e6021393ec99b4a7caa8defd5528d353aedcf14e9a99bfd0eb\
                 52b0ccf4321d10472dee25a8830395a1b3ee16d2a4f91bba066db2e569da7875",
    },
];

/// Ready to learn the notes, and where to read the table afterwards, so that
/// it does not stay in memory.
pub struct Opened {
    pub model: Model,
    pub rows: Box<dyn Rows>,
}

struct OnDisk {
    file: Mutex<File>,
    from: u64,
}

impl Rows for OnDisk {
    fn read(&self, n: u32, row: &mut [i8; DIM]) -> bool {
        let mut bytes = [0; DIM];
        let Ok(mut file) = self.file.lock() else { return false };
        let found = file.seek(SeekFrom::Start(self.from + u64::from(n) * DIM as u64));
        let read = found.and_then(|_| file.read_exact(&mut bytes)).is_ok();
        *row = bytes.map(|b| b as i8);
        read
    }
}

/// The content, if it is exactly what was published.
fn read(path: &Path, f: &Public) -> Option<Vec<u8>> {
    let mut bytes = Vec::with_capacity(f.size as usize + 1);
    File::open(path).ok()?.take(f.size + 1).read_to_end(&mut bytes).ok()?;
    if bytes.len() as u64 != f.size {
        return None;
    }
    let hash: String = paios_crypto::owner::sha512(&bytes).iter().map(|b| format!("{b:02x}")).collect();
    (hash == f.sha512).then_some(bytes)
}

/// Reads and checks the model that was downloaded.
pub fn open(dir: &Path) -> Result<Opened, String> {
    open_these(&dir.join(FOLDER), &FILES).ok_or_else(|| LOST.into())
}

fn open_these(dir: &Path, [words, rows]: &[Public; 2]) -> Option<Opened> {
    std::thread::scope(|s| {
        let words = s.spawn(|| Vocabulary::read(&String::from_utf8(read(&dir.join(words.name), words)?).ok()?).ok());
        let path = dir.join(rows.name);
        let bytes = read(&path, rows)?;
        let (from, count) = table(&bytes, rows.size).ok()?;
        let file = Mutex::new(File::open(path).ok()?);
        let model = Model::new(words.join().ok()??, Box::new(Loaded::new(bytes, from)), count).ok()?;
        Some(Opened { model, rows: Box::new(OnDisk { file, from }) })
    })
}

/// Brings what is missing. A file only gets its name after it was checked.
fn bring(dir: &Path, files: &[Public], get: impl Fn(&Public, &Path) -> Result<(), String>) -> Result<(), String> {
    paios_vault::private_dir(dir).map_err(|e| e.to_string())?;
    for f in files {
        let path = dir.join(f.name);
        if read(&path, f).is_some() {
            continue;
        }
        let part = dir.join(format!("{}.part", f.name));
        let brought = get(f, &part).and_then(|()| {
            if read(&part, f).is_none() {
                return Err(format!("{} is not the file that was expected, and was not kept", f.name));
            }
            let done = File::options().write(true).open(&part).and_then(|file| file.sync_all());
            done.and_then(|()| std::fs::rename(&part, &path)).map_err(|e| e.to_string())
        });
        if brought.is_err() {
            let _ = std::fs::remove_file(&part);
        }
        brought?;
    }
    Ok(())
}

fn download(f: &Public, to: &Path) -> Result<(), String> {
    let shown = std::io::stderr().is_terminal();
    let mut c = send::command();
    c.args(["--fail", "--location", "--max-redirs", "5", "--proto", "=https", "--connect-timeout", "15"]);
    // Gives up if almost nothing arrives for a minute.
    c.args(["--speed-limit", "1000", "--speed-time", "60", "--max-filesize", &f.size.to_string()]);
    c.args(if shown { &["--progress-bar"][..] } else { &["--silent", "--show-error"] });
    c.arg("--output").arg(to).arg(format!("{SOURCE}/{}", f.name));
    c.stdin(Stdio::null()).stdout(Stdio::null());
    c.stderr(if shown { Stdio::inherit() } else { Stdio::piped() });
    let out = c.spawn().and_then(|c| c.wait_with_output()).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => "curl is not installed, and it is what downloads the model".into(),
        _ => format!("curl: {e}"),
    })?;
    if out.status.success() {
        return Ok(());
    }
    let said = String::from_utf8_lossy(&out.stderr);
    let line = said.lines().next().unwrap_or("").trim().trim_start_matches("curl: ");
    Err(format!("the model was not downloaded, and nothing changed. {line}").trim_end().into())
}

/// Turns the search by meaning on or off, now if the vault is open.
pub fn turn(place: &Place, on: bool) -> Result<String, Fail> {
    let dir = place.private()?;
    let folder = dir.join(FOLDER);
    if on {
        if std::io::stderr().is_terminal() {
            let size = FILES.iter().map(|f| f.size).sum::<u64>() / 1_000_000;
            eprintln!("The model blink-multilingual-64M-int8 has {size} MB and comes from huggingface.co.");
            eprintln!("Only these public files are asked for. Nothing of yours is sent.");
        }
        bring(&folder, &FILES, download)?;
    }
    let mut s = Settings::load(&dir)?;
    s.meaning = if on { "on" } else { "off" }.into();
    s.save(&dir)?;
    let open = match place.client() {
        Ok(mut c) => c.ask("meaning", vec![]).map(|_| true)?,
        Err(_) => false,
    };
    if !on {
        // After whoever had it open let it go.
        match std::fs::remove_dir_all(&folder) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                return Err(Fail::Other(format!("off, but {} could not be erased: {e}", folder.display())));
            }
            _ => return Ok("the search goes only by words, and the model was erased".into()),
        }
    }
    let when = if open { "" } else { " from the next unlock" };
    Ok(format!("the search also goes by meaning{when}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::service::Service;
    use paios_core::json::{Json, object};
    use paios_core::{Access, store::LASTING};
    use std::path::PathBuf;

    /// A model of six words in four scripts, about two subjects.
    fn files(dir: &Path) -> [Public; 2] {
        let words = r#"{"normalizer":{"lowercase":true,"strip_accents":false},"added_tokens":[{"id":5,"content":"火山"}],
            "model":{"type":"WordPiece","vocab":{"[UNK]":0,"volcano":1,"вулкан":2,"चाय":3,"tea":4}}}"#;
        let head = r#"{"embeddings":{"dtype":"I8","shape":[6,256],"data_offsets":[0,1536]}}"#;
        let mut table = (head.len() as u64).to_le_bytes().to_vec();
        table.extend(head.as_bytes());
        for subject in [9, 0, 0, 1, 1, 0] {
            let mut row = [0; DIM];
            row[subject] = 90;
            table.extend(row);
        }
        std::fs::create_dir_all(dir).unwrap();
        let file = |name, bytes: &[u8]| {
            std::fs::write(dir.join(name), bytes).unwrap();
            let hash: String = paios_crypto::owner::sha512(bytes).iter().map(|b| format!("{b:02x}")).collect();
            Public { name, size: bytes.len() as u64, sha512: hash.leak() }
        };
        [file(WORDS, words.as_bytes()), file(TABLE, &table)]
    }

    fn folder(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("paios-model-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        p
    }

    #[test]
    fn only_the_right_files_are_kept() {
        let (site, here) = (folder("site"), folder("here"));
        let all = files(&site);
        let copy = |f: &Public, to: &Path| std::fs::copy(site.join(f.name), to).map(drop).map_err(|e| e.to_string());
        let names = || std::fs::read_dir(&here).unwrap().flatten().map(|f| f.file_name()).collect::<Vec<_>>();
        // Another content of the same size, a file cut short, and no answer.
        let other = |f: &Public, to: &Path| std::fs::write(to, vec![b'x'; f.size as usize]).map_err(|e| e.to_string());
        assert!(bring(&here, &all, other).unwrap_err().contains("not the file that was expected"));
        let short = |_: &Public, to: &Path| std::fs::write(to, "x").map_err(|e| e.to_string());
        assert!(bring(&here, &all, short).is_err());
        assert_eq!(bring(&here, &all, |_, _| Err("no network".into())), Err("no network".into()));
        assert!(names().is_empty() && open_these(&here, &all).is_none());
        bring(&here, &all, copy).unwrap();
        assert_eq!(names().len(), 2);
        assert!(open_these(&here, &all).is_some());
        // What is there is not asked for again, and what was damaged is.
        bring(&here, &all, |_, _| Err("asked".into())).unwrap();
        for f in &all {
            let good = std::fs::read(here.join(f.name)).unwrap();
            let mut bad = good.clone();
            bad[good.len() / 2] ^= 1;
            std::fs::write(here.join(f.name), bad).unwrap();
            assert!(open_these(&here, &all).is_none());
            bring(&here, &all, copy).unwrap();
            assert_eq!(std::fs::read(here.join(f.name)).unwrap(), good);
        }
        let _ = (std::fs::remove_dir_all(site), std::fs::remove_dir_all(here));
    }

    #[test]
    fn a_note_from_outside_is_found_by_meaning_and_marked() {
        let dir = folder("service");
        let all = files(&dir.join("model"));
        let (root, state) = (dir.join("vault"), dir.join("state"));
        let cost = paios_crypto::PasswordCost { memory_kib: 64, passes: 1, lanes: 1 };
        paios_vault::create(&root, &state, b"x", cost, paios_platform::random).unwrap();
        let mut s = Service::open(&root, &state, &[], b"x", paios_platform::random).unwrap();
        let ai = Access { name: "robot".into(), private: false, ..Access::owner() };
        let me = Access::owner();
        let ask = |s: &mut Service, who: &Access, op: &str, fields: &[(&str, &str)]| {
            let Json::Obj(mut all) = object([("op", op.into())]) else { unreachable!() };
            all.extend(fields.iter().map(|(k, v)| (k.to_string(), (*v).into())));
            s.answer(who, &Json::Obj(all)).0.unwrap()
        };
        ask(&mut s, &ai, "remember", &[("text", "вулкан"), ("origin", "web")]);
        ask(&mut s, &me, "remember", &[("text", "火山"), ("space", LASTING)]);
        ask(&mut s, &me, "remember", &[("text", "चाय")]);
        assert!(ask(&mut s, &me, "search", &[("text", "volcano")]).starts_with("nothing found"));

        s.learn(Some(open_these(&dir.join("model"), &all).unwrap())).unwrap();
        let found = ask(&mut s, &me, "search", &[("text", "volcano")]);
        assert_eq!(found.lines().count(), 2, "{found}");
        assert!(found.lines().any(|l| l.contains("вулкан") && l.contains("[outside]")), "{found}");
        assert!(found.lines().any(|l| l.contains("火山") && !l.contains("[outside]")));
        let outside = [("text", "volcano"), ("origin", "outside")];
        let found = ask(&mut s, &me, "search", &outside);
        assert!(found.lines().count() == 1 && found.contains("вулкан"), "{found}");
        let found = ask(&mut s, &me, "search", &[("text", "volcano"), ("origin", "person")]);
        assert!(found.lines().count() == 1 && found.contains("火山"), "{found}");
        // None of the subject is from outside.
        assert!(ask(&mut s, &me, "search", &[("text", "tea"), ("origin", "outside")]).starts_with("nothing found"));

        // The table is no longer there: words go on, and it is said once.
        File::options().write(true).open(dir.join("model").join(TABLE)).unwrap().set_len(10).unwrap();
        assert!(ask(&mut s, &me, "search", &[("text", "volcano")]).starts_with("nothing found"));
        assert!(ask(&mut s, &me, "search", &[("text", "вулкан")]).contains("вулкан"));
        assert!(s.lost_meaning().is_some() && s.lost_meaning().is_none());
        drop(s);
        let _ = std::fs::remove_dir_all(dir);
    }
}
