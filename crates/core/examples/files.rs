//! Measures the search inside files.
//!
//! `files CORPUS QUERIES QRELS [CORPUS...]`, in the format of `rank`, and the
//! third with one `query<TAB>document` per line. Half of the texts are notes and
//! the other half are one long file. The rest is attached to other notes, ten
//! files for each corpus. Compares with having everything as notes.
//!
//! `files --size MB CORPUS...` has 50,000 notes and files of that size, and
//! tells time and memory.
//!
//! With PAIOS_MODEL, as in `rank`, it also goes by meaning.

use paios_core::meaning::{Loaded, Model, Rows, Vocabulary, table};
use paios_core::{Access, Attached, Body, Event, Filter, Id, Note, Store, VersionId};
use std::collections::HashMap;
use std::time::Instant;

type Texts = Vec<(String, String)>;

fn read(path: &str) -> Texts {
    let text = std::fs::read_to_string(path).unwrap();
    text.lines().filter_map(|l| l.split_once('\t')).map(|(a, b)| (a.into(), b.into())).collect()
}

struct Vault {
    store: Store,
    n: u64,
}

impl Vault {
    fn new() -> Vault {
        Vault { store: Store::default(), n: 0 }
    }
    fn event(&mut self, text: &str, files: Vec<Attached>) -> (VersionId, Event) {
        self.n += 1;
        let mut id = [0; 10];
        id[..8].copy_from_slice(&self.n.wrapping_mul(0x9e37_79b9_7f4a_7c15).to_be_bytes());
        let note = Note { text: text.into(), files, ..Note::default() };
        let body = Body::Put { id: Id(id), replaces: vec![], note };
        (VersionId { device: 1, seq: self.n }, Event { clock: self.n, at: 1, by: "x".into(), body })
    }
    fn put(&mut self, text: &str) {
        let (v, e) = self.event(text, vec![]);
        self.store.apply(v, e);
    }
    /// A note with files of these texts.
    fn attach(&mut self, note: &str, files: &[(&str, &str)]) {
        let mut all = Vec::new();
        for (name, text) in files {
            self.n += 1;
            let object = format!("{:016x}-{:032x}", 1, self.n);
            self.store.learn_file(&object, text);
            let size = text.len() as u64;
            all.push(Attached {
                name: name.to_string(),
                kind: "text/plain".into(),
                size,
                object,
                digest: [self.n as u8; 32],
            });
        }
        let (v, e) = self.event(note, all);
        self.store.apply(v, e);
    }
}

fn model() -> Option<(Model, Box<dyn Rows>)> {
    let dir = std::env::var_os("PAIOS_MODEL")?;
    let dir = std::path::Path::new(&dir);
    let words = Vocabulary::read(&std::fs::read_to_string(dir.join("tokenizer.json")).unwrap()).unwrap();
    let bytes = std::fs::read(dir.join("model.safetensors")).unwrap();
    let (from, count) = table(&bytes, bytes.len() as u64).unwrap();
    let rows = Box::new(Loaded::new(bytes.clone(), from));
    Some((Model::new(words, Box::new(Loaded::new(bytes, from)), count).unwrap(), rows))
}

fn learn(v: &mut Vault) {
    if let Some((model, rows)) = model() {
        assert!(v.store.learn(model, rows));
    }
}

/// Mean reciprocal rank among ten, and how many were first and among the first
/// five, in %.
struct Score(f64, f64, f64, usize);

