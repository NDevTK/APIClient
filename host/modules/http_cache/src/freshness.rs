//! RFC 9111 §4.2 Freshness as the followed Chromium computes it (net/http/http_response_headers.cc at
//! 155.0.8059.84: GetFreshnessLifetimes, GetCurrentAge and RequiresValidation). Times are microseconds since
//! the epoch and durations microseconds; `i64::MAX` is base::TimeDelta::Max(), a lifetime that never ends.

use crate::date::http_date;
use crate::fields::{Field, first, has_value, values};

/// A response's freshness lifetime and the stale-while-revalidate window after it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lifetimes {
    pub freshness: i64,
    pub staleness: i64,
}

/// What reusing a stored response needs (net::ValidationType).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Validation {
    None,
    Asynchronous,
    Synchronous,
}

const SECOND: i64 = 1_000_000;

/// HttpResponseHeaders::ParseSeconds: 1*DIGIT between spaces, saturating.
fn seconds(v: &[u8]) -> Option<i64> {
    let start = v.iter().position(|&b| b != b' ').unwrap_or(v.len());
    let end = v.iter().rposition(|&b| b != b' ').map_or(start, |e| e + 1);
    let d = &v[start..end];
    if d.is_empty() || !d.iter().all(u8::is_ascii_digit) {
        return None;
    }
    let s = d.iter().try_fold(0i64, |a, &b| {
        a.checked_mul(10)?.checked_add(i64::from(b - b'0'))
    });
    Some(s.map_or(i64::MAX, |s| s.saturating_mul(SECOND)))
}

/// The first `prefix` directive of Cache-Control whose rest parses as seconds.
fn directive_seconds(h: &[Field], prefix: &str) -> Option<i64> {
    values(h, "cache-control").into_iter().find_map(|v| {
        let p = prefix.as_bytes();
        (v.len() >= p.len() && v[..p.len()].eq_ignore_ascii_case(p))
            .then(|| seconds(&v[p.len()..]))?
    })
}

/// GetTimeValuedHeader: the first value of `name` as an HTTP-date, with `Expires: 0` the earliest time.
fn time_valued(h: &[Field], name: &str, now: i64) -> Option<i64> {
    let v = first(h, name)?;
    if name == "expires" && v == b"0" {
        return Some(i64::MIN);
    }
    http_date(v, now)
}

/// GetFreshnessLifetimes for a response of `status` with fields `h`, received at `response_time`.
pub fn lifetimes(status: u16, h: &[Field], response_time: i64) -> Lifetimes {
    let zero = Lifetimes {
        freshness: 0,
        staleness: 0,
    };
    // HasCacheRestriction, then `Pragma: no-cache` (Chromium's kCacheControlImmutable, which would let
    // `immutable` override it, is disabled by default).
    if has_value(h, "cache-control", "no-cache") || has_value(h, "cache-control", "no-store") {
        return zero;
    }
    if has_value(h, "pragma", "no-cache") {
        return zero;
    }
    let must_revalidate = has_value(h, "cache-control", "must-revalidate");
    let staleness = if must_revalidate {
        0
    } else {
        directive_seconds(h, "stale-while-revalidate=").unwrap_or(0)
    };
    if let Some(max_age) = directive_seconds(h, "max-age=") {
        return Lifetimes {
            freshness: max_age,
            staleness,
        };
    }
    let date = time_valued(h, "date", response_time).unwrap_or(response_time);
    if let Some(expires) = time_valued(h, "expires", response_time) {
        return Lifetimes {
            freshness: if expires > date { expires - date } else { 0 },
            staleness,
        };
    }
    if matches!(status, 200 | 203 | 206) && !must_revalidate {
        if let Some(lm) = time_valued(h, "last-modified", response_time).filter(|&lm| lm <= date) {
            return Lifetimes {
                freshness: (date - lm) / 10,
                staleness,
            };
        }
    }
    if matches!(status, 300 | 301 | 308 | 410) {
        return Lifetimes {
            freshness: i64::MAX,
            staleness: 0,
        };
    }
    Lifetimes {
        freshness: 0,
        staleness,
    }
}

