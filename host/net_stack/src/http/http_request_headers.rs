//! Chromium net/http/http_request_headers.cc at 159.0.8154.112: a request's headers in the order they were
//! first set, which is the order they are written. Setting a header that is present, in any case, replaces its
//! value in place and keeps its first spelling.
//!
//! Named residual. Not covered: SetAcceptEncodingIfMissing (with the accepted stream types) and the NetLog
//! parameters. Next diff: HttpNetworkTransaction::BuildRequestHeaders' order for the network process's sends.
//! Absence shows as a request whose Accept-Encoding the zone wrote itself.

use super::http_util::{is_valid_header_name, is_valid_header_value, trim_lws};

pub const K_GET_METHOD: &str = "GET";
pub const K_HEAD_METHOD: &str = "HEAD";
pub const K_POST_METHOD: &str = "POST";
pub const K_CONNECT_METHOD: &str = "CONNECT";
pub const K_AUTHORIZATION: &[u8] = b"Authorization";
pub const K_CONTENT_LENGTH: &[u8] = b"Content-Length";
pub const K_CONNECTION: &[u8] = b"Connection";
pub const K_HOST: &[u8] = b"Host";
pub const K_PROXY_AUTHORIZATION: &[u8] = b"Proxy-Authorization";
pub const K_PROXY_CONNECTION: &[u8] = b"Proxy-Connection";
pub const K_TRANSFER_ENCODING: &[u8] = b"Transfer-Encoding";
pub const K_USER_AGENT: &[u8] = b"User-Agent";

/// HeaderKeyValuePair.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeaderKeyValuePair {
    pub key: Vec<u8>,
    pub value: Vec<u8>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HttpRequestHeaders {
    headers: Vec<HeaderKeyValuePair>,
}

impl HttpRequestHeaders {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_empty(&self) -> bool {
        self.headers.is_empty()
    }

    /// The headers in order (HttpRequestHeaders::Iterator).
    pub fn headers(&self) -> &[HeaderKeyValuePair] {
        &self.headers
    }

    fn find_header(&self, key: &[u8]) -> Option<usize> {
        self.headers
            .iter()
            .position(|h| key.eq_ignore_ascii_case(&h.key))
    }

    /// GetHeader: the value of `key`, any case.
    pub fn get_header(&self, key: &[u8]) -> Option<&[u8]> {
        self.find_header(key).map(|i| &self.headers[i].value[..])
    }

    pub fn has_header(&self, key: &[u8]) -> bool {
        self.find_header(key).is_some()
    }

    pub fn clear(&mut self) {
        self.headers.clear();
    }

    /// SetHeader: `key` set to `value`, replacing a present value. An invalid name or value would let a
    /// caller smuggle a header line, so either is fatal.
    pub fn set_header(&mut self, key: &[u8], value: &[u8]) {
        assert!(
            is_valid_header_name(key),
            "{:?} is not a header name",
            String::from_utf8_lossy(key)
        );
        assert!(
            is_valid_header_value(value),
            "{:?} has an invalid value",
            String::from_utf8_lossy(key)
        );
        self.set_header_internal(key, value);
    }

    /// SetHeaderIfMissing: `key` set to `value` unless present.
    pub fn set_header_if_missing(&mut self, key: &[u8], value: &[u8]) {
        assert!(
            is_valid_header_name(key),
            "{:?} is not a header name",
            String::from_utf8_lossy(key)
        );
        assert!(is_valid_header_value(value), "an invalid header value");
        if self.find_header(key).is_none() {
            self.headers.push(HeaderKeyValuePair {
                key: key.to_vec(),
                value: value.to_vec(),
            });
        }
    }

    pub fn remove_header(&mut self, key: &[u8]) {
        if let Some(i) = self.find_header(key) {
            self.headers.remove(i);
        }
    }

