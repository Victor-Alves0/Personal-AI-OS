//! The promises about the files of the notes: whole or not there, noticed if
//! altered, never lost while a note has them, and gone once it is forgotten.

use paios_crypto::PasswordCost;
use paios_vault::{
    Citation, Depot, Error, Forgotten, ObjectId, Objects, Report, Restored, Retention, Rules, Seen, Stored, Vault,
    create, prepare_copy, restore, restore_with,
};
use std::collections::HashMap;
use std::fs;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::{Duration, SystemTime};

const MB: usize = 1024 * 1024;
const BLOCK: u64 = MB as u64 + 40;
const DAY: u64 = 20_000;

static COUNTER: AtomicU64 = AtomicU64::new(1);

fn random(out: &mut [u8]) -> io::Result<()> {
    let n = COUNTER.fetch_add(1, Relaxed).to_le_bytes();
    out.iter_mut().enumerate().for_each(|(i, b)| *b = n[i % 8].wrapping_mul(i as u8 | 1).wrapping_add(i as u8));
    Ok(())
}

/// A content that is different at every point.
fn content(seed: u64, size: usize) -> Vec<u8> {
    let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    let mut next = || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x.to_le_bytes()
    };
    let mut all: Vec<u8> = (0..size.div_ceil(8)).flat_map(|_| next()).collect();
    all.truncate(size);
    all
}

fn store(o: &Objects, bytes: &[u8]) -> Stored {
    let mut to = o.create().unwrap();
    to.write_all(bytes).unwrap();
    to.finish().unwrap()
}

fn load(o: &Objects, id: &ObjectId, size: u64) -> Result<Vec<u8>, String> {
    let mut all = Vec::new();
    o.open(id, size).map_err(|e| e.to_string())?.read_to_end(&mut all).map_err(|e| e.to_string())?;
    Ok(all)
}

/// The records of these tests: `put NOTE OBJECT SIZE`, or anything else.
fn put(note: u8, s: &Stored) -> Vec<Vec<u8>> {
    vec![format!("put {note} {} {}", s.id, s.size).into_bytes()]
}

fn cites(data: &[u8]) -> Vec<Citation> {
    let words: Vec<&str> = std::str::from_utf8(data).unwrap().split(' ').collect();
    match words[..] {
        ["put", note, object, size] => vec![Citation {
            object: ObjectId::parse(object).unwrap(),
            size: size.parse().unwrap(),
            note: [note.parse().unwrap(); 10],
        }],
        _ => Vec::new(),
    }
}

/// What the caller of the vault knows.
struct Knows {
    forgotten: HashMap<[u8; 10], Forgotten>,
    limit: Option<u64>,
    large: bool,
    day: u64,
    retention: Retention,
    /// Stops after being asked this many times.
    asked: AtomicU64,
    most: u64,
}

impl Default for Knows {
    fn default() -> Self {
        let (retention, asked) = (Retention::DEFAULT, AtomicU64::new(0));
        Knows { forgotten: HashMap::new(), limit: None, large: true, day: DAY, retention, asked, most: u64::MAX }
    }
}

impl Knows {
    fn on(day: u64) -> Self {
        Knows { day, ..Knows::default() }
    }

    fn forget(mut self, note: u8, day: u64, everywhere: bool) -> Self {
        self.forgotten.insert([note; 10], Forgotten { at: day * 86400, everywhere });
        self
    }

    fn rules<R>(&self, depot: Option<&dyn Depot>, with: impl FnOnce(&Rules) -> R) -> R {
        let fate = |n: &[u8; 10]| self.forgotten.get(n).copied();
        with(&Rules {
            read: &|p| fs::read(p),
            erased: &|d| cites(d).iter().any(|c| fate(&c.note).is_some_and(|f| f.everywhere)),
            erasures: self.forgotten.values().filter(|f| f.everywhere).count() as u64,
            retention: self.retention,
            now: self.day * 86400 + 5,
            cites: &cites,
            forgotten: &fate,
            limit: self.limit,
            large: self.large,
            stop: &|| self.asked.fetch_add(1, Relaxed) >= self.most,
            depot,
        })
    }

    fn pass(&self, c: &Computer, seen: &mut Seen) -> Result<Report, Error> {
        self.rules(None, |r| c.vault.copier().run(&c.cloud, false, seen, r))
    }

    fn sync(&self, c: &Computer) -> Report {
        let r = self.pass(c, &mut Seen::default()).unwrap();
        assert!(r.problems.is_empty(), "{:?}", r.problems);
        r
    }

    /// What the program does when a note is forgotten, here or elsewhere.
    fn clean(&self, c: &mut Computer) -> usize {
        let fate = |n: &[u8; 10]| self.forgotten.get(n).copied();
        let n = c.vault.sweep(&cites, &fate).unwrap();
        c.vault.compact(|d| !cites(d).iter().any(|c| fate(&c.note).is_some())).unwrap();
        n
    }
}

struct Place(PathBuf);

