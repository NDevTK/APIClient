//! Chromium url/url_canon_path.cc at 159.0.8154.112: the path canonicalizer (URL Standard §4.4 URL parsing, path
//! start state and path state): dot segments resolved, the path percent-encode set escaped, and a special URL's
//! backslashes turned into slashes.

use super::third_party::mozilla::url_parse::Component;
use super::url_canon::CanonMode;
use super::url_canon_internal::{
    CanonChar, append_escaped_char, append_utf8_escaped_char, decode_escaped, is_dot,
};
use super::url_features::{
    is_non_special_leading_slash_handling_enabled, is_preserving_percent_encoded_dot_in_path,
};
use super::url_parse_internal::is_slash_or_backslash;

/// CharacterFlags. PASS is copied whether escaped or not; SPECIAL needs DoPartialPathInternal's attention, and
/// ESCAPE is written escaped.
const PASS: u8 = 0;
const SPECIAL: u8 = 1;
const ESCAPE_BIT: u8 = 2;
const ESCAPE: u8 = ESCAPE_BIT | SPECIAL;

/// kPathCharLookup: the CharacterFlags of each byte, escaping the path percent-encode set (URL Standard §1.3)
/// plus `%` (judged as an escape), `\`, `^`, `|` and DEL. A dot is SPECIAL alone: IsDot judges it.
#[rustfmt::skip]
const PATH_CHAR_LOOKUP: [u8; 0x100] = {
    let mut t = [ESCAPE; 0x100];
    let mut c = 0x21;
    while c < 0x7f {
        t[c] = PASS;
        c += 1;
    }
    t[b'"' as usize] = ESCAPE;
    t[b'#' as usize] = ESCAPE;
    t[b'%' as usize] = ESCAPE;
    t[b'.' as usize] = SPECIAL;
    t[b'<' as usize] = ESCAPE;
    t[b'>' as usize] = ESCAPE;
    t[b'?' as usize] = ESCAPE;
    t[b'\\' as usize] = ESCAPE;
    t[b'^' as usize] = ESCAPE;
    t[b'`' as usize] = ESCAPE;
    t[b'{' as usize] = ESCAPE;
    t[b'|' as usize] = ESCAPE;
    t[b'}' as usize] = ESCAPE;
    t
};

/// DotDisposition: what a dot that follows a slash is.
enum DotDisposition {
    /// Part of a file name.
    NotADirectory,
    /// The current directory (a single-dot path segment).
    DirectoryCur,
    /// The first of a double dot, which goes up one (a double-dot path segment).
    DirectoryUp,
}

/// ClassifyAfterDot: what the dot before `spec` is, with `*consumed_len` the units after it that say so (a
/// second dot and a slash).
fn classify_after_dot<C: CanonChar>(spec: &[C], consumed_len: &mut usize) -> DotDisposition {
    if spec.is_empty() {
        *consumed_len = 0;
        return DotDisposition::DirectoryCur;
    }
    if is_slash_or_backslash(spec[0].into()) {
        *consumed_len = 1;
        return DotDisposition::DirectoryCur;
    }
    let second_dot_len = is_dot(spec);
    if second_dot_len != 0 {
        let after_second_dot = &spec[second_dot_len..];
        if after_second_dot.is_empty() {
            *consumed_len = second_dot_len;
            return DotDisposition::DirectoryUp;
        }
        if is_slash_or_backslash(after_second_dot[0].into()) {
            *consumed_len = second_dot_len + 1;
            return DotDisposition::DirectoryUp;
        }
    }
    *consumed_len = 0;
    DotDisposition::NotADirectory
}

/// BackUpToPreviousSlash: the canonical output, which ends in a slash, cut back to the slash before it, never
/// above the path's first slash at `path_begin_in_output` (pages do ".." too many times).
fn back_up_to_previous_slash(path_begin_in_output: usize, output: &mut Vec<u8>) {
    assert!(
        !output.is_empty(),
        "BackUpToPreviousSlash over an empty output"
    );
    assert!(
        path_begin_in_output < output.len(),
        "BackUpToPreviousSlash from {path_begin_in_output}, past the output's end"
    );
    let mut i = output.len() - 1;
    debug_assert_eq!(
        output[i], b'/',
        "the canonical path ends in a slash when a dot segment backs up"
    );
    if i == path_begin_in_output {
        return;
    }
    loop {
        i -= 1;
        if output[i] == b'/' || i <= path_begin_in_output {
            break;
        }
    }
    output.truncate(i + 1);
}

/// Writes the dot that begins `path[i..]`, spanning `dotlen` units, as part of a file name: a `%2e` keeps its
/// escape and case when kPreservePercentEncodedDotInPath is enabled.
fn append_file_name_dot<C: CanonChar>(
    path: &[C],
    i: usize,
    dotlen: usize,
    preserve: bool,
    output: &mut Vec<u8>,
) {
    if dotlen == 3 && preserve {
        output.push(b'%');
        output.push(b'2');
        output.push(path[i + 2].into() as u8);
    } else {
        output.push(b'.');
    }
}

