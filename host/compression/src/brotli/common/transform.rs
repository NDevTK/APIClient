//! brotli common/transform.h and transform.c: the RFC 7932 word transforms a static dictionary reference applies
//! (RFC 7932 §8 Static Dictionary, the list in Appendix B List of Word Transformations).
//!
//! Chrome builds brotli without BROTLI_EXPERIMENTAL, so the RFC's 121 transforms are the only list: the shared
//! dictionary's custom transforms, and the SHIFT_FIRST and SHIFT_ALL types only they use, are not compiled.

/// BrotliWordTransformType, numbered as transform.h numbers it; UppercaseFirst and UppercaseAll are the RFC's
/// FermentFirst and FermentAll.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BrotliWordTransformType {
    Identity = 0,
    OmitLast1 = 1,
    OmitLast2 = 2,
    OmitLast3 = 3,
    OmitLast4 = 4,
    OmitLast5 = 5,
    OmitLast6 = 6,
    OmitLast7 = 7,
    OmitLast8 = 8,
    OmitLast9 = 9,
    UppercaseFirst = 10,
    UppercaseAll = 11,
    OmitFirst1 = 12,
    OmitFirst2 = 13,
    OmitFirst3 = 14,
    OmitFirst4 = 15,
    OmitFirst5 = 16,
    OmitFirst6 = 17,
    OmitFirst7 = 18,
    OmitFirst8 = 19,
    OmitFirst9 = 20,
}

use BrotliWordTransformType::*;

/// kPrefixSuffix: the prefixes and suffixes, each a length byte followed by its bytes, then the trailing zero
/// that is the empty string.
pub static PREFIX_SUFFIX: [u8; 217] = *b"\x01 \x02, \x08 of the \x04 of \x02s \x01.\x05 and \x04 in \x01\"\x04 to \x02\">\x01\x0a\x02. \x01]\x05 for \x03 a \x06 that \x01'\x06 with \x06 from \x04 by \x01(\x06. The \x04 on \x04 as \x04 is \x04ing \x02\x0a\x09\x01:\x03ed \x02=\"\x04 at \x03ly \x01,\x02='\x05.com/\x07. This \x05 not \x03er \x03al \x04ful \x04ive \x05less \x04est \x04ize \x02\xc2\xa0\x04ous \x05 the \x02e \0";

/// kPrefixSuffixMap: the offset in PREFIX_SUFFIX of each prefix or suffix ID.
pub static PREFIX_SUFFIX_MAP: [u8; 50] = [
    0, 2, 5, 14, 19, 22, 24, 30, 35, 37, 42, 45, 47, 50, 52, 58, 62, 69, 71, 78, 85, 90, 92, 99,
    104, 109, 114, 119, 122, 124, 128, 131, 136, 140, 142, 145, 151, 159, 165, 169, 173, 178, 183,
    189, 194, 199, 202, 207, 213, 216,
];

/// One transform of kTransformsData: its prefix ID, its type and its suffix ID.
#[derive(Clone, Copy)]
pub struct BrotliTransform {
    pub prefix_id: u8,
    pub transform_type: BrotliWordTransformType,
    pub suffix_id: u8,
}

const fn t(
    prefix_id: u8,
    transform_type: BrotliWordTransformType,
    suffix_id: u8,
) -> BrotliTransform {
    BrotliTransform {
        prefix_id,
        transform_type,
        suffix_id,
    }
}

