//! Earlier states of the vault, kept in each copy.
//!
//! The logs only grow, so an earlier state is just how far each file went: a
//! small signed list. Only files rewritten to erase something take more space,
//! because the one before is kept while a version needs it.

use crate::copies::{Copier, Forgotten, Rules, Scan, Seen, optional, stamp};
use crate::owner::{read_signed, sign};
use crate::{Error, FORMAT, Header, Record, Result, files, header_line, segment};
use paios_core::json::{Json, object};
use paios_core::time;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

const FOLDER: &str = "versions";
const OLD: &str = "files";
const PURPOSE: &str = "version";
/// A list made on another computer may still be on its way.
const GRACE: Duration = Duration::from_secs(2 * 86400);

/// How many versions to keep.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Retention {
    pub days: usize,
    pub weeks: usize,
    pub months: usize,
}

impl Retention {
    pub const NONE: Self = Retention { days: 0, weeks: 0, months: 0 };
    pub const DEFAULT: Self = Retention { days: 7, weeks: 4, months: 12 };

    /// The newest of each of the last days, weeks and months that have one.
    fn keeps(&self, days: &[u64]) -> HashSet<u64> {
        let mut days = days.to_vec();
        days.sort_unstable_by(|a, b| b.cmp(a));
        let mut kept = HashSet::new();
        let month = |d: u64| time::date(d * 86400)[..7].bytes().fold(0, |n, b| n << 8 | u64::from(b));
        // January 1, 1970 was a Thursday, and weeks begin on Monday.
        let groups: [(usize, &dyn Fn(u64) -> u64); 3] =
            [(self.days, &|d| d), (self.weeks, &|d| (d + 3) / 7), (self.months, &month)];
        for (many, group) in groups {
            let (mut last, mut n) = (None, 0);
            for d in &days {
                if n < many && last != Some(group(*d)) {
                    (last, n) = (Some(group(*d)), n + 1);
                    kept.insert(*d);
                }
            }
        }
        kept
    }
}

/// How far one file went.
struct Entry {
    device: u64,
    number: u64,
    revision: u64,
    last: u64,
}

impl Entry {
    fn old(&self) -> String {
        old_name(self.device, self.number, self.revision)
    }
}

fn old_name(device: u64, number: u64, revision: u64) -> String {
    format!("{device:016x}-{number:06}-{revision}.jsonl")
}

fn body(id: &str, day: u64, entries: &[Entry]) -> Json {
    let files = entries
        .iter()
        .map(|e| {
            Json::Arr(vec![format!("{:016x}", e.device).into(), e.number.into(), e.revision.into(), e.last.into()])
        })
        .collect();
    object([
        ("paios", FORMAT.into()),
        ("vault", id.into()),
        ("day", time::date(day * 86400).into()),
        ("files", Json::Arr(files)),
    ])
}

fn parse(text: &str, id: &str, day: u64, owner: &[u8]) -> Option<Vec<Entry>> {
    let (j, by) = read_signed(text, PURPOSE)?;
    let entry = |e: &Json| match e.arr()? {
        [d, number, revision, last] => Some(Entry {
            device: u64::from_str_radix(d.str()?, 16).ok()?,
            number: number.int()?,
            revision: revision.int()?,
            last: last.int()?,
        }),
        _ => None,
    };
    let entries = j.get("files")?.arr()?.iter().map(entry).collect::<Option<Vec<_>>>()?;
    (by == owner && j.to_string() == body(id, day, &entries).to_string()).then_some(entries)
}

/// The versions in a copy, by day since 1970. Needs no password.
fn list(folder: &Path, id: &str, owner: &[u8]) -> Result<BTreeMap<u64, Vec<Entry>>> {
    let mut all = BTreeMap::new();
    let dir = folder.join(FOLDER);
    if !dir.exists() {
        return Ok(all);
    }
    for file in std::fs::read_dir(dir)? {
        let path = file?.path();
        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let Some(day) = name.strip_suffix(".json").filter(|n| n.len() == 10).and_then(time::parse) else { continue };
        let day = day / 86400;
        all.extend(parse(&std::fs::read_to_string(&path)?, id, day, owner).map(|entries| (day, entries)));
    }
    Ok(all)
}

