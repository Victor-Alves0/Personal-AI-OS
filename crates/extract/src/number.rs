//! Shows numbers and dates as the format of a cell says.
//!
//! What a format leaves to the language of the computer (names of months, the
//! order of a short date) is shown as `2024-03-15`, which everybody reads alike.

const MAX_TOKENS: usize = 1000;
const MAX_DECIMALS: usize = 30;

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Literal(String),
    /// `0`, `#` or `?`.
    Digit(u8),
    Point,
    Comma,
    Percent,
    Exponent(bool),
    Slash,
    /// `y`, `m`, `d`, `h`, `s`, and `n` for minutes.
    Date(u8, usize),
    /// `[h]`: does not go back to zero.
    Elapsed(u8, usize),
    Half(bool),
    General,
    Text,
}
use Token::*;

#[derive(Debug, Default)]
struct Section {
    condition: Option<(String, f64)>,
    tokens: Vec<Token>,
    is_date: bool,
}

#[derive(Debug)]
pub struct Format {
    sections: Vec<Section>,
    general: bool,
}

impl Format {
    /// The formats that files cite only by number.
    pub fn built_in(id: u32) -> Format {
        Format::new(match id {
            1 => "0",
            2 => "0.00",
            3 | 5 | 6 | 37 | 38 | 41 | 42 => "#,##0",
            4 | 7 | 8 | 39 | 40 | 43 | 44 => "#,##0.00",
            9 => "0%",
            10 => "0.00%",
            11 => "0.00E+00",
            12 => "# ?/?",
            13 => "# ??/??",
            14..=17 | 27..=31 | 34..=36 | 50..=58 => "yyyy-mm-dd",
            18 => "h:mm AM/PM",
            19 => "h:mm:ss AM/PM",
            20 | 32 => "h:mm",
            21 | 33 => "h:mm:ss",
            22 => "yyyy-mm-dd h:mm",
            45 => "mm:ss",
            46 => "[h]:mm:ss",
            47 => "mm:ss.0",
            48 => "##0.0E+0",
            _ => "General",
        })
    }

    pub fn new(code: &str) -> Format {
        let mut sections = vec![Section::default()];
        let mut i = code.chars().take(2000).peekable();
        let mut count = 0;
        while let Some(c) = i.next() {
            count += 1;
            if count > MAX_TOKENS {
                break;
            }
            let Some(section) = sections.last_mut() else { break };
            let token = match c {
                ';' => {
                    sections.push(Section::default());
                    continue;
                }
                '0' | '#' | '?' => Digit(c as u8),
                '.' => Point,
                ',' => Comma,
                '%' => Percent,
                '/' => Slash,
                '@' => Text,
                '"' => Literal(i.by_ref().take_while(|c| *c != '"').collect()),
                '\\' | '!' => Literal(i.next().into_iter().collect()),
                '_' => {
                    i.next();
                    Literal(" ".into())
                }
                '*' => {
                    i.next();
                    continue;
                }
                '[' => {
                    let inside: String = i.by_ref().take_while(|c| *c != ']').collect();
                    let first = inside.bytes().next().unwrap_or(0).to_ascii_lowercase();
                    if let Some(money) = inside.strip_prefix('$') {
                        Literal(money.split('-').next().unwrap_or("").into())
                    } else if matches!(first, b'<' | b'>' | b'=') {
                        let at = inside.find(|c| !matches!(c, '<' | '>' | '=')).unwrap_or(inside.len());
                        section.condition = inside[at..].trim().parse().ok().map(|n| (inside[..at].into(), n));
                        continue;
                    } else if matches!(first, b'h' | b'm' | b's')
                        && inside.bytes().all(|b| b.to_ascii_lowercase() == first)
                    {
                        section.is_date = true;
                        Elapsed(first, inside.len())
                    } else {
                        // A color.
                        continue;
                    }
                }
                'E' | 'e' if matches!(i.peek(), Some('+' | '-')) => Exponent(i.next() == Some('+')),
                'y' | 'Y' | 'e' | 'm' | 'M' | 'd' | 'D' | 'h' | 'H' | 's' | 'S' | 'g' | 'b' | 'B' => {
                    let n = times(&mut i, c);
                    section.is_date = true;
                    match c.to_ascii_lowercase() {
                        'e' => Date(b'y', 4),
                        // Eras, and years of other calendars.
                        'g' => continue,
                        'b' => Date(b'y', 4),
                        c => Date(c as u8, n),
                    }
                }
                'A' | 'a' => {
                    let rest: String = i.clone().take(4).collect::<String>().to_ascii_uppercase();
                    let long = rest.starts_with("M/PM");
                    if !long && !rest.starts_with("/P") {
                        // `aaa` is the day of the week in Japanese and others.
                        times(&mut i, c);
                        continue;
                    }
                    i.by_ref().take(if long { 4 } else { 2 }).for_each(drop);
                    section.is_date = true;
                    Half(long)
                }
                'G' if i.clone().take(6).collect::<String>().eq_ignore_ascii_case("eneral") => {
                    i.by_ref().take(6).for_each(drop);
                    General
                }
                c => Literal(c.into()),
            };
            section.tokens.push(token);
        }
        for s in &mut sections {
            minutes(&mut s.tokens);
        }
        let general = matches!(&sections[..], [s] if s.tokens == [General] && s.condition.is_none());
        Format { sections, general }
    }

