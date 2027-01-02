//! Ranks a public test collection, to measure the quality of the search.
//!
//! Usage: rank CORPUS QUERIES [DATES], the first two with one `id<TAB>text` per
//! line. Prints `query<TAB>document<TAB>score<TAB>coverage`, up to 100 per query.
//!
//! DATES has one `id<TAB>seconds since 1970` per line, for documents and
//! queries. With it, old documents weigh less, as in the program, and a query
//! does not see what was written after it.

use paios_core::index::Index;
use paios_core::store::freshness;
use std::collections::HashMap;
use std::io::Write;

fn main() {
    let read = |i: usize| {
        let path = std::env::args().nth(i).expect("usage: rank CORPUS QUERIES [DATES]");
        let text = std::fs::read_to_string(path).unwrap();
        text.lines()
            .filter_map(|l| l.split_once('\t'))
            .map(|(a, b)| (a.into(), b.into()))
            .collect::<Vec<(String, String)>>()
    };
    let (corpus, queries) = (read(1), read(2));
    let dates: HashMap<String, u64> = match std::env::args().nth(3) {
        Some(_) => read(3).into_iter().map(|(id, at)| (id, at.parse().unwrap())).collect(),
        None => HashMap::new(),
    };
    let dated: Vec<Option<u64>> = corpus.iter().map(|(id, _)| dates.get(id).copied()).collect();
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
        let weight = |doc: u32| match (dates.get(q), dated[doc as usize]) {
            (Some(now), Some(at)) => now.checked_sub(at).map(|age| freshness(age, 30 * 86400)),
            _ => Some(1.0),
        };
        for h in index.search(&question, 100, weight) {
            writeln!(out, "{q}\t{}\t{}\t{}", corpus[h.doc as usize].0, h.score, h.coverage).unwrap();
        }
    }
    eprintln!("{} documents in {built:?}, {} queries in {:?}", corpus.len(), queries.len(), t.elapsed());
}
