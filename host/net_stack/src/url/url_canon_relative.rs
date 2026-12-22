//! Chromium url/url_canon_relative.cc at 159.0.8154.112: deciding whether an input is relative to a base URL and
//! resolving it against that base (URL Standard §4.4 URL parsing with a base: the relative, relative slash, path
//! and query states). On Windows a drive letter or UNC path is absolute, as Chrome on Windows resolves.

use super::third_party::mozilla::url_parse::{
    Component, Parsed, extract_scheme, make_range, make_range_usize,
    parse_after_non_special_scheme, parse_after_special_scheme, parse_path_internal,
};
use super::url_canon::{CanonMode, CharsetConverter, ReplacementChar, Replacements, SchemeType};
use super::url_canon_etc::{canonical_scheme_char, canonicalize_ref};
use super::url_canon_fileurl::canonicalize_file_url;
use super::url_canon_internal::CanonChar;
use super::url_canon_non_special_url::replace_non_special_url;
use super::url_canon_path::{canonicalize_partial_path_internal, canonicalize_path};
use super::url_canon_query::canonicalize_query;
use super::url_canon_stdurl::replace_standard_url;
use super::url_constants::FILE_SYSTEM_SCHEME;
#[cfg(windows)]
use super::url_file::{does_begin_unc_path, does_begin_windows_drive_spec};
use super::url_parse_file::parse_file_url;
use super::url_parse_internal::{
    count_consecutive_slashes_or_backslashes, is_slash_or_backslash, trim_url,
};
use super::url_util::{get_standard_scheme_type, is_standard};
use super::url_util_internal::compare_scheme_component;

/// AreSchemesEqual: whether `cmp` canonicalizes to the canonical scheme `base`, ASCII case-insensitively as IE
/// compares.
fn are_schemes_equal<C: CanonChar>(base: &[u8], cmp: &[C]) -> bool {
    base.len() == cmp.len()
        && base
            .iter()
            .zip(cmp)
            .all(|(&b, &c)| canonical_scheme_char(c.into()) == b)
}

/// DoesBeginSlashWindowsDriveSpec: a slash then a drive letter at `start_offset` ("/C:").
#[cfg(windows)]
fn does_begin_slash_windows_drive_spec<C: CanonChar>(spec: &[C], start_offset: usize) -> bool {
    if start_offset >= spec.len() {
        return false;
    }
    is_slash_or_backslash(spec[start_offset].into())
        && does_begin_windows_drive_spec(spec, start_offset + 1)
}

/// IsValidScheme: an ASCII letter followed by scheme characters (URL Standard §4.4 scheme start state and
/// scheme state). Precondition: `scheme` is not empty.
fn is_valid_scheme<C: CanonChar>(scheme: &[C]) -> bool {
    debug_assert!(!scheme.is_empty(), "IsValidScheme of an empty scheme");
    if !u8::try_from(scheme[0].into()).is_ok_and(|c| c.is_ascii_alphabetic()) {
        return false;
    }
    scheme[1..]
        .iter()
        .all(|&c| canonical_scheme_char(c.into()) != 0)
}

/// DoIsRelativeUrl: whether `input_url` is relative to `base`, with `relative_component` the part to resolve.
/// False when it is relative but the base is not hierarchical, unless it is a bare fragment.
fn do_is_relative_url<C: CanonChar>(
    base: &[u8],
    base_parsed: &Parsed,
    input_url: &[C],
    is_base_hierarchical: bool,
    is_relative: &mut bool,
    relative_component: &mut Component,
) -> bool {
    *is_relative = false;
    let (begin, end) = trim_url(input_url, true);
    let url = &input_url[begin..end];
    if url.is_empty() {
        if !is_base_hierarchical {
            return false;
        }
        *relative_component = Component::create(begin, 0);
        *is_relative = true;
        return true;
    }
    #[cfg(windows)]
    {
        // "C:\foo" links to the file directly; "/c:/" is relative. UNC needs strict backslashes, since two
        // slashes lead a host.
        if does_begin_windows_drive_spec(url, 0) || does_begin_unc_path(url, 0, true) {
            return true;
        }
    }
    let is_bare_fragment = url[0].into() == u32::from(b'#');
    // A scheme does not make it absolute ("http:foo.html"), and an empty one (":foo") is relative, as in IE.
    let mut scheme = Component::default();
    let scheme_is_empty = !extract_scheme(url, &mut scheme) || scheme.len == 0;
    if scheme_is_empty || !is_valid_scheme(scheme.as_view_on(url)) {
        // A bare fragment resolves against any base.
        if !is_bare_fragment && !is_base_hierarchical {
            return false;
        }
        *relative_component = make_range_usize(begin, begin + url.len());
        *is_relative = true;
        return true;
    }
    let url_scheme = scheme.as_view_on(url);
    // URL Standard §4.4 scheme state step 2.6: relative only when special and the base's scheme is the same.
    let maybe_base_scheme = base_parsed.scheme.maybe_as_view_on(base);
    match maybe_base_scheme {
        Some(base_scheme)
            if is_standard(base_scheme) && are_schemes_equal(base_scheme, url_scheme) => {}
        _ => return true,
    }
    // A shared scheme that is not hierarchical makes the input absolute ("data:bar" on "data:foo").
    if !is_base_hierarchical {
        return true;
    }
    let colon_offset = scheme.end();
    // A filesystem URL is relative only without a scheme.
    if compare_scheme_component(url, scheme, FILE_SYSTEM_SCHEME) {
        return true;
    }
    let num_slashes = count_consecutive_slashes_or_backslashes(url, (colon_offset + 1) as usize);
    if num_slashes <= 1 {
        // "http:foo.html" is a relative path and "http:/home/foo.html" an absolute one.
        *is_relative = true;
        *relative_component =
            make_range_usize(begin + colon_offset as usize + 1, begin + url.len());
        return true;
    }
    // Two or more slashes after the scheme are absolute.
    true
}

