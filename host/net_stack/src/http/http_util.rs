//! Chromium net/http/http_util.cc at 159.0.8154.112, the part HTTP/1.1 response parsing and request headers use:
//! LWS and token classes, the header-block locators, AssembleRawHeaders, the header, value and name-value pair
//! iterators with Unquote, the request line, and the Accept-Encoding and Content-Encoding parsers
//! HttpNetworkTransaction's ContentEncodingsValid reads.
//! Header bytes are bytes, not text: a server may send any octet but CR, LF and NUL in a value.
//!
//! Named residual. Not covered: HttpUtil's other parsers (content type, ranges, Retry-After, validators) and the request-side helpers (IsSafeHeader, the forbidden header lists,
//! Accept-Language). Next diff: each with the consumer that calls it, beginning with the response headers'
//! content type for the network process's replies. Absence shows as a reply field the zone has to parse itself.

use std::collections::BTreeSet;

use crate::base::string_tokenizer::StringTokenizer;
use crate::base::url_util::simplify_url_for_request;
use url::Url;

use super::http_response_headers::HttpResponseHeaders;

/// GenerateRequestLine: "<method> <target> HTTP/1.1\r\n", whose target is the path and query, or for a GET
/// through an HTTP proxy the absolute URL (RFC 9112 §3.2 request target).
pub fn generate_request_line(method: &[u8], url: &Url, is_for_get_to_http_proxy: bool) -> Vec<u8> {
    let path = if is_for_get_to_http_proxy {
        spec_for_request(url)
    } else {
        url.target().to_owned()
    };
    [method, b" ", path.as_bytes(), b" HTTP/1.1\r\n"].concat()
}

/// SpecForRequest: a valid http(s) or ws(s) URL as a request names it.
pub fn spec_for_request(url: &Url) -> String {
    debug_assert!(
        matches!(url.scheme(), "http" | "https" | "ws" | "wss"),
        "SpecForRequest of {url}, not an http(s) or ws(s) URL"
    );
    simplify_url_for_request(url).to_string()
}

/// IsLWS: linear white space, SP or HT (HTTP_LWS).
pub fn is_lws(c: u8) -> bool {
    c == b' ' || c == b'\t'
}

/// TrimLWS over offsets: narrows [begin_offset, end_offset) of `string` past its leading and trailing LWS.
pub fn trim_lws_offsets(string: &[u8], begin_offset: &mut usize, end_offset: &mut usize) {
    while *begin_offset < *end_offset && is_lws(string[*begin_offset]) {
        *begin_offset += 1;
    }
    while *begin_offset < *end_offset && is_lws(string[*end_offset - 1]) {
        *end_offset -= 1;
    }
}

/// TrimLWS: `string` without its leading and trailing LWS.
pub fn trim_lws(string: &[u8]) -> &[u8] {
    let (mut begin, mut end) = (0, string.len());
    trim_lws_offsets(string, &mut begin, &mut end);
    &string[begin..end]
}

/// IsTokenChar: a tchar of RFC 9110 §5.6.2: a visible ASCII byte that is not a separator.
pub fn is_token_char(c: u8) -> bool {
    !(c >= 0x7f
        || c <= 0x20
        || matches!(
            c,
            b'(' | b')'
                | b'<'
                | b'>'
                | b'@'
                | b','
                | b';'
                | b':'
                | b'\\'
                | b'"'
                | b'/'
                | b'['
                | b']'
                | b'?'
                | b'='
                | b'{'
                | b'}'
        ))
}

/// IsToken: one or more tchars.
pub fn is_token(string: &[u8]) -> bool {
    !string.is_empty() && string.iter().all(|&c| is_token_char(c))
}

/// IsParmName: a parmname of RFC 5987 §3.2.1, a token without '*', '\'' or '%'.
pub fn is_parm_name(string: &[u8]) -> bool {
    !string.is_empty()
        && string
            .iter()
            .all(|&c| is_token_char(c) && c != b'*' && c != b'\'' && c != b'%')
}

/// IsValidHeaderName: a token.
pub fn is_valid_header_name(name: &[u8]) -> bool {
    is_token(name)
}

/// IsValidHeaderValue: no NUL, CR or LF.
pub fn is_valid_header_value(value: &[u8]) -> bool {
    !value.iter().any(|&c| c == 0 || c == b'\r' || c == b'\n')
}

/// IsNonCoalescingHeader: a header whose values may hold commas, so several of its lines are not one
/// comma-separated list: dates, Location, Retry-After, Set-Cookie, the authentication challenges, and
/// Strict-Transport-Security, whose first line alone counts.
pub fn is_non_coalescing_header(name: &[u8]) -> bool {
    const K_NON_COALESCING_HEADERS: [&[u8]; 9] = [
        b"date",
        b"expires",
        b"last-modified",
        b"location",
        b"retry-after",
        b"set-cookie",
        b"www-authenticate",
        b"proxy-authenticate",
        b"strict-transport-security",
    ];
    K_NON_COALESCING_HEADERS
        .iter()
        .any(|header| name.eq_ignore_ascii_case(header))
}

/// LocateStartOfStatusLine: where "http" (any case) starts within the first five bytes, allowing four bytes of
/// slop before the status line; None if it does not.
pub fn locate_start_of_status_line(buf: &[u8]) -> Option<usize> {
    const SLOP: usize = 4;
    const HTTP_LEN: usize = 4;
    if buf.len() < HTTP_LEN {
        return None;
    }
    let i_max = (buf.len() - HTTP_LEN).min(SLOP);
    (0..=i_max).find(|&i| buf[i..i + HTTP_LEN].eq_ignore_ascii_case(b"http"))
}

/// LocateEndOfHeadersHelper: the offset just past the blank line that ends a header block, scanning from
/// `i`; a line break may be LF or CRLF. With `accept_empty_header_list`, a line break at `i` is a blank line.
fn locate_end_of_headers_helper(
    buf: &[u8],
    i: usize,
    accept_empty_header_list: bool,
) -> Option<usize> {
    let (mut last_c, mut was_lf) = if accept_empty_header_list {
        (b'\n', true)
    } else {
        (0, false)
    };
    for (j, &c) in buf.iter().enumerate().skip(i) {
        if c == b'\n' {
            if was_lf {
                return Some(j + 1);
            }
            was_lf = true;
        } else if c != b'\r' || last_c != b'\n' {
            was_lf = false;
        }
        last_c = c;
    }
    None
}

/// LocateEndOfHeaders: the end of a status line and headers, the offset after their blank line.
pub fn locate_end_of_headers(buf: &[u8], i: usize) -> Option<usize> {
    locate_end_of_headers_helper(buf, i, false)
}

/// LocateEndOfAdditionalHeaders: as LocateEndOfHeaders for a block with no status line, which may be empty.
pub fn locate_end_of_additional_headers(buf: &[u8], i: usize) -> Option<usize> {
    locate_end_of_headers_helper(buf, i, true)
}

