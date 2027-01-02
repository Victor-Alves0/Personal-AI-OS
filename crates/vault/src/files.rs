//! Care with files: private, whole and really on the disk.

use std::fs::{self, File};
use std::io::{Result, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// Lets the tests stop everything at any step, or fill a disk. Does nothing,
/// and costs nothing, in the program that people use.
#[doc(hidden)]
pub mod faults {
    #[cfg(debug_assertions)]
    mod on {
        use std::cell::{Cell, RefCell};
        use std::io::{Error, ErrorKind, Result};
        use std::path::{Path, PathBuf};

        thread_local! {
            static LEFT: Cell<Option<usize>> = const { Cell::new(None) };
            static DISK: RefCell<Option<(PathBuf, u64)>> = const { RefCell::new(None) };
        }

        /// From this thread's step number `n` on, nothing reaches the disk, as
        /// if the computer had stopped. Returns the steps that were left.
        pub fn crash_after(n: Option<usize>) -> Option<usize> {
            LEFT.replace(n)
        }

        /// The files in this folder may not take more than `most` bytes.
        pub fn disk(size: Option<(PathBuf, u64)>) {
            DISK.replace(size);
        }

        pub(crate) fn step() -> Result<()> {
            match LEFT.get() {
                Some(0) => Err(Error::other("stopped by the test")),
                n => {
                    LEFT.set(n.map(|n| n - 1));
                    Ok(())
                }
            }
        }

        /// Of the many writes of a big file, stops only at some.
        pub(crate) fn write_step(path: &Path, bytes: &[u8]) -> Result<()> {
            let at = path.metadata().map_or(0, |m| m.len());
            if LEFT.get() == Some(0) || at % (16 << 20) < bytes.len() as u64 { step() } else { Ok(()) }
        }

        fn used(path: &Path) -> u64 {
            let Ok(all) = std::fs::read_dir(path) else { return path.metadata().map_or(0, |m| m.len()) };
            all.flatten().map(|e| used(&e.path())).sum()
        }

        pub(crate) fn room(path: &Path, more: usize) -> Result<()> {
            let full = |d: &Option<(PathBuf, u64)>| {
                d.as_ref().is_some_and(|(dir, most)| path.starts_with(dir) && used(dir) + more as u64 > *most)
            };
            if DISK.with_borrow(full) { Err(ErrorKind::StorageFull.into()) } else { Ok(()) }
        }
    }
    #[cfg(debug_assertions)]
    pub use on::{crash_after, disk};
    #[cfg(debug_assertions)]
    pub(crate) use on::{room, step, write_step};

    #[cfg(not(debug_assertions))]
    pub(crate) fn step() -> std::io::Result<()> {
        Ok(())
    }
    #[cfg(not(debug_assertions))]
    pub(crate) fn write_step(_: &std::path::Path, _: &[u8]) -> std::io::Result<()> {
        Ok(())
    }
    #[cfg(not(debug_assertions))]
    pub(crate) fn room(_: &std::path::Path, _: usize) -> std::io::Result<()> {
        Ok(())
    }
}
use faults::{room, step, write_step};

/// Writes at the end of a file that is open, which is in `path`.
pub fn write(file: &mut File, path: &Path, bytes: &[u8]) -> Result<()> {
    write_step(path, bytes)?;
    room(path, bytes.len())?;
    file.write_all(bytes)
}

pub fn sync(file: &File) -> Result<()> {
    step()?;
    file.sync_all()
}

/// Windows refuses for a moment while another program, such as an antivirus,
/// looks at the file.
fn insist(mut f: impl FnMut() -> Result<()>) -> Result<()> {
    step()?;
    let mut left = if cfg!(windows) { 20 } else { 0 };
    loop {
        match f() {
            Err(e) if left > 0 && e.kind() == std::io::ErrorKind::PermissionDenied => left -= 1,
            done => return done,
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

pub fn rename(from: &Path, to: &Path) -> Result<()> {
    insist(|| fs::rename(from, to))
}

/// It is fine if there is none.
pub fn remove(path: &Path) -> Result<()> {
    match insist(|| fs::remove_file(path)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// The folder with everything in it. It is fine if there is none.
pub fn remove_dir(path: &Path) -> Result<()> {
    let Ok(all) = fs::read_dir(path) else { return Ok(()) };
    for e in all {
        let e = e?;
        if e.file_type()?.is_dir() { remove_dir(&e.path())? } else { remove(&e.path())? }
    }
    match insist(|| fs::remove_dir(path)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// Whether nothing was written in it for this long.
pub fn is_older(path: &Path, than: Duration) -> bool {
    let at = fs::symlink_metadata(path).and_then(|m| m.modified());
    at.is_ok_and(|at| SystemTime::now().duration_since(at).is_ok_and(|age| age > than))
}

pub fn private_dir(path: &Path) -> Result<()> {
    if path.is_dir() {
        return Ok(());
    }
    step()?;
    let mut b = fs::DirBuilder::new();
    b.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut b, 0o700);
    b.create(path)
}

pub fn private_file(path: &Path) -> Result<File> {
    step()?;
    let mut o = File::options();
    o.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
    o.open(path)
}

/// Makes a new or renamed file survive a power cut. Windows has no equivalent
/// and does not need it.
pub fn sync_dir(path: &Path) -> Result<()> {
    #[cfg(unix)]
    File::open(path)?.sync_all()?;
    #[cfg(not(unix))]
    let _ = path;
    Ok(())
}

/// Replaces a file whole: readers see the old content or the new, never half.
pub fn replace(path: &Path, content: &[u8]) -> Result<()> {
    let dir = path.parent().expect("files always have a folder");
    let mut name = path.file_name().expect("files always have a name").to_os_string();
    name.push(".new");
    let new = dir.join(name);
    let _ = remove(&new);
    let mut f = private_file(&new)?;
    if let Err(e) = write(&mut f, &new, content).and_then(|()| sync(&f)) {
        // On a full disk, half a file would only take the room of others.
        drop(f);
        let _ = remove(&new);
        return Err(e);
    }
    drop(f);
    rename(&new, path)?;
    sync_dir(dir)
}

/// The devices that have a folder, even an empty one.
pub fn devices(log: &Path) -> Result<Vec<u64>> {
    if !log.exists() {
        return Ok(Vec::new());
    }
    let mut found = Vec::new();
    for dir in fs::read_dir(log)? {
        let name = dir?.file_name().to_string_lossy().into_owned();
        found.extend(u64::from_str_radix(&name, 16).ok().filter(|_| name.len() == 16));
    }
    Ok(found)
}

/// Every log file, by device and number.
pub fn segments(log: &Path, problems: &mut Vec<String>) -> Result<Vec<(u64, u64, PathBuf)>> {
    let mut found = Vec::new();
    if !log.exists() {
        return Ok(found);
    }
    for dir in fs::read_dir(log)? {
        let dir = dir?.path();
        let name = dir.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let device = u64::from_str_radix(&name, 16).ok().filter(|_| name.len() == 16);
        let Some(device) = device.filter(|_| dir.is_dir()) else {
            problems.push(format!("log/{name} ignored: not a device folder"));
            continue;
        };
        let mut numbers = Vec::new();
        for file in fs::read_dir(&dir)? {
            let path = file?.path();
            let file = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
            let number = file.strip_suffix(".jsonl").filter(|n| n.len() == 6).and_then(|n| n.parse::<u64>().ok());
            match number {
                Some(n) => {
                    numbers.push(n);
                    found.push((device, n, path));
                }
                None if file == crate::owner::SEAL => {}
                // Left by an interrupted replacement, or set aside by us.
                None if file.ends_with(".new") || file.ends_with(".damaged") => {}
                // Sync programs leave copies like this when two sides changed.
                None => problems.push(format!("log/{name}/{file} ignored: unknown name")),
            }
        }
        let last = numbers.iter().max().copied().unwrap_or(0);
        for n in (1..=last).filter(|n| !numbers.contains(n)) {
            problems.push(format!("log/{name}/{n:06}.jsonl is missing"));
        }
    }
    found.sort();
    Ok(found)
}
