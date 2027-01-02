//! Keeps other folders equal to the vault, in both directions.
//!
//! Nothing that comes from a copy is trusted before it decrypts, and no
//! healthy file is ever replaced by a damaged or an older one.

use crate::carry::{self, Carrier, Depot, Folder};
use crate::objects::{Holding, ObjectId, Objects, parts};
use crate::owner::{self, Seal};
use crate::segment::{self, Segment};
use crate::versions::{self, Retention};
use crate::{Error, HEADER, Header, Key, Random, Record, Result, files, header_line};
use paios_crypto::owner::Owner;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Instant, SystemTime};

/// How long the objects of another device stay after their note is forgotten.
const WAIT: u64 = 30 * 86400;
/// Used when the chosen folder already has other things in it.
const SUBFOLDER: &str = "paios-vault";

pub(crate) type Stamp = Option<(u64, SystemTime)>;

/// What was read the last time, so as not to read it again. One for each copy.
#[derive(Default)]
pub struct Seen {
    /// Files that were equal.
    pub(crate) equal: HashMap<PathBuf, (Stamp, Stamp)>,
    /// What each log file cites, on both sides.
    plans: HashMap<PathBuf, ((Stamp, Stamp), Plan)>,
    /// What each file set aside cites.
    pub(crate) aside: HashMap<PathBuf, (Stamp, Arc<Scan>)>,
    /// When this computer, and the copy, had no more room.
    pub(crate) full: [Option<Instant>; 2],
}

#[derive(Default)]
pub struct Report {
    /// Records that were only in the copy.
    pub received: Vec<Record>,
    /// Files written in the copy.
    pub sent: usize,
    pub problems: Vec<String>,
    pub objects_received: usize,
    pub objects_sent: usize,
    /// Objects left for later, because it was asked to stop or something
    /// failed. Another pass continues.
    pub pending: usize,
    /// In the copy and not here, for being over the limit.
    pub waiting: Vec<(ObjectId, u64)>,
    /// Cited, and whole neither here nor in this copy. Usually on the way from
    /// another computer.
    pub missing: Vec<(ObjectId, u64)>,
    /// The copy had more from this very device than this computer.
    pub(crate) behind: bool,
    /// Records that left the log because their device erased them.
    pub(crate) dropped: Vec<Vec<u8>>,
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
    pub(crate) objects: Objects,
}

/// A record says that its note has this object.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Citation {
    pub object: ObjectId,
    pub size: u64,
    /// The note, the same in all its versions.
    pub note: [u8; 10],
}

/// How a note was forgotten, which is final.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Forgotten {
    /// Seconds since 1970, from the record that forgot it.
    pub at: u64,
    /// From the earlier versions too.
    pub everywhere: bool,
}

/// What only the caller knows.
///
/// A complete pass over a copy is one [`Copier::run`]. To give the person the
/// news without waiting for big files, run it twice: first with `large:
/// false`, then take in what was received, then with `large: true`, which finds
/// the notes already equal. With a [`Depot`], send the folder between the two:
/// objects are erased from the copy only in the second.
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
    /// The objects that a record cites, whatever its kind and even if the rest
    /// of it is not understood: what nobody cites is erased. Called from this
    /// thread, and remembered in [`Seen`] while the file does not change, so it
    /// must depend only on the record.
    pub cites: &'a dyn Fn(&[u8]) -> Vec<Citation>,
    /// Whether and when a note was forgotten. Asked again on each pass. Never
    /// for a note that was only replaced or went back to an earlier version.
    pub forgotten: &'a dyn Fn(&[u8; 10]) -> Option<Forgotten>,
    /// Objects over this many bytes are not received, and stay in the copy
    /// until [`Copier::fetch`]. Nothing means no limit.
    pub limit: Option<u64>,
    /// Objects of more than one part (64 MiB) move too, and what was forgotten
    /// leaves the copy.
    pub large: bool,
    /// Asked between parts. Once true no other object is moved, and the notes
    /// still are. What was moved stays moved.
    pub stop: &'a dyn Fn() -> bool,
    /// Where the copy keeps its objects, if not in its folder.
    pub depot: Option<&'a dyn Depot>,
}

/// What a log file cites.
#[derive(Default)]
pub(crate) struct Scan {
    pub device: u64,
    pub number: u64,
    pub revision: u64,
    /// Everything in it could be read.
    pub healthy: bool,
    /// With the number of the record.
    pub cites: Vec<(u64, Citation)>,
}

/// A log file on both sides, as they are and as this pass will leave them.
#[derive(Clone)]
struct Plan {
    here: Arc<Scan>,
    there: Arc<Scan>,
    here_then: Arc<Scan>,
    there_then: Arc<Scan>,
}

