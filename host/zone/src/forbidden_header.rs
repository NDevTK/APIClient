//! Fetch §2.2.2 Headers: the request headers that only the user agent sets.

/// Fetch §2.2.2 Headers: whether (name, value) is a forbidden request-header, which only the user agent sets.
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

#[cfg(test)]
mod tests {
    use super::forbidden_request_header;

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
}