/// IsLineSegmentContinuable: a line that names a header, so a following line starting with LWS continues its
/// value; header names do not span lines.
fn is_line_segment_continuable(line: &[u8]) -> bool {
    let Some(colon) = line.iter().position(|&c| c == b':') else {
        return false;
    };
    let name = &line[..colon];
    !name.is_empty() && !is_lws(name[0])
}

/// AssembleRawHeaders: a response head as HttpResponseHeaders reads it. Slop before the status line is
/// dropped; every line ends in NUL instead of CR, LF or any run of them; a continuation line (one starting with
/// LWS after a line naming a header) joins its predecessor with a single SP; the block ends in two NULs. NULs
/// in the input are removed first, so none is read as a line end.
pub fn assemble_raw_headers(input: &[u8]) -> Vec<u8> {
    let mut raw_headers = Vec::with_capacity(input.len() + 2);
    let mut input = input;
    if let Some(status_begin_offset) = locate_start_of_status_line(input) {
        input = &input[status_begin_offset..];
    }
    let status_line_end = input
        .iter()
        .position(|&c| c == b'\r' || c == b'\n')
        .unwrap_or(input.len());
    raw_headers.extend_from_slice(&input[..status_line_end]);
    let input = &input[status_line_end..];

    let mut lines = StringTokenizer::new(input, b"\r\n");
    let mut prev_line_continuable = false;
    while lines.get_next() {
        let line = lines.token();
        if prev_line_continuable && is_lws(line[0]) {
            // Join the continuation, its leading LWS reduced to one SP.
            raw_headers.push(b' ');
            let start = line.iter().position(|&c| !is_lws(c)).unwrap_or(line.len());
            raw_headers.extend_from_slice(&line[start..]);
        } else {
            raw_headers.push(b'\n');
            raw_headers.extend_from_slice(line);
            prev_line_continuable = is_line_segment_continuable(line);
        }
    }
    raw_headers.extend_from_slice(b"\n\n");
    raw_headers.retain(|&c| c != 0);
    for c in &mut raw_headers {
        if *c == b'\n' {
            *c = 0;
        }
    }
    raw_headers
}

/// HeadersIterator: the header lines of a block, each line split at any byte of `line_delimiter`. A line
/// without a colon, or whose name is empty, starts with LWS or is not a token, is skipped. Offsets are into
/// `headers`; the name and the values are LWS-trimmed.
pub struct HeadersIterator<'a> {
    headers: &'a [u8],
    lines: StringTokenizer<'a>,
    name_begin: usize,
    name_end: usize,
    values_begin: usize,
    values_end: usize,
}

impl<'a> HeadersIterator<'a> {
    pub fn new(headers: &'a [u8], line_delimiter: &[u8]) -> Self {
        Self {
            headers,
            lines: StringTokenizer::new(headers, line_delimiter),
            name_begin: 0,
            name_end: 0,
            values_begin: 0,
            values_end: 0,
        }
    }

    /// GetNext: advances to the next well-formed header line; false once none is left.
    pub fn get_next(&mut self) -> bool {
        while self.lines.get_next() {
            self.name_begin = self.lines.token_begin();
            self.values_end = self.lines.token_end();
            let Some(colon) = self.lines.token().iter().position(|&c| c == b':') else {
                continue;
            };
            let colon = colon + self.name_begin;
            self.name_end = colon;
            // A name starting with LWS would be a continuation, which AssembleRawHeaders has already joined.
            if self.name_begin == self.name_end || is_lws(self.headers[self.name_begin]) {
                continue;
            }
            trim_lws_offsets(self.headers, &mut self.name_begin, &mut self.name_end);
            assert!(
                self.name_begin < self.name_end,
                "a name not starting with LWS keeps a byte"
            );
            if !is_token(self.name()) {
                continue;
            }
            self.values_begin = colon + 1;
            trim_lws_offsets(self.headers, &mut self.values_begin, &mut self.values_end);
            return true;
        }
        false
    }

    pub fn name_begin(&self) -> usize {
        self.name_begin
    }

    pub fn name_end(&self) -> usize {
        self.name_end
    }

    pub fn values_begin(&self) -> usize {
        self.values_begin
    }

    pub fn values_end(&self) -> usize {
        self.values_end
    }

    pub fn name(&self) -> &'a [u8] {
        &self.headers[self.name_begin..self.name_end]
    }

    pub fn values(&self) -> &'a [u8] {
        &self.headers[self.values_begin..self.values_end]
    }
}

/// ValuesIterator: the values of a header split at `delimiter` outside double quotes, each LWS-trimmed; empty
/// values are skipped when `ignore_empty_values`. Offsets are into `values`.
#[derive(Clone)]
pub struct ValuesIterator<'a> {
    values: &'a [u8],
    ignore_empty_values: bool,
    tokenizer: StringTokenizer<'a>,
    value_begin: usize,
    value_end: usize,
}

impl<'a> ValuesIterator<'a> {
    pub fn new(values: &'a [u8], delimiter: u8, ignore_empty_values: bool) -> Self {
        let mut tokenizer = StringTokenizer::new(values, &[delimiter]);
        tokenizer.set_quote_chars(b"\"");
        if !ignore_empty_values {
            tokenizer.set_options(crate::base::string_tokenizer::RETURN_EMPTY_TOKENS);
        }
        Self {
            values,
            ignore_empty_values,
            tokenizer,
            value_begin: 0,
            value_end: 0,
        }
    }

    pub fn get_next(&mut self) -> bool {
        while self.tokenizer.get_next() {
            self.value_begin = self.tokenizer.token_begin();
            self.value_end = self.tokenizer.token_end();
            trim_lws_offsets(self.values, &mut self.value_begin, &mut self.value_end);
            if !self.ignore_empty_values || self.value_begin != self.value_end {
                return true;
            }
        }
        false
    }

    pub fn value_begin(&self) -> usize {
        self.value_begin
    }

    pub fn value_end(&self) -> usize {
        self.value_end
    }

    pub fn value(&self) -> &'a [u8] {
        &self.values[self.value_begin..self.value_end]
    }
}

/// IsQuote: only the double quote quotes; a single quote is an ordinary character.
fn is_quote(c: u8) -> bool {
    c == b'"'
}

