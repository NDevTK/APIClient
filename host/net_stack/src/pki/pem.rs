//! PEMTokenizer (BoringSSL pki/pem.cc): the PEM blocks of the listed types in a text, each block's base64
//! decoded. A server sends certificates as DER; PEM is what the tests read (pki/testdata's files) and the
//! operator's additional trust anchors arrive in (apiclient_net::read_trust_anchors).

use crate::base::base64::{Base64DecodePolicy, base64_decode};

const PEM_HEADER_BEGIN_BLOCK: &str = "-----BEGIN ";
const PEM_HEADER_END_BLOCK: &str = "-----END ";
const PEM_HEADER_TAIL: &str = "-----";

struct PemType {
    block_type: String,
    header: String,
    footer: String,
}

pub struct PemTokenizer<'a> {
    str: &'a str,
    /// Where the search for the next block starts; None once the text is exhausted.
    pos: Option<usize>,
    block_types: Vec<PemType>,
    block_type: String,
    data: Vec<u8>,
}

impl<'a> PemTokenizer<'a> {
    pub fn new(str: &'a str, allowed_block_types: &[&str]) -> Self {
        let block_types = allowed_block_types
            .iter()
            .map(|t| PemType {
                block_type: (*t).to_owned(),
                header: format!("{PEM_HEADER_BEGIN_BLOCK}{t}{PEM_HEADER_TAIL}"),
                footer: format!("{PEM_HEADER_END_BLOCK}{t}{PEM_HEADER_TAIL}"),
            })
            .collect();
        Self {
            str,
            pos: Some(0),
            block_types,
            block_type: String::new(),
            data: Vec::new(),
        }
    }

    /// GetNext: advances to the next block of an allowed type whose contents decode. A block whose footer is
    /// missing ends the text; one whose contents are not base64 (PEM headers, a nested block) is skipped.
    pub fn get_next(&mut self) -> bool {
        while let Some(from) = self.pos {
            let Some(start) = self.str[from..]
                .find(PEM_HEADER_BEGIN_BLOCK)
                .map(|i| from + i)
            else {
                self.pos = None;
                return false;
            };
            self.pos = Some(start);
            let Some(t) = self
                .block_types
                .iter()
                .find(|t| self.str[start..].starts_with(&t.header))
            else {
                self.pos = Some(start + PEM_HEADER_BEGIN_BLOCK.len());
                continue;
            };
            let Some(footer_pos) = self.str[start..].find(&t.footer).map(|i| start + i) else {
                self.pos = None;
                return false;
            };
            let data_begin = start + t.header.len();
            self.pos = Some(footer_pos + t.footer.len());
            self.block_type = t.block_type.clone();
            let trimmed: String = self.str[data_begin..footer_pos]
                .chars()
                .filter(|c| !matches!(c, '\n' | '\r' | ' ' | '\t'))
                .collect();
            if let Some(data) = base64_decode(trimmed.as_ref(), Base64DecodePolicy::Strict) {
                self.data = data;
                return true;
            }
        }
        false
    }

    pub fn block_type(&self) -> &str {
        &self.block_type
    }

    pub fn data(&self) -> &[u8] {
        &self.data
    }
}

/// pki/pem_unittest.cc at 7968531b: PEMTokenizerTest. PEMDecode, PEMDecodeSingle and PEMEncode are not ported,
/// so their cases are not either.
#[cfg(test)]
mod tests {
    use super::*;

    fn tokens(data: &str, accepted: &[&str]) -> Vec<(String, String)> {
        let mut tokenizer = PemTokenizer::new(data, accepted);
        let mut out = Vec::new();
        while tokenizer.get_next() {
            let text = String::from_utf8(tokenizer.data().to_vec()).expect("UTF-8 test data");
            out.push((tokenizer.block_type().to_owned(), text));
        }
        out
    }

    fn one(block_type: &str, data: &str) -> Vec<(String, String)> {
        vec![(block_type.to_owned(), data.to_owned())]
    }

    #[test]
    fn basic_parsing() {
        let data = "-----BEGIN EXPECTED-BLOCK-----\nTWF0Y2hlc0FjY2VwdGVkQmxvY2tUeXBl\n-----END EXPECTED-BLOCK-----\n";
        assert_eq!(
            tokens(data, &["EXPECTED-BLOCK"]),
            one("EXPECTED-BLOCK", "MatchesAcceptedBlockType")
        );
    }

