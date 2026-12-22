//! Chromium url/url_canon_query.cc at 159.0.8154.112: the query canonicalizer (URL Standard §4.4 URL parsing,
//! query state). Nothing is unescaped and no escape is refused; non-ASCII is written as escaped UTF-8 (or in the
//! document's encoding through a CharsetConverter), and an invalid sequence as an escaped U+FFFD.

use super::third_party::mozilla::url_parse::Component;
use super::url_canon::CharsetConverter;
use super::url_canon_internal::{
    CanonChar, SharedCharTypes, append_escaped_char, append_string_of_type, is_query_char,
};

/// AppendRaw8BitQueryString: a converter's 8-bit output, with every byte that is not a query character escaped.
fn append_raw_8bit_query_string(source: &[u8], output: &mut Vec<u8>) {
    for &uc in source {
        if !is_query_char(uc) {
            append_escaped_char(u32::from(uc), output);
        } else {
            output.push(uc);
        }
    }
}

/// DoConvertToQueryEncoding: `input` in the converter's encoding, or as UTF-8 when there is none, with the
/// characters a query may not hold escaped.
fn do_convert_to_query_encoding<C: CanonChar>(
    input: &[C],
    converter: Option<&mut dyn CharsetConverter>,
    output: &mut Vec<u8>,
) {
    match converter {
        Some(converter) => {
            // RunConverter: a misencoded unit becomes U+FFFD on the way to UTF-16.
            let mut eight_bit = Vec::new();
            converter.convert_from_utf16(&C::to_utf16_lossy(input), &mut eight_bit);
            append_raw_8bit_query_string(&eight_bit, output);
        }
        None => append_string_of_type(input, SharedCharTypes::Query, output),
    }
}

/// DoCanonicalizeQuery: "?" and the query, or nothing when it is not there.
fn do_canonicalize_query<C: CanonChar>(
    input: Option<&[C]>,
    converter: Option<&mut dyn CharsetConverter>,
    output: &mut Vec<u8>,
    out_query: &mut Component,
) {
    let Some(input) = input else {
        *out_query = Component::default();
        return;
    };
    output.push(b'?');
    let begin = output.len();
    do_convert_to_query_encoding(input, converter, output);
    *out_query = Component::create(begin, output.len() - begin);
}

/// CanonicalizeQuery.
pub fn canonicalize_query<C: CanonChar>(
    input: Option<&[C]>,
    converter: Option<&mut dyn CharsetConverter>,
    output: &mut Vec<u8>,
    out_query: &mut Component,
) {
    do_canonicalize_query(input, converter, output, out_query);
}

/// ConvertUTF16ToQueryEncoding.
pub fn convert_utf16_to_query_encoding(
    input: &[u16],
    converter: Option<&mut dyn CharsetConverter>,
    output: &mut Vec<u8>,
) {
    do_convert_to_query_encoding(input, converter, output);
}