    pub fn show(&self, value: f64, from_1904: bool) -> String {
        if self.general || !value.is_finite() {
            return plain(value);
        }
        let (section, abs) = self.choose(value);
        let Some(section) = section else { return plain(value) };
        if section.is_date {
            // What is not a date shows as the number it is.
            return date(&section.tokens, value, from_1904).unwrap_or_else(|| plain(value));
        }
        let text = number(&section.tokens, value.abs());
        let nothing = !text.bytes().any(|b| (b'1'..=b'9').contains(&b));
        if value < 0.0 && !abs && !nothing { format!("-{text}") } else { text }
    }

    /// The section for a value, and whether it shows the sign by itself.
    fn choose(&self, value: f64) -> (Option<&Section>, bool) {
        let s = &self.sections;
        if s.iter().any(|s| s.condition.is_some()) {
            let fits = |s: &&Section| {
                s.condition.as_ref().is_none_or(|(how, n)| match how.as_str() {
                    "<" => value < *n,
                    "<=" => value <= *n,
                    ">" => value > *n,
                    ">=" => value >= *n,
                    "=" => value == *n,
                    _ => value != *n,
                })
            };
            return (s.iter().find(fits), false);
        }
        match s.len() {
            0 | 1 => (s.first(), false),
            _ if value < 0.0 => (s.get(1), true),
            2 => (s.first(), false),
            _ if value == 0.0 => (s.get(2), false),
            _ => (s.first(), false),
        }
    }
}

/// How many times a letter is there, when one was already read.
fn times<I: Iterator<Item = char>>(i: &mut std::iter::Peekable<I>, c: char) -> usize {
    let mut n = 1;
    while i.next_if(|o| o.eq_ignore_ascii_case(&c)).is_some() {
        n += 1;
    }
    n
}

/// `m` is minutes next to hours or seconds.
fn minutes(tokens: &mut [Token]) {
    let times: Vec<(usize, u8)> = tokens
        .iter()
        .enumerate()
        .filter_map(|(i, t)| match t {
            Date(c, _) | Elapsed(c, _) => Some((i, *c)),
            _ => None,
        })
        .collect();
    for (k, (i, c)) in times.iter().enumerate() {
        let near = k > 0 && times[k - 1].1 == b'h' || times.get(k + 1).is_some_and(|n| n.1 == b's');
        if let (b'm', true, Date(c, 1 | 2)) = (*c, near, &mut tokens[*i]) {
            *c = b'n';
        }
    }
}

/// The digits of a number, without more than are exact, and the place of the point.
fn digits(value: f64) -> (Vec<u8>, i32) {
    let text = format!("{value:.14e}");
    let (number, exponent) = text.split_once('e').unwrap_or((&text, "0"));
    let mut all: Vec<u8> = number.bytes().filter(u8::is_ascii_digit).map(|b| b - b'0').collect();
    while all.len() > 1 && all.last() == Some(&0) {
        all.pop();
    }
    (all, exponent.parse::<i32>().unwrap_or(0) + 1)
}