/// The revision and the last number of a file, without decrypting it.
fn outline(bytes: &[u8]) -> Option<(u64, u64)> {
    let mut lines = bytes.split_inclusive(|b| *b == b'\n').filter(|l| l.ends_with(b"\n"));
    let read = |l: &[u8]| Json::parse(std::str::from_utf8(l).ok()?.trim_end()).ok();
    let first = read(lines.next()?)?;
    let last = lines.next_back().and_then(read).and_then(|j| j.get("n")?.int()).unwrap_or(0);
    Some((first.get("rev").map_or(Some(0), Json::int)?, last))
}

/// What a file had up to the record `last`.
fn cut(bytes: &[u8], last: u64) -> Vec<u8> {
    let n = |l: &[u8]| Json::parse(std::str::from_utf8(l).ok()?.trim_end()).ok()?.get("n")?.int();
    let mut lines = bytes.split_inclusive(|b| *b == b'\n');
    let mut out = lines.next().unwrap_or_default().to_vec();
    // What cannot be read stays, to be reported by whoever opens it.
    lines.take_while(|l| n(l).is_none_or(|n| n <= last)).for_each(|l| out.extend(l));
    out
}

/// The file as it was in that version, wherever it is now.
fn find(folder: &Path, e: &Entry) -> Result<Option<Vec<u8>>> {
    let now = folder.join("log").join(format!("{:016x}/{:06}.jsonl", e.device, e.number));
    let old = folder.join(FOLDER).join(OLD).join(e.old());
    // One set aside may have lost its last records on purpose.
    for (path, least) in [(now, e.last), (old, 0)] {
        if let Some(bytes) = optional(std::fs::read(path))?
            && outline(&bytes).is_some_and(|(revision, last)| revision == e.revision && last >= least)
        {
            return Ok(Some(cut(&bytes, e.last)));
        }
    }
    Ok(None)
}

/// The days that have a version in this copy, as `2027-01-31`, oldest first.
pub fn versions(folder: &Path) -> Result<Vec<String>> {
    let header = Header::read(folder).map_err(|_| Error::Away)?;
    let Some(owner) = header.signer else { return Ok(Vec::new()) };
    Ok(list(folder, &header.id, &owner)?.into_keys().map(|d| time::date(d * 86400)).collect())
}

/// The files of the vault as they were on that day, to restore them.
pub(crate) fn files_on(folder: &Path, day: &str) -> Result<Vec<(u64, u64, Vec<u8>)>> {
    let header = Header::read(folder)?;
    let missing = || Error::Damaged(format!("there is no version of {day} in {}", folder.display()));
    let (owner, day) = (header.signer.ok_or_else(missing)?, time::parse(day).ok_or_else(missing)? / 86400);
    let entries = list(folder, &header.id, &owner)?.remove(&day).ok_or_else(missing)?;
    let read = |e: Entry| match find(folder, &e)? {
        Some(bytes) => Ok((e.device, e.number, bytes)),
        None => Err(Error::Damaged(format!("a file of that version is missing: {}", e.old()))),
    };
    entries.into_iter().map(read).collect()
}

/// What the versions of a copy need from the log files.
pub(crate) struct Past {
    /// For each file and revision, the days that have it and how far it went.
    days: HashMap<(u64, u64, u64), Vec<(u64, u64)>>,
    /// The files set aside.
    pub aside: Vec<Arc<Scan>>,
}

impl Past {
    /// Whether all that the versions need can be read, here or in these.
    pub fn has_all(&self, now: &[&Scan]) -> bool {
        let all = now.iter().copied().chain(self.aside.iter().map(|s| &**s));
        let good: HashSet<_> = all.filter(|s| s.healthy).map(|s| (s.device, s.number, s.revision)).collect();
        self.aside.iter().all(|s| s.healthy) && self.days.keys().all(|k| good.contains(k))
    }