/// GetAgeValue: the first `Age` as non-negative decimal seconds, saturating at u32::MAX.
fn age_value(h: &[Field]) -> Option<i64> {
    let v = first(h, "age")?;
    if v.is_empty() || !v.iter().all(u8::is_ascii_digit) {
        return None;
    }
    let s = v.iter().try_fold(0u32, |a, &b| {
        a.checked_mul(10)?.checked_add(u32::from(b - b'0'))
    });
    Some(i64::from(s.unwrap_or(u32::MAX)) * SECOND)
}

/// GetCurrentAge: RFC 9111 §4.2.3 Calculating Age.
pub fn current_age(h: &[Field], request_time: i64, response_time: i64, now: i64) -> i64 {
    let date = time_valued(h, "date", response_time).unwrap_or(response_time);
    let age = age_value(h).unwrap_or(0);
    let apparent = response_time.saturating_sub(date).max(0);
    let corrected_age = age.saturating_add(response_time - request_time);
    let corrected_initial = apparent.max(corrected_age);
    corrected_initial.saturating_add(now - response_time)
}

/// RequiresValidation for a stored response.
pub fn requires_validation(
    status: u16,
    h: &[Field],
    request_time: i64,
    response_time: i64,
    now: i64,
) -> Validation {
    let l = lifetimes(status, h, response_time);
    if l.freshness == 0 && l.staleness == 0 {
        return Validation::Synchronous;
    }
    let age = current_age(h, request_time, response_time, now);
    if l.freshness > age {
        Validation::None
    } else if l.freshness.saturating_add(l.staleness) > age {
        Validation::Asynchronous
    } else {
        Validation::Synchronous
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn h(list: &[(&str, &str)]) -> Vec<Field> {
        list.iter()
            .map(|(n, v)| (n.as_bytes().to_vec(), v.as_bytes().to_vec()))
            .collect()
    }

    #[test]
    fn chromium_lifetimes() {
        let t = 1_795_900_000 * SECOND;
        let l = |s, list: &[(&str, &str)]| lifetimes(s, &h(list), t);
        assert_eq!(
            l(
                200,
                &[("Cache-Control", "max-age=60, stale-while-revalidate=5")]
            ),
            Lifetimes {
                freshness: 60 * SECOND,
                staleness: 5 * SECOND
            }
        );
        assert_eq!(
            l(
                200,
                &[(
                    "Cache-Control",
                    "max-age=60, must-revalidate, stale-while-revalidate=5"
                )]
            )
            .staleness,
            0
        );
        assert_eq!(
            l(200, &[("Cache-Control", "max-age=60, no-cache")]).freshness,
            0
        );
        assert_eq!(
            l(200, &[("Cache-Control", "max-age=60, no-cache=\"x\"")]).freshness,
            60 * SECOND
        );
        assert_eq!(
            l(
                200,
                &[("Cache-Control", "max-age=60"), ("Pragma", "no-cache")]
            )
            .freshness,
            0
        );
        assert_eq!(l(200, &[("Expires", "0")]).freshness, 0);
        assert_eq!(l(301, &[]).freshness, i64::MAX);
        assert_eq!(l(302, &[]).freshness, 0);
        // A tenth of the interval since Last-Modified, from Date.
        assert_eq!(
            l(
                200,
                &[
                    ("Date", "Sun, 06 Nov 1994 08:49:37 GMT"),
                    ("Last-Modified", "Sun, 06 Nov 1994 08:48:37 GMT")
                ]
            )
            .freshness,
            6 * SECOND
        );
        assert_eq!(
            requires_validation(
                200,
                &h(&[("Cache-Control", "max-age=60")]),
                t,
                t,
                t + 59 * SECOND
            ),
            Validation::None
        );
        assert_eq!(
            requires_validation(
                200,
                &h(&[("Cache-Control", "max-age=60")]),
                t,
                t,
                t + 60 * SECOND
            ),
            Validation::Synchronous
        );
        assert_eq!(
            requires_validation(
                200,
                &h(&[("Cache-Control", "max-age=60"), ("Age", "30")]),
                t,
                t,
                t + 31 * SECOND
            ),
            Validation::Synchronous
        );
    }
}
