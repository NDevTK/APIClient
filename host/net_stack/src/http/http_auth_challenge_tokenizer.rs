//! Chromium net/http/http_auth_challenge_tokenizer.cc at 159.0.8154.112: a `WWW-Authenticate` or
//! `Proxy-Authenticate` challenge split into its auth-scheme and its parameters (RFC 9110 §11.3 Challenge and
//! Response), which a scheme reads as name-value pairs or as one base64 token.

use super::http_util::{NameValuePairsIterator, trim_lws};

/// HttpAuthChallengeTokenizer. The scheme is the first run of non-LWS bytes, lower-cased; the parameters are
/// the rest with LWS trimmed. Any run of LWS separates them, which is more permissive than `1*SP`.
pub struct HttpAuthChallengeTokenizer<'a> {
    challenge: &'a [u8],
    params: &'a [u8],
    lower_case_scheme: String,
}

impl<'a> HttpAuthChallengeTokenizer<'a> {
    pub fn new(challenge: &'a [u8]) -> Self {
        let is_lws = |c: &u8| *c == b' ' || *c == b'\t';
        let Some(begin) = challenge.iter().position(|c| !is_lws(c)) else {
            return Self {
                challenge,
                params: &[],
                lower_case_scheme: String::new(),
            };
        };
        let end = challenge[begin..]
            .iter()
            .position(is_lws)
            .map_or(challenge.len(), |n| begin + n);
        Self {
            challenge,
            params: trim_lws(&challenge[end..]),
            // A header value's bytes are not text: a non-ASCII byte is kept as its Latin-1 character, which
            // matches no scheme's name.
            lower_case_scheme: challenge[begin..end]
                .iter()
                .map(|&c| char::from(c.to_ascii_lowercase()))
                .collect(),
        }
    }

    /// The challenge as given.
    pub fn challenge_text(&self) -> &'a [u8] {
        self.challenge
    }

    /// The auth-scheme, lower case.
    pub fn auth_scheme(&self) -> &str {
        &self.lower_case_scheme
    }

    pub fn params(&self) -> &'a [u8] {
        self.params
    }

    /// The parameters as comma-separated name-value pairs.
    pub fn param_pairs(&self) -> NameValuePairsIterator<'a> {
        NameValuePairsIterator::new(self.params, b',')
    }

    /// The parameters as one base64 token, with `=` padding beyond a multiple of four dropped.
    pub fn base64_param(&self) -> &'a [u8] {
        let mut encoded_length = self.params.len();
        while encoded_length > 0
            && !encoded_length.is_multiple_of(4)
            && self.params[encoded_length - 1] == b'='
        {
            encoded_length -= 1;
        }
        &self.params[..encoded_length]
    }
}

/// net/http/http_auth_challenge_tokenizer_unittest.cc at 159.0.8154.112, case for case.
#[cfg(test)]
mod tests {
    use super::*;

    /// Each pair the challenge's parameters hold, then the iterator's validity once they end.
    fn pairs(challenge: &HttpAuthChallengeTokenizer<'_>) -> (Vec<(String, String)>, bool) {
        let mut parameters = challenge.param_pairs();
        assert!(parameters.valid());
        let mut out = Vec::new();
        while parameters.get_next() {
            assert!(parameters.valid());
            out.push((
                String::from_utf8(parameters.name().to_vec()).unwrap(),
                String::from_utf8(parameters.value().to_vec()).unwrap(),
            ));
        }
        (out, parameters.valid())
    }

    fn owned(rows: &[(&str, &str)]) -> Vec<(String, String)> {
        rows.iter()
            .map(|(n, v)| (n.to_string(), v.to_string()))
            .collect()
    }

    #[test]
    fn basic() {
        let challenge = HttpAuthChallengeTokenizer::new(b"Basic realm=\"foobar\"");
        assert_eq!(challenge.auth_scheme(), "basic");
        assert_eq!(pairs(&challenge), (owned(&[("realm", "foobar")]), true));
    }

    /// A name=value property with no quote marks.
    #[test]
    fn no_quotes() {
        let challenge = HttpAuthChallengeTokenizer::new(b"Basic realm=foobar@baz.com");
        assert_eq!(challenge.auth_scheme(), "basic");
        assert_eq!(
            pairs(&challenge),
            (owned(&[("realm", "foobar@baz.com")]), true)
        );
    }

    /// A name=value property with mismatching quote marks.
    #[test]
    fn mismatched_quotes() {
        let challenge = HttpAuthChallengeTokenizer::new(b"Basic realm=\"foobar@baz.com");
        assert_eq!(challenge.auth_scheme(), "basic");
        assert_eq!(
            pairs(&challenge),
            (owned(&[("realm", "foobar@baz.com")]), true)
        );
    }

    /// A name= property without a value and with mismatching quote marks.
    #[test]
    fn mismatched_quotes_no_value() {
        let challenge = HttpAuthChallengeTokenizer::new(b"Basic realm=\"");
        assert_eq!(challenge.auth_scheme(), "basic");
        assert_eq!(pairs(&challenge), (owned(&[("realm", "")]), true));
    }

    /// A name=value property with mismatching quote marks and spaces in the value.
    #[test]
    fn mismatched_quotes_spaces() {
        let challenge = HttpAuthChallengeTokenizer::new(b"Basic realm=\"foo bar");
        assert_eq!(challenge.auth_scheme(), "basic");
        assert_eq!(pairs(&challenge), (owned(&[("realm", "foo bar")]), true));
    }

    /// Several name=value properties with mismatching quote marks in the last value.
    #[test]
    fn mismatched_quotes_multiple() {
        let challenge =
            HttpAuthChallengeTokenizer::new(b"Digest qop=auth-int, algorithm=md5, realm=\"foo");
        assert_eq!(challenge.auth_scheme(), "digest");
        assert_eq!(
            pairs(&challenge),
            (
                owned(&[("qop", "auth-int"), ("algorithm", "md5"), ("realm", "foo")]),
                true
            )
        );
    }

    /// A name= property with no value.
    #[test]
    fn no_value() {
        let challenge = HttpAuthChallengeTokenizer::new(b"Digest qop=");
        assert_eq!(challenge.auth_scheme(), "digest");
        let mut parameters = challenge.param_pairs();
        assert!(parameters.valid());
        assert!(!parameters.get_next());
        assert!(!parameters.valid());
    }

    /// Several properties, comma separated.
    #[test]
    fn multiple() {
        let challenge = HttpAuthChallengeTokenizer::new(
            b"Digest algorithm=md5, realm=\"Oblivion\", qop=auth-int",
        );
        assert_eq!(challenge.auth_scheme(), "digest");
        assert_eq!(
            pairs(&challenge),
            (
                owned(&[
                    ("algorithm", "md5"),
                    ("realm", "Oblivion"),
                    ("qop", "auth-int")
                ]),
                true
            )
        );
    }

    /// A challenge with no property.
    #[test]
    fn no_property() {
        let challenge = HttpAuthChallengeTokenizer::new(b"NTLM");
        assert_eq!(challenge.auth_scheme(), "ntlm");
        assert_eq!(pairs(&challenge), (Vec::new(), true));
    }

    /// A challenge with a base64 token, whose padding beyond a multiple of four is dropped.
    #[test]
    fn base64() {
        let challenge = HttpAuthChallengeTokenizer::new(b"NTLM  SGVsbG8sIFdvcmxkCg===");
        assert_eq!(challenge.auth_scheme(), "ntlm");
        assert_eq!(challenge.base64_param(), b"SGVsbG8sIFdvcmxkCg==");
    }
}
