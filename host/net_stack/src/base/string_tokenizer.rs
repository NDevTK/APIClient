//! Chromium base/strings/string_tokenizer.h at 159.0.8154.112: splits a string into tokens at any of a set of
//! delimiter bytes, optionally returning the delimiters, empty tokens, and quoted spans as part of one token.

use super::string_util::is_ascii_whitespace;

/// RETURN_DELIMS: each delimiter is returned as a token of its own.
pub const RETURN_DELIMS: u32 = 1 << 0;
/// RETURN_EMPTY_TOKENS: the token between two adjacent delimiters, or at either end, is returned.
pub const RETURN_EMPTY_TOKENS: u32 = 1 << 1;

/// WhitespacePolicy: whether ASCII whitespace belongs to tokens or is skipped like a delimiter that is never
/// returned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WhitespacePolicy {
    IncludeInTokens,
    SkipOver,
}

/// AdvanceState: inside a quote, and after a backslash inside one.
#[derive(Default)]
struct AdvanceState {
    in_quote: bool,
    in_escape: bool,
    quote_char: u8,
}

#[derive(Clone)]
pub struct StringTokenizer<'a> {
    string: &'a [u8],
    token_begin: usize,
    token_end: usize,
    delims: Vec<u8>,
    quotes: Vec<u8>,
    options: u32,
    token_is_delim: bool,
    whitespace_policy: WhitespacePolicy,
}

impl<'a> StringTokenizer<'a> {
    pub fn new(string: &'a [u8], delims: &[u8]) -> Self {
        Self::with_policy(string, delims, WhitespacePolicy::IncludeInTokens)
    }

    pub fn with_policy(
        string: &'a [u8],
        delims: &[u8],
        whitespace_policy: WhitespacePolicy,
    ) -> Self {
        Self {
            string,
            token_begin: 0,
            token_end: 0,
            delims: delims.to_vec(),
            quotes: Vec::new(),
            options: 0,
            token_is_delim: true,
            whitespace_policy,
        }
    }

    pub fn set_options(&mut self, options: u32) {
        self.options = options;
    }

    /// set_quote_chars: a delimiter between a quote byte and its match (a backslash escaping the next byte) does
    /// not end the token.
    pub fn set_quote_chars(&mut self, quotes: &[u8]) {
        self.quotes = quotes.to_vec();
    }

    /// GetNextTokenView.
    pub fn get_next_token_view(&mut self) -> Option<&'a [u8]> {
        self.get_next().then(|| self.token())
    }

    /// GetNext: advances to the next token; false once none is left.
    pub fn get_next(&mut self) -> bool {
        if self.quotes.is_empty() && self.options == 0 {
            self.quick_get_next()
        } else {
            self.full_get_next()
        }
    }

    /// Reset: the next GetNext starts again from the beginning.
    pub fn reset(&mut self) {
        self.token_end = 0;
    }

    pub fn token_is_delim(&self) -> bool {
        self.token_is_delim
    }

    /// token_begin and token_end: the token's offsets in the string.
    pub fn token_begin(&self) -> usize {
        self.token_begin
    }

    pub fn token_end(&self) -> usize {
        self.token_end
    }

    pub fn token(&self) -> &'a [u8] {
        &self.string[self.token_begin..self.token_end]
    }

    fn should_skip(&self, c: u8) -> bool {
        self.whitespace_policy == WhitespacePolicy::SkipOver && is_ascii_whitespace(c)
    }

    fn skip_whitespace(&mut self) {
        while self.token_end != self.string.len() && self.should_skip(self.string[self.token_end]) {
            self.token_end += 1;
        }
    }

    fn is_delim(&self, c: u8) -> bool {
        self.delims.contains(&c)
    }

    fn quick_get_next(&mut self) -> bool {
        self.token_is_delim = false;
        loop {
            self.token_begin = self.token_end;
            if self.token_end == self.string.len() {
                self.token_is_delim = true;
                return false;
            }
            self.token_end += 1;
            let c = self.string[self.token_begin];
            if !self.is_delim(c) && !self.should_skip(c) {
                break;
            }
        }
        while self.token_end != self.string.len() {
            let c = self.string[self.token_end];
            if self.is_delim(c) || self.should_skip(c) {
                break;
            }
            self.token_end += 1;
        }
        true
    }

    fn full_get_next(&mut self) -> bool {
        let mut state = AdvanceState::default();
        self.skip_whitespace();
        loop {
            if self.token_is_delim {
                self.token_is_delim = false;
                self.token_begin = self.token_end;
                while self.token_end != self.string.len()
                    && self.advance_one(&mut state, self.string[self.token_end])
                {
                    self.token_end += 1;
                }
                if self.token_begin != self.token_end || self.options & RETURN_EMPTY_TOKENS != 0 {
                    return true;
                }
            }
            debug_assert!(!self.token_is_delim);
            self.token_is_delim = true;
            self.token_begin = self.token_end;
            if self.token_end == self.string.len() {
                return false;
            }
            self.token_end += 1;
            if self.options & RETURN_DELIMS != 0 {
                return true;
            }
        }
    }

    /// AdvanceOne: whether `c` belongs to the current token.
    fn advance_one(&self, state: &mut AdvanceState, c: u8) -> bool {
        if state.in_quote {
            if state.in_escape {
                state.in_escape = false;
            } else if c == b'\\' {
                state.in_escape = true;
            } else if c == state.quote_char {
                state.in_quote = false;
            }
        } else {
            if self.is_delim(c) || self.should_skip(c) {
                return false;
            }
            state.quote_char = c;
            state.in_quote = self.quotes.contains(&c);
        }
        true
    }
}