impl Place {
    fn new(name: &str) -> Place {
        let p = std::env::temp_dir().join(format!("paios-{}-objects-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(p.join("cloud")).unwrap();
        create(&p.join("a"), &p.join("state-a"), b"password", PasswordCost::TEST, random).unwrap();
        prepare_copy(&p.join("a"), &p.join("cloud")).unwrap();
        Place(p)
    }

    /// Opens the vault `name`, of the computer with the same name.
    fn open(&self, name: &str) -> Computer {
        self.open_with(name, &[])
    }

    fn open_with(&self, name: &str, copies: &[PathBuf]) -> Computer {
        let (root, cloud) = (self.0.join(name), self.0.join("cloud"));
        if !root.exists() {
            restore(&cloud, &root, None).unwrap();
        }
        let state = self.0.join(format!("state-{name}"));
        let (vault, opened) = Vault::open(&root, &state, copies, b"password", random).unwrap();
        assert!(opened.problems.iter().all(|p| p.contains("older copy")), "{:?}", opened.problems);
        Computer { vault, root, cloud }
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct Computer {
    vault: Vault,
    root: PathBuf,
    cloud: PathBuf,
}

impl Computer {
    fn objects(&self) -> Objects {
        self.vault.objects()
    }

    /// Attaches a new file to a note.
    fn attach(&mut self, note: u8, bytes: &[u8]) -> Stored {
        let s = store(&self.objects(), bytes);
        self.vault.append(&put(note, &s)).unwrap();
        s
    }
}

fn folder(root: &Path, s: &Stored) -> PathBuf {
    root.join("files").join(s.id.folder())
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for e in fs::read_dir(from).unwrap().map(|e| e.unwrap().path()) {
        let dest = to.join(e.file_name().unwrap());
        if e.is_dir() { copy(&e, &dest) } else { assert!(fs::copy(&e, &dest).is_ok()) }
    }
}

/// Every name below `files`, to find what should not be there.
fn names(root: &Path) -> Vec<String> {
    let (mut all, mut left) = (Vec::new(), vec![root.join("files")]);
    while let Some(dir) = left.pop() {
        for e in fs::read_dir(dir).into_iter().flatten().flatten() {
            if e.path().is_dir() {
                left.push(e.path());
            }
            all.push(e.path().strip_prefix(root.join("files")).unwrap().to_string_lossy().replace('\\', "/"));
        }
    }
    all.sort();
    all
}

#[test]
fn keeps_any_size_and_reads_from_any_point() {
    let p = Place::new("sizes");
    let c = p.open("a");
    let o = c.objects();
    for size in [0, 1, MB - 1, MB, MB + 1, 9 * MB, 64 * MB, 64 * MB + 7] {
        let bytes = content(size as u64, size);
        let mut to = o.create().unwrap();
        // In pieces that fit in nothing.
        bytes.chunks(777_777).for_each(|b| to.write_all(b).unwrap());
        let s = to.finish().unwrap();
        assert_eq!((s.size, s.id.device), (size as u64, c.vault.device()));
        assert!(o.has(&s.id, s.size) && !o.has(&s.id, s.size + 1) && (size == 0 || !o.has(&s.id, s.size - 1)));
        assert!(load(&o, &s.id, s.size).unwrap() == bytes, "{size}");
        o.check(&s.id, s.size, &s.digest).unwrap();
        assert!(o.check(&s.id, s.size, &[0; 32]).is_err());
        // The digest is of the content, and nothing else.
        let again = o.adopt(&s.id, s.size).unwrap();
        assert_eq!((again.size, again.digest), (s.size, s.digest));
        assert_ne!(again.id, s.id);

        let mut from = o.open(&s.id, s.size).unwrap();
        for at in [size / 2, size.saturating_sub(5), 0, size, size + 10, MB.min(size)] {
            from.seek(SeekFrom::Start(at as u64)).unwrap();
            let mut some = Vec::new();
            from.by_ref().take(20).read_to_end(&mut some).unwrap();
            let end = (at + 20).min(size);
            assert!(some == bytes[at.min(size)..end], "{at} of {size}");
        }
        assert_eq!(from.seek(SeekFrom::End(0)).unwrap(), s.size);
        assert!(from.seek(SeekFrom::Current(-(size as i64) - 1)).is_err());
        o.remove(&s.id).unwrap();
        o.remove(&again.id).unwrap();
        assert!(!o.has(&s.id, s.size) && matches!(o.open(&s.id, s.size), Err(Error::Away)));
    }
    assert!(o.list().unwrap().is_empty());
}

#[test]
fn every_alteration_is_noticed() {
    let p = Place::new("altered");
    let c = p.open("a");
    let o = c.objects();
    let (s, other) = (store(&o, &content(1, 2 * MB + 99)), store(&o, &content(1, 2 * MB + 99)));
    let file = folder(&c.root, &s).join("000000");
    let good = fs::read(&file).unwrap();
    assert!(!good.windows(16).any(|w| w == &content(1, 16)[..]), "nothing is in the clear");
    let bad = |bytes: &[u8], what: &str| {
        fs::write(&file, bytes).unwrap();
        assert!(load(&o, &s.id, s.size).is_err(), "{what}");
        assert!(o.check(&s.id, s.size, &s.digest).is_err(), "{what}");
    };
    // The first and last bytes of each salt, content and mark, and others.
    let marks = (0..3).flat_map(|b| [0, 23, 24, 40_000, BLOCK - 17, BLOCK - 16, BLOCK - 1].map(|i| b * BLOCK + i));
    for i in marks.map(|i| i as usize).filter(|i| *i < good.len()).chain([good.len() - 1]) {
        let mut b = good.clone();
        b[i] ^= 1;
        bad(&b, &format!("byte {i}"));
    }
    let (one, two) = (BLOCK as usize, 2 * BLOCK as usize);
    bad(&[&good[one..two], &good[..one], &good[two..]].concat(), "swapped");
    bad(&[&good[..one], &good[..one], &good[two..]].concat(), "repeated");
    bad(&good[..two], "cut at a block");
    bad(&good[..good.len() - 1], "cut");
    bad(&[&good[..], &[0]].concat(), "longer");
    bad(&fs::read(folder(&c.root, &other).join("000000")).unwrap(), "from another object with the same content");
    fs::write(&file, &good[..two]).unwrap();
    assert!(load(&o, &s.id, 2 * MB as u64).is_err(), "the end is part of what is sealed");
    // What is healthy is still read, around what is not.
    let mut b = good.clone();
    b[one + 100] ^= 1;
    fs::write(&file, &b).unwrap();
    let mut from = o.open(&s.id, s.size).unwrap();
    let mut some = vec![0; 99];
    from.seek(SeekFrom::Start(2 * MB as u64)).unwrap();
    from.read_exact(&mut some).unwrap();
    assert!(some == content(1, 2 * MB + 99)[2 * MB..]);
    fs::write(&file, &good).unwrap();
    o.check(&s.id, s.size, &s.digest).unwrap();
    // In the place of another object, or of another vault.
    fs::rename(folder(&c.root, &s), folder(&c.root, &other).with_file_name("0".repeat(32))).unwrap();
    let id = ObjectId { id: [0; 16], ..s.id };
    assert!(o.has(&id, s.size) && load(&o, &id, s.size).is_err());
}

#[test]
fn a_dropped_or_interrupted_one_leaves_nothing() {
    let p = Place::new("dropped");
    let c = p.open("a");
    let o = c.objects();
    let mut to = o.create().unwrap();
    to.write_all(&content(1, 20 * MB)).unwrap();
    assert!(o.list().unwrap().is_empty(), "not there before it is finished");
    drop(to);
    assert!(names(&c.root).len() == 1, "{:?}", names(&c.root));

    // The program stops with one half written.
    std::mem::forget(o.create().unwrap());
    let other = c.root.join("files/00000000000000ff/00000000000000000000000000000001.new");
    fs::create_dir_all(&other).unwrap();
    drop(c);
    let c = p.open("a");
    assert_eq!(names(&c.root).iter().filter(|n| n.ends_with(".new")).count(), 1);
    assert!(other.exists(), "of another device, that may be writing it now");
}

#[test]
fn only_what_nobody_cites_is_swept() {
    let p = Place::new("sweep");
    let mut c = p.open("a");
    let (kept, gone) = (c.attach(1, b"kept"), c.attach(2, b"gone"));
    let waiting = store(&c.objects(), b"uploaded, and the note is not written yet");
    let knows = Knows::default();
    assert_eq!(knows.clean(&mut c), 0);
    let knows = knows.forget(2, DAY, false);
    assert_eq!(knows.clean(&mut c), 1);
    let o = c.objects();
    assert!(o.has(&kept.id, 4) && !o.has(&gone.id, 4) && o.has(&waiting.id, waiting.size));

    // After a restart, one that was never cited goes. One from another device
    // may be on its way, so it waits.
    let strange = |n: u8| ObjectId { device: 7, id: [n; 16] };
    let place = |n| c.root.join("files").join(strange(n).folder());
    for n in [1, 2] {
        fs::create_dir_all(place(n)).unwrap();
        fs::write(place(n).join("000000"), "x").unwrap();
    }
    #[cfg(unix)]
    {
        let old = SystemTime::now() - Duration::from_secs(31 * 86400);
        fs::File::open(place(1)).unwrap().set_modified(old).unwrap();
        drop(c);
        c = p.open("a");
        assert_eq!(knows.clean(&mut c), 2);
        assert_eq!(c.objects().list().unwrap(), [strange(2), kept.id]);
    }

    // With a part of the log that cannot be read, nobody knows what it cites.
    let orphan = store(&c.objects(), b"orphan");
    drop(c);
    let log = p.0.join("a/log");
    let log = fs::read_dir(fs::read_dir(&log).unwrap().next().unwrap().unwrap().path()).unwrap();
    let log = log.map(|e| e.unwrap().path()).find(|p| p.extension().is_some_and(|e| e == "jsonl")).unwrap();
    let good = fs::read(&log).unwrap();
    fs::write(&log, &good[1..]).unwrap();
    let (mut v, _) = Vault::open(&p.0.join("a"), &p.0.join("state-a"), &[], b"password", random).unwrap();
    assert_eq!(v.sweep(&cites, &|_| None).unwrap(), 0);
    assert!(v.objects().has(&orphan.id, 6) && v.objects().has(&kept.id, 4));
}

#[test]
fn a_copy_has_the_files_too() {
    let p = Place::new("copy");
    let mut a = p.open("a");
    let bytes = content(5, 65 * MB);
    let (big, small, empty) = (a.attach(1, &bytes), a.attach(2, b"small"), a.attach(3, b""));
    // Attached to nothing yet, so it stays here.
    store(&a.objects(), b"waiting");
    let k = Knows::default();
    let mut seen = Seen::default();
    let lacks = k.rules(None, |r| a.vault.copier().lacks(&a.cloud, &mut seen, r)).unwrap();
    assert_eq!(lacks.len(), 3);
    let r = Knows { large: false, ..Knows::default() }.pass(&a, &mut seen).unwrap();
    assert_eq!((r.sent, r.objects_sent, r.pending), (1, 2, 1));
    let r = k.pass(&a, &mut seen).unwrap();
    assert_eq!((r.sent, r.objects_sent, r.pending, r.problems.len()), (0, 1, 0, 0));
    assert_eq!(k.sync(&a).objects_sent, 0);
    assert!(!names(&a.cloud).iter().any(|n| n.ends_with(".new")));

    // Another computer, by restoring and by receiving.
    let b = p.open("b");
    assert!(load(&b.objects(), &big.id, big.size).unwrap() == bytes);
    b.objects().check(&small.id, small.size, &small.digest).unwrap();
    b.objects().check(&empty.id, 0, &empty.digest).unwrap();
    let late = a.attach(4, &content(6, 2 * MB));
    k.sync(&a);
    let r = k.sync(&b);
    assert_eq!((r.received.len(), r.objects_received), (1, 1));
    b.objects().check(&late.id, late.size, &late.digest).unwrap();
}

#[test]
fn a_limit_leaves_them_in_the_copy_until_asked_for() {
    let p = Place::new("limit");
    let mut a = p.open("a");
    let b = p.open("b");
    let (big, small) = (a.attach(1, &content(1, 70 * MB)), a.attach(2, b"small"));
    Knows::default().sync(&a);
    let limited = Knows { limit: Some(MB as u64), ..Knows::default() };
    for _ in 0..2 {
        let r = limited.sync(&b);
        assert_eq!((r.waiting, r.missing.len(), r.pending), (vec![(big.id, big.size)], 0, 0));
    }
    let (o, c) = (b.objects(), b.vault.copier());
    assert!(o.has(&small.id, 5) && !o.has(&big.id, big.size));
    // Two people ask at once.
    std::thread::scope(|s| {
        for _ in 0..2 {
            s.spawn(|| assert!(c.fetch(&b.cloud, &big.id, big.size).unwrap()));
        }
    });
    o.check(&big.id, big.size, &big.digest).unwrap();
    assert!(limited.sync(&b).waiting.is_empty());
    assert!(!c.fetch(&b.cloud, &ObjectId { device: 1, id: [1; 16] }, 5).unwrap());
    assert!(matches!(c.fetch(&b.cloud.join("nowhere"), &big.id, big.size), Err(Error::Away)));

    // Not there yet is not a problem, for who did not write it.
    fs::remove_dir_all(folder(&a.cloud, &small)).unwrap();
    o.remove(&small.id).unwrap();
    assert_eq!(limited.sync(&b).missing, [(small.id, 5)]);
    assert_eq!(Knows::default().sync(&a).objects_sent, 1);
    // But for who wrote it, it is.
    fs::remove_dir_all(folder(&a.cloud, &small)).unwrap();
    a.objects().remove(&small.id).unwrap();
    let r = Knows::default().pass(&a, &mut Seen::default()).unwrap();
    assert!(r.problems[0].contains(&small.id.to_string()), "{:?}", r.problems);
}

#[test]
fn stopping_continues_from_the_same_part() {
    let p = Place::new("stop");
    let mut a = p.open("a");
    let b = p.open("b");
    let big = a.attach(1, &content(1, 130 * MB));
    for (c, other) in [(&a, "sent"), (&b, "received")] {
        let mut passes = 0;
        loop {
            let k = Knows { most: 3, ..Knows::default() };
            let r = k.pass(c, &mut Seen::default()).unwrap();
            assert!(r.problems.is_empty(), "{:?}", r.problems);
            passes += 1;
            if r.pending == 0 {
                break;
            }
            assert!(passes < 6, "{other}");
            // The notes did not wait.
            assert!(c.cloud.join("log").exists());
        }
        assert!(passes > 1);
    }
    b.objects().check(&big.id, big.size, &big.digest).unwrap();
}

#[test]
fn damage_is_repaired_from_the_healthy_side() {
    let p = Place::new("damage");
    let mut a = p.open("a");
    let bytes = content(1, 66 * MB);
    let s = a.attach(1, &bytes);
    let k = Knows::default();
    k.sync(&a);
    let b = p.open("b");
    let (mine, theirs) = (folder(&a.root, &s), folder(&a.cloud, &s));
    let good = fs::read(mine.join("000001")).unwrap();
    let mut bad = good.clone();
    bad[500] ^= 1;
    let whole = |root: &Path| fs::read(folder(root, &s).join("000001")).unwrap() == good;

    // Cut or missing, on either side: names and sizes are enough.
    for dir in [&mine, &theirs] {
        fs::write(dir.join("000001"), &good[..100]).unwrap();
        k.sync(&a);
        assert!(whole(&a.root) && whole(&a.cloud));
        fs::remove_file(dir.join("000001")).unwrap();
        k.sync(&a);
        assert!(whole(&a.root) && whole(&a.cloud));
    }
    // Altered here: who reads it finds out, and the next pass repairs it.
    fs::write(mine.join("000001"), &bad).unwrap();
    assert!(load(&a.objects(), &s.id, s.size).is_err());
    k.sync(&a);
    assert!(load(&a.objects(), &s.id, s.size).unwrap() == bytes && whole(&a.cloud));
    fs::write(mine.join("000001"), &bad).unwrap();
    assert!(load(&a.objects(), &s.id, s.size).is_err());
    assert!(a.vault.copier().fetch(&a.cloud, &s.id, s.size).unwrap());
    assert!(whole(&a.root));

    // Altered there, and somebody needs it: set aside, until a healthy one
    // comes. It never gets into a vault.
    fs::write(theirs.join("000001"), &bad).unwrap();
    b.objects().remove(&s.id).unwrap();
    let r = k.pass(&b, &mut Seen::default()).unwrap();
    assert!(r.problems[0].contains("damaged"), "{:?}", r.problems);
    assert!(!b.objects().has(&s.id, s.size) && theirs.join("000001.damaged").exists());
    k.sync(&a);
    assert!(whole(&a.cloud) && !theirs.join("000001.damaged").exists());
    k.sync(&b);
    b.objects().check(&s.id, s.size, &s.digest).unwrap();

    // Damaged here before it was ever sent: a bad one is not sent.
    fs::write(mine.join("000001"), &bad).unwrap();
    fs::remove_file(theirs.join("000001")).unwrap();
    let r = k.pass(&a, &mut Seen::default()).unwrap();
    assert!(r.problems.iter().any(|m| m.contains("damaged")), "{:?}", r.problems);
    assert!(!theirs.join("000001").exists());
    k.sync(&b);
    k.sync(&a);
    assert!(whole(&a.root) && whole(&a.cloud) && whole(&b.root));

    // Silent damage on both sides, in different parts.
    fs::write(mine.join("000001"), &bad).unwrap();
    let first = fs::read(theirs.join("000000")).unwrap();
    let mut worse = first.clone();
    worse[9] ^= 1;
    fs::write(theirs.join("000000"), worse).unwrap();
    let r = k.rules(None, |r| a.vault.copier().examine(&a.cloud, &mut Seen::default(), r)).unwrap();
    assert!(r.problems.is_empty(), "{:?}", r.problems);
    assert!(whole(&a.root) && fs::read(theirs.join("000000")).unwrap() == first);
}

#[test]
fn forgotten_files_leave_when_they_must() {
    for everywhere in [false, true] {
        let p = Place::new(&format!("forget-{everywhere}"));
        let mut a = p.open("a");
        let (s, kept) = (a.attach(1, b"forget me"), a.attach(2, b"kept"));
        Knows::on(DAY).sync(&a);
        let mut b = p.open("b");
        Knows::on(DAY).sync(&b);

        let k = Knows::on(DAY + 2).forget(1, DAY + 2, everywhere);
        assert_eq!(k.clean(&mut a), 1);
        // The other computer still has it, and has not heard. It may even send it again.
        fs::remove_dir_all(folder(&a.cloud, &s)).unwrap();
        Knows::on(DAY + 2).sync(&b);
        assert!(folder(&a.cloud, &s).exists());
        k.sync(&a);
        // A version of before needs it, unless it is to leave everywhere.
        assert_eq!(folder(&a.cloud, &s).exists(), !everywhere);
        k.sync(&b);
        k.clean(&mut b);
        assert!(!folder(&b.root, &s).exists() && !folder(&a.root, &s).exists());
        assert_eq!(folder(&a.cloud, &s).exists(), !everywhere);

        // It comes back with that day, and only with it.
        let back = |day: Option<&str>, to: &str| restore(&a.cloud, &p.0.join(to), day).unwrap();
        if !everywhere {
            assert_eq!(back(Some("2024-10-04"), "past").objects, 2);
            let past = p.open("past");
            past.objects().check(&s.id, s.size, &s.digest).unwrap();
            // And goes with the last version that has it.
            let old = SystemTime::now() - Duration::from_secs(3 * 86400);
            for f in fs::read_dir(a.cloud.join("versions/files")).unwrap() {
                fs::File::options().write(true).open(f.unwrap().path()).unwrap().set_modified(old).unwrap();
            }
            for day in (DAY + 3..DAY + 500).step_by(7) {
                Knows::on(day).forget(1, DAY + 2, false).sync(&a);
            }
        }
        assert!(!folder(&a.cloud, &s).exists());
        for root in [&a.root, &b.root, &a.cloud] {
            assert!(folder(root, &kept).exists());
        }
    }
}

#[test]
fn the_other_computer_hears_of_it_while_opening() {
    let p = Place::new("opening");
    let mut a = p.open("a");
    let s = a.attach(1, b"forget me");
    Knows::default().sync(&a);
    drop(p.open("b"));
    let k = Knows { retention: Retention::NONE, ..Knows::default() }.forget(1, DAY, false);
    k.clean(&mut a);
    k.sync(&a);
    assert!(!folder(&a.cloud, &s).exists());
    // The record is gone before anybody could ask what it had.
    let mut b = p.open_with("b", std::slice::from_ref(&a.cloud));
    assert!(folder(&b.root, &s).exists());
    assert_eq!(b.vault.sweep(&cites, &|_| None).unwrap(), 1);
}

#[test]
fn files_of_a_dead_device() {
    let p = Place::new("dead");
    let mut dead = p.open("a");
    let (s, lost) = (dead.attach(1, b"of a computer that is gone"), dead.attach(2, b"kept"));
    Knows::default().sync(&dead);
    let mut b = p.open("b");
    drop(dead);
    // In the copy, without any record: maybe its note is on the way.
    let strange = ObjectId { device: 7, id: [7; 16] };
    let strange = b.cloud.join("files").join(strange.folder());
    fs::create_dir_all(&strange).unwrap();
    fs::write(strange.join("000000"), "x").unwrap();

    let none = |day| Knows { retention: Retention::NONE, ..Knows::on(day) };
    let k = none(DAY + 1).forget(1, DAY, true);
    assert_eq!(k.clean(&mut b), 1);
    k.sync(&b);
    assert!(folder(&b.cloud, &s).exists(), "for 30 days");
    assert!(!folder(&b.root, &s).exists(), "and does not come back");
    none(DAY + 31).forget(1, DAY, true).sync(&b);
    assert!(!folder(&b.cloud, &s).exists());
    assert!(folder(&b.cloud, &lost).exists() && strange.exists());

    // The daily versions have its records for ever, and the forgetting too.
    let s = Stored { ..lost };
    for day in (DAY + 32..DAY + 500).step_by(7) {
        Knows::on(day).forget(1, DAY, true).forget(2, DAY + 40, false).sync(&b);
    }
    assert!(!folder(&b.cloud, &s).exists());
}

#[test]
fn an_older_vault_comes_back_as_another_device() {
    let p = Place::new("older");
    let mut a = p.open("a");
    let first = a.attach(1, b"first");
    Knows::default().sync(&a);
    let old = p.0.join("old");
    copy(&a.root, &old);
    let second = a.attach(2, b"second");
    Knows::default().sync(&a);
    let device = a.vault.device();
    drop(a);
    fs::remove_dir_all(p.0.join("a")).unwrap();
    copy(&old, &p.0.join("a"));
    let mut a = p.open("a");
    assert_ne!(a.vault.device(), device);
    Knows::default().clean(&mut a);
    for _ in 0..2 {
        Knows::default().sync(&a);
    }
    for s in [&first, &second] {
        a.objects().check(&s.id, s.size, &s.digest).unwrap();
        assert!(folder(&a.cloud, s).exists());
    }
    // It may not use them in another note, but makes its own.
    assert_eq!(a.objects().adopt(&second.id, second.size).unwrap().id.device, a.vault.device());
}

#[test]
fn two_computers_meet_in_any_order() {
    // Each step is one of: a writes, b writes, a syncs, b syncs, a forgets.
    for order in (0..729u32).step_by(5) {
        let p = Place::new(&format!("order-{order}"));
        let (mut a, mut b) = (p.open("a"), p.open("b"));
        let shared = a.attach(9, b"shared");
        Knows::default().sync(&a);
        Knows::default().sync(&b);
        let (mut left, mut all) = (order, vec![]);
        let forgets = |k: Knows, yes: bool| if yes { k.forget(9, DAY, order % 2 == 0) } else { k };
        // What each one has heard.
        let (mut by_a, mut by_b) = (false, false);
        for step in 0..6 {
            match left % 3 {
                0 => {
                    let c = if step % 2 == 0 { &mut a } else { &mut b };
                    all.push(c.attach(step, &[step; 99]));
                }
                1 if step == 3 => {
                    by_a = true;
                    forgets(Knows::default(), true).clean(&mut a);
                }
                1 => drop(forgets(Knows::default(), by_a).sync(&a)),
                _ => {
                    forgets(Knows::default(), by_b).sync(&b);
                    by_b = by_a;
                    forgets(Knows::default(), by_b).clean(&mut b);
                }
            }
            left /= 3;
        }
        for _ in 0..3 {
            forgets(Knows::default(), by_a).sync(&a);
            forgets(Knows::default(), by_a).sync(&b);
            forgets(Knows::default(), by_a).clean(&mut b);
        }
        for s in &all {
            for c in [&a, &b] {
                c.objects().check(&s.id, s.size, &s.digest).unwrap_or_else(|e| panic!("{order}: {e}"));
            }
            assert!(folder(&a.cloud, s).join("000000").exists(), "{order}");
        }
        for c in [&a, &b] {
            assert_eq!(c.objects().has(&shared.id, shared.size), !by_a, "{order}");
        }
        if by_a && order % 2 == 0 {
            assert!(!folder(&a.cloud, &shared).exists(), "{order}");
        }
    }
}

/// A place outside, whose folder on this computer only has the notes.
struct Outside(PathBuf);

impl Depot for Outside {
    fn list(&self) -> io::Result<Vec<(String, u64)>> {
        let all = names(&self.0).into_iter().map(|n| (n.clone(), self.0.join("files").join(n)));
        Ok(all.filter(|(_, p)| p.is_file()).map(|(n, p)| (n, p.metadata().unwrap().len())).collect())
    }
    fn get(&self, names: &[String], to: &Path) -> io::Result<()> {
        for n in names.iter().filter(|n| self.0.join("files").join(n).exists()) {
            fs::create_dir_all(to.join(n).parent().unwrap())?;
            fs::copy(self.0.join("files").join(n), to.join(n))?;
        }
        Ok(())
    }
    fn put(&self, from: &Path, names: &[String]) -> io::Result<()> {
        for n in names {
            let to = self.0.join("files").join(n);
            fs::create_dir_all(to.parent().unwrap())?;
            fs::copy(from.join(n), to)?;
        }
        Ok(())
    }
    fn remove(&self, names: &[String]) -> io::Result<()> {
        names.iter().try_for_each(|n| fs::remove_file(self.0.join("files").join(n)))
    }
}

/// One that fails at once, as without a network.
struct Nowhere;

impl Depot for Nowhere {
    fn list(&self) -> io::Result<Vec<(String, u64)>> {
        Err(io::Error::other("no network"))
    }
    fn get(&self, _: &[String], _: &Path) -> io::Result<()> {
        unreachable!()
    }
    fn put(&self, _: &Path, _: &[String]) -> io::Result<()> {
        unreachable!()
    }
    fn remove(&self, _: &[String]) -> io::Result<()> {
        unreachable!()
    }
}

#[test]
fn a_mirror_without_the_objects() {
    let p = Place::new("mirror");
    let mut a = p.open("a");
    let (big, small) = (a.attach(1, &content(1, 65 * MB)), a.attach(2, b"small"));
    let far = Outside(p.0.join("far"));
    let pass = |k: &Knows, c: &Computer, depot: &dyn Depot| {
        k.rules(Some(depot), |r| c.vault.copier().run(&c.cloud, false, &mut Seen::default(), r)).unwrap()
    };
    let r = pass(&Knows::default(), &a, &Nowhere);
    assert_eq!((r.sent, r.objects_sent), (1, 0), "the notes go anyway");
    assert!(r.problems[0].contains("no network"));
    assert_eq!(pass(&Knows::default(), &a, &far).objects_sent, 2);
    assert!(names(&a.cloud).is_empty(), "no second copy on this disk");

    let Restored { objects, waiting, problems, .. } =
        restore_with(&a.cloud, &p.0.join("b"), None, Some(MB as u64), Some(&far)).unwrap();
    assert_eq!((objects, waiting, problems.len()), (1, vec![(big.id, big.size)], 0));
    let b = p.open("b");
    assert!(b.vault.copier().fetch_from(&far, &big.id, big.size).unwrap());
    b.objects().check(&big.id, big.size, &big.digest).unwrap();
    b.objects().check(&small.id, small.size, &small.digest).unwrap();

    // Altered outside, it is not taken, and examining repairs it.
    let file = folder(&far.0, &small).join("000000");
    let mut bad = fs::read(&file).unwrap();
    bad[30] ^= 1;
    fs::write(&file, &bad).unwrap();
    b.objects().remove(&small.id).unwrap();
    assert!(b.vault.copier().fetch_from(&far, &small.id, small.size).is_err());
    let k = Knows::default();
    k.rules(Some(&far), |r| a.vault.copier().examine(&a.cloud, &mut Seen::default(), r)).unwrap();
    assert!(b.vault.copier().fetch_from(&far, &small.id, small.size).unwrap());

    let k = Knows::default().forget(1, DAY, true);
    k.clean(&mut a);
    pass(&k, &a, &far);
    assert!(!folder(&far.0, &big).join("000000").exists() && folder(&far.0, &small).join("000000").exists());
}

/// How long it takes and how much memory. Uses TMPDIR, and at most 2.1 GB:
/// `cargo test --release -p paios-vault --test objects -- --ignored --nocapture measure`
#[test]
#[ignore = "takes a minute, and says nothing about being right"]
fn measure() {
    let peak = || {
        let all = fs::read_to_string("/proc/self/status").unwrap_or_default();
        all.lines().find(|l| l.starts_with("VmHWM")).unwrap_or("").to_string()
    };
    let p = Place::new("measure");
    let mut a = p.open("a");
    let block = content(1, MB);
    println!("before: {}", peak());
    let time = |what: &str, mb: usize, work: &mut dyn FnMut()| {
        let began = std::time::Instant::now();
        work();
        let s = began.elapsed().as_secs_f64();
        println!("{what}: {s:.3} s, {:.0} MB/s, {}", mb as f64 / s, peak());
    };
    for mb in [2048, 1024] {
        let o = a.objects();
        let mut made = None;
        time(&format!("write {mb} MB"), mb, &mut || {
            let mut to = o.create().unwrap();
            (0..mb).for_each(|_| to.write_all(&block).unwrap());
            made = Some(to.finish().unwrap());
        });
        let s = made.unwrap();
        time("read", mb, &mut || {
            assert_eq!(io::copy(&mut o.open(&s.id, s.size).unwrap(), &mut io::sink()).unwrap(), s.size);
        });
        time("check", mb, &mut || o.check(&s.id, s.size, &s.digest).unwrap());
        if mb == 2048 {
            o.remove(&s.id).unwrap();
            continue;
        }
        a.vault.append(&put(1, &s)).unwrap();
        time("send", mb, &mut || drop(Knows::default().sync(&a)));
        o.remove(&s.id).unwrap();
        time("receive", mb, &mut || drop(Knows::default().sync(&a)));
        o.remove(&s.id).unwrap();
        fs::remove_dir_all(a.cloud.join("files")).unwrap();
    }
    // Only names and sizes matter here, so most are not real.
    let mut records = Vec::new();
    for n in 0..100_000u128 {
        let s = Stored { id: ObjectId { device: 5, id: n.to_be_bytes() }, size: 1, digest: [0; 32] };
        for root in [&a.root, &a.cloud] {
            fs::create_dir_all(folder(root, &s)).unwrap();
            fs::write(folder(root, &s).join("000000"), [0; 41]).unwrap();
        }
        records.extend(put((n % 250) as u8, &s));
    }
    fs::remove_dir_all(a.cloud.join("log")).unwrap();
    a.vault.append(&records).unwrap();
    let (k, mut seen) = (Knows { retention: Retention::NONE, ..Knows::default() }, Seen::default());
    for what in ["first pass, 100,000 objects", "second pass", "third pass"] {
        time(what, 0, &mut || drop(k.pass(&a, &mut seen).unwrap()));
    }
}

/// Stops at each step, in debug builds, where the vault counts them.
#[cfg(debug_assertions)]
mod interrupted {
    use super::*;
    use paios_vault::faults::{crash_after, disk};

    /// Does it with a stop at every step, and then checks what was left.
    fn at_every_step(name: &str, before: impl Fn(&Place), work: impl Fn(&Place) -> bool, after: impl Fn(&Place, bool)) {
        // All of them with small files, and some with one of several parts.
        let big = name.ends_with("big");
        for n in (0..).step_by(if big { 17 } else { 1 }) {
            assert!(n < 3000, "never ends");
            let p = Place::new(&format!("{name}-{n}"));
            before(&p);
            crash_after(Some(n));
            let done = work(&p);
            let left = crash_after(None);
            after(&p, done);
            if left != Some(0) {
                assert!(done && n > 5, "{name} took {n} steps");
                return;
            }
        }
    }

    fn attached(p: &Place, sizes: &[usize]) -> Vec<Stored> {
        let mut a = p.open("a");
        sizes.iter().zip(1..).map(|(size, n)| a.attach(n, &content(n.into(), *size))).collect()
    }

    /// What the notes of a vault cite, all there and healthy.
    fn cited(c: &Computer) -> usize {
        let all: Vec<Citation> = c.vault.records().unwrap().iter().flat_map(|r| cites(&r.data)).collect();
        for x in &all {
            load(&c.objects(), &x.object, x.size).unwrap();
        }
        all.len()
    }

    #[test]
    fn writing() {
        let work = |p: &Place| {
            // Opened before: this is about the object and its note.
            let steps = crash_after(None);
            let mut c = p.open("a");
            crash_after(steps);
            let made = c.objects().create().map_err(io::Error::other).and_then(|mut to| {
                to.write_all(&content(1, 9 * MB))?;
                to.finish().map_err(io::Error::other)
            });
            made.is_ok_and(|s| c.vault.append(&put(1, &s)).is_ok())
        };
        at_every_step(
            "writing",
            |_| {},
            work,
            |p, done| {
                let mut c = p.open("a");
                assert!(!names(&c.root).iter().any(|n| n.ends_with(".new")));
                Knows::default().clean(&mut c);
                assert_eq!((cited(&c), c.objects().list().unwrap().len()), (usize::from(done), usize::from(done)));
            },
        );
    }

    fn copying(sending: &str, receiving: &str, size: usize) {
        let before = |p: &Place| drop(attached(p, &[3, size]));
        let run = |c: &Computer| Knows::default().pass(c, &mut Seen::default()).is_ok_and(|r| r.problems.is_empty());
        let work = |p: &Place| {
            let steps = crash_after(None);
            let c = p.open("a");
            crash_after(steps);
            run(&c)
        };
        at_every_step(sending, before, work, |p, _| {
            let a = p.open("a");
            assert_eq!(cited(&a), 2);
            Knows::default().sync(&a);
            assert!(!names(&a.cloud).iter().any(|n| n.ends_with(".new")), "{:?}", names(&a.cloud));
            assert_eq!(cited(&p.open("b")), 2);
        });
        let before = |p: &Place| {
            drop(p.open("b"));
            attached(p, &[3, size]);
            Knows::default().sync(&p.open("a"));
        };
        let work = |p: &Place| {
            let steps = crash_after(None);
            let c = p.open("b");
            crash_after(steps);
            run(&c)
        };
        at_every_step(receiving, before, work, |p, _| {
            let b = p.open("b");
            Knows::default().sync(&b);
            assert_eq!(cited(&b), 2);
            assert!(!names(&b.root).iter().any(|n| n.ends_with(".new")), "{:?}", names(&b.root));
        });
    }

    #[test]
    fn copying_small() {
        copying("sending", "receiving", 2 * MB);
    }

    #[test]
    fn copying_big() {
        copying("sending-big", "receiving-big", 64 * MB + 5);
    }

    #[test]
    fn restoring() {
        let before = |p: &Place| {
            attached(p, &[3, 2 * MB]);
            Knows::default().sync(&p.open("a"));
        };
        let bring = |p: &Place| restore(&p.0.join("cloud"), &p.0.join("b"), None).is_ok_and(|r| r.problems.is_empty());
        at_every_step("restoring", before, bring, |p, done| {
            // Without vault.json it is not taken for a vault, and continues.
            if !p.0.join("b/vault.json").exists() {
                assert!(!done && bring(p));
            }
            let b = p.open("b");
            Knows::default().sync(&b);
            assert_eq!(cited(&b), 2);
        });
    }

    fn erasing(name: &str, size: usize) {
        let k = || Knows::default().forget(1, DAY, true).forget(2, DAY, true);
        let before = |p: &Place| {
            attached(p, &[3, size, 7]);
            Knows::default().sync(&p.open("a"));
        };
        let work = |p: &Place| {
            let steps = crash_after(None);
            let mut c = p.open("a");
            crash_after(steps);
            let k = k();
            let fate = |n: &[u8; 10]| k.forgotten.get(n).copied();
            c.vault.sweep(&cites, &fate).is_ok()
                && c.vault.compact(|d| !cites(d).iter().any(|c| fate(&c.note).is_some())).is_ok()
                && k.pass(&c, &mut Seen::default()).is_ok_and(|r| r.problems.is_empty())
        };
        at_every_step(name, before, work, |p, _| {
            let mut a = p.open("a");
            k().clean(&mut a);
            k().sync(&a);
            assert_eq!(cited(&a), 1);
            for root in [&a.root, &a.cloud] {
                let left = names(root);
                assert!(left.len() == 3, "the device, one object and its part: {left:?}");
            }
        });
    }

    #[test]
    fn erasing_small() {
        erasing("erasing", MB);
    }

    #[test]
    fn erasing_big() {
        erasing("erasing-big", 65 * MB);
    }

    #[test]
    fn a_full_disk_never_stops_the_notes() {
        let p = Place::new("full");
        let all = attached(&p, &[3, 40 * MB, 70 * MB, 130 * MB]);
        let a = p.open("a");
        disk(Some((a.cloud.clone(), 150 * MB as u64)));
        let mut seen = Seen::default();
        let r = Knows::default().pass(&a, &mut seen).unwrap();
        assert!(r.sent == 1 && r.problems[0].contains("no room"), "{:?}", r.problems);
        assert!(folder(&a.cloud, &all[0]).exists());
        assert!(!folder(&a.cloud, &all[3]).exists(), "what did not fit takes no room");
        // Not tried again at once, which would only wear the disk.
        disk(None);
        assert_eq!(Knows::default().pass(&a, &mut seen).unwrap().objects_sent, 0);
        seen.retry();
        let r = Knows::default().pass(&a, &mut seen).unwrap();
        assert_eq!((r.pending, r.problems.len()), (0, 0));

        // The same while receiving and restoring.
        let b = p.0.join("b");
        disk(Some((b.clone(), 150 * MB as u64)));
        let r = restore(&a.cloud, &b, None).unwrap();
        assert!(r.objects >= 1 && r.problems[0].contains("no room"), "{:?}", r.problems);
        let c = p.open("b");
        let r = Knows::default().pass(&c, &mut Seen::default()).unwrap();
        assert!(r.problems[0].contains("no room"));
        assert!(!c.objects().has(&all[3].id, all[3].size));
        disk(None);
        Knows::default().sync(&c);
        assert_eq!(cited(&c), 4);

        // A new one that does not fit is refused, and leaves nothing.
        disk(Some((c.root.clone(), 260 * MB as u64)));
        let mut to = c.objects().create().unwrap();
        let e = (0..60).try_for_each(|_| to.write_all(&content(1, MB))).unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::StorageFull);
        assert!(to.finish().is_err());
        assert_eq!(c.objects().list().unwrap().len(), 4);
        disk(None);
    }
}
