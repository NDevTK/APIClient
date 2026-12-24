//! Fetch §3.3 CORS protocol as the zone applies it to a request it sends and the reply it reads: §2.2.2's
//! CORS-unsafe request-header names, which decide whether Fetch §4.1 Main fetch needs a CORS-preflight fetch
//! (cors_preflight.rs), and §4.10 CORS check.

/// Fetch §2.2.2: a CORS-unsafe request-header byte.
fn unsafe_byte(b: u8) -> bool {
    (b < 0x20 && b != 0x09) || b"\"():<>?@[\\]{}\x7f".contains(&b)
}

/// A range's start and end as their ASCII digits, each absent where the value omits it.
type Range<'a> = (Option<&'a [u8]>, Option<&'a [u8]>);

/// Fetch §2.2.2 parse a single range header value, with allowWhitespace false: (rangeStart, rangeEnd), or None
/// for failure. The two numbers compare by value however many digits they have.
fn single_range(value: &[u8]) -> Option<Range<'_>> {
    let rest = value.strip_prefix(b"bytes=")?;
    let start_len = rest.iter().take_while(|b| b.is_ascii_digit()).count();
    let (start, rest) = rest.split_at(start_len);
    let end = rest.strip_prefix(b"-")?;
    if !end.iter().all(u8::is_ascii_digit) {
        return None;
    }
    let (start, end) = (
        (!start.is_empty()).then_some(start),
        (!end.is_empty()).then_some(end),
    );
    let value_of = |d: &[u8]| {
        let d = &d[d.iter().take_while(|&&b| b == b'0').count()..];
        (d.len(), d.to_vec())
    };
    match (start, end) {
        (None, None) => None,
        (Some(s), Some(e)) if value_of(s) > value_of(e) => None,
        r => Some(r),
    }
}

/// Fetch §2.2.2: whether (name, value) is a CORS-safelisted request-header.
fn safelisted(name: &[u8], value: &[u8]) -> bool {
    if value.len() > 128 {
        return false;
    }
    match name.to_ascii_lowercase().as_slice() {
        b"accept" => !value.iter().any(|&b| unsafe_byte(b)),
        b"accept-language" | b"content-language" => value
            .iter()
            .all(|&b| b.is_ascii_alphanumeric() || b" *,-.;=".contains(&b)),
        b"content-type" => {
            if value.iter().any(|&b| unsafe_byte(b)) {
                return false;
            }
            let text: String = value.iter().map(|&b| char::from(b)).collect();
            mime_sniff::MimeType::parse(&text).is_some_and(|m| {
                matches!(
                    m.essence().as_str(),
                    "application/x-www-form-urlencoded" | "multipart/form-data" | "text/plain"
                )
            })
        }
        // A range with no start (`bytes=-500`) is not safelisted, as browsers have not emitted one.
        b"range" => single_range(value).is_some_and(|(start, _)| start.is_some()),
        _ => false,
    }
}

/// Fetch §2.2.2: the CORS-unsafe request-header names of `headers`, converted to a sorted-lowercase set.
pub fn unsafe_request_header_names(headers: &[(Vec<u8>, Vec<u8>)]) -> Vec<Vec<u8>> {
    let (mut unsafe_names, mut potentially_unsafe) = (Vec::new(), Vec::new());
    let mut safelist_value_size = 0;
    for (n, v) in headers {
        if safelisted(n, v) {
            potentially_unsafe.push(n.to_ascii_lowercase());
            safelist_value_size += v.len();
        } else {
            unsafe_names.push(n.to_ascii_lowercase());
        }
    }
    if safelist_value_size > 1024 {
        unsafe_names.extend(potentially_unsafe);
    }
    unsafe_names.sort();
    unsafe_names.dedup();
    unsafe_names
}

/// Fetch §2.2.2: whether the CORS-unsafe request-header names of `headers` are non-empty.
pub fn has_unsafe_request_header(headers: &[(Vec<u8>, Vec<u8>)]) -> bool {
    !unsafe_request_header_names(headers).is_empty()
}

