//! Chromium net/http/http_response_headers_test_util.cc at 159.0.8154.112: a response's headers as text a test
//! compares.

use super::http_response_headers::HttpResponseHeaders;

/// HttpResponseHeadersToSimpleString: the status line, then each header line as "name: value", each ended by LF.
pub fn http_response_headers_to_simple_string(parsed: &HttpResponseHeaders) -> Vec<u8> {
    let mut result = parsed.get_status_line().to_vec();
    result.push(b'\n');
    let mut iter = 0;
    while let Some((name, value)) = parsed.enumerate_header_lines(&mut iter) {
        assert!(!name.contains(&b'\n') && !name.contains(&b':'));
        assert!(!value.contains(&b'\n'));
        result.extend_from_slice(name);
        result.extend_from_slice(b": ");
        result.extend_from_slice(value);
        result.push(b'\n');
    }
    result
}
