//! Files of any size, apart from the log: `files/<device>/<object>/000000...`
//!
//! An object is written once and never changed. Its content is cut in blocks,
//! each sealed on its own and tied to its place, so any part of it can be read
//! without the rest and memory does not depend on its size.

use crate::{Citation, Error, Forgotten, Key, Random, Result, files};
use paios_crypto::{self as crypto, KEY, SALT, TAG};
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::Duration;

pub(crate) const FOLDER: &str = "files";
const BLOCK: usize = 1024 * 1024;
const SEALED: u64 = (BLOCK + SALT + TAG) as u64;
/// Blocks in each file. GitHub takes up to 100 MB, and FAT32 up to 4 GB.
const PER_PART: u64 = 64;
/// The size of every file of an object but the last.
pub(crate) const PART: u64 = PER_PART * SEALED;
/// What nobody is known to cite may still be on its way.
const GRACE: Duration = Duration::from_secs(30 * 86400);

/// Names an object. Only the device in the name creates it.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct ObjectId {
    pub device: u64,
    pub id: [u8; 16],
}

fn hex(s: &str, len: usize) -> Option<&str> {
    (s.len() == len && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))).then_some(s)
}

impl ObjectId {
    pub fn parse(s: &str) -> Option<ObjectId> {
        let (device, id) = s.split_once('-')?;
        Self::read(device, id)
    }

    fn read(device: &str, id: &str) -> Option<ObjectId> {
        let id = u128::from_str_radix(hex(id, 32)?, 16).ok()?.to_be_bytes();
        Some(ObjectId { device: u64::from_str_radix(hex(device, 16)?, 16).ok()?, id })
    }

    fn name(&self) -> String {
        format!("{:032x}", u128::from_be_bytes(self.id))
    }

    /// Where its files are, inside the folder `files`, with `/` in every system.
    pub fn folder(&self) -> String {
        format!("{:016x}/{}", self.device, self.name())
    }

    pub(crate) fn part(&self, n: u64) -> String {
        format!("{}/{n:06}", self.folder())
    }
}

impl std::fmt::Display for ObjectId {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{:016x}-{}", self.device, self.name())
    }
}

/// What the record that cites an object must say.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stored {
    pub id: ObjectId,
    pub size: u64,
    pub digest: [u8; 32],
}

/// An empty file has one empty block.
fn blocks(size: u64) -> u64 {
    size.div_ceil(BLOCK as u64).max(1)
}

pub(crate) fn parts(size: u64) -> u64 {
    blocks(size).div_ceil(PER_PART)
}

/// The size on disk of this part of an object, if it has one.
pub(crate) fn part_len(size: u64, part: u64) -> Option<u64> {
    let last = parts(size) - 1;
    match part {
        p if p < last => Some(PART),
        p if p == last => {
            let before = last * PER_PART;
            Some(size - before * BLOCK as u64 + (blocks(size) - before) * (SALT + TAG) as u64)
        }
        _ => None,
    }
}

/// The files of an object that are in one place, with their sizes.
#[derive(Clone, Default, Debug)]
pub(crate) struct Held(Vec<(u64, u64)>);

impl Held {
    pub fn set(&mut self, part: u64, len: Option<u64>) {
        match (self.0.binary_search_by_key(&part, |p| p.0), len) {
            (Ok(i), Some(len)) => self.0[i].1 = len,
            (Ok(i), None) => drop(self.0.remove(i)),
            (Err(i), Some(len)) => self.0.insert(i, (part, len)),
            (Err(_), None) => {}
        }
    }

    pub fn has(&self, size: u64, part: u64) -> bool {
        let found = self.0.binary_search_by_key(&part, |p| p.0).ok().map(|i| self.0[i].1);
        found.is_some() && found == part_len(size, part)
    }

    pub fn lacks(&self, size: u64) -> impl Iterator<Item = u64> {
        (0..parts(size)).filter(move |p| !self.has(size, *p))
    }

