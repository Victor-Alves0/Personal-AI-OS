//! Notes and files together, in several scripts, and who may see what.

use super::*;
use crate::attached::tests::file;
use crate::meaning::tests::{model, whole};
use crate::store::{Draft, Plan};
use crate::{Access, Aging, Attached, Body, Event, Filter, Id, Note, Origin, Source, Store, Strength, VersionId};

#[derive(Default)]
struct Bench {
    store: Store,
    n: u64,
}

type Row = (String, Option<String>, std::ops::Range<u64>);

impl Bench {
    fn write(&mut self, body: Body) -> VersionId {
        self.n += 1;
        let v = VersionId { device: 1, seq: self.n };
        self.store.apply(v, Event { clock: self.n, at: self.n * 1000, by: "x".into(), body });
        v
    }
    fn put(&mut self, note: Note) -> Id {
        let id = Id([[1; 2], (self.n as u16 + 1).to_be_bytes()].concat().repeat(3)[..10].try_into().unwrap());
        self.write(Body::Put { id, replaces: vec![], note });
        id
    }
    fn ask(&mut self, a: &Access, q: &str, f: &Filter) -> (bool, Vec<Row>) {
        let (s, found) = self.store.search(a, q, f, 10, 80, 1_000_000);
        let row = |f: &crate::Found| {
            (f.doc.note.text.clone(), f.file.map(|i| f.doc.note.files[i].name.clone()), f.place.clone())
        };
        (s == Strength::Strong, found.iter().map(row).collect())
    }
    fn first(&mut self, q: &str) -> Row {
        let (strong, rows) = self.ask(&Access::owner(), q, &Filter::default());
        assert!(strong, "{q}: {rows:?}");
        rows.into_iter().next().unwrap()
    }
}

fn note(text: &str) -> Note {
    Note { text: text.into(), ..Note::default() }
}

fn with(text: &str, files: Vec<Attached>) -> Note {
    Note { files, ..note(text) }
}

/// Short notes in several languages.
const NOTES: [&str; 12] = [
    "Ana prefers coffee without sugar",
    "the rent is due on the fifth of each month",
    "o dentista é na sexta-feira às dez",
    "Встреча команды каждый понедельник утром",
    "Кот по имени Борис боится грозы",
    "اجتماع الفريق كل يوم اثنين صباحا",
    "القهوة بلا سكر من فضلك",
    "会议每周一上午在北京举行",
    "猫は毎朝六時に起きます",
    "ประชุมทีมทุกวันจันทร์ตอนเช้า",
    "बैठक हर सोमवार सुबह होती है",
    "고양이는 생선을 좋아한다",
];

/// For each script, what fills a long file, the answer deep inside it, and the
/// question.
const DEEP: [[&str; 3]; 8] = [
    [
        "The committee reviewed the annual figures and moved to the next point.",
        "The spare key of the greenhouse is behind the blue pot.",
        "where is the spare key of the greenhouse",
    ],
    [
        "A comissão reviu os números do ano e passou ao ponto seguinte.",
        "A chave da estufa fica atrás do vaso azul.",
        "onde fica a chave da estufa",
    ],
    [
        "Комиссия рассмотрела годовые показатели и перешла к следующему вопросу.",
        "Запасной ключ от теплицы лежит за синим горшком.",
        "где лежит ключ от теплицы",
    ],
    [
        "راجعت اللجنة الأرقام السنوية ثم انتقلت إلى النقطة التالية.",
        "المفتاح الاحتياطي للدفيئة خلف الأصيص الأزرق.",
        "أين المفتاح الاحتياطي للدفيئة",
    ],
    ["委员会审查了年度数据，然后讨论下一个问题。", "温室的备用钥匙在蓝色花盆后面。", "温室的备用钥匙在哪里"],
    [
        "委員会は年次の数字を確認し、次の議題に移りました。",
        "温室の合鍵は青い植木鉢の後ろにあります。",
        "温室の合鍵はどこ",
    ],
    ["คณะกรรมการทบทวนตัวเลขประจำปีแล้วไปยังหัวข้อถัดไป", "กุญแจสำรองของเรือนกระจกอยู่หลังกระถางสีฟ้า", "กุญแจสำรองของเรือนกระจกอยู่ที่ไหน"],
    [
        "समिति ने वार्षिक आँकड़ों की समीक्षा की और अगले विषय पर गई।",
        "ग्रीनहाउस की अतिरिक्त चाबी नीले गमले के पीछे है।",
        "ग्रीनहाउस की अतिरिक्त चाबी कहाँ है",
    ],
];