/// CopyToLastSlash: `spec[begin..end]` up to and including its last `/` or `\`; nothing when there is none.
fn copy_to_last_slash(spec: &[u8], begin: i32, end: i32, output: &mut Vec<u8>) {
    let Some(last_slash) = (begin..end)
        .rev()
        .find(|&i| matches!(spec[i as usize], b'/' | b'\\'))
    else {
        return;
    };
    output.extend_from_slice(&spec[begin as usize..=last_slash as usize]);
}

/// CopyOneComponent: a canonical component of `source` copied unchanged.
fn copy_one_component(
    source: &[u8],
    source_component: Component,
    output: &mut Vec<u8>,
    output_component: &mut Component,
) {
    let Some(view) = source_component.maybe_as_view_on(source) else {
        *output_component = Component::default();
        return;
    };
    let begin = output.len();
    output.extend_from_slice(view);
    *output_component = Component::create(begin, output.len() - begin);
}

/// CopyBaseDriveSpecIfNecessary: a file base's "/C:" copied when the relative URL does not bring its own drive
/// letter, and the offset in the base where the rest of its path begins.
#[cfg(windows)]
fn copy_base_drive_spec_if_necessary<C: CanonChar>(
    base_url: &[u8],
    base_path_begin: i32,
    base_path_end: i32,
    relative_url: &[C],
    output: &mut Vec<u8>,
) -> i32 {
    if base_path_begin >= base_path_end {
        return base_path_begin;
    }
    if does_begin_windows_drive_spec(relative_url, 0) {
        return base_path_begin;
    }
    if does_begin_slash_windows_drive_spec(
        &base_url[..base_path_end as usize],
        base_path_begin as usize,
    ) {
        output.push(b'/');
        output.push(base_url[(base_path_begin + 1) as usize]);
        output.push(base_url[(base_path_begin + 2) as usize]);
        return base_path_begin + 3;
    }
    base_path_begin
}

/// Prepends "/." to a hostless URL's path that begins with an empty segment, so it does not read as an
/// authority (URL Standard §4.5 URL serializing step 3).
fn guard_path_from_authority(
    base_parsed: &Parsed,
    output: &mut Vec<u8>,
    out_parsed: &mut Parsed,
) -> bool {
    if !base_parsed.host.is_valid()
        && out_parsed.path.is_valid()
        && out_parsed.path.as_view_on(output).starts_with(b"//")
    {
        let at = out_parsed.path.begin as usize;
        output.splice(at..at, *b"/.");
        out_parsed.path.begin += 2;
        return true;
    }
    false
}

