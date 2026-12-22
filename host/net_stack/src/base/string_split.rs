//! Chromium base/strings/string_split.cc at 159.0.8154.112: splitting a string into pieces or key-value pairs.

use super::string_util::{TrimPositions, trim_whitespace_ascii, trim_whitespace_ascii_bytes};

/// WhitespaceHandling.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WhitespaceHandling {
    KeepWhitespace,
    /// Each piece loses its leading and trailing kWhitespaceASCII.
    TrimWhitespace,
}

/// SplitResult.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SplitResult {
    /// Every piece, empty ones included.
    WantAll,
    /// Pieces that are empty after any trimming are dropped.
    WantNonempty,
}

/// One piece of a split, trimmed and kept as `whitespace` and `result_type` ask.
fn push_piece<'a>(
    result: &mut Vec<&'a str>,
    piece: &'a str,
    whitespace: WhitespaceHandling,
    result_type: SplitResult,
) {
    let piece = match whitespace {
        WhitespaceHandling::TrimWhitespace => trim_whitespace_ascii(piece),
        WhitespaceHandling::KeepWhitespace => piece,
    };
    if result_type == SplitResult::WantAll || !piece.is_empty() {
        result.push(piece);
    }
}

/// SplitStringPiece: `input` split at every character of `separators`. An empty input has no pieces.
pub fn split_string_piece<'a>(
    input: &'a str,
    separators: &str,
    whitespace: WhitespaceHandling,
    result_type: SplitResult,
) -> Vec<&'a str> {
    let mut result = Vec::new();
    if input.is_empty() {
        return result;
    }
    let mut rest = input;
    loop {
        match rest.find(|c: char| separators.contains(c)) {
            Some(end) => {
                push_piece(&mut result, &rest[..end], whitespace, result_type);
                rest = &rest[end + rest[end..].chars().next().map_or(1, char::len_utf8)..];
            }
            None => {
                push_piece(&mut result, rest, whitespace, result_type);
                return result;
            }
        }
    }
}

/// SplitStringPiece over bytes, as Chrome's std::string_view holds them: `input` split at every byte of
/// `separators`. An empty input has no pieces.
pub fn split_string_piece_bytes<'a>(
    input: &'a [u8],
    separators: &[u8],
    whitespace: WhitespaceHandling,
    result_type: SplitResult,
) -> Vec<&'a [u8]> {
    let mut result = Vec::new();
    if input.is_empty() {
        return result;
    }
    for piece in input.split(|c| separators.contains(c)) {
        let piece = match whitespace {
            WhitespaceHandling::TrimWhitespace => {
                trim_whitespace_ascii_bytes(piece, TrimPositions::TrimAll)
            }
            WhitespaceHandling::KeepWhitespace => piece,
        };
        if result_type == SplitResult::WantAll || !piece.is_empty() {
            result.push(piece);
        }
    }
    result
}

/// SplitStringPieceUsingSubstr: `input` split at every occurrence of `delimiter`. An empty delimiter answers the
/// whole input, untrimmed.
pub fn split_string_piece_using_substr<'a>(
    input: &'a str,
    delimiter: &str,
    whitespace: WhitespaceHandling,
    result_type: SplitResult,
) -> Vec<&'a str> {
    if delimiter.is_empty() {
        return vec![input];
    }
    let mut result = Vec::new();
    for piece in input.split(delimiter) {
        push_piece(&mut result, piece, whitespace, result_type);
    }
    result
}

/// AppendStringViewKeyValue: `input` split at its first `delimiter`, the value starting past any run of it.
/// The pair is appended either way, empty where a part is missing; false when the delimiter or the value is.
fn append_key_value(input: &str, delimiter: char, result: &mut Vec<(String, String)>) -> bool {
    result.push((String::new(), String::new()));
    let Some(end_key_pos) = input.find(delimiter) else {
        return false;
    };
    let pair = result.last_mut().expect("the pair was appended above");
    pair.0 = input[..end_key_pos].to_owned();
    let remains = &input[end_key_pos..];
    let Some(begin_value_pos) = remains.find(|c| c != delimiter) else {
        return false;
    };
    pair.1 = remains[begin_value_pos..].to_owned();
    true
}

