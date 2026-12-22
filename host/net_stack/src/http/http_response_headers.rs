//! Chromium net/http/http_response_headers.cc at 159.0.8154.112: a response's status line and headers, parsed
//! from the block AssembleRawHeaders makes. The raw block keeps every header line, NUL-terminated, after a
//! normalized status line; `parsed` indexes it, one entry per value of a coalescing header (a comma-separated
//! list), whose values after the first are continuations with an empty name.
//!
//! Named residual. Not covered: the cache's half (freshness lifetimes, validation, Age, Date, Expires,
//! Cache-Control directives, Update and Persist), header editing other than removal (AddHeader, SetHeader,
//! RemoveHeaderLine, ReplaceStatusLine), GetMimeTypeAndCharset, GetContentRangeFor206 and the Builder. Next diff: each with its
//! consumer, beginning with the content type the network process reports for a reply. Absence shows as a reply
//! field the zone parses from the raw block itself.

use std::collections::BTreeSet;

use super::http_util::{ValuesIterator, assemble_raw_headers, is_non_coalescing_header};
use super::http_version::HttpVersion;
use crate::base::string_number_conversions::string_to_int64;

/// HTTP_OK.
const HTTP_OK: i32 = 200;

/// One header value's place in the raw block. A continuation (a further value of a coalescing header) has an
/// empty name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ParsedHeader {
    name_begin: usize,
    name_end: usize,
    value_begin: usize,
    value_end: usize,
}

impl ParsedHeader {
    fn is_continuation(&self) -> bool {
        self.name_begin == self.name_end
    }
}