/// Many lines, each a little different, and where the answer is.
fn long(filler: &str, answer: &str) -> (String, std::ops::Range<u64>) {
    let lines = |from: usize| (from..from + 1500).map(|i| format!("{i}. {filler}\n")).collect::<String>();
    let mut text = lines(0);
    let from = text.len() as u64;
    text.push_str(answer);
    let to = text.len() as u64;
    (text + "\n" + &lines(1500), from..to)
}

#[test]
fn an_answer_deep_inside_a_long_file() {
    for learned in [false, true] {
        let mut b = Bench::default();
        if learned {
            assert!(b.store.learn(model(false), whole()));
        }
        for t in NOTES {
            b.put(note(t));
        }
        let mut texts = Vec::new();
        for (i, [filler, answer, _]) in DEEP.iter().enumerate() {
            let (text, place) = long(filler, answer);
            let f = file(&format!("{i}.txt"), i as u8);
            b.store.learn_file(&f.object, &text);
            b.put(with(&format!("№ {i}"), vec![file("0", 99), f]));
            texts.push((text, place));
        }
        for (i, [filler, answer, question]) in DEEP.iter().enumerate() {
            let (text, name, place) = b.first(question);
            assert_eq!((text, name), (format!("№ {i}"), Some(format!("{i}.txt"))), "{question}");
            let (whole, answered) = &texts[i];
            assert!(place.start <= answered.start && place.end >= answered.end, "{question}");
            // A page, and not the whole file.
            assert!(place.end - place.start < 6000 && filler.len() < 6000);
            let page = &whole[place.start as usize..place.end as usize];
            let piece = b.store.excerpt(question, page, 200);
            assert!(piece.len() <= 200 && piece.contains(crate::text::cut(answer, answer.len() - 4)), "{piece}");
        }
        // And what the short notes say is still said by them.
        for (q, i) in [
            ("how does Ana like her coffee", 0),
            ("when is the rent due", 1),
            ("quando é o dentista", 2),
            ("встреча команды", 3),
            ("اجتماع الفريق", 5),
            ("北京会议", 7),
            ("猫は何時に起きます", 8),
            ("ประชุมทีมวันจันทร์", 9),
            ("सोमवार की बैठक", 10),
            ("고양이는 무엇을 좋아한다", 11),
        ] {
            // The model of the tests knows too few words to judge these.
            if learned {
                continue;
            }
            let rows = b.ask(&Access::owner(), q, &Filter::default()).1;
            assert_eq!(rows[0], (NOTES[i].into(), None, 0..0), "{q}");
        }
    }
}

#[test]
fn a_long_file_does_not_win_for_being_long() {
    let mut b = Bench::default();
    for i in 0..40 {
        b.put(note(&format!("thing {i} about the house and the city")));
    }
    b.put(note("the piano tuner comes in March"));
    // It has every word of the question, many times and never together.
    let words = ["piano lessons", "a tuner for the radio", "when it comes to it", "it was March"];
    let book: String = (0..8000).map(|i| format!("Line {i} of the book, {}.\n", words[i / 2000])).collect();
    let f = file("book.txt", 1);
    b.store.learn_file(&f.object, &book);
    b.put(with("", vec![f]));
    assert_eq!(b.first("when does the piano tuner come in March").0, "the piano tuner comes in March");
    // One result for each note, however many pages match.
    let (_, rows) = b.ask(&Access::owner(), "the book", &Filter::default());
    assert_eq!(rows.iter().filter(|r| r.1.is_some()).count(), 1);
}

