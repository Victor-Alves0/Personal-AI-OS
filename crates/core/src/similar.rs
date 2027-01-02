//! Finds texts that say almost the same, in any language and without a model.

use crate::index::trigrams;
use crate::text::terms;
use std::hash::{BuildHasher, RandomState};

/// Share of trigrams that two texts must have in common, among all of both.
const ALIKE: f32 = 0.6;

/// Each text is described by this many rows of a few hashes each. Two that
/// have a whole row in common are compared. A pair right at the limit is
/// missed once in 80 times; closer ones, practically never.
const ROWS: usize = 32;
const PER_ROW: usize = 4;
const NONE: u32 = u32::MAX;

/// What is kept of each text. Its trigrams are not: they would take more memory
/// than the text, and few are needed again.
struct Shape {
    rows: [u32; ROWS],
    /// The lowest bits of each hash behind the rows.
    marks: [u8; ROWS * PER_ROW],
    /// How many trigrams it has.
    size: usize,
    /// Of the words with digits. Another number, date or amount is another fact.
    numbers: u64,
}

impl Shape {
    /// A quick guess, far below the limit, that spares most comparisons.
    fn looks_like(&self, other: &Shape) -> bool {
        let equal = self.marks.iter().zip(&other.marks).filter(|(a, b)| a == b).count();
        equal as f32 >= (ALIKE - 0.15) * self.marks.len() as f32
    }
}

/// The trigrams of its words, in order, and its words with digits.
fn read(text: &str) -> (Vec<u32>, Vec<String>) {
    let (mut grams, mut numbers) = (Vec::new(), Vec::new());
    terms(text, |t, _, _| {
        grams.extend(trigrams(t));
        if t.chars().any(char::is_numeric) {
            numbers.push(t.into());
        }
    });
    grams.sort_unstable();
    grams.dedup();
    numbers.sort_unstable();
    numbers.dedup();
    (grams, numbers)
}

/// Two texts share each hash as often as they are alike. Those with other
/// numbers share no row: thousands may differ only by a date.
fn rows(grams: &[u32], numbers: u64) -> ([u32; ROWS], [u8; ROWS * PER_ROW]) {
    let mut least = [i32::MAX; ROWS * PER_ROW];
    for g in grams {
        // Two hashes of the trigram make all the others, by adding.
        let mix = |n: u32| (n ^ n >> 15).wrapping_mul(0xc2b2_ae3d);
        let (mut h, step) = (mix(g.wrapping_mul(0x85eb_ca77)) as i32, mix(g.wrapping_mul(0x9e37_79b1)) as i32 | 1);
        for m in &mut least {
            *m = (*m).min(h);
            h = h.wrapping_add(step);
        }
    }
    let row = |r: usize| {
        let row = &least[r * PER_ROW..][..PER_ROW];
        row.iter()
            .fold((numbers ^ numbers >> 32) as u32, |h, m| (h ^ *m as u32).wrapping_mul(0x9e37_79b1).rotate_left(13))
    };
    (std::array::from_fn(row), least.map(|m| m as u8))
}

/// Groups of two or more positions. The first text of each group is alike to
/// every other in it, so nothing is joined through a chain of small changes.
pub fn groups(texts: &[&str]) -> Vec<Vec<usize>> {
    let workers = std::thread::available_parallelism().map_or(1, |n| n.get()).min(8);
    let hasher = RandomState::new();
    let describe = |t: &&str| {
        let (grams, numbers) = read(t);
        let numbers = hasher.hash_one(numbers);
        let (rows, marks) = rows(&grams, numbers);
        Shape { rows, marks, size: grams.len(), numbers }
    };
    let describe = &describe;
    let all: Vec<Shape> = std::thread::scope(|scope| {
        let some = texts.chunks(texts.len().div_ceil(workers).max(500));
        let pieces: Vec<_> =
            some.map(|some| scope.spawn(move || some.iter().map(describe).collect::<Vec<_>>())).collect();
        pieces.into_iter().flat_map(|p| p.join().expect("comparing does not panic")).collect()
    });

    // For each row, the last text in each place, and the one before it there.
    // Only the first text of each group is kept.
    let places = texts.len().next_power_of_two();
    let mut last = vec![NONE; places * ROWS];
    let mut before = vec![[NONE; ROWS]; texts.len()];
    let mut seen = vec![NONE; texts.len()];
    let mut found: Vec<Vec<usize>> = vec![Vec::new(); texts.len()];
    for (i, me) in all.iter().enumerate().filter(|(_, s)| s.size > 0) {
        let (mut best, mut mine) = ((0.0, 0), None);
        let place = |r: usize| r * places + (me.rows[r] as usize & (places - 1));
        for r in 0..ROWS {
            let mut next = last[place(r)];
            while next != NONE {
                let j = next as usize;
                let other = &all[j];
                let (small, large) = (me.size.min(other.size), me.size.max(other.size));
                if other.rows[r] == me.rows[r]
                    && std::mem::replace(&mut seen[j], i as u32) != i as u32
                    && other.numbers == me.numbers
                    && small as f32 / large as f32 >= ALIKE
                    && me.looks_like(other)
                {
                    let mine = mine.get_or_insert_with(|| read(texts[i]).0);
                    let share = alike(mine, &read(texts[j]).0);
                    best = if share > best.0 { (share, j) } else { best };
                }
                next = before[j][r];
            }
        }
        if best.0 >= ALIKE {
            found[best.1].push(i);
        } else {
            for r in 0..ROWS {
                before[i][r] = std::mem::replace(&mut last[place(r)], i as u32);
            }
        }
    }
    let whole = found.into_iter().enumerate().filter(|(_, others)| !others.is_empty());
    whole.map(|(i, others)| std::iter::once(i).chain(others).collect()).collect()
}

