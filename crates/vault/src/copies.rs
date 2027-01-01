//! Keeps other folders equal to the vault, in both directions.
//!
//! Nothing that comes from a copy is trusted before it decrypts, and no
//! healthy file is ever replaced by a damaged or an older one.

use crate::owner::{self, Seal};
use crate::segment::{self, Segment};
use crate::versions::{self, Retention};
use crate::{Error, HEADER, Header, Key, Random, Record, Result, files, header_line};
use paios_crypto::owner::Owner;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

/// Used when the chosen folder already has other things in it.
const SUBFOLDER: &str = "paios-vault";

pub(crate) type Stamp = Option<(u64, SystemTime)>;

/// Files that were equal the last time, so as not to read them again.
#[derive(Default)]
pub struct Seen(pub(crate) HashMap<PathBuf, (Stamp, Stamp)>);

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
    pub(crate) owner: Arc<Owner>,
    pub(crate) random: Random,
    pub(crate) device: u64,
}

/// What only the caller knows.
pub struct Rules<'a> {
    /// Reads a file of the vault while nobody is writing it.
    pub read: &'a dyn Fn(&Path) -> std::io::Result<Vec<u8>>,
    /// Whether a record must leave every version too.
    pub erased: &'a dyn Fn(&[u8]) -> bool,
    /// How many were ever erased like that.
    pub erasures: u64,
    pub retention: Retention,
    /// Seconds since 1970.
    pub now: u64,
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

pub(crate) fn stamp(path: &Path) -> Stamp {
    let m = std::fs::metadata(path).ok()?;
    Some((m.len(), m.modified().ok()?))
}