/// DoResolveRelativePath: a relative path, query or ref resolved against the base, whose authority is kept.
#[allow(clippy::too_many_arguments)]
fn do_resolve_relative_path<C: CanonChar>(
    base_url: &[u8],
    base_parsed: &Parsed,
    base_is_file: bool,
    relative_url: &[C],
    query_converter: Option<&mut dyn CharsetConverter>,
    canon_mode: CanonMode,
    output: &mut Vec<u8>,
    out_parsed: &mut Parsed,
) -> bool {
    let mut success = true;
    let mut path = Component::default();
    let mut query = Component::default();
    let mut r#ref = Component::default();
    parse_path_internal(
        relative_url,
        Component::whole(relative_url),
        &mut path,
        &mut query,
        &mut r#ref,
    );
    if base_parsed.path.is_empty() {
        // A non-special URL may have an empty path ("git://host").
        output.extend_from_slice(&base_url[..base_parsed.length() as usize]);
    } else if !base_parsed.host.is_valid() && !base_is_file && base_parsed.inner_parsed().is_none()
    {
        // A path-only non-special URL ("git:/path"): its path may follow a "/." the output must not repeat.
        output.extend_from_slice(&base_url[..base_parsed.scheme.end() as usize]);
        output.push(b':');
    } else {
        output.extend_from_slice(&base_url[..base_parsed.path.begin as usize]);
    }
    if path.is_nonempty() {
        let mut true_path_begin = output.len() as i32;
        // On Windows a file base's drive letter is not part of the path being resolved unless the relative URL
        // brings its own; true_path_begin remembers where the drive began.
        #[cfg_attr(not(windows), allow(unused_mut))]
        let mut base_path_begin = base_parsed.path.begin;
        #[cfg(windows)]
        if base_is_file {
            base_path_begin = copy_base_drive_spec_if_necessary(
                base_url,
                base_parsed.path.begin,
                base_parsed.path.end(),
                relative_url,
                output,
            );
        }
        if is_slash_or_backslash(relative_url[path.begin as usize].into()) {
            // An absolute path replaces the base's.
            success &= canonicalize_path(
                Some(path.as_view_on(relative_url)),
                output,
                &mut out_parsed.path,
            );
        } else {
            // A relative path goes after the base path's last slash; the canonicalizer resolves its dots.
            let path_begin = output.len();
            if base_parsed.path.is_empty() && !path.is_empty() {
                // "path" on "git://host" is "git://host/path".
                output.push(b'/');
            }
            copy_to_last_slash(base_url, base_path_begin, base_parsed.path.end(), output);
            success &= canonicalize_partial_path_internal(
                path.as_view_on(relative_url),
                path_begin,
                canon_mode,
                output,
            );
            out_parsed.path = make_range_usize(path_begin, output.len());
        }
        if guard_path_from_authority(base_parsed, output, out_parsed) {
            true_path_begin = out_parsed.path.begin;
        }
        canonicalize_query(
            query.maybe_as_view_on(relative_url),
            query_converter,
            output,
            &mut out_parsed.query,
        );
        canonicalize_ref(
            r#ref.maybe_as_view_on(relative_url),
            output,
            &mut out_parsed.r#ref,
        );
        out_parsed.path = make_range(true_path_begin, out_parsed.path.end());
        return success;
    }
    copy_one_component(base_url, base_parsed.path, output, &mut out_parsed.path);
    if query.is_valid() {
        canonicalize_query(
            Some(query.as_view_on(relative_url)),
            query_converter,
            output,
            &mut out_parsed.query,
        );
        canonicalize_ref(
            r#ref.maybe_as_view_on(relative_url),
            output,
            &mut out_parsed.r#ref,
        );
        return success;
    }
    if base_parsed.query.is_valid() {
        output.push(b'?');
    }
    copy_one_component(base_url, base_parsed.query, output, &mut out_parsed.query);
    if r#ref.is_valid() {
        canonicalize_ref(
            Some(r#ref.as_view_on(relative_url)),
            output,
            &mut out_parsed.r#ref,
        );
        return success;
    }
    debug_assert!(
        false,
        "DoResolveRelativeUrl resolves a relative path only when a path, query or ref is there"
    );
    success
}