    pub fn is_whole(&self, size: u64) -> bool {
        self.0.len() as u64 >= parts(size) && self.lacks(size).next().is_none()
    }

    pub fn numbers(&self) -> impl Iterator<Item = u64> {
        self.0.iter().map(|p| p.0)
    }

    /// As many bytes as the object can have, by what is here.
    pub fn bytes(&self) -> u64 {
        self.0.iter().map(|p| p.1).sum()
    }
}

pub(crate) type Holding = HashMap<ObjectId, Held>;

/// Names and sizes of files.
pub(crate) type Sizes = Vec<(String, u64)>;
type Folders = Vec<(ObjectId, PathBuf)>;

fn number(name: &str) -> Option<u64> {
    let digits = (6..=12).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_digit());
    name.parse().ok().filter(|n| digits && format!("{n:06}") == name)
}

/// What a list of names and sizes has. Ignores what is not ours.
pub(crate) fn holding(all: impl IntoIterator<Item = (String, u64)>) -> Holding {
    let mut found = Holding::new();
    for (name, len) in all {
        let mut names = name.split('/');
        let (Some(device), Some(id), Some(part), None) = (names.next(), names.next(), names.next(), names.next())
        else {
            continue;
        };
        if let (Some(id), Some(part)) = (ObjectId::read(device, id), number(part)) {
            found.entry(id).or_default().set(part, Some(len));
        }
    }
    found
}

/// The folders of the objects, and the ones left half done.
fn folders(root: &Path) -> io::Result<(Folders, Vec<PathBuf>)> {
    let (mut found, mut half) = (Vec::new(), Vec::new());
    let list = |path: &Path| match std::fs::read_dir(path) {
        Ok(all) => all.map(|e| Ok(e?.path())).collect::<io::Result<Vec<_>>>(),
        Err(e) if matches!(e.kind(), io::ErrorKind::NotFound | io::ErrorKind::NotADirectory) => Ok(Vec::new()),
        Err(e) => Err(e),
    };
    let text = |path: &Path| path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    for dir in list(root)? {
        let device = text(&dir);
        if device.ends_with(".new") {
            half.push(dir);
        } else if hex(&device, 16).is_some() {
            for object in list(&dir)? {
                let name = text(&object);
                match ObjectId::read(&device, &name) {
                    Some(id) => found.push((id, object)),
                    None if name.ends_with(".new") => half.push(object),
                    None => {}
                }
            }
        }
    }
    Ok((found, half))
}

/// Every file of every object in a folder like `files`, with its size, and
/// whatever else is among them, with the folders that are empty. Never follows
/// links.
pub(crate) fn list(root: &Path) -> io::Result<(Sizes, Vec<PathBuf>)> {
    let (objects, _) = folders(root)?;
    let workers = std::thread::available_parallelism().map_or(1, |n| n.get()).min(8);
    let one = |part: &[(ObjectId, PathBuf)]| -> io::Result<(Sizes, Vec<PathBuf>)> {
        let (mut all, mut others) = (Vec::new(), Vec::new());
        for (id, dir) in part {
            let files = match std::fs::read_dir(dir) {
                Ok(f) => f,
                Err(e) if matches!(e.kind(), io::ErrorKind::NotFound | io::ErrorKind::NotADirectory) => continue,
                Err(e) => return Err(e),
            };
            let mut empty = true;
            for file in files {
                let file = file?;
                empty = false;
                let meta = match file.metadata() {
                    Ok(m) => m,
                    // Another computer erased it just now.
                    Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
                    Err(e) => return Err(e),
                };
                match number(&file.file_name().to_string_lossy()).filter(|_| meta.is_file()) {
                    Some(n) => all.push((id.part(n), meta.len())),
                    None => others.push(file.path()),
                }
            }
            if empty {
                others.push(dir.clone());
            }
        }
        Ok((all, others))
    };
    let size = objects.len().div_ceil(workers).max(512);
    std::thread::scope(|scope| {
        let all: Vec<_> = objects.chunks(size).map(|part| scope.spawn(move || one(part))).collect();
        let mut found = (Vec::new(), Vec::new());
        for part in all {
            let (files, others) = part.join().expect("listing does not panic")?;
            found.0.extend(files);
            found.1.extend(others);
        }
        Ok(found)
    })
}

