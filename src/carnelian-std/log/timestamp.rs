//! The UTC date and time of a log entry.

use std::time::{SystemTime, UNIX_EPOCH};

/// Writes a point in time to the millisecond, including dates before 1970.
pub(super) fn utc(time: SystemTime) -> String {
    let nanos = match time.duration_since(UNIX_EPOCH) {
        Ok(after) => after.as_nanos() as i128,
        Err(before) => -(before.duration().as_nanos() as i128),
    };
    let millis = nanos.div_euclid(1_000_000);
    let (year, month, day) = date(millis.div_euclid(86_400_000) as i64);

    let clock = millis.rem_euclid(86_400_000);
    let hour = clock / 3_600_000;
    let minute = clock / 60_000 % 60;
    let second = clock / 1000 % 60;
    let ms = clock % 1000;
    format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02}.{ms:03}Z")
}

/// The Gregorian date a given number of days from 1970-01-01.
fn date(days: i64) -> (i64, i64, i64) {
    // The year and the day within it, beginning with 0001-01-01.
    let days = days + 719_162;
    let mut year = 1 + days.div_euclid(146_097) * 400;
    let mut day = days.rem_euclid(146_097);
    for (years, length, limit) in [(100, 36_524, 3), (4, 1461, 24), (1, 365, 3)] {
        let whole = (day / length).min(limit);
        year += whole * years;
        day -= whole * length;
    }

    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let february = if leap { 29 } else { 28 };
    let mut month = 1;
    for length in [31, february, 31, 30, 31, 30, 31, 31, 30, 31, 30] {
        if day < length {
            break;
        }
        day -= length;
        month += 1;
    }
    (year, month, day + 1)
}