/// DoPartialPathInternal: `path` canonicalized onto the output, which already holds the path's first slash at
/// `path_begin_in_output` when the path is being appended to. Repeated slashes are kept, as every browser keeps
/// them. False when a 16-bit unit was undecodable.
fn do_partial_path_internal<C: CanonChar>(
    path: Option<&[C]>,
    path_begin_in_output: usize,
    canon_mode: CanonMode,
    output: &mut Vec<u8>,
) -> bool {
    let path = match path {
        Some(path) if !path.is_empty() => path,
        _ => return true,
    };
    let preserve = is_preserving_percent_encoded_dot_in_path();
    let wide = size_of::<C>() > 1;
    let mut success = true;
    let mut i = 0;
    while i < path.len() {
        let uch: u32 = path[i].into();
        if wide && uch >= 0x80 {
            // Narrow input always goes through the table; only wide input is decoded here.
            success &= append_utf8_escaped_char(path, &mut i, output);
        } else {
            let out_ch = uch as u8;
            let flags = PATH_CHAR_LOOKUP[usize::from(out_ch)];
            if flags & SPECIAL == 0 {
                output.push(out_ch);
            } else {
                let dotlen = is_dot(&path[i..]);
                if dotlen > 0 {
                    if output.len() > path_begin_in_output && output.last() == Some(&b'/') {
                        // A slash then a dot: a single- or double-dot path segment, or a file name.
                        let mut consumed_len = 0;
                        match classify_after_dot(&path[i + dotlen..], &mut consumed_len) {
                            DotDisposition::NotADirectory => {
                                append_file_name_dot(path, i, dotlen, preserve, output);
                                i += dotlen - 1;
                            }
                            DotDisposition::DirectoryCur => i += dotlen + consumed_len - 1,
                            DotDisposition::DirectoryUp => {
                                back_up_to_previous_slash(path_begin_in_output, output);
                                i += dotlen + consumed_len - 1;
                            }
                        }
                    } else {
                        append_file_name_dot(path, i, dotlen, preserve, output);
                        i += dotlen - 1;
                    }
                } else if out_ch == b'\\' {
                    // URL Standard §4.4 path state step 1: a special URL's backslash separates segments.
                    if matches!(canon_mode, CanonMode::SpecialUrl | CanonMode::FileUrl) {
                        output.push(b'/');
                    } else {
                        output.push(out_ch);
                    }
                } else if out_ch == b'%' {
                    // A valid escape is copied as it is; an invalid one passes through unchanged.
                    if decode_escaped(path, &mut i).is_some() {
                        output.push(b'%');
                        output.push(path[i - 1].into() as u8);
                        output.push(path[i].into() as u8);
                    } else {
                        output.push(b'%');
                    }
                } else if flags & ESCAPE_BIT != 0 {
                    append_escaped_char(u32::from(out_ch), output);
                }
            }
        }
        i += 1;
    }
    success
}

/// DoPartialPath: DoPartialPathInternal over a special URL's path, with `out_path` its range.
fn do_partial_path<C: CanonChar>(
    path: Option<&[C]>,
    output: &mut Vec<u8>,
    out_path: &mut Component,
) -> bool {
    let begin = output.len();
    let success = do_partial_path_internal(path, begin, CanonMode::SpecialUrl, output);
    *out_path = Component::create(begin, output.len() - begin);
    success
}

/// DoPath: the canonical path, with a leading slash written when the input lacks one (a replaced or relative
/// file path). An empty path is "/" in a special URL and stays empty in a non-special one, whose state machine
/// ends in the path start state.
fn do_path<C: CanonChar>(
    path: Option<&[C]>,
    canon_mode: CanonMode,
    output: &mut Vec<u8>,
    out_path: &mut Component,
) -> bool {
    let mut success = true;
    let begin = output.len();
    let special = matches!(canon_mode, CanonMode::SpecialUrl | CanonMode::FileUrl);
    match path {
        Some(path) if !path.is_empty() => {
            let first: u32 = path[0].into();
            let has_leading_slash = if is_non_special_leading_slash_handling_enabled() {
                first == u32::from(b'/') || (special && first == u32::from(b'\\'))
            } else {
                is_slash_or_backslash(first)
            };
            if !has_leading_slash {
                output.push(b'/');
            }
            success = do_partial_path_internal(Some(path), begin, canon_mode, output);
        }
        _ if special => output.push(b'/'),
        _ => {}
    }
    *out_path = Component::create(begin, output.len() - begin);
    success
}

/// CanonicalizePath for the URL kind `canon_mode` names.
pub fn canonicalize_path_with_mode<C: CanonChar>(
    path: Option<&[C]>,
    canon_mode: CanonMode,
    output: &mut Vec<u8>,
    out_path: &mut Component,
) -> bool {
    do_path(path, canon_mode, output, out_path)
}

/// CanonicalizePath: a special URL's path.
pub fn canonicalize_path<C: CanonChar>(
    path: Option<&[C]>,
    output: &mut Vec<u8>,
    out_path: &mut Component,
) -> bool {
    do_path(path, CanonMode::SpecialUrl, output, out_path)
}

/// CanonicalizePartialPath.
pub fn canonicalize_partial_path<C: CanonChar>(
    path: Option<&[C]>,
    output: &mut Vec<u8>,
    out_path: &mut Component,
) -> bool {
    do_partial_path(path, output, out_path)
}

/// CanonicalizePartialPathInternal.
pub fn canonicalize_partial_path_internal<C: CanonChar>(
    path: &[C],
    path_begin_in_output: usize,
    canon_mode: CanonMode,
    output: &mut Vec<u8>,
) -> bool {
    do_partial_path_internal(Some(path), path_begin_in_output, canon_mode, output)
}