/// What a whole pass needs to know about the objects.
struct Plans {
    all: Vec<Plan>,
    /// Nothing is missing nor damaged in the logs as they will be.
    complete_here: bool,
    complete_there: bool,
    /// Cited by this vault, as it will be, in notes that were not forgotten.
    want: Vec<(ObjectId, u64)>,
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

fn decide(mine: &Side, theirs: &Side) -> Choice {
    if theirs.bytes.is_empty() && mine.healthy { Choice::Give } else { choose(mine, theirs) }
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

    fn scan(&self, device: u64, number: u64, side: &Side, rules: &Rules) -> Scan {
        let records = side.segment.iter().flat_map(|s| &s.records);
        let cites = records.flat_map(|(seq, data)| (rules.cites)(data).into_iter().map(|c| (*seq, c))).collect();
        Scan { device, number, revision: side.revision, healthy: side.healthy, cites }
    }

    /// A log file that is not in `log/` any more.
    pub(crate) fn scan_bytes(&self, device: u64, number: u64, bytes: Vec<u8>, rules: &Rules) -> Scan {
        self.scan(device, number, &self.side(device, number, bytes), rules)
    }

    /// Every log file of both sides, by device and number.
    fn all_segments(&self, folder: &Path) -> Result<BTreeSet<(u64, u64)>> {
        let mut all = BTreeSet::new();
        for root in [&self.root, folder] {
            let found = files::segments(&root.join("log"), &mut Vec::new())?;
            all.extend(found.into_iter().map(|(device, number, _)| (device, number)));
        }
        Ok(all)
    }

    /// Reads what changed in the logs, to know what both sides need.
    fn plans(&self, folder: &Path, seen: &mut Seen, rules: &Rules) -> Result<Plans> {
        let mut all = Vec::new();
        let names = self.all_segments(folder)?;
        // Each device counts its files from 1, without gaps.
        let whole = names.iter().all(|(device, number)| *number <= 1 || names.contains(&(*device, number - 1)));
        for (device, number) in names {
            let name = format!("log/{device:016x}/{number:06}.jsonl");
            let (here, there) = (self.root.join(&name), folder.join(&name));
            let stamps = (stamp(&here), stamp(&there));
            if let Some((_, plan)) = seen.plans.get(&there).filter(|(s, _)| *s == stamps) {
                all.push(plan.clone());
                continue;
            }
            let (a, b) = (optional((rules.read)(&here))?, optional(std::fs::read(&there))?);
            let (equal, none) = (a == b, b.is_none());
            let a = self.side(device, number, a.unwrap_or_default());
            let scan = Arc::new(self.scan(device, number, &a, rules));
            let plan = if equal {
                Plan { here: scan.clone(), there: scan.clone(), here_then: scan.clone(), there_then: scan }
            } else {
                let b = self.side(device, number, b.unwrap_or_default());
                let other = Arc::new(self.scan(device, number, &b, rules));
                let (here_then, there_then) = match decide(&a, &b) {
                    Choice::Give => (scan.clone(), scan.clone()),
                    // Only received when the vault is opened again.
                    Choice::Take if device != self.device => (other.clone(), other.clone()),
                    _ => (scan.clone(), other.clone()),
                };
                let there = if none { Arc::default() } else { other };
                Plan { here: scan, there, here_then, there_then }
            };
            seen.plans.insert(there, (stamps, plan.clone()));
            all.push(plan);
        }
        let mut want = BTreeMap::new();
        for (_, c) in all.iter().flat_map(|p| &p.here_then.cites) {
            if (rules.forgotten)(&c.note).is_none() {
                want.insert(c.object, c.size);
            }
        }
        Ok(Plans {
            complete_here: whole && all.iter().all(|p| p.here_then.healthy),
            complete_there: whole && all.iter().all(|p| p.there_then.healthy),
            want: want.into_iter().collect(),
            all,
        })
    }

    /// The objects that this copy lacks and this vault has, with the size of
    /// their content. Only compares names and sizes.
    pub fn lacks(&self, folder: &Path, seen: &mut Seen, rules: &Rules) -> Result<Vec<(ObjectId, u64)>> {
        self.header(folder, true, &mut Report::default())?;
        let plans = self.plans(folder, seen, rules)?;
        let own = Folder::new(folder, &self.tag());
        let c = Carrier::new(&self.objects, rules.depot.unwrap_or(&own), rules)?;
        let whole = |side: &Holding, id: &ObjectId, size| side.get(id).is_some_and(|h| h.is_whole(size));
        Ok(plans.want.into_iter().filter(|(id, n)| whole(&c.here, id, *n) && !whole(&c.there, id, *n)).collect())
    }

    /// Reads every object, here and in the copy, and replaces what is damaged
    /// on one side with what is healthy on the other. Takes as long as
    /// reading everything: only for a person who asked.
    pub fn examine(&self, folder: &Path, seen: &mut Seen, rules: &Rules) -> Result<Report> {
        let mut r = Report::default();
        self.header(folder, true, &mut r)?;
        let want = self.plans(folder, seen, rules)?.want;
        let own = Folder::new(folder, &self.tag());
        let mut c = Carrier::new(&self.objects, rules.depot.unwrap_or(&own), rules)?;
        c.examine(&want, &mut r);
        c.carry(&want, seen, &mut r);
        c.sum_up(&want, &mut r);
        Ok(r)
    }

    /// Erases from this vault what other devices erased from their notes, which
    /// is about to leave this log.
    fn let_go(&self, plans: &Plans, c: &mut Carrier, r: &mut Report) {
        if !plans.complete_here {
            return;
        }
        let want: HashSet<ObjectId> = plans.want.iter().map(|w| w.0).collect();
        let changed = plans.all.iter().filter(|p| !Arc::ptr_eq(&p.here, &p.here_then));
        for (_, cite) in changed.flat_map(|p| &p.here.cites) {
            if !want.contains(&cite.object) && c.here.remove(&cite.object).is_some() {
                let gone = self.objects.remove(&cite.object);
                r.problems.extend(gone.err().map(|e| format!("could not erase a forgotten file yet: {e}")));
            }
        }
    }

    /// Erases from the copy the objects that nobody needs any more.
    fn free(
        &self,
        folder: &Path,
        plans: &Plans,
        c: &mut Carrier,
        seen: &mut Seen,
        rules: &Rules,
    ) -> Result<Vec<String>> {
        #[derive(Default)]
        struct Known {
            live: bool,
            kept: bool,
            forgotten: bool,
            recent: bool,
            everywhere: bool,
        }
        let want: HashSet<ObjectId> = plans.want.iter().map(|w| w.0).collect();
        let mut all: HashMap<ObjectId, Known> =
            c.there.keys().filter(|id| !want.contains(id)).map(|id| (*id, Known::default())).collect();
        if all.is_empty() {
            return Ok(Vec::new());
        }
        let past = self.past_needs(folder, seen, rules)?;
        let now: Vec<&Scan> = plans.all.iter().map(|p| &*p.there_then).collect();
        let complete = plans.complete_there && past.has_all(&now);
        for plan in &plans.all {
            // Those before this pass only tell what was forgotten.
            for (scan, current) in [(&plan.here, false), (&plan.there, false), (&plan.there_then, true)] {
                for (seq, cite) in &scan.cites {
                    let Some(k) = all.get_mut(&cite.object) else { continue };
                    k.learn(rules, cite, current);
                    k.kept |= current && past.needs(scan, *seq, (rules.forgotten)(&cite.note));
                }
            }
        }
        for scan in &past.aside {
            for (seq, cite) in &scan.cites {
                let Some(k) = all.get_mut(&cite.object) else { continue };
                k.learn(rules, cite, false);
                k.kept |= past.needs(scan, *seq, (rules.forgotten)(&cite.note));
            }
        }
        impl Known {
            fn learn(&mut self, rules: &Rules, cite: &Citation, current: bool) {
                match (rules.forgotten)(&cite.note) {
                    Some(f) => {
                        self.forgotten = true;
                        self.everywhere |= f.everywhere;
                        self.recent |= f.at.saturating_add(WAIT) > rules.now;
                    }
                    None => self.live |= current,
                }
            }
        }
        let gone = |id: &ObjectId, k: &Known| {
            !k.live
                && !k.kept
                && if id.device == self.device {
                    complete || k.everywhere
                } else {
                    // Without a trace, it may be on its way.
                    complete && k.forgotten && !k.recent
                }
        };
        let mut gone: Vec<ObjectId> = all.iter().filter(|(id, k)| gone(id, k)).map(|(id, _)| *id).collect();
        gone.sort();
        let mut r = Report::default();
        c.erase(&gone, &mut r);
        Ok(r.problems)
    }

    /// Makes `folder` and the vault equal. While `opening`, it only receives
    /// notes, and this device's own files may still change.
    pub fn run(&self, folder: &Path, opening: bool, seen: &mut Seen, rules: &Rules) -> Result<Report> {
        let mut r = Report::default();
        self.header(folder, opening, &mut r)?;
        let (mine, theirs) = (self.root.join("log"), folder.join("log"));
        let own = Folder::new(folder, &self.tag());
        // Objects never stop the notes, nor the opening of the vault.
        let mut cargo = None;
        if !opening {
            let plans = self.plans(folder, seen, rules)?;
            match Carrier::new(&self.objects, rules.depot.unwrap_or(&own), rules) {
                Ok(c) => cargo = Some((plans, c)),
                Err(e) => r.problems.push(format!("the files of the notes were not copied: {e}")),
            }
        }
        if let Some((plans, c)) = &mut cargo {
            self.let_go(plans, c, &mut r);
            let small: Vec<_> = plans.want.iter().copied().filter(|(_, size)| parts(*size) == 1).collect();
            c.carry(&small, seen, &mut r);
        }
        for (device, number) in self.all_segments(folder)? {
            let name = format!("{device:016x}/{number:06}.jsonl");
            let (here, there) = (mine.join(&name), theirs.join(&name));
            let stamps = (stamp(&here), stamp(&there));
            if stamps.0.is_some() && seen.equal.get(&there) == Some(&stamps) {
                continue;
            }
            let (a, b) = (optional((rules.read)(&here))?, optional(std::fs::read(&there))?);
            if a == b {
                seen.equal.insert(there, stamps);
                continue;
            }
            let a_missing = a.is_none();
            let (a, b) = (a.unwrap_or_default(), b.unwrap_or_default());
            let (a, b) = (self.side(device, number, a), self.side(device, number, b));
            match decide(&a, &b) {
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
                    if opening && let Some(s) = &b.segment {
                        let left: HashSet<u64> = s.records.iter().map(|r| r.0).collect();
                        let gone = a.segment.iter().flat_map(|s| &s.records).filter(|(seq, _)| !left.contains(seq));
                        r.dropped.extend(gone.map(|(_, data)| data.clone()));
                    }
                    let had: HashSet<u64> = a.segment.iter().flat_map(|s| s.records.iter().map(|r| r.0)).collect();
                    let new = b.segment.into_iter().flat_map(|s| s.records).filter(|(seq, _)| !had.contains(seq));
                    r.received.extend(new.map(|(seq, data)| Record { device, seq, data }));
                }
                Choice::Give if opening => {}
                Choice::Give => {
                    if b.healthy && b.revision < a.revision {
                        self.set_aside(folder, device, number, &b.bytes, rules)?;
                    }
                    if let Some((plans, c)) = &mut cargo {
                        // Written while this pass was going on.
                        let now = self.scan(device, number, &a, rules).cites;
                        let late = now.iter().map(|(_, c)| c).filter(|c| (rules.forgotten)(&c.note).is_none());
                        let late: BTreeMap<_, _> = late.map(|c| (c.object, c.size)).collect();
                        let known: HashSet<ObjectId> = plans.want.iter().map(|w| w.0).collect();
                        let late: Vec<_> = late.into_iter().filter(|(id, _)| !known.contains(id)).collect();
                        c.look_again(&late);
                        let small: Vec<_> = late.iter().copied().filter(|(_, size)| parts(*size) == 1).collect();
                        c.carry(&small, seen, &mut r);
                        plans.want.extend(late);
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
        if let Some((plans, c)) = &mut cargo {
            if rules.large {
                let large: Vec<_> = plans.want.iter().copied().filter(|(_, size)| parts(*size) > 1).collect();
                c.carry(&large, seen, &mut r);
                if !(rules.stop)() {
                    let freed = self.free(folder, plans, c, seen, rules);
                    r.problems
                        .extend(freed.unwrap_or_else(|e| vec![format!("could not erase forgotten files yet: {e}")]));
                }
            }
            c.sum_up(&plans.want, &mut r);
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
    /// How many files of notes came too.
    pub objects: usize,
    /// Those that did not, for being over the limit.
    pub waiting: Vec<(ObjectId, u64)>,
    /// What went wrong with them. The notes are all here.
    pub problems: Vec<String>,
}

/// Brings a vault back from a copy, as it is there or as it was on a day that
/// has a version, with every object. If it is interrupted, the next time
/// continues.
pub fn restore(folder: &Path, root: &Path, day: Option<&str>) -> Result<Restored> {
    restore_with(folder, root, day, None, None)
}

/// The same, without the objects over `limit` bytes, and from a `depot` if the
/// copy does not keep them in its folder.
///
/// There is no password here, so nobody knows which objects a day had: all
/// that are in the copy come, and the ones that are not cited leave later.
pub fn restore_with(
    folder: &Path,
    root: &Path,
    day: Option<&str>,
    limit: Option<u64>,
    depot: Option<&dyn Depot>,
) -> Result<Restored> {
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
    let own = Folder::new(&folder, "restore");
    let carry::Brought { objects, waiting, problems } = carry::bring_all(depot.unwrap_or(&own), root, limit);
    // Last, so that an interrupted restore is not taken for a whole vault.
    files::replace(&root.join(HEADER), &header)?;
    Ok(Restored { folder, code: signer.map(|s| owner::code(&s)), at, objects, waiting, problems })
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
