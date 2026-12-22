//! Chromium url/url_file.h at 159.0.8154.112: the Windows drive letter and UNC tests the file URL parser and
//! canonicalizer share.

use super::url_canon_internal::CanonChar;
#[cfg(windows)]
use super::url_parse_internal::is_slash_or_backslash;

/// IsWindowsDriveSeparator: `:` or `|`, both of which follow a drive letter.
pub fn is_windows_drive_separator(ch: u32) -> bool {
    ch == u32::from(b':') || ch == u32::from(b'|')
}

fn is_ascii_alpha(ch: u32) -> bool {
    u8::try_from(ch).is_ok_and(|c| c.is_ascii_alphabetic())
}

/// DoesContainWindowsDriveSpecUntil: the least offset from `start_offset` to `max_offset` at which a drive letter
/// and its separator begin, or None. Precondition: start_offset <= max_offset.
pub fn does_contain_windows_drive_spec_until<C: CanonChar>(
    spec: &[C],
    start_offset: usize,
    max_offset: usize,
) -> Option<usize> {
    assert!(
        start_offset <= max_offset,
        "DoesContainWindowsDriveSpecUntil from {start_offset} to the earlier {max_offset}"
    );
    let spec_len = spec.len();
    if spec_len < 2 || start_offset > spec_len - 2 {
        return None;
    }
    let max_offset = max_offset.min(spec_len - 2);
    (start_offset..=max_offset).find(|&offset| {
        is_ascii_alpha(spec[offset].into()) && is_windows_drive_separator(spec[offset + 1].into())
    })
}

/// DoesBeginWindowsDriveSpec: whether a drive letter and its separator ("c:", "c|") begin at `start_offset`.
pub fn does_begin_windows_drive_spec<C: CanonChar>(spec: &[C], start_offset: usize) -> bool {
    does_contain_windows_drive_spec_until(spec, start_offset, start_offset) == Some(start_offset)
}

/// DoesBeginUncPath: whether two backslashes begin at `start_offset`, or any two of `/` and `\` unless
/// `strict_slashes`.
#[cfg(windows)]
pub fn does_begin_unc_path<C: CanonChar>(
    text: &[C],
    start_offset: usize,
    strict_slashes: bool,
) -> bool {
    if start_offset >= text.len() || text.len() - start_offset < 2 {
        return false;
    }
    let ch0: u32 = text[start_offset].into();
    let ch1: u32 = text[start_offset + 1].into();
    if strict_slashes {
        return ch0 == u32::from(b'\\') && ch1 == u32::from(b'\\');
    }
    is_slash_or_backslash(ch0) && is_slash_or_backslash(ch1)
}
