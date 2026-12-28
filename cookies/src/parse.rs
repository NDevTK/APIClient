//! RFC 6265bis-22 §5.6 The Set-Cookie Header Field: a set-cookie-string parsed into a cookie-name, a
//! cookie-value and a cookie-attribute-list, and §5.1.1 Dates for the Expires attribute.

/// §5.5 Cookie Lifetime Limits: the recommended 400 days, in seconds.
pub(crate) const AGE_LIMIT: i64 = 34_560_000;

/// §5.6.7 The SameSite Attribute's enforcement, and §5.7 step 17's same-site-flag.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SameSite {
    Default,
    None,
    Strict,
    Lax,
}

/// Which of a domain's cookies go first where it has too many: the attribute `Priority`, which Chrome has and the draft has not.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Priority {
    Low,
    #[default]
    Medium,
    High,
}

/// §5.6's cookie-attribute-list, as §5.7 reads it: the last value of each attribute its steps ask for.
#[derive(Debug, Default)]
pub(crate) struct Attributes {
    /// §5.7 step 6: the expiry-time of the last Max-Age, else of the last Expires.
    pub max_age: Option<i64>,
    pub expires: Option<i64>,
    /// §5.6.3's cookie-domain of the last Domain attribute.
    pub domain: Option<Vec<u8>>,
    /// §5.6.4's cookie-path of the last Path attribute; None inside it is the default-path.
    pub path: Option<Option<Vec<u8>>>,
    pub secure: bool,
    pub http_only: bool,
    /// CHIPS §2.1 The Partitioned attribute.
    pub partitioned: bool,
    /// §5.6.7's enforcement of the last SameSite attribute.
    pub same_site: Option<SameSite>,
    pub priority: Priority,
}

/// A set-cookie-string as §5.6 leaves it, for §5.7 to receive.
#[derive(Debug)]
pub(crate) struct Parsed<'s> {
    pub name: &'s [u8],
    pub value: &'s [u8],
    pub attrs: Attributes,
}

/// §5.6 step 1's CTL characters, which exclude HTAB.
fn has_ctl(s: &[u8]) -> bool {
    s.iter()
        .any(|&b| b <= 0x08 || (0x0a..=0x1f).contains(&b) || b == 0x7f)
}

/// WSP (RFC 5234 Appendix B.1): SP or HTAB.
fn trim_wsp(mut s: &[u8]) -> &[u8] {
    while let [b' ' | b'\t', rest @ ..] = s {
        s = rest;
    }
    while let [rest @ .., b' ' | b'\t'] = s {
        s = rest;
    }
    s
}

fn split_once(s: &[u8], c: u8) -> Option<(&[u8], &[u8])> {
    s.iter()
        .position(|&b| b == c)
        .map(|i| (&s[..i], &s[i + 1..]))
}

/// §5.6's two algorithms over `s`, with `now` for Max-Age (§5.6.2 step 7). None is "ignore the
/// set-cookie-string entirely".
pub(crate) fn set_cookie_string(s: &[u8], now: i64) -> Option<Parsed<'_>> {
    // Step 1.
    if has_ctl(s) {
        return None;
    }
    // Step 2.
    let (pair, mut unparsed) = match s.iter().position(|&b| b == b';') {
        Some(i) => (&s[..i], &s[i..]),
        None => (s, &s[s.len()..]),
    };
    // Steps 3 and 4.
    let (name, value) = match split_once(pair, b'=') {
        Some((n, v)) => (trim_wsp(n), trim_wsp(v)),
        None => (&pair[..0], trim_wsp(pair)),
    };
    // Step 5, and a tab inside of either, which the draft lets be and Chrome 159 does not (renderer/web/tests/cases/cookie.js).
    if name.len() + value.len() > 4096 || name.contains(&b'\t') || value.contains(&b'\t') {
        return None;
    }
    let mut attrs = Attributes::default();
    // The unparsed-attributes: each pass of steps 1 to 8 consumes one cookie-av.
    while let [b';', rest @ ..] = unparsed {
        let (av, remaining) = match rest.iter().position(|&b| b == b';') {
            Some(i) => (&rest[..i], &rest[i..]),
            None => (rest, &rest[rest.len()..]),
        };
        unparsed = remaining;
        let (an, avalue) = match split_once(av, b'=') {
            Some((n, v)) => (trim_wsp(n), trim_wsp(v)),
            None => (trim_wsp(av), &av[..0]),
        };
        // Step 6.
        if avalue.len() > 1024 {
            continue;
        }
        attribute(&mut attrs, an, avalue, now);
    }
    Some(Parsed { name, value, attrs })
}

