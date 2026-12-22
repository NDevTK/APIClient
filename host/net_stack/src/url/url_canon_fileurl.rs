//! Chromium url/url_canon_fileurl.cc at 159.0.8154.112: canonicalizing a file: URL (URL Standard §4.4 URL
//! parsing, file state and file host state). On Windows a drive letter is upper-cased and its `|` made `:`, as
//! Chrome on Windows canonicalizes.

use super::third_party::mozilla::url_parse::{Component, Parsed, make_range_usize};
use super::url_canon::{CharsetConverter, ReplacementChar, Replacements};
use super::url_canon_etc::canonicalize_ref;
use super::url_canon_host::canonicalize_file_host;
use super::url_canon_internal::CanonChar;
use super::url_canon_path::canonicalize_path;
use super::url_canon_query::canonicalize_query;
use super::url_file::does_contain_windows_drive_spec_until;

/// IsLocalhost: exactly "localhost".
fn is_localhost<C: CanonChar>(host: Option<&[C]>) -> bool {
    host.is_some_and(|host| {
        host.iter()
            .map(|&c| c.into())
            .eq(b"localhost".iter().map(|&c| u32::from(c)))
    })
}

/// DoFindWindowsDriveLetter: the offset of the first drive letter in `path` whose prefix canonicalizes to "/"
/// (URL Standard §4.1, a normalized Windows drive letter at the path's start), or None.
fn do_find_windows_drive_letter<C: CanonChar>(path: Option<&[C]>) -> Option<usize> {
    let path = path?;
    let drive_letter_pos = does_contain_windows_drive_spec_until(path, 0, path.len())?;
    let sub_path = make_range_usize(0, drive_letter_pos);
    let mut output = Vec::new();
    let mut output_path = Component::default();
    let success = canonicalize_path(
        sub_path.maybe_as_view_on(path),
        &mut output,
        &mut output_path,
    );
    if !success || output_path.len != 1 || output[output_path.begin as usize] != b'/' {
        return None;
    }
    Some(drive_letter_pos)
}

/// FileDoDriveSpec: "/C:" for a drive letter `path` begins with, the drive letter upper-cased and its separator
/// made `:`, and the offset after it; 0 when there is none.
#[cfg(windows)]
fn file_do_drive_spec<C: CanonChar>(path: &[C], output: &mut Vec<u8>) -> usize {
    let Some(drive_letter_pos) = find_windows_drive_letter(Some(path)) else {
        return 0;
    };
    output.push(b'/');
    output.push((path[drive_letter_pos].into() as u8).to_ascii_uppercase());
    output.push(b':');
    drive_letter_pos + 2
}

/// DoFileCanonicalizePath: the drive spec on Windows, then the rest of the path as a special URL's; "/" when
/// there is neither.
fn do_file_canonicalize_path<C: CanonChar>(
    path: Option<&[C]>,
    output: &mut Vec<u8>,
    out_path: &mut Component,
) -> bool {
    let begin = output.len();
    #[cfg(windows)]
    let after_drive = path.map_or(0, |path| file_do_drive_spec(path, output));
    #[cfg(not(windows))]
    let after_drive = 0;
    let mut success = true;
    match path {
        Some(path) if after_drive < path.len() => {
            // The drive and the path together are out_path, so the path's own range is not kept.
            let mut fake_output_path = Component::default();
            success = canonicalize_path(Some(&path[after_drive..]), output, &mut fake_output_path);
        }
        _ if after_drive == 0 => output.push(b'/'),
        _ => {}
    }
    *out_path = Component::create(begin, output.len() - begin);
    success
}

/// DoCanonicalizeFileUrl: "file://", the host (empty for "localhost" before a drive letter, on every platform),
/// the path, the query and the ref. A file URL has no user info or port.
fn do_canonicalize_file_url<C: CanonChar>(
    source: &Replacements<'_, C>,
    query_converter: Option<&mut dyn CharsetConverter>,
    output: &mut Vec<u8>,
    new_parsed: &mut Parsed,
) -> bool {
    debug_assert!(
        !source.components().has_opaque_path,
        "a file URL has no opaque path"
    );
    new_parsed.username = Component::default();
    new_parsed.password = Component::default();
    new_parsed.port = Component::default();
    new_parsed.scheme = Component::create(output.len(), 4);
    output.extend_from_slice(b"file://");
    let mut host_range = source.components().host;
    if is_localhost(source.maybe_host()) && find_windows_drive_letter(source.maybe_path()).is_some()
    {
        host_range.reset();
    }
    let mut success = canonicalize_file_host(
        source.spec_until_host_or_empty(),
        host_range,
        output,
        &mut new_parsed.host,
    );
    success &= do_file_canonicalize_path(source.maybe_path(), output, &mut new_parsed.path);
    canonicalize_query(
        source.maybe_query(),
        query_converter,
        output,
        &mut new_parsed.query,
    );
    canonicalize_ref(source.maybe_ref(), output, &mut new_parsed.r#ref);
    success
}

/// FindWindowsDriveLetter.
pub fn find_windows_drive_letter<C: CanonChar>(path: Option<&[C]>) -> Option<usize> {
    do_find_windows_drive_letter(path)
}

/// CanonicalizeFileUrl.
pub fn canonicalize_file_url<C: CanonChar>(
    spec: &[C],
    parsed: &Parsed,
    query_converter: Option<&mut dyn CharsetConverter>,
    output: &mut Vec<u8>,
    new_parsed: &mut Parsed,
) -> bool {
    do_canonicalize_file_url(
        &Replacements::from_spec(spec, parsed),
        query_converter,
        output,
        new_parsed,
    )
}

/// FileCanonicalizePath.
pub fn file_canonicalize_path<C: CanonChar>(
    path: Option<&[C]>,
    output: &mut Vec<u8>,
    out_path: &mut Component,
) -> bool {
    do_file_canonicalize_path(path, output, out_path)
}

/// ReplaceFileUrl.
pub fn replace_file_url<R: ReplacementChar>(
    base: &[u8],
    base_parsed: &Parsed,
    replacements: &Replacements<'_, R>,
    query_converter: Option<&mut dyn CharsetConverter>,
    output: &mut Vec<u8>,
    new_parsed: &mut Parsed,
) -> bool {
    let mut utf8 = Vec::new();
    let overridden = R::override_components(base, base_parsed, replacements, &mut utf8);
    do_canonicalize_file_url(&overridden, query_converter, output, new_parsed)
}