/// Fetch §2.2.1 Methods: a CORS-safelisted method.
pub fn safelisted_method(m: &str) -> bool {
    matches!(m, "GET" | "HEAD" | "POST")
}

/// Fetch §4.10 CORS check, given the reply's `Access-Control-Allow-Origin` and `Access-Control-Allow-Credentials`
/// values as "get a header" answers them (None for absent), whether the credentials mode is "include", and the
/// byte-serialized request origin.
pub fn cors_check(
    allow_origin: Option<&[u8]>,
    allow_credentials: Option<&[u8]>,
    credentials_include: bool,
    request_origin: &str,
) -> bool {
    let Some(origin) = allow_origin else {
        return false;
    };
    if !credentials_include && origin == b"*" {
        return true;
    }
    if request_origin.as_bytes() != origin {
        return false;
    }
    !credentials_include || allow_credentials == Some(b"true".as_slice())
}

/// Fetch §2.2.6 Responses, "CORS filtered response": whether script may read a response's header of this name, given the names
/// that the values of its `Access-Control-Expose-Headers` list and whether the credentials mode is "include".
pub fn exposed_response_header(name: &[u8], listed: &[Vec<u8>], credentials_include: bool) -> bool {
    const SAFELISTED: [&[u8]; 7] = [
        b"cache-control",
        b"content-language",
        b"content-length",
        b"content-type",
        b"expires",
        b"last-modified",
        b"pragma",
    ];
    let is = |other: &[u8]| name.eq_ignore_ascii_case(other);
    SAFELISTED.iter().any(|other| is(other))
        || listed
            .iter()
            .any(|other| is(other) || (!credentials_include && other == b"*"))
}

/// The names in the values of a response's `Access-Control-Expose-Headers`.
pub fn exposed_names<'a>(values: impl Iterator<Item = &'a [u8]>) -> Vec<Vec<u8>> {
    let names = values.flat_map(|value| value.split(|byte| *byte == b','));
    names.map(|name| name.trim_ascii().to_vec()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_response_shows_the_headers_that_it_exposes() {
        let listed = exposed_names([&b"X-A, x-b"[..], b"X-C"].into_iter());
        for name in ["Content-Type", "x-a", "X-B", "x-c"] {
            assert!(
                exposed_response_header(name.as_bytes(), &listed, true),
                "{name}"
            );
        }
        assert!(!exposed_response_header(b"X-D", &listed, false));
        let every = exposed_names([&b"*"[..]].into_iter());
        assert!(exposed_response_header(b"X-D", &every, false));
        assert!(!exposed_response_header(b"X-D", &every, true));
    }

    #[test]
    fn check() {
        assert!(cors_check(Some(b"*"), None, false, "https://a.test"));
        assert!(!cors_check(Some(b"*"), None, true, "https://a.test"));
        assert!(cors_check(
            Some(b"https://a.test"),
            Some(b"true"),
            true,
            "https://a.test"
        ));
        assert!(!cors_check(None, None, false, "https://a.test"));
        assert!(!has_unsafe_request_header(&[(
            b"Content-Type".to_vec(),
            b"text/plain;charset=UTF-8".to_vec()
        )]));
        assert!(has_unsafe_request_header(&[(
            b"Content-Type".to_vec(),
            b"application/json".to_vec()
        )]));
        assert!(has_unsafe_request_header(&[(
            b"X-A".to_vec(),
            b"1".to_vec()
        )]));
        let range =
            |v: &str| has_unsafe_request_header(&[(b"Range".to_vec(), v.as_bytes().to_vec())]);
        assert!(!range("bytes=0-") && !range("bytes=10-20") && !range("bytes=007-7"));
        assert!(
            range("bytes=-500")
                && range("bytes=20-10")
                && range("bytes= 0-")
                && range("bytes=0-1,3-4")
        );
    }
}