/// kTransformsData, the RFC's 121 transforms in ID order.
pub static BROTLI_TRANSFORMS: [BrotliTransform; 121] = [
    t(49, Identity, 49),
    t(49, Identity, 0),
    t(0, Identity, 0),
    t(49, OmitFirst1, 49),
    t(49, UppercaseFirst, 0),
    t(49, Identity, 47),
    t(0, Identity, 49),
    t(4, Identity, 0),
    t(49, Identity, 3),
    t(49, UppercaseFirst, 49),
    t(49, Identity, 6),
    t(49, OmitFirst2, 49),
    t(49, OmitLast1, 49),
    t(1, Identity, 0),
    t(49, Identity, 1),
    t(0, UppercaseFirst, 0),
    t(49, Identity, 7),
    t(49, Identity, 9),
    t(48, Identity, 0),
    t(49, Identity, 8),
    t(49, Identity, 5),
    t(49, Identity, 10),
    t(49, Identity, 11),
    t(49, OmitLast3, 49),
    t(49, Identity, 13),
    t(49, Identity, 14),
    t(49, OmitFirst3, 49),
    t(49, OmitLast2, 49),
    t(49, Identity, 15),
    t(49, Identity, 16),
    t(0, UppercaseFirst, 49),
    t(49, Identity, 12),
    t(5, Identity, 49),
    t(0, Identity, 1),
    t(49, OmitFirst4, 49),
    t(49, Identity, 18),
    t(49, Identity, 17),
    t(49, Identity, 19),
    t(49, Identity, 20),
    t(49, OmitFirst5, 49),
    t(49, OmitFirst6, 49),
    t(47, Identity, 49),
    t(49, OmitLast4, 49),
    t(49, Identity, 22),
    t(49, UppercaseAll, 49),
    t(49, Identity, 23),
    t(49, Identity, 24),
    t(49, Identity, 25),
    t(49, OmitLast7, 49),
    t(49, OmitLast1, 26),
    t(49, Identity, 27),
    t(49, Identity, 28),
    t(0, Identity, 12),
    t(49, Identity, 29),
    t(49, OmitFirst9, 49),
    t(49, OmitFirst7, 49),
    t(49, OmitLast6, 49),
    t(49, Identity, 21),
    t(49, UppercaseFirst, 1),
    t(49, OmitLast8, 49),
    t(49, Identity, 31),
    t(49, Identity, 32),
    t(47, Identity, 3),
    t(49, OmitLast5, 49),
    t(49, OmitLast9, 49),
    t(0, UppercaseFirst, 1),
    t(49, UppercaseFirst, 8),
    t(5, Identity, 21),
    t(49, UppercaseAll, 0),
    t(49, UppercaseFirst, 10),
    t(49, Identity, 30),
    t(0, Identity, 5),
    t(35, Identity, 49),
    t(47, Identity, 2),
    t(49, UppercaseFirst, 17),
    t(49, Identity, 36),
    t(49, Identity, 33),
    t(5, Identity, 0),
    t(49, UppercaseFirst, 21),
    t(49, UppercaseFirst, 5),
    t(49, Identity, 37),
    t(0, Identity, 30),
    t(49, Identity, 38),
    t(0, UppercaseAll, 0),
    t(49, Identity, 39),
    t(0, UppercaseAll, 49),
    t(49, Identity, 34),
    t(49, UppercaseAll, 8),
    t(49, UppercaseFirst, 12),
    t(0, Identity, 21),
    t(49, Identity, 40),
    t(0, UppercaseFirst, 12),
    t(49, Identity, 41),
    t(49, Identity, 42),
    t(49, UppercaseAll, 17),
    t(49, Identity, 43),
    t(0, UppercaseFirst, 5),
    t(49, UppercaseAll, 10),
    t(0, Identity, 34),
    t(49, UppercaseFirst, 33),
    t(49, Identity, 44),
    t(49, UppercaseAll, 5),
    t(45, Identity, 49),
    t(0, Identity, 33),
    t(49, UppercaseFirst, 30),
    t(49, UppercaseAll, 30),
    t(49, Identity, 46),
    t(49, UppercaseAll, 1),
    t(49, UppercaseFirst, 34),
    t(0, UppercaseFirst, 33),
    t(0, UppercaseAll, 30),
    t(0, UppercaseAll, 1),
    t(49, UppercaseAll, 33),
    t(49, UppercaseAll, 21),
    t(49, UppercaseAll, 12),
    t(0, UppercaseAll, 5),
    t(49, UppercaseAll, 34),
    t(0, UppercaseAll, 12),
    t(0, UppercaseFirst, 30),
    t(0, UppercaseAll, 34),
    t(0, UppercaseFirst, 34),
];

/// cutOffTransforms[0]: the transform that copies a word as it is, which the decoder copies without
/// BrotliTransformDictionaryWord.
pub const BROTLI_IDENTITY_TRANSFORM: usize = 0;

/// ToUpperCase: the RFC's Ferment of the character at `p[0]`; returns its length in bytes.
fn to_upper_case(p: &mut [u8]) -> usize {
    if p[0] < 0xC0 {
        if p[0].is_ascii_lowercase() {
            p[0] ^= 32;
        }
        return 1;
    }
    // An overly simplified uppercasing model for UTF-8.
    if p[0] < 0xE0 {
        p[1] ^= 32;
        return 2;
    }
    // An arbitrary transform for three byte characters.
    p[2] ^= 5;
    3
}

/// BrotliTransformDictionaryWord: writes transform `transform_idx` of the `len` bytes at the start of `word` to
/// `dst` and returns the number of bytes written. `dst` holds at least the longest prefix, word and suffix plus
/// two bytes past them, which uppercasing a final multi-byte character can touch.
pub fn brotli_transform_dictionary_word(
    dst: &mut [u8],
    word: &[u8],
    len: i32,
    transform_idx: usize,
) -> i32 {
    let transform = BROTLI_TRANSFORMS[transform_idx];
    let mut idx = 0usize;
    let prefix = &PREFIX_SUFFIX[usize::from(PREFIX_SUFFIX_MAP[usize::from(transform.prefix_id)])..];
    let prefix_len = usize::from(prefix[0]);
    dst[..prefix_len].copy_from_slice(&prefix[1..1 + prefix_len]);
    idx += prefix_len;
    let t = transform.transform_type as i32;
    let (mut len, mut skip) = (len, 0i32);
    if t <= OmitLast9 as i32 {
        len -= t;
    } else if (OmitFirst1 as i32..=OmitFirst9 as i32).contains(&t) {
        skip = t - (OmitFirst1 as i32 - 1);
        len -= skip;
    }
    if len > 0 {
        let (skip, n) = (skip as usize, len as usize);
        dst[idx..idx + n].copy_from_slice(&word[skip..skip + n]);
        idx += n;
    }
    if transform.transform_type == UppercaseFirst {
        to_upper_case(&mut dst[idx - len as usize..]);
    } else if transform.transform_type == UppercaseAll {
        let mut uppercase = idx - len as usize;
        while len > 0 {
            let step = to_upper_case(&mut dst[uppercase..]);
            uppercase += step;
            len -= step as i32;
        }
    }
    let suffix = &PREFIX_SUFFIX[usize::from(PREFIX_SUFFIX_MAP[usize::from(transform.suffix_id)])..];
    let suffix_len = usize::from(suffix[0]);
    dst[idx..idx + suffix_len].copy_from_slice(&suffix[1..1 + suffix_len]);
    (idx + suffix_len) as i32
}