/// Which of these folders still have a part of an object.
pub(crate) fn list_of(folders: &HashSet<PathBuf>) -> io::Result<HashSet<PathBuf>> {
    let has = |dir: &PathBuf| -> io::Result<bool> {
        let Ok(all) = std::fs::read_dir(dir) else { return Ok(false) };
        for file in all {
            if number(&file?.file_name().to_string_lossy()).is_some() {
                return Ok(true);
            }
        }
        Ok(false)
    };
    let mut left = HashSet::new();
    for dir in folders {
        if has(dir)? {
            left.insert(dir.clone());
        }
    }
    Ok(left)
}

/// The size of the content, by that of its files.
pub(crate) fn size_of(bytes: u64) -> u64 {
    bytes.saturating_sub(bytes.div_ceil(SEALED) * (SALT + TAG) as u64)
}

/// How many blocks are worked on at once.
fn workers() -> usize {
    std::thread::available_parallelism().map_or(1, |n| n.get()).clamp(1, 8)
}

/// Does the same to each, in the cores there are, keeping the order.
fn each<T: Send, R: Send>(all: Vec<T>, work: impl Fn(T) -> R + Sync) -> Vec<R> {
    if all.len() < 2 {
        return all.into_iter().map(work).collect();
    }
    let work = &work;
    std::thread::scope(|scope| {
        let all: Vec<_> = all.into_iter().map(|one| scope.spawn(move || work(one))).collect();
        all.into_iter().map(|t| t.join().expect("ciphers do not panic")).collect()
    })
}

fn hash(purpose: &[u8], data: &[u8]) -> [u8; 32] {
    let mut out = [0; 32];
    crypto::blake2b(purpose, data, &mut out);
    out
}

/// Recognizes a content, whatever the keys and the computer. Kept only in the
/// record, which is encrypted.
#[derive(Default)]
struct Digest {
    leaves: Vec<u8>,
    parts: Vec<u8>,
}

impl Digest {
    fn leaf(block: &[u8]) -> [u8; 32] {
        hash(b"paios file block", block)
    }

    fn add(&mut self, leaf: [u8; 32]) {
        self.leaves.extend(leaf);
        if self.leaves.len() as u64 == 32 * PER_PART {
            self.close();
        }
    }

    fn close(&mut self) {
        if !self.leaves.is_empty() {
            self.parts.extend(hash(b"paios file part", &self.leaves));
            self.leaves.clear();
        }
    }

    fn finish(mut self, size: u64) -> [u8; 32] {
        self.close();
        self.parts.extend(size.to_le_bytes());
        hash(b"paios file", &self.parts)
    }
}

struct Inner {
    /// The folder `files` of the vault.
    root: PathBuf,
    vault: String,
    key: Key,
    device: u64,
    random: Random,
    /// Made or asked for since the vault was opened. The record that cites
    /// them may not be written yet.
    fresh: Mutex<HashSet<ObjectId>>,
    /// Found damaged when read, and not repaired yet.
    damaged: Mutex<HashSet<ObjectId>>,
    /// Coming from a copy now.
    arriving: Mutex<HashSet<ObjectId>>,
    arrived: Condvar,
    count: AtomicU64,
}

/// The files of the vault. Does not need the vault itself, so a long transfer
/// keeps nobody waiting.
#[derive(Clone)]
pub struct Objects(Arc<Inner>);

fn guard<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Nobody else brings the same object while this exists.
pub(crate) struct Claim<'a>(&'a Objects, ObjectId);

