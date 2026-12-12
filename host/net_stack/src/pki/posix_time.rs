//! POSIX time to and from a UTC calendar time (BoringSSL crypto/asn1/posix_time.cc), with no time zone other
//! than UTC and no leap seconds: OPENSSL_posix_to_tm and OPENSSL_tm_to_posix, the two conversions
//! pki/encode_values calls, over years 0000 to 9999. The day arithmetic is Howard Hinnant's civil-date
//! algorithms (howardhinnant.github.io/date_algorithms.html), as BoringSSL's is.

const SECS_PER_HOUR: i64 = 60 * 60;
const SECS_PER_DAY: i64 = 24 * SECS_PER_HOUR;

/// 0000-01-01 00:00:00 UTC.
pub const MIN_POSIX_TIME: i64 = -62167219200;
/// 9999-12-31 23:59:59 UTC.
pub const MAX_POSIX_TIME: i64 = 253402300799;

/// The fields of a C `struct tm` the conversions read and write: years since 1900, months from 0.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tm {
    pub tm_year: i64,
    pub tm_mon: i64,
    pub tm_mday: i64,
    pub tm_hour: i64,
    pub tm_min: i64,
    pub tm_sec: i64,
}

/// is_valid_date: a day of the month in years 0000 to 9999, February 29 only in a Gregorian leap year.
fn is_valid_date(year: i64, month: i64, day: i64) -> bool {
    if day < 1 || month < 1 || !(0..=9999).contains(&year) {
        return false;
    }
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => day <= 31,
        4 | 6 | 9 | 11 => day <= 30,
        2 if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 => day <= 29,
        2 => day <= 28,
        _ => false,
    }
}

/// is_valid_time: a second of 60 is refused, since POSIX time does not count leap seconds.
fn is_valid_time(hours: i64, minutes: i64, seconds: i64) -> bool {
    (0..=23).contains(&hours) && (0..=59).contains(&minutes) && (0..=59).contains(&seconds)
}

fn posix_time_from_utc(
    mut year: i64,
    month: i64,
    day: i64,
    hours: i64,
    minutes: i64,
    seconds: i64,
) -> Option<i64> {
    if !is_valid_date(year, month, day) || !is_valid_time(hours, minutes, seconds) {
        return None;
    }
    if month <= 2 {
        // Years start on March 1, so a leap day ends its year.
        year -= 1;
    }
    debug_assert!(
        (-1..=9999).contains(&year),
        "a valid date's March-based year"
    );
    let era = (if year >= 0 { year } else { year - 399 }) / 400;
    let year_of_era = year - era * 400;
    let day_of_year = (153 * (if month > 2 { month - 3 } else { month + 9 }) + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    let posix_days = era * 146097 + day_of_era - 719468;
    Some(posix_days * SECS_PER_DAY + hours * SECS_PER_HOUR + minutes * 60 + seconds)
}

/// utc_from_posix_time: (year, month, day, hours, minutes, seconds), months from 1.
fn utc_from_posix_time(time: i64) -> Option<(i64, i64, i64, i64, i64, i64)> {
    if !(MIN_POSIX_TIME..=MAX_POSIX_TIME).contains(&time) {
        return None;
    }
    let mut days = time / SECS_PER_DAY;
    let mut leftover_seconds = time % SECS_PER_DAY;
    if leftover_seconds < 0 {
        days -= 1;
        leftover_seconds += SECS_PER_DAY;
    }
    // Shift to the epoch of March 1, 0000.
    days += 719468;
    debug_assert!((-61..=3652364).contains(&days), "a valid time's day count");
    let era = (if days > 0 { days } else { days - 146096 }) / 146097;
    let day_of_era = days - era * 146097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36524 - day_of_era / 146096) / 365;
    // The year starting on March 1.
    let mut year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_of_year = (5 * day_of_year + 2) / 153;
    let month = if month_of_year < 10 {
        month_of_year + 3
    } else {
        month_of_year - 9
    };
    if month <= 2 {
        // Back to years starting on January 1.
        year += 1;
    }
    let day = day_of_year - (153 * month_of_year + 2) / 5 + 1;
    let hours = leftover_seconds / SECS_PER_HOUR;
    leftover_seconds %= SECS_PER_HOUR;
    Some((
        year,
        month,
        day,
        hours,
        leftover_seconds / 60,
        leftover_seconds % 60,
    ))
}

