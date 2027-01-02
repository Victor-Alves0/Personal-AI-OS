//! The promises of the vault, checked against power cuts, damage and copies.

use paios_crypto::PasswordCost;
use paios_vault::{
    Error, Opened, Report, Retention, Rules, Seen, Vault, change_password, change_recovery, check_owner, code, create,
    has_recovery, prepare_copy, recover, restore, trust, versions,
};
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
        create(&p.join("vault"), &p.join("state"), b"password", PasswordCost::TEST, random).unwrap();
        Place(p)
    }
    fn vault(&self) -> PathBuf {
        self.0.join("vault")
    }
    fn open(&self) -> (Vault, Opened) {
        self.open_as("state")
    }
    fn open_as(&self, state: &str) -> (Vault, Opened) {
        Vault::open(&self.vault(), &self.0.join(state), &[], b"password", random).unwrap()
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
        assert!(matches!(Vault::open(&p.vault(), &p.0.join("state"), &[], b"password", random), Err(Error::InUse)));
    }
    let (mut v, o) = p.open();
    assert_eq!(texts(&o), ["first secret", "second", "third"]);
    assert!(o.problems.is_empty(), "{:?}", o.problems);
    assert_eq!(v.append(&rec("fourth")).unwrap(), 4);
    for f in p.files().iter().chain([&p.vault().join("vault.json")]) {
        let raw = fs::read(f).unwrap();
        assert!(!raw.windows(6).any(|w| w == b"secret" || w == b"second"));
    }
    assert!(create(&p.vault(), &p.0.join("state"), b"x", PasswordCost::TEST, random).is_err());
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
    assert!(matches!(Vault::open(&p.vault(), &state, &[], b"password", random), Err(Error::WrongPassword)));
    assert_eq!(texts(&Vault::open(&p.vault(), &state, &[], b"new", random).unwrap().1), ["note"]);
    // No altered byte of the header goes unnoticed, nor brings it down.
    change_recovery(&p.vault(), b"new", false, random).unwrap();
    let file = p.vault().join("vault.json");
    let good = fs::read(&file).unwrap();
    let signature = good.windows(11).position(|w| w == b"\"signature\"").unwrap();
    for i in (0..signature + 90).chain((signature + 90..good.len() - 1).step_by(61)) {
        let mut bad = good.clone();
        bad[i] ^= 1;
        fs::write(&file, &bad).unwrap();
        match Vault::open(&p.vault(), &state, &[], b"new", random) {
            Ok((_, o)) => assert!(o.problems[0].contains("altered"), "byte {i}"),
            Err(e) => assert!(!matches!(e, Error::InUse), "byte {i}"),
        }
        assert!(change_password(&p.vault(), b"new", b"x", PasswordCost::TEST, random).is_err(), "byte {i}");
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

/// Syncs on a given day, with `gone` erased from every version.
fn sync_on(v: &Vault, folder: &Path, day: u64, gone: &str) -> Result<Report, Error> {
    let rules = Rules {
        read: &|p| fs::read(p),
        erased: &|d| !gone.is_empty() && d == gone.as_bytes(),
        erasures: u64::from(!gone.is_empty()),
        retention: Retention::DEFAULT,
        now: day * 86400 + 5,
        cites: &|_| Vec::new(),
        forgotten: &|_| None,
        limit: None,
        large: true,
        stop: &|| false,
        depot: None,
    };
    v.copier().run(folder, false, &mut Seen::default(), &rules)
}

fn sync(v: &Vault, folder: &Path) -> Report {
    sync_on(v, folder, 20_000, "").unwrap()
}

#[test]
fn a_copy_restores_and_two_computers_meet() {
    let p = Place::new("copies");
    let cloud = p.0.join("cloud");
    fs::create_dir_all(&cloud).unwrap();
    fs::write(cloud.join("photo.jpg"), "x").unwrap();
    let cloud = prepare_copy(&p.vault(), &cloud).unwrap();
    assert!(cloud.ends_with("paios-vault"));
    assert!(prepare_copy(&p.vault(), &p.vault().join("log").join("..")).is_err());
    let copies = [cloud.clone()];

    let (mut a, _) = p.open();
    a.append(&rec("from a")).unwrap();
    assert_eq!(sync(&a, &cloud).sent, 1);
    assert_eq!(sync(&a, &cloud).sent, 0);

    let root = p.0.join("second");
    restore(&p.0.join("cloud"), &root, None).unwrap();
    assert!(restore(&p.0.join("cloud"), &root, None).is_err(), "never over an existing vault");
    let open_b = || Vault::open(&root, &p.0.join("state-b"), &copies, b"password", random).unwrap();
    let (mut b, o) = open_b();
    assert_eq!(texts(&o), ["from a"]);
    b.append(&rec("from b")).unwrap();
    a.append(&rec("more from a")).unwrap();
    sync(&a, &cloud);
    let r = sync(&b, &cloud);
    assert_eq!((r.sent, r.received.len()), (1, 1));
    assert_eq!(r.received[0].data, b"more from a");
    assert_eq!(sync(&a, &cloud).received[0].data, b"from b");

    // What is forgotten on one leaves the copy and the other computer.
    assert_eq!(a.compact(|d| d != b"from a").unwrap(), 1);
    assert_eq!(sync(&a, &cloud).sent, 1);
    drop(b);
    let (b, o) = open_b();
    let mut t = texts(&o);
    t.sort();
    assert_eq!(t, ["from b", "more from a"]);
    assert!(o.problems.is_empty(), "{:?}", o.problems);

    // A new password arrives through the copy.
    drop((a, b));
    change_password(&p.vault(), b"password", b"other one", PasswordCost::TEST, random).unwrap();
    let (a, _) = Vault::open(&p.vault(), &p.0.join("state"), &[], b"other one", random).unwrap();
    sync(&a, &cloud);
    let (b, _) = open_b();
    assert!(sync(&b, &cloud).problems[0].contains("on another device"));
    drop(b);
    Vault::open(&root, &p.0.join("state-b"), &copies, b"other one", random).unwrap();
    assert!(Vault::open(&root, &p.0.join("state-b"), &copies, b"password", random).is_err());
}

#[test]
fn a_bad_copy_never_harms_the_vault() {
    let p = Place::new("badcopy");
    let cloud = p.0.join("cloud");
    fs::create_dir_all(&cloud).unwrap();
    let cloud = prepare_copy(&p.vault(), &cloud).unwrap();
    let (mut v, _) = p.open();
    (0..4).for_each(|i| assert_eq!(v.append(&rec(&format!("note {i}"))).unwrap(), i + 1));
    sync(&v, &cloud);
    let mine = p.files()[0].clone();
    let good = fs::read(&mine).unwrap();
    let theirs = cloud.join(mine.strip_prefix(p.vault()).unwrap());

    // Any damaged byte or cut in the copy is repaired from the vault.
    for i in 0..good.len() {
        let mut bad = good.clone();
        bad[i] ^= 1;
        for bad in [&bad[..], &good[..i]] {
            fs::write(&theirs, bad).unwrap();
            let r = sync(&v, &cloud);
            assert!(r.received.is_empty());
            assert_eq!(fs::read(&mine).unwrap(), good, "byte {i}");
            assert_eq!(fs::read(&theirs).unwrap() == good, r.problems.is_empty(), "byte {i}: {:?}", r.problems);
        }
    }
    fs::write(&theirs, &good).unwrap();
    drop(v);

    // And damage in the vault is repaired from the copy.
    let open = || Vault::open(&p.vault(), &p.0.join("state"), std::slice::from_ref(&cloud), b"password", random);
    let mut bad = good.clone();
    bad[good.len() / 2] ^= 1;
    fs::write(&mine, &bad).unwrap();
    let (v, o) = open().unwrap();
    assert_eq!(o.records.len(), 4);
    assert!(mine.with_extension("damaged").exists());
    drop(v);

    // The whole computer went back in time, with its state. The copy has
    // more, so the same numbers are not used again.
    let second_line = good.iter().enumerate().filter(|(_, b)| **b == b'\n').nth(1).unwrap().0;
    fs::write(&mine, &good[..=second_line]).unwrap();
    let state = p.0.join("state").join(paios_vault::id(&p.vault()).unwrap()).join("device.json");
    let device = mine.parent().unwrap().file_name().unwrap().to_str().unwrap();
    fs::write(state, format!("{{\"device\":\"{device}\",\"seq\":1}}")).unwrap();
    let (v, o) = open().unwrap();
    assert_eq!(o.records.len(), 4);
    assert_ne!(format!("{:016x}", v.device()), device);

    // Not connected, or someone else's.
    let run = |f: &Path| sync_on(&v, f, 20_000, "");
    assert!(run(&p.0.join("nowhere")).is_err());
    assert!(!p.0.join("nowhere").exists());
    let other = Place::new("badcopy-other");
    assert!(matches!(run(&other.vault()), Err(Error::NotYours(_))));
    assert!(prepare_copy(&p.vault(), &other.vault()).is_err());
}

#[test]
fn a_forgotten_password() {
    let p = Place::new("recovery");
    let root = p.0.join("another");
    let paper = create(&root, &p.0.join("state"), b"password", PasswordCost::TEST, random).unwrap();
    let open = |w: &[u8]| Vault::open(&root, &p.0.join("state"), &[], w, random);
    open(b"password").unwrap().0.append(&rec("note")).unwrap();
    let raw = fs::read_to_string(root.join("vault.json")).unwrap();
    assert!(!raw.contains(&paper[..5]) && has_recovery(&root).unwrap());

    // It survives a change of password, and sets a new one.
    change_password(&root, b"password", b"forgotten", PasswordCost::TEST, random).unwrap();
    recover(&root, &paper.to_lowercase(), b"new", PasswordCost::TEST, random).unwrap();
    assert!(matches!(open(b"forgotten"), Err(Error::WrongPassword)));
    assert_eq!(texts(&open(b"new").unwrap().1), ["note"]);
    // That of another vault does not serve.
    let other = create(&p.0.join("third"), &p.0.join("state"), b"x", PasswordCost::TEST, random).unwrap();
    assert!(recover(&root, &other, b"mine", PasswordCost::TEST, random).is_err());

    // A new one cancels the one before.
    let newer = change_recovery(&root, b"new", true, random).unwrap().unwrap();
    assert!(change_recovery(&root, b"bad", true, random).is_err());
    assert!(recover(&root, &paper, b"mine", PasswordCost::TEST, random).is_err());
    assert!(open(b"new").unwrap().1.problems.is_empty());

    // Damage to it is noticed while the password still works.
    let good = fs::read_to_string(root.join("vault.json")).unwrap();
    let at = good.find("\"recovery\"").unwrap() + 25;
    let mut bad = good.clone().into_bytes();
    bad[at] = if bad[at] == b'A' { b'B' } else { b'A' };
    fs::write(root.join("vault.json"), bad).unwrap();
    assert!(open(b"new").unwrap().1.problems[0].contains("paios recovery"));
    fs::write(root.join("vault.json"), good).unwrap();
    recover(&root, &newer, b"last", PasswordCost::TEST, random).unwrap();
    open(b"last").unwrap();

    change_recovery(&root, b"last", false, random).unwrap();
    assert!(!has_recovery(&root).unwrap());
    assert!(recover(&root, &newer, b"x", PasswordCost::TEST, random).is_err());
}

#[test]
fn another_vault_in_its_place_is_refused() {
    let p = Place::new("fake");
    let (root, state) = (p.vault(), p.0.join("state"));
    let cloud = p.0.join("cloud");
    fs::create_dir_all(&cloud).unwrap();
    prepare_copy(&root, &cloud).unwrap();
    let (mut v, _) = p.open();
    v.append(&rec("mine")).unwrap();
    sync(&v, &cloud);
    let header = root.join("vault.json");
    let good = fs::read_to_string(&header).unwrap();
    let mine = code(&root).unwrap();
    assert_eq!(mine.len(), 19);

    // Somebody puts another vault, with the same password, on both sides. And
    // then one that even pretends to have the same identifier.
    let fake = Place::new("fake-other");
    fake.open().0.append(&rec("theirs")).unwrap();
    let other = fs::read_to_string(fake.vault().join("vault.json")).unwrap();
    let (a, b) = (paios_vault::id(&root).unwrap(), paios_vault::id(&fake.vault()).unwrap());
    for bad in [other.clone(), other.replace(&b, &a)] {
        fs::write(cloud.join("vault.json"), &bad).unwrap();
        let run = || sync_on(&v, &cloud, 20_000, "");
        if bad == other {
            assert!(matches!(run(), Err(Error::NotYours(_))));
            assert_eq!(fs::read_to_string(cloud.join("vault.json")).unwrap(), bad, "never written over");
        } else {
            // The change broke their signature, so this is a damaged copy.
            assert!(run().unwrap().problems[0].contains("altered"));
            assert_eq!(fs::read_to_string(cloud.join("vault.json")).unwrap(), good);
        }
    }
    drop(v);
    fs::write(&header, &other).unwrap();
    assert!(matches!(check_owner(&root, &state), Err(Error::NotYours(_))));
    assert!(matches!(Vault::open(&root, &state, &[], b"password", random), Err(Error::NotYours(_))));
    assert_ne!(code(&root).unwrap(), mine);

    // Only the password of that vault makes this computer accept it.
    assert!(trust(&root, &state, b"wrong").is_err());
    assert!(check_owner(&root, &state).is_err());
    trust(&root, &state, b"password").unwrap();
    check_owner(&root, &state).unwrap();

    // A new password does not change who the owner is, but the old one back is noticed.
    fs::write(&header, &good).unwrap();
    assert_eq!(trust(&root, &state, b"password").unwrap(), mine);
    change_password(&root, b"password", b"new", PasswordCost::TEST, random).unwrap();
    assert_eq!(code(&root).unwrap(), mine);
    assert!(Vault::open(&root, &state, &[], b"new", random).unwrap().1.problems.is_empty());
    fs::write(&header, &good).unwrap();
    let (_, o) = Vault::open(&root, &state, &[], b"password", random).unwrap();
    assert!(o.problems[0].contains("before the last change"), "{:?}", o.problems);
}

#[test]
fn a_damaged_header_comes_back_from_a_copy() {
    let p = Place::new("header");
    let cloud = p.0.join("cloud");
    fs::create_dir_all(&cloud).unwrap();
    prepare_copy(&p.vault(), &cloud).unwrap();
    let header = p.vault().join("vault.json");
    let good = fs::read(&header).unwrap();
    let half = good[..good.len() / 2].to_vec();
    let salt = String::from_utf8(good.clone()).unwrap().replacen("\"salt\":\"", "\"salt\":\"A", 1).into_bytes();
    for bad in [half, salt] {
        fs::write(&header, bad).unwrap();
        let open = Vault::open(&p.vault(), &p.0.join("state"), std::slice::from_ref(&cloud), b"password", random);
        assert!(open.unwrap().1.problems[0].contains("repaired from a copy"));
        assert_eq!(fs::read(&header).unwrap(), good);
    }
}

#[test]
fn seals_show_what_a_copy_lacks() {
    let p = Place::new("seals");
    let cloud = p.0.join("cloud");
    fs::create_dir_all(&cloud).unwrap();
    prepare_copy(&p.vault(), &cloud).unwrap();
    let (mut v, _) = p.open();
    v.append(&rec("one")).unwrap();
    v.seal(1000).unwrap();
    sync(&v, &cloud);
    let old = p.0.join("old");
    copy(&cloud, &old);
    v.append(&rec("two")).unwrap();
    v.seal(900).unwrap();
    sync(&v, &cloud);
    let seal = |f: &Path| f.join("log").join(format!("{:016x}", v.device())).join("seal.json");

    // Each copy says when it is from, even if the clock went back.
    let from = |f: &Path, to: &str| restore(f, &p.0.join(to), None).unwrap();
    assert_eq!((from(&old, "r1").at, from(&cloud, "r2").at), (Some(1000), Some(1001)));
    assert_eq!(from(&old, "r3").code, Some(code(&p.vault()).unwrap()));

    // The declaration arrived, but not the notes.
    fs::copy(seal(&cloud), seal(&p.0.join("r1"))).unwrap();
    let open = |root: &str| Vault::open(&p.0.join(root), &p.0.join("state-b"), &[], b"password", random).unwrap().1;
    assert!(open("r1").problems[0].contains("not arrived"));
    assert!(open("r2").problems.is_empty());

    // Changed by anyone else, it is worth nothing, and is repaired.
    let good = fs::read_to_string(seal(&cloud)).unwrap();
    fs::write(seal(&cloud), good.replace("\"at\":1001", "\"at\":9001")).unwrap();
    assert_eq!(from(&cloud, "r4").at, None);
    assert!(sync(&v, &cloud).problems.is_empty());
    assert_eq!(fs::read_to_string(seal(&cloud)).unwrap(), good);
}

#[test]
fn erasing_the_last_note_is_not_going_back_in_time() {
    let p = Place::new("last");
    let (mut v, _) = p.open();
    v.append(&[b"a".to_vec(), b"b".to_vec()]).unwrap();
    v.seal(1).unwrap();
    assert_eq!(v.compact(|d| d != b"b").unwrap(), 1);
    v.seal(2).unwrap();
    let device = v.device();
    drop(v);
    let (mut v, o) = p.open();
    assert!(o.problems.is_empty(), "{:?}", o.problems);
    // The number of what was erased is never given again.
    assert_eq!((v.device(), v.append(&rec("c")).unwrap()), (device, 3));
}

#[test]
fn a_copy_keeps_earlier_versions() {
    let p = Place::new("versions");
    let cloud = p.0.join("cloud");
    fs::create_dir_all(&cloud).unwrap();
    prepare_copy(&p.vault(), &cloud).unwrap();
    let (mut v, _) = p.open();
    let past = |v: &Vault, day: &str| -> Vec<String> {
        let (records, problems) = v.copier().past(&cloud, day).unwrap();
        assert!(problems.is_empty(), "{problems:?}");
        records.into_iter().map(|r| String::from_utf8(r.data).unwrap()).collect()
    };
    let old_files = || fs::read_dir(cloud.join("versions").join("files")).map_or(0, |d| d.count());

    v.append(&rec("one")).unwrap();
    sync_on(&v, &cloud, 20_000, "").unwrap();
    v.append(&[b"two".to_vec(), b"bank password".to_vec()]).unwrap();
    sync_on(&v, &cloud, 20_000, "").unwrap();
    sync_on(&v, &cloud, 20_001, "").unwrap();
    v.append(&rec("four")).unwrap();
    assert_eq!(versions(&cloud).unwrap(), ["2024-10-04", "2024-10-05"]);
    // The version is from the first pass of the day.
    assert_eq!(past(&v, "2024-10-04"), ["one"]);
    assert_eq!(past(&v, "2024-10-05"), ["one", "two", "bank password"]);
    assert!(v.copier().past(&cloud, "2024-10-06").is_err());
    assert_eq!(old_files(), 0, "nothing is stored twice");

    // What was forgotten is still in the versions before it.
    v.compact(|d| d != b"two").unwrap();
    sync_on(&v, &cloud, 20_002, "").unwrap();
    assert_eq!(old_files(), 1);
    assert_eq!(past(&v, "2024-10-06"), ["one", "bank password", "four"]);
    assert_eq!(past(&v, "2024-10-05"), ["one", "two", "bank password"]);

    // Unless it is to leave everywhere.
    v.compact(|d| d != b"bank password").unwrap();
    sync_on(&v, &cloud, 20_003, "bank password").unwrap();
    for (day, left) in [("2024-10-05", vec!["one", "two"]), ("2024-10-06", vec!["one", "four"])] {
        assert_eq!(past(&v, day), left);
    }

    // A whole vault comes back as it was.
    restore(&cloud, &p.0.join("back"), Some("2024-10-05")).unwrap();
    let (_, o) = Vault::open(&p.0.join("back"), &p.0.join("state-b"), &[], b"password", random).unwrap();
    assert_eq!((texts(&o), o.problems.len()), (vec!["one".into(), "two".into()], 0));
    assert!(restore(&cloud, &p.0.join("never"), Some("2024-01-01")).is_err());

    // A list changed by somebody else is worth nothing.
    let list = cloud.join("versions").join("2024-10-04.json");
    let good = fs::read_to_string(&list).unwrap();
    fs::write(&list, good.replace(",0,1]", ",0,3]")).unwrap();
    assert_eq!(versions(&cloud).unwrap()[0], "2024-10-05");
    fs::write(&list, good).unwrap();

    // Two years later only the last ones are left.
    for day in (20_004..20_734).step_by(3) {
        sync_on(&v, &cloud, day, "").unwrap();
    }
    assert!((15..=23).contains(&versions(&cloud).unwrap().len()));
    assert!(versions(&cloud).unwrap()[0].starts_with("2025"));
}