#[test]
fn the_name_of_a_file_answers() {
    let mut b = Bench::default();
    for t in NOTES {
        b.put(note(t));
    }
    let names = ["Contrato de Aluguel_2026.pdf", "паспорт Анны.jpg", "عقد الإيجار.docx", "契約書.xlsx", "สัญญาเช่า.pdf"];
    for (i, n) in names.iter().enumerate() {
        b.put(with("", vec![file("IMG_2034.jpg", 90), file(n, i as u8)]));
    }
    // Among thousands of photos.
    let photos = (0..3000).map(|i| file(&format!("DSC_{i:05}.jpg"), 50)).collect();
    b.put(with("the trip to Italy", photos));
    for (q, i) in
        [("contrato de aluguel", 0), ("паспорт Анны", 1), ("عقد الإيجار", 2), ("契約書", 3), ("สัญญาเช่า.pdf", 4)]
    {
        assert_eq!(b.first(q), (String::new(), Some(names[i].into()), 0..0), "{q}");
    }
    assert_eq!(b.first("DSC_02034.jpg"), ("the trip to Italy".into(), Some("DSC_02034.jpg".into()), 0..0));
    assert_eq!(b.first("trip to Italy").1, None);
    // What the note says, the name and the text are read together.
    let f = file("report.pdf", 70);
    b.store.learn_file(&f.object, "It may be ended with ninety days of notice.");
    b.put(with("agreement with Bruno", vec![f]));
    b.put(note("a few days of holiday"));
    let (text, name, place) = b.first("how many days of notice in the agreement with Bruno");
    assert_eq!((text.as_str(), name.as_deref()), ("agreement with Bruno", Some("report.pdf")));
    assert!(place.end > 0);
}

#[test]
fn the_text_may_come_first_and_be_shared() {
    let f = file("a.txt", 1);
    let text = "the code of the gate is violet";
    let (mut before, mut after) = (Bench::default(), Bench::default());
    before.store.learn_file(&f.object, text);
    assert!(before.ask(&Access::owner(), "violet", &Filter::default()).1.is_empty());
    for b in [&mut before, &mut after] {
        b.put(with("one", vec![f.clone()]));
    }
    assert_eq!(after.store.unread_files().collect::<Vec<_>>(), [&f.object]);
    after.store.learn_file(&f.object, text);
    assert_eq!(after.store.unread_files().count(), 0);
    let me = Access::owner();
    let all = Filter::default();
    assert_eq!(before.ask(&me, "violet gate", &all), after.ask(&me, "violet gate", &all));
    // Another note with the same object, and each one on its own.
    let other = after.put(with("two", vec![file("b.txt", 2), Attached { name: "c.txt".into(), ..f.clone() }]));
    let rows = after.ask(&me, "violet gate", &all).1;
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().any(|r| r.0 == "two" && r.1.as_deref() == Some("c.txt")));
    after.write(Body::Forget { id: other, everywhere: false });
    assert_eq!(after.ask(&me, "violet gate", &all).1.len(), 1);
    // Learned again it takes the place of what it was.
    after.store.learn_file(&f.object, "nothing");
    assert!(after.ask(&me, "violet", &all).1.is_empty());
    after.store.learn_file(&f.object, text);
    after.store.forget_file(&f.object);
    assert!(after.ask(&me, "violet", &all).1.is_empty());
    assert_eq!(after.store.unread_files().count(), 1);
    after.store.forget_file("never there");
}

/// As it was before there were files.
fn by_words_alone(store: &mut Store, q: &str) -> Vec<(Id, String)> {
    let question = store.index.question(q);
    let hits = store.index.search(&question, 10, |d| store.docs[d as usize].live.then_some(1.0));
    let noise = 0.2 * (store.len() as f32 / 20.0).min(1.0).powi(2);
    let hits = hits.iter().filter(|h| h.coverage >= noise);
    hits.map(|h| &store.docs[h.doc as usize])
        .map(|d| (d.id, store.index.excerpt(&question, &d.note.text, 30).into()))
        .collect()
}

