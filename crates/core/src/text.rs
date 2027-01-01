//! Splits text into search terms, for any language.
//!
//! Scripts written with spaces yield words. Scripts written without them yield
//! pairs of neighbouring characters, which need no dictionary.

/// Base letter of each accented Latin letter, so that "cafe" finds "café".
/// A dot means the letter stays as it is.
const LATIN: &str = "aaaaaa.ceeeeiiiidnooooo.ouuuuy..aaaaaa.ceeeeiiiidnooooo.ouuuuy.yaaaaaaccccccccddddeeeeeeeeeegggggggg \
    hhhhiiiiiiiiii..jjkk.llllll..llnnnnnn...oooooo..rrrrrrssssssssttttttuuuuuuuuuuuuwwyyyzzzzzz......... \
    ........................oo.............uu............................aaiioouuuuuuuuuu.aaaa....ggkkoo \
    oo..j...gg..nnaa....aaaaeeeeiiiioooorrrruuuusstt..hh......aaeeooooooooyy............................";
const LATIN_MORE: &str = "aabbbbbbccddddddddddeeeeeeeeeeffgghhhhhhhhhhiiiikkkkkkllllllllmmmmmmnnnnnnnnoooooooopppprrrrrrrrssss \
    ssssssttttttttuuuuuuuuuuvvvvwwwwwwwwwwxxxxyyzzzzzzhtwy......aaaaaaaaaaaaaaaaaaaaaaaaeeeeeeeeeeeeeeee \
    iiiioooooooooooooooooooooooouuuuuuuuuuuuuuyyyyyyyy......";

fn fold(c: char) -> char {
    let n = c as usize;
    let base = match n {
        0xc0..0x250 => LATIN.as_bytes()[n - 0xc0],
        0x1e00..0x1f00 => LATIN_MORE.as_bytes()[n - 0x1e00],
        _ => return c,
    };
    if base == b'.' { c } else { base as char }
}

fn is_mark(c: char) -> bool {
    matches!(c as u32, 0x300..=0x36f)
}

/// Signs that join letters inside a word, which Unicode does not call letters.
fn is_joiner(c: char) -> bool {
    matches!(
        c as u32,
        0x94d | 0x9cd | 0xa4d | 0xacd | 0xb4d | 0xbcd | 0xc4d | 0xccd | 0xd4d | 0xdca | 0x200c | 0x200d | 0x64b..=0x652
    )
}

fn has_no_spaces(c: char) -> bool {
    matches!(c as u32,
        0xe00..=0xeff | 0x1000..=0x109f | 0x1780..=0x17ff | 0x1100..=0x11ff | 0x3040..=0x30ff |
        0x3400..=0x4dbf | 0x4e00..=0x9fff | 0xac00..=0xd7af | 0xf900..=0xfaff | 0x20000..=0x3ffff)
}

/// Longer runs are cut: they are codes, not words.
const MAX_TERM: usize = 64;

/// Calls `each` with every term and where it starts and ends in `text`.
pub fn terms(text: &str, mut each: impl FnMut(&str, usize, usize)) {
    let mut word = String::new();
    let (mut start, mut end) = (0, 0);
    let mut previous: Option<(char, usize)> = None;
    let mut paired = false;
    let mut pair = String::new();

    for (i, c) in text.char_indices() {
        let after = i + c.len_utf8();
        if has_no_spaces(c) {
            if !word.is_empty() {
                each(&word, start, end);
                word.clear();
            }
            if let Some((p, at)) = previous {
                pair.clear();
                pair.push(p);
                pair.push(c);
                each(&pair, at, after);
                paired = true;
            }
            previous = Some((c, i));
            continue;
        }
        if let Some((p, at)) = previous.take() {
            if !paired {
                pair.clear();
                pair.push(p);
                each(&pair, at, at + p.len_utf8());
            }
            paired = false;
        }
        if c.is_alphanumeric() || is_joiner(c) {
            if word.is_empty() {
                start = i;
            }
            if c.is_ascii() {
                word.push(c.to_ascii_lowercase());
            } else {
                c.to_lowercase().filter(|c| !is_mark(*c)).for_each(|c| word.push(fold(c)));
            }
            end = after;
            if word.len() >= MAX_TERM {
                each(&word, start, end);
                word.clear();
            }
        } else if !is_mark(c) && !word.is_empty() {
            each(&word, start, end);
            word.clear();
        }
    }
    if !word.is_empty() {
        each(&word, start, end);
    }
    if let (Some((p, at)), false) = (previous, paired) {
        pair.clear();
        pair.push(p);
        each(&pair, at, at + p.len_utf8());
    }
}

/// The largest cut of `text` within `max` bytes that does not split a letter.
pub fn cut(text: &str, max: usize) -> &str {
    &text[..text.floor_char_boundary(max)]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(s: &str) -> Vec<String> {
        let mut v = Vec::new();
        terms(s, |t, a, b| {
            assert!(!s[a..b].is_empty());
            v.push(t.to_string())
        });
        v
    }

    #[test]
    fn many_scripts() {
        assert_eq!(all("Café, CAFE\u{301} v1.2 foo_bar"), ["cafe", "cafe", "v1", "2", "foo", "bar"]);
        assert_eq!(all("Łódź Đà Nẵng İstanbul Øre"), ["lodz", "da", "nang", "istanbul", "ore"]);
        assert_eq!(all("Привет МИР"), ["привет", "мир"]);
        assert_eq!(all("東京都 x 山"), ["東京", "京都", "x", "山"]);
        assert_eq!(all("API東京"), ["api", "東京"]);
        assert_eq!(all("हिन्दी में").len(), 2);
        assert_eq!(all("كتاب جديد").len(), 2);
        assert!(all(" ... \n").is_empty());
        assert!(all(&"a".repeat(1000)).iter().all(|t| t.len() <= MAX_TERM));
    }
}
