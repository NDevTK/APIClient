//! Chromium base/strings/utf_string_conversion_utils.cc at 159.0.8154.112: reading one code point from UTF-8 or
//! UTF-16, with base/third_party/icu/icu_utf.h's CBU8_NEXT, which //url's lossy conversions are built on.

/// CBU_SENTINEL: the value CBU8_NEXT answers for an ill-formed sequence.
const CBU_SENTINEL: i32 = -1;

/// CBU8_LEAD3_T1_BITS: for a lead byte E0..EF (low nibble as index), the bit per top-three-bits of the first
/// trail byte that starts a well-formed sequence.
const CBU8_LEAD3_T1_BITS: [u8; 16] = [
    0x20, 0x30, 0x30, 0x30, 0x30, 0x30, 0x30, 0x30, 0x30, 0x30, 0x30, 0x30, 0x30, 0x10, 0x30, 0x30,
];

/// CBU8_LEAD4_T1_BITS: for a first trail byte (high nibble as index), the bit per lead byte F0..F4 (low three
/// bits) that starts a well-formed sequence.
const CBU8_LEAD4_T1_BITS: [u8; 16] = [
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x1E, 0x0F, 0x0F, 0x0F, 0x00, 0x00, 0x00, 0x00,
];

/// CBU8_NEXT: the code point starting at `s[*i]`, with `*i` advanced past it, or CBU_SENTINEL with `*i` past
/// the maximal ill-formed subpart (at least one byte).
pub(crate) fn cbu8_next(s: &[u8], i: &mut usize) -> i32 {
    let length = s.len();
    let mut c = i32::from(s[*i]);
    *i += 1;
    if c & 0x80 == 0 {
        return c;
    }
    if *i == length {
        return CBU_SENTINEL;
    }
    if c >= 0xe0 {
        let t1 = s[*i];
        if c < 0xf0 {
            // U+0800..U+FFFF except surrogates.
            c &= 0xf;
            if CBU8_LEAD3_T1_BITS[c as usize] & (1 << (t1 >> 5)) == 0 {
                return CBU_SENTINEL;
            }
            c = (c << 6) | i32::from(t1 & 0x3f);
        } else {
            // U+10000..U+10FFFF.
            c -= 0xf0;
            if c > 4 || CBU8_LEAD4_T1_BITS[usize::from(t1 >> 4)] & (1 << c) == 0 {
                return CBU_SENTINEL;
            }
            c = (c << 6) | i32::from(t1 & 0x3f);
            *i += 1;
            if *i == length {
                return CBU_SENTINEL;
            }
            let t2 = s[*i].wrapping_sub(0x80);
            if t2 > 0x3f {
                return CBU_SENTINEL;
            }
            c = (c << 6) | i32::from(t2);
        }
        // The second-to-last trail byte was valid.
        *i += 1;
        if *i == length {
            return CBU_SENTINEL;
        }
    } else {
        // U+0080..U+07FF.
        if c < 0xc2 {
            return CBU_SENTINEL;
        }
        c &= 0x1f;
    }
    let last = s[*i].wrapping_sub(0x80);
    if last > 0x3f {
        return CBU_SENTINEL;
    }
    *i += 1;
    (c << 6) | i32::from(last)
}

/// IsValidCodepoint: a Unicode scalar value (no surrogate, at most U+10FFFF); non-characters and unassigned
/// code points are valid.
pub fn is_valid_codepoint(code_point: i32) -> bool {
    (0..0xD800).contains(&code_point) || (0xE000..=0x10FFFF).contains(&code_point)
}

/// IsValidCharacter (utf_string_conversion_utils.h): a valid code point that is not a non-character (U+FDD0..U+FDEF,
/// or one ending in FFFE or FFFF).
pub fn is_valid_character(code_point: i32) -> bool {
    (0..0xD800).contains(&code_point)
        || (0xE000..0xFDD0).contains(&code_point)
        || (code_point > 0xFDEF && code_point <= 0x10FFFF && (code_point & 0xFFFE) != 0xFFFE)
}

/// ReadUnicodeCharacter over UTF-8: the code point at `src[*char_index]`, with `*char_index` left on the last
/// byte consumed, and whether it is a valid code point. An ill-formed sequence answers false with
/// `code_point_out` holding CBU_SENTINEL.
pub fn read_unicode_character_utf8(
    src: &[u8],
    char_index: &mut usize,
    code_point_out: &mut i32,
) -> bool {
    if *char_index >= src.len() {
        return false;
    }
    let code_point = cbu8_next(src, char_index);
    *code_point_out = code_point;
    *char_index -= 1;
    is_valid_codepoint(code_point)
}

/// ReadUnicodeCharacter over UTF-16: the code point at `src[*char_index]`, with `*char_index` left on the last
/// unit consumed. An unpaired surrogate answers false, consuming one unit and leaving `code_point` unwritten.
pub fn read_unicode_character_utf16(
    src: &[u16],
    char_index: &mut usize,
    code_point: &mut i32,
) -> bool {
    if *char_index >= src.len() {
        return false;
    }
    let unit = src[*char_index];
    if (0xD800..=0xDFFF).contains(&unit) {
        if unit > 0xDBFF
            || *char_index >= src.len() - 1
            || !(0xDC00..=0xDFFF).contains(&src[*char_index + 1])
        {
            return false;
        }
        // CBU16_GET_SUPPLEMENTARY.
        let trail = src[*char_index + 1];
        *code_point = ((i32::from(unit) - 0xD800) << 10) + (i32::from(trail) - 0xDC00) + 0x10000;
        *char_index += 1;
    } else {
        *code_point = i32::from(unit);
    }
    is_valid_codepoint(*code_point)
}