/// DoResolveRelativeHost: an input with a host ("//www.google.com/foo/bar?baz#ref"), of which only the base's
/// scheme is kept.
fn do_resolve_relative_host<C: ReplacementChar>(
    base_url: &[u8],
    base_parsed: &Parsed,
    relative_url: &[C],
    query_converter: Option<&mut dyn CharsetConverter>,
    output: &mut Vec<u8>,
    out_parsed: &mut Parsed,
) -> bool {
    let mut scheme_type = SchemeType::SchemeWithHostPortAndUserInformation;
    let is_standard_scheme = get_standard_scheme_type(
        base_parsed.scheme.maybe_as_view_on(base_url),
        &mut scheme_type,
    );
    let mut relative_parsed = Parsed::default();
    if is_standard_scheme {
        parse_after_special_scheme(relative_url, 0, &mut relative_parsed);
    } else {
        parse_after_non_special_scheme(relative_url, 0, &mut relative_parsed);
    }
    let mut replacements = Replacements::default();
    replacements.set_username(relative_url, relative_parsed.username);
    replacements.set_password(relative_url, relative_parsed.password);
    replacements.set_host(relative_url, relative_parsed.host);
    replacements.set_port(relative_url, relative_parsed.port);
    replacements.set_path(relative_url, relative_parsed.path);
    replacements.set_query(relative_url, relative_parsed.query);
    replacements.set_ref(relative_url, relative_parsed.r#ref);
    if !is_standard_scheme {
        return replace_non_special_url(
            base_url,
            base_parsed,
            &replacements,
            query_converter,
            output,
            out_parsed,
        );
    }
    replace_standard_url(
        base_url,
        base_parsed,
        &replacements,
        scheme_type,
        query_converter,
        output,
        out_parsed,
    )
}

/// DoResolveAbsoluteFile: an input that is an absolute file path ("//hostname/path", "/c:/foo"), parsed as a file
/// URL, which finds no scheme where the path is absolute.
fn do_resolve_absolute_file<C: CanonChar>(
    relative_url: &[C],
    query_converter: Option<&mut dyn CharsetConverter>,
    output: &mut Vec<u8>,
    out_parsed: &mut Parsed,
) -> bool {
    canonicalize_file_url(
        relative_url,
        &parse_file_url(relative_url),
        query_converter,
        output,
        out_parsed,
    )
}

/// DoResolveRelativeUrl: `relative_url[relative_component]` resolved against the canonical `base_url`. A base
/// without a scheme is copied and fails; an empty input is the base without its ref.
#[allow(clippy::too_many_arguments)]
fn do_resolve_relative_url<C: ReplacementChar>(
    base_url: &[u8],
    base_parsed: &Parsed,
    base_is_file: bool,
    relative_url: &[C],
    relative_component: Component,
    query_converter: Option<&mut dyn CharsetConverter>,
    output: &mut Vec<u8>,
    out_parsed: &mut Parsed,
) -> bool {
    // Whitespace removal before this call may have marked the output; the mark is kept.
    let potentially_dangling_markup = out_parsed.potentially_dangling_markup;
    *out_parsed = base_parsed.clone();
    if potentially_dangling_markup {
        out_parsed.potentially_dangling_markup = true;
    }
    if base_parsed.scheme.is_empty() {
        output.extend_from_slice(&base_url[..base_parsed.length() as usize]);
        return false;
    }
    if relative_component.is_empty() {
        let base_len = base_parsed.length() - (base_parsed.r#ref.len + 1);
        out_parsed.r#ref.reset();
        output.extend_from_slice(&base_url[..base_len as usize]);
        return true;
    }
    let relative_url_view = relative_component.as_view_on(relative_url);
    let num_slashes = count_consecutive_slashes_or_backslashes(relative_url_view, 0);
    #[cfg(windows)]
    {
        // Two slashes of either kind on a file base, or two backslashes on any base, are UNC; a drive letter is
        // absolute on any base when no slash precedes it, and on a file base whatever does.
        let after_slashes = relative_component.begin as usize + num_slashes;
        if does_begin_unc_path(relative_url_view, 0, !base_is_file)
            || ((num_slashes == 0 || base_is_file)
                && does_begin_windows_drive_spec(
                    &relative_url[..relative_component.end() as usize],
                    after_slashes,
                ))
        {
            return do_resolve_absolute_file(
                relative_url_view,
                query_converter,
                output,
                out_parsed,
            );
        }
    }
    #[cfg(not(windows))]
    {
        // A file URL has a host only after exactly two slashes, which the file URL parser decides, not the
        // generic one.
        if base_is_file && num_slashes >= 2 {
            return do_resolve_absolute_file(
                relative_url_view,
                query_converter,
                output,
                out_parsed,
            );
        }
    }
    if num_slashes >= 2 {
        return do_resolve_relative_host(
            base_url,
            base_parsed,
            relative_url_view,
            query_converter,
            output,
            out_parsed,
        );
    }
    do_resolve_relative_path(
        base_url,
        base_parsed,
        base_is_file,
        relative_url_view,
        query_converter,
        CanonMode::SpecialUrl,
        output,
        out_parsed,
    )
}

/// IsRelativeUrl.
pub fn is_relative_url<C: CanonChar>(
    base: &[u8],
    base_parsed: &Parsed,
    fragment: &[C],
    is_base_hierarchical: bool,
    is_relative: &mut bool,
    relative_component: &mut Component,
) -> bool {
    do_is_relative_url(
        base,
        base_parsed,
        fragment,
        is_base_hierarchical,
        is_relative,
        relative_component,
    )
}

/// ResolveRelativeUrl.
#[allow(clippy::too_many_arguments)]
pub fn resolve_relative_url<C: ReplacementChar>(
    base_url: &[u8],
    base_parsed: &Parsed,
    base_is_file: bool,
    relative_url: &[C],
    relative_component: Component,
    query_converter: Option<&mut dyn CharsetConverter>,
    output: &mut Vec<u8>,
    out_parsed: &mut Parsed,
) -> bool {
    do_resolve_relative_url(
        base_url,
        base_parsed,
        base_is_file,
        relative_url,
        relative_component,
        query_converter,
        output,
        out_parsed,
    )
}