/// §5.6.1 to §5.6.7: one cookie-av into the list; an unrecognized attribute-name is ignored.
fn attribute(a: &mut Attributes, name: &[u8], value: &[u8], now: i64) {
    let is = |s: &str| name.eq_ignore_ascii_case(s.as_bytes());
    if is("expires") {
        // §5.6.1 The Expires Attribute; step 5's earliest-date replacement is a MAY this agent does not take.
        if let Some(t) = cookie_date(value) {
            a.expires = Some(t.min(now.saturating_add(AGE_LIMIT)));
        }
    } else if is("max-age") {
        // §5.6.2 The Max-Age Attribute.
        let digits = value.strip_prefix(b"-").unwrap_or(value);
        if digits.is_empty() || !digits.iter().all(u8::is_ascii_digit) {
            return;
        }
        // A delta beyond i64 is past the age limit either way.
        let magnitude: i64 = std::str::from_utf8(digits)
            .ok()
            .and_then(|d| d.parse().ok())
            .unwrap_or(i64::MAX);
        let delta = if value[0] == b'-' {
            -magnitude
        } else {
            magnitude.min(AGE_LIMIT)
        };
        a.max_age = Some(if delta <= 0 {
            i64::MIN
        } else {
            now.saturating_add(delta)
        });
    } else if is("domain") {
        // §5.6.3 The Domain Attribute.
        let d = value.strip_prefix(b".").unwrap_or(value);
        a.domain = Some(d.to_ascii_lowercase());
    } else if is("path") {
        // §5.6.4 The Path Attribute.
        a.path = Some((value.first() == Some(&b'/')).then(|| value.to_vec()));
    } else if is("secure") {
        a.secure = true;
    } else if is("httponly") {
        a.http_only = true;
    } else if is("partitioned") {
        a.partitioned = true;
    } else if is("samesite") {
        // §5.6.7 The SameSite Attribute.
        let v = |s: &str| value.eq_ignore_ascii_case(s.as_bytes());
        a.same_site = Some(if v("none") {
            SameSite::None
        } else if v("strict") {
            SameSite::Strict
        } else if v("lax") {
            SameSite::Lax
        } else {
            SameSite::Default
        });
    } else if is("priority") {
        let v = |s: &str| value.eq_ignore_ascii_case(s.as_bytes());
        a.priority = match () {
            () if v("low") => Priority::Low,
            () if v("high") => Priority::High,
            () => Priority::Medium,
        };
    }
}