/// base/strings/string_tokenizer_unittest.cc at 159.0.8154.112, case for case.
#[cfg(test)]
mod tests {
    use super::*;

    /// Each GetNext answers the next of `tokens`, a token and whether it is a delimiter, and then false with
    /// token_is_delim true.
    fn expect_tokens(t: &mut StringTokenizer, tokens: &[(&str, bool)]) {
        for &(token, is_delim) in tokens {
            assert!(t.get_next(), "{token:?}");
            assert_eq!(t.token(), token.as_bytes());
            assert_eq!(t.token_is_delim(), is_delim, "{token:?}");
        }
        assert!(!t.get_next());
        assert!(t.token_is_delim());
    }

    fn words(tokens: &[&'static str]) -> Vec<(&'static str, bool)> {
        tokens.iter().map(|&t| (t, false)).collect()
    }

    #[test]
    fn simple() {
        let mut t = StringTokenizer::new(b"this is a test", b" ");
        assert!(t.token_is_delim());
        expect_tokens(&mut t, &words(&["this", "is", "a", "test"]));
    }

    #[test]
    fn simple_using_token_view() {
        let mut t = StringTokenizer::new(b"this is a test", b" ");
        assert!(t.token_is_delim());
        for word in ["this", "is", "a", "test"] {
            assert_eq!(t.get_next_token_view(), Some(word.as_bytes()));
            assert!(!t.token_is_delim());
        }
        assert_eq!(t.get_next_token_view(), None);
        assert!(t.token_is_delim());
    }

    #[test]
    fn reset() {
        let mut t = StringTokenizer::new(b"this is a test", b" ");
        for _ in 0..2 {
            assert!(t.token_is_delim());
            expect_tokens(&mut t, &words(&["this", "is", "a", "test"]));
            t.reset();
        }
    }

    #[test]
    fn ret_delims() {
        let mut t = StringTokenizer::new(b"this is a test", b" ");
        t.set_options(RETURN_DELIMS);
        assert!(t.token_is_delim());
        let tokens = [
            ("this", false),
            (" ", true),
            ("is", false),
            (" ", true),
            ("a", false),
            (" ", true),
            ("test", false),
        ];
        expect_tokens(&mut t, &tokens);
    }

    fn tokens_with(input: &str, delims: &str, options: u32, quotes: &str) -> Vec<String> {
        let mut t = StringTokenizer::new(input.as_bytes(), delims.as_bytes());
        t.set_options(options);
        t.set_quote_chars(quotes.as_bytes());
        let mut out = Vec::new();
        while t.get_next() {
            out.push(String::from_utf8(t.token().to_vec()).expect("ASCII"));
        }
        out
    }

    #[test]
    fn ret_empty_tokens() {
        let got = tokens_with("foo='a, b',,bar,,baz,quux", ",", RETURN_EMPTY_TOKENS, "'");
        assert_eq!(got, ["foo='a, b'", "", "bar", "", "baz", "quux"]);
    }

    #[test]
    fn ret_empty_tokens_at_start() {
        assert_eq!(
            tokens_with(",bar", ",", RETURN_EMPTY_TOKENS, "'"),
            ["", "bar"]
        );
    }

    #[test]
    fn ret_empty_tokens_at_end() {
        assert_eq!(
            tokens_with("bar,", ",", RETURN_EMPTY_TOKENS, "'"),
            ["bar", ""]
        );
    }

    #[test]
    fn ret_empty_tokens_both() {
        assert_eq!(tokens_with(",", ",", RETURN_EMPTY_TOKENS, "'"), ["", ""]);
    }

    #[test]
    fn ret_empty_tokens_empty() {
        assert_eq!(tokens_with("", ",", RETURN_EMPTY_TOKENS, ""), [""]);
    }

    #[test]
    fn ret_delims_and_empty_tokens() {
        let got = tokens_with(
            "foo='a, b',,bar,,baz,quux",
            ",",
            RETURN_DELIMS | RETURN_EMPTY_TOKENS,
            "'",
        );
        assert_eq!(
            got,
            [
                "foo='a, b'",
                ",",
                "",
                ",",
                "bar",
                ",",
                "",
                ",",
                "baz",
                ",",
                "quux"
            ]
        );
    }

    #[test]
    fn many_delims() {
        assert_eq!(
            tokens_with("this: is, a-test", ": ,-", 0, ""),
            ["this", "is", "a", "test"]
        );
    }

    #[test]
    fn parse_header() {
        let mut t = StringTokenizer::new(b"Content-Type: text/html ; charset=UTF-8", b": ;=");
        t.set_options(RETURN_DELIMS);
        assert!(t.token_is_delim());
        let tokens = [
            ("Content-Type", false),
            (":", true),
            (" ", true),
            ("text/html", false),
            (" ", true),
            (";", true),
            (" ", true),
            ("charset", false),
            ("=", true),
            ("UTF-8", false),
        ];
        expect_tokens(&mut t, &tokens);
    }

    #[test]
    fn parse_quoted_string() {
        let got = tokens_with("foo bar 'hello world' baz", " ", 0, "'");
        assert_eq!(got, ["foo", "bar", "'hello world'", "baz"]);
    }

    #[test]
    fn parse_quoted_string_malformed() {
        assert_eq!(
            tokens_with("bar 'hello wo", " ", 0, "'"),
            ["bar", "'hello wo"]
        );
    }

    #[test]
    fn parse_quoted_string_multiple() {
        let got = tokens_with("bar 'hel\"lo\" wo' baz\"", " ", 0, "'\"");
        assert_eq!(got, ["bar", "'hel\"lo\" wo'", "baz\""]);
    }

    #[test]
    fn parse_quoted_string_escaped_quotes() {
        let got = tokens_with("foo 'don\\'t do that'", " ", 0, "'");
        assert_eq!(got, ["foo", "'don\\'t do that'"]);
    }

    #[test]
    fn parse_quoted_string_escaped_quotes2() {
        assert_eq!(
            tokens_with("foo='a, b', bar", ", ", 0, "'"),
            ["foo='a, b'", "bar"]
        );
    }

    fn skip_over_tokens(input: &str, quotes: &str) -> Vec<String> {
        let mut t =
            StringTokenizer::with_policy(input.as_bytes(), b",", WhitespacePolicy::SkipOver);
        t.set_quote_chars(quotes.as_bytes());
        let mut out = Vec::new();
        while t.get_next() {
            out.push(String::from_utf8(t.token().to_vec()).expect("ASCII"));
        }
        out
    }

    #[test]
    fn parse_with_whitespace_no_quotes() {
        let got = skip_over_tokens("\t\t\t     foo=a,\r\n b,\r\n\t\t\t      bar\t ", "");
        assert_eq!(got, ["foo=a", "b", "bar"]);
    }

    #[test]
    fn parse_with_whitespace_quotes() {
        let got = skip_over_tokens("\t\t\t     foo='a, b',\t\t\t      bar\t ", "'");
        assert_eq!(got, ["foo='a, b'", "bar"]);
    }
}