impl Drop for Claim<'_> {
    fn drop(&mut self) {
        guard(&self.0.0.arriving).remove(&self.1);
        self.0.0.arrived.notify_all();
    }
}

impl Objects {
    pub(crate) fn new(root: &Path, vault: &str, key: Key, device: u64, random: Random) -> Objects {
        Objects(Arc::new(Inner {
            root: root.join(FOLDER),
            vault: vault.into(),
            key,
            device,
            random,
            fresh: Mutex::default(),
            damaged: Mutex::default(),
            arriving: Mutex::default(),
            arrived: Condvar::new(),
            count: AtomicU64::new(0),
        }))
    }

    /// The same, for another device of the same vault.
    pub(crate) fn of(&self, device: u64) -> Objects {
        let i = &self.0;
        let key = Key::new(*i.key.expose());
        let root = i.root.parent().expect("inside the vault");
        Objects::new(root, &i.vault, key, device, i.random)
    }

    pub(crate) fn device(&self) -> u64 {
        self.0.device
    }

    pub(crate) fn root(&self) -> &Path {
        &self.0.root
    }

    fn folder(&self, id: &ObjectId) -> PathBuf {
        self.0.root.join(id.folder())
    }

    /// Ties a block to its vault, object and place, and says where the end is.
    fn context(&self, id: &ObjectId, block: u64, last: bool) -> Vec<u8> {
        let mut c = format!("paios file 1\0{}\0{id}\0", self.0.vault).into_bytes();
        c.extend(block.to_le_bytes());
        c.push(u8::from(last));
        c
    }

    /// Starts a new object. Nothing is there for others until it is finished.
    pub fn create(&self) -> Result<Incoming> {
        let mut id = [0; 16];
        (self.0.random)(&mut id)?;
        let id = ObjectId { device: self.0.device, id };
        let folder = self.folder(&id);
        if folder.exists() {
            return Err(Error::Damaged("the source of randomness repeats itself".into()));
        }
        let new = folder.with_extension("new");
        let parent = folder.parent().expect("inside the device's folder");
        let first = !parent.exists();
        files::private_dir(&new)?;
        if first {
            // Or a power cut could take the folders, with everything in them.
            sync_up(parent, self.0.root.parent().expect("inside the vault"))?;
        }
        Ok(Incoming {
            objects: self.clone(),
            id,
            new: Some(new),
            file: None,
            buffer: Vec::new(),
            block: 0,
            size: 0,
            digest: Digest::default(),
            broken: false,
        })
    }

    /// Whether it is all here, by the names and sizes of its files.
    pub fn has(&self, id: &ObjectId, size: u64) -> bool {
        let dir = self.folder(id);
        let len = |p: u64| std::fs::symlink_metadata(dir.join(format!("{p:06}"))).ok().filter(|m| m.is_file());
        // From the end, which is what an interrupted copy lacks.
        (0..parts(size)).rev().all(|p| len(p).map(|m| m.len()) == part_len(size, p))
    }

    /// Ready to read from any point. [`Error::Away`] if it is not here.
    pub fn open(&self, id: &ObjectId, size: u64) -> Result<Outgoing> {
        if !self.has(id, size) {
            return Err(Error::Away);
        }
        Ok(Outgoing { objects: self.clone(), id: *id, size, at: 0, first: 0, ready: Vec::new(), ahead: 1 })
    }

    /// Reads it all, to be sure that it is healthy and the one in the record.
    pub fn check(&self, id: &ObjectId, size: u64, digest: &[u8; 32]) -> Result<()> {
        if !self.has(id, size) {
            return Err(Error::Away);
        }
        let (mut all, mut block) = (Digest::default(), 0);
        while block < blocks(size) {
            let sealed = self.sealed(id, size, block, workers() as u64)?;
            let many = sealed.len() as u64;
            let leaves = each(sealed, |(n, bytes)| {
                let mut plain = self.unseal(id, size, n, &bytes)?;
                let leaf = Digest::leaf(&plain);
                crypto::wipe(&mut plain);
                Some(leaf)
            });
            for leaf in leaves {
                all.add(leaf.ok_or_else(|| self.is_damaged(id))?);
            }
            block += many;
        }
        if all.finish(size) != *digest {
            return Err(Error::Damaged("the file is not the one that the note had".into()));
        }
        Ok(())
    }