    /// Whether going back to some day needs what this record cites. Once a
    /// version has the forgetting too, it no longer does.
    pub fn needs(&self, scan: &Scan, seq: u64, forgotten: Option<Forgotten>) -> bool {
        // With one day to spare, for clocks that disagree.
        let before = |day: u64| forgotten.is_none_or(|f| !f.everywhere && day <= f.at / 86400 + 1);
        match self.days.get(&(scan.device, scan.number, scan.revision)) {
            Some(days) => days.iter().any(|(day, last)| *last >= seq && before(*day)),
            // Set aside, and the list that needs it may be on its way.
            None => self.aside.iter().any(|s| std::ptr::eq(&**s, scan)) && before(0),
        }
    }
}

/// The device, number and revision in the name of a file set aside.
fn parse_old(name: &str) -> Option<(u64, u64, u64)> {
    let parts: Vec<&str> = name.strip_suffix(".jsonl")?.split('-').collect();
    let [device, number, revision] = parts[..] else { return None };
    Some((u64::from_str_radix(device, 16).ok()?, number.parse().ok()?, revision.parse().ok()?))
}

impl Copier {
    /// Reads what the versions of this copy cite.
    pub(crate) fn past_needs(&self, folder: &Path, seen: &mut Seen, rules: &Rules) -> Result<Past> {
        let mut past = Past { days: HashMap::new(), aside: Vec::new() };
        for (day, entries) in list(folder, &self.id, self.owner.public())? {
            for e in entries {
                past.days.entry((e.device, e.number, e.revision)).or_default().push((day, e.last));
            }
        }
        let dir = folder.join(FOLDER).join(OLD);
        if !dir.exists() {
            return Ok(past);
        }
        for file in std::fs::read_dir(dir)? {
            let path = file?.path();
            let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
            let Some((device, number, _)) = parse_old(&name) else { continue };
            let now = stamp(&path);
            if let Some((_, scan)) = seen.aside.get(&path).filter(|(s, _)| *s == now) {
                past.aside.push(scan.clone());
                continue;
            }
            let scan = Arc::new(self.scan_bytes(device, number, std::fs::read(&path)?, rules));
            seen.aside.insert(path, (now, scan.clone()));
            past.aside.push(scan);
        }
        Ok(past)
    }

    /// The records as they were on that day, and what could not be read.
    pub fn past(&self, folder: &Path, day: &str) -> Result<(Vec<Record>, Vec<String>)> {
        if Header::read(folder).map_err(|_| Error::Away)?.signer.as_deref() != Some(self.owner.public()) {
            return Err(Error::NotYours(folder.display().to_string()));
        }
        let (mut records, mut problems) = (Vec::new(), Vec::new());
        for (device, number, bytes) in files_on(folder, day)? {
            let line = |revision| header_line(&self.id, device, number, revision);
            match segment::parse(&bytes, &self.key, &line) {
                Ok(s) => {
                    problems.extend(s.problems.iter().map(|p| format!("{device:016x}/{number:06}: {p}")));
                    records.extend(s.records.into_iter().map(|(seq, data)| Record { device, seq, data }));
                }
                Err(e) => problems.push(format!("{device:016x}/{number:06}: {e}")),
            }
        }
        Ok((records, problems))
    }

    /// Before a file of the copy is replaced by a rewritten one, sets it
    /// aside if a version needs it. Without what was erased from everywhere.
    pub(crate) fn set_aside(&self, folder: &Path, device: u64, number: u64, old: &[u8], rules: &Rules) -> Result<()> {
        let Some((revision, _)) = outline(old) else { return Ok(()) };
        let name = old_name(device, number, revision);
        let needed = list(folder, &self.id, self.owner.public())?.into_values().flatten().any(|e| e.old() == name);
        let path = folder.join(FOLDER).join(OLD).join(&name);
        if rules.retention == Retention::NONE || !needed || path.exists() {
            return Ok(());
        }
        files::private_dir(&folder.join(FOLDER).join(OLD))?;
        let clean = self.without_erased(device, number, old, rules)?;
        Ok(files::replace(&path, clean.as_deref().unwrap_or(old))?)
    }

