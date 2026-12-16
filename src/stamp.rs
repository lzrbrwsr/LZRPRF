// VISIBILITY: LZRPRF-OPEN-SOURCE
//! The UTC stamp every log line begins with: ISO-8601 to the millisecond, `2026-12-02T01:51:27.482Z`. UTC, so that the
//! order of the text is the order of time; read from the system clock and turned into a date here, so
//! no process and no library is needed for it.

use std::time::{SystemTime, UNIX_EPOCH};

/// Now, as the stamp.
pub fn utc_now() -> String {
    let since = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    stamp_of(since.as_millis() as i64)
}

/// The stamp of a moment given in milliseconds since 1970-01-01T00:00:00Z.
pub fn stamp_of(millis: i64) -> String {
    let (days, of_day) = (millis.div_euclid(86_400_000), millis.rem_euclid(86_400_000));
    let (year, month, day) = civil(days);
    let (hour, minute, second, milli) = (of_day / 3_600_000, of_day / 60_000 % 60, of_day / 1000 % 60, of_day % 1000);
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}.{milli:03}Z")
}

/// The proleptic Gregorian date of a day counted from 1970-01-01: Howard Hinnant's days_from_civil,
/// turned round, which counts in eras of 400 years so that it holds without a table.
fn civil(days: i64) -> (i64, i64, i64) {
    let shifted = days + 719_468;    // from 0000-03-01, so that the leap day ends a year
    let era = shifted.div_euclid(146_097);
    let of_era = shifted.rem_euclid(146_097);
    let year_of_era = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_from_march = (5 * of_year + 2) / 153;
    let day = of_year - (153 * month_from_march + 2) / 5 + 1;
    let month = if month_from_march < 10 { month_from_march + 3 } else { month_from_march - 9 };
    (year_of_era + era * 400 + i64::from(month <= 2), month, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_moments_are_stamped_as_the_calendar_has_them() {
        assert_eq!(stamp_of(0), "1970-01-01T00:00:00.000Z");
        assert_eq!(stamp_of(951_782_400_000), "2000-02-29T00:00:00.000Z", "a leap day of a year divisible by 400");
        assert_eq!(stamp_of(951_868_799_999), "2000-02-29T23:59:59.999Z");
        assert_eq!(stamp_of(4_107_542_400_000), "2100-03-01T00:00:00.000Z", "2100 has no 29 February");
        assert_eq!(stamp_of(1_795_225_887_482), "2026-11-21T01:51:27.482Z");
        assert_eq!(stamp_of(-1), "1969-12-31T23:59:59.999Z");
    }

    #[test]
    fn now_has_the_shape_the_log_format_holds() {
        let now = utc_now();
        assert_eq!(now.len(), 24, "{now}");
        assert!(now.ends_with('Z') && now.as_bytes()[10] == b'T' && now.starts_with("20"), "{now}");
    }
}
