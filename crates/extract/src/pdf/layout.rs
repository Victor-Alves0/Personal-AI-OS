//! Puts letters that have only a place back into lines and words.

use super::glyphs::{accent, plain_forms, with_accent};
use crate::input::Res;
use crate::out::Out;

/// A page with more letters is given in parts.
const MAX_GLYPHS: usize = 300_000;
const MAX_TEXT: usize = 4 << 20;
/// Parts of the size of the letters: a gap that is a space, and one that is a column of a table.
const SPACE: f32 = 0.15;
const COLUMN: f32 = 2.0;

#[derive(Clone, Copy, Debug)]
struct Glyph {
    /// Along the line, and across it, growing up.
    start: f32,
    end: f32,
    across: f32,
    size: f32,
    /// The direction of the line, in degrees.
    angle: i16,
    /// Only signs over or under a letter, as the vowels of Arabic.
    sign: bool,
    text: (u32, u32),
}

struct Line {
    glyphs: std::ops::Range<usize>,
    /// Pieces that are in order, each one after the other.
    spans: Vec<std::ops::Range<usize>>,
    across: f32,
    size: f32,
    angle: i16,
    start: f32,
    end: f32,
    only_signs: bool,
    /// It goes from top to bottom.
    falls: bool,
}

#[derive(Default)]
pub struct Layout {
    glyphs: Vec<Glyph>,
    text: String,
    /// What a mark says that its letters are, and where they start.
    actual: Option<(String, usize)>,
    /// The end of a line was a hyphen that may only cut a word.
    cut: bool,
}

impl Layout {
    pub fn is_full(&self) -> bool {
        self.actual.is_none() && (self.glyphs.len() > MAX_GLYPHS || self.text.len() > MAX_TEXT)
    }

    pub fn glyph(&mut self, text: &str, from: (f32, f32), to: (f32, f32), way: (f32, f32), size: f32) {
        let length = (way.0 * way.0 + way.1 * way.1).sqrt();
        let all = [from.0, from.1, to.0, to.1, size, length];
        if all.iter().any(|n| !n.is_finite() || n.abs() > 1e9) || length == 0.0 || size <= 0.0 {
            return;
        }
        if self.glyphs.len() > MAX_GLYPHS * 2 || (text.is_empty() && self.actual.is_none()) {
            return;
        }
        let (c, s) = (way.0 / length, way.1 / length);
        let along = |(x, y): (f32, f32)| x * c + y * s;
        let at = self.text.len() as u32;
        plain_forms(text, &mut self.text);
        self.glyphs.push(Glyph {
            start: along(from),
            end: along(to),
            across: from.1 * c - from.0 * s,
            size,
            angle: s.atan2(c).to_degrees().round() as i16,
            sign: is_sign(self.text[at as usize..].trim()),
            text: (at, self.text.len() as u32),
        });
        if self.actual.is_none() {
            self.join_accent();
        }
    }

    /// TeX and others draw `é` as two glyphs, one over the other.
    fn join_accent(&mut self) {
        let [.., a, b] = self.glyphs[..] else { return };
        let (sign, letter) = match (accent(self.of(&a)), accent(self.of(&b))) {
            (Some(s), None) => ((a, s), b),
            (None, Some(s)) => ((b, s), a),
            _ => return,
        };
        let middle = (sign.0.start + sign.0.end) / 2.0;
        let edge = (letter.end - letter.start) * 0.2;
        let over = middle > letter.start + edge && middle < letter.end - edge;
        if a.angle != b.angle || !over || (a.across - b.across).abs() > letter.size * 0.5 {
            return;
        }
        let mut chars = self.of(&letter).chars();
        let (Some(c), None) = (chars.next(), chars.next()) else { return };
        if !c.is_alphabetic() {
            return;
        }
        let text = with_accent(c, sign.1);
        self.glyphs.truncate(self.glyphs.len() - 2);
        self.text.truncate(a.text.0 as usize);
        self.text.push_str(&text);
        self.glyphs.push(Glyph { text: (a.text.0, self.text.len() as u32), ..letter });
    }