#[test]
fn without_files_nothing_changes() {
    let fill = |b: &mut Bench| {
        for i in 0..200 {
            b.put(note(&format!("{} {}", NOTES[i * 7 % 12], NOTES[i * i % 11])));
        }
    };
    let questions: Vec<&str> = NOTES.into_iter().chain(DEEP.map(|d| d[2])).collect();
    let all = Filter::default();
    let (mut plain, mut other) = (Bench::default(), Bench::default());
    fill(&mut plain);
    // With a text that no note has, and with a note that is gone.
    other.store.learn_file(&file("", 1).object, NOTES[0]);
    other.store.learn_file(&file("", 2).object, NOTES[1]);
    fill(&mut other);
    let id = other.put(with("", vec![file(NOTES[2], 1)]));
    other.write(Body::Forget { id, everywhere: false });
    for (i, q) in questions.iter().enumerate() {
        let found = |b: &mut Bench| -> Vec<(Id, String)> {
            let (_, found) = b.store.search(&Access::owner(), q, &all, 10, 30, 0);
            found.iter().map(|f| (f.doc.id, f.excerpt.to_string())).collect()
        };
        let expected = by_words_alone(&mut plain.store, q);
        assert_eq!(found(&mut plain), expected);
        // The index counts the document that is gone, as it always did.
        assert_eq!(found(&mut other).len(), expected.len(), "{i}");
    }
}

#[test]
fn the_notes_keep_their_order_when_there_are_files() {
    let (mut plain, mut mixed) = (Bench::default(), Bench::default());
    for b in [&mut plain, &mut mixed] {
        for i in 0..100 {
            b.put(note(&format!("{} n{} {}", NOTES[i * 7 % 12], i % 9, NOTES[i * i % 11])));
        }
    }
    for (i, [filler, answer, _]) in DEEP.iter().enumerate() {
        let f = file("a.txt", i as u8);
        mixed.store.learn_file(&f.object, &long(filler, answer).0);
        // Into the files of the same note, which comes after all.
        mixed.put(with("", vec![f]));
    }
    for q in NOTES {
        let all = Filter::default();
        let only = |b: &mut Bench| -> Vec<String> {
            let (_, rows) = b.ask(&Access::owner(), q, &all);
            rows.into_iter().filter(|r| r.1.is_none()).map(|r| r.0).collect()
        };
        let (plain, mixed) = (only(&mut plain), only(&mut mixed));
        assert!(mixed.len() >= 5 && plain.starts_with(&mixed), "{q}");
    }
}

#[test]
fn what_is_hidden_changes_nothing() {
    let ai = Access { name: "ai".into(), write: true, private: false, spaces: Some(vec!["work".into()]) };
    let work = |t: &str, files| Note { space: "work".into(), ..with(t, files) };
    for learned in [false, true] {
        let (mut less, mut more) = (Bench::default(), Bench::default());
        for (b, hides) in [(&mut less, false), (&mut more, true)] {
            if learned {
                assert!(b.store.learn(model(false), whole()));
            }
            for (i, [filler, answer, question]) in DEEP.iter().enumerate() {
                let (seen, hidden) = (file("seen кошка.txt", i as u8), file("gato secret.txt", 100 + i as u8));
                let text = long(filler, answer).0;
                b.store.learn_file(&seen.object, &text);
                // The same words, others alike, and the very same file.
                let other = format!("{question} gate greenhouses ключи {answer} кошка ").repeat(300);
                b.store.learn_file(&hidden.object, if hides { &other } else { "" });
                b.put(work(NOTES[i], vec![seen.clone()]));
                // The same notes in both, for only the files to differ.
                let files = |f: &[&Attached]| if hides { f.iter().map(|f| (*f).clone()).collect() } else { vec![] };
                b.put(Note { private: true, ..work("x", files(&[&hidden, &seen])) });
                b.put(Note { space: "home".into(), ..with("x", files(&[&hidden])) });
                b.put(Note { until: Some(5), ..work("x", files(&[&hidden])) });
            }
        }
        for q in DEEP.map(|d| d[2]).into_iter().chain(NOTES).chain(["secret gato", "greenhouse", "ключ", "cat"]) {
            let all = Filter::default();
            let (a, b) = (less.ask(&ai, q, &all), more.ask(&ai, q, &all));
            assert_eq!(a, b, "{q}");
            assert!(b.1.iter().all(|r| r.1.as_deref() != Some("gato secret.txt")));
        }
        // Who may see it does.
        let (_, rows) = more.ask(&Access::owner(), "gato secret", &Filter::default());
        assert!(rows.iter().any(|r| r.1.as_deref() == Some("gato secret.txt")));
    }
}