    #[test]
    fn carriage_return_line_feeds() {
        let data = "-----BEGIN EXPECTED-BLOCK-----\r\nTWF0Y2hlc0FjY2VwdGVkQmxvY2tUeXBl\r\n-----END EXPECTED-BLOCK-----\r\n";
        assert_eq!(
            tokens(data, &["EXPECTED-BLOCK"]),
            one("EXPECTED-BLOCK", "MatchesAcceptedBlockType")
        );
    }

    #[test]
    fn ignore_whitespace() {
        let data = "-----BEGIN EXPECTED-BLOCK-----\n \tTWF0Y2 \t\n \t\n \thlc0FjY2Vw   \tdGVkQmxvY2tUeXBl \t\n-----END EXPECTED-BLOCK-----\n";
        assert_eq!(
            tokens(data, &["EXPECTED-BLOCK"]),
            one("EXPECTED-BLOCK", "MatchesAcceptedBlockType")
        );
    }

    #[test]
    fn invalid_base64() {
        let data = "-----BEGIN EXPECTED-BLOCK-----\n??????\n-----END EXPECTED-BLOCK-----\n";
        assert!(tokens(data, &["EXPECTED-BLOCK"]).is_empty());
    }

    #[test]
    fn no_accepted_block_types() {
        let data = "-----BEGIN UNEXPECTED-BLOCK-----\nSWdub3Jlc1JlamVjdGVkQmxvY2tUeXBl\n-----END UNEXPECTED-BLOCK-----\n";
        assert!(tokens(data, &["EXPECTED-BLOCK"]).is_empty());
    }

    #[test]
    fn multiple_accepted_block_types() {
        let data = "-----BEGIN BLOCK-ONE-----\nRW5jb2RlZERhdGFPbmU=\n-----END BLOCK-ONE-----\n-----BEGIN BLOCK-TWO-----\nRW5jb2RlZERhdGFUd28=\n-----END BLOCK-TWO-----\n";
        let mut expected = one("BLOCK-ONE", "EncodedDataOne");
        expected.extend(one("BLOCK-TWO", "EncodedDataTwo"));
        assert_eq!(tokens(data, &["BLOCK-ONE", "BLOCK-TWO"]), expected);
    }

    #[test]
    fn missing_footer() {
        let data = "-----BEGIN MISSING-FOOTER-----\nRW5jb2RlZERhdGFPbmU=\n-----END MISSING-FOOTER-----\n-----BEGIN MISSING-FOOTER-----\nRW5jb2RlZERhdGFUd28=\n";
        assert_eq!(
            tokens(data, &["MISSING-FOOTER"]),
            one("MISSING-FOOTER", "EncodedDataOne")
        );
    }

    #[test]
    fn nested_encoding() {
        let data = "-----BEGIN BLOCK-ONE-----\nRW5jb2RlZERhdGFPbmU=\n-----BEGIN BLOCK-TWO-----\nRW5jb2RlZERhdGFUd28=\n-----END BLOCK-TWO-----\n-----END BLOCK-ONE-----\n-----BEGIN BLOCK-ONE-----\nRW5jb2RlZERhdGFUaHJlZQ==\n-----END BLOCK-ONE-----\n";
        assert_eq!(
            tokens(data, &["BLOCK-ONE"]),
            one("BLOCK-ONE", "EncodedDataThree")
        );
    }

    #[test]
    fn empty_accepted_types() {
        let data = "-----BEGIN BLOCK-ONE-----\nRW5jb2RlZERhdGFPbmU=\n-----END BLOCK-ONE-----\n";
        assert!(tokens(data, &[]).is_empty());
    }

    #[test]
    fn block_with_header() {
        let data = "-----BEGIN BLOCK-ONE-----\nHeader-One: Data data data\nHeader-Two: \n  continuation\nHeader-Three: Mix-And,Match\n\nRW5jb2RlZERhdGFPbmU=\n-----END BLOCK-ONE-----\n-----BEGIN BLOCK-ONE-----\nRW5jb2RlZERhdGFUd28=\n-----END BLOCK-ONE-----\n";
        assert_eq!(
            tokens(data, &["BLOCK-ONE"]),
            one("BLOCK-ONE", "EncodedDataTwo")
        );
    }

    #[test]
    fn span_constructor() {
        let data =
            "-----BEGIN EXPECTED-BLOCK-----\nU3BhbkNvbnN0cnVjdG9y\n-----END EXPECTED-BLOCK-----\n";
        assert_eq!(
            tokens(data, &["EXPECTED-BLOCK"]),
            one("EXPECTED-BLOCK", "SpanConstructor")
        );
    }
}
