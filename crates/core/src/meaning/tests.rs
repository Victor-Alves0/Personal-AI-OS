//! With a tiny model made here: each subject is a direction, and its words in
//! many languages point to it.

use super::*;
use crate::store::Strength;
use crate::{Access, Aging, Body, Event, Filter, Id, Note, Origin, Source, Store, VersionId};

/// Words of each subject. The last list has little words, which say little.
const SUBJECTS: [&[&str]; 4] = [
    &["cat", "gato", "кошка", "猫", "แมว", "बिल्ली", "قطة", "고양이", "חתול", "γάτα", "cafe\u{301}gato"],
    &["passport", "passaporte", "паспорт", "パスポート", "护照", "여권", "जवाज़"],
    &["garden", "jardim", "сад", "庭", "สวน", "बगीचा"],
    &["the", "is", "on", "o", "на", "は", "की"],
];

pub(crate) fn model(broken: bool) -> Model {
    let mut pieces: Vec<(String, usize, i8)> = vec![("[UNK]".into(), 0, 0)];
    for (i, words) in SUBJECTS.iter().enumerate() {
        pieces.extend(words.iter().map(|w| (w.to_string(), i, if i == 3 { 6 } else { 100 })));
    }
    pieces.extend([("gar".into(), 9, 50), ("##den".into(), 9, 50), ("##s".into(), 9, 9), ("!".into(), 9, 1)]);
    let (whole, plain): (Vec<_>, Vec<_>) =
        pieces.iter().zip(0..).partition(|((w, ..), _)| w == "パスポート" || w == "护照");
    let quoted = |w: &str| Json::Str(w.into()).to_string();
    let plain: Vec<String> = plain.iter().map(|((w, ..), i)| format!("{}:{i}", quoted(w))).collect();
    let whole: Vec<String> =
        whole.iter().map(|((w, ..), i)| format!(r#"{{"id":{i},"content":{},"special":false}}"#, quoted(w))).collect();
    let source = format!(
        r#"{{"normalizer":{{"lowercase":true,"strip_accents":false}},
            "added_tokens":[{{"id":0,"content":"[UNK]","special":true}},{}],
            "model":{{"type":"WordPiece","vocab":{{{}}}}}}}"#,
        whole.join(","),
        plain.join(",")
    );
    let mut bytes = Vec::new();
    for (_, subject, value) in &pieces {
        let mut row = [0u8; DIM];
        row[*subject] = *value as u8;
        bytes.extend(row);
    }
    if broken {
        bytes.truncate(DIM);
    }
    Model::new(Vocabulary::read(&source).unwrap(), Box::new(Loaded::new(bytes, 0)), pieces.len() as u32).unwrap()
}

struct Broken;
impl Rows for Broken {
    fn read(&self, _: u32, _: &mut [i8; DIM]) -> bool {
        false
    }
}

struct Shared(std::sync::Arc<dyn Rows>);
impl Rows for Shared {
    fn read(&self, n: u32, row: &mut [i8; DIM]) -> bool {
        self.0.read(n, row)
    }
}

pub(crate) fn whole() -> Box<dyn Rows> {
    Box::new(Shared(model(false).rows))
}

/// What the vocabulary sees, by the text of each piece in the original.
fn pieces(text: &str) -> Vec<&str> {
    model(false).vocabulary.tokens(text).iter().map(|t| &text[t.from as usize..t.to as usize]).collect()
}

