//! Fetch §3.3 CORS protocol as the zone applies it to a request it sends and the reply it reads: §2.2.2's
//! CORS-unsafe request-header names, which decide whether Fetch §4.1 Main fetch needs a CORS-preflight fetch,
//! and §4.10 CORS check.
//!
//! Named residual. Not covered: a `Range` header with a simple range value, which §2.2.2 safelists and this
//! counts unsafe. Next diff: §2.2.2's simple range header value. Its absence shows as a ranged `fetch()` reaching
//! the zone's unbuilt CORS-preflight fetch.

/// Fetch §2.2.2: a CORS-unsafe request-header byte.
fn unsafe_byte(b: u8) -> bool {
    (b < 0x20 && b != 0x09) || b"\"():<>?@[\\]{}\x7f".contains(&b)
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
        _ => false,
    }
}

/// Fetch §2.2.2: whether the CORS-unsafe request-header names of `headers` are non-empty.
pub fn has_unsafe_request_header(headers: &[(Vec<u8>, Vec<u8>)]) -> bool {
    let mut safelist_value_size = 0;
    for (n, v) in headers {
        if !safelisted(n, v) {
            return true;
        }
        safelist_value_size += v.len();
    }
    safelist_value_size > 1024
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

#[cfg(test)]
mod tests {
    use super::*;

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
    }
}
