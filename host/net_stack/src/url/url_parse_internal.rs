//! Chromium url/url_parse_internal.h at 159.0.8154.112: the helpers url_parse and the file URL parser share.

use super::url_canon_internal::CanonChar;

/// IsSlashOrBackslash: `/` or `\`, either of which separates a special URL's segments.
pub fn is_slash_or_backslash(ch: u32) -> bool {
    ch == u32::from(b'/') || ch == u32::from(b'\\')
}

/// ShouldTrimFromUrl: a space or a C0 control, trimmed from a URL's ends.
pub fn should_trim_from_url(ch: u32) -> bool {
    ch <= u32::from(b' ')
}

/// TrimUrl: the offset of the first unit that is not trimmed, and the offset after the last (`spec`'s length
/// when `trim_path_end` is false).
pub fn trim_url<C: CanonChar>(spec: &[C], trim_path_end: bool) -> (usize, usize) {
    let mut begin = 0;
    let mut end = spec.len();
    while begin < end && should_trim_from_url(spec[begin].into()) {
        begin += 1;
    }
    if trim_path_end {
        while begin < end && should_trim_from_url(spec[end - 1].into()) {
            end -= 1;
        }
    }
    (begin, end)
}

/// CountConsecutiveSlashesOrBackslashes: how many `/` and `\`, mixed, start at `begin_offset`.
pub fn count_consecutive_slashes_or_backslashes<C: CanonChar>(
    str: &[C],
    begin_offset: usize,
) -> usize {
    str.iter()
        .skip(begin_offset)
        .take_while(|&&ch| is_slash_or_backslash(ch.into()))
        .count()
}

/// IsSlash.
pub fn is_slash(ch: u32) -> bool {
    ch == u32::from(b'/')
}

/// CountConsecutiveSlashes: how many `/` start at `begin_offset`.
pub fn count_consecutive_slashes<C: CanonChar>(str: &[C], begin_offset: usize) -> usize {
    str.iter()
        .skip(begin_offset)
        .take_while(|&&ch| is_slash(ch.into()))
        .count()
}