#[test]
fn filters_come_first() {
    let mut b = Bench::default();
    for (i, n) in [
        Note { tags: vec!["trip".into()], ..note("one") },
        Note { space: "casa".into(), ..note("two") },
        Note { origin: Some(Origin::Web), ..note("three") },
    ]
    .into_iter()
    .enumerate()
    {
        let f = file("a.txt", i as u8);
        b.store.learn_file(&f.object, "the violet ticket");
        b.put(Note { files: vec![f], ..n });
    }
    let mut only = |f: Filter| -> Vec<String> {
        let (_, rows) = b.ask(&Access::owner(), "violet ticket", &f);
        rows.into_iter().map(|r| r.0).collect()
    };
    let all = Filter::default();
    assert_eq!(only(all.clone()), ["three", "two", "one"]);
    assert_eq!(only(Filter { tags: vec!["trip".into()], ..all.clone() }), ["one"]);
    assert_eq!(only(Filter { space: Some("casa".into()), ..all.clone() }), ["two"]);
    assert_eq!(only(Filter { origin: Some(Source::Outside), ..all.clone() }), ["three"]);
    assert_eq!(only(Filter { before: Some(2000), ..all.clone() }), ["one"]);
    assert_eq!(only(Filter { aging: Aging::Hide(997_500), ..all.clone() }), ["three"]);
    assert_eq!(only(Filter { aging: Aging::Less(1000), ..all })[0], "three");
}

#[test]
fn files_are_also_found_by_meaning() {
    let mut b = Bench::default();
    let f = file("паспорт.txt", 1);
    let text = [("jardim 庭 сад\n", 400), ("the แมว is on the gato.\n", 60), ("garden\n", 400)];
    let text: String = text.iter().map(|(t, n)| t.repeat(*n)).collect();
    b.store.learn_file(&f.object, &text);
    b.put(with("x", vec![f.clone()]));
    b.put(note("zebra"));
    let (me, all) = (Access::owner(), Filter::default());
    assert!(b.ask(&me, "кошка", &all).1.is_empty());
    assert!(b.store.learn(model(false), whole()));
    // The name was learned at once, and the text when it is given again.
    assert_eq!(b.first("passport"), ("x".into(), Some("паспорт.txt".into()), 0..0));
    assert_eq!(b.store.unread_files().collect::<Vec<_>>(), [&f.object]);
    b.store.learn_file(&f.object, &text);
    assert_eq!(b.store.unread_files().count(), 0);
    let (_, name, place) = b.first("кошка");
    assert!(name.is_some() && text[place.start as usize..place.end as usize].contains("แมว"));
    let piece = b.store.excerpt("кошка", &text[place.start as usize..place.end as usize], 40);
    assert!(piece.contains("แมว") || piece.contains("gato"), "{piece}");
    // A reader from before does not bring back what was turned off.
    let mut reader = b.store.reader();
    b.store.unlearn();
    assert!(b.ask(&me, "кошка", &all).1.is_empty());
    reader.push(&text);
    b.store.keep_file(&f.object, reader.finish());
    assert!(b.ask(&me, "кошка", &all).1.is_empty());
    assert_eq!(b.first("แมว").1.as_deref(), Some("паспорт.txt"));
}