    pub fn open_actual(&mut self, text: String) {
        self.actual = Some((text, self.glyphs.len()));
    }

    pub fn close_actual(&mut self) {
        let Some((text, at)) = self.actual.take() else { return };
        let Some(first) = self.glyphs.get(at).copied() else { return };
        let inside = &self.glyphs[at..];
        // Over more than one line, the letters themselves are in better places.
        if inside.iter().any(|g| g.angle != first.angle || (g.across - first.across).abs() > first.size) {
            if inside.iter().any(|g| g.text.0 != g.text.1) {
                return;
            }
        }
        // The widest is the letter, and the others its signs.
        let widest = inside.iter().max_by(|a, b| (a.end - a.start).total_cmp(&(b.end - b.start)));
        let across = widest.map_or(first.across, |g| g.across);
        let start = inside.iter().map(|g| g.start).fold(f32::MAX, f32::min);
        let end = inside.iter().map(|g| g.end).fold(f32::MIN, f32::max);
        self.glyphs.truncate(at);
        self.text.truncate(first.text.0 as usize);
        plain_forms(&text, &mut self.text);
        self.glyphs.push(Glyph {
            start,
            end,
            text: (first.text.0, self.text.len() as u32),
            sign: false,
            across,
            ..first
        });
    }

    fn of(&self, g: &Glyph) -> &str {
        &self.text[g.text.0 as usize..g.text.1 as usize]
    }

    /// Gives the text of the page, and empties it.
    pub fn end_page(&mut self, out: &mut Out) -> Res<()> {
        let mut lines = self.lines();
        // Programs write in the order of reading, which keeps columns apart. When
        // they do not, the place on the page is the best there is.
        let up = |w: &[Line]| w[1].angle == w[0].angle && w[1].across > w[0].across + w[0].size * 0.5;
        let ups = lines.windows(2).filter(|w| up(w)).count();
        if lines.len() > 5 && ups * 20 > lines.len() * 9 {
            lines = sorted(lines);
        }
        let mut before: Option<&Line> = None;
        for line in &lines {
            let text = self.line_text(line);
            let text = text.trim();
            if text.is_empty() {
                continue;
            }
            let near = before.is_some_and(|b| {
                let down = b.across - line.across;
                b.angle == line.angle && down > 0.0 && down < b.size.max(line.size) * 1.9
            });
            self.write(text, near || (self.cut && before.is_none()), out)?;
            before = Some(line);
        }
        if before.is_some() && !self.cut {
            out.gap();
        }
        self.glyphs.clear();
        self.text.clear();
        Ok(())
    }

    pub fn finish(&mut self, out: &mut Out) -> Res<()> {
        self.end_page(out)?;
        if std::mem::take(&mut self.cut) { out.text("-") } else { Ok(()) }
    }

    /// Writes a line, and joins a word that was cut at its end.
    fn write(&mut self, text: &str, near: bool, out: &mut Out) -> Res<()> {
        let joins = text.starts_with(|c: char| c.is_lowercase());
        let cut = std::mem::take(&mut self.cut);
        if cut && !joins {
            out.text("-")?;
        }
        if !cut || !joins {
            if near { out.line() } else { out.gap() }
        }
        let body = text.trim_end_matches(['-', '\u{ad}', '\u{2010}']);
        let cut = text[body.len()..].chars().count() == 1;
        if cut && body.ends_with(|c: char| c.is_alphabetic() && !c.is_uppercase()) {
            self.cut = true;
            return out.text(body);
        }
        out.text(text)
    }

