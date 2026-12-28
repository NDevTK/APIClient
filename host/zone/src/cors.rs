//! Fetch §3.3 CORS protocol as the zone applies it to the reply that it reads: §4.10 CORS check, and what of the headers a script may see. What of a
//! request needs a CORS-preflight fetch (cors_preflight.rs) is in `request_headers`.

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
    }
}