/// UnquoteImpl: `s` without its surrounding double quotes and with each quoted-pair (RFC 9110 §5.6.4) unescaped.
/// None when `s` is not a quoted string; under `strict_quotes`, also when an unescaped quote or an escaped
/// terminal quote is inside.
fn unquote_impl(s: &[u8], strict_quotes: bool) -> Option<Vec<u8>> {
    let (&first, _) = s.split_first()?;
    if !is_quote(first) || s.len() < 2 || s[0] != s[s.len() - 1] {
        return None;
    }
    let mut prev_escape = false;
    let mut unescaped = Vec::with_capacity(s.len() - 2);
    for &c in &s[1..s.len() - 1] {
        if c == b'\\' && !prev_escape {
            prev_escape = true;
            continue;
        }
        if strict_quotes && !prev_escape && is_quote(c) {
            return None;
        }
        prev_escape = false;
        unescaped.push(c);
    }
    if strict_quotes && prev_escape {
        return None;
    }
    Some(unescaped)
}

/// Unquote: `s` unquoted, or `s` itself when it is not a quoted string.
pub fn unquote(s: &[u8]) -> Vec<u8> {
    unquote_impl(s, false).unwrap_or_else(|| s.to_vec())
}

/// StrictUnquote: `s` unquoted; None when it is not a well-formed quoted string.
pub fn strict_unquote(s: &[u8]) -> Option<Vec<u8>> {
    unquote_impl(s, true)
}

/// NameValuePairsIterator::Values: whether a name may stand without `=` and a value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Values {
    NotRequired,
    Required,
}

/// NameValuePairsIterator::Quotes: whether a value with mismatched or misused quotes is a parse error.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quotes {
    StrictQuotes,
    NotStrict,
}

/// NameValuePairsIterator: the `name=value` pairs of a header value split at `delimiter` outside double
/// quotes. A value is a token or a quoted string, which `value` returns unquoted. A missing closing quote is
/// forgiven unless quotes are strict: the value is then everything after the opening quote.
#[derive(Clone)]
pub struct NameValuePairsIterator<'a> {
    props: ValuesIterator<'a>,
    valid: bool,
    name: &'a [u8],
    value: &'a [u8],
    unquoted_value: Vec<u8>,
    value_is_quoted: bool,
    values_optional: bool,
    strict_quotes: bool,
}

impl<'a> NameValuePairsIterator<'a> {
    /// The iterator Chrome's two-argument constructor makes: values required, quotes not strict.
    pub fn new(value: &'a [u8], delimiter: u8) -> Self {
        Self::with_options(value, delimiter, Values::Required, Quotes::NotStrict)
    }

    pub fn with_options(
        value: &'a [u8],
        delimiter: u8,
        optional_values: Values,
        strict_quotes: Quotes,
    ) -> Self {
        Self {
            props: ValuesIterator::new(value, delimiter, true),
            valid: true,
            name: &[],
            value: &[],
            unquoted_value: Vec::new(),
            value_is_quoted: false,
            values_optional: optional_values == Values::NotRequired,
            strict_quotes: strict_quotes == Quotes::StrictQuotes,
        }
    }

    /// GetNext: advances to the next pair. False at the end, or on a pair that does not parse, after which
    /// `valid` is false. Either way every field is cleared, and GetNext is not called again.
    pub fn get_next(&mut self) -> bool {
        assert!(self.valid, "GetNext is not called after a parse error");
        if self.props.get_next() {
            self.valid = self.parse_name_value_pair(self.props.value());
            if self.valid {
                return true;
            }
        }
        self.name = &[];
        self.value = &[];
        self.unquoted_value.clear();
        self.value_is_quoted = false;
        false
    }

    pub fn valid(&self) -> bool {
        self.valid
    }

    pub fn name(&self) -> &'a [u8] {
        self.name
    }

    /// The value, unquoted when it was quoted.
    pub fn value(&self) -> &[u8] {
        if self.value_is_quoted {
            &self.unquoted_value
        } else {
            self.value
        }
    }

    pub fn value_is_quoted(&self) -> bool {
        self.value_is_quoted
    }

    /// The value before unquoting.
    pub fn raw_value(&self) -> &'a [u8] {
        self.value
    }

    /// ParseNameValuePair: `name=value`, `name = value`, `name="value"`, or `name` alone when values are optional.
    fn parse_name_value_pair(&mut self, name_value_pair: &'a [u8]) -> bool {
        let equals = name_value_pair.iter().position(|&c| c == b'=');
        if equals == Some(0) {
            return false;
        }
        if equals.is_none() && !self.values_optional {
            return false;
        }
        self.name = trim_lws(&name_value_pair[..equals.unwrap_or(name_value_pair.len())]);
        self.value = &[];
        self.value_is_quoted = false;
        self.unquoted_value.clear();

        let Some(equals) = equals else {
            return true;
        };
        if self.name.iter().any(|&c| is_quote(c)) {
            return false;
        }
        self.value = trim_lws(&name_value_pair[equals + 1..]);
        let Some((&first, _)) = self.value.split_first() else {
            return false;
        };
        if is_quote(first) {
            self.value_is_quoted = true;
            if self.strict_quotes {
                return match strict_unquote(self.value) {
                    Some(unquoted) => {
                        self.unquoted_value = unquoted;
                        true
                    }
                    None => false,
                };
            }
            if self.value[0] != self.value[self.value.len() - 1] || self.value.len() == 1 {
                // A missing closing quote: the value is what follows the opening one, and quoted-pairs stay.
                self.value_is_quoted = false;
                self.value = &self.value[1..];
            } else {
                self.unquoted_value = unquote(self.value);
            }
        }
        true
    }
}

/// HeadersContainMultipleCopiesOfField: whether `headers` has `field_name` more than once with values that
/// differ.
pub fn headers_contain_multiple_copies_of_field(
    headers: &HttpResponseHeaders,
    field_name: &[u8],
) -> bool {
    let mut it = 0;
    let Some(field_value) = headers.enumerate_header(&mut it, field_name) else {
        return false;
    };
    while let Some(field_value2) = headers.enumerate_header(&mut it, field_name) {
        if field_value != field_value2 {
            return true;
        }
    }
    false
}

