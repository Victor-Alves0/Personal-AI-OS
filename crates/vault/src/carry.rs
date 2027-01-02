//! Takes objects to the copies and brings them back, part by part.
//!
//! A part goes under its final name only when it is whole and was read back,
//! so an interrupted transfer continues from the part where it stopped, and
//! what has every name with the right size is complete. Nothing that came from
//! a copy takes its place in the vault before it decrypts.

use crate::copies::{Copier, Report, Rules, Seen};
use crate::objects::{self, Holding, ObjectId, Objects, PART, holding, part_len, parts};
use crate::{Error, HEADER, Result, files};
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{self, ErrorKind, Read};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Files in one call to a [`Depot`].
const MANY: usize = 500;
/// Left free for the notes when a disk fills up.
const ROOM: u64 = 32 * 1024 * 1024;
/// A full disk is not filled again and again.
const FULL: Duration = Duration::from_secs(3600);
/// Something half written by a computer that is gone.
const LEFT: Duration = Duration::from_secs(2 * 86400);
/// This many things in a row that go wrong are one problem with the place.
const TRIES: usize = 3;

/// Where a copy keeps its objects, when they are not in the copy's folder:
/// the folder may be a mirror that only has the notes, and the objects go
/// straight from the vault to the place outside.
///
/// Names are like `<device>/<object>/000000`, always with `/`, and belong
/// under `files/` in the copy. A file must appear there whole or not at all.
pub trait Depot {
    /// Every file, with its size. Names that are not of objects are ignored.
    fn list(&self) -> io::Result<Vec<(String, u64)>>;
    /// Brings them to `to/<name>`, creating the folders. Those that are not
    /// there are left out, without an error.
    fn get(&self, names: &[String], to: &Path) -> io::Result<()>;
    /// Sends `from/<name>`, in the place of what is there with that name, even
    /// if it has the same size and date: that one may be damaged.
    fn put(&self, from: &Path, names: &[String]) -> io::Result<()>;
    /// Erases them. It is fine if some are not there.
    fn remove(&self, names: &[String]) -> io::Result<()>;
    /// About how many bytes to move in each call. Between calls the work can
    /// stop, and what was moved stays.
    fn batch(&self) -> u64 {
        4 * PART
    }
    /// The same files in a folder of this computer, if that is where they are.
    fn local(&self) -> Option<&Path> {
        None
    }
    /// This one cannot be decrypted. If it is set aside, whoever has a healthy
    /// one sees that it is missing, and sends it.
    fn distrust(&self, _name: &str) -> io::Result<()> {
        Ok(())
    }
}

/// A copy in a folder that can be reached as any other.
pub(crate) struct Folder {
    root: PathBuf,
    /// Tells apart what two computers write at the same time.
    tag: String,
}

impl Folder {
    pub fn new(folder: &Path, tag: &str) -> Folder {
        Folder { root: folder.join(objects::FOLDER), tag: format!("-{tag}.new") }
    }

    fn copy(&self, from: &Path, to: &Path) -> io::Result<()> {
        let mut new = to.as_os_str().to_os_string();
        new.push(&self.tag);
        let new = PathBuf::from(new);
        files::remove(&new)?;
        let done = copy_to(from, &new).and_then(|()| files::rename(&new, to));
        if done.is_err() {
            let _ = files::remove(&new);
        }
        done
    }
}

/// Fills `out` as far as the file goes.
fn chunk(file: &mut File, out: &mut Vec<u8>) -> io::Result<()> {
    out.clear();
    file.by_ref().take(1024 * 1024).read_to_end(out).map(|_| ())
}

/// Only what can be read back counts as copied.
fn copy_to(from: &Path, to: &Path) -> io::Result<()> {
    let (mut source, mut dest) = (File::open(from)?, files::private_file(to)?);
    let (mut a, mut b) = (Vec::new(), Vec::new());
    loop {
        chunk(&mut source, &mut a)?;
        if a.is_empty() {
            break;
        }
        files::write(&mut dest, to, &a)?;
    }
    files::sync(&dest)?;
    drop(dest);
    let (mut source, mut dest) = (File::open(from)?, File::open(to)?);
    loop {
        chunk(&mut source, &mut a)?;
        chunk(&mut dest, &mut b)?;
        if a != b {
            return Err(io::Error::new(ErrorKind::InvalidData, "a file came back different from what was written"));
        }
        if a.is_empty() {
            return Ok(());
        }
    }
}