    /// Letters that follow one another at the same height.
    fn lines(&self) -> Vec<Line> {
        let mut lines: Vec<Line> = Vec::new();
        for (i, g) in self.glyphs.iter().enumerate() {
            if let Some(line) = lines.last_mut().filter(|l| l.angle == g.angle) {
                let last = &self.glyphs[i - 1];
                let size = line.size.max(g.size);
                let off = (g.across - line.across).abs();
                let gap = g.start - last.end;
                // A smaller letter, a little up or down, is a note or a power.
                let small = off < size * 0.7 && gap.abs() < size * 0.5 && g.size != last.size;
                if off < size * 0.3 || small || ((g.sign || line.only_signs) && off < size * 1.5) {
                    if g.size > line.size || (line.only_signs && !g.sign) {
                        (line.size, line.across) = (g.size, g.across);
                    }
                    if gap < -size * 0.3 || gap > size * COLUMN {
                        line.spans.push(i..i);
                    }
                    if let Some(s) = line.spans.last_mut() {
                        s.end = i + 1;
                    }
                    line.only_signs &= g.sign;
                    line.glyphs.end = i + 1;
                    (line.start, line.end) = (line.start.min(g.start), line.end.max(g.end));
                    continue;
                }
            }
            lines.push(Line {
                glyphs: i..i + 1,
                spans: std::iter::once(i..i + 1).collect(),
                across: g.across,
                size: g.size,
                angle: g.angle,
                start: g.start,
                end: g.end,
                only_signs: g.sign,
                falls: false,
            });
        }
        self.join_falling(lines)
    }

    /// Letters one under the other are a line too, in Chinese and Japanese.
    fn join_falling(&self, lines: Vec<Line>) -> Vec<Line> {
        let alone = |l: &Line| {
            let g = &self.glyphs[l.glyphs.clone()];
            g.len() == 1 && self.of(&g[0]).chars().all(is_wide)
        };
        let mut all: Vec<Line> = Vec::with_capacity(lines.len());
        for line in lines {
            if let Some(last) = all.last_mut().filter(|l| (l.falls || alone(l)) && l.angle == line.angle) {
                let low = self.glyphs[last.glyphs.end - 1].across - line.across;
                let same = (line.start + line.end - last.start - last.end).abs() < line.size;
                if alone(&line) && same && low > line.size * 0.5 && low < line.size * 1.7 {
                    last.falls = true;
                    last.glyphs.end = line.glyphs.end;
                    last.spans = std::iter::once(last.glyphs.clone()).collect();
                    continue;
                }
            }
            all.push(line);
        }
        all
    }

    fn line_text(&self, line: &Line) -> String {
        let all = &self.glyphs[line.glyphs.clone()];
        if line.falls {
            return all.iter().map(|g| self.of(g)).collect();
        }
        let right_to_left = |c: char| matches!(c as u32, 0x590..0x900 | 0xfb1d..0xfe00 | 0xfe70..0xff00 | 0x10800..0x11000 | 0x1e800..0x1f000);
        if all.iter().any(|g| self.of(g).chars().any(right_to_left)) {
            return self.backwards(line);
        }
        let mut spans = line.spans.clone();
        let start = |s: &std::ops::Range<usize>| self.glyphs[s.start].start;
        spans.sort_by(|a, b| start(a).total_cmp(&start(b)));
        let mut glyphs: Vec<&Glyph> = spans.iter().flat_map(|s| &self.glyphs[s.clone()]).collect();
        // One piece inside another: the letters of one font were written, and then the ones of other.
        let mut reach = f32::MIN;
        let mixed = spans.iter().any(|s| {
            let inside = start(s) < reach - line.size * 0.3;
            reach = self.glyphs[s.clone()].iter().map(|g| g.end).fold(reach, f32::max);
            inside
        });
        if mixed {
            glyphs.sort_by(|a, b| (a.start + a.end).total_cmp(&(b.start + b.end)));
        }
        let mut out = String::new();
        let mut last: Option<&Glyph> = None;
        for g in glyphs {
            let text = self.of(g);
            if let Some(l) = last {
                // Some write a letter twice, a little moved, to make it bold.
                let near = (g.start - l.start).abs() < g.size * 0.2 && g.end - g.start > g.size * 0.21;
                if near && self.of(l) == text && !text.trim().is_empty() {
                    continue;
                }
                let gap = g.start - l.end;
                let size = g.size.min(l.size).max(line.size * 0.5);
                let wide = |t: &str| t.chars().next_back().is_some_and(is_wide);
                let space = if wide(self.of(l)) && wide(text) { 0.6 } else { SPACE };
                if gap > size * COLUMN {
                    out.truncate(out.trim_end_matches(' ').len());
                    out.push('\t');
                } else if gap > size * space && !out.ends_with(' ') && !text.starts_with(' ') {
                    out.push(' ');
                }
            }
            out.push_str(text);
            last = Some(g);
        }
        out
    }