/// net/http/http_util_unittest.cc at 159.0.8154.112: the cases for what this file ports, case for case.
/// ParseAcceptEncoding: the codings an Accept-Encoding value allows, lower-cased, with `identity`, and `gzip` and
/// `compress` mirrored to their `x-` spellings; `*` alone for an empty value. None for a value with a quote, a
/// parameter other than `q`, or a qvalue outside RFC 9110 §12.4.2's grammar. A coding with q=0 is left out.
pub fn parse_accept_encoding(accept_encoding: &[u8]) -> Option<BTreeSet<Vec<u8>>> {
    if accept_encoding.contains(&b'"') {
        return None;
    }
    let mut allowed_encodings = BTreeSet::new();
    let mut tokenizer = StringTokenizer::new(accept_encoding, b",");
    while let Some(entry) = tokenizer.get_next_token_view() {
        let entry = trim_lws(entry);
        let Some(semicolon_pos) = entry.iter().position(|&c| c == b';') else {
            if entry.iter().any(|&c| is_lws(c)) {
                return None;
            }
            allowed_encodings.insert(entry.to_ascii_lowercase());
            continue;
        };
        let encoding = trim_lws(&entry[..semicolon_pos]);
        if encoding.iter().any(|&c| is_lws(c)) {
            return None;
        }
        let params = trim_lws(&entry[semicolon_pos + 1..]);
        let equals_pos = params.iter().position(|&c| c == b'=')?;
        if !trim_lws(&params[..equals_pos]).eq_ignore_ascii_case(b"q") {
            return None;
        }
        let qvalue = trim_lws(&params[equals_pos + 1..]);
        match qvalue.first() {
            None => return None,
            Some(b'1') => {
                if !b"1.000".starts_with(qvalue) {
                    return None;
                }
                allowed_encodings.insert(encoding.to_ascii_lowercase());
                continue;
            }
            Some(b'0') => {}
            Some(_) => return None,
        }
        if qvalue.len() == 1 {
            continue;
        }
        if qvalue.len() <= 2 || qvalue.len() > 5 || qvalue[1] != b'.' {
            return None;
        }
        let digits = &qvalue[2..];
        if !digits.iter().all(u8::is_ascii_digit) {
            return None;
        }
        if digits.iter().any(|&c| c != b'0') {
            allowed_encodings.insert(encoding.to_ascii_lowercase());
        }
    }
    // RFC 9110 §12.5.3: a request without Accept-Encoding has no preference.
    if allowed_encodings.is_empty() {
        allowed_encodings.insert(b"*".to_vec());
        return Some(allowed_encodings);
    }
    allowed_encodings.insert(b"identity".to_vec());
    for (a, b) in [(&b"gzip"[..], &b"x-gzip"[..]), (b"compress", b"x-compress")] {
        if allowed_encodings.contains(a) || allowed_encodings.contains(b) {
            allowed_encodings.insert(a.to_vec());
            allowed_encodings.insert(b.to_vec());
        }
    }
    Some(allowed_encodings)
}

/// ParseContentEncoding: the codings a Content-Encoding value names, lower-cased; None for a value with a quote,
/// `=`, `;`, `*` or a coding holding LWS.
pub fn parse_content_encoding(content_encoding: &[u8]) -> Option<BTreeSet<Vec<u8>>> {
    if content_encoding.iter().any(|c| b"\"=;*".contains(c)) {
        return None;
    }
    let mut used_encodings = BTreeSet::new();
    let mut tokenizer = StringTokenizer::new(content_encoding, b",");
    while let Some(encoding) = tokenizer.get_next_token_view() {
        let encoding = trim_lws(encoding);
        if encoding.iter().any(|&c| is_lws(c)) {
            return None;
        }
        used_encodings.insert(encoding.to_ascii_lowercase());
    }
    Some(used_encodings)
}

#[cfg(test)]
mod tests {
    use super::*;
    use url::Url;

    #[test]
    fn headers_iterator() {
        let headers = b"foo: 1\t\r\nbar: hello world\r\nbaz: 3 \r\n";
        let mut it = HeadersIterator::new(headers, b"\r\n");
        for (name, values, offsets) in [
            ("foo", "1", [0, 3, 5, 6]),
            ("bar", "hello world", [9, 12, 14, 25]),
            ("baz", "3", [27, 30, 32, 33]),
        ] {
            assert!(it.get_next());
            assert_eq!(it.name(), name.as_bytes());
            assert_eq!(it.values(), values.as_bytes());
            assert_eq!(
                [
                    it.name_begin(),
                    it.name_end(),
                    it.values_begin(),
                    it.values_end()
                ],
                offsets
            );
        }
        assert!(!it.get_next());
    }

    #[test]
    fn headers_iterator_malformed_line() {
        let mut it = HeadersIterator::new(b"foo: 1\n: 2\n3\nbar: 4", b"\n");
        for (name, values, offsets) in [("foo", "1", [0, 3, 5, 6]), ("bar", "4", [13, 16, 18, 19])]
        {
            assert!(it.get_next());
            assert_eq!(it.name(), name.as_bytes());
            assert_eq!(it.values(), values.as_bytes());
            assert_eq!(
                [
                    it.name_begin(),
                    it.name_end(),
                    it.values_begin(),
                    it.values_end()
                ],
                offsets
            );
        }
        assert!(!it.get_next());
    }

    #[test]
    fn headers_iterator_malformed_name() {
        let mut it = HeadersIterator::new(b"[ignore me] /: 3\r\n", b"\r\n");
        assert!(!it.get_next());
    }

    #[test]
    fn headers_iterator_malformed_name_followed_by_valid_line() {
        let mut it = HeadersIterator::new(b"[ignore me] /: 3\r\nbar: 4\n", b"\r\n");
        assert!(it.get_next());
        assert_eq!(it.name(), b"bar");
        assert_eq!(it.values(), b"4");
        assert_eq!(
            [
                it.name_begin(),
                it.name_end(),
                it.values_begin(),
                it.values_end()
            ],
            [18, 21, 23, 24]
        );
        assert!(!it.get_next());
    }

    fn values_of(values: &[u8], ignore_empty_values: bool) -> Vec<(String, usize, usize)> {
        let mut it = ValuesIterator::new(values, b',', ignore_empty_values);
        let mut out = Vec::new();
        while it.get_next() {
            let value = String::from_utf8(it.value().to_vec()).expect("ASCII");
            out.push((value, it.value_begin(), it.value_end()));
        }
        out
    }

    fn rows(rows: &[(&str, usize, usize)]) -> Vec<(String, usize, usize)> {
        rows.iter().map(|&(v, b, e)| (v.to_owned(), b, e)).collect()
    }

    #[test]
    fn values_iterator() {
        let values = b" must-revalidate,   no-cache=\"foo, bar\"\t, private ";
        assert_eq!(
            values_of(values, true),
            rows(&[
                ("must-revalidate", 1, 16),
                ("no-cache=\"foo, bar\"", 20, 39),
                ("private", 42, 49)
            ])
        );
    }

    #[test]
    fn values_iterator_empty_values() {
        let values = b", foopy , \t ,,,";
        assert_eq!(values_of(values, true), rows(&[("foopy", 2, 7)]));
        assert_eq!(
            values_of(values, false),
            rows(&[
                ("", 0, 0),
                ("foopy", 2, 7),
                ("", 12, 12),
                ("", 13, 13),
                ("", 14, 14),
                ("", 15, 15)
            ])
        );
    }

    #[test]
    fn values_iterator_blanks() {
        assert_eq!(values_of(b" \t ", true), rows(&[]));
        assert_eq!(values_of(b" \t ", false), rows(&[("", 3, 3)]));
    }

