//! DER time encodings (BoringSSL pki/encode_values.cc): a POSIX time as a GeneralizedTime and back, and a
//! GeneralizedTime written as a GeneralizedTime or UTCTime value (RFC 5280 §4.1.2.5).

use super::parse_values::GeneralizedTime;
use super::posix_time::{Tm, posix_to_tm, tm_to_posix};

/// kGeneralizedTimeLength: YYYYMMDDHHMMSSZ.
pub const GENERALIZED_TIME_LENGTH: usize = 15;
/// kUTCTimeLength: YYMMDDHHMMSSZ.
pub const UTC_TIME_LENGTH: usize = 13;

fn write_four_digit(value: u16, out: &mut [u8]) -> bool {
    if value >= 10000 {
        return false;
    }
    for (i, divisor) in [1000, 100, 10, 1].into_iter().enumerate() {
        out[i] = b'0' + u8::try_from(value / divisor % 10).expect("a digit");
    }
    true
}

fn write_two_digit(value: u8, out: &mut [u8]) -> bool {
    if value >= 100 {
        return false;
    }
    out[0] = b'0' + value / 10;
    out[1] = b'0' + value % 10;
    true
}

/// EncodePosixTimeAsGeneralizedTime: None outside years 0000 to 9999.
pub fn encode_posix_time_as_generalized_time(posix_time: i64) -> Option<GeneralizedTime> {
    let tm = posix_to_tm(posix_time)?;
    let field = |v: i64| u8::try_from(v).expect("a calendar field below 256");
    Some(GeneralizedTime {
        year: u16::try_from(tm.tm_year + 1900).expect("a year from 0000 to 9999"),
        month: field(tm.tm_mon + 1),
        day: field(tm.tm_mday),
        hours: field(tm.tm_hour),
        minutes: field(tm.tm_min),
        seconds: field(tm.tm_sec),
    })
}

/// GeneralizedTimeToPosixTime: None for an invalid date or time. A leap second collapses to the second before
/// it, since POSIX time does not count leap seconds.
pub fn generalized_time_to_posix_time(generalized: &GeneralizedTime) -> Option<i64> {
    let mut tm = Tm {
        tm_year: i64::from(generalized.year) - 1900,
        tm_mon: i64::from(generalized.month) - 1,
        tm_mday: i64::from(generalized.day),
        tm_hour: i64::from(generalized.hours),
        tm_min: i64::from(generalized.minutes),
        tm_sec: i64::from(generalized.seconds),
    };
    if tm.tm_sec == 60 {
        tm.tm_sec = 59;
    }
    tm_to_posix(&tm)
}

/// EncodeGeneralizedTime: each field as decimal digits, unvalidated beyond fitting its width.
pub fn encode_generalized_time(time: &GeneralizedTime) -> Option<[u8; GENERALIZED_TIME_LENGTH]> {
    let mut out = [0; GENERALIZED_TIME_LENGTH];
    let written = write_four_digit(time.year, &mut out[0..4])
        && write_two_digit(time.month, &mut out[4..6])
        && write_two_digit(time.day, &mut out[6..8])
        && write_two_digit(time.hours, &mut out[8..10])
        && write_two_digit(time.minutes, &mut out[10..12])
        && write_two_digit(time.seconds, &mut out[12..14]);
    out[14] = b'Z';
    written.then_some(out)
}

/// EncodeUTCTime: as encode_generalized_time with a two-digit year, for years 1950 to 2049 only.
pub fn encode_utc_time(time: &GeneralizedTime) -> Option<[u8; UTC_TIME_LENGTH]> {
    if !time.in_utc_time_range() {
        return None;
    }
    let year = u8::try_from(time.year % 100).expect("two digits");
    let mut out = [0; UTC_TIME_LENGTH];
    let written = write_two_digit(year, &mut out[0..2])
        && write_two_digit(time.month, &mut out[2..4])
        && write_two_digit(time.day, &mut out[4..6])
        && write_two_digit(time.hours, &mut out[6..8])
        && write_two_digit(time.minutes, &mut out[8..10])
        && write_two_digit(time.seconds, &mut out[10..12]);
    out[12] = b'Z';
    written.then_some(out)
}