/// §5.1.1 Dates: a cookie-date as seconds since the epoch, or None where the algorithm fails to parse it.
pub(crate) fn cookie_date(s: &[u8]) -> Option<i64> {
    let delimiter = |b: u8| {
        b == 0x09
            || (0x20..=0x2f).contains(&b)
            || (0x3b..=0x40).contains(&b)
            || (0x5b..=0x60).contains(&b)
            || (0x7b..=0x7e).contains(&b)
    };
    let (mut time, mut day, mut month, mut year) = (None, None, None, None);
    // Step 1's date-tokens, processed in order by step 2.
    for token in s.split(|&b| delimiter(b)).filter(|t| !t.is_empty()) {
        if time.is_none()
            && let Some(t) = time_production(token)
        {
            time = Some(t);
            continue;
        }
        if day.is_none()
            && let Some(d) = digits_production(token, 1, 2)
        {
            day = Some(d);
            continue;
        }
        if month.is_none() && token.len() >= 3 {
            const MONTHS: [&[u8]; 12] = [
                b"jan", b"feb", b"mar", b"apr", b"may", b"jun", b"jul", b"aug", b"sep", b"oct",
                b"nov", b"dec",
            ];
            if let Some(m) = MONTHS
                .iter()
                .position(|m| token[..3].eq_ignore_ascii_case(m))
            {
                month = Some(m as u32 + 1);
                continue;
            }
        }
        if year.is_none()
            && let Some(y) = digits_production(token, 2, 4)
        {
            year = Some(y);
        }
    }
    let ((hour, minute, second), day, month, mut year) = (time?, day?, month?, year?);
    // Steps 3 and 4.
    if (70..=99).contains(&year) {
        year += 1900;
    } else if year <= 69 {
        year += 2000;
    }
    // Step 5.
    if !(1..=31).contains(&day) || year < 1601 || hour > 23 || minute > 59 || second > 59 {
        return None;
    }
    // Step 6: a date that does not exist, such as 31 February, fails.
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let month_days = [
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
    if day > month_days[month as usize - 1] {
        return None;
    }
    Some(
        days_from_civil(i64::from(year), month, day) * 86400
            + i64::from(hour * 3600 + minute * 60 + second),
    )
}

/// `min*max DIGIT [ non-digit *OCTET ]`: the day-of-month and year productions.
fn digits_production(token: &[u8], min: usize, max: usize) -> Option<u32> {
    let n = token.iter().take_while(|b| b.is_ascii_digit()).count();
    if n < min || n > max {
        return None;
    }
    Some(
        token[..n]
            .iter()
            .fold(0, |v, b| v * 10 + u32::from(b - b'0')),
    )
}

/// `hms-time [ non-digit *OCTET ]`, hms-time being three 1*2DIGIT time-fields joined by ":".
fn time_production(token: &[u8]) -> Option<(u32, u32, u32)> {
    let mut fields = [0u32; 3];
    let mut at = 0;
    for (i, field) in fields.iter_mut().enumerate() {
        let n = token[at..]
            .iter()
            .take_while(|b| b.is_ascii_digit())
            .count();
        if !(1..=2).contains(&n) {
            return None;
        }
        *field = token[at..at + n]
            .iter()
            .fold(0, |v, b| v * 10 + u32::from(b - b'0'));
        at += n;
        if i < 2 {
            if token.get(at) != Some(&b':') {
                return None;
            }
            at += 1;
        }
    }
    // A third field of three digits is not 1*2DIGIT followed by a non-digit.
    if token.get(at).is_some_and(u8::is_ascii_digit) {
        return None;
    }
    Some((fields[0], fields[1], fields[2]))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates() {
        assert_eq!(cookie_date(b"Thu, 01 Jan 1970 00:00:00 GMT"), Some(0));
        assert_eq!(
            cookie_date(b"Wed, 21 Oct 2015 07:28:00 GMT"),
            Some(1_445_412_480)
        );
        assert_eq!(cookie_date(b"21-Oct-99 07:28:00"), Some(940_490_880));
        assert_eq!(cookie_date(b"29 Feb 2000 00:00:00"), Some(951_782_400));
        // Step 6, and step 5 reading the time a time-field matched rather than rejecting the token.
        assert_eq!(cookie_date(b"29 Feb 2001 00:00:00"), None);
        assert_eq!(cookie_date(b"25:00:00 1 Jan 2020"), None);
        assert_eq!(cookie_date(b"0 Jan 2020 00:00:00"), None);
        assert_eq!(cookie_date(b"garbage"), None);
        assert_eq!(cookie_date(b"1 Jan 1600 00:00:00"), None);
    }
}