    #[test]
    fn locate_end_of_headers_cases() {
        let cases: &[(&str, Option<usize>)] = &[
            ("\r\n", None),
            ("\n", None),
            ("\r", None),
            ("foo", None),
            ("\r\n\r\n", Some(4)),
            ("foo\r\nbar\r\n\r\n", Some(12)),
            ("foo\nbar\n\n", Some(9)),
            ("foo\r\nbar\r\n\r\njunk", Some(12)),
            ("foo\nbar\n\njunk", Some(9)),
            ("foo\nbar\n\r\njunk", Some(10)),
            ("foo\nbar\r\n\njunk", Some(10)),
        ];
        for &(input, expected) in cases {
            assert_eq!(
                locate_end_of_headers(input.as_bytes(), 0),
                expected,
                "{input:?}"
            );
        }
    }

    #[test]
    fn locate_end_of_additional_headers_cases() {
        let cases: &[(&str, Option<usize>)] = &[
            ("\r\n", Some(2)),
            ("\n", Some(1)),
            ("\r", None),
            ("foo", None),
            ("\r\n\r\n", Some(2)),
            ("foo\r\nbar\r\n\r\n", Some(12)),
            ("foo\nbar\n\n", Some(9)),
            ("foo\r\nbar\r\n\r\njunk", Some(12)),
            ("foo\nbar\n\njunk", Some(9)),
            ("foo\nbar\n\r\njunk", Some(10)),
            ("foo\nbar\r\n\njunk", Some(10)),
        ];
        for &(input, expected) in cases {
            assert_eq!(
                locate_end_of_additional_headers(input.as_bytes(), 0),
                expected,
                "{input:?}"
            );
        }
    }

    #[test]
    fn locate_start_of_status_line_cases() {
        assert_eq!(locate_start_of_status_line(b"HTTP"), Some(0));
        assert_eq!(locate_start_of_status_line(b"HTTP/1.1 200 OK"), Some(0));
        assert_eq!(locate_start_of_status_line(b"xxxxHTTP/1.1 200 OK"), Some(4));
        assert_eq!(locate_start_of_status_line(b"xxxxxHTTP/1.1 200 OK"), None);
        assert_eq!(locate_start_of_status_line(b"HTT"), None);
    }

    /// Each input with '|' for NUL, and its assembly with NUL shown as '|'.
    #[test]
    fn assemble_raw_headers_cases() {
        let cases: &[(&str, &str)] = &[
            (
                "HTTP/1.0 200 OK\r\nFoo: 1\r\nBar: 2\r\n\r\n",
                "HTTP/1.0 200 OK|Foo: 1|Bar: 2||",
            ),
            (
                "HTTP/1.0 200 OK\nFoo: 1\nBar: 2\n\n",
                "HTTP/1.0 200 OK|Foo: 1|Bar: 2||",
            ),
            (
                "HTTP/1.0 200 OK\nFoo: 1\n continuation\nBar: 2\n\n",
                "HTTP/1.0 200 OK|Foo: 1 continuation|Bar: 2||",
            ),
            (
                "HTTP/1.0 200 OK\nFoo: 1\n\tcontinuation\nBar: 2\n\n",
                "HTTP/1.0 200 OK|Foo: 1 continuation|Bar: 2||",
            ),
            (
                "HTTP/1.0 200 OK\nFoo: 1\n   continuation\nBar: 2\n\n",
                "HTTP/1.0 200 OK|Foo: 1 continuation|Bar: 2||",
            ),
            (
                "HTTP/1.0 200 OK\nFoo: 1\n\t\t\tcontinuation\nBar: 2\n\n",
                "HTTP/1.0 200 OK|Foo: 1 continuation|Bar: 2||",
            ),
            (
                "HTTP/1.0 200 OK\nFoo: 1\n \t \t continuation\nBar: 2\n\n",
                "HTTP/1.0 200 OK|Foo: 1 continuation|Bar: 2||",
            ),
            (
                "HTTP/1.0 200 OK\nFoo: 1\n continuation1\n\tcontinuation2\n  continuation3\nBar: 2\n\n",
                "HTTP/1.0 200 OK|Foo: 1 continuation1 continuation2 continuation3|Bar: 2||",
            ),
            (
                "HTTP/1.0 200 OK\nEtag: \"34534-d3\n    134q\"\nBar: 2\n\n",
                "HTTP/1.0 200 OK|Etag: \"34534-d3 134q\"|Bar: 2||",
            ),
            (
                "HTTP/1.0 200 OK\nFoo: 1\n         \n\t\t\t\t\n\t  continuation\nBar: 2\n\n",
                "HTTP/1.0 200 OK|Foo: 1   continuation|Bar: 2||",
            ),
            (
                "HTTP/1.0 200 OK\nFoo: 1\n         \n\t\t\t\t\n\t  \nBar: 2\n\n",
                "HTTP/1.0 200 OK|Foo: 1   |Bar: 2||",
            ),
            (
                "HTTP/1.0 200 OK\nFoo:\n value\nBar: 2\n\n",
                "HTTP/1.0 200 OK|Foo: value|Bar: 2||",
            ),
            (
                "HTTP/1.0 200 OK\n Foo: 1\nBar: 2\n\n",
                "HTTP/1.0 200 OK| Foo: 1|Bar: 2||",
            ),
            (
                "HTTP/1.0\n 200 OK\nFoo: 1\nBar: 2\n\n",
                "HTTP/1.0| 200 OK|Foo: 1|Bar: 2||",
            ),
            (
                "HTTP/1.0 404\n Not Found\nFoo: 1\nBar: 2\n\n",
                "HTTP/1.0 404| Not Found|Foo: 1|Bar: 2||",
            ),
            ("HTTP/1.0 200 OK", "HTTP/1.0 200 OK||"),
            (
                "HTTP/1.0 200 OK\nFoo: 1\nBar: 2\n",
                "HTTP/1.0 200 OK|Foo: 1|Bar: 2||",
            ),
            (
                "HTTP/1.0 200 OK\nFoo: 1\nBar: 2",
                "HTTP/1.0 200 OK|Foo: 1|Bar: 2||",
            ),
            (
                "HTTP/1.0 200 OK\nFoo: 1\n\x0bInvalidContinuation\nBar: 2\n\n",
                "HTTP/1.0 200 OK|Foo: 1|\x0bInvalidContinuation|Bar: 2||",
            ),
            (
                "HTTP/1.0 200 OK\nFoo: 1\n\x0cInvalidContinuation\nBar: 2\n\n",
                "HTTP/1.0 200 OK|Foo: 1|\x0cInvalidContinuation|Bar: 2||",
            ),
            (
                "HTTP/1.0 200 OK\nServ\n er: Apache\n\tInvalidContinuation\nBar: 2\n\n",
                "HTTP/1.0 200 OK|Serv| er: Apache|\tInvalidContinuation|Bar: 2||",
            ),
            (
                "HTTP/1.0 200 OK\nFoo: 1\ngarbage\n  not-a-continuation\nBar: 2\n\n",
                "HTTP/1.0 200 OK|Foo: 1|garbage|  not-a-continuation|Bar: 2||",
            ),
            (
                "HTTP/1.0 200 OK\n: 1\n  garbage\nBar: 2\n\n",
                "HTTP/1.0 200 OK|: 1|  garbage|Bar: 2||",
            ),
            (
                "HTTP/1.0 200 OK\n   : 1\n  garbage\nBar: 2\n\n",
                "HTTP/1.0 200 OK|   : 1|  garbage|Bar: 2||",
            ),
            (
                "HTTP/1.0 200 OK|Bar2:0|Baz2:1\r\nFoo: 1\r\nBar: 2\r\n\r\n",
                "HTTP/1.0 200 OKBar2:0Baz2:1|Foo: 1|Bar: 2||",
            ),
            (
                "HTTP/1.0 200 OK\nFoo: 1|Foo2: 3\nBar: 2\n\n",
                "HTTP/1.0 200 OK|Foo: 1Foo2: 3|Bar: 2||",
            ),
            (
                "HTTP/1.0 200 OK\nFoo: 1\n|Blah: 3\nBar: 2\n\n",
                "HTTP/1.0 200 OK|Foo: 1|Blah: 3|Bar: 2||",
            ),
            (
                "xxxHTTP/1.0 200 OK\r\nFoo: 1\r\n\r\n",
                "HTTP/1.0 200 OK|Foo: 1||",
            ),
        ];
        for &(input, expected) in cases {
            let input: Vec<u8> = input
                .bytes()
                .map(|c| if c == b'|' { 0 } else { c })
                .collect();
            let raw: Vec<u8> = assemble_raw_headers(&input)
                .into_iter()
                .map(|c| if c == 0 { b'|' } else { c })
                .collect();
            assert_eq!(String::from_utf8_lossy(&raw), expected);
        }
    }