    /// AddHeaderFromString: one "name: value" line, its value LWS-trimmed. A line without a colon or a valid
    /// name, or with an invalid value, is the caller's error: fatal in a dev build and dropped in release
    /// (LOG(DFATAL)).
    pub fn add_header_from_string(&mut self, header_line: &[u8]) {
        debug_assert!(
            !header_line.windows(2).any(|w| w == b"\r\n"),
            "a header line holds no CRLF"
        );
        let key_end_index = header_line.iter().position(|&c| c == b':');
        debug_assert!(
            key_end_index.is_some_and(|i| i != 0),
            "a header line has a key and a colon"
        );
        let Some(key_end_index) = key_end_index.filter(|&i| i != 0) else {
            return;
        };
        let header_key = &header_line[..key_end_index];
        debug_assert!(
            is_valid_header_name(header_key),
            "a header line's key is a token"
        );
        if !is_valid_header_name(header_key) {
            return;
        }
        let header_value = trim_lws(&header_line[key_end_index + 1..]);
        debug_assert!(
            is_valid_header_value(header_value),
            "a header line's value is valid"
        );
        if !is_valid_header_value(header_value) {
            return;
        }
        self.set_header(header_key, header_value);
    }

    /// MergeFrom: every header of `other` set here, in its order.
    pub fn merge_from(&mut self, other: &HttpRequestHeaders) {
        for header in &other.headers {
            self.set_header(&header.key, &header.value);
        }
    }

    /// ToString: each header as "key: value\r\n", then "\r\n".
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        for header in &self.headers {
            out.extend_from_slice(&header.key);
            out.extend_from_slice(b": ");
            out.extend_from_slice(&header.value);
            out.extend_from_slice(b"\r\n");
        }
        out.extend_from_slice(b"\r\n");
        out
    }

    fn set_header_internal(&mut self, key: &[u8], value: &[u8]) {
        match self.find_header(key) {
            Some(i) => self.headers[i].value = value.to_vec(),
            None => self.headers.push(HeaderKeyValuePair {
                key: key.to_vec(),
                value: value.to_vec(),
            }),
        }
    }
}

/// net/http/http_request_headers_unittest.cc at 159.0.8154.112, case for case.
#[cfg(test)]
mod tests {
    use super::*;

    fn to_string(headers: &HttpRequestHeaders) -> String {
        String::from_utf8(headers.to_bytes()).expect("ASCII")
    }

    #[test]
    fn has_header() {
        let mut headers = HttpRequestHeaders::new();
        headers.set_header(b"Foo", b"bar");
        assert!(headers.has_header(b"foo"));
        assert!(headers.has_header(b"Foo"));
        assert!(!headers.has_header(b"Fo"));
    }

    #[test]
    fn set_header() {
        let mut headers = HttpRequestHeaders::new();
        headers.set_header(b"Foo", b"bar");
        assert_eq!(to_string(&headers), "Foo: bar\r\n\r\n");
    }

    #[test]
    fn set_multiple_headers() {
        let mut headers = HttpRequestHeaders::new();
        headers.set_header(b"Cookie-Monster", b"Nom nom nom");
        headers.set_header(b"Domo-Kun", b"Loves Chrome");
        assert_eq!(
            to_string(&headers),
            "Cookie-Monster: Nom nom nom\r\nDomo-Kun: Loves Chrome\r\n\r\n"
        );
    }

    #[test]
    fn set_header_twice() {
        let mut headers = HttpRequestHeaders::new();
        headers.set_header(b"Foo", b"bar");
        headers.set_header(b"Foo", b"bar");
        assert_eq!(to_string(&headers), "Foo: bar\r\n\r\n");
    }

    #[test]
    fn set_header_twice_case_insensitive() {
        let mut headers = HttpRequestHeaders::new();
        headers.set_header(b"Foo", b"bar");
        headers.set_header(b"FoO", b"Bar");
        assert_eq!(to_string(&headers), "Foo: Bar\r\n\r\n");
    }