/// The new names in these folders, and the folders, survive a power cut.
fn sync_folders(root: &Path, names: &[String]) -> io::Result<()> {
    let mut all = HashSet::new();
    for name in names {
        all.extend(root.join(name).ancestors().skip(1).take(3).map(Path::to_path_buf));
    }
    all.extend(root.parent().map(Path::to_path_buf));
    all.iter().filter(|d| d.exists()).try_for_each(|d| files::sync_dir(d))
}

impl Depot for Folder {
    fn list(&self) -> io::Result<Vec<(String, u64)>> {
        let (all, others) = objects::list(&self.root)?;
        for path in others {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            if !name.contains('.') {
                // Erasing was interrupted. Goes only if it is still empty.
                let _ = std::fs::remove_dir(&path);
            } else if name.ends_with(&self.tag) || name.ends_with(".new") && files::is_older(&path, LEFT) {
                let _ = files::remove(&path);
            }
        }
        Ok(all)
    }

    fn get(&self, names: &[String], to: &Path) -> io::Result<()> {
        for name in names {
            let (from, to) = (self.root.join(name), to.join(name));
            // A link could lead to something that never ends.
            if std::fs::symlink_metadata(&from).is_ok_and(|m| m.is_file()) {
                files::private_dir(to.parent().expect("a part has a folder"))?;
                self.copy(&from, &to)?;
            }
        }
        Ok(())
    }

    fn put(&self, from: &Path, names: &[String]) -> io::Result<()> {
        for name in names {
            let to = self.root.join(name);
            let send = || {
                files::private_dir(to.parent().expect("a part has a folder"))?;
                self.copy(&from.join(name), &to)
            };
            // Another computer may take the folder away while it is empty.
            send().or_else(|e| if e.kind() == ErrorKind::NotFound { send() } else { Err(e) })?;
            files::remove(&to.with_extension("damaged"))?;
        }
        sync_folders(&self.root, names)
    }

    fn remove(&self, names: &[String]) -> io::Result<()> {
        let mut folders = HashSet::new();
        for name in names {
            let path = self.root.join(name);
            files::remove(&path)?;
            folders.extend(path.parent().map(Path::to_path_buf));
        }
        let left = objects::list_of(&folders)?;
        for folder in folders.iter().filter(|f| !left.contains(*f)) {
            files::remove_dir(folder)?;
        }
        Ok(())
    }

    fn batch(&self) -> u64 {
        PART
    }

    fn local(&self) -> Option<&Path> {
        Some(&self.root)
    }

    fn distrust(&self, name: &str) -> io::Result<()> {
        let path = self.root.join(name);
        files::rename(&path, &path.with_extension("damaged"))
    }
}

/// One part to move.
#[derive(Clone, Copy)]
struct Job {
    id: ObjectId,
    size: u64,
    part: u64,
}

impl Job {
    fn name(&self) -> String {
        self.id.part(self.part)
    }

    fn len(&self) -> u64 {
        part_len(self.size, self.part).unwrap_or(0)
    }
}

/// In groups that go in one call.
fn groups(jobs: Vec<Job>, bytes: u64) -> Vec<Vec<Job>> {
    let (mut all, mut sum) = (Vec::<Vec<Job>>::new(), 0);
    for job in jobs {
        match all.last_mut().filter(|g| g.len() < MANY && sum + job.len() <= bytes) {
            Some(group) => group.push(job),
            None => {
                all.push(vec![job]);
                sum = 0;
            }
        }
        sum += job.len();
    }
    all
}

#[derive(PartialEq)]
enum Came {
    Good,
    Damaged,
    Absent,
}

/// A folder that goes away with whoever uses it.
struct Landing(PathBuf);

impl Drop for Landing {
    fn drop(&mut self) {
        let _ = files::remove_dir(&self.0);
    }
}