/// SplitStringIntoKeyValuePairs: `input` split at `key_value_pair_delimiter` into trimmed, non-empty pairs, each
/// split at its first `key_value_delimiter`. Every pair is answered; false when some pair lacked its key-value
/// delimiter or its value.
pub fn split_string_into_key_value_pairs(
    input: &str,
    key_value_delimiter: char,
    key_value_pair_delimiter: char,
) -> (bool, Vec<(String, String)>) {
    let mut key_value_pairs = Vec::new();
    let mut success = true;
    for pair in split_string_piece_using_substr(
        input,
        key_value_pair_delimiter.encode_utf8(&mut [0; 4]),
        WhitespaceHandling::TrimWhitespace,
        SplitResult::WantNonempty,
    ) {
        if !append_key_value(pair, key_value_delimiter, &mut key_value_pairs) {
            success = false;
        }
    }
    (success, key_value_pairs)
}

/// base/strings/string_split_unittest.cc at 159.0.8154.112: the SplitStringIntoKeyValuePairs,
/// SplitStringPieceUsingSubstr and SplitString_Basics cases, case for case, over the string-pair type.
#[cfg(test)]
mod tests {
    use super::SplitResult::{WantAll, WantNonempty};
    use super::WhitespaceHandling::{KeepWhitespace, TrimWhitespace};
    use super::*;

    fn pairs(input: &str, kv: char, pair: char) -> (bool, Vec<(String, String)>) {
        split_string_into_key_value_pairs(input, kv, pair)
    }

    fn owned(expected: &[(&str, &str)]) -> Vec<(String, String)> {
        expected
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect()
    }

    #[test]
    fn key_value_pairs_empty_string() {
        assert_eq!(pairs("", ':', ','), (true, vec![]));
    }

    #[test]
    fn key_value_pairs_missing_key_value_delimiter() {
        assert_eq!(
            pairs("key1,key2:value2", ':', ','),
            (false, owned(&[("", ""), ("key2", "value2")]))
        );
    }

    #[test]
    fn key_value_pairs_empty_key_with_key_value_delimiter() {
        assert_eq!(
            pairs(":value1,key2:value2", ':', ','),
            (true, owned(&[("", "value1"), ("key2", "value2")]))
        );
    }

    #[test]
    fn key_value_pairs_trailing_and_leading_pair_delimiter() {
        assert_eq!(
            pairs(",key1:value1,key2:value2,", ':', ','),
            (true, owned(&[("key1", "value1"), ("key2", "value2")]))
        );
    }

    #[test]
    fn key_value_pairs_empty_pair() {
        assert_eq!(
            pairs("key1:value1,,key3:value3", ':', ','),
            (true, owned(&[("key1", "value1"), ("key3", "value3")]))
        );
    }

    #[test]
    fn key_value_pairs_empty_value() {
        assert_eq!(
            pairs("key1:,key2:value2", ':', ','),
            (false, owned(&[("key1", ""), ("key2", "value2")]))
        );
    }

    #[test]
    fn key_value_pairs_untrimmed_whitespace() {
        assert_eq!(
            pairs("key1 : value1", ':', ','),
            (true, owned(&[("key1 ", " value1")]))
        );
    }

    #[test]
    fn key_value_pairs_trimmed_whitespace() {
        assert_eq!(
            pairs("key1:value1 , key2:value2", ':', ','),
            (true, owned(&[("key1", "value1"), ("key2", "value2")]))
        );
    }

    #[test]
    fn key_value_pairs_multiple_key_value_delimiters() {
        assert_eq!(
            pairs("key1:::value1,key2:value2", ':', ','),
            (true, owned(&[("key1", "value1"), ("key2", "value2")]))
        );
    }

    #[test]
    fn key_value_pairs_only_split_at_given_separator() {
        let a = "a ?!@#$%^&*()_+:/{}\\\t\nb";
        let b = format!("{a}X{a}Y{a}X{a}");
        assert_eq!(pairs(&b, 'X', 'Y'), (true, owned(&[(a, a), (a, a)])));
    }

    #[test]
    fn key_value_pairs_delimiter_in_value() {
        assert_eq!(
            pairs("key1:va:ue1,key2:value2", ':', ','),
            (true, owned(&[("key1", "va:ue1"), ("key2", "value2")]))
        );
    }