/// What two sorted lists share, or zero once it cannot be enough.
fn alike(a: &[u32], b: &[u32]) -> f32 {
    let needed = ((a.len() + b.len()) as f32 * ALIKE / (1.0 + ALIKE)) as usize;
    let (mut i, mut j, mut both) = (0, 0, 0);
    while i < a.len() && j < b.len() {
        if both + (a.len() - i).min(b.len() - j) < needed {
            return 0.0;
        }
        match a[i].cmp(&b[j]) {
            std::cmp::Ordering::Less => i += 1,
            std::cmp::Ordering::Greater => j += 1,
            std::cmp::Ordering::Equal => (i, j, both) = (i + 1, j + 1, both + 1),
        }
    }
    both as f32 / (a.len() + b.len() - both) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn many_languages() {
        let same = [
            ["Ana prefers coffee without any sugar", "Ana prefers her coffee without sugar"],
            ["A reunião de equipe é toda segunda de manhã", "Reunião da equipe toda segunda de manhã"],
            ["Die Besprechung findet immer montags statt", "Besprechungen finden immer montags statt"],
            ["Встреча команды проходит каждый понедельник", "Встречи команды проходят каждый понедельник"],
            ["会議は毎週月曜日の朝に東京で行われます", "会議は毎週月曜日に東京で行われます"],
            ["اجتماع الفريق كل يوم اثنين صباحا", "اجتماع الفريق كل يوم اثنين في الصباح"],
        ];
        let all: Vec<&str> = same.iter().flatten().copied().collect();
        assert_eq!(groups(&all), (0..same.len()).map(|i| vec![2 * i, 2 * i + 1]).collect::<Vec<_>>());
    }

    #[test]
    fn what_is_not_the_same() {
        assert!(groups(&[]).is_empty());
        assert!(groups(&["", "", "...", "🎉"]).is_empty());
        assert!(groups(&["dentist on the 12th of May", "dentist on the 13th of May"]).is_empty());
        assert!(groups(&["Ana likes tea", "Bruno plays the piano"]).is_empty());
        assert_eq!(groups(&["the same", "other words", "The SAME!", "the same"]), [[0, 2, 3]]);
        // A long text that merely contains the short one says more.
        let long = format!("Ana likes tea. {}", "And there is much more to tell about her. ".repeat(3));
        assert!(groups(&["Ana likes tea", &long]).is_empty());
    }

    #[test]
    fn finds_what_comparing_all_would() {
        let word = |n: usize| ["sun", "moon", "river", "stone", "cloud", "tree", "bird", "fire"][n % 8];
        let texts: Vec<String> = (0..400usize)
            .map(|i| (0..6).map(|k| word((i * 7919 + k * k * (i % 13)) / (k + 1))).collect::<Vec<_>>().join(" "))
            .collect();
        let texts: Vec<&str> = texts.iter().map(String::as_str).collect();
        let all: Vec<Vec<u32>> = texts.iter().map(|t| read(t).0).collect();
        let mut firsts: Vec<usize> = Vec::new();
        for i in 0..texts.len() {
            if !firsts.iter().any(|j| alike(&all[i], &all[*j]) >= ALIKE) {
                firsts.push(i);
            }
        }
        let found = groups(&texts);
        let others: usize = found.iter().map(|g| g.len() - 1).sum();
        assert_eq!(others, texts.len() - firsts.len());
        assert!(found.iter().all(|g| firsts.contains(&g[0])));
    }
}
