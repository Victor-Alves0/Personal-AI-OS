//! Ranks a public test collection, to measure the quality of the search.
//!
//! Usage: rank CORPUS QUERIES, both with one `id<TAB>text` per line. Prints
//! `query<TAB>document<TAB>score<TAB>coverage`, up to 100 per query.

use paios_core::index::Index;
use std::io::Write;

fn main() {
    let read = |i: usize| {
        let path = std::env::args().nth(i).expect("usage: rank CORPUS QUERIES");
        let text = std::fs::read_to_string(path).unwrap();
        text.lines()
            .filter_map(|l| l.split_once('\t'))
            .map(|(a, b)| (a.into(), b.into()))
            .collect::<Vec<(String, String)>>()
    };
    let (corpus, queries) = (read(1), read(2));
    let t = std::time::Instant::now();
    let mut index = Index::default();
    for (_, text) in &corpus {
        index.add([text.as_str()]);
    }
    let built = t.elapsed();
    let t = std::time::Instant::now();
    let mut out = std::io::BufWriter::new(std::io::stdout());
    for (q, text) in &queries {
        let question = index.question(text);
        for h in index.search(&question, 100, |_| true) {
            writeln!(out, "{q}\t{}\t{}\t{}", corpus[h.doc as usize].0, h.score, h.coverage).unwrap();
        }
    }
    eprintln!("{} documents in {built:?}, {} queries in {:?}", corpus.len(), queries.len(), t.elapsed());
}