/// Brings parts to the vault: first beside, then to their places. Without
/// `objects` there is no key yet, and they are not checked.
fn bring(
    objects: Option<&Objects>,
    root: &Path,
    landing: PathBuf,
    depot: &dyn Depot,
    jobs: &[Job],
) -> (Vec<(Job, Came)>, Option<io::Error>) {
    let mut done = Vec::new();
    let mut work = || -> io::Result<()> {
        files::remove_dir(&landing)?;
        files::private_dir(&landing)?;
        let landing = Landing(landing.clone());
        let got = depot.get(&jobs.iter().map(Job::name).collect::<Vec<_>>(), &landing.0);
        let mut placed = Vec::new();
        for job in jobs {
            let (path, to) = (landing.0.join(job.name()), root.join(job.name()));
            if !std::fs::symlink_metadata(&path).is_ok_and(|m| m.is_file()) {
                done.push((*job, Came::Absent));
                continue;
            }
            let good = match objects {
                Some(o) => o.is_healthy(&path, &job.id, job.size, job.part)?,
                None => path.metadata()?.len() == job.len(),
            };
            if !good {
                done.push((*job, Came::Damaged));
                continue;
            }
            // Windows only syncs what is open for writing.
            files::sync(&File::options().write(true).open(&path)?)?;
            files::private_dir(to.parent().expect("a part has a folder"))?;
            files::rename(&path, &to)?;
            placed.push(job.name());
            done.push((*job, Came::Good));
        }
        sync_folders(root, &placed)?;
        got
    };
    let error = work().err();
    (done, error)
}

fn is_full(e: &io::Error) -> bool {
    matches!(e.kind(), ErrorKind::StorageFull | ErrorKind::QuotaExceeded)
}

/// What one pass over a copy does with the objects.
pub(crate) struct Carrier<'a> {
    objects: &'a Objects,
    depot: &'a dyn Depot,
    stop: &'a dyn Fn() -> bool,
    limit: Option<u64>,
    pub here: Holding,
    pub there: Holding,
}

impl<'a> Carrier<'a> {
    pub fn new(objects: &'a Objects, depot: &'a dyn Depot, rules: &'a Rules) -> io::Result<Self> {
        let (here, there) = (objects.holding()?, holding(depot.list()?));
        Ok(Carrier { objects, depot, stop: rules.stop, limit: rules.limit, here, there })
    }

    /// Finds in the vault the ones that were made since it was listed.
    pub fn look_again(&mut self, some: &[(ObjectId, u64)]) {
        for (id, size) in some.iter().filter(|(id, size)| self.objects.has(id, *size)) {
            let held = self.here.entry(*id).or_default();
            (0..parts(*size)).for_each(|p| held.set(p, part_len(*size, p)));
        }
    }

    /// Takes what it lacks to each side. Problems are reported, and never stop
    /// the notes.
    pub fn carry(&mut self, want: &[(ObjectId, u64)], seen: &mut Seen, r: &mut Report) {
        let mut want = want.to_vec();
        // If the room ends, the most files fit.
        want.sort_by_key(|(id, size)| (*size, *id));
        let damaged = self.objects.damaged();
        for (id, size) in want.iter().filter(|(id, _)| damaged.contains(id)) {
            if let Err(e) = self.examine_here(id, *size) {
                r.problems.push(format!("{id}: {e}"));
            }
        }
        let (here, there) = (&self.here, &self.there);
        let has = |side: &Holding, id: &ObjectId, size, part| side.get(id).is_some_and(|h| h.has(size, part));
        let jobs = |to: &Holding, from: &Holding, allowed: &dyn Fn(&ObjectId, u64) -> bool| -> Vec<Job> {
            let want = want.iter().filter(|(id, size)| allowed(id, *size));
            want.flat_map(|&(id, size)| {
                let lacks = (0..parts(size)).filter(move |p| !has(to, &id, size, *p) && has(from, &id, size, *p));
                lacks.map(move |part| Job { id, size, part })
            })
            .collect()
        };
        // One that is here in part was asked for, or is damaged.
        let allowed = |id: &ObjectId, size| self.limit.is_none_or(|l| size <= l) || here.contains_key(id);
        let receive = jobs(here, there, &allowed);
        self.receive(receive, seen, r);
        let send = jobs(&self.there, &self.here, &|_, _| true);
        self.send(send, seen, r);
    }

    /// Counts what is left to do, once everything was tried.
    pub fn sum_up(&self, want: &[(ObjectId, u64)], r: &mut Report) {
        let mut lost = Vec::new();
        for &(id, size) in want {
            let whole = |side: &Holding| side.get(&id).is_some_and(|h| h.is_whole(size));
            match (whole(&self.here), whole(&self.there)) {
                (true, true) => {}
                (false, true) if !self.here.contains_key(&id) && self.limit.is_some_and(|l| size > l) => {
                    r.waiting.push((id, size));
                }
                (false, false) => {
                    if id.device == self.objects.device() {
                        lost.push(id);
                    }
                    r.missing.push((id, size));
                }
                _ => r.pending += 1,
            }
        }
        if let Some(id) = lost.first() {
            r.problems.push(format!(
                "{} files of notes written on this computer are missing or damaged, here and in this copy, like {id}",
                lost.len()
            ));
        }
    }