pub(crate) fn optional(r: std::io::Result<Vec<u8>>) -> std::io::Result<Option<Vec<u8>>> {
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
    /// Whether the vault's own folder still has the vault that is open.
    pub fn check(&self) -> Result<()> {
        match Header::read(&self.root)?.signer {
            Some(by) if by == self.owner.public() => Ok(()),
            Some(_) => Err(Error::NotYours(self.root.display().to_string())),
            None => Err(Error::Damaged(format!("{HEADER} of this computer was altered or damaged"))),
        }
    }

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
    /// and this device's own files may still change.
    pub fn run(&self, folder: &Path, opening: bool, seen: &mut Seen, rules: &Rules) -> Result<Report> {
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
            let (a, b) = (optional((rules.read)(&here))?, optional(std::fs::read(&there))?);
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
                    if b.healthy && b.revision < a.revision {
                        self.set_aside(folder, device, number, &b.bytes, rules)?;
                    }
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
        let mut devices = BTreeSet::from_iter(files::devices(&mine)?);
        devices.extend(files::devices(&theirs)?);
        for device in devices {
            self.seal(device, &mine, &theirs, opening, &mut r)?;
        }
        if !opening {
            self.keep_versions(folder, seen, rules)?;
        }
        Ok(r)
    }

    /// Both sides keep the latest signed declaration of each device.
    fn seal(&self, device: u64, mine: &Path, theirs: &Path, opening: bool, r: &mut Report) -> Result<()> {
        let name = format!("{device:016x}/{}", owner::SEAL);
        let (here, there) = (mine.join(&name), theirs.join(&name));
        let (a, b) = (optional(std::fs::read(&here))?, optional(std::fs::read(&there))?);
        if a == b {
            return Ok(());
        }
        let read = |t: &Option<Vec<u8>>| Seal::read(t.as_ref()?, &self.id, device, self.owner.public());
        let at = |t| read(t).map(|s| (s.at, s.last));
        match (at(&a), at(&b)) {
            (x, y) if x > y => {
                if !opening {
                    files::private_dir(there.parent().expect("inside log"))?;
                    files::replace(&there, &a.expect("it was read"))?;
                }
            }
            (x, y) if x < y && device != self.device => {
                files::private_dir(here.parent().expect("inside log"))?;
                files::replace(&here, &b.expect("it was read"))?;
            }
            (Some(_), Some(_)) => {}
            _ if device != self.device => r.problems.push(format!("{name} was altered or damaged")),
            _ => {}
        }
        Ok(())
    }

    fn header(&self, folder: &Path, opening: bool, r: &mut Report) -> Result<()> {
        let path = folder.join(HEADER);
        // Without this check, a disk that is not connected would be taken for
        // an empty copy, and written in the wrong place.
        let there = std::fs::read_to_string(&path).map_err(|_| Error::Away)?;
        let here = std::fs::read_to_string(self.root.join(HEADER))?;
        if here == there {
            return Ok(());
        }
        let mine = Header::parse(&here).filter(|h| h.signer.as_deref() == Some(self.owner.public()));
        let Some(mine) = mine else {
            let m = format!("{HEADER} of this computer was altered or damaged, so it was not copied: lock and unlock");
            r.problems.push(m);
            return Ok(());
        };
        let give = match Header::parse(&there) {
            // Signed by somebody else: nothing is written nor received.
            Some(Header { signer: Some(by), .. }) if by != self.owner.public() => {
                return Err(Error::NotYours(folder.display().to_string()));
            }
            Some(h) if h.id != self.id => return Err(Error::NotYours(folder.display().to_string())),
            None | Some(Header { signer: None, .. }) => {
                if !opening {
                    r.problems.push(format!("{HEADER} of this copy was altered or damaged, and was repaired"));
                }
                true
            }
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
        let (mine, theirs) = (Header::read(&root)?, Header::read(&place)?);
        if mine.id != theirs.id || theirs.signer.is_some() && mine.signer != theirs.signer {
            return Err(Error::NotYours(place.display().to_string()));
        }
    } else {
        files::private_dir(&place)?;
        files::replace(&header, &std::fs::read(root.join(HEADER))?)?;
    }
    Ok(place)
}

/// What came back from a copy.
pub struct Restored {
    pub folder: PathBuf,
    /// Tells this vault from any other. Nothing if its signature is broken.
    pub code: Option<String>,
    /// When a device last declared, signed, what it had written.
    pub at: Option<u64>,
}

/// Brings a vault back from a copy, as it is there or as it was on a day that
/// has a version.
pub fn restore(folder: &Path, root: &Path, day: Option<&str>) -> Result<Restored> {
    if root.join(HEADER).exists() {
        return Err(Error::Damaged("there is already a vault here".into()));
    }
    let folder = place_in(&folder.canonicalize()?)?;
    let header = std::fs::read(folder.join(HEADER)).map_err(|_| Error::Damaged("there is no vault in it".into()))?;
    let Header { id, signer, .. } = Header::read(&folder)?;
    let mut at = None;
    let past = day.map(|day| versions::files_on(&folder, day)).transpose()?;
    // The declarations are about today, so an earlier state goes without them.
    let devices = if past.is_some() { Vec::new() } else { files::devices(&folder.join("log"))? };
    for device in devices {
        let name = Path::new("log").join(format!("{device:016x}")).join(owner::SEAL);
        let Some(text) = optional(std::fs::read(folder.join(&name)))? else { continue };
        if let Some(seal) = signer.as_ref().and_then(|by| Seal::read(&text, &id, device, by)) {
            at = at.max(Some(seal.at));
            files::private_dir(root.join(&name).parent().expect("inside log"))?;
            files::replace(&root.join(&name), &text)?;
        }
    }
    let put = |device: u64, number: u64, bytes: &[u8]| -> Result<()> {
        let dir = root.join("log").join(format!("{device:016x}"));
        files::private_dir(&dir)?;
        Ok(files::replace(&dir.join(format!("{number:06}.jsonl")), bytes)?)
    };
    match past {
        Some(all) => all.iter().try_for_each(|(device, number, bytes)| put(*device, *number, bytes))?,
        None => {
            for (device, number, path) in files::segments(&folder.join("log"), &mut Vec::new())? {
                put(device, number, &std::fs::read(path)?)?;
            }
        }
    }
    files::private_dir(root)?;
    // Last, so that an interrupted restore is not taken for a whole vault.
    files::replace(&root.join(HEADER), &header)?;
    Ok(Restored { folder, code: signer.map(|s| owner::code(&s)), at })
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