    /// A line with Arabic, Hebrew and the like. On the page each letter has its
    /// place from left to right, whatever the order in which it was written.
    fn backwards(&self, line: &Line) -> String {
        #[derive(Clone, Copy, PartialEq, Debug)]
        enum Way {
            Right,
            Left,
            Digit,
            None,
        }
        struct Unit {
            text: String,
            way: Way,
            start: f32,
            end: f32,
        }
        let way = |t: &str| {
            t.chars()
                .find_map(|c| match c as u32 {
                    0x660..=0x669 | 0x6f0..=0x6f9 => Some(Way::Digit),
                    0x590..0x900 | 0xfb1d..0xfe00 | 0xfe70..0xff00 | 0x10800..0x11000 | 0x1e800..0x1f000
                        if c.is_alphabetic() =>
                    {
                        Some(Way::Right)
                    }
                    _ if c.is_ascii_digit() => Some(Way::Digit),
                    _ if c.is_alphabetic() => Some(Way::Left),
                    _ => None,
                })
                .unwrap_or(Way::None)
        };
        let all = &self.glyphs[line.glyphs.clone()];
        let mut units: Vec<Unit> = Vec::new();
        for g in all.iter().filter(|g| !g.sign) {
            let text = self.of(g);
            units.push(Unit { text: text.into(), way: way(text), start: g.start, end: g.end });
        }
        // Signs have no place of their own: they go with their letter.
        units.sort_by(|a, b| (a.start + a.end).total_cmp(&(b.start + b.end)));
        for g in all.iter().filter(|g| g.sign) {
            let at = (g.start + g.end) / 2.0;
            let i = units.partition_point(|u| (u.start + u.end) / 2.0 < at);
            let far = |u: &Unit| if at < u.start { u.start - at } else { (at - u.end).max(0.0) };
            let near = [i.wrapping_sub(1), i].into_iter().filter(|i| *i < units.len());
            let near = near.min_by(|a, b| far(&units[*a]).total_cmp(&far(&units[*b])));
            if let Some(i) = near {
                units[i].text.push_str(self.of(g));
            }
        }
        // Spaces that are only a gap.
        let mut spaced: Vec<Unit> = Vec::with_capacity(units.len() * 2);
        for u in units {
            if let Some(l) = spaced.last() {
                let gap = u.start - l.end;
                if gap > line.size * SPACE && u.text.trim() != "" && l.text.trim() != "" {
                    let text = if gap > line.size * COLUMN { "\t" } else { " " };
                    let (start, end) = (l.end, u.start);
                    spaced.push(Unit { text: text.into(), way: Way::None, start, end });
                }
            }
            spaced.push(u);
        }
        let mut units = spaced;
        // In a paragraph that goes to the right, the point that ends it is at the
        // right, and the mark of a list at the left.
        while units.last().is_some_and(|u| u.text.trim().is_empty()) {
            units.pop();
        }
        let ends = |u: &Unit| [".", ",", ";", ":", "!", "?", "…", "،", "؛", "؟"].contains(&u.text.trim());
        let point = if units.last().is_some_and(ends) { units.pop() } else { None };
        let marks = |u: &Unit| ["•", "◦", "▪", "●", "○", "■", "–"].contains(&u.text.trim());
        let mark = (units.len() > 1 && marks(&units[0])).then(|| units.remove(0));
        let count = |w: Way| units.iter().filter(|u| u.way == w).count();
        let right = count(Way::Right) >= count(Way::Left);
        // Runs that start and end with one way, and do not have what stops them.
        let runs = |units: &[Unit], goes: &[Way], stops: &[Way], joins: &dyn Fn(&[Unit]) -> bool| {
            let (mut all, mut i): (Vec<std::ops::Range<usize>>, usize) = (Vec::new(), 0);
            while i < units.len() {
                let mut end = i;
                let mut k = i;
                while goes.contains(&units[i].way) && k < units.len() && !stops.contains(&units[k].way) {
                    if goes.contains(&units[k].way) {
                        if k > end && !joins(&units[end - 1..=k]) {
                            break;
                        }
                        end = k + 1;
                    }
                    k += 1;
                }
                if end > i {
                    all.push(i..end);
                }
                i = end.max(i + 1);
            }
            all
        };
        let in_number = |u: &[Unit]| u.len() == 3 && [".", ",", "/", ":", "-"].contains(&u[1].text.as_str());
        if right {
            units.reverse();
            // Words of other scripts, and numbers, always go from left to right.
            let words = |u: &[Unit]| u[0].way == Way::Left || u[u.len() - 1].way == Way::Left || in_number(u);
            for r in runs(&units, &[Way::Left, Way::Digit], &[Way::Right], &words) {
                units[r].reverse();
            }
        } else {
            for r in runs(&units, &[Way::Right], &[Way::Left], &|_| true) {
                units[r.clone()].reverse();
                for n in runs(&units[r.clone()], &[Way::Digit], &[Way::Right, Way::Left], &in_number) {
                    units[r.start + n.start..r.start + n.end].reverse();
                }
            }
        }
        // The shape of `(` is the one of `)` here, and files say one or the other.
        let pairs = [('(', ')'), ('[', ']'), ('{', '}'), ('«', '»'), ('<', '>')];
        let body: String = units.iter().map(|u| u.text.as_str()).collect();
        let mark = mark.map_or(String::new(), |m| m.text.trim().to_string() + " ");
        let point = point.map_or(String::new(), |p| p.text);
        let text = mark + body.trim() + &point;
        let first = text.chars().find(|c| pairs.iter().any(|p| p.0 == *c || p.1 == *c));
        if !first.is_some_and(|c| pairs.iter().any(|p| p.1 == c)) {
            return text;
        }
        let other = |c: char| {
            pairs.iter().find_map(|p| if p.0 == c { Some(p.1) } else { (p.1 == c).then_some(p.0) }).unwrap_or(c)
        };
        text.chars().map(other).collect()
    }
}