/// BoringSSL pki/encode_values_unittest.cc at b780f192, case for case.
#[cfg(test)]
mod tests {
    use super::*;

    fn time(year: u16, month: u8, day: u8, hours: u8, minutes: u8, seconds: u8) -> GeneralizedTime {
        GeneralizedTime {
            year,
            month,
            day,
            hours,
            minutes,
            seconds,
        }
    }

    #[test]
    fn encode_posix_time_as_generalized_time_test() {
        // Fri, 24 Jun 2016 17:04:54 GMT
        assert_eq!(
            encode_posix_time_as_generalized_time(1466787894),
            Some(time(2016, 6, 24, 17, 4, 54))
        );
    }

    #[test]
    fn generalized_time_to_posix_time_test() {
        assert_eq!(
            generalized_time_to_posix_time(&time(2016, 6, 24, 17, 4, 54)),
            Some(1466787894)
        );
    }

    #[test]
    fn generalized_time_to_posix_time_after_32_bit_posix_max_year() {
        let mut generalized_time = time(2039, 1, 1, 0, 0, 0);
        assert!(generalized_time_to_posix_time(&generalized_time).is_some());
        // An invalid day of the month fails.
        generalized_time.day = 0;
        assert_eq!(generalized_time_to_posix_time(&generalized_time), None);
    }

    #[test]
    fn encode_generalized_time_test() {
        // No component with a leading zero.
        let mut t = time(2014, 12, 18, 16, 12, 59);
        assert_eq!(
            encode_generalized_time(&t).as_ref().map(|o| &o[..]),
            Some(&b"20141218161259Z"[..])
        );
        // The bounds of each component: encoding checks only that a value fits.
        t = time(0, 0, 0, 0, 0, 0);
        assert_eq!(
            encode_generalized_time(&t).as_ref().map(|o| &o[..]),
            Some(&b"00000000000000Z"[..])
        );
        t = time(9999, 99, 99, 99, 99, 99);
        assert_eq!(
            encode_generalized_time(&t).as_ref().map(|o| &o[..]),
            Some(&b"99999999999999Z"[..])
        );
        t.year = 10000;
        assert_eq!(encode_generalized_time(&t), None);
        t.year = 2000;
        t.month = 100;
        assert_eq!(encode_generalized_time(&t), None);
    }

    #[test]
    fn encode_utc_time_test() {
        let utc = |t: &GeneralizedTime| {
            encode_utc_time(t).map(|o| String::from_utf8(o.to_vec()).unwrap())
        };
        let mut t = time(2014, 12, 18, 16, 12, 59);
        assert_eq!(utc(&t).as_deref(), Some("141218161259Z"));
        t.year = 2049;
        assert_eq!(utc(&t).as_deref(), Some("491218161259Z"));
        t.year = 2000;
        assert_eq!(utc(&t).as_deref(), Some("001218161259Z"));
        t.year = 1999;
        assert_eq!(utc(&t).as_deref(), Some("991218161259Z"));
        t.year = 1950;
        assert_eq!(utc(&t).as_deref(), Some("501218161259Z"));
        t.year = 2050;
        assert_eq!(utc(&t), None);
        t.year = 1949;
        assert_eq!(utc(&t), None);
        // The bounds of each component: encoding checks only that a value fits.
        t = time(2000, 0, 0, 0, 0, 0);
        assert_eq!(utc(&t).as_deref(), Some("000000000000Z"));
        t = time(1999, 99, 99, 99, 99, 99);
        assert_eq!(utc(&t).as_deref(), Some("999999999999Z"));
        t.year = 2000;
        t.month = 100;
        assert_eq!(utc(&t), None);
    }
}