    #[test]
    fn is_valid_header_value_cases() {
        for value in [
            &b"X-Requested-With: chrome\0Sec-Unsafe: injected"[..],
            b"X-Requested-With: chrome\r\nSec-Unsafe: injected",
            b"X-Requested-With: chrome\nSec-Unsafe: injected",
            b"X-Requested-With: chrome\rSec-Unsafe: injected",
        ] {
            assert!(!is_valid_header_value(value));
        }
        // Every byte RFC 7230 §3.2.6 permits.
        let allowed: Vec<u8> = std::iter::once(b'\t')
            .chain(0x20..0x7f)
            .chain(0x80..=0xff)
            .collect();
        assert!(is_valid_header_value(&allowed));
    }

    #[test]
    fn is_token_char_cases() {
        for i in 0..=255u8 {
            let expected = !(i >= 0x7f || i <= 0x20 || b"()<>@,;:\\\"/[]?={}".contains(&i));
            assert_eq!(is_token_char(i), expected, "{i}");
        }
    }

    #[test]
    fn is_token_cases() {
        assert!(is_token(b"valid"));
        assert!(is_token(b"!"));
        assert!(is_token(b"~"));
        assert!(!is_token(b""));
        assert!(!is_token(b"hello, world"));
        assert!(!is_token(b" "));
        assert!(!is_token(b"\0"));
        assert!(!is_token(b"\x01"));
        assert!(!is_token(b"\x7f"));
        assert!(!is_token(b"\x80"));
        assert!(!is_token(b"\xff"));
    }

    #[test]
    fn is_parm_name_cases() {
        assert!(is_parm_name(b"filename"));
        assert!(is_parm_name(b"filename.ext"));
        assert!(!is_parm_name(b""));
        assert!(!is_parm_name(b"file*"));
        assert!(!is_parm_name(b"file'name"));
        assert!(!is_parm_name(b"file%20name"));
        assert!(!is_parm_name(b"file name"));
    }

    #[test]
    fn is_lws_cases() {
        for c in [b'\x0b', 0, b'1', b'a', b'.', b'\n', b'\r'] {
            assert!(!is_lws(c), "{c}");
        }
        assert!(is_lws(b'\t'));
        assert!(is_lws(b' '));
    }

    /// The table's one live row; the others are commented out there.
    #[test]
    fn trim_lws_cases() {
        let input = b" \t a \t b\t \t";
        let (mut begin, mut end) = (0, 11);
        trim_lws_offsets(input, &mut begin, &mut end);
        assert_eq!((begin, end), (3, 8));
        assert_eq!(trim_lws(&input[0..11]), &input[3..8]);
    }

    /// HttpUtilTest.RequestUrlSanitize.
    #[test]
    fn request_url_sanitize() {
        for (url, expected) in [
            // The fragment goes, # and all.
            (
                "http://www.google.com:78/foobar?query=1#hash",
                "http://www.google.com:78/foobar?query=1",
            ),
            (
                "http://192.168.0.1?query=1#hash#10#11#13#14",
                "http://192.168.0.1/?query=1",
            ),
            // So do the username and password.
            ("http://user:pass@google.com", "http://google.com/"),
            (
                "https://www.google.com:78/foobar?query=1#hash",
                "https://www.google.com:78/foobar?query=1",
            ),
            (
                "ws://www.google.com:78/foobar?query=1#hash",
                "ws://www.google.com:78/foobar?query=1",
            ),
            (
                "wss://www.google.com:78/foobar?query=1#hash",
                "wss://www.google.com:78/foobar?query=1",
            ),
        ] {
            assert_eq!(
                spec_for_request(&Url::parse(url, None).expect("an address")),
                expected
            );
        }
    }

    /// The request target: origin form, with the query and without the fragment, or the absolute form a GET
    /// to an HTTP proxy uses.
    #[test]
    fn generate_request_line_targets() {
        let url =
            Url::parse("http://user:pw@example.com:8080/a/b?q=1&r#frag", None).expect("an address");
        assert_eq!(
            generate_request_line(b"GET", &url, false),
            b"GET /a/b?q=1&r HTTP/1.1\r\n"
        );
        assert_eq!(
            generate_request_line(b"GET", &url, true),
            b"GET http://example.com:8080/a/b?q=1&r HTTP/1.1\r\n"
        );
        let url = Url::parse("https://example.com", None).expect("an address");
        assert_eq!(
            generate_request_line(b"HEAD", &url, false),
            b"HEAD / HTTP/1.1\r\n"
        );
        let url = Url::parse("https://example.com/?", None).expect("an address");
        assert_eq!(
            generate_request_line(b"POST", &url, false),
            b"POST /? HTTP/1.1\r\n"
        );
    }

