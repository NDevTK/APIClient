//! Fetch §4.8 CORS-preflight fetch's judgement of a preflight's response (step 7) and §4.9 CORS-preflight cache,
//! which the zone keeps for the observed world. Times are the host's clock in microseconds since the epoch.

use request_headers::{safelisted_method, unsafe_request_header_names};

/// RFC 9110 §5.6.2 Tokens.
fn token(b: &[u8]) -> bool {
    !b.is_empty()
        && b.iter()
            .all(|&c| c.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&c))
}

/// Fetch §2.2.2 extract header list values for a `#token` field (§3.3.4 HTTP new-header syntax:
/// `Access-Control-Allow-Methods` = #method, `Access-Control-Allow-Headers` = #field-name), given every value
/// the response's list holds for the name: None when it holds none, Err on failure. RFC 9110 §5.6.1 Lists has a
/// recipient accept empty list elements.
fn token_list(values: &[&[u8]]) -> Result<Option<Vec<Vec<u8>>>, ()> {
    if values.is_empty() {
        return Ok(None);
    }
    let mut out = Vec::new();
    for v in values {
        for item in v.split(|&b| b == b',') {
            let item = item.trim_ascii();
            if item.is_empty() {
                continue;
            }
            if !token(item) {
                return Err(());
            }
            out.push(item.to_vec());
        }
    }
    Ok(Some(out))
}

/// `Access-Control-Max-Age` (delta-seconds, a single field) extracted, or None for absent or failure.
fn delta_seconds(values: &[&[u8]]) -> Option<u64> {
    let [v] = values else { return None };
    let v = v.trim_ascii();
    (!v.is_empty() && v.iter().all(u8::is_ascii_digit)).then(|| {
        v.iter().fold(0u64, |a, &b| {
            a.saturating_mul(10).saturating_add(u64::from(b - b'0'))
        })
    })
}

/// The imposed limit on max-age: the followed Chromium's kMaxTimeout (services/network/cors/preflight_result.cc
/// at 159.0.8154.112), two hours.
const MAX_AGE_LIMIT: u64 = 2 * 3600;

/// What a request asks of a preflight: its method, its header list, whether its credentials mode is "include",
/// and whether its use-CORS-preflight flag is set.
pub struct Asked<'a> {
    pub method: &'a str,
    pub headers: &'a [(Vec<u8>, Vec<u8>)],
    pub credentials_include: bool,
    pub use_cors_preflight: bool,
}

/// What a passing preflight grants, for the cache: its methods, header names and max-age in seconds.
pub struct Granted {
    pub methods: Vec<Vec<u8>>,
    pub header_names: Vec<Vec<u8>>,
    pub max_age: u64,
}

/// §4.8 step 7, after the CORS check and the ok status passed: the response's `Access-Control-Allow-Methods`,
/// `-Allow-Headers` and `-Max-Age` values against what `a` asks. Err names why the preflight is a network error.
pub fn judge(
    acam: &[&[u8]],
    acah: &[&[u8]],
    max_age: &[&[u8]],
    a: &Asked<'_>,
) -> Result<Granted, String> {
    let (Ok(methods), Ok(header_names)) = (token_list(acam), token_list(acah)) else {
        return Err(
            "a preflight's Access-Control-Allow-Methods or -Allow-Headers does not parse"
                .to_owned(),
        );
    };
    let methods = match methods {
        None if a.use_cors_preflight => vec![a.method.as_bytes().to_vec()],
        m => m.unwrap_or_default(),
    };
    let header_names = header_names.unwrap_or_default();
    let star = |l: &[Vec<u8>]| l.iter().any(|v| v == b"*");
    if !methods.iter().any(|m| m == a.method.as_bytes())
        && !safelisted_method(a.method)
        && (a.credentials_include || !star(&methods))
    {
        return Err(format!(
            "the preflight does not allow the method {}",
            a.method
        ));
    }
    let listed = |n: &[u8]| header_names.iter().any(|h| h.eq_ignore_ascii_case(n));
    if a.headers
        .iter()
        .any(|(n, _)| n.eq_ignore_ascii_case(b"authorization") && !listed(n))
    {
        return Err(
            "the preflight does not list Authorization, which `*` does not cover".to_owned(),
        );
    }
    for name in unsafe_request_header_names(a.headers) {
        if !listed(&name) && (a.credentials_include || !star(&header_names)) {
            return Err(format!(
                "the preflight does not allow the header {}",
                String::from_utf8_lossy(&name)
            ));
        }
    }
    Ok(Granted {
        methods,
        header_names,
        max_age: delta_seconds(max_age).unwrap_or(5).min(MAX_AGE_LIMIT),
    })
}

/// A request as the cache matches it: its network partition key, its byte-serialized request origin, its
/// current URL, and whether its credentials mode is "include".
pub struct Matched<'a> {
    pub key: &'a str,
    pub origin: &'a str,
    pub url: &'a str,
    pub credentials_include: bool,
}

