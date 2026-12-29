//! Dates as text: `2026-12-14`, or `2026-12-14T09:30:00Z` with a time in UTC.

use std::time::{SystemTime, UNIX_EPOCH};

fn days(year: i64, month: i64) -> i64 {
    match month {
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Whether this is a day that there was or will be, with a time behind it or without.
pub fn good(t: &str) -> bool {
    let b = t.as_bytes();
    let form: &[u8] = if b.len() == 10 { b"0000-00-00" } else { b"0000-00-00T00:00:00Z" };
    if b.len() != form.len() || !b.iter().zip(form).all(|(c, f)| if *f == b'0' { c.is_ascii_digit() } else { c == f }) {
        return false;
    }
    let n = |a: usize, e: usize| b[a..e].iter().fold(0, |v, c| v * 10 + i64::from(c - b'0'));
    let (y, m, d) = (n(0, 4), n(5, 7), n(8, 10));
    (1..=12).contains(&m) && (1..=days(y, m)).contains(&d) && (b.len() == 10 || (n(11, 13) < 24 && n(14, 16) < 60 && n(17, 19) < 60))
}

fn write(secs: i64) -> String {
    let (mut day, s) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    let mut y = 1970;
    loop {
        let len = 337 + days(y, 2);
        if day < len {
            break;
        }
        (day, y) = (day - len, y + 1);
    }
    let mut m = 1;
    while day >= days(y, m) {
        day -= days(y, m);
        m += 1;
    }
    format!("{y:04}-{m:02}-{:02}T{:02}:{:02}:{:02}Z", day + 1, s / 3600, s / 60 % 60, s % 60)
}

/// This second, in UTC.
pub fn now() -> String {
    write(SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_that_are_and_are_not() {
        for t in ["2026-12-14", "2024-02-29", "2000-02-29", "2026-12-14T09:30:00Z"] {
            assert!(good(t), "{t}");
        }
        for t in ["", "2026-13-01", "2026-02-29", "1900-02-29", "2026-12-00", "14.12.2026", "2026-12-14T24:00:00Z", "2026-12-14 09:30:00", "2026-12-14T09:30:00", "٢٠٢٦-12"] {
            assert!(!good(t), "{t}");
        }
    }

    /// Against `date -u -d @N`.
    #[test]
    fn seconds_become_dates() {
        assert_eq!(write(0), "1970-01-01T00:00:00Z");
        assert_eq!(write(951_782_400), "2000-02-29T00:00:00Z");
        assert_eq!(write(1_797_238_800), "2026-12-14T09:00:00Z");
        assert_eq!(write(1_767_225_599), "2025-12-31T23:59:59Z");
        assert!(good(&now()) && now().as_str() > "2026-12-13");
    }
}