    #[test]
    fn unquote_cases() {
        assert_eq!(unquote(b"\"xyz\\\"abc\""), b"xyz\"abc");
        assert_eq!(unquote(b"\"xyz\\\\abc\""), b"xyz\\abc");
        assert_eq!(unquote(b"\"xyz\\\\\\\\\\\\abc\""), b"xyz\\\\\\abc");
        assert_eq!(unquote(b"\"xyz\\Xabc\""), b"xyzXabc");
        assert_eq!(unquote(b"X"), b"X");
        assert_eq!(unquote(b"\""), b"\"");
        assert_eq!(unquote(b"\"foo\"bar\""), b"foo\"bar");
        assert_eq!(unquote(b"\"foo\\\""), b"foo");
    }

    #[test]
    fn strict_unquote_cases() {
        assert_eq!(strict_unquote(b"\"xyz\\\"abc\"").unwrap(), b"xyz\"abc");
        assert_eq!(strict_unquote(b"\"xyz\\\\abc\"").unwrap(), b"xyz\\abc");
        assert_eq!(
            strict_unquote(b"\"xyz\\\\\\\\\\\\abc\"").unwrap(),
            b"xyz\\\\\\abc"
        );
        assert_eq!(strict_unquote(b"\"xyz\\Xabc\"").unwrap(), b"xyzXabc");
        assert_eq!(strict_unquote(b"\"\"").unwrap(), b"");
        assert_eq!(strict_unquote(b"X"), None);
        assert_eq!(strict_unquote(b""), None);
        assert_eq!(strict_unquote(b"\""), None);
        assert_eq!(strict_unquote(b"\"xyz"), None);
        assert_eq!(strict_unquote(b"\"abc'"), None);
        assert_eq!(strict_unquote(b"\"abc\\\""), None);
        assert_eq!(strict_unquote(b"\"\\\""), None);
        assert_eq!(strict_unquote(b"\"\\\\\"").unwrap(), b"\\");
        assert_eq!(strict_unquote(b"'x\"'"), None);
        assert_eq!(strict_unquote(b"\"x'\"").unwrap(), b"x'");
        assert_eq!(strict_unquote(b"''"), None);
    }

    /// CheckCurrentNameValuePair: the unquoted value is computed once and stays put.
    fn check_current(
        parser: &NameValuePairsIterator<'_>,
        expect_valid: bool,
        name: &str,
        value: &str,
    ) {
        assert_eq!(parser.valid(), expect_valid);
        if !expect_valid {
            return;
        }
        let first_value = parser.value().as_ptr();
        assert_eq!(parser.name(), name.as_bytes());
        assert_eq!(parser.value(), value.as_bytes());
        assert_eq!(parser.value().as_ptr(), first_value);
    }

    fn check_next(
        parser: &mut NameValuePairsIterator<'_>,
        expect_next: bool,
        expect_valid: bool,
        name: &str,
        value: &str,
    ) {
        assert_eq!(parser.get_next(), expect_next);
        assert_eq!(parser.valid(), expect_valid);
        if !expect_next || !expect_valid {
            return;
        }
        check_current(parser, expect_valid, name, value);
    }

    /// CheckInvalidNameValuePair: both parsers agree until the valid part ends, where the longer one fails and
    /// both are cleared.
    fn check_invalid(valid_part: &str, invalid_part: &str) {
        let whole = format!("{valid_part}{invalid_part}");
        let mut valid_parser = NameValuePairsIterator::new(valid_part.as_bytes(), b';');
        let mut invalid_parser = NameValuePairsIterator::new(whole.as_bytes(), b';');
        assert!(valid_parser.valid() && invalid_parser.valid());
        while valid_parser.get_next() {
            assert!(invalid_parser.get_next());
            assert!(valid_parser.valid() && invalid_parser.valid());
            assert_eq!(valid_parser.name(), invalid_parser.name());
            assert_eq!(valid_parser.value(), invalid_parser.value());
        }
        assert!(valid_parser.valid());
        assert!(valid_parser.name().is_empty() && valid_parser.value().is_empty());
        assert!(valid_parser.raw_value().is_empty() && !valid_parser.value_is_quoted());
        assert!(!invalid_parser.get_next());
        assert!(!invalid_parser.valid());
        assert!(invalid_parser.name().is_empty() && invalid_parser.value().is_empty());
        assert!(invalid_parser.raw_value().is_empty() && !invalid_parser.value_is_quoted());
    }

    #[test]
    fn name_value_pairs_iterator_copy_and_assign() {
        let data = b"alpha=\"\\\"a\\\"\"; beta=\" b \"; cappa=\"c;\"; delta=\"d\"";
        let mut parser_a = NameValuePairsIterator::new(data, b';');
        assert!(parser_a.valid());
        check_next(&mut parser_a, true, true, "alpha", "\"a\"");
        let mut parser_b = parser_a.clone();
        check_current(&parser_b, true, "alpha", "\"a\"");
        check_current(&parser_a, true, "alpha", "\"a\"");
        check_next(&mut parser_a, true, true, "beta", " b ");
        check_current(&parser_b, true, "alpha", "\"a\"");
        parser_b = parser_a.clone();
        check_current(&parser_b, true, "beta", " b ");
        check_current(&parser_a, true, "beta", " b ");
        check_next(&mut parser_b, true, true, "cappa", "c;");
        check_current(&parser_a, true, "beta", " b ");
    }

    #[test]
    fn name_value_pairs_iterator_empty_input() {
        let mut parser = NameValuePairsIterator::new(b"", b';');
        assert!(parser.valid());
        check_next(&mut parser, false, true, "", "");
    }

    #[test]
    fn name_value_pairs_iterator() {
        let data = concat!(
            "alpha=1; beta= 2 ;",
            "cappa =' 3; foo=';",
            "cappa =\" 3; foo=\";",
            "delta= \" \\\"4\\\" \"; e= \" '5'\"; e=6;",
            "f=\"\\\"\\h\\e\\l\\l\\o\\ \\w\\o\\r\\l\\d\\\"\";",
            "g=\"\"; h=\"hello\""
        );
        let mut parser = NameValuePairsIterator::new(data.as_bytes(), b';');
        assert!(parser.valid());
        check_next(&mut parser, true, true, "alpha", "1");
        check_next(&mut parser, true, true, "beta", "2");
        // Single quotes do not quote.
        check_next(&mut parser, true, true, "cappa", "' 3");
        check_next(&mut parser, true, true, "foo", "'");
        // Double quotes do, and may hold the delimiter and `=`.
        check_next(&mut parser, true, true, "cappa", " 3; foo=");
        check_next(&mut parser, true, true, "delta", " \"4\" ");
        check_next(&mut parser, true, true, "e", " '5'");
        check_next(&mut parser, true, true, "e", "6");
        check_next(&mut parser, true, true, "f", "\"hello world\"");
        check_next(&mut parser, true, true, "g", "");
        check_next(&mut parser, true, true, "h", "hello");
        check_next(&mut parser, false, true, "", "");
    }