fn is_sign(text: &str) -> bool {
    let sign = |c: char| {
        matches!(c as u32,
            0x300..=0x36f | 0x591..=0x5bd | 0x5bf | 0x5c1..=0x5c7 | 0x610..=0x61a | 0x64b..=0x65f | 0x670 |
            0x6d6..=0x6dc | 0x6df..=0x6e8)
    };
    !text.is_empty() && text.chars().all(sign)
}

/// Letters that fill a square, and are written without spaces.
fn is_wide(c: char) -> bool {
    matches!(c as u32, 0x2e80..0xa000 | 0xf900..0xfb00 | 0xfe10..0xfe50 | 0xff00..0xfff0)
}

/// From the top of the page to the bottom, with what is at the same height in one line.
fn sorted(mut lines: Vec<Line>) -> Vec<Line> {
    lines.sort_by(|a, b| a.angle.cmp(&b.angle).then(b.across.total_cmp(&a.across)).then(a.start.total_cmp(&b.start)));
    // Small differences of height do not change the order of a line.
    let mut from = 0;
    for i in 1..=lines.len() {
        let same = |a: &Line, b: &Line| a.angle == b.angle && (a.across - b.across).abs() < a.size.min(b.size) * 0.3;
        if i == lines.len() || !same(&lines[from], &lines[i]) {
            lines[from..i].sort_by(|a, b| a.start.total_cmp(&b.start));
            from = i;
        }
    }
    lines
}
