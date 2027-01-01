//! Keeps other folders equal to the vault, in both directions.
//!
//! Nothing that comes from a copy is trusted before it decrypts, and no
//! healthy file is ever replaced by a damaged or an older one.

use crate::segment::{self, Segment};
use crate::{Error, HEADER, Header, Key, Record, Result, files, header_line};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Used when the chosen folder already has other things in it.
const SUBFOLDER: &str = "paios-vault";

type Stamp = Option<(u64, SystemTime)>;

/// Files that were equal the last time, so as not to read them again.
#[derive(Default)]
pub struct Seen(HashMap<PathBuf, (Stamp, Stamp)>);

#[derive(Default)]
pub struct Report {
    /// Records that were only in the copy.
    pub received: Vec<Record>,
    /// Files written in the copy.
    pub sent: usize,
    pub problems: Vec<String>,
    /// The copy had more from this very device than this computer.
    pub(crate) behind: bool,
}

/// What is needed to compare and decrypt, apart from the open vault, so that
/// a slow disk does not hold anyone back.
pub struct Copier {
    pub(crate) root: PathBuf,
    pub(crate) id: String,
    pub(crate) key: Key,
    pub(crate) device: u64,
}

struct Side {
    bytes: Vec<u8>,
    segment: Option<Segment>,
    /// Complete and undamaged.
    healthy: bool,
    revision: u64,
    last: u64,
}

#[derive(Debug, PartialEq)]
enum Choice {
    Give,
    Take,
    Keep,
}

fn stamp(path: &Path) -> Stamp {
    let m = std::fs::metadata(path).ok()?;
    Some((m.len(), m.modified().ok()?))
}