/// Everything that is known, whatever the pieces.
fn known(files: &Files) -> Vec<(String, u64, u16, Vec<(u64, u32)>, Vec<u32>)> {
    let mut all = Vec::new();
    for p in &files.pieces {
        let mut words: Vec<Vec<(u64, u32)>> = vec![Vec::new(); p.passages.len()];
        let mut alike: Vec<Vec<u32>> = vec![Vec::new(); p.passages.len()];
        let mut grams: Vec<Vec<u32>> = vec![Vec::new(); p.counts.len()];
        p.trigrams.walk(0).for_each(|(g, body)| each_number(body, |w| grams[w as usize].push(g as u32)));
        for (n, (key, body)) in p.words.walk(0).enumerate() {
            assert_eq!((p.words.key(n as u32), p.words.get(key)), (key, Some(body)));
            assert_eq!(n < p.counts.len(), key >> 39 == 0);
            each_place(body, |at, times| {
                words[at as usize].push((key, times));
                if let Some(g) = grams.get(n) {
                    assert_eq!(g.len(), p.counts[n] as usize);
                    alike[at as usize].extend(g);
                }
            });
        }
        for ((at, words), alike) in p.passages.iter().zip(words).zip(alike) {
            match &files.slots[at.slot as usize].what {
                What::Text(o) => all.push((o.to_string(), at.place, at.terms, words, alike)),
                What::Name(..) => unreachable!("there are only texts"),
                What::Gone => {}
            }
        }
    }
    all.sort();
    all
}

#[test]
fn pieces_join_and_lose_nothing() {
    let words = ["casa", "gate", "кошка", "東京都", "n42", "แมว", "gates", "x", "1.5", "a\n"];
    let text = |n: usize| -> String {
        (0..40 + n * 37 % 900).map(|i| format!("{}{} ", words[(i * i + n) % 10], ["", "z", "9"][(i * n) % 3])).collect()
    };
    let texts: Vec<String> = (0..150).map(text).collect();
    let learn = |f: &mut Files, n: usize| {
        let mut r = Reader::new(None);
        r.push(&texts[n]);
        f.learn(&format!("o{n}"), r.finish());
    };
    // One that only has some, and another that had them all.
    let (mut some, mut all) = (Files::default(), Files::default());
    for n in 0..150 {
        learn(&mut all, n);
        if n % 3 == 0 {
            learn(&mut some, n);
        }
    }
    assert!(all.pieces.len() < 20, "{}", all.pieces.len());
    (0..150).filter(|n| n % 3 != 0).for_each(|n| all.forget(&format!("o{n}")));
    assert_eq!(known(&some), known(&all));
    assert!(all.pieces.iter().all(|p| p.gone * 2 <= p.passages.len()));
    // Places are used again, and nothing is left at the end.
    let slots = all.slots.len();
    (0..150).filter(|n| n % 3 != 0).for_each(|n| learn(&mut all, n));
    assert!(all.slots.len() <= slots);
    (0..150).for_each(|n| all.forget(&format!("o{n}")));
    assert!(all.pieces.is_empty() && all.free.len() == all.slots.len() && all.texts.is_empty());
}

#[test]
fn it_does_not_matter_how_the_text_comes() {
    let text: String = (0..30_000).map(|i| format!("{} слово{i} 東京{}", i % 97, ["\n", " ", ""][i % 3])).collect();
    // Without lines, without spaces, and one endless word.
    let odd = ["a b ".repeat(200_000), "漢字".repeat(100_000), "é".repeat(400_000), " ".repeat(900_000)];
    for text in odd.iter().chain([&text]) {
        let read = |size: usize| {
            let (mut r, mut files, mut rest) = (Reader::new(None), Files::default(), text.as_str());
            while !rest.is_empty() {
                let (some, more) = rest.split_at(rest.ceil_char_boundary(size));
                r.push(some);
                rest = more;
            }
            files.learn("o", r.finish());
            known(&files)
        };
        let whole = read(usize::MAX);
        assert!(read(1000) == whole && read(300_001) == whole);
        for (_, place, ..) in &whole {
            let (from, size) = ((place >> 16) as usize, (place & 0xffff) as usize);
            assert!(text.get(from..from + size).is_some());
        }
    }
}

#[test]
fn what_a_text_costs() {
    let cost = |text: &str| {
        let mut r = Reader::new(None);
        r.push(text);
        r.finish().memory() as f64 / text.len() as f64
    };
    // Codes that never repeat, which are the worst there is.
    let codes: String =
        (0..400_000u64).map(|i| format!("{:08}\n", i.wrapping_mul(0x9e37_79b9) % 100_000_000)).collect();
    let text: String = (0..200_000usize).map(|i| format!("word{} ", i * i % 7919).replace(['1', '5'], "a")).collect();
    assert!(cost(&codes) < 1.1, "{}", cost(&codes));
    assert!(cost(&text) < 0.6, "{}", cost(&text));
}