/// OPENSSL_tm_to_posix: None for a field out of range or a date outside years 0000 to 9999.
pub fn tm_to_posix(tm: &Tm) -> Option<i64> {
    posix_time_from_utc(
        tm.tm_year + 1900,
        tm.tm_mon + 1,
        tm.tm_mday,
        tm.tm_hour,
        tm.tm_min,
        tm.tm_sec,
    )
}

/// OPENSSL_posix_to_tm: None for a time outside years 0000 to 9999.
pub fn posix_to_tm(time: i64) -> Option<Tm> {
    let (year, month, day, hours, minutes, seconds) = utc_from_posix_time(time)?;
    Some(Tm {
        tm_year: year - 1900,
        tm_mon: month - 1,
        tm_mday: day,
        tm_hour: hours,
        tm_min: minutes,
        tm_sec: seconds,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The range's ends convert both ways, and one second past either is refused.
    #[test]
    fn bounds() {
        let min = posix_to_tm(MIN_POSIX_TIME).expect("0000-01-01");
        assert_eq!((min.tm_year, min.tm_mon, min.tm_mday), (-1900, 0, 1));
        assert_eq!(tm_to_posix(&min), Some(MIN_POSIX_TIME));
        let max = posix_to_tm(MAX_POSIX_TIME).expect("9999-12-31");
        assert_eq!(
            (
                max.tm_year,
                max.tm_mon,
                max.tm_mday,
                max.tm_hour,
                max.tm_min,
                max.tm_sec
            ),
            (8099, 11, 31, 23, 59, 59)
        );
        assert_eq!(tm_to_posix(&max), Some(MAX_POSIX_TIME));
        assert_eq!(posix_to_tm(MIN_POSIX_TIME - 1), None);
        assert_eq!(posix_to_tm(MAX_POSIX_TIME + 1), None);
    }

    /// The epoch, a leap day, and the fields each conversion refuses.
    #[test]
    fn dates() {
        assert_eq!(
            posix_to_tm(0),
            Some(Tm {
                tm_year: 70,
                tm_mday: 1,
                ..Tm::default()
            })
        );
        let leap_day = Tm {
            tm_year: 100,
            tm_mon: 1,
            tm_mday: 29,
            ..Tm::default()
        };
        assert_eq!(tm_to_posix(&leap_day), Some(951782400));
        assert_eq!(posix_to_tm(951782400), Some(leap_day));
        assert_eq!(
            tm_to_posix(&Tm {
                tm_year: 101,
                ..leap_day
            }),
            None
        );
        assert_eq!(
            tm_to_posix(&Tm {
                tm_year: 200,
                ..leap_day
            }),
            None
        );
        assert_eq!(
            tm_to_posix(&Tm {
                tm_sec: 60,
                ..leap_day
            }),
            None
        );
        assert_eq!(
            tm_to_posix(&Tm {
                tm_mon: 12,
                ..leap_day
            }),
            None
        );
        assert_eq!(
            tm_to_posix(&Tm {
                tm_mday: 0,
                ..leap_day
            }),
            None
        );
    }

    /// Every day's first and last second over the whole range converts back to itself.
    #[test]
    fn round_trip() {
        let mut time = MIN_POSIX_TIME;
        while time <= MAX_POSIX_TIME {
            for t in [time, time + SECS_PER_DAY - 1] {
                assert_eq!(tm_to_posix(&posix_to_tm(t).expect("in range")), Some(t));
            }
            time += SECS_PER_DAY;
        }
    }
}