/// The whole and the decimal part, rounded as people do.
fn round(value: f64, decimals: usize) -> (Vec<u8>, Vec<u8>) {
    let (mut all, mut point) = digits(value);
    if all == [0] {
        return (Vec::new(), vec![0; decimals]);
    }
    let keep = point + decimals as i32;
    if keep < 0 {
        return (Vec::new(), vec![0; decimals]);
    }
    let keep = keep as usize;
    if keep < all.len() {
        let up = all[keep] >= 5;
        all.truncate(keep);
        if up {
            let mut i = keep;
            loop {
                if i == 0 {
                    all.insert(0, 1);
                    point += 1;
                    break;
                }
                i -= 1;
                if all[i] < 9 {
                    all[i] += 1;
                    break;
                }
                all[i] = 0;
            }
        }
    }
    let at = |i: i32| if i < 0 { 0 } else { all.get(i as usize).copied().unwrap_or(0) };
    let whole: Vec<u8> = (0..point).map(at).collect();
    (whole, (0..decimals as i32).map(|i| at(point + i)).collect())
}

/// A number without a format.
pub fn plain(value: f64) -> String {
    if value == 0.0 {
        return "0".into();
    }
    if value.fract() == 0.0 && value.abs() < 1e15 {
        return format!("{}", value as i64);
    }
    if !value.is_finite() {
        return String::new();
    }
    let (all, point) = digits(value.abs());
    let text = |d: &[u8]| d.iter().map(|d| (d + b'0') as char).collect::<String>();
    let sign = if value < 0.0 { "-" } else { "" };
    if (1..=20).contains(&point) {
        let point = point as usize;
        if all.len() <= point {
            return format!("{sign}{}{}", text(&all), "0".repeat(point - all.len()));
        }
        return format!("{sign}{}.{}", text(&all[..point]), text(&all[point..]));
    }
    if (-5..1).contains(&point) {
        return format!("{sign}0.{}{}", "0".repeat(-point as usize), text(&all));
    }
    let rest = if all.len() > 1 { format!(".{}", text(&all[1..])) } else { String::new() };
    format!("{sign}{}{rest}E{:+03}", all[0], point - 1)
}

