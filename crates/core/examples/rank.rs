//! Ranks a public test collection, to measure the quality of the search.
//!
//! Usage: rank CORPUS QUERIES [DATES], the first two with one `id<TAB>text` per
//! line. Prints `query<TAB>document<TAB>score<TAB>coverage`, up to 100 per query.
//!
//! With PAIOS_MODEL, the folder of the model of `paios config meaning on`, it
//! also finds by meaning. The last column is then `+` for a document close
//! enough to be shown without any of the words, `++` for a good answer, or `-`.
//!
//! DATES has one `id<TAB>seconds since 1970` per line, for documents and
//! queries. With it, old documents weigh less, as in the program, and a query
//! does not see what was written after it.

use paios_core::index::{Index, best};
use paios_core::meaning::{Loaded, Meanings, Model, Vocabulary, table};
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
    let meanings = std::env::var_os("PAIOS_MODEL").map(|dir| {
        let dir = std::path::Path::new(&dir);
        let words = Vocabulary::read(&std::fs::read_to_string(dir.join("tokenizer.json")).unwrap()).unwrap();
        let bytes = std::fs::read(dir.join("model.safetensors")).unwrap();
        let (from, count) = table(&bytes, bytes.len() as u64).unwrap();
        let model = Model::new(words, Box::new(Loaded::new(bytes, from)), count).unwrap();
        let read = t.elapsed();
        let docs: Vec<_> = corpus.iter().zip(0..).map(|((_, text), i)| (i, text.as_str())).collect();
        let m = Meanings::new(model, &docs).unwrap();
        eprintln!("model read in {read:?}, meaning of everything in {:?}", t.elapsed() - read);
        m
    });
    let t = std::time::Instant::now();
    let mut out = std::io::BufWriter::new(std::io::stdout());
    for (q, text) in &queries {
        let mut question = index.question(text);
        let weight = |doc: u32| match (dates.get(q), dated[doc as usize]) {
            (Some(now), Some(at)) => now.checked_sub(at).map(|age| freshness(age, 30 * 86400)),
            _ => Some(1.0),
        };
        if let Some(near) = meanings.as_ref().and_then(|m| m.near(text, corpus.len(), weight)) {
            meanings.as_ref().unwrap().weigh(&mut question, text);
            for h in best(near.join(index.every(&question, weight)), 100) {
                let mark = match (near.is_very_near(h.doc), near.is_near(h.doc)) {
                    (true, _) => "++",
                    (_, true) => "+",
                    _ => "-",
                };
                let id = &corpus[h.doc as usize].0;
                writeln!(out, "{q}\t{id}\t{}\t{}\t{mark}", h.score, h.coverage).unwrap();
            }
            continue;
        }
        for h in index.search(&question, 100, weight) {
            writeln!(out, "{q}\t{}\t{}\t{}", corpus[h.doc as usize].0, h.score, h.coverage).unwrap();
        }
    }
    eprintln!("{} documents in {built:?}, {} queries in {:?}", corpus.len(), queries.len(), t.elapsed());
}