/// ParseStatus: the response code at the start of `status`, after any spaces (not tabs), appending " <code>"
/// and " <text>" (trimmed of spaces) to `append_to`. A missing code is 200; an overlarge one is clamped to
/// i32::MAX, as StringToInt clamps.
fn parse_status(status: &[u8], append_to: &mut Vec<u8>) -> i32 {
    let skip_spaces = |s: &[u8]| -> usize { s.iter().position(|&c| c != b' ').unwrap_or(s.len()) };
    let status = &status[skip_spaces(status)..];
    let first_non_digit = status
        .iter()
        .position(|c| !c.is_ascii_digit())
        .unwrap_or(status.len());
    if first_non_digit == 0 {
        append_to.extend_from_slice(b" 200");
        return HTTP_OK;
    }
    append_to.push(b' ');
    append_to.extend_from_slice(&status[..first_non_digit]);
    let response_code = status[..first_non_digit].iter().fold(0i32, |code, &c| {
        code.saturating_mul(10).saturating_add(i32::from(c - b'0'))
    });
    let status = &status[first_non_digit..];
    let mut status = &status[skip_spaces(status)..];
    while let Some(trimmed) = status.strip_suffix(b" ") {
        status = trimmed;
    }
    if status.is_empty() {
        return response_code;
    }
    assert!(
        !status.contains(&0),
        "the status line ends at the first NUL"
    );
    append_to.push(b' ');
    append_to.extend_from_slice(status);
    response_code
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HttpResponseHeaders {
    /// The normalized status line, NUL, then each header line NUL-terminated, then a final NUL.
    raw_headers: Vec<u8>,
    parsed: Vec<ParsedHeader>,
    response_code: i32,
    http_version: HttpVersion,
}

impl HttpResponseHeaders {
    /// HttpResponseHeaders(raw_input): parses a block in AssembleRawHeaders' form.
    pub fn new(raw_input: &[u8]) -> Self {
        let mut headers = Self {
            raw_headers: Vec::with_capacity(raw_input.len() + 2),
            parsed: Vec::new(),
            response_code: -1,
            http_version: HttpVersion::default(),
        };
        headers.parse(raw_input);
        headers
    }

    /// TryToCreate: the headers of an HTTP/1.x head as read from the wire, or None when it holds a NUL or is
    /// longer than an int.
    pub fn try_to_create(headers: &[u8]) -> Option<Self> {
        if headers.contains(&0) || headers.len() > i32::MAX as usize {
            return None;
        }
        Some(Self::new(&assemble_raw_headers(headers)))
    }

    /// Parse: the status line normalized into `raw_headers`, then the header lines copied and indexed. The
    /// block always ends in two NULs.
    fn parse(&mut self, raw_input: &[u8]) {
        let line_end = raw_input.iter().position(|&c| c == 0);
        // Data after the status line makes an HTTP/0.9 status line HTTP/1.0.
        let has_headers =
            line_end.is_some_and(|end| end + 1 != raw_input.len() && raw_input[end + 1] != 0);
        self.parse_status_line(
            &raw_input[..line_end.unwrap_or(raw_input.len())],
            has_headers,
        );
        self.raw_headers.push(0);
        let Some(line_end) = line_end else {
            self.raw_headers.push(0);
            return;
        };
        let status_line_len = self.raw_headers.len();
        self.raw_headers
            .extend_from_slice(&raw_input[line_end + 1..]);
        while self.raw_headers.len() < 2 || self.raw_headers[self.raw_headers.len() - 2..] != [0, 0]
        {
            self.raw_headers.push(0);
        }
        let raw_headers = std::mem::take(&mut self.raw_headers);
        let mut headers =
            super::http_util::HeadersIterator::new(&raw_headers[status_line_len..], b"\0");
        while headers.get_next() {
            self.add_header(
                &raw_headers,
                status_line_len + headers.name_begin(),
                status_line_len + headers.name_end(),
                status_line_len + headers.values_begin(),
                status_line_len + headers.values_end(),
            );
        }
        self.raw_headers = raw_headers;
        debug_assert_eq!(self.raw_headers[self.raw_headers.len() - 2..], [0, 0]);
    }

    /// ParseVersion: "HTTP/<digit>.<digit>" at the start of `line`, any case; 0.0 when it is not there.
    pub fn parse_version(line: &[u8]) -> HttpVersion {
        if line.len() < 4 || !line[..4].eq_ignore_ascii_case(b"http") {
            return HttpVersion::default();
        }
        let p = 4;
        if p >= line.len() || line[p] != b'/' {
            return HttpVersion::default();
        }
        let Some(dot) = line[p..].iter().position(|&c| c == b'.').map(|i| i + p) else {
            return HttpVersion::default();
        };
        if dot + 1 == line.len() {
            return HttpVersion::default();
        }
        let (major, minor) = (line[p + 1], line[dot + 1]);
        if !(major.is_ascii_digit() && minor.is_ascii_digit()) {
            return HttpVersion::default();
        }
        HttpVersion::new(u16::from(major - b'0'), u16::from(minor - b'0'))
    }

    /// ParseStatusLine: the version clamped to one of 0.9 (only without headers), 1.0, 1.1 and 2.0, written
    /// as the status line's start, then the status ParseStatus reads after the first space (200 OK without one).
    fn parse_status_line(&mut self, line: &[u8], has_headers: bool) {
        let parsed_http_version = Self::parse_version(line);
        let (version, text): (HttpVersion, &[u8]) =
            if parsed_http_version == HttpVersion::new(0, 9) && !has_headers {
                (HttpVersion::new(0, 9), b"HTTP/0.9")
            } else if parsed_http_version == HttpVersion::new(2, 0) {
                (HttpVersion::new(2, 0), b"HTTP/2.0")
            } else if parsed_http_version >= HttpVersion::new(1, 1) {
                (HttpVersion::new(1, 1), b"HTTP/1.1")
            } else {
                (HttpVersion::new(1, 0), b"HTTP/1.0")
            };
        self.http_version = version;
        self.raw_headers = text.to_vec();
        let Some(space) = line.iter().position(|&c| c == b' ') else {
            self.raw_headers.extend_from_slice(b" 200 OK");
            self.response_code = HTTP_OK;
            return;
        };
        self.response_code = parse_status(&line[space + 1..], &mut self.raw_headers);
    }

    /// AddHeader: one header line's values. A coalescing header with a value is split at its commas outside
    /// quotes, each value after the first a continuation.
    fn add_header(
        &mut self,
        raw: &[u8],
        mut name_begin: usize,
        mut name_end: usize,
        values_begin: usize,
        values_end: usize,
    ) {
        if values_begin == values_end || is_non_coalescing_header(&raw[name_begin..name_end]) {
            self.add_to_parsed(name_begin, name_end, values_begin, values_end);
            return;
        }
        let mut it = ValuesIterator::new(&raw[values_begin..values_end], b',', false);
        while it.get_next() {
            self.add_to_parsed(
                name_begin,
                name_end,
                values_begin + it.value_begin(),
                values_begin + it.value_end(),
            );
            name_begin = values_end;
            name_end = values_end;
        }
    }

    fn add_to_parsed(
        &mut self,
        name_begin: usize,
        name_end: usize,
        value_begin: usize,
        value_end: usize,
    ) {
        self.parsed.push(ParsedHeader {
            name_begin,
            name_end,
            value_begin,
            value_end,
        });
    }

    fn subrange(&self, begin: usize, end: usize) -> &[u8] {
        &self.raw_headers[begin..end]
    }

    fn header_name(&self, parsed: &ParsedHeader) -> &[u8] {
        self.subrange(parsed.name_begin, parsed.name_end)
    }

    fn header_value(&self, parsed: &ParsedHeader) -> &[u8] {
        self.subrange(parsed.value_begin, parsed.value_end)
    }

    /// FindHeader: the index of the first value of `search` (any case) at or after `from`.
    fn find_header(&self, from: usize, search: &[u8]) -> Option<usize> {
        (from..self.parsed.len()).find(|&i| {
            let parsed = &self.parsed[i];
            !parsed.is_continuation() && search.eq_ignore_ascii_case(self.header_name(parsed))
        })
    }

    /// GetNormalizedHeader: every line of `name` joined with ", ", each line's values as one span; None when
    /// absent. `name` coalesces.
    pub fn get_normalized_header(&self, name: &[u8]) -> Option<Vec<u8>> {
        debug_assert!(
            !is_non_coalescing_header(name),
            "a non-coalescing header is read with EnumerateHeader"
        );
        let mut value: Option<Vec<u8>> = None;
        let mut i = 0;
        while i < self.parsed.len() {
            let Some(found) = self.find_header(i, name) else {
                break;
            };
            i = found;
            let value = match value.as_mut() {
                Some(v) => {
                    v.extend_from_slice(b", ");
                    v
                }
                None => value.insert(Vec::new()),
            };
            let value_begin = self.parsed[i].value_begin;
            let mut value_end = self.parsed[i].value_end;
            i += 1;
            while i < self.parsed.len() && self.parsed[i].is_continuation() {
                value_end = self.parsed[i].value_end;
                i += 1;
            }
            value.extend_from_slice(self.subrange(value_begin, value_end));
        }
        value
    }

    /// GetStatusLine: the normalized status line.
    pub fn get_status_line(&self) -> &[u8] {
        let end = self
            .raw_headers
            .iter()
            .position(|&c| c == 0)
            .expect("the status line ends in NUL");
        &self.raw_headers[..end]
    }

    /// GetStatusText: the normalized status line after its code, empty when it has no text.
    pub fn get_status_text(&self) -> &[u8] {
        let line = self.get_status_line();
        let code = line
            .iter()
            .position(|&c| c == b' ')
            .expect("a status line has a code")
            + 1;
        assert!(code < line.len(), "a status line has a code");
        match line[code..].iter().position(|&c| c == b' ') {
            None => b"",
            Some(space) => {
                let text = code + space + 1;
                assert!(
                    text < line.len(),
                    "a space in the status line is followed by text"
                );
                &line[text..]
            }
        }
    }

    /// EnumerateHeaderLines: from `*iter`, the next header line's name and its values as one span.
    pub fn enumerate_header_lines(&self, iter: &mut usize) -> Option<(&[u8], &[u8])> {
        let mut i = *iter;
        if i == self.parsed.len() {
            return None;
        }
        debug_assert!(!self.parsed[i].is_continuation());
        let name = self.header_name(&self.parsed[i]);
        let value_begin = self.parsed[i].value_begin;
        let mut value_end = self.parsed[i].value_end;
        i += 1;
        while i < self.parsed.len() && self.parsed[i].is_continuation() {
            value_end = self.parsed[i].value_end;
            i += 1;
        }
        *iter = i;
        Some((name, self.subrange(value_begin, value_end)))
    }

    /// EnumerateHeader: the next value of `name` from `*iter` (0 starts), or None once there is none.
    pub fn enumerate_header(&self, iter: &mut usize, name: &[u8]) -> Option<&[u8]> {
        let i = if *iter == 0 {
            self.find_header(0, name)
        } else if *iter >= self.parsed.len() {
            None
        } else if !self.parsed[*iter].is_continuation() {
            self.find_header(*iter, name)
        } else {
            Some(*iter)
        }?;
        *iter = i + 1;
        Some(self.header_value(&self.parsed[i]))
    }

    /// EnumerateHeader(nullptr, name): the first value of `name`.
    pub fn get_first_header(&self, name: &[u8]) -> Option<&[u8]> {
        self.find_header(0, name)
            .map(|i| self.header_value(&self.parsed[i]))
    }

    /// HasHeaderValue: whether a value of `name` equals `value`, any case.
    pub fn has_header_value(&self, name: &[u8], value: &[u8]) -> bool {
        let mut iter = 0;
        while let Some(v) = self.enumerate_header(&mut iter, name) {
            if value.eq_ignore_ascii_case(v) {
                return true;
            }
        }
        false
    }

    pub fn has_header(&self, name: &[u8]) -> bool {
        self.find_header(0, name).is_some()
    }

    /// IsRedirect: for 301, 302, 303, 307 and 308, the first non-empty Location, its non-ASCII bytes
    /// percent-escaped (EscapeNonASCII); None otherwise.
    pub fn is_redirect(&self) -> Option<Vec<u8>> {
        if !Self::is_redirect_response_code(self.response_code) {
            return None;
        }
        let mut from = 0;
        let i = loop {
            let i = self.find_header(from, b"location")?;
            if self.parsed[i].value_begin != self.parsed[i].value_end {
                break i;
            }
            from = i + 1;
        };
        let mut location = Vec::new();
        for &c in self.header_value(&self.parsed[i]) {
            if c >= 0x80 {
                location.extend_from_slice(format!("%{c:02X}").as_bytes());
            } else {
                location.push(c);
            }
        }
        Some(location)
    }

    /// IsRedirectResponseCode: 300 is not one, since people want to see its page.
    pub fn is_redirect_response_code(response_code: i32) -> bool {
        matches!(response_code, 301 | 302 | 303 | 307 | 308)
    }

    /// IsKeepAlive: the first Connection, then Proxy-Connection, token that is keep-alive or close decides;
    /// without one, HTTP/1.1 and later keep alive and HTTP/1.0 does not.
    pub fn is_keep_alive(&self) -> bool {
        if self.http_version < HttpVersion::new(1, 0) {
            return false;
        }
        for header in [&b"connection"[..], b"proxy-connection"] {
            let mut iterator = 0;
            while let Some(token) = self.enumerate_header(&mut iterator, header) {
                if token.eq_ignore_ascii_case(b"keep-alive") {
                    return true;
                }
                if token.eq_ignore_ascii_case(b"close") {
                    return false;
                }
            }
        }
        self.http_version != HttpVersion::new(1, 0)
    }

    /// GetContentLength: Content-Length as GetInt64HeaderValue reads it.
    pub fn get_content_length(&self) -> Option<u64> {
        self.get_int64_header_value(b"content-length")
            .map(|length| u64::try_from(length).expect("GetInt64HeaderValue answers no negative"))
    }

    /// GetInt64HeaderValue: the first value of `header` as a non-negative decimal int64, with no sign.
    pub fn get_int64_header_value(&self, header: &[u8]) -> Option<i64> {
        let mut iter = 0;
        let value = self.enumerate_header(&mut iter, header)?;
        if value.is_empty() || value[0] == b'+' {
            return None;
        }
        let (result, ok) = std::str::from_utf8(value).map_or((0, false), string_to_int64);
        (ok && result >= 0).then_some(result)
    }

    /// IsChunkEncoded: Transfer-Encoding: chunked on HTTP/1.1 or later; an HTTP/1.0 one is spurious.
    pub fn is_chunk_encoded(&self) -> bool {
        self.http_version >= HttpVersion::new(1, 1)
            && self.has_header_value(b"Transfer-Encoding", b"chunked")
    }

    pub fn get_http_version(&self) -> HttpVersion {
        self.http_version
    }

    pub fn response_code(&self) -> i32 {
        self.response_code
    }

    pub fn raw_headers(&self) -> &[u8] {
        &self.raw_headers
    }

    /// MergeWithHeaders: `raw_headers` (a status line and its NUL) followed by each header line whose lower-case
    /// name is not in `headers_to_remove`, with all its values, parsed anew.
    fn merge_with_headers(
        &mut self,
        mut raw_headers: Vec<u8>,
        headers_to_remove: &BTreeSet<Vec<u8>>,
    ) {
        let mut i = 0;
        while i < self.parsed.len() {
            debug_assert!(!self.parsed[i].is_continuation());
            // The header's last value: the entry before the next header's first.
            let mut k = i;
            while k + 1 < self.parsed.len() && self.parsed[k + 1].is_continuation() {
                k += 1;
            }
            let name = self.header_name(&self.parsed[i]).to_ascii_lowercase();
            if !headers_to_remove.contains(&name) {
                raw_headers.extend_from_slice(
                    &self.raw_headers[self.parsed[i].name_begin..self.parsed[k].value_end],
                );
                raw_headers.push(0);
            }
            i = k + 1;
        }
        raw_headers.push(0);
        self.raw_headers.clear();
        self.parsed.clear();
        self.parse(&raw_headers);
    }

    /// The status line with its NUL, the start of a block MergeWithHeaders completes.
    fn status_line_block(&self) -> Vec<u8> {
        let end = self
            .raw_headers
            .iter()
            .position(|&c| c == 0)
            .expect("the raw block's status line ends in a NUL");
        self.raw_headers[..=end].to_vec()
    }

    /// RemoveHeader: every line of `name`, compared case-insensitively.
    pub fn remove_header(&mut self, name: &[u8]) {
        self.remove_headers(&[name]);
    }

    /// RemoveHeaders: every line of each of `header_names`, compared case-insensitively.
    pub fn remove_headers(&mut self, header_names: &[&[u8]]) {
        let to_remove = header_names
            .iter()
            .map(|n| n.to_ascii_lowercase())
            .collect();
        let new_raw_headers = self.status_line_block();
        self.merge_with_headers(new_raw_headers, &to_remove);
    }
}

/// net/http/http_response_headers_unittest.cc at 159.0.8154.112: the cases for what this file ports, case for
/// case. Each table's headers are written with LF line ends, which HeadersToRaw turns into NULs.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::http_response_headers_test_util::http_response_headers_to_simple_string as to_simple_string;

    /// HeadersToRaw: LF to NUL, and a final NUL after a non-empty block.
    fn headers_to_raw(headers: &[u8]) -> Vec<u8> {
        let mut raw: Vec<u8> = headers
            .iter()
            .map(|&c| if c == b'\n' { 0 } else { c })
            .collect();
        if !raw.is_empty() {
            raw.push(0);
        }
        raw
    }

    fn parse(headers: &[u8]) -> HttpResponseHeaders {
        HttpResponseHeaders::new(&headers_to_raw(headers))
    }

    type CommonRow = (
        &'static [u8],
        &'static [u8],
        HttpVersion,
        i32,
        &'static [u8],
    );

    /// TestCommon over kResponseHeadersTests.
    #[test]
    fn test_common() {
        let cases: &[CommonRow] = &[
        (b"HTTP/1.1    202   Accepted  \nContent-TYPE  : text/html; charset=utf-8  \nSet-Cookie: a \nSet-Cookie:   b \n", b"HTTP/1.1 202 Accepted\nContent-TYPE: text/html; charset=utf-8\nSet-Cookie: a\nSet-Cookie: b\n", HttpVersion::new(1, 1), 202, b"Accepted"),
        (b"HTTP/1.1    202   Accepted  \n  Content-TYPE  : text/html; charset=utf-8  \nSet-Cookie: a \nSet-Cookie:   b \n", b"HTTP/1.1 202 Accepted\nSet-Cookie: a\nSet-Cookie: b\n", HttpVersion::new(1, 1), 202, b"Accepted"),
        (b"HTTP/1.0 404 Not   found  \n", b"HTTP/1.0 404 Not   found\n", HttpVersion::new(1, 0), 404, b"Not   found"),
        (b"HTTP/1.1 200 OK\nHeader1 :          \nHeader2: \nHeader3:\nHeader4\nHeader5    :\n", b"HTTP/1.1 200 OK\nHeader1: \nHeader2: \nHeader3: \nHeader5: \n", HttpVersion::new(1, 1), 200, b"OK"),
        (b"hTtP/0.9 201\nContent-TYPE: text/html; charset=utf-8\n", b"HTTP/1.0 201\nContent-TYPE: text/html; charset=utf-8\n", HttpVersion::new(1, 0), 201, b""),
        (b"hTtP/0.9 200 OK\n", b"HTTP/0.9 200 OK\n", HttpVersion::new(0, 9), 200, b"OK"),
        (b"HTTP/1.1 201\nContent-TYPE: text/html; charset=utf-8\n", b"HTTP/1.1 201\nContent-TYPE: text/html; charset=utf-8\n", HttpVersion::new(1, 1), 201, b""),
        (b"SCREWED_UP_STATUS_LINE\nContent-TYPE: text/html; charset=utf-8\n", b"HTTP/1.0 200 OK\nContent-TYPE: text/html; charset=utf-8\n", HttpVersion::new(1, 0), 200, b"OK"),
        (b"Foo bar.", b"HTTP/1.0 200\n", HttpVersion::new(1, 0), 200, b""),
        (b"HTTP/1.1 -1  Unknown\n", b"HTTP/1.1 200\n", HttpVersion::new(1, 1), 200, b""),
        (b"", b"HTTP/1.0 200 OK\n", HttpVersion::new(1, 0), 200, b"OK"),
        (b"HTTP/1.1    202   Accepted  \nfoo: bar\n: a \n : b\nbaz: blat \n", b"HTTP/1.1 202 Accepted\nfoo: bar\nbaz: blat\n", HttpVersion::new(1, 1), 202, b"Accepted"),
        (b"HTTP/1.1    202   Accepted  \nfoo:   \nbar:\nbaz: blat \nzip:\n", b"HTTP/1.1 202 Accepted\nfoo: \nbar: \nbaz: blat\nzip: \n", HttpVersion::new(1, 1), 202, b"Accepted"),
        (b"\n   \n", b"HTTP/1.0 200 OK\n", HttpVersion::new(1, 0), 200, b"OK"),
        (b"HTTP/1.1 200 OK\nSet-Cookie: x=1\nSet-Cookie: y=2\n", b"HTTP/1.1 200 OK\nSet-Cookie: x=1\nSet-Cookie: y=2\n", HttpVersion::new(1, 1), 200, b"OK"),
        (b"HTTP/1.1 200 OK\nCache-control: private\ncache-Control: no-store\n", b"HTTP/1.1 200 OK\nCache-control: private\ncache-Control: no-store\n", HttpVersion::new(1, 1), 200, b"OK"),
        (b"HTTP/1.1 200 OK\nCache-Control: private, no-store\n", b"HTTP/1.1 200 OK\nCache-Control: private, no-store\n", HttpVersion::new(1, 1), 200, b"OK"),
        (b" 200 Yes\n", b"HTTP/1.0 200 Yes\n", HttpVersion::new(1, 0), 200, b"Yes"),
        (b"HTTP\n", b"HTTP/1.0 200 OK\n", HttpVersion::new(1, 0), 200, b"OK"),
        (b"HTTP 404 No\n", b"HTTP/1.0 404 No\n", HttpVersion::new(1, 0), 404, b"No"),
        (b"HTTP/1 304 Not Friday\n", b"HTTP/1.0 304 Not Friday\n", HttpVersion::new(1, 0), 304, b"Not Friday"),
        (b"HTTP/234.01 204 Nothing here\n", b"HTTP/2.0 204 Nothing here\n", HttpVersion::new(2, 0), 204, b"Nothing here"),
        (b"HTTP/1 302.1 Bad parse\n", b"HTTP/1.1 302 .1 Bad parse\n", HttpVersion::new(1, 1), 302, b".1 Bad parse"),
        (b"HTTP/1 410 Gone in 0.1 seconds\n", b"HTTP/1.1 410 Gone in 0.1 seconds\n", HttpVersion::new(1, 1), 410, b"Gone in 0.1 seconds"),
        (b"HTTP/1.1 426Smush\n", b"HTTP/1.1 426 Smush\n", HttpVersion::new(1, 1), 426, b"Smush"),
        (b"HTTP/1.1\t500 204 Bad\n", b"HTTP/1.1 204 Bad\n", HttpVersion::new(1, 1), 204, b"Bad"),
        (b"HTTP/1.1ignored 201 Not ignored\n", b"HTTP/1.1 201 Not ignored\n", HttpVersion::new(1, 1), 201, b"Not ignored"),
        (b"HTTP/1.1 501\tStatus\t\n", b"HTTP/1.1 501 \tStatus\t\n", HttpVersion::new(1, 1), 501, b"\tStatus\t"),
        (b"HTTP/1.1 0 Zero\n", b"HTTP/1.1 0 Zero\n", HttpVersion::new(1, 1), 0, b"Zero"),
        (b"HTTP/1.1 20230904 Monday\n", b"HTTP/1.1 20230904 Monday\n", HttpVersion::new(1, 1), 20230904, b"Monday"),
        (b"HTTP/1.1 9123456789 Overflow\n", b"HTTP/1.1 9123456789 Overflow\n", HttpVersion::new(1, 1), 2147483647, b"Overflow"),
        ];
        for &(raw, expected, version, code, text) in cases {
            let parsed = parse(raw);
            let raw = String::from_utf8_lossy(raw);
            assert_eq!(
                String::from_utf8_lossy(&to_simple_string(&parsed)),
                String::from_utf8_lossy(expected),
                "{raw:?}"
            );
            assert_eq!(parsed.get_http_version(), version, "{raw:?}");
            assert_eq!(parsed.response_code(), code, "{raw:?}");
            assert_eq!(parsed.get_status_text(), text, "{raw:?}");
        }
    }

    /// Commas inside quotes do not separate values, and whitespace after a value is trimmed.
    #[test]
    fn enumerate_header_coalesced() {
        let parsed = parse(
            b"HTTP/1.1 200 OK\nCache-control:,,private , no-cache=\"set-cookie,server\",\n\
              cache-Control: no-store\ncache-Control:\n",
        );
        let mut iter = 0;
        for expected in [
            &b""[..],
            b"",
            b"private",
            b"no-cache=\"set-cookie,server\"",
            b"",
            b"no-store",
            b"",
        ] {
            assert_eq!(
                parsed.enumerate_header(&mut iter, b"cache-control"),
                Some(expected)
            );
        }
        assert_eq!(parsed.enumerate_header(&mut iter, b"cache-control"), None);
    }

    /// WWW-Authenticate's commas do not separate values.
    #[test]
    fn enumerate_header_challenge() {
        let parsed = parse(
            b"HTTP/1.1 401 OK\nWWW-Authenticate:Digest realm=foobar, nonce=x, domain=y\n\
              WWW-Authenticate:Basic realm=quatar\n",
        );
        let mut iter = 0;
        assert_eq!(
            parsed.enumerate_header(&mut iter, b"WWW-Authenticate"),
            Some(&b"Digest realm=foobar, nonce=x, domain=y"[..])
        );
        assert_eq!(
            parsed.enumerate_header(&mut iter, b"WWW-Authenticate"),
            Some(&b"Basic realm=quatar"[..])
        );
        assert_eq!(
            parsed.enumerate_header(&mut iter, b"WWW-Authenticate"),
            None
        );
    }

    /// A date's comma does not separate values.
    #[test]
    fn enumerate_header_date_valued() {
        let parsed = parse(
            b"HTTP/1.1 200 OK\nDate: Tue, 07 Aug 2007 23:10:55 GMT\n\
              Last-Modified: Wed, 01 Aug 2007 23:23:45 GMT\n",
        );
        assert_eq!(
            parsed.get_first_header(b"date"),
            Some(&b"Tue, 07 Aug 2007 23:10:55 GMT"[..])
        );
        assert_eq!(
            parsed.get_first_header(b"last-modified"),
            Some(&b"Wed, 01 Aug 2007 23:23:45 GMT"[..])
        );
    }

    #[test]
    fn enumerate_header_lines() {
        let cases: &[(&[u8], &[u8])] = &[
            (b"HTTP/1.1 200 OK\n", b""),
            (b"HTTP/1.1 200 OK\nFoo: 1\n", b"Foo: 1\n"),
            (
                b"HTTP/1.1 200 OK\nFoo: 1\nBar: 2\nFoo: 3\n",
                b"Foo: 1\nBar: 2\nFoo: 3\n",
            ),
            (b"HTTP/1.1 200 OK\nFoo: 1, 2, 3\n", b"Foo: 1, 2, 3\n"),
            (
                b"HTTP/1.1 200 OK\nFoo: ,, 1,, 2, 3,, \n",
                b"Foo: ,, 1,, 2, 3,,\n",
            ),
        ];
        for &(headers, expected_lines) in cases {
            let parsed = parse(headers);
            let mut lines = Vec::new();
            let mut iter = 0;
            while let Some((name, value)) = parsed.enumerate_header_lines(&mut iter) {
                lines.extend_from_slice(name);
                lines.extend_from_slice(b": ");
                lines.extend_from_slice(value);
                lines.push(b'\n');
            }
            assert_eq!(lines, expected_lines);
        }
    }

    #[test]
    fn is_redirect() {
        let cases: &[(&[u8], &[u8], bool)] = &[
            (b"HTTP/1.1 200 OK\n", b"", false),
            (
                b"HTTP/1.1 301 Moved\nLocation: http://foopy/\n",
                b"http://foopy/",
                true,
            ),
            (b"HTTP/1.1 301 Moved\nLocation: \t \n", b"", false),
            (
                b"HTTP/1.1 301 Moved\nLocation: http://foo/\nLocation: http://bar/\n",
                b"http://foo/",
                true,
            ),
            (
                b"HTTP/1.1 301 Moved\nLocation: \nLocation: http://bar/\n",
                b"http://bar/",
                true,
            ),
            (
                b"HTTP/1.1 301 Moved\nLocation: http://foo/bar,baz.html\n",
                b"http://foo/bar,baz.html",
                true,
            ),
            (
                b"HTTP/1.1 301 Moved\nLocation: http://foo/bar?key=\xe4\xf6\xfc\n",
                b"http://foo/bar?key=%E4%F6%FC",
                true,
            ),
            (
                b"HTTP/1.1 301 Moved\nLocation: http://foo/bar?key=\x81^\xd8\xbf\n",
                b"http://foo/bar?key=%81^%D8%BF",
                true,
            ),
            (
                b"HTTP/1.1 301 Moved\nLocation: http://foo/bar?key=\x82@\xbd\xc4\n",
                b"http://foo/bar?key=%82@%BD%C4",
                true,
            ),
            (
                b"HTTP/1.1 301 Moved\nLocation: http://foo/bar?key=\x83\\\x82]\xcb\xd7\n",
                b"http://foo/bar?key=%83\\%82]%CB%D7",
                true,
            ),
        ];
        for &(headers, location, is_redirect) in cases {
            let got = parse(headers).is_redirect();
            assert_eq!(got.is_some(), is_redirect);
            assert_eq!(got.unwrap_or_default(), location);
        }
    }

    #[test]
    fn get_content_length() {
        let cases: &[(&[u8], Option<u64>)] = &[
            (b"HTTP/1.1 200 OK\n", None),
            (b"HTTP/1.1 200 OK\nContent-Length: 0\n", Some(0)),
            (b"HTTP/1.1 200 OK\nContent-Length: 10\n", Some(10)),
            (b"HTTP/1.1 200 OK\nContent-Length: \n", None),
            (b"HTTP/1.1 200 OK\nContent-Length: abc\n", None),
            (b"HTTP/1.1 200 OK\nContent-Length: -10\n", None),
            (b"HTTP/1.1 200 OK\nContent-Length:  +10\n", None),
            (b"HTTP/1.1 200 OK\nContent-Length: 23xb5\n", None),
            (b"HTTP/1.1 200 OK\nContent-Length: 0xA\n", None),
            (b"HTTP/1.1 200 OK\nContent-Length: 010\n", Some(10)),
            (
                b"HTTP/1.1 200 OK\nContent-Length: 40000000000000000000\n",
                None,
            ),
            (b"HTTP/1.1 200 OK\nContent-Length:       10\n", Some(10)),
            (b"HTTP/1.1 200 OK\nContent-Length: 10  \n", Some(10)),
            (b"HTTP/1.1 200 OK\nContent-Length: \t10\n", Some(10)),
            (b"HTTP/1.1 200 OK\nContent-Length: \x0b10\n", None),
            (b"HTTP/1.1 200 OK\nContent-Length: \x0c10\n", None),
            (b"HTTP/1.1 200 OK\ncOnTeNt-LENgth: 33\n", Some(33)),
            (b"HTTP/1.1 200 OK\nContent-Length: 34\r\n", None),
        ];
        for &(headers, expected_len) in cases {
            assert_eq!(
                parse(headers).get_content_length(),
                expected_len,
                "{:?}",
                String::from_utf8_lossy(headers)
            );
        }
    }

    #[test]
    fn get_int64_header_value() {
        let cases: &[(&[u8], Option<i64>)] = &[
            (b"HTTP/1.1 200 OK\n", None),
            (b"HTTP/1.1 200 OK\nNot-Header: 10\n", None),
            (b"HTTP/1.1 200 OK\nHeader: 0\n", Some(0)),
            (b"HTTP/1.1 200 OK\nHeader: 10\n", Some(10)),
            (b"HTTP/1.1 200 OK\nHeader: \n", None),
            (b"HTTP/1.1 200 OK\nHeader: abc\n", None),
            (b"HTTP/1.1 200 OK\nHeader: -10\n", None),
            (b"HTTP/1.1 200 OK\nHeader:  +10\n", None),
            (b"HTTP/1.1 200 OK\nHeader: 23xb5\n", None),
            (b"HTTP/1.1 200 OK\nHeader: 0xA\n", None),
            (b"HTTP/1.1 200 OK\nHeader: 010\n", Some(10)),
            (b"HTTP/1.1 200 OK\nHeader: 40000000000000000000\n", None),
            (b"HTTP/1.1 200 OK\nHeader:       10\n", Some(10)),
            (b"HTTP/1.1 200 OK\nHeader: 10  \n", Some(10)),
            (b"HTTP/1.1 200 OK\nHeader: \t10\n", Some(10)),
            (b"HTTP/1.1 200 OK\nHeader: \x0b10\n", None),
            (b"HTTP/1.1 200 OK\nHeader: \x0c10\n", None),
            (b"HTTP/1.1 200 OK\nhEaDeR: 33\n", Some(33)),
            (b"HTTP/1.1 200 OK\nHeader: 34\r\n", None),
            (b"HTTP/1.1 200 OK\nBar: 1\nHeader: 34\nFoo: 10\n", Some(34)),
            (
                b"HTTP/1.1 200 OK\nHeader: 1\nHeader: 2\nHeader: 3\n",
                Some(1),
            ),
            (b"HTTP/1.1 200 OK\nHeader: 1, 2, 3\n", Some(1)),
        ];
        for &(headers, expected) in cases {
            assert_eq!(
                parse(headers).get_int64_header_value(b"heaDer"),
                expected,
                "{:?}",
                String::from_utf8_lossy(headers)
            );
        }
    }

    #[test]
    fn is_keep_alive() {
        let cases: &[(&[u8], bool)] = &[
            (b"HTTP/0.9 200 OK", false),
            (b"HTTP/0.9 200 OK\nconnection: keep-alive\n", true),
            (b"HTTP/1.1 200 OK\n", true),
            (b"HTTP/1.0 200 OK\n", false),
            (b"HTTP/1.0 200 OK\nconnection: close\n", false),
            (b"HTTP/1.0 200 OK\nconnection: keep-alive\n", true),
            (b"HTTP/1.0 200 OK\nconnection: kEeP-AliVe\n", true),
            (b"HTTP/1.0 200 OK\nconnection: keep-aliveX\n", false),
            (b"HTTP/1.1 200 OK\nconnection: close\n", false),
            (b"HTTP/1.1 200 OK\nconnection: keep-alive\n", true),
            (b"HTTP/1.0 200 OK\nproxy-connection: close\n", false),
            (b"HTTP/1.0 200 OK\nproxy-connection: keep-alive\n", true),
            (b"HTTP/1.1 200 OK\nproxy-connection: close\n", false),
            (b"HTTP/1.1 200 OK\nproxy-connection: keep-alive\n", true),
            (b"HTTP/1.1 200 OK\nConnection: Upgrade, close\n", false),
            (b"HTTP/1.1 200 OK\nConnection: Upgrade, keep-alive\n", true),
            (
                b"HTTP/1.1 200 OK\nConnection: Upgrade\nConnection: close\n",
                false,
            ),
            (
                b"HTTP/1.1 200 OK\nConnection: Upgrade\nConnection: keep-alive\n",
                true,
            ),
            (b"HTTP/1.1 200 OK\nConnection: close, Upgrade\n", false),
            (b"HTTP/1.1 200 OK\nConnection: keep-alive, Upgrade\n", true),
            (
                b"HTTP/1.1 200 OK\nConnection: Upgrade\nProxy-Connection: close\n",
                false,
            ),
            (
                b"HTTP/1.1 200 OK\nConnection: Upgrade\nProxy-Connection: keep-alive\n",
                true,
            ),
            (
                b"HTTP/1.1 200 OK\nConnection: close\nConnection: keep-alive\n",
                false,
            ),
            (
                b"HTTP/1.1 200 OK\nConnection: keep-alive\nConnection: close\n",
                true,
            ),
            (
                b"HTTP/1.0 200 OK\nConnection: close\nConnection: keep-alive\n",
                false,
            ),
            (
                b"HTTP/1.0 200 OK\nConnection: keep-alive\nConnection: close\n",
                true,
            ),
            (
                b"HTTP/1.0 200 OK\nProxy-Connection: keep-alive\nConnection: close\n",
                false,
            ),
            (
                b"HTTP/1.1 200 OK\nProxy-Connection: close\nConnection: keep-alive\n",
                true,
            ),
            (
                b"HTTP/1.1 200 OK\nProxy-Connection: close\nConnection: Transfer-Encoding\n",
                false,
            ),
        ];
        for &(headers, expected) in cases {
            assert_eq!(
                parse(headers).is_keep_alive(),
                expected,
                "{:?}",
                String::from_utf8_lossy(headers)
            );
        }
    }

    #[test]
    fn get_normalized_header_with_empty_values() {
        let parsed = parse(b"HTTP/1.1 200 OK\na:\nb: \nc:*\nd: *\ne:    \na: \nb:*\nc:\nd:*\na:\n");
        assert_eq!(
            parsed.get_normalized_header(b"a").as_deref(),
            Some(&b", , "[..])
        );
        assert_eq!(
            parsed.get_normalized_header(b"b").as_deref(),
            Some(&b", *"[..])
        );
        assert_eq!(
            parsed.get_normalized_header(b"c").as_deref(),
            Some(&b"*, "[..])
        );
        assert_eq!(
            parsed.get_normalized_header(b"d").as_deref(),
            Some(&b"*, *"[..])
        );
        assert_eq!(
            parsed.get_normalized_header(b"e").as_deref(),
            Some(&b""[..])
        );
        assert_eq!(parsed.get_normalized_header(b"f"), None);
    }

    #[test]
    fn get_normalized_header_with_commas() {
        let parsed = parse(b"HTTP/1.1 200 OK\na: foo, bar\nb: , foo, bar,\nc: ,,,\nd:  ,  ,  ,  \ne:\t,\t,\t,\t\na: ,");
        assert_eq!(
            parsed.get_normalized_header(b"a").as_deref(),
            Some(&b"foo, bar, ,"[..])
        );
        assert_eq!(
            parsed.get_normalized_header(b"b").as_deref(),
            Some(&b", foo, bar,"[..])
        );
        assert_eq!(
            parsed.get_normalized_header(b"c").as_deref(),
            Some(&b",,,"[..])
        );
        assert_eq!(
            parsed.get_normalized_header(b"d").as_deref(),
            Some(&b",  ,  ,"[..])
        );
        assert_eq!(
            parsed.get_normalized_header(b"e").as_deref(),
            Some(&b",\t,\t,"[..])
        );
        assert_eq!(parsed.get_normalized_header(b"f"), None);
    }

    #[test]
    fn try_to_create_with_nul() {
        let headers = b"HTTP/1.1 200 OK\0Content-Type: application/octet-stream\0\0";
        assert_eq!(HttpResponseHeaders::try_to_create(headers), None);
    }

    /// RemoveHeaderTest over kRemoveHeaderTests.
    #[test]
    fn remove_header() {
        let cases: [(&[u8], &[u8], &[u8]); 2] = [
            (
                b"HTTP/1.1 200 OK\nconnection: keep-alive\nCache-control: max-age=10000\nContent-Length: 450\n",
                b"Content-Length",
                b"HTTP/1.1 200 OK\nconnection: keep-alive\nCache-control: max-age=10000\n",
            ),
            (
                b"HTTP/1.1 200 OK\nconnection: keep-alive  \nContent-Length  : 450  \nCache-control: max-age=10000\n",
                b"Content-Length",
                b"HTTP/1.1 200 OK\nconnection: keep-alive\nCache-control: max-age=10000\n",
            ),
        ];
        for (orig_headers, to_remove, expected_headers) in cases {
            let mut parsed = parse(orig_headers);
            parsed.remove_header(to_remove);
            assert_eq!(to_simple_string(&parsed), expected_headers);
        }
    }

    /// RemoveHeadersTest over kRemoveHeadersTests.
    #[test]
    fn remove_headers() {
        type Row = (&'static [u8], &'static [&'static [u8]], &'static [u8]);
        let cases: [Row; 3] = [
            (
                b"HTTP/1.1 200 OK\nconnection: keep-alive\nCache-control: max-age=10000\nContent-Length: 450\n",
                &[b"Content-Length", b"CACHE-control"],
                b"HTTP/1.1 200 OK\nconnection: keep-alive\n",
            ),
            (
                b"HTTP/1.1 200 OK\nconnection: keep-alive\nContent-Length: 450\n",
                &[b"foo", b"bar"],
                b"HTTP/1.1 200 OK\nconnection: keep-alive\nContent-Length: 450\n",
            ),
            (
                b"HTTP/1.1 404 Kinda not OK\nconnection: keep-alive  \n",
                &[],
                b"HTTP/1.1 404 Kinda not OK\nconnection: keep-alive\n",
            ),
        ];
        for (orig_headers, to_remove, expected_headers) in cases {
            let mut parsed = parse(orig_headers);
            parsed.remove_headers(to_remove);
            assert_eq!(to_simple_string(&parsed), expected_headers);
        }
    }
}
