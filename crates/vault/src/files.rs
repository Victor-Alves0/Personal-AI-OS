//! Care with files: private, whole and really on the disk.

use std::fs::{self, File};
use std::io::{Result, Write};
use std::path::{Path, PathBuf};

pub fn private_dir(path: &Path) -> Result<()> {
    let mut b = fs::DirBuilder::new();
    b.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut b, 0o700);
    b.create(path)
}

pub fn private_file(path: &Path) -> Result<File> {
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
    let _ = fs::remove_file(&new);
    let mut f = private_file(&new)?;
    f.write_all(content)?;
    f.sync_all()?;
    drop(f);
    fs::rename(&new, path)?;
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