    /// Makes another object with the same content, that belongs to this device.
    pub fn adopt(&self, id: &ObjectId, size: u64) -> Result<Stored> {
        let (mut from, mut to) = (self.open(id, size)?, self.create()?);
        while let Some(block) = from.next_block()? {
            to.write_all(&block)?;
        }
        to.finish()
    }

    /// Erases it from this vault. Only for one that no record cites, such as a
    /// file that the person gave up attaching.
    pub fn remove(&self, id: &ObjectId) -> Result<()> {
        files::remove_dir(&self.folder(id))?;
        guard(&self.0.fresh).remove(id);
        guard(&self.0.damaged).remove(id);
        Ok(())
    }

    /// All that have something here, even if not whole.
    pub fn list(&self) -> Result<Vec<ObjectId>> {
        let mut all: Vec<ObjectId> = folders(&self.0.root)?.0.into_iter().map(|(id, _)| id).collect();
        all.sort();
        Ok(all)
    }

    pub(crate) fn holding(&self) -> io::Result<Holding> {
        Ok(holding(list(&self.0.root)?.0))
    }

    /// The next pass over a copy reads it all, and repairs it if it can.
    pub(crate) fn suspect(&self, id: &ObjectId) {
        guard(&self.0.damaged).insert(*id);
    }

    fn is_damaged(&self, id: &ObjectId) -> io::Error {
        self.suspect(id);
        io::Error::new(io::ErrorKind::InvalidData, format!("the file {id} is damaged"))
    }

    pub(crate) fn damaged(&self) -> HashSet<ObjectId> {
        guard(&self.0.damaged).clone()
    }

    pub(crate) fn repaired(&self, id: &ObjectId) {
        guard(&self.0.damaged).remove(id);
    }

    /// Keeps it from being swept until the vault is opened again.
    pub(crate) fn hold(&self, id: &ObjectId) {
        guard(&self.0.fresh).insert(*id);
    }

