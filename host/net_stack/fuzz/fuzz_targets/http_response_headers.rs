//! Chromium net/http/http_response_headers.cc over a server's HTTP/1.x response, as HttpStreamParser's
//! FindAndParseResponseHeaders reads it: the head from the status line LocateStartOfStatusLine finds to the end
//! LocateEndOfHeaders finds (or all of it, as at the peer's close), through TryToCreate.
//!
//! Nothing panics; the block ends in two NULs and its status line is "HTTP/<version> <code>[ <text>]"; every
//! header line's name is a token and its value holds no NUL, CR or LF; and parsing the block again answers the
//! same status line, version, code and header lines, so the normalization is a fixed point. The accessors
//! HttpStreamParser reads (keep-alive, Content-Length, chunked, the repeated-field checks, the redirect) answer.

#![no_main]

use apiclient_net_stack::http::http_response_headers::HttpResponseHeaders;
use apiclient_net_stack::http::http_util::{
    headers_contain_multiple_copies_of_field, is_token, locate_end_of_headers,
    locate_start_of_status_line,
};

use libfuzzer_sys::fuzz_target;

fn lines(headers: &HttpResponseHeaders) -> Vec<(Vec<u8>, Vec<u8>)> {
    let mut iter = 0;
    let mut out = Vec::new();
    while let Some((name, value)) = headers.enumerate_header_lines(&mut iter) {
        out.push((name.to_vec(), value.to_vec()));
    }
    out
}

fuzz_target!(|data: &[u8]| {
    let start = locate_start_of_status_line(data).unwrap_or(0);
    let end = locate_end_of_headers(data, start).unwrap_or(data.len());
    let Some(headers) = HttpResponseHeaders::try_to_create(&data[start..end]) else {
        assert!(
            data[start..end].contains(&0),
            "only a head holding a NUL is refused"
        );
        return;
    };
    let raw = headers.raw_headers();
    assert!(raw.ends_with(&[0, 0]));
    let status_line = headers.get_status_line();
    assert!(status_line.starts_with(b"HTTP/"));
    assert!(headers.response_code() >= 0);
    let _ = headers.get_status_text();
    let parsed = lines(&headers);
    for (name, value) in &parsed {
        assert!(is_token(name));
        assert!(!value.iter().any(|&c| c == 0 || c == b'\r' || c == b'\n'));
    }
    let again = HttpResponseHeaders::new(raw);
    assert_eq!(again.get_status_line(), status_line);
    assert_eq!(again.get_http_version(), headers.get_http_version());
    assert_eq!(again.response_code(), headers.response_code());
    assert_eq!(lines(&again), parsed);

    let _ = headers.is_keep_alive();
    let _ = headers.get_content_length();
    let _ = headers.is_chunk_encoded();
    let _ = headers.is_redirect();
    let _ = headers.get_normalized_header(b"cache-control");
    for field in [&b"Content-Length"[..], b"Content-Disposition", b"Location"] {
        let _ = headers_contain_multiple_copies_of_field(&headers, field);
    }
});