    fn receive(&mut self, jobs: Vec<Job>, seen: &mut Seen, r: &mut Report) {
        if jobs.is_empty() || (self.stop)() {
            return;
        }
        if seen.is_full(false) {
            return r.problems.push("there is no room on this computer for the files of the notes".into());
        }
        let (mut done, mut failed) = (Vec::new(), 0);
        for group in groups(jobs, self.depot.batch()) {
            if (self.stop)() {
                break;
            }
            let mut claims = HashMap::new();
            for job in &group {
                claims.entry(job.id).or_insert_with(|| self.objects.claim(&job.id, false));
            }
            // Somebody asked for the others, and they are coming already.
            let group: Vec<Job> = group.into_iter().filter(|j| claims[&j.id].is_some()).collect();
            let o = self.objects;
            let (came, error) = bring(Some(o), o.root(), o.landing(), self.depot, &group);
            for (job, how) in came {
                match how {
                    Came::Good => {
                        self.here.entry(job.id).or_default().set(job.part, Some(job.len()));
                        if self.here[&job.id].is_whole(job.size) {
                            self.objects.repaired(&job.id);
                            r.objects_received += 1;
                        }
                        done.push(job);
                    }
                    Came::Damaged => self.distrust(&job, r),
                    Came::Absent => self.there.entry(job.id).or_default().set(job.part, None),
                }
            }
            let Some(e) = error else {
                failed = 0;
                continue;
            };
            if is_full(&e) {
                seen.filled(false);
                r.problems.push("there is no room on this computer for the files of the notes".into());
                let give_back = give_back(&mut done, &self.here);
                for job in give_back {
                    let _ = files::remove(&self.objects.root().join(job.name()));
                    self.here.entry(job.id).or_default().set(job.part, None);
                }
                break;
            }
            failed += 1;
            r.problems.push(format!("could not bring a file: {e}"));
            if failed == TRIES || self.depot.local().is_none() {
                break;
            }
        }
    }

    /// It came damaged. Sure only after reading it again where it is.
    fn distrust(&mut self, job: &Job, r: &mut Report) {
        let name = job.name();
        let again = self.depot.local().map(|dir| dir.join(&name));
        if again.is_some_and(|p| self.objects.is_healthy(&p, &job.id, job.size, job.part).unwrap_or(true)) {
            return;
        }
        r.problems.push(format!("a file in this copy is damaged, and waits for a computer that has it: {name}"));
        self.there.entry(job.id).or_default().set(job.part, None);
        let _ = self.depot.distrust(&name);
    }

    fn send(&mut self, jobs: Vec<Job>, seen: &mut Seen, r: &mut Report) {
        if jobs.is_empty() || (self.stop)() {
            return;
        }
        if seen.is_full(true) {
            return r.problems.push("there is no room in it for the files of the notes".into());
        }
        let (mut done, mut failed) = (Vec::new(), 0);
        for group in groups(jobs, self.depot.batch()) {
            if (self.stop)() {
                break;
            }
            let mut good = Vec::new();
            for job in group {
                match self.objects.is_healthy_here(&job.id, job.size, job.part) {
                    Ok(true) => good.push(job),
                    // Forgotten just now.
                    Err(e) if e.kind() == ErrorKind::NotFound => {}
                    Ok(false) if !self.objects.root().join(job.name()).exists() => {}
                    _ => {
                        self.objects.suspect(&job.id);
                        self.here.entry(job.id).or_default().set(job.part, None);
                        r.problems
                            .push(format!("a file here is damaged, and waits for a copy that has it: {}", job.name()));
                    }
                }
            }
            if good.is_empty() {
                continue;
            }
            let sent = self.depot.put(self.objects.root(), &good.iter().map(Job::name).collect::<Vec<_>>());
            if let Err(e) = sent {
                // Some may have arrived. Counted as sent only to take them back.
                done.extend(&good);
                if is_full(&e) {
                    seen.filled(true);
                    r.problems.push("there is no room in it for the files of the notes".into());
                    let back = give_back(&mut done, &self.there);
                    let _ = self.depot.remove(&back.iter().map(Job::name).collect::<Vec<_>>());
                    for job in back {
                        self.there.entry(job.id).or_default().set(job.part, None);
                    }
                    break;
                }
                failed += 1;
                r.problems.push(format!("could not send a file: {e}"));
                if failed == TRIES || self.depot.local().is_none() {
                    break;
                }
                continue;
            }
            failed = 0;
            for job in &good {
                self.there.entry(job.id).or_default().set(job.part, Some(job.len()));
                r.objects_sent += usize::from(self.there[&job.id].is_whole(job.size));
            }
            done.extend(good);
        }
    }

