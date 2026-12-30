//! Fetch §2.2.1 Methods and §2.2.2 Headers: what of a request a script may set, and what goes to another origin without a question. The renderer
//! goes by it as it makes a request and the zone as it judges one, which takes any other for that of a renderer that lies.

/// Fetch §2.2.2: whether script cannot set a header, a "forbidden request-header".
pub fn forbidden_request_header(name: &[u8], value: &[u8]) -> bool {
    const NAMES: [&str; 21] = [
        "accept-charset",
        "accept-encoding",
        "access-control-request-headers",
        "access-control-request-method",
        "connection",
        "content-length",
        "cookie",
        "cookie2",
        "date",
        "dnt",
        "expect",
        "host",
        "keep-alive",
        "origin",
        "referer",
        "set-cookie",
        "te",
        "trailer",
        "transfer-encoding",
        "upgrade",
        "via",
    ];
    let lower = name.to_ascii_lowercase();
    if NAMES.iter().any(|n| n.as_bytes() == lower.as_slice())
        || lower.starts_with(b"proxy-")
        || lower.starts_with(b"sec-")
    {
        return true;
    }
    if matches!(
        lower.as_slice(),
        b"x-http-method" | b"x-http-method-override" | b"x-method-override"
    ) {
        // Fetch §2.2.1 Methods: a forbidden method is CONNECT, TRACE or TRACK, byte-case-insensitively.
        return value.split(|&b| b == b',').any(|m| {
            let m = m.trim_ascii();
            [b"CONNECT".as_slice(), b"TRACE", b"TRACK"]
                .iter()
                .any(|f| m.eq_ignore_ascii_case(f))
        });
    }
    false
}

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
pub fn safelisted(name: &[u8], value: &[u8]) -> bool {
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

/// RFC 9110 §9.2.1 Safe Methods: "request methods are considered 'safe' if their defined semantics are essentially read-only".
pub fn method_is_safe(method: &str) -> bool {
    matches!(method, "GET" | "HEAD" | "OPTIONS" | "TRACE")
}

/// Fetch §2.2.2: whether a request without CORS may carry a header, whose value is all that it has of that name: a "no-CORS-safelisted
/// request-header".
pub fn no_cors_safelisted(name: &[u8], value: &[u8]) -> bool {
    !name.eq_ignore_ascii_case(b"range") && safelisted(name, value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_user_agent_sets_these() {
        for (name, value) in [
            ("Cookie", "a=b"),
            ("sec-x", ""),
            ("X-HTTP-Method", "GET, trace"),
        ] {
            assert!(forbidden_request_header(name.as_bytes(), value.as_bytes()));
        }
        for (name, value) in [("X-Cookie", "a=b"), ("X-HTTP-Method", "PATCH")] {
            assert!(!forbidden_request_header(name.as_bytes(), value.as_bytes()));
        }
    }

    #[test]
    fn a_header_that_no_server_is_asked_for() {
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
        assert!(
            no_cors_safelisted(b"Accept", b"a/b") && !no_cors_safelisted(b"Range", b"bytes=0-")
        );
        assert!(!no_cors_safelisted(b"accept", &[b'a'; 129]));
        assert!(!no_cors_safelisted(b"content-type", b"text/plain; a=\"b\""));
    }
}