#[test]
fn pieces_of_many_scripts() {
    assert_eq!(pieces("The CAT, on Garden!"), ["The", "CAT", "on", "Garden", "!"]);
    // The longest first, and then what goes on.
    assert_eq!(pieces("gars cats"), ["gar", "s", "cat", "s"]);
    assert_eq!(pieces("Кошка на ПАСПОРТ"), ["Кошка", "на", "ПАСПОРТ"]);
    // No spaces: a whole word from the text, and each Chinese character alone.
    assert_eq!(pieces("猫はパスポート猫"), ["猫", "は", "パスポート", "猫"]);
    // Accents and vowels written as separate signs.
    assert_eq!(pieces("cafe\u{301}gato बिल्ली की"), ["cafe\u{301}gato", "बिल्ली", "की"]);
    // Invisible marks are not there, in Arabic, Hebrew or any other.
    assert_eq!(pieces("\u{200f}قطة\u{200e} ca\u{ad}t"), ["قطة", "ca\u{ad}t"]);
    // Languages together in the same text.
    assert_eq!(pieces("gato/고양이—แมว חתול"), ["gato", "고양이", "แมว", "חתול"]);
    // A word with an unknown part gives nothing, and the others stay.
    assert_eq!(pieces("catß xyz 😀 cat [UNK]"), ["cat"]);
    assert!(pieces("").is_empty() && pieces(" \u{0}\u{200b}\n").is_empty());
    assert_eq!(pieces(&"cat".repeat(5000)).len(), 0);
    assert!(pieces(&"猫".repeat(5000)).len() == 5000);
}

