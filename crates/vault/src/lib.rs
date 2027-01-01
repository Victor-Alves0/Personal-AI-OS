//! The encrypted vault on disk. See `docs/architecture/vault-format.md`.
//!
//! This crate stores opaque records. It does not know what a memory is.
#![forbid(unsafe_code)]

mod base64;
mod files;
mod segment;

use paios_core::json::{Json, object};
use paios_crypto::{self as crypto, Key, PasswordCost, SALT};
use std::fs::File;
use std::path::{Path, PathBuf};

const FORMAT: u64 = 1;
const HEADER: &str = "vault.json";
/// A new file begins after this size, so that copies resend little.
const SEGMENT_BYTES: u64 = 4 * 1024 * 1024;
pub const MAX_RECORD: usize = 16 * 1024 * 1024;

/// Fills a buffer with randomness fit for keys.
pub type Random = fn(&mut [u8]) -> std::io::Result<()>;

#[derive(Debug)]
pub enum Error {
    Io(std::io::Error),
    WrongPassword,
    InUse,
    Damaged(String),
    /// Something failed while writing. Nothing else is accepted until the
    /// vault is opened again, because the state on disk is uncertain.
    Stopped,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Error::Io(e) => write!(f, "{e}"),
            Error::WrongPassword => f.write_str("wrong password"),
            Error::InUse => f.write_str("the vault is already open"),
            Error::Damaged(m) => f.write_str(m),
            Error::Stopped => f.write_str("a write failed earlier, lock and unlock the vault"),
        }
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Io(e)
    }
}

pub type Result<T> = std::result::Result<T, Error>;

pub struct Record {
    pub device: u64,
    pub seq: u64,
    pub data: Vec<u8>,
}

/// What was found while opening. Problems never stop the healthy records from
/// being read.
#[derive(Default)]
pub struct Opened {
    pub records: Vec<Record>,
    pub problems: Vec<String>,
}

pub struct Vault {
    root: PathBuf,
    state: PathBuf,
    id: String,
    /// Encrypts the records. The vault key itself is not kept.
    records_key: Key,
    device: u64,
    seq: u64,
    current: Option<segment::Writer>,
    /// Number of this device's last file.
    last_segment: u64,
    random: Random,
    stopped: bool,
    _lock: File,
}

/// Writes a private file whole, creating its folder if needed.
pub fn replace_file(path: &Path, content: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        files::private_dir(dir)?;
    }
    files::replace(path, content)
}

/// The public identifier of a vault, readable without the password.
pub fn id(root: &Path) -> Result<String> {
    Ok(Header::read(root)?.id)
}

struct Header {
    id: String,
    cost: PasswordCost,
    salt: Vec<u8>,
    seal: [u8; SALT],
    sealed_key: Vec<u8>,
}

impl Header {
    /// Everything about the password that must not be altered.
    fn context(id: &str, cost: PasswordCost) -> Vec<u8> {
        format!("paios vault {FORMAT} {id} argon2id {} {} {}", cost.memory_kib, cost.passes, cost.lanes).into_bytes()
    }

    fn read(root: &Path) -> Result<Header> {
        let text = std::fs::read_to_string(root.join(HEADER))?;
        Self::parse(&text).ok_or_else(|| Error::Damaged(format!("{HEADER} is damaged or from a newer version")))
    }

    fn parse(text: &str) -> Option<Header> {
        let j = Json::parse(text).ok()?;
        let p = j.get("password")?;
        let text = |k: &str| p.get(k).and_then(Json::str);
        let n = |k: &str| p.get(k).and_then(Json::int).and_then(|n| u32::try_from(n).ok());
        let valid = j.get("format")?.int()? == FORMAT
            && j.get("cipher")?.str()? == crypto::SEAL_ALGORITHM
            && text("algorithm")? == crypto::PASSWORD_ALGORITHM;
        let id = j.get("vault")?.str()?;
        if !valid || id.len() != 32 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let cost = PasswordCost { memory_kib: n("memory_kib")?, passes: n("passes")?, lanes: n("lanes")? };
        Some(Header {
            id: id.into(),
            cost,
            salt: base64::decode(text("salt")?)?,
            seal: base64::decode(text("seal")?)?.try_into().ok()?,
            sealed_key: base64::decode(text("key")?)?,
        })
    }

    fn new(id: &str, key: &Key, password: &[u8], cost: PasswordCost, random: Random) -> Result<Header> {
        let (mut salt, mut seal) = ([0; 16], [0; SALT]);
        random(&mut salt)?;
        random(&mut seal)?;
        let lock = crypto::password_key(password, &salt, cost)
            .ok_or_else(|| Error::Damaged("unusable password settings".into()))?;
        let sealed_key = crypto::seal(&lock, &seal, &Self::context(id, cost), key.expose());
        Ok(Header { id: id.into(), cost, salt: salt.into(), seal, sealed_key })
    }