    /// The right to bring this one. Waits, if it `must`, for whoever has it.
    pub(crate) fn claim(&self, id: &ObjectId, must: bool) -> Option<Claim<'_>> {
        let mut busy = guard(&self.0.arriving);
        while busy.contains(id) {
            if !must {
                return None;
            }
            busy = self.0.arrived.wait(busy).unwrap_or_else(|e| e.into_inner());
        }
        busy.insert(*id);
        Some(Claim(self, *id))
    }

    /// A place for what comes from a copy, before it is known to be good.
    pub(crate) fn landing(&self) -> PathBuf {
        let n = self.0.count.fetch_add(1, Relaxed);
        self.0.root.join(format!("incoming-{:016x}-{n}.new", self.0.device))
    }

    /// Some sealed blocks, from `first` and at most to the end of its part.
    fn sealed(&self, id: &ObjectId, size: u64, first: u64, many: u64) -> io::Result<Vec<(u64, Vec<u8>)>> {
        let part = first / PER_PART;
        let file = File::open(self.folder(id).join(format!("{part:06}")))?;
        sealed(file, size, first, many)
    }

    fn unseal(&self, id: &ObjectId, size: u64, n: u64, bytes: &[u8]) -> Option<Vec<u8>> {
        let (salt, sealed) = bytes.split_first_chunk::<SALT>()?;
        crypto::open(&self.0.key, salt, &self.context(id, n, n + 1 == blocks(size)), sealed)
    }

    /// Whether this file is that part of the object, and healthy.
    pub(crate) fn is_healthy(&self, path: &Path, id: &ObjectId, size: u64, part: u64) -> io::Result<bool> {
        if !std::fs::symlink_metadata(path).is_ok_and(|m| m.is_file() && Some(m.len()) == part_len(size, part)) {
            return Ok(false);
        }
        let (mut block, end) = (part * PER_PART, blocks(size).min((part + 1) * PER_PART));
        while block < end {
            let some = sealed(File::open(path)?, size, block, workers() as u64)?;
            let many = some.len() as u64;
            let good = each(some, |(n, bytes)| match self.unseal(id, size, n, &bytes) {
                Some(mut plain) => {
                    crypto::wipe(&mut plain);
                    true
                }
                None => false,
            });
            if good.contains(&false) {
                return Ok(false);
            }
            block += many;
        }
        Ok(true)
    }

    /// The same, for a part that is in its place in this vault.
    pub(crate) fn is_healthy_here(&self, id: &ObjectId, size: u64, part: u64) -> io::Result<bool> {
        self.is_healthy(&self.0.root.join(id.part(part)), id, size, part)
    }

    /// What this device left half done when it was interrupted.
    pub(crate) fn clean(&self) -> io::Result<()> {
        let mine = format!("incoming-{:016x}-", self.0.device);
        let own = self.0.root.join(format!("{:016x}", self.0.device));
        for path in folders(&self.0.root)?.1 {
            let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
            if path.parent() == Some(&own) || name.starts_with(&mine) || files::is_older(&path, GRACE) {
                files::remove_dir(&path)?;
            }
        }
        Ok(())
    }

    /// Erases what no record needs. `cited` are all that the log has, and
    /// `dropped` the ones of records that left it. Unless the log is
    /// `complete`, only what was surely forgotten goes.
    pub(crate) fn sweep(
        &self,
        cited: &[Citation],
        dropped: &[Citation],
        complete: bool,
        forgotten: &dyn Fn(&[u8; 10]) -> Option<Forgotten>,
    ) -> Result<usize> {
        let (gone, live): (Vec<&Citation>, Vec<&Citation>) = cited.iter().partition(|c| forgotten(&c.note).is_some());
        let live: HashSet<ObjectId> = live.iter().map(|c| c.object).collect();
        let mut free: HashSet<ObjectId> = gone.iter().map(|c| c.object).collect();
        free.extend(dropped.iter().filter(|c| complete || forgotten(&c.note).is_some()).map(|c| c.object));
        let mut n = 0;
        for (id, path) in folders(&self.0.root)?.0 {
            let unknown = || {
                let fresh = guard(&self.0.fresh).contains(&id);
                complete && !fresh && (id.device == self.0.device || files::is_older(&path, GRACE))
            };
            if !live.contains(&id) && (free.contains(&id) || unknown()) {
                self.remove(&id)?;
                n += 1;
            }
        }
        Ok(n)
    }
}

/// Makes the new folders between `from` and `to` survive a power cut.
fn sync_up(from: &Path, to: &Path) -> io::Result<()> {
    for dir in from.ancestors() {
        files::sync_dir(dir)?;
        if dir == to {
            break;
        }
    }
    Ok(())
}

fn sealed(mut file: File, size: u64, first: u64, many: u64) -> io::Result<Vec<(u64, Vec<u8>)>> {
    let (part, all) = (first / PER_PART, blocks(size));
    let end = all.min((part + 1) * PER_PART).min(first + many);
    file.seek(SeekFrom::Start((first - part * PER_PART) * SEALED))?;
    let read = |n: u64| {
        let len = if n + 1 < all { SEALED } else { size - n * BLOCK as u64 + (SALT + TAG) as u64 };
        let mut bytes = vec![0; len as usize];
        file.read_exact(&mut bytes)?;
        Ok((n, bytes))
    };
    (first..end).map(read).collect()
}

