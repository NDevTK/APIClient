//! Chromium url/url_parse_file.cc at 159.0.8154.112: splitting a file URL into its components. Two slashes after
//! "file:" lead a host (a UNC server); any other number lead a local path. On Windows a drive letter wins over
//! the scheme and every slash count but three leads a UNC host, as Chrome on Windows parses.

use super::third_party::mozilla::url_parse::{
    Parsed, extract_scheme, make_range_usize, parse_path_internal,
};
use super::url_canon_internal::CanonChar;
#[cfg(windows)]
use super::url_file::{does_begin_unc_path, does_begin_windows_drive_spec};
use super::url_parse_internal::{
    count_consecutive_slashes_or_backslashes, is_slash_or_backslash, trim_url,
};

/// FindNextSlash: the offset of the next `/` or `\` at or after `begin_index`, or the spec's length.
fn find_next_slash<C: CanonChar>(spec: &[C], begin_index: usize) -> usize {
    (begin_index..spec.len())
        .find(|&i| is_slash_or_backslash(spec[i].into()))
        .unwrap_or(spec.len())
}

/// DoParseUnc: the host up to the next slash after `after_slashes`, and the path, query and ref after it.
fn do_parse_unc<C: CanonChar>(url: &[C], after_slashes: usize, parsed: &mut Parsed) {
    let url_len = url.len();
    let next_slash = find_next_slash(url, after_slashes);
    if after_slashes < next_slash {
        parsed.host = make_range_usize(after_slashes, next_slash);
    } else {
        parsed.host.reset();
    }
    if next_slash < url_len {
        parse_path_internal(
            url,
            make_range_usize(next_slash, url_len),
            &mut parsed.path,
            &mut parsed.query,
            &mut parsed.r#ref,
        );
    } else {
        parsed.path.reset();
    }
}

/// DoParseLocalFile: no host, and the path, query and ref from `path_begin`.
fn do_parse_local_file<C: CanonChar>(url: &[C], path_begin: usize, parsed: &mut Parsed) {
    parsed.host.reset();
    parse_path_internal(
        url,
        make_range_usize(path_begin, url.len()),
        &mut parsed.path,
        &mut parsed.query,
        &mut parsed.r#ref,
    );
}

/// DoParseFileUrl: a file URL, with or without its "file:" (the relative resolver hands it "c:\foo").
fn do_parse_file_url<C: CanonChar>(url: &[C]) -> Parsed {
    let (begin, end) = trim_url(url, true);
    let url = &url[..end];
    let mut num_slashes = count_consecutive_slashes_or_backslashes(url, begin);
    let mut parsed = Parsed::default();
    let after_scheme;
    #[cfg(windows)]
    {
        // With no scheme, a page may link "c:/foo/bar" or "//foo/bar", and the relative resolver may hand over
        // "/c:/foo".
        let after_slashes = begin + num_slashes;
        if does_begin_windows_drive_spec(url, after_slashes) {
            after_scheme = after_slashes;
        } else if does_begin_unc_path(url, begin, false) {
            after_scheme = begin;
        } else {
            after_scheme = scheme_end(url, begin, num_slashes, &mut parsed);
        }
    }
    #[cfg(not(windows))]
    {
        after_scheme = scheme_end(url, begin, num_slashes, &mut parsed);
    }
    // Blank, or only the scheme ("file:").
    if after_scheme == url.len() {
        return parsed;
    }
    num_slashes = count_consecutive_slashes_or_backslashes(url, after_scheme);
    let after_slashes = after_scheme + num_slashes;
    #[cfg(windows)]
    {
        // Anything not beginning with a drive spec is UNC, except three slashes, which always mean a file.
        if !does_begin_windows_drive_spec(url, after_slashes) && num_slashes != 3 {
            do_parse_unc(url, after_slashes, &mut parsed);
            return parsed;
        }
    }
    #[cfg(not(windows))]
    {
        if num_slashes == 2 {
            do_parse_unc(url, after_slashes, &mut parsed);
            return parsed;
        }
    }
    // The path keeps the last of the slashes.
    let path_begin = if num_slashes > 0 {
        after_scheme + num_slashes - 1
    } else {
        after_scheme
    };
    do_parse_local_file(url, path_begin, &mut parsed);
    parsed
}

/// The offset after the scheme's `:`, extracting the scheme only when no slash leads: a colon in a file name
/// makes "/foo.c:5" a file but "foo.c:5" the scheme "foo.c".
fn scheme_end<C: CanonChar>(
    url: &[C],
    begin: usize,
    num_slashes: usize,
    parsed: &mut Parsed,
) -> usize {
    if num_slashes == 0 && extract_scheme(&url[begin..], &mut parsed.scheme) {
        parsed.scheme.offset_by(begin);
        parsed.scheme.checked_end() + 1
    } else {
        parsed.scheme.reset();
        begin
    }
}

/// ParseFileUrl.
pub fn parse_file_url<C: CanonChar>(url: &[C]) -> Parsed {
    do_parse_file_url(url)
}
