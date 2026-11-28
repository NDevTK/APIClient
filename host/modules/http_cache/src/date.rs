//! RFC 9110 §5.6.7 Date/Time Formats: an HTTP-date in any of its three forms, matched case-insensitively as
//! RFC 9111 §4.2 Freshness asks of a cache recipient, as microseconds since the epoch.
//!
//! Named residual. Not covered: the wider grammar of the followed Chromium's Time::FromUTCString
//! (base/third_party/nspr/prtime.cc's PR_ParseTimeString), which also reads numeric zones, missing seconds and
//! other orders. Next diff: a port of PR_ParseTimeString in place of this parser. Its absence shows as a
//! response whose Date, Expires or Last-Modified Chrome reads taking this cache's no-date arm instead.

const MONTHS: [&[u8]; 12] = [
    b"jan", b"feb", b"mar", b"apr", b"may", b"jun", b"jul", b"aug", b"sep", b"oct", b"nov", b"dec",
];
const DAYS: [&[u8]; 7] = [b"mon", b"tue", b"wed", b"thu", b"fri", b"sat", b"sun"];
const DAYS_LONG: [&[u8]; 7] = [
    b"monday",
    b"tuesday",
    b"wednesday",
    b"thursday",
    b"friday",
    b"saturday",
    b"sunday",
];

fn digits(b: &[u8]) -> Option<u32> {
    (!b.is_empty() && b.iter().all(u8::is_ascii_digit))
        .then(|| b.iter().fold(0, |v, d| v * 10 + u32::from(d - b'0')))
}

fn month(b: &[u8]) -> Option<u32> {
    MONTHS
        .iter()
        .position(|m| b.eq_ignore_ascii_case(m))
        .map(|i| i as u32 + 1)
}

/// `hour ":" minute ":" second`, each 2DIGIT, second up to 60 (a leap second).
fn time_of_day(b: &[u8]) -> Option<u32> {
    if b.len() != 8 || b[2] != b':' || b[5] != b':' {
        return None;
    }
    let (h, m, s) = (digits(&b[0..2])?, digits(&b[3..5])?, digits(&b[6..8])?);
    (h <= 23 && m <= 59 && s <= 60).then_some(h * 3600 + m * 60 + s)
}

/// Days from 1970-01-01 to the proleptic Gregorian date y-m-d (Howard Hinnant's days_from_civil).
fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = i64::from((m + 9) % 12);
    let doy = (153 * mp + 2) / 5 + i64::from(d) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn instant(year: i64, month: u32, day: u32, seconds: u32) -> Option<i64> {
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let len = [
        31,
        if leap { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    if day == 0 || day > len[month as usize - 1] {
        return None;
    }
    Some((days_from_civil(year, month, day) * 86400 + i64::from(seconds)) * 1_000_000)
}

/// The HTTP-date `v` as microseconds since the epoch, or None where it is none of the three forms. `now` (in
/// the same unit) decides an rfc850-date's century.
pub fn http_date(v: &[u8], now: i64) -> Option<i64> {
    let parts: Vec<&[u8]> = v.split(|&b| b == b' ').collect();
    let gmt = |b: &[u8]| b.eq_ignore_ascii_case(b"GMT");
    match parts.as_slice() {
        // IMF-fixdate: day-name "," SP day SP month SP year SP time-of-day SP GMT.
        [name, day, mon, year, time, zone]
            if name.len() == 4
                && name[3] == b','
                && DAYS.iter().any(|d| name[..3].eq_ignore_ascii_case(d))
                && day.len() == 2
                && year.len() == 4
                && gmt(zone) =>
        {
            instant(
                i64::from(digits(year)?),
                month(mon)?,
                digits(day)?,
                time_of_day(time)?,
            )
        }
        // rfc850-date: day-name-l "," SP day "-" month "-" 2DIGIT SP time-of-day SP GMT.
        [name, date, time, zone]
            if name.last() == Some(&b',')
                && DAYS_LONG
                    .iter()
                    .any(|d| name[..name.len() - 1].eq_ignore_ascii_case(d))
                && gmt(zone) =>
        {
            let d: Vec<&[u8]> = date.split(|&b| b == b'-').collect();
            let [day, mon, yy] = d.as_slice() else {
                return None;
            };
            if day.len() != 2 || yy.len() != 2 {
                return None;
            }
            let (day, mon, yy, secs) = (
                digits(day)?,
                month(mon)?,
                i64::from(digits(yy)?),
                time_of_day(time)?,
            );
            // A year more than 50 years in the future is the most recent past year with the same two digits.
            let this_year = 1970 + now.div_euclid(31_556_952_000_000);
            let mut year = this_year - this_year.rem_euclid(100) + yy;
            if year > this_year + 50 {
                year -= 100;
            }
            instant(year, mon, day, secs)
        }
        // asctime-date: day-name SP month SP ( 2DIGIT / ( SP 1DIGIT )) SP time-of-day SP year.
        [name, mon, rest @ ..]
            if name.len() == 3 && DAYS.iter().any(|d| name.eq_ignore_ascii_case(d)) =>
        {
            let (day, time, year) = match rest {
                [day, time, year] if day.len() == 2 => (*day, *time, *year),
                [empty, day, time, year] if empty.is_empty() && day.len() == 1 => {
                    (*day, *time, *year)
                }
                _ => return None,
            };
            if year.len() != 4 {
                return None;
            }
            instant(
                i64::from(digits(year)?),
                month(mon)?,
                digits(day)?,
                time_of_day(time)?,
            )
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_forms() {
        let now = 1_795_900_000 * 1_000_000;
        let t = Some(784_111_777 * 1_000_000);
        assert_eq!(http_date(b"Sun, 06 Nov 1994 08:49:37 GMT", now), t);
        assert_eq!(http_date(b"sun, 06 nov 1994 08:49:37 gmt", now), t);
        assert_eq!(http_date(b"Sunday, 06-Nov-94 08:49:37 GMT", now), t);
        assert_eq!(http_date(b"Sun Nov  6 08:49:37 1994", now), t);
        assert_eq!(http_date(b"Sun, 06 Nov 1994 08:49:37 PST", now), None);
        assert_eq!(http_date(b"Sun, 31 Feb 1994 08:49:37 GMT", now), None);
        assert_eq!(http_date(b"0", now), None);
    }
}