    #[test]
    fn split_string_basics() {
        assert!(split_string_piece("", ",:;", KeepWhitespace, WantAll).is_empty());
        assert_eq!(
            split_string_piece("hello, world", "", KeepWhitespace, WantAll),
            ["hello, world"]
        );
        assert_eq!(
            split_string_piece("::,,;;", ",:;", KeepWhitespace, WantAll),
            [""; 7]
        );
        assert_eq!(
            split_string_piece("red, green; blue:", ",:;", TrimWhitespace, WantNonempty),
            ["red", "green", "blue"]
        );
        assert_eq!(
            split_string_piece(
                "  red green   \tblue\n",
                " \t\n",
                TrimWhitespace,
                WantNonempty
            ),
            ["red", "green", "blue"]
        );
        assert_eq!(
            split_string_piece(" red ", " ", TrimWhitespace, WantAll),
            ["", "red", ""]
        );
    }

    const D: &str = "DELIMITER";

    #[test]
    fn using_substr_string_with_no_delimiter() {
        assert_eq!(
            split_string_piece_using_substr("alongwordwithnodelimiter", D, TrimWhitespace, WantAll),
            ["alongwordwithnodelimiter"]
        );
    }

    #[test]
    fn using_substr_leading_delimiters_skipped() {
        assert_eq!(
            split_string_piece_using_substr(
                "DELIMITERDELIMITERDELIMITERoneDELIMITERtwoDELIMITERthree",
                D,
                TrimWhitespace,
                WantAll
            ),
            ["", "", "", "one", "two", "three"]
        );
    }

    #[test]
    fn using_substr_consecutive_delimiters_skipped() {
        assert_eq!(
            split_string_piece_using_substr(
                "unoDELIMITERDELIMITERDELIMITERdosDELIMITERtresDELIMITERDELIMITERcuatro",
                D,
                TrimWhitespace,
                WantAll
            ),
            ["uno", "", "", "dos", "tres", "", "cuatro"]
        );
    }

    #[test]
    fn using_substr_trailing_delimiters_skipped() {
        assert_eq!(
            split_string_piece_using_substr(
                "unDELIMITERdeuxDELIMITERtroisDELIMITERquatreDELIMITERDELIMITERDELIMITER",
                D,
                TrimWhitespace,
                WantAll
            ),
            ["un", "deux", "trois", "quatre", "", "", ""]
        );
    }

    #[test]
    fn using_substr_keep_whitespace() {
        assert_eq!(
            split_string_piece_using_substr(
                "un DELIMITERdeux\tDELIMITERtrois\nDELIMITERquatre",
                D,
                KeepWhitespace,
                WantAll
            ),
            ["un ", "deux\t", "trois\n", "quatre"]
        );
    }

    #[test]
    fn using_substr_trim_whitespace() {
        assert_eq!(
            split_string_piece_using_substr(
                "un DELIMITERdeux\tDELIMITERtrois\nDELIMITERquatre",
                D,
                TrimWhitespace,
                WantAll
            ),
            ["un", "deux", "trois", "quatre"]
        );
    }

    #[test]
    fn using_substr_split_want_all() {
        assert_eq!(
            split_string_piece_using_substr(
                "unDELIMITERdeuxDELIMITERtroisDELIMITERDELIMITER",
                D,
                TrimWhitespace,
                WantAll
            ),
            ["un", "deux", "trois", "", ""]
        );
    }

    #[test]
    fn using_substr_split_want_non_empty() {
        assert_eq!(
            split_string_piece_using_substr(
                "unDELIMITERdeuxDELIMITERtroisDELIMITERDELIMITER",
                D,
                TrimWhitespace,
                WantNonempty
            ),
            ["un", "deux", "trois"]
        );
    }

    /// This port's own: the byte split keeps every piece, or drops the empty ones, as the string split does.
    #[test]
    fn bytes_split_matches_the_string_split() {
        let input = " a =b= \x0b=c";
        for whitespace in [KeepWhitespace, TrimWhitespace] {
            for result_type in [WantAll, WantNonempty] {
                let bytes: Vec<&[u8]> =
                    split_string_piece_bytes(input.as_bytes(), b"=", whitespace, result_type);
                let strings: Vec<&[u8]> = split_string_piece(input, "=", whitespace, result_type)
                    .into_iter()
                    .map(str::as_bytes)
                    .collect();
                assert_eq!(bytes, strings);
            }
        }
        assert!(split_string_piece_bytes(b"", b"=", KeepWhitespace, WantAll).is_empty());
    }

    /// This port's own: line tabulation is kWhitespaceASCII, which str::trim_ascii would keep.
    #[test]
    fn trims_line_tabulation() {
        assert_eq!(
            split_string_piece("\x0bred\x0b", ",", TrimWhitespace, WantAll),
            ["red"]
        );
    }
}