#[test]
fn drafts_keep_the_files() {
    let (mut b, me) = (Bench::default(), Access::owner());
    let save = |b: &mut Bench, d: Draft| {
        let fresh = Id([b.n as u8 + 100; 10]);
        match b.store.plan(&me, d, fresh, 5)? {
            Plan::Exists(id) => Ok((id, false)),
            Plan::Write(e) => {
                let Body::Put { id, .. } = e.body else { unreachable!() };
                b.write(e.body);
                Ok::<_, crate::Error>((id, true))
            }
        }
    };
    let (one, two) = (file("a.pdf", 1), file("a.pdf", 2));
    let draft = |text: &str, replaces: Option<Id>, files| Draft {
        note: note(text),
        replaces: replaces.map(|i| i.text()),
        files,
    };
    let (id, _) = save(&mut b, draft("", None, Some(vec![one.clone(), two]))).unwrap();
    let names = |b: &Bench| -> Vec<String> {
        b.store.read(&me, &id.text()).unwrap()[0].note.files.iter().map(|f| f.name.clone()).collect()
    };
    assert_eq!(names(&b), ["a.pdf", "a (2).pdf"]);
    save(&mut b, draft("new words", Some(id), None)).unwrap();
    assert_eq!(names(&b), ["a.pdf", "a (2).pdf"]);
    save(&mut b, draft("new words", Some(id), Some(vec![one.clone()]))).unwrap();
    assert_eq!(names(&b), ["a.pdf"]);
    // The same again, also if it was stored twice, and not with another file.
    let again = Attached { object: file("", 9).object, ..one.clone() };
    assert_eq!(save(&mut b, draft("new words", None, Some(vec![again]))).unwrap(), (id, false));
    assert!(save(&mut b, draft("new words", None, None)).unwrap().1);
    assert!(save(&mut b, draft("new words", None, Some(vec![file("a.pdf", 3)]))).unwrap().1);
    save(&mut b, Draft::exact(note("no files"), Some(id.text()))).unwrap();
    assert!(names(&b).is_empty());
    for bad in [Some(vec![]), None] {
        assert!(save(&mut b, draft(" ", Some(id), bad)).is_err());
    }
    let e = save(&mut b, draft(&"a".repeat(crate::store::MAX_TEXT + 1), None, None)).unwrap_err();
    assert!(e.to_string().contains("attach it as a file"));
}

#[test]
fn objects_that_notes_have() {
    let mut b = Bench::default();
    let (mine, theirs) = (file("a", 1), Attached { object: format!("{:016x}-{}", 2, "0".repeat(32)), ..file("a", 1) });
    let id = b.put(with("", vec![mine.clone(), theirs.clone()]));
    let other = b.put(note("x"));
    assert_eq!(b.store.object_with(1, 1, &[1; 32]), Some(&*mine.object));
    assert_eq!(b.store.object_with(2, 1, &[1; 32]), Some(&*theirs.object));
    assert!(b.store.object_with(3, 1, &[1; 32]).is_none() && b.store.object_with(1, 2, &[1; 32]).is_none());
    assert!(b.store.may_cite(None, 1, &mine.object) && !b.store.may_cite(None, 1, &theirs.object));
    assert!(b.store.may_cite(Some(&id), 1, &theirs.object) && !b.store.may_cite(Some(&other), 1, &theirs.object));
    // Out of the note, it may come back to it.
    let replaces = vec![b.store.read(&Access::owner(), &id.text()).unwrap()[0].version];
    b.write(Body::Put { id, replaces, note: note("no files") });
    assert_eq!((b.store.cited_by(&theirs.object), b.store.object_with(1, 1, &[1; 32])), (&[id][..], None));
    assert!(b.store.may_cite(Some(&id), 1, &theirs.object));
    b.write(Body::Forget { id, everywhere: false });
    assert!(b.store.cited_by(&theirs.object).is_empty());
    // A version that arrives after it was forgotten.
    b.write(Body::Put { id, replaces: vec![], note: with("", vec![theirs.clone()]) });
    assert!(b.store.cited_by(&theirs.object).is_empty() && b.store.unread_files().count() == 0);
}