/// An object being written. Dropped before [`Incoming::finish`], it leaves
/// nothing behind.
pub struct Incoming {
    objects: Objects,
    id: ObjectId,
    /// Until it is finished.
    new: Option<PathBuf>,
    /// The part being written.
    file: Option<(File, PathBuf)>,
    buffer: Vec<u8>,
    block: u64,
    size: u64,
    digest: Digest,
    /// A write failed, so there may be a hole.
    broken: bool,
}

impl Incoming {
    /// Encrypts and writes what is waiting. The last block says that it is.
    fn flush_blocks(&mut self, last: bool) -> io::Result<()> {
        let all: Vec<&[u8]> = if self.buffer.is_empty() { vec![&[][..]] } else { self.buffer.chunks(BLOCK).collect() };
        let many = all.len() as u64;
        let mut work = Vec::new();
        for (i, plain) in all.into_iter().enumerate() {
            let mut salt = [0; SALT];
            (self.objects.0.random)(&mut salt)?;
            work.push((self.block + i as u64, salt, plain));
        }
        let (o, id, end) = (&self.objects, &self.id, self.block + many);
        let done = each(work, |(n, salt, plain)| {
            let context = o.context(id, n, last && n + 1 == end);
            (salt, crypto::seal(&o.0.key, &salt, &context, plain), Digest::leaf(plain))
        });
        for (salt, sealed, leaf) in done {
            if self.block.is_multiple_of(PER_PART) {
                self.end_part()?;
                let dir = self.new.as_ref().expect("not finished");
                let path = dir.join(format!("{:06}", self.block / PER_PART));
                self.file = Some((files::private_file(&path)?, path));
            }
            let (file, path) = self.file.as_mut().expect("opened with its first block");
            files::write(file, path, &salt)?;
            files::write(file, path, &sealed)?;
            self.digest.add(leaf);
            self.block += 1;
        }
        crypto::wipe(&mut self.buffer);
        self.buffer.clear();
        Ok(())
    }

    fn end_part(&mut self) -> io::Result<()> {
        // Closed too: Windows does not rename folders with open files.
        self.file.take().map_or(Ok(()), |(file, _)| files::sync(&file))
    }

    /// When it returns, the object is on the disk, and may be cited.
    pub fn finish(mut self) -> Result<Stored> {
        if self.broken {
            return Err(Error::Damaged("the file was not written whole".into()));
        }
        self.flush_blocks(true)?;
        self.end_part()?;
        let new = self.new.clone().expect("not finished");
        files::sync_dir(&new)?;
        let folder = self.objects.folder(&self.id);
        self.objects.hold(&self.id);
        files::rename(&new, &folder)?;
        self.new = None;
        files::sync_dir(folder.parent().expect("inside the device's folder"))?;
        let digest = std::mem::take(&mut self.digest).finish(self.size);
        Ok(Stored { id: self.id, size: self.size, digest })
    }
}

impl Write for Incoming {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if self.broken {
            return Err(io::Error::other("an earlier write failed"));
        }
        let most = workers() * BLOCK;
        // Only when more comes is it known that none of these is the last.
        if self.buffer.len() == most && !bytes.is_empty() {
            self.broken = true;
            self.flush_blocks(false)?;
            self.broken = false;
        }
        let n = bytes.len().min(most - self.buffer.len());
        self.buffer.extend_from_slice(&bytes[..n]);
        self.size += n as u64;
        Ok(n)
    }

    /// Nothing counts before [`Incoming::finish`].
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Drop for Incoming {
    fn drop(&mut self) {
        crypto::wipe(&mut self.buffer);
        self.file = None;
        if let Some(new) = &self.new {
            let _ = files::remove_dir(new);
        }
    }
}

/// An object being read, from any point. Keeps no file open between reads.
pub struct Outgoing {
    objects: Objects,
    id: ObjectId,
    size: u64,
    at: u64,
    /// Blocks already decrypted, from this number on.
    first: u64,
    ready: Vec<Vec<u8>>,
    /// How many to decrypt next. Grows while the reading goes straight on.
    ahead: u64,
}