impl Score {
    fn new() -> Score {
        Score(0.0, 0.0, 0.0, 0)
    }
    fn add(&mut self, rank: Option<usize>) {
        self.0 += rank.map_or(0.0, |r| 1.0 / (r + 1) as f64);
        self.1 += f64::from(rank == Some(0));
        self.2 += f64::from(rank.is_some_and(|r| r < 5));
        self.3 += 1;
    }
    fn show(&self) -> String {
        let n = self.3.max(1) as f64;
        format!("{:.3} {:>3.0}% {:>3.0}%", self.0 / n, self.1 / n * 100.0, self.2 / n * 100.0)
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args[0] == "--size" {
        return size(args[1].parse().unwrap(), &args[2..]);
    }
    let (corpus, queries) = (read(&args[0]), read(&args[1]));
    let answers: HashMap<String, String> = read(&args[2]).into_iter().collect();
    let more: Vec<Texts> = args[3..].iter().map(|p| read(p)).collect();
    let me = Access::owner();

    let notes: Vec<&str> = corpus.iter().step_by(2).map(|(_, t)| t.as_str()).collect();
    let (mut book, mut places) = (String::new(), HashMap::new());
    for (id, text) in corpus.iter().skip(1).step_by(2) {
        places.insert(id.as_str(), (book.len() as u64, (book.len() + text.len()) as u64));
        book.push_str(text);
        book.push_str("\n\n");
    }
    // Only the notes; the notes and the files; everything as notes.
    let (mut only, mut with, mut apart) = (Vault::new(), Vault::new(), Vault::new());
    [&mut only, &mut with, &mut apart].into_iter().for_each(learn);
    for t in &notes {
        only.put(t);
        with.put(t);
        apart.put(t);
    }
    with.attach("", &[("book.txt", &book)]);
    corpus.iter().skip(1).step_by(2).for_each(|(_, t)| apart.put(t));
    for texts in &more {
        for some in texts.chunks(texts.len().div_ceil(10)) {
            let all: Vec<&str> = some.iter().map(|(_, t)| t.as_str()).collect();
            with.attach("", &[("other.txt", &all.join("\n\n"))]);
            all.iter().for_each(|t| apart.put(t));
        }
    }
    let texts: HashMap<&str, &str> = corpus.iter().map(|(i, t)| (i.as_str(), t.as_str())).collect();
    let mut scores: [Score; 6] = std::array::from_fn(|_| Score::new());
    let f = Filter::default();
    for (q, question) in &queries {
        let Some(answer) = answers.get(q) else { continue };
        let text = texts[answer.as_str()];
        let plain = |v: &mut Vault| {
            let (_, found) = v.store.search(&me, question, &f, 10, 50, 1);
            found.iter().position(|f| f.file.is_none() && f.doc.note.text == text)
        };
        let all = plain(&mut apart);
        let Some((from, to)) = places.get(answer.as_str()) else {
            scores[0].add(plain(&mut only));
            scores[1].add(plain(&mut with));
            scores[2].add(all);
            continue;
        };
        let (_, found) = with.store.search(&me, question, &f, 10, 50, 1);
        let rank = found.iter().position(|f| f.file.is_some() && f.doc.note.files[0].name == "book.txt");
        let right = rank.filter(|r| found[*r].place.start < *to && found[*r].place.end > *from);
        scores[3].add(rank);
        scores[4].add(right);
        scores[5].add(all);
    }
    let [only, with, apart, file, place, file_apart] = scores.map(|s| s.show());
    println!(
        "answer in a note: no files {only} | files {with} | all notes {apart} || in the file: note {file} | place {place} | all notes {file_apart}"
    );
}

/// What the system says that this program uses, in MB.
fn memory() -> f64 {
    let text = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let line = text.lines().find_map(|l| l.strip_prefix("VmRSS:")).unwrap_or("0");
    line.trim().trim_end_matches(" kB").parse::<f64>().unwrap_or(0.0) / 1024.0
}

fn size(mb: usize, paths: &[String]) {
    let all: Vec<Texts> = paths.iter().map(|p| read(p)).collect();
    // Texts of every corpus by turns, and the same ones again never whole: the
    // words of each are mixed with those of another.
    let most = all.iter().map(Vec::len).max().unwrap();
    let texts: Vec<&str> =
        (0..most).flat_map(|i| all.iter().filter_map(move |c| c.get(i))).map(|(_, t)| t.as_str()).collect();
    memory();
    let mut v = Vault::new();
    let before = memory();
    let t = Instant::now();
    let events: Vec<_> = (0..50_000).map(|i| v.event(texts[i % texts.len()], vec![])).collect();
    v.store.load(events);
    let notes = memory();
    println!("50,000 notes: {:.0} MB in {:?}", notes - before, t.elapsed());
    let t = Instant::now();
    learn(&mut v);
    println!("their meaning: {:.0} MB more in {:?}", memory() - notes, t.elapsed());
    let asked: Vec<String> = texts
        .iter()
        .step_by(texts.len() / 200)
        .map(|t| t.split_whitespace().take(8).collect::<Vec<_>>().join(" "))
        .collect();
    let ask = |v: &mut Vault| {
        let mut times: Vec<_> = asked
            .iter()
            .map(|q| {
                let t = Instant::now();
                v.store.search(&Access::owner(), q, &Filter::default(), 5, 160, 1);
                t.elapsed()
            })
            .collect();
        times.remove(0);
        times.sort();
        println!(
            "search: median {:?}, 95% {:?}, most {:?}",
            times[times.len() / 2],
            times[times.len() * 95 / 100],
            times[times.len() - 1]
        );
    };
    ask(&mut v);
    let (before, t) = (memory(), Instant::now());
    let (mut read, mut slow, mut i, mut files) = (0, std::time::Duration::ZERO, 0, 0);
    let mut file = String::new();
    while read < mb << 20 {
        file.clear();
        // From some pages to a long book.
        let size = [20 << 10, 200 << 10, 2 << 20, 10 << 20][files % 4];
        while file.len() < size {
            let text = texts[i % texts.len()];
            i += 1;
            file.push_str(text);
            file.push('\n');
        }
        read += file.len();
        files += 1;
        let mut reader = v.store.reader();
        reader.push(&file);
        let learned = reader.finish();
        let object = format!("{:016x}-{files:032x}", 1);
        let name = format!("file {files}.txt");
        let t = Instant::now();
        v.store.keep_file(&object, learned);
        slow = slow.max(t.elapsed());
        let f =
            Attached { name, kind: "text/plain".into(), size: file.len() as u64, object, digest: [files as u8; 32] };
        let (id, e) = v.event("", vec![f]);
        v.store.apply(id, e);
    }
    let read = read as f64 / 1048576.0;
    let counted = v.store.files_memory() as f64 / 1048576.0;
    println!(
        "{files} files, {read:.0} MB: {:?}, {counted:.0} MB counted, {:.0} MB more in use, {:.2} MB for each MB; the store waited {slow:?} at most",
        t.elapsed(),
        memory() - before,
        counted / read
    );
    ask(&mut v);
}