fn optional(r: std::io::Result<Vec<u8>>) -> std::io::Result<Option<Vec<u8>>> {
    match r {
        Ok(b) => Ok(Some(b)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

/// Which side is newer, when they differ.
fn choose(mine: &Side, theirs: &Side) -> Choice {
    match (mine.healthy, theirs.healthy) {
        // What is damaged only gives way to something at least as complete.
        (true, false) if mine.last >= theirs.last && mine.revision >= theirs.revision => Choice::Give,
        (false, true) if theirs.last >= mine.last && theirs.revision >= mine.revision => Choice::Take,
        (true, true) if mine.revision > theirs.revision => Choice::Give,
        (true, true) if mine.revision < theirs.revision => Choice::Take,
        (true, true) if mine.bytes.starts_with(&theirs.bytes) => Choice::Give,
        (true, true) if theirs.bytes.starts_with(&mine.bytes) => Choice::Take,
        _ => Choice::Keep,
    }
}

impl Copier {
    fn side(&self, device: u64, number: u64, mut bytes: Vec<u8>) -> Side {
        let line = |revision| header_line(&self.id, device, number, revision);
        let segment = segment::parse(&bytes, &self.key, &line).ok().filter(|s| s.healthy > 0);
        let healthy = segment.as_ref().is_some_and(|s| s.problems.is_empty());
        if let (true, Some(s)) = (healthy, &segment) {
            // An unfinished last line was never confirmed.
            bytes.truncate(s.healthy as usize);
        }
        let last = segment.as_ref().and_then(|s| s.records.last()).map_or(0, |r| r.0);
        Side { healthy, revision: segment.as_ref().map_or(0, |s| s.revision), last, segment, bytes }
    }

    /// Makes `folder` and the vault equal. While `opening`, it only receives,
    /// and this device's own files may still change. `read` reads a file of
    /// the vault while nobody is writing it.
    pub fn run(
        &self,
        folder: &Path,
        opening: bool,
        seen: &mut Seen,
        read: &dyn Fn(&Path) -> std::io::Result<Vec<u8>>,
    ) -> Result<Report> {
        let mut r = Report::default();
        self.header(folder, opening, &mut r)?;
        let (mine, theirs) = (self.root.join("log"), folder.join("log"));
        let mut all = BTreeSet::new();
        for log in [&mine, &theirs] {
            let found = files::segments(log, &mut Vec::new())?;
            all.extend(found.into_iter().map(|(device, number, _)| (device, number)));
        }
        for (device, number) in all {
            let name = format!("{device:016x}/{number:06}.jsonl");
            let (here, there) = (mine.join(&name), theirs.join(&name));
            let stamps = (stamp(&here), stamp(&there));
            if stamps.0.is_some() && seen.0.get(&there) == Some(&stamps) {
                continue;
            }
            let (a, b) = (optional(read(&here))?, optional(std::fs::read(&there))?);
            if a == b {
                seen.0.insert(there, stamps);
                continue;
            }
            let a_missing = a.is_none();
            let (a, b) = (a.unwrap_or_default(), b.unwrap_or_default());
            let (a, b) = (self.side(device, number, a), self.side(device, number, b));
            let choice = if b.bytes.is_empty() && a.healthy { Choice::Give } else { choose(&a, &b) };
            match choice {
                Choice::Take if device == self.device && !opening => {
                    r.problems.push(format!("{name}: the copy is ahead, lock and unlock to receive it"));
                }
                Choice::Take => {
                    if !a_missing && !a.healthy && !a.bytes.is_empty() {
                        std::fs::copy(&here, here.with_extension("damaged"))?;
                    }
                    files::private_dir(here.parent().expect("inside log"))?;
                    files::replace(&here, &b.bytes)?;
                    r.behind |= device == self.device;
                    let had: HashSet<u64> = a.segment.iter().flat_map(|s| s.records.iter().map(|r| r.0)).collect();
                    let new = b.segment.into_iter().flat_map(|s| s.records).filter(|(seq, _)| !had.contains(seq));
                    r.received.extend(new.map(|(seq, data)| Record { device, seq, data }));
                }
                Choice::Give if opening => {}
                Choice::Give => {
                    files::private_dir(there.parent().expect("inside log"))?;
                    files::replace(&there, &a.bytes)?;
                    // Only what can be read back counts as copied.
                    if std::fs::read(&there)? != a.bytes {
                        return Err(Error::Damaged(format!("{name} came back different from the copy")));
                    }
                    r.sent += 1;
                }
                Choice::Keep => {
                    r.problems.push(format!("{name}: the vault and the copy disagree, neither was changed"));
                }
            }
        }
        Ok(r)
    }

    fn header(&self, folder: &Path, opening: bool, r: &mut Report) -> Result<()> {
        let path = folder.join(HEADER);
        // Without this check, a disk that is not connected would be taken for
        // an empty copy, and written in the wrong place.
        let there = std::fs::read_to_string(&path).map_err(|_| Error::Damaged("not available now".into()))?;
        let here = std::fs::read_to_string(self.root.join(HEADER))?;
        if here == there {
            return Ok(());
        }
        let mine = Header::parse(&here).ok_or_else(|| Error::Damaged(format!("{HEADER} is damaged")))?;
        let give = match Header::parse(&there) {
            Some(h) if h.id != self.id => return Err(Error::Damaged("there is another vault in this folder".into())),
            Some(h) if h.revision > mine.revision => {
                r.problems.push("the password or the recovery key was changed on another device: lock and unlock, with the new password".into());
                false
            }
            Some(h) if h.revision == mine.revision => {
                r.problems.push(
                    "the password or the recovery key was changed on two devices at once: change it again on one"
                        .into(),
                );
                false
            }
            _ => true,
        };
        if give && !opening {
            files::replace(&path, here.as_bytes())?;
            r.sent += 1;
        }
        Ok(())
    }
}

/// The folder itself or, if it has other things, one inside it.
fn place_in(folder: &Path) -> Result<PathBuf> {
    if folder.join(HEADER).exists() || std::fs::read_dir(folder)?.next().is_none() {
        return Ok(folder.into());
    }
    Ok(folder.join(SUBFOLDER))
}

/// Gets a folder ready to receive copies and returns the one to use.
pub fn prepare_copy(root: &Path, folder: &Path) -> Result<PathBuf> {
    let (root, folder) = (root.canonicalize()?, folder.canonicalize()?);
    if folder.starts_with(&root) || root.starts_with(&folder) && folder.join(HEADER).exists() {
        return Err(Error::Damaged("choose a folder outside the vault".into()));
    }
    let place = place_in(&folder)?;
    let header = place.join(HEADER);
    if header.exists() {
        if Header::read(&place)?.id != Header::read(&root)?.id {
            return Err(Error::Damaged("there is another vault in this folder".into()));
        }
    } else {
        files::private_dir(&place)?;
        files::replace(&header, &std::fs::read(root.join(HEADER))?)?;
    }
    Ok(place)
}

/// Brings a vault back from a copy. Returns the folder of the copy.
pub fn restore(folder: &Path, root: &Path) -> Result<PathBuf> {
    if root.join(HEADER).exists() {
        return Err(Error::Damaged("there is already a vault here".into()));
    }
    let folder = place_in(&folder.canonicalize()?)?;
    let header = std::fs::read(folder.join(HEADER)).map_err(|_| Error::Damaged("there is no vault in it".into()))?;
    Header::read(&folder)?;
    for (device, number, path) in files::segments(&folder.join("log"), &mut Vec::new())? {
        let dir = root.join("log").join(format!("{device:016x}"));
        files::private_dir(&dir)?;
        files::replace(&dir.join(format!("{number:06}.jsonl")), &std::fs::read(path)?)?;
    }
    files::private_dir(root)?;
    // Last, so that an interrupted restore is not taken for a whole vault.
    files::replace(&root.join(HEADER), &header)?;
    Ok(folder)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_newer_healthy_side_wins() {
        let side = |bytes: &str, healthy, revision| Side {
            bytes: bytes.into(),
            segment: None,
            healthy,
            revision,
            last: bytes.len() as u64,
        };
        let c = |a: (&str, bool, u64), b: (&str, bool, u64)| choose(&side(a.0, a.1, a.2), &side(b.0, b.1, b.2));
        assert_eq!(c(("abc", true, 0), ("ab", true, 0)), Choice::Give);
        assert_eq!(c(("ab", true, 0), ("abc", true, 0)), Choice::Take);
        assert_eq!(c(("abx", true, 0), ("aby", true, 0)), Choice::Keep);
        assert_eq!(c(("a", true, 1), ("abc", true, 0)), Choice::Give);
        assert_eq!(c(("abc", true, 0), ("abc", false, 0)), Choice::Give);
        assert_eq!(c(("abc", false, 0), ("abc", true, 0)), Choice::Take);
        // The damaged side has more: a person must look.
        assert_eq!(c(("ab", true, 0), ("abc", false, 0)), Choice::Keep);
        assert_eq!(c(("abc", false, 0), ("ab", true, 0)), Choice::Keep);
        assert_eq!(c(("abc", false, 0), ("abc", false, 0)), Choice::Keep);
    }
}
