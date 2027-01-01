//! Dates in UTC, from seconds since 1970.

/// `2027-01-31`
pub fn date(seconds: u64) -> String {
    let z = (seconds / 86400) as i64 + 719_468;
    let era = z / 146_097;
    let doe = z % 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    format!("{:04}-{m:02}-{d:02}", yoe + era * 400 + i64::from(m <= 2))
}

/// The first second of `2027-01-31`, or of `2027-01`, or of `2027`.
pub fn parse(s: &str) -> Option<u64> {
    let mut parts = s.split('-');
    let mut next = |digits: usize| -> Option<Option<i64>> {
        let Some(p) = parts.next() else { return Some(None) };
        (p.len() == digits && p.bytes().all(|b| b.is_ascii_digit())).then(|| p.parse().ok())
    };
    let y = next(4)??;
    let m = next(2)?.unwrap_or(1);
    let d = next(2)?.unwrap_or(1);
    if parts.next().is_some() || !(1970..=9999).contains(&y) || !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let yy = if m <= 2 { y - 1 } else { y };
    let yoe = yy % 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let days = yy / 400 * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468;
    let seconds = days as u64 * 86400;
    // Rejects days that do not exist, such as February 30.
    (date(seconds) == format!("{y:04}-{m:02}-{d:02}")).then_some(seconds)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_day_round_trips() {
        for day in 0..80_000u64 {
            assert_eq!(parse(&date(day * 86400 + 5)), Some(day * 86400));
        }
        assert_eq!(date(1_798_761_600), "2027-01-01");
        assert_eq!(parse("2027"), parse("2027-01-01"));
        for bad in ["2027-02-30", "27-1-1", "2027-13", "", "2027-01-01-01", "+027"] {
            assert_eq!(parse(bad), None, "{bad}");
        }
    }
}