    fn open(&self, password: &[u8]) -> Result<Key> {
        let lock = crypto::password_key(password, &self.salt, self.cost)
            .ok_or_else(|| Error::Damaged(format!("{HEADER} asks for unreasonable password settings")))?;
        let context = Self::context(&self.id, self.cost);
        let mut key = crypto::open(&lock, &self.seal, &context, &self.sealed_key).ok_or(Error::WrongPassword)?;
        let out = Key::from_slice(&key).ok_or(Error::WrongPassword);
        crypto::wipe(&mut key);
        out
    }

    fn write(&self, root: &Path) -> Result<()> {
        let password = object([
            ("algorithm", crypto::PASSWORD_ALGORITHM.into()),
            ("memory_kib", (self.cost.memory_kib as u64).into()),
            ("passes", (self.cost.passes as u64).into()),
            ("lanes", (self.cost.lanes as u64).into()),
            ("salt", base64::encode(&self.salt).into()),
            ("seal", base64::encode(&self.seal).into()),
            ("key", base64::encode(&self.sealed_key).into()),
        ]);
        let all = object([
            ("format", FORMAT.into()),
            ("vault", self.id.as_str().into()),
            ("cipher", crypto::SEAL_ALGORITHM.into()),
            ("password", password),
        ]);
        Ok(files::replace(&root.join(HEADER), format!("{all}\n").as_bytes())?)
    }
}

/// Creates an empty vault. Refuses a folder that already has one.
pub fn create(root: &Path, password: &[u8], cost: PasswordCost, random: Random) -> Result<()> {
    if root.join(HEADER).exists() {
        return Err(Error::Damaged("there is already a vault here".into()));
    }
    if root.join("log").exists() {
        return Err(Error::Damaged(format!("there are notes here but no {HEADER}: restore it from a copy")));
    }
    files::private_dir(root)?;
    let (mut id, mut key) = ([0; 16], [0; crypto::KEY]);
    random(&mut id)?;
    random(&mut key)?;
    let id: String = id.iter().map(|b| format!("{b:02x}")).collect();
    let header = Header::new(&id, &Key::new(key), password, cost, random);
    crypto::wipe(&mut key);
    header?.write(root)
}

/// Changes the password. The records stay as they are, so whoever has an old
/// copy of the vault can still open that copy with the old password.
pub fn change_password(root: &Path, old: &[u8], new: &[u8], cost: PasswordCost, random: Random) -> Result<()> {
    let header = Header::read(root)?;
    let key = header.open(old)?;
    Header::new(&header.id, &key, new, cost, random)?.write(root)
}

impl Vault {
    /// Opens the vault and reads every record. `state` is a folder of this
    /// machine, outside the vault, that must not be copied to others.
    pub fn open(root: &Path, state: &Path, password: &[u8], random: Random) -> Result<(Vault, Opened)> {
        let header = Header::read(root)?;
        let key = header.open(password)?;
        let state = state.join(&header.id);
        files::private_dir(&state)?;
        let lock = File::options().create(true).truncate(false).write(true).open(state.join("lock"))?;
        match lock.try_lock() {
            Ok(()) => {}
            Err(std::fs::TryLockError::WouldBlock) => return Err(Error::InUse),
            Err(std::fs::TryLockError::Error(e)) => return Err(e.into()),
        }
        let mut vault = Vault {
            root: root.into(),
            state,
            id: header.id,
            records_key: key.derive(b"records"),
            device: 0,
            seq: 0,
            current: None,
            last_segment: 0,
            random,
            stopped: false,
            _lock: lock,
        };
        let known = vault.known_device();
        let mut opened = Opened::default();
        for (device, number, path) in files::segments(&root.join("log"), &mut opened.problems)? {
            let mine = known.is_some_and(|(d, _)| d == device);
            let name = format!("{device:016x}/{number:06}");
            match segment::read(&path, &vault.records_key, &vault.header_line(device, number)) {
                Ok(s) => {
                    if mine {
                        vault.last_segment = vault.last_segment.max(number);
                        vault.seq = vault.seq.max(s.records.last().map_or(0, |r| r.0));
                        vault.current = s.writer(&path, &mut opened.problems, &name)?;
                        if vault.current.is_none() {
                            // The file was discarded, so its number is free.
                            vault.last_segment = number - 1;
                        }
                    }
                    opened.problems.extend(s.problems.iter().map(|p| format!("{name}: {p}")));
                    opened.records.extend(s.records.into_iter().map(|(seq, data)| Record { device, seq, data }));
                }
                Err(e) => {
                    if mine {
                        vault.last_segment = vault.last_segment.max(number);
                        vault.current = None;
                    }
                    opened.problems.push(format!("{name}: {e}"));
                }
            }
        }
        match known {
            // The vault has less than this device once wrote: an older copy
            // was restored. Continuing the same log would give two different
            // records the same number, so this becomes a new device.
            Some((_, seq)) if seq > vault.seq => {
                opened.problems.push("an older copy of the vault was restored".into());
                vault.new_device()?;
            }
            Some((device, _)) => vault.device = device,
            None => vault.new_device()?,
        }
        vault.save_state()?;
        Ok((vault, opened))
    }