#[test]
fn a_damaged_model_is_refused_and_never_panics() {
    let source = r###"{"normalizer":{"lowercase":true,"strip_accents":false},"added_tokens":[{"id":2,"content":"猫"}],
        "model":{"type":"WordPiece","vocab":{"a":0,"##é":1}}}"###;
    let v = Vocabulary::read(source).unwrap();
    assert_eq!((v.len(), v.tokens("aé猫").len()), (3, 3));
    for i in 0..source.len() {
        for b in [0u8, b'"', b'\\', b'{', 0xff, b'9', b','] {
            let mut bytes = source.as_bytes().to_vec();
            bytes[i] = b;
            if let Ok(v) = Vocabulary::read(&String::from_utf8_lossy(&bytes)) {
                v.tokens("aé猫 a[]{}9\u{301}");
            }
        }
        assert!(Vocabulary::read(&String::from_utf8_lossy(&source.as_bytes()[..i])).is_err());
    }
    for bad in [r#""a":4294967296"#, r#""a":-1"#, r#""a":1e99"#, r#""a":"b""#, ""] {
        assert!(Vocabulary::read(&source.replace(r###""a":0,"##é":1"###, bad)).is_err(), "{bad}");
    }

    let file = |text: &str, size: usize| {
        let mut f = (text.len() as u64).to_le_bytes().to_vec();
        f.extend(text.as_bytes());
        f.resize(f.len() + size, 1);
        f
    };
    let head = r#"{"embeddings":{"dtype":"I8","shape":[2,256],"data_offsets":[0,512]}}"#;
    let good = file(head, 512);
    assert_eq!(table(&good, good.len() as u64), Ok((8 + head.len() as u64, 2)));
    assert!(table(&good, good.len() as u64 - 1).is_err());
    for (from, to) in [
        ("I8", "F32"),
        ("[2,256]", "[2,255]"),
        ("[2,256]", "[18446744073709551615,256]"),
        ("[2,256]", "[9007199254740991,256]"),
        ("[0,512]", "[512,0]"),
        ("[0,512]", "[9007199254740000,9007199254740512]"),
        ("embeddings", "other"),
    ] {
        let f = file(&head.replace(from, to), 512);
        assert!(table(&f, f.len() as u64).is_err(), "{to}");
    }
    assert!(table(&u64::MAX.to_le_bytes(), u64::MAX).is_err() && table(&[1, 2], 2).is_err());
    for i in 0..good.len() {
        let _ = table(&good[..i], i as u64);
    }
    // More words than rows, and a row that is not there.
    assert!(Model::new(Vocabulary::read(source).unwrap(), whole(), 2).is_err());
    let rows = Loaded::new(vec![1; 300], 0);
    let mut row = [0; DIM];
    assert!(rows.read(0, &mut row) && !rows.read(1, &mut row) && !rows.read(u32::MAX, &mut row));
    assert!(!Loaded::new(Vec::new(), u64::MAX).read(1, &mut row));
}

struct Bench(Store, u64);

impl Bench {
    fn new() -> Bench {
        Bench(Store::default(), 0)
    }
    fn write(&mut self, body: Body) -> VersionId {
        self.1 += 1;
        let v = VersionId { device: 1, seq: self.1 };
        self.0.apply(v, Event { clock: self.1, at: self.1 * 1000, by: "x".into(), body });
        v
    }
    fn put(&mut self, note: Note) -> (Id, VersionId) {
        let id = Id([self.1 as u8 + 1; 10]);
        (id, self.write(Body::Put { id, replaces: vec![], note }))
    }
    fn on(mut self) -> Self {
        assert!(self.0.learn(model(false), whole()));
        self
    }
    fn ask(&mut self, a: &Access, q: &str, f: Filter) -> (bool, Vec<(String, String)>) {
        let (s, found) = self.0.search(a, q, &f, 10, 60, 1_000_000);
        (s == Strength::Strong, found.iter().map(|f| (f.doc.note.text.clone(), f.excerpt.to_string())).collect())
    }
    fn find(&mut self, q: &str) -> Vec<String> {
        self.ask(&Access::owner(), q, Filter::default()).1.into_iter().map(|(t, _)| t).collect()
    }
}

fn note(text: &str) -> Note {
    Note { text: text.into(), ..Note::default() }
}

#[test]
fn the_same_subject_in_any_language() {
    let mut b = Bench::new();
    for t in ["паспорт на сад", "猫は庭", "жираф", "o jardim"] {
        b.put(note(t));
    }
    assert!(b.find("cat").is_empty());
    let mut b = b.on();
    for q in ["cat", "gato", "แมว", "बिल्ली", "قطة", "고양이", "the CAT!"] {
        assert_eq!(b.find(q), ["猫は庭"], "{q}");
    }
    assert_eq!(b.find("여권"), ["паспорт на сад"]);
    // Languages mixed, in the question and in the note.
    b.put(note("the gato, 护照"));
    assert_eq!(b.find("قطة passport")[0], "the gato, 护照");
    // Still honest: nothing is near this, and words go on finding.
    assert!(b.find("zebra").is_empty());
    assert_eq!(b.find("жираф"), ["жираф"]);
}

#[test]
fn a_word_that_says_little_does_not_hide_the_answer() {
    let mut b = Bench::new();
    b.put(note("zebra is on the xyz"));
    b.put(note("パスポート"));
    let mut b = b.on();
    assert_eq!(b.find("the passport is on")[0], "パスポート");
    assert_eq!(b.find("the zebra is on")[0], "zebra is on the xyz");
}

#[test]
fn what_changes_is_learned_and_what_goes_is_forgotten() {
    let mut b = Bench::new().on();
    let (id, v) = b.put(note("кошка"));
    assert_eq!(b.find("cat"), ["кошка"]);
    b.write(Body::Put { id, replaces: vec![v], note: note("護 庭") });
    assert!(b.find("cat").is_empty());
    assert_eq!(b.find("garden"), ["護 庭"]);
    b.write(Body::Forget { id, everywhere: false });
    assert!(b.find("garden").is_empty());
    // Learned one by one or all at once, it is the same.
    let texts: Vec<String> =
        (0..700).map(|i| format!("{} {} n{i}", SUBJECTS[i % 3][i % 6], ["", "猫", "сад"][i % 3])).collect();
    let (mut one, mut all) = (Bench::new().on(), Bench::new());
    for (i, t) in texts.iter().enumerate() {
        let id = Id([(i % 256) as u8, (i / 256) as u8, 1, 1, 1, 1, 1, 1, 1, 1]);
        for b in [&mut one, &mut all] {
            b.write(Body::Put { id, replaces: vec![], note: note(t) });
        }
    }
    let mut all = all.on();
    for q in ["cat", "паспорт на", "n12 แมว"] {
        assert_eq!(one.find(q), all.find(q));
    }
}

#[test]
fn what_is_hidden_changes_nothing() {
    let ai = Access { name: "ai".into(), write: true, private: false, spaces: Some(vec!["work".into()]) };
    let work = |t: &str| Note { space: "work".into(), ..note(t) };
    let (mut with, mut without) = (Bench::new(), Bench::new());
    for b in [&mut with, &mut without] {
        for t in ["кошка на", "o jardim сад", "猫 庭"] {
            b.put(work(t));
        }
    }
    for t in ["gato", "แมว แมว", "кошка", "паспорт"] {
        with.put(Note { private: true, ..work(t) });
        with.put(Note { space: "home".into(), ..note(t) });
        with.put(Note { until: Some(5), ..work(t) });
    }
    let (mut with, mut without) = (with.on(), without.on());
    for q in ["cat", "gato passaporte", "여권", "garden"] {
        assert_eq!(with.ask(&ai, q, Filter::default()), without.ask(&ai, q, Filter::default()), "{q}");
    }
}

#[test]
fn filters_come_first_and_the_origin_too() {
    let mut b = Bench::new();
    b.put(Note { tags: vec!["pet".into()], ..note("кошка") });
    b.put(Note { origin: Some(Origin::Web), ..note("แมว") });
    b.put(Note { space: "casa".into(), ..note("gato") });
    let mut b = b.on();
    let me = Access::owner();
    let mut only = |f: Filter| -> Vec<String> { b.ask(&me, "고양이", f).1.into_iter().map(|(t, _)| t).collect() };
    let all = Filter::default();
    assert_eq!(only(all.clone()).len(), 3);
    assert_eq!(only(Filter { tags: vec!["pet".into()], ..all.clone() }), ["кошка"]);
    assert_eq!(only(Filter { origin: Some(Source::Outside), ..all.clone() }), ["แมว"]);
    assert_eq!(only(Filter { space: Some("casa".into()), ..all.clone() }), ["gato"]);
    assert_eq!(only(Filter { before: Some(2000), ..all.clone() }), ["кошка"]);
    assert_eq!(only(Filter { since: Some(3000), ..all.clone() }), ["gato"]);
    assert_eq!(only(Filter { aging: Aging::Hide(997_500), ..all.clone() }), ["gato"]);
    // Equally close, the recent one comes first.
    assert_eq!(only(Filter { aging: Aging::Less(1000), ..all })[0], "gato");
}

#[test]
fn a_long_note_answers_with_its_closest_part() {
    let long = format!(
        "{} {} {}",
        "garden сад 庭 ".repeat(200),
        "the แมว is on the gato. ".repeat(40),
        "jardim बगीचा ".repeat(200)
    );
    let mut b = Bench::new();
    b.put(note(&long));
    b.put(note("паспорт"));
    let mut b = b.on();
    let (strong, found) = b.ask(&Access::owner(), "кошка", Filter::default());
    assert!(strong && found.len() == 1);
    assert!(found[0].1.contains("แมว") && found[0].1.len() <= 60, "{}", found[0].1);
    for max in [1, 7, 20, 200] {
        let (_, f) = b.0.search(&Access::owner(), "кошка", &Filter::default(), 1, max, 0);
        assert!(f[0].excerpt.len() <= max);
    }
}

#[test]
fn without_the_model_the_words_go_on() {
    let fill = |b: &mut Bench| {
        for i in 0..30u32 {
            b.put(note(&format!("gato w{} w{} кошка{}", i % 5, i * i % 7, i % 3)));
        }
    };
    let (mut never, mut off, mut lost) = (Bench::new(), Bench::new(), Bench::new());
    fill(&mut never);
    fill(&mut off);
    let mut off = off.on();
    off.0.unlearn();
    fill(&mut lost);
    assert!(lost.0.learn(model(false), Box::new(Broken)));
    for q in ["gato w1", "w4 w2 кошка1", "cat", "nothing w3"] {
        let me = Access::owner();
        let expected = never.ask(&me, q, Filter::default());
        assert_eq!(off.ask(&me, q, Filter::default()), expected);
        assert_eq!(lost.ask(&me, q, Filter::default()), expected);
        assert!(!lost.0.finds_meaning());
    }
    // A table cut short is noticed while learning, and saving still works.
    let mut b = Bench::new();
    b.put(note("кошка"));
    assert!(!b.0.learn(model(true), whole()));
    let mut b = Bench::new();
    assert!(b.0.learn(model(false), Box::new(Broken)));
    b.put(note("кошка"));
    assert!(!b.0.finds_meaning());
    assert_eq!(b.find("кошка"), ["кошка"]);
}