    /// Reads what is here, and counts as missing whatever does not decrypt.
    fn examine_here(&mut self, id: &ObjectId, size: u64) -> io::Result<()> {
        let Some(held) = self.here.get_mut(id) else { return Ok(()) };
        for part in 0..parts(size) {
            if held.has(size, part) && !self.objects.is_healthy_here(id, size, part)? {
                held.set(part, None);
            }
        }
        if held.is_whole(size) {
            self.objects.repaired(id);
        } else {
            self.objects.suspect(id);
        }
        Ok(())
    }

    /// The same for the copy. Nothing there is changed.
    fn examine_there(&mut self, id: &ObjectId, size: u64) -> io::Result<()> {
        let Some(held) = self.there.get_mut(id) else { return Ok(()) };
        for part in 0..parts(size) {
            if !held.has(size, part) || (self.stop)() {
                continue;
            }
            let name = id.part(part);
            let landing = Landing(self.objects.landing());
            let path = match self.depot.local() {
                Some(dir) => dir.join(&name),
                None => {
                    self.depot.get(std::slice::from_ref(&name), &landing.0)?;
                    landing.0.join(&name)
                }
            };
            if !self.objects.is_healthy(&path, id, size, part)? {
                held.set(part, None);
            }
        }
        Ok(())
    }

    /// Reads everything on both sides, so that [`Carrier::carry`] replaces
    /// what is damaged.
    pub fn examine(&mut self, want: &[(ObjectId, u64)], r: &mut Report) {
        for (id, size) in want {
            if (self.stop)() {
                return;
            }
            let done = self.examine_here(id, *size).and_then(|()| self.examine_there(id, *size));
            r.problems.extend(done.err().map(|e| format!("{id}: {e}")));
        }
    }

    /// Erases these from the copy.
    pub fn erase(&mut self, gone: &[ObjectId], r: &mut Report) {
        for some in gone.chunks(MANY) {
            if (self.stop)() {
                return;
            }
            let names = some.iter().flat_map(|id| self.there[id].numbers().map(|p| id.part(p))).collect::<Vec<_>>();
            match self.depot.remove(&names) {
                Ok(()) => some.iter().for_each(|id| drop(self.there.remove(id))),
                Err(e) => return r.problems.push(format!("could not erase forgotten files yet: {e}")),
            }
        }
    }
}

/// On a full disk, the last ones moved go back: those of an object that did
/// not fit, and enough for the notes to have room.
fn give_back(done: &mut Vec<Job>, side: &Holding) -> Vec<Job> {
    let (mut back, mut freed) = (Vec::<Job>::new(), 0);
    while let Some(job) = done.last() {
        let whole = side.get(&job.id).is_some_and(|h| h.is_whole(job.size));
        let begun = back.last().is_some_and(|b| b.id == job.id);
        if freed >= ROOM && whole && !begun {
            break;
        }
        // One that never arrived frees nothing.
        freed += if side.get(&job.id).is_some_and(|h| h.has(job.size, job.part)) { job.len() } else { 0 };
        back.extend(done.pop());
    }
    back
}

impl Copier {
    /// Brings one object that is not here, whatever the limit, or repairs it if
    /// it was found damaged. Returns whether it is here now, whole. Continues
    /// from where it stopped. Needs no lock, and may run during a pass.
    pub fn fetch(&self, folder: &Path, id: &ObjectId, size: u64) -> Result<bool> {
        if !folder.join(HEADER).exists() {
            return Err(Error::Away);
        }
        self.fetch_from(&Folder::new(folder, &self.tag()), id, size)
    }