fn number(tokens: &[Token], value: f64) -> String {
    if let Some(at) = tokens.iter().position(|t| *t == Slash) {
        if let Some(text) = fraction(tokens, at, value) {
            return text;
        }
    }
    let is_digit = |t: &Token| matches!(t, Digit(_));
    let Some(first) = tokens.iter().position(is_digit) else {
        let text: String = tokens
            .iter()
            .map(|t| match t {
                Literal(s) => s.clone(),
                General | Text => plain(value),
                Percent => "%".into(),
                Point => ".".into(),
                _ => String::new(),
            })
            .collect();
        return text.trim().into();
    };
    let exponent = tokens.iter().position(|t| matches!(t, Exponent(_))).unwrap_or(tokens.len());
    let point = tokens[..exponent].iter().position(|t| *t == Point).unwrap_or(exponent);
    let last = tokens[..exponent].iter().rposition(is_digit).unwrap_or(first).min(exponent);
    let whole_last = tokens[..point].iter().rposition(is_digit);
    let grouped = whole_last.is_some_and(|l| tokens[first.min(l)..l].contains(&Comma));
    let thousands = tokens[last..exponent].iter().filter(|t| **t == Comma).count()
        + whole_last.filter(|l| *l != last).map_or(0, |l| tokens[l..point].iter().filter(|t| **t == Comma).count());
    let percents = tokens.iter().filter(|t| **t == Percent).count();
    let mut value = value * 100f64.powi(percents.min(9) as i32) / 1000f64.powi(thousands.min(9) as i32);
    let decimals = tokens[point..exponent].iter().filter(|t| is_digit(t)).count().min(MAX_DECIMALS);
    let places = tokens[..point].iter().filter(|t| is_digit(t)).count().max(1) as i32;
    let mut power = 0;
    if exponent < tokens.len() && value != 0.0 {
        power = digits(value).1 - 1;
        // With more places, the power goes in steps, as in engineering.
        power = if places > 1 { power.div_euclid(places) * places } else { power };
        value = scale(value, -power);
        if round(value, decimals).0.len() as i32 > places {
            let step = places.max(1);
            power += step;
            value = scale(value, -step);
        }
    }
    let (mut whole, parts) = round(value, decimals);
    // Only the first place shows all the digits that do not have one.
    let mut out: Vec<String> = Vec::new();
    let mut shown = 0;
    for (i, t) in tokens[..point].iter().enumerate().rev() {
        match t {
            Digit(d) => {
                let mut n = if i == first { whole.len().max(1) } else { 1 };
                while n > 0 {
                    n -= 1;
                    let Some(digit) = whole.pop().or((*d == b'0').then_some(0)) else { continue };
                    if grouped && shown > 0 && shown % 3 == 0 {
                        out.push(",".into());
                    }
                    out.push(((digit + b'0') as char).into());
                    shown += 1;
                }
            }
            Literal(s) => out.push(s.clone()),
            Percent => out.push("%".into()),
            _ => {}
        }
    }
    out.reverse();
    let mut text = out.concat();
    // Zeros at the end show only where the format has them.
    let places: Vec<u8> =
        tokens[point..exponent].iter().filter_map(|t| if let Digit(d) = t { Some(*d) } else { None }).collect();
    let keep = (0..parts.len()).rev().find(|i| parts[*i] != 0 || places.get(*i) == Some(&b'0')).map_or(0, |i| i + 1);
    let mut k = 0;
    for (i, t) in tokens.iter().enumerate().skip(point) {
        match t {
            Point if i == point && keep > 0 => text.push('.'),
            Digit(_) if i < exponent => {
                if k < keep {
                    text.push((parts[k] + b'0') as char);
                }
                k += 1;
            }
            Exponent(plus) => {
                let width = tokens[i..].iter().filter(|t| is_digit(t)).count().min(9);
                text.push('E');
                text.push_str(if power < 0 {
                    "-"
                } else if *plus {
                    "+"
                } else {
                    ""
                });
                text.push_str(&format!("{:0width$}", power.abs()));
            }
            Literal(s) => text.push_str(s),
            Percent => text.push('%'),
            _ => {}
        }
    }
    text.trim().into()
}

/// By a power of ten, without the small errors of multiplying.
fn scale(value: f64, power: i32) -> f64 {
    let (all, point) = digits(value);
    let text: String = all.iter().map(|d| (d + b'0') as char).collect();
    format!("0.{text}e{}", point + power).parse().unwrap_or(value)
}

fn fraction(tokens: &[Token], slash: usize, value: f64) -> Option<String> {
    let below: Vec<&Token> = tokens[slash + 1..].iter().take_while(|t| !matches!(t, Literal(s) if s == " ")).collect();
    let fixed: String = below.iter().filter_map(|t| if let Literal(s) = t { Some(s.as_str()) } else { None }).collect();
    let places = below.iter().filter(|t| matches!(t, Digit(_))).count();
    let whole = value.trunc();
    if whole >= 1e15 || (places == 0 && fixed.is_empty()) {
        return None;
    }
    // `# ?/?` has a whole part; `?/?` has not.
    let above = tokens[..slash].iter().rposition(|t| matches!(t, Digit(_)))?;
    let start = tokens[..above].iter().rposition(|t| !matches!(t, Digit(_)));
    let has_whole = start.is_some_and(|s| tokens[..s].iter().any(|t| matches!(t, Digit(_))));
    let rest = if has_whole { value - whole } else { value };
    let (mut best, mut error) = ((0.0, 1.0), f64::MAX);
    let fixed = fixed.parse::<u32>().ok().filter(|n| (1..=1000).contains(n));
    let choices = match fixed {
        Some(n) => n..=n,
        None if places == 0 => return None,
        None => 1..=10u32.pow(places.min(3) as u32) - 1,
    };
    for d in choices {
        let n = (rest * d as f64).round();
        let e = (rest - n / d as f64).abs();
        if e < error - 1e-12 {
            (best, error) = ((n, d as f64), e);
        }
    }
    let (n, d) = best;
    let (whole, n) = if has_whole && n == d { (whole + 1.0, 0.0) } else { (whole, n) };
    Some(match (has_whole, n == 0.0) {
        (true, true) => format!("{whole}"),
        (true, false) if whole > 0.0 => format!("{whole} {n}/{d}"),
        _ => format!("{n}/{d}"),
    })
}