    #[test]
    fn name_value_pairs_iterator_optional_values() {
        let data = b"alpha=1; beta;cappa ;  delta; e    ; f=1";
        let mut default_parser = NameValuePairsIterator::new(data, b';');
        assert!(default_parser.valid());
        check_next(&mut default_parser, true, true, "alpha", "1");
        check_next(&mut default_parser, false, false, "", "");

        let mut values_required_parser =
            NameValuePairsIterator::with_options(data, b';', Values::Required, Quotes::NotStrict);
        assert!(values_required_parser.valid());
        check_next(&mut values_required_parser, true, true, "alpha", "1");
        check_next(&mut values_required_parser, false, false, "", "");

        let mut parser = NameValuePairsIterator::with_options(
            data,
            b';',
            Values::NotRequired,
            Quotes::NotStrict,
        );
        assert!(parser.valid());
        check_next(&mut parser, true, true, "alpha", "1");
        check_next(&mut parser, true, true, "beta", "");
        check_next(&mut parser, true, true, "cappa", "");
        check_next(&mut parser, true, true, "delta", "");
        check_next(&mut parser, true, true, "e", "");
        check_next(&mut parser, true, true, "f", "1");
        check_next(&mut parser, false, true, "", "");
        assert!(parser.valid());
    }

    #[test]
    fn name_value_pairs_iterator_illegal_inputs() {
        check_invalid("alpha=1", "; beta");
        check_invalid("", "beta");
        check_invalid("alpha=1", "; \"beta\"=2");
        check_invalid("", "\"beta\"=2");
        check_invalid("alpha=1", ";beta=");
        check_invalid("alpha=1", ";beta=;cappa=2");
    }

    #[test]
    fn name_value_pairs_iterator_extra_separators() {
        let data = b" ; ;;alpha=1; ;; ; beta= 2;cappa=3;;; ; ";
        let mut parser = NameValuePairsIterator::new(data, b';');
        assert!(parser.valid());
        check_next(&mut parser, true, true, "alpha", "1");
        check_next(&mut parser, true, true, "beta", "2");
        check_next(&mut parser, true, true, "cappa", "3");
        check_next(&mut parser, false, true, "", "");
    }

    #[test]
    fn name_value_pairs_iterator_missing_end_quote() {
        let mut parser = NameValuePairsIterator::new(b"name=\"value", b';');
        assert!(parser.valid());
        check_next(&mut parser, true, true, "name", "value");
        check_next(&mut parser, false, true, "", "");
    }

    fn strict(data: &[u8]) -> NameValuePairsIterator<'_> {
        NameValuePairsIterator::with_options(data, b';', Values::Required, Quotes::StrictQuotes)
    }

    #[test]
    fn name_value_pairs_iterator_strict_quotes_escaped_end_quote() {
        let mut parser = strict(b"foo=bar; name=\"value\\\"");
        assert!(parser.valid());
        check_next(&mut parser, true, true, "foo", "bar");
        check_next(&mut parser, false, false, "", "");
    }

    #[test]
    fn name_value_pairs_iterator_strict_quotes_quote_in_value() {
        let mut parser = strict(b"foo=\"bar\"; name=\"va\"lue\"");
        assert!(parser.valid());
        check_next(&mut parser, true, true, "foo", "bar");
        check_next(&mut parser, false, false, "", "");
    }

    #[test]
    fn name_value_pairs_iterator_strict_quotes_missing_end_quote() {
        let mut parser = strict(b"foo=\"bar\"; name=\"value");
        assert!(parser.valid());
        check_next(&mut parser, true, true, "foo", "bar");
        check_next(&mut parser, false, false, "", "");
    }

    #[test]
    fn name_value_pairs_iterator_strict_quotes_single_quotes() {
        let mut parser = strict(b"foo=\"bar\"; name='value; ok=it'");
        assert!(parser.valid());
        check_next(&mut parser, true, true, "foo", "bar");
        check_next(&mut parser, true, true, "name", "'value");
        check_next(&mut parser, true, true, "ok", "it'");
    }

    /// The set as http_util_unittest.cc reformats it: its members joined by `|`, or INVALID.
    fn reformat(set: Option<BTreeSet<Vec<u8>>>) -> String {
        set.map_or_else(
            || "INVALID".to_owned(),
            |set| {
                set.iter()
                    .map(|e| String::from_utf8_lossy(e).into_owned())
                    .collect::<Vec<_>>()
                    .join("|")
            },
        )
    }

    /// ParseAcceptEncoding.
    #[test]
    fn parse_accept_encoding_cases() {
        let tests = [
            ("", "*"),
            ("identity;q=1, *;q=0", "identity"),
            ("identity", "identity"),
            ("FOO, Bar", "bar|foo|identity"),
            ("foo; q=1", "foo|identity"),
            ("abc, foo; Q=1.0", "abc|foo|identity"),
            ("abc, foo;q= 1.00 , bar", "abc|bar|foo|identity"),
            ("abc, foo; q=1.000, bar", "abc|bar|foo|identity"),
            ("abc, foo ; q = 0 , bar", "abc|bar|identity"),
            ("abc, foo; q=0.0, bar", "abc|bar|identity"),
            ("abc, foo; q=0.00, bar", "abc|bar|identity"),
            ("abc, foo; q=0.000, bar", "abc|bar|identity"),
            ("abc, foo; q=0.001, bar", "abc|bar|foo|identity"),
            ("gzip", "gzip|identity|x-gzip"),
            ("x-gzip", "gzip|identity|x-gzip"),
            ("compress", "compress|identity|x-compress"),
            ("x-compress", "compress|identity|x-compress"),
            ("x-compress", "compress|identity|x-compress"),
            ("foo bar", "INVALID"),
            ("foo;", "INVALID"),
            ("foo;w=1", "INVALID"),
            ("foo;q+1", "INVALID"),
            ("foo;q=2", "INVALID"),
            ("foo;q=1.001", "INVALID"),
            ("foo;q=0.", "INVALID"),
            ("foo,\"bar\"", "INVALID"),
        ];
        for (value, expected) in tests {
            assert_eq!(
                reformat(parse_accept_encoding(value.as_bytes())),
                expected,
                "value={value:?}"
            );
        }
    }

    /// ParseContentEncoding.
    #[test]
    fn parse_content_encoding_cases() {
        let tests = [
            ("", ""),
            ("identity;q=1, *;q=0", "INVALID"),
            ("identity", "identity"),
            ("FOO, zergli , Bar", "bar|foo|zergli"),
            ("foo, *", "INVALID"),
            ("foo,\"bar\"", "INVALID"),
        ];
        for (value, expected) in tests {
            assert_eq!(
                reformat(parse_content_encoding(value.as_bytes())),
                expected,
                "value={value:?}"
            );
        }
    }
}