    /// The same, from a copy that keeps its objects elsewhere.
    pub fn fetch_from(&self, depot: &dyn Depot, id: &ObjectId, size: u64) -> Result<bool> {
        let o = &self.objects;
        // Whoever asks may be about to cite it again, as when going back to an
        // earlier version of a note.
        o.hold(id);
        let _claim = o.claim(id, true);
        let suspect = o.damaged().contains(id);
        if o.has(id, size) && !suspect {
            return Ok(true);
        }
        let mut jobs = Vec::new();
        for part in 0..parts(size) {
            let path = o.root().join(id.part(part));
            let there = path.metadata().is_ok_and(|m| Some(m.len()) == part_len(size, part));
            if !there || suspect && !o.is_healthy_here(id, size, part)? {
                jobs.push(Job { id: *id, size, part });
            }
        }
        for group in groups(jobs, depot.batch()) {
            let (came, error) = bring(Some(o), o.root(), o.landing(), depot, &group);
            if let Some(e) = error {
                return Err(e.into());
            }
            if came.iter().any(|(_, how)| *how == Came::Damaged) {
                return Err(Error::Damaged(format!("the file {id} is damaged in this copy")));
            }
            if came.iter().any(|(_, how)| *how == Came::Absent) {
                return Ok(false);
            }
        }
        o.repaired(id);
        Ok(true)
    }

    /// Names this computer in what it is still writing.
    pub(crate) fn tag(&self) -> String {
        format!("{:016x}", self.device)
    }
}

/// What [`bring_all`] did.
#[derive(Default)]
pub(crate) struct Brought {
    pub objects: usize,
    pub waiting: Vec<(ObjectId, u64)>,
    pub problems: Vec<String>,
}

/// Brings every object of a copy to a vault that has no key yet.
pub(crate) fn bring_all(depot: &dyn Depot, root: &Path, limit: Option<u64>) -> Brought {
    let (root, mut r) = (root.join(objects::FOLDER), Brought::default());
    let lists = depot.list().and_then(|there| Ok((holding(there), holding(objects::list(&root)?.0))));
    let (there, here) = match lists {
        Ok(l) => l,
        Err(e) => {
            r.problems.push(format!("the files of the notes did not come: {e}"));
            return r;
        }
    };
    let mut all: Vec<(ObjectId, u64)> = there.iter().map(|(id, h)| (*id, objects::size_of(h.bytes()))).collect();
    all.sort_by_key(|(id, size)| (*size, *id));
    let (take, leave): (Vec<_>, Vec<_>) = all.into_iter().partition(|(_, size)| limit.is_none_or(|l| *size <= l));
    r.waiting = leave;
    let mut left: HashMap<ObjectId, usize> = HashMap::new();
    let mut jobs = Vec::new();
    for &(id, size) in &take {
        // One that is not whole there is brought too: another copy may have
        // the rest.
        let lacks =
            (0..parts(size)).filter(|p| there[&id].has(size, *p) && !here.get(&id).is_some_and(|h| h.has(size, *p)));
        let before = jobs.len();
        jobs.extend(lacks.map(|part| Job { id, size, part }));
        left.insert(id, jobs.len() - before);
    }
    let (mut done, mut failed) = (Vec::<Job>::new(), 0);
    for group in groups(jobs, depot.batch()) {
        let (came, error) = bring(None, &root, root.join("incoming-restore.new"), depot, &group);
        for (job, _) in came.iter().filter(|(_, how)| *how == Came::Good) {
            *left.get_mut(&job.id).expect("counted above") -= 1;
            done.push(*job);
        }
        let Some(e) = error else { continue };
        if is_full(&e) {
            r.problems.push("there is no room on this computer for all the files of the notes".into());
            let (mut freed, whole) = (0, |id: &ObjectId, left: &HashMap<ObjectId, usize>| left[id] == 0);
            while let Some(job) = done.last().filter(|j| freed < ROOM || !whole(&j.id, &left)).copied() {
                let _ = files::remove(&root.join(job.name()));
                *left.get_mut(&job.id).expect("counted above") += 1;
                freed += job.len();
                done.pop();
            }
            break;
        }
        r.problems.push(format!("could not bring a file: {e}"));
        failed += 1;
        if failed == TRIES || depot.local().is_none() {
            break;
        }
    }
    r.objects = left.values().filter(|n| **n == 0).count();
    if r.objects < take.len() && r.problems.is_empty() {
        r.problems.push(format!("{} files of the notes did not come whole", take.len() - r.objects));
    }
    r
}

impl Seen {
    fn is_full(&self, copy: bool) -> bool {
        self.full[usize::from(copy)].is_some_and(|at| at.elapsed() < FULL)
    }

    fn filled(&mut self, copy: bool) {
        self.full[usize::from(copy)] = Some(Instant::now());
    }

    /// After a full disk, objects wait for an hour. This tries again at once,
    /// for a person who made room and asked.
    pub fn retry(&mut self) {
        self.full = [None; 2];
    }
}