/// Year, month and day of a number of days since 1970.
fn civil(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day = z.rem_euclid(146_097);
    let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365;
    let of_year = day - (365 * year + year / 4 - year / 100);
    let m = (5 * of_year + 2) / 153;
    let month = if m < 10 { m + 3 } else { m - 9 };
    (year + era * 400 + (month <= 2) as i64, month, of_year - (153 * m + 2) / 5 + 1)
}

fn date(tokens: &[Token], value: f64, from_1904: bool) -> Option<String> {
    let elapsed = tokens.iter().any(|t| matches!(t, Elapsed(..)));
    if !(0.0..2_958_466.0).contains(&value) && !(elapsed && value.abs() < 1e9) {
        return None;
    }
    // Parts of a second that are shown: the zeros after a point.
    let second = tokens.iter().rposition(|t| matches!(t, Date(b's', _) | Elapsed(b's', _)));
    let parts = second.map_or(0, |s| {
        if tokens.get(s + 1) != Some(&Point) {
            return 0;
        }
        tokens[s + 2..].iter().take_while(|t| matches!(t, Digit(_))).count().min(3)
    });
    let unit = 10i64.pow(parts as u32);
    let sign = if value < 0.0 { "-" } else { "" };
    let total = (value.abs() * 86_400.0 * unit as f64).round() as i64;
    let (mut day, clock) = (total / (86_400 * unit), total % (86_400 * unit));
    let (seconds, below) = (clock / unit, clock % unit);
    let (h, m, s) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    let all_seconds = total / unit;
    let (year, month, of_month);
    if from_1904 {
        (year, month, of_month) = civil(day - 24_107);
    } else if day == 60 {
        // A day that never was, kept since the first spreadsheets.
        (year, month, of_month) = (1900, 2, 29);
    } else if day == 0 {
        (year, month, of_month) = (1900, 1, 0);
    } else {
        day += (day < 60) as i64;
        (year, month, of_month) = civil(day - 25_569);
    }
    let named = tokens.iter().any(|t| matches!(t, Date(b'm' | b'd', 3..)));
    let half = tokens.iter().any(|t| matches!(t, Half(_)));
    if named {
        let mut text = format!("{year:04}-{month:02}-{of_month:02}");
        if tokens.iter().any(|t| matches!(t, Date(b'h', _))) {
            text.push_str(&format!(" {h:02}:{m:02}"));
            if second.is_some() {
                text.push_str(&format!(":{s:02}"));
            }
        }
        return Some(text);
    }
    let mut text = String::from(sign);
    let mut i = 0;
    while let Some(t) = tokens.get(i) {
        match t {
            Date(b'y', 1 | 2) => text.push_str(&format!("{:02}", year % 100)),
            Date(b'y', _) => text.push_str(&format!("{year:04}")),
            Date(c, n) => {
                let v = match c {
                    b'm' => month,
                    b'd' => of_month,
                    b'n' => m,
                    b's' => s,
                    _ if half => (h + 11) % 12 + 1,
                    _ => h,
                };
                let width = (*n).min(2);
                text.push_str(&format!("{v:0width$}"));
            }
            Elapsed(c, n) => {
                let v = match c {
                    b'h' => all_seconds / 3600,
                    b'm' => all_seconds / 60,
                    _ => all_seconds,
                };
                let width = (*n).min(9);
                text.push_str(&format!("{v:0width$}"));
            }
            Half(long) => text.push_str(match (long, h >= 12) {
                (true, true) => "PM",
                (true, false) => "AM",
                (false, true) => "P",
                (false, false) => "A",
            }),
            Point if Some(i) == second.map(|s| s + 1) && parts > 0 => {
                text.push_str(&format!(".{below:0parts$}"));
                while matches!(tokens.get(i + 1), Some(Digit(_))) {
                    i += 1;
                }
            }
            Literal(s) => text.push_str(s),
            Slash => text.push('/'),
            Point => text.push('.'),
            Comma => text.push(','),
            Digit(d) => text.push(*d as char),
            _ => {}
        }
        i += 1;
    }
    Some(text.trim().into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn show(code: &str, value: f64) -> String {
        Format::new(code).show(value, false)
    }

    #[test]
    fn numbers_as_shown() {
        for (code, value, expected) in [
            ("General", 0.1 + 0.2, "0.3"),
            ("General", 1234567.0, "1234567"),
            ("General", -2.5, "-2.5"),
            ("General", 1e-7, "1E-07"),
            ("General", 1.5e300, "1.5E+300"),
            ("0", 2.5, "3"),
            ("0.00", 2.675, "2.68"),
            ("0.00", 1.005, "1.01"),
            ("0.00", -0.001, "0.00"),
            ("#,##0.00", 1234567.891, "1,234,567.89"),
            ("#,##0", 999.5, "1,000"),
            ("#,##0", 0.0, "0"),
            ("#,##0,", 1234567.0, "1,235"),
            ("0.0%", 0.1234, "12.3%"),
            ("0.###", 1.5, "1.5"),
            ("0.###", 2.0, "2"),
            ("\"R$\" #,##0.00", 5.0, "R$ 5.00"),
            ("[$€-407] #,##0.00;[Red]-[$€-407] #,##0.00", -12.0, "-€ 12.00"),
            ("#,##0.00_);(#,##0.00)", -3.0, "(3.00)"),
            ("000-00-0000", 123456789.0, "123-45-6789"),
            ("00000", 42.0, "00042"),
            ("0.00E+00", 12345.0, "1.23E+04"),
            ("0.00E+00", 0.00012, "1.20E-04"),
            ("##0.0E+0", 12345.0, "12.3E+3"),
            ("# ?/?", 2.5, "2 1/2"),
            ("# ??/??", 0.34, "17/50"),
            ("?/?", 1.5, "3/2"),
            ("[>100]\"big\";\"small\"", 101.0, "big"),
            ("[>100]\"big\";\"small\"", 1.0, "small"),
            ("0;-0;\"none\"", 0.0, "none"),
            (";;;", 5.0, ""),
        ] {
            assert_eq!(show(code, value), expected, "{code} {value}");
        }
    }

    #[test]
    fn dates_as_shown() {
        for (code, value, expected) in [
            ("yyyy-mm-dd", 45366.0, "2024-03-15"),
            ("dd/mm/yyyy", 45366.0, "15/03/2024"),
            ("d.m.yy", 45366.0, "15.3.24"),
            ("yyyy\"年\"m\"月\"d\"日\"", 45366.0, "2024年3月15日"),
            ("d-mmm-yyyy", 45366.5, "2024-03-15"),
            ("dddd, mmmm d, yyyy h:mm", 45366.5, "2024-03-15 12:00"),
            ("h:mm AM/PM", 0.75, "6:00 PM"),
            ("hh:mm:ss", 0.5, "12:00:00"),
            ("mm:ss.0", 0.001, "01:26.4"),
            ("[h]:mm", 1.5, "36:00"),
            ("yyyy-mm-dd", 1.0, "1900-01-01"),
            ("yyyy-mm-dd", 60.0, "1900-02-29"),
            ("yyyy-mm-dd", 61.0, "1900-03-01"),
            ("yyyy-mm-dd", -1.0, "-1"),
            ("yyyy-mm-dd", 1e300, "1E+300"),
        ] {
            assert_eq!(show(code, value), expected, "{code} {value}");
        }
        assert_eq!(Format::new("yyyy-mm-dd").show(0.0, true), "1904-01-01");
    }

    #[test]
    fn any_format_ends_well() {
        let parts = [
            "0", "#", "?", "/", ".", ",", "%", "E+", "y", "m", "s", "[h]", "[", "\"", "\\", "_", "*", ";", "@", "é",
            "AM/PM", "General",
        ];
        let mut seed = 7u64;
        for _ in 0..20_000 {
            let mut code = String::new();
            for _ in 0..8 {
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                code.push_str(parts[(seed >> 33) as usize % parts.len()]);
            }
            let f = Format::new(&code);
            for v in [0.0, 1.5, -1234.567, 1e308, -1e308, 5e-324, 45366.3, f64::NAN, f64::INFINITY] {
                assert!(f.show(v, seed % 2 == 0).len() < 5000);
            }
        }
    }
}
