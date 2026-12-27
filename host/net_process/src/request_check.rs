//! What HTTP cannot carry of a request the zone computed: answered SendError::Refused before anything is sent
//! (apiclient_net's SendError), so the zone fails the fetch as Fetch §4.7 HTTP-network fetch's network error.

use apiclient_net::{Header, Request};

/// RFC 9110 §5.6.2 Tokens: `tchar`.
fn is_tchar(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b)
}

pub fn is_token(s: &[u8]) -> bool {
    !s.is_empty() && s.iter().all(|&b| is_tchar(b))
}

/// Fetch §2.2.2 Headers: a header value has no leading or trailing HTTP tab or space bytes and contains no NUL
/// or HTTP newline bytes.
pub fn is_header_value(v: &[u8]) -> bool {
    let ws = |b: &u8| *b == b' ' || *b == b'\t';
    !v.first().is_some_and(ws)
        && !v.last().is_some_and(ws)
        && !v.iter().any(|&b| b == 0 || b == b'\r' || b == b'\n')
}

/// Why `r` cannot be sent: a method that is not a token, a GET or HEAD with a body, a field the network layer
/// frames (`Host`, `Connection`), or a field that is not a Fetch header. None for a request HTTP carries.
pub fn refusal(r: &Request) -> Option<String> {
    if !is_token(r.method.as_bytes()) {
        return Some(format!(
            "the method {:?} is not a method (Fetch §2.2.1 Methods)",
            r.method
        ));
    }
    if (r.method == "GET" || r.method == "HEAD") && r.body.is_some() {
        return Some(format!("a {} request has a body", r.method));
    }
    if r.url.contains('\0') {
        return Some("the URL holds a NUL byte".to_owned());
    }
    header_refusal(&r.headers)
}

/// Why `headers` cannot be sent: a field the network layer frames, or one that is not a Fetch header.
pub fn header_refusal(headers: &[Header]) -> Option<String> {
    if headers
        .iter()
        .any(|h| h.name.eq_ignore_ascii_case(b"host") || h.name.eq_ignore_ascii_case(b"connection"))
    {
        return Some(
            "the zone composed a field the network layer frames (Host, Connection)".to_owned(),
        );
    }
    headers
        .iter()
        .find(|h| !is_token(&h.name) || !is_header_value(&h.value))
        .map(|h| {
            format!(
                "{:?}: {:?} is not a header (Fetch §2.2.2 Headers)",
                String::from_utf8_lossy(&h.name),
                String::from_utf8_lossy(&h.value)
            )
        })
}