#[test]
fn devices_that_disagree_about_the_files() {
    let (mut b, me) = (Bench::default(), Access::owner());
    let id = b.put(with("plans", vec![file("a.txt", 1), file("b.txt", 2)]));
    let first = vec![b.store.read(&me, &id.text()).unwrap()[0].version];
    for (text, files) in
        [("plans here", vec![file("a.txt", 1), file("c.txt", 3)]), ("plans there", vec![file("c.txt", 4)])]
    {
        for f in &files {
            b.store.learn_file(&f.object, &format!("violet number{}", f.size));
        }
        b.write(Body::Put { id, replaces: first.clone(), note: with(text, files) });
    }
    assert_eq!(b.store.conflicts(), 1);
    // Each version is found by its own files, and the one that is gone is not.
    assert_eq!(b.first("number3").0, "plans here");
    assert_eq!(b.first("number4").0, "plans there");
    assert!(b.ask(&me, "b.txt", &Filter::default()).1.iter().all(|r| r.1.as_deref() != Some("b.txt")));
    // Solving it without a word about files loses none.
    let draft = Draft { note: note("agreed"), replaces: Some(id.text()), files: None };
    let Ok(Plan::Write(e)) = b.store.plan(&me, draft, Id([1; 10]), 5) else { panic!() };
    b.write(e.body);
    let docs = b.store.read(&me, &id.text()).unwrap();
    let names: Vec<_> = docs[0].note.files.iter().map(|f| (f.name.as_str(), f.size)).collect();
    assert_eq!(names, [("a.txt", 1), ("c.txt", 3), ("c (2).txt", 4)]);
}

#[test]
fn files_from_outside_stay_outside() {
    let (mut b, me) = (Bench::default(), Access::owner());
    let ai = Access { name: "ai".into(), private: false, ..Access::owner() };
    let (page, own) = (file("page.html", 1), file("own.txt", 2));
    let web = |text: &str| Note { origin: Some(Origin::Web), ..with(text, vec![page.clone()]) };
    let id = b.put(web("буря завтра"));
    let only = b.put(web(""));
    let hidden = b.put(Note { private: true, files: vec![file("h", 5)], ..web("x") });
    let after = |b: &Bench, id: Id, text: &str, files: Option<Vec<Attached>>| {
        let mut d = Draft { note: note(text), replaces: Some(id.text()), files };
        b.store.author(&me, &mut d);
        d.note.is_outside()
    };
    // The person adds or takes away files: the words are still from there.
    assert!(after(&b, id, "буря завтра", None));
    assert!(after(&b, id, "буря завтра", Some(vec![page.clone(), own.clone()])));
    assert!(after(&b, id, "буря завтра", Some(vec![])));
    // New words, and the file stays or not.
    assert!(after(&b, id, "other words", None) && after(&b, id, "other words", Some(vec![page.clone()])));
    assert!(!after(&b, id, "other words", Some(vec![own.clone()])) && !after(&b, id, "other words", Some(vec![])));
    // A note that is only files is what they are.
    assert!(after(&b, only, "", None) && !after(&b, only, "", Some(vec![own.clone()])));
    // An AI does not wash a file by putting it in another note, and learns
    // nothing of one that it does not see.
    let outside = |a: &Access, files: Vec<Attached>| {
        let d = Draft { note: note("mine"), replaces: None, files: Some(files) };
        let Ok(Plan::Write(e)) = b.store.plan(a, d, Id([9; 10]), 5) else { panic!() };
        let Body::Put { note, .. } = e.body else { panic!() };
        note.outside
    };
    assert!(outside(&ai, vec![page.clone()]) && !outside(&ai, vec![own]) && !outside(&me, vec![page]));
    assert!(!outside(&ai, vec![file("h", 5)]) && b.store.contains(&hidden));
}