    fn known_device(&self) -> Option<(u64, u64)> {
        let j = Json::parse(&std::fs::read_to_string(self.state.join("device.json")).ok()?).ok()?;
        Some((u64::from_str_radix(j.get("device")?.str()?, 16).ok()?, j.get("seq")?.int()?))
    }

    fn new_device(&mut self) -> Result<()> {
        let mut b = [0; 8];
        (self.random)(&mut b)?;
        self.device = u64::from_be_bytes(b);
        (self.seq, self.last_segment, self.current) = (0, 0, None);
        Ok(())
    }

    /// Remembers on this machine how far its log went.
    fn save_state(&self) -> Result<()> {
        let j = object([("device", format!("{:016x}", self.device).into()), ("seq", self.seq.into())]);
        Ok(files::replace(&self.state.join("device.json"), j.to_string().as_bytes())?)
    }

    fn header_line(&self, device: u64, number: u64) -> String {
        object([
            ("paios", FORMAT.into()),
            ("vault", self.id.as_str().into()),
            ("device", format!("{device:016x}").into()),
            ("segment", number.into()),
            ("cipher", crypto::SEAL_ALGORITHM.into()),
        ])
        .to_string()
    }

    fn folder(&self) -> PathBuf {
        self.root.join("log").join(format!("{:016x}", self.device))
    }

    /// Writes records and returns the number of the first one. When it
    /// returns, they are on the disk, not just in the system's memory.
    pub fn append(&mut self, records: &[Vec<u8>]) -> Result<u64> {
        if self.stopped {
            return Err(Error::Stopped);
        }
        if records.iter().any(|r| r.len() > MAX_RECORD) {
            return Err(Error::Damaged("record too large".into()));
        }
        if self.current.as_ref().is_none_or(|w| w.size() >= SEGMENT_BYTES) {
            let number = self.last_segment + 1;
            files::private_dir(&self.folder())?;
            let path = self.folder().join(format!("{number:06}.jsonl"));
            self.current = Some(segment::Writer::create(&path, &self.header_line(self.device, number))?);
            self.last_segment = number;
        }
        let writer = self.current.as_mut().expect("created above");
        let first = self.seq + 1;
        let result = writer.append(&self.records_key, first, records, self.random);
        match result {
            Ok(()) => {
                self.seq += records.len() as u64;
                Ok(first)
            }
            Err(e) => {
                // If the disk was only full, the file goes back to how it was.
                // Otherwise nobody knows what reached the disk.
                self.stopped = !writer.undo();
                Err(e.into())
            }
        }
    }

    /// Whether this is the password of the vault that is open. Comparing the
    /// keys makes a swapped header useless.
    pub fn is_password(&self, password: &[u8]) -> Result<bool> {
        match Header::read(&self.root)?.open(password) {
            Ok(key) => Ok(key.derive(b"records").expose() == self.records_key.expose()),
            Err(Error::WrongPassword) => Ok(false),
            Err(e) => Err(e),
        }
    }

    pub fn device(&self) -> u64 {
        self.device
    }

    /// Rewrites this device's files without the records that `keep` refuses.
    /// Each file is replaced whole, so a power cut leaves the old or the new.
    /// Returns how many records were dropped.
    pub fn compact(&mut self, keep: impl Fn(&[u8]) -> bool) -> Result<usize> {
        if self.stopped {
            return Err(Error::Stopped);
        }
        let mut dropped = 0;
        let mut newest = None;
        // Windows cannot replace a file that is open.
        self.current = None;
        for (device, number, path) in files::segments(&self.root.join("log"), &mut Vec::new())? {
            if device != self.device {
                continue;
            }
            let line = self.header_line(device, number);
            let s = segment::read(&path, &self.records_key, &line).map_err(Error::Damaged)?;
            newest = Some(path.clone());
            if !s.problems.is_empty() {
                // Rewriting would erase the evidence and any chance of repair.
                continue;
            }
            let all = s.records.len();
            let kept: Vec<_> = s.records.into_iter().filter(|(_, d)| keep(d)).collect();
            if kept.len() == all {
                continue;
            }
            dropped += all - kept.len();
            files::replace(&path, &segment::build(&self.records_key, &line, &kept, self.random)?)?;
        }
        if let Some(path) = newest {
            let line = self.header_line(self.device, self.last_segment);
            let s = segment::read(&path, &self.records_key, &line).map_err(Error::Damaged)?;
            self.current = s.writer(&path, &mut Vec::new(), "")?;
        }
        Ok(dropped)
    }
}

impl Drop for Vault {
    fn drop(&mut self) {
        // Only helps to notice old copies; the records are already safe.
        let _ = self.save_state();
    }
}
