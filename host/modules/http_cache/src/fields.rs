//! A response's header fields as the followed Chromium's net::HttpResponseHeaders reads them
//! (net/http/http_response_headers.cc at 159.0.8154.112): a field whose name HttpUtil::IsNonCoalescingHeader does
//! not list is split at every comma outside a quoted string, and each piece trimmed of spaces and tabs, so
//! `EnumerateHeader` yields one value per piece.

/// One header field, its name and value as the wire spelled them.
pub type Field = (Vec<u8>, Vec<u8>);

/// HttpUtil::IsNonCoalescingHeader (net/http/http_util.cc): fields whose values carry commas of their own.
fn non_coalescing(name: &[u8]) -> bool {
    [
        b"date".as_slice(),
        b"expires",
        b"last-modified",
        b"location",
        b"retry-after",
        b"set-cookie",
        b"www-authenticate",
        b"proxy-authenticate",
        b"strict-transport-security",
    ]
    .iter()
    .any(|n| name.eq_ignore_ascii_case(n))
}

/// HttpUtil::TrimLWS: spaces and tabs off both ends.
pub fn trim_lws(v: &[u8]) -> &[u8] {
    let start = v
        .iter()
        .position(|&b| b != b' ' && b != b'\t')
        .unwrap_or(v.len());
    let end = v
        .iter()
        .rposition(|&b| b != b' ' && b != b'\t')
        .map_or(start, |e| e + 1);
    &v[start..end]
}

/// HttpUtil::ValuesIterator over `v` with `,` as the delimiter and empty values kept: base::StringTokenizer with
/// `"` as its quote character, inside which a backslash escapes the next byte.
pub fn comma_values(v: &[u8]) -> Vec<&[u8]> {
    let mut out = Vec::new();
    let (mut start, mut in_quote, mut in_escape) = (0, false, false);
    for (i, &b) in v.iter().enumerate() {
        if in_quote {
            if in_escape {
                in_escape = false;
            } else if b == b'\\' {
                in_escape = true;
            } else if b == b'"' {
                in_quote = false;
            }
        } else if b == b'"' {
            in_quote = true;
        } else if b == b',' {
            out.push(trim_lws(&v[start..i]));
            start = i + 1;
        }
    }
    out.push(trim_lws(&v[start..]));
    out
}

/// Every value of `name` in field order, a coalescing field split into its pieces (EnumerateHeader).
pub fn values<'a>(fields: &'a [Field], name: &str) -> Vec<&'a [u8]> {
    let mut out = Vec::new();
    for (n, v) in fields
        .iter()
        .filter(|(n, _)| n.eq_ignore_ascii_case(name.as_bytes()))
    {
        let v = trim_lws(v);
        if v.is_empty() || non_coalescing(n) {
            out.push(v);
        } else {
            out.extend(comma_values(v));
        }
    }
    out
}

/// The first value of `name` (EnumerateHeader with no iterator).
pub fn first<'a>(fields: &'a [Field], name: &str) -> Option<&'a [u8]> {
    values(fields, name).into_iter().next()
}

/// HasHeaderValue: some value of `name` is `value`, ASCII case-insensitively and whole.
pub fn has_value(fields: &[Field], name: &str, value: &str) -> bool {
    values(fields, name)
        .iter()
        .any(|v| v.eq_ignore_ascii_case(value.as_bytes()))
}

/// net::HttpRequestHeaders::GetHeader over a request's list: the value of its field `name`. Chromium's request
/// list holds one field per name; the zone's composition does too, so the first is the one.
pub fn request_value<'a>(fields: &'a [Field], name: &[u8]) -> Option<&'a [u8]> {
    fields
        .iter()
        .find(|(n, _)| n.eq_ignore_ascii_case(name))
        .map(|(_, v)| v.as_slice())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(n: &str, v: &str) -> Field {
        (n.as_bytes().to_vec(), v.as_bytes().to_vec())
    }

    #[test]
    fn coalescing() {
        let h = [
            f("Cache-Control", " max-age=60, no-cache=\"a, b\" ,,"),
            f("Expires", "Thu, 01 Jan 2026 00:00:00 GMT"),
        ];
        let cc: Vec<&[u8]> = values(&h, "cache-control");
        assert_eq!(
            cc,
            vec![b"max-age=60".as_slice(), b"no-cache=\"a, b\"", b"", b""]
        );
        assert_eq!(
            values(&h, "expires"),
            vec![b"Thu, 01 Jan 2026 00:00:00 GMT".as_slice()]
        );
        assert!(has_value(&h, "cache-control", "MAX-AGE=60"));
        assert!(!has_value(&h, "cache-control", "no-cache"));
    }
}