/// One §4.9 cache entry: a method or a header name (never both), and the instant it expires.
struct Entry {
    key: String,
    origin: String,
    url: String,
    credentials: bool,
    method: Option<Vec<u8>>,
    header_name: Option<Vec<u8>>,
    expires: i64,
}

impl Entry {
    /// §4.9 cache entry match.
    fn matches(&self, m: &Matched<'_>, now: i64) -> bool {
        self.expires > now
            && self.key == m.key
            && self.origin == m.origin
            && self.url == m.url
            && (self.credentials || !m.credentials_include)
    }
}

#[derive(Default)]
pub struct PreflightCache {
    entries: Vec<Entry>,
}

impl PreflightCache {
    pub fn new() -> PreflightCache {
        PreflightCache::default()
    }

    /// §4.9 method cache entry match.
    pub fn method_match(&self, m: &Matched<'_>, method: &str, now: i64) -> bool {
        self.entries.iter().any(|e| {
            e.matches(m, now)
                && e.method
                    .as_deref()
                    .is_some_and(|v| v == method.as_bytes() || v == b"*")
        })
    }

    /// §4.9 header-name cache entry match.
    pub fn header_match(&self, m: &Matched<'_>, name: &[u8], now: i64) -> bool {
        self.entries.iter().any(|e| {
            e.matches(m, now)
                && e.header_name.as_deref().is_some_and(|h| {
                    h.eq_ignore_ascii_case(name)
                        || (h == b"*" && !name.eq_ignore_ascii_case(b"authorization"))
                })
        })
    }

    /// §4.8 step 7's cache writes: each granted method and header name refreshes its matching entry's max-age or
    /// creates one. Expired entries, which §4.9 has removed, go first.
    pub fn store(&mut self, m: &Matched<'_>, g: &Granted, now: i64) {
        self.entries.retain(|e| e.expires > now);
        let expires = now.saturating_add(
            i64::try_from(g.max_age)
                .unwrap_or(i64::MAX)
                .saturating_mul(1_000_000),
        );
        let items = g
            .methods
            .iter()
            .map(|v| (Some(v.clone()), None))
            .chain(g.header_names.iter().map(|v| (None, Some(v.clone()))));
        for (method, header_name) in items {
            let found = self.entries.iter_mut().find(|e| {
                e.matches(m, now)
                    && e.method == method
                    && match (&e.header_name, &header_name) {
                        (Some(a), Some(b)) => a.eq_ignore_ascii_case(b),
                        (a, b) => a == b,
                    }
            });
            match found {
                Some(e) => e.expires = expires,
                None => self.entries.push(Entry {
                    key: m.key.to_owned(),
                    origin: m.origin.to_owned(),
                    url: m.url.to_owned(),
                    credentials: m.credentials_include,
                    method,
                    header_name,
                    expires,
                }),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn h(list: &[(&str, &str)]) -> Vec<(Vec<u8>, Vec<u8>)> {
        list.iter()
            .map(|(n, v)| (n.as_bytes().to_vec(), v.as_bytes().to_vec()))
            .collect()
    }

    #[test]
    fn judgement_and_cache() {
        let headers = h(&[("X-A", "1"), ("Content-Type", "application/json")]);
        let asked = Asked {
            method: "PUT",
            headers: &headers,
            credentials_include: false,
            use_cors_preflight: false,
        };
        let g = judge(&[b"GET, put"], &[b"x-a,content-type"], &[], &asked);
        assert!(g.is_err(), "methods match case-sensitively");
        let g = judge(&[b"*"], &[b"*"], &[b"600"], &asked)
            .expect("`*` covers an uncredentialed request");
        assert_eq!(g.max_age, 600);
        let with_cookies = Asked {
            credentials_include: true,
            ..asked
        };
        assert!(
            judge(&[b"*"], &[b"*"], &[], &with_cookies).is_err(),
            "`*` covers no credentialed request"
        );
        assert!(judge(&[b"PUT,"], &[b"x-a, content-type"], &[], &with_cookies).is_ok());
        assert!(judge(&[b"PUT"], &[b"x-a"], &[], &with_cookies).is_err());
        assert!(judge(&[b"P(T"], &[], &[], &with_cookies).is_err());
        let m = Matched {
            key: "https://a.test",
            origin: "https://a.test",
            url: "https://b.test/x",
            credentials_include: false,
        };
        let mut c = PreflightCache::new();
        c.store(
            &m,
            &Granted {
                methods: vec![b"PUT".to_vec()],
                header_names: vec![b"X-A".to_vec()],
                max_age: 5,
            },
            0,
        );
        assert!(c.method_match(&m, "PUT", 4_999_999) && c.header_match(&m, b"x-a", 0));
        assert!(
            !c.method_match(&m, "PUT", 5_000_000),
            "an entry is gone once its max-age has passed"
        );
        assert!(!c.method_match(
            &Matched {
                credentials_include: true,
                ..m
            },
            "PUT",
            0
        ));
    }
}