impl Outgoing {
    pub fn size(&self) -> u64 {
        self.size
    }

    /// Gets ready the block where the reading is.
    fn load(&mut self) -> io::Result<usize> {
        let block = self.at / BLOCK as u64;
        let end = self.first + self.ready.len() as u64;
        if !(self.first..end).contains(&block) {
            self.ahead = if block == end && end > 0 { (self.ahead * 2).min(workers() as u64) } else { 1 };
            self.forget();
            let sealed = self.objects.sealed(&self.id, self.size, block, self.ahead)?;
            let (o, id, size) = (&self.objects, &self.id, self.size);
            let plain: Option<Vec<Vec<u8>>> =
                each(sealed, |(n, bytes)| o.unseal(id, size, n, &bytes)).into_iter().collect();
            self.ready = plain.ok_or_else(|| self.objects.is_damaged(&self.id))?;
            self.first = block;
        }
        Ok((block - self.first) as usize)
    }

    fn next_block(&mut self) -> io::Result<Option<Vec<u8>>> {
        if self.at >= self.size {
            return Ok(None);
        }
        let i = self.load()?;
        let block = self.ready[i].clone();
        self.at += block.len() as u64;
        Ok(Some(block))
    }

    fn forget(&mut self) {
        self.ready.iter_mut().for_each(|b| crypto::wipe(b));
        self.ready.clear();
    }
}

impl Read for Outgoing {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if self.at >= self.size || out.is_empty() {
            return Ok(0);
        }
        let block = self.load()?;
        let rest = &self.ready[block][(self.at % BLOCK as u64) as usize..];
        let n = rest.len().min(out.len());
        out[..n].copy_from_slice(&rest[..n]);
        self.at += n as u64;
        Ok(n)
    }
}

impl Seek for Outgoing {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let at = match to {
            SeekFrom::Start(n) => Some(n),
            SeekFrom::End(n) => self.size.checked_add_signed(n),
            SeekFrom::Current(n) => self.at.checked_add_signed(n),
        };
        self.at = at.ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "before the beginning"))?;
        Ok(self.at)
    }
}

impl Drop for Outgoing {
    fn drop(&mut self) {
        self.forget();
    }
}

const _: () = assert!(KEY == 32);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_by_arithmetic() {
        let (b, extra) = (BLOCK as u64, (SALT + TAG) as u64);
        assert_eq!((blocks(0), parts(0), part_len(0, 0), part_len(0, 1)), (1, 1, Some(extra), None));
        assert_eq!((blocks(b), blocks(b + 1)), (1, 2));
        assert_eq!((parts(64 * b), part_len(64 * b, 0)), (1, Some(PART)));
        assert_eq!((parts(64 * b + 1), part_len(64 * b + 1, 1)), (2, Some(1 + extra)));
        // Nothing overflows, whatever a record says.
        assert!(part_len(u64::MAX, parts(u64::MAX) - 1).is_some());
        const { assert!(PART < 100_000_000) };
    }

    #[test]
    fn names() {
        let id = ObjectId { device: 10, id: [1; 16] };
        assert_eq!(id.to_string(), format!("000000000000000a-{}", "01".repeat(16)));
        assert_eq!(ObjectId::parse(&id.to_string()), Some(id));
        for bad in ["", "-", "a-b", &id.to_string().to_uppercase(), &id.to_string().replacen('0', "+", 1)] {
            assert_eq!(ObjectId::parse(bad), None, "{bad}");
        }
        let part = |n: &str| (format!("{}/{n}", id.folder()), 5);
        let all = ["000001", "1", "000001.new", "0000001", "../000002", "1000000"].map(part);
        assert_eq!(holding(all)[&id].numbers().collect::<Vec<_>>(), [1, 1_000_000]);
    }
}
