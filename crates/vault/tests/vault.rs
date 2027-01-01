//! The promises of the vault, checked against power cuts, damage and copies.

use paios_crypto::PasswordCost;
use paios_vault::{Error, Opened, Vault, change_password, create};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

static COUNTER: AtomicU64 = AtomicU64::new(1);

/// Never repeats, which is all the tests need.
fn random(out: &mut [u8]) -> std::io::Result<()> {
    let n = COUNTER.fetch_add(1, Relaxed).to_le_bytes();
    out.iter_mut().enumerate().for_each(|(i, b)| *b = n[i % 8].wrapping_mul(i as u8 | 1).wrapping_add(i as u8));
    Ok(())
}

struct Place(PathBuf);

impl Place {
    fn new(name: &str) -> Place {
        let p = std::env::temp_dir().join(format!("paios-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        create(&p.join("vault"), b"password", PasswordCost::TEST, random).unwrap();
        Place(p)
    }
    fn vault(&self) -> PathBuf {
        self.0.join("vault")
    }
    fn open(&self) -> (Vault, Opened) {
        self.open_as("state")
    }
    fn open_as(&self, state: &str) -> (Vault, Opened) {
        Vault::open(&self.vault(), &self.0.join(state), b"password", random).unwrap()
    }
    fn files(&self) -> Vec<PathBuf> {
        let mut v: Vec<PathBuf> = fs::read_dir(self.vault().join("log"))
            .unwrap()
            .flat_map(|d| fs::read_dir(d.unwrap().path()).unwrap().map(|f| f.unwrap().path()))
            .collect();
        v.sort();
        v
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for e in fs::read_dir(from).unwrap().map(|e| e.unwrap().path()) {
        let dest = to.join(e.file_name().unwrap());
        if e.is_dir() {
            copy(&e, &dest)
        } else {
            let _ = fs::copy(&e, &dest).unwrap();
        }
    }
}

fn rec(s: &str) -> Vec<Vec<u8>> {
    vec![s.as_bytes().to_vec()]
}

fn texts(o: &Opened) -> Vec<String> {
    o.records.iter().map(|r| String::from_utf8(r.data.clone()).unwrap()).collect()
}

#[test]
fn keeps_and_hides() {
    let p = Place::new("keeps");
    {
        let (mut v, o) = p.open();
        assert!(o.records.is_empty() && o.problems.is_empty());
        assert_eq!(v.append(&rec("first secret")).unwrap(), 1);
        assert_eq!(v.append(&[b"second".to_vec(), b"third".to_vec()]).unwrap(), 2);
        assert!(matches!(Vault::open(&p.vault(), &p.0.join("state"), b"password", random), Err(Error::InUse)));
    }
    let (mut v, o) = p.open();
    assert_eq!(texts(&o), ["first secret", "second", "third"]);
    assert!(o.problems.is_empty(), "{:?}", o.problems);
    assert_eq!(v.append(&rec("fourth")).unwrap(), 4);
    for f in p.files().iter().chain([&p.vault().join("vault.json")]) {
        let raw = fs::read(f).unwrap();
        assert!(!raw.windows(6).any(|w| w == b"secret" || w == b"second"));
    }
    assert!(create(&p.vault(), b"x", PasswordCost::TEST, random).is_err());
}

#[test]
fn password_change_and_altered_header() {
    let p = Place::new("password");
    p.open().0.append(&rec("note")).unwrap();
    let state = p.0.join("state");
    assert!(matches!(
        change_password(&p.vault(), b"bad", b"new", PasswordCost::TEST, random),
        Err(Error::WrongPassword)
    ));
    change_password(&p.vault(), b"password", b"new", PasswordCost::TEST, random).unwrap();
    assert!(matches!(Vault::open(&p.vault(), &state, b"password", random), Err(Error::WrongPassword)));
    assert_eq!(texts(&Vault::open(&p.vault(), &state, b"new", random).unwrap().1), ["note"]);
    // No altered byte of the header opens the vault, nor brings it down.
    let file = p.vault().join("vault.json");
    let good = fs::read(&file).unwrap();
    for i in 0..good.len() - 1 {
        let mut bad = good.clone();
        bad[i] ^= 1;
        fs::write(&file, &bad).unwrap();
        assert!(Vault::open(&p.vault(), &state, b"new", random).is_err(), "byte {i}");
    }
}

#[test]
fn a_power_cut_at_any_byte_loses_nothing_confirmed() {
    let p = Place::new("cut");
    let mut sizes = Vec::new();
    {
        let (mut v, _) = p.open();
        for i in 0..4 {
            v.append(&rec(&format!("note {i}"))).unwrap();
            sizes.push(fs::metadata(&p.files()[0]).unwrap().len() as usize);
        }
    }
    let (file, whole) = (p.files()[0].clone(), fs::read(&p.files()[0]).unwrap());
    for cut in 0..whole.len() {
        fs::write(&file, &whole[..cut]).unwrap();
        // A cut happens while writing, before the device notes its progress.
        let _ = fs::remove_dir_all(p.0.join("state"));
        let state = p.0.join("state").join(paios_vault::id(&p.vault()).unwrap());
        fs::create_dir_all(&state).unwrap();
        let device = file.parent().unwrap().file_name().unwrap().to_str().unwrap();
        fs::write(state.join("device.json"), format!("{{\"device\":\"{device}\",\"seq\":0}}")).unwrap();

        let confirmed = sizes.iter().filter(|s| **s <= cut).count();
        let (mut v, o) = p.open();
        assert_eq!(o.records.len(), confirmed, "cut at {cut}");
        assert!(o.problems.is_empty(), "{:?}", o.problems);
        assert_eq!(v.append(&rec("after")).unwrap(), confirmed as u64 + 1);
        drop(v);
        let (_, o) = p.open();
        assert_eq!(o.records.len(), confirmed + 1, "cut at {cut}");
        assert!(o.problems.is_empty(), "{:?}", o.problems);
        for f in p.files() {
            fs::remove_file(f).unwrap();
        }
    }
}

#[test]
fn damage_is_reported_and_contained() {
    let p = Place::new("damage");
    {
        let (mut v, _) = p.open();
        (0..4).for_each(|i| assert_eq!(v.append(&rec(&format!("note {i}"))).unwrap(), i + 1));
    }
    let (file, whole) = (p.files()[0].clone(), fs::read(&p.files()[0]).unwrap());
    let header = whole.iter().position(|b| *b == b'\n').unwrap() + 1;
    for i in 0..whole.len() - 1 {
        let mut bad = whole.clone();
        bad[i] ^= 1;
        fs::write(&file, &bad).unwrap();
        // Read as another device, which never changes the file.
        let (_, o) = p.open_as("other");
        assert!(!o.problems.is_empty(), "silent damage at byte {i}");
        // A broken line end joins two lines, hence two notes at most.
        let least = if i < header { 0 } else { 2 };
        assert!(o.records.len() >= least, "byte {i}: {}", o.records.len());
        assert!(texts(&o).iter().all(|t| t.starts_with("note ")));
    }
    // Lines removed, swapped or repeated are noticed too.
    let lines: Vec<&[u8]> = whole.split_inclusive(|b| *b == b'\n').collect();
    for order in [&[0, 1, 3, 4][..], &[0, 2, 1, 3, 4], &[0, 1, 1, 2, 3, 4], &[0, 2, 3, 4]] {
        fs::write(&file, order.iter().flat_map(|i| lines[*i]).copied().collect::<Vec<_>>()).unwrap();
        assert!(!p.open_as("other").1.problems.is_empty(), "{order:?}");
    }
    // The owner sets an unreadable end aside and goes on.
    let mut bad = whole.clone();
    let n = bad.len();
    bad[n - 20] ^= 1;
    fs::write(&file, &bad).unwrap();
    let (mut v, o) = p.open();
    assert_eq!(o.records.len(), 3);
    assert!(file.with_extension("damaged").exists());
    drop(o);
    v.append(&rec("new")).unwrap();
}

#[test]
fn an_old_copy_becomes_another_device() {
    let p = Place::new("restore");
    p.open().0.append(&rec("one")).unwrap();
    copy(&p.vault(), &p.0.join("backup"));
    let first = {
        let (mut v, _) = p.open();
        v.append(&rec("two")).unwrap();
        v.device()
    };
    let newest = p.0.join("newest");
    copy(&p.vault(), &newest);
    fs::remove_dir_all(p.vault()).unwrap();
    copy(&p.0.join("backup"), &p.vault());
    let (mut v, o) = p.open();
    assert_eq!(texts(&o), ["one"]);
    assert!(o.problems.iter().any(|m| m.contains("older copy")));
    assert_ne!(v.device(), first);
    v.append(&rec("three")).unwrap();
    drop(v);
    // Later the lost part shows up, and everything fits together.
    copy(&newest, &p.vault());
    let (_, o) = p.open();
    let mut t = texts(&o);
    t.sort();
    assert_eq!(t, ["one", "three", "two"]);
    assert!(o.problems.is_empty(), "{:?}", o.problems);
}

#[test]
fn two_devices_join_by_copying_files() {
    let p = Place::new("devices");
    p.open().0.append(&rec("a1")).unwrap();
    p.open_as("laptop").0.append(&rec("b1")).unwrap();
    p.open().0.append(&rec("a2")).unwrap();
    let (_, o) = p.open_as("laptop");
    assert!(o.problems.is_empty(), "{:?}", o.problems);
    assert_eq!(o.records.len(), 3);
    assert_eq!(p.files().len(), 2);
}

#[test]
fn files_rotate_and_forgetting_erases() {
    let p = Place::new("rotate");
    let big = "x".repeat(900_000);
    {
        let (mut v, _) = p.open();
        for i in 0..12 {
            v.append(&rec(&format!("{i} {big}"))).unwrap();
        }
    }
    assert_eq!(p.files().len(), 3);
    let before: u64 = p.files().iter().map(|f| fs::metadata(f).unwrap().len()).sum();
    {
        let (mut v, _) = p.open();
        assert_eq!(v.compact(|d| !d.starts_with(b"3 ")).unwrap(), 1);
        assert_eq!(v.append(&rec("after")).unwrap(), 13);
    }
    let after: u64 = p.files().iter().map(|f| fs::metadata(f).unwrap().len()).sum();
    assert!(before - after > 1_000_000);
    assert_eq!(p.files().len(), 4);
    let (_, o) = p.open();
    assert!(o.problems.is_empty(), "{:?}", o.problems);
    assert_eq!(o.records.len(), 12);
    fs::remove_file(&p.files()[1]).unwrap();
    assert!(p.open().1.problems.iter().any(|m| m.contains("missing")));
}