    #[test]
    fn set_header_twice_same_prefix() {
        let mut headers = HttpRequestHeaders::new();
        headers.set_header(b"FooBar", b"baz");
        headers.set_header(b"Foo", b"qux");
        assert_eq!(to_string(&headers), "FooBar: baz\r\nFoo: qux\r\n\r\n");
    }

    #[test]
    fn set_empty_header() {
        let mut headers = HttpRequestHeaders::new();
        headers.set_header(b"Foo", b"Bar");
        headers.set_header(b"Bar", b"");
        assert_eq!(to_string(&headers), "Foo: Bar\r\nBar: \r\n\r\n");
    }

    #[test]
    fn set_header_if_missing() {
        let mut headers = HttpRequestHeaders::new();
        headers.set_header_if_missing(b"Foo", b"Bar");
        assert_eq!(to_string(&headers), "Foo: Bar\r\n\r\n");
        headers.set_header_if_missing(b"Foo", b"Baz");
        assert_eq!(to_string(&headers), "Foo: Bar\r\n\r\n");
    }

    #[test]
    fn remove_header() {
        let mut headers = HttpRequestHeaders::new();
        headers.set_header(b"Foo", b"bar");
        headers.remove_header(b"Foo");
        assert_eq!(to_string(&headers), "\r\n");
    }

    #[test]
    fn remove_header_missing_header() {
        let mut headers = HttpRequestHeaders::new();
        headers.set_header(b"Foo", b"bar");
        headers.remove_header(b"Bar");
        assert_eq!(to_string(&headers), "Foo: bar\r\n\r\n");
    }

    #[test]
    fn remove_header_case_insensitive() {
        let mut headers = HttpRequestHeaders::new();
        headers.set_header(b"Foo", b"bar");
        headers.set_header(b"All-Your-Base", b"Belongs To Chrome");
        headers.remove_header(b"foo");
        assert_eq!(
            to_string(&headers),
            "All-Your-Base: Belongs To Chrome\r\n\r\n"
        );
    }

    #[test]
    fn add_header_from_string() {
        for (line, expected) in [
            (&b"Foo: bar"[..], "Foo: bar\r\n\r\n"),
            (b"Foo:bar", "Foo: bar\r\n\r\n"),
            (b"Foo: \t  \t  bar", "Foo: bar\r\n\r\n"),
            (b"Foo: bar  \t  \t   ", "Foo: bar\r\n\r\n"),
            (b"Foo: \t    bar\t       ", "Foo: bar\r\n\r\n"),
            (b"Foo:", "Foo: \r\n\r\n"),
            (b"Foo: ", "Foo: \r\n\r\n"),
        ] {
            let mut headers = HttpRequestHeaders::new();
            headers.add_header_from_string(line);
            assert_eq!(to_string(&headers), expected);
        }
    }

    #[test]
    fn merge_from() {
        let mut headers = HttpRequestHeaders::new();
        headers.set_header(b"A", b"A");
        headers.set_header(b"B", b"B");
        let mut headers2 = HttpRequestHeaders::new();
        headers2.set_header(b"B", b"b");
        headers2.set_header(b"C", b"c");
        headers.merge_from(&headers2);
        assert_eq!(to_string(&headers), "A: A\r\nB: b\r\nC: c\r\n\r\n");
    }

    #[test]
    fn assign() {
        let mut headers = HttpRequestHeaders::new();
        headers.set_header(b"A", b"A");
        headers.set_header(b"B", b"B");
        let mut headers2 = HttpRequestHeaders::new();
        headers2.set_header(b"B", b"b");
        headers2.set_header(b"C", b"c");
        headers = headers2.clone();
        assert_eq!(to_string(&headers), "B: b\r\nC: c\r\n\r\n");
    }

    #[test]
    fn copy() {
        let mut headers = HttpRequestHeaders::new();
        headers.set_header(b"A", b"A");
        headers.set_header(b"B", b"B");
        let headers2 = headers.clone();
        assert_eq!(to_string(&headers), to_string(&headers2));
    }
}