    /// The same file without what was erased from everywhere, if it had any.
    fn without_erased(&self, device: u64, number: u64, bytes: &[u8], rules: &Rules) -> Result<Option<Vec<u8>>> {
        let line = |revision| header_line(&self.id, device, number, revision);
        let Ok(s) = segment::parse(bytes, &self.key, &line) else { return Ok(None) };
        let all = s.records.len();
        let left: Vec<_> = s.records.into_iter().filter(|(_, d)| !(rules.erased)(d)).collect();
        if left.len() == all {
            return Ok(None);
        }
        Ok(Some(segment::build(&self.key, &line(s.revision), &left, self.random)?))
    }

    /// Makes today's version, if there is none, and lets go of the ones past
    /// their time.
    pub(crate) fn keep_versions(&self, folder: &Path, seen: &mut Seen, rules: &Rules) -> Result<()> {
        let (dir, today) = (folder.join(FOLDER), rules.now / 86400);
        let mut all = list(folder, &self.id, self.owner.public())?;
        let new = rules.retention != Retention::NONE && !all.contains_key(&today);
        if new {
            let mut entries = Vec::new();
            for (device, number, path) in files::segments(&folder.join("log"), &mut Vec::new())? {
                let outline = outline(&std::fs::read(path)?);
                entries.extend(outline.map(|(revision, last)| Entry { device, number, revision, last }));
            }
            if !entries.is_empty() {
                files::private_dir(&dir)?;
                let text = sign(&body(&self.id, today, &entries), &self.owner, PURPOSE, self.random)?;
                files::replace(&day_file(&dir, today), text.as_bytes())?;
                all.insert(today, entries);
            }
        }
        let kept = rules.retention.keeps(&all.keys().copied().collect::<Vec<_>>());
        let gone: Vec<u64> = all.keys().copied().filter(|d| !kept.contains(d)).collect();
        for day in &gone {
            std::fs::remove_file(day_file(&dir, *day))?;
            all.remove(day);
        }
        if !dir.join(OLD).exists() {
            return Ok(());
        }
        let needed: HashSet<String> = all.values().flatten().map(Entry::old).collect();
        for file in std::fs::read_dir(dir.join(OLD))? {
            let path = file?.path();
            let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
            let Some((device, number, _)) = parse_old(&name) else { continue };
            if !needed.contains(&name) {
                let age = path.metadata()?.modified()?;
                if SystemTime::now().duration_since(age).is_ok_and(|a| a > GRACE) || rules.retention == Retention::NONE
                {
                    std::fs::remove_file(&path)?;
                }
                continue;
            }
            let mark = (stamp(&path), Some((rules.erasures, SystemTime::UNIX_EPOCH)));
            if rules.erasures == 0 || seen.equal.get(&path) == Some(&mark) {
                continue;
            }
            if let Some(clean) = self.without_erased(device, number, &std::fs::read(&path)?, rules)? {
                files::replace(&path, &clean)?;
            }
            seen.equal.insert(path.clone(), (stamp(&path), mark.1));
        }
        Ok(())
    }
}

fn day_file(dir: &Path, day: u64) -> PathBuf {
    dir.join(format!("{}.json", time::date(day * 86400)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_days_weeks_and_months() {
        let today = time::parse("2027-06-30").unwrap() / 86400;
        let every: Vec<u64> = (0..800).map(|i| today - i).collect();
        let mut kept: Vec<String> =
            Retention::DEFAULT.keeps(&every).into_iter().map(|d| time::date(d * 86400)).collect();
        kept.sort();
        // 7 days, of which two end a week or a month.
        assert_eq!(kept.len(), 7 + 3 + 11 - 1, "{kept:?}");
        assert_eq!((kept[0].as_str(), kept.last().unwrap().as_str()), ("2026-07-31", "2027-06-30"));
        // Days without a version do not count.
        assert_eq!(Retention { days: 3, weeks: 0, months: 0 }.keeps(&[5, 90, 400, 2]), HashSet::from([400, 90, 5]));
        assert!(Retention::NONE.keeps(&every).is_empty());
        // Kept today, it must still be there when its turn to be weekly comes.
        let mut left: Vec<u64> = Vec::new();
        for d in (0..800).rev().map(|i| today - i) {
            left.push(d);
            let k = Retention::DEFAULT.keeps(&left);
            left.retain(|d| k.contains(d));
        }
        assert_eq!(HashSet::from_iter(left), Retention::DEFAULT.keeps(&every));
    }
}
