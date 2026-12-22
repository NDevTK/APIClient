//! Chromium url/url_canon_filesystemurl.cc at 159.0.8154.112: canonicalizing a filesystem: URL, whose inner URL
//! (a file URL or a special one without user info) comes from the spec while the outer path, query and ref may be
//! replaced.

use super::third_party::mozilla::url_parse::{Component, Parsed};
use super::url_canon::{
    CharsetConverter, ReplacementChar, Replacements, SchemeType, reborrow_converter,
};
use super::url_canon_etc::canonicalize_ref;
use super::url_canon_internal::CanonChar;
use super::url_canon_path::canonicalize_path;
use super::url_canon_query::canonicalize_query;
use super::url_canon_stdurl::canonicalize_standard_url;
use super::url_constants::FILE_SCHEME;
use super::url_util::get_standard_scheme_type;
use super::url_util_internal::compare_scheme_component;

/// DoCanonicalizeFileSystemUrl: "filesystem:", the inner URL, the path, the query and the ref. False when the
/// inner URL is not a file or special URL, or its path holds no storage type after its slash.
fn do_canonicalize_file_system_url<C: CanonChar>(
    spec: &[C],
    source: &Replacements<'_, C>,
    mut charset_converter: Option<&mut dyn CharsetConverter>,
    output: &mut Vec<u8>,
    new_parsed: &mut Parsed,
) -> bool {
    new_parsed.username.reset();
    new_parsed.password.reset();
    new_parsed.host.reset();
    new_parsed.port.reset();
    let inner_parsed = source.components().inner_parsed();
    let mut new_inner_parsed = Parsed::default();
    new_parsed.scheme = Component::create(output.len(), 10);
    output.extend_from_slice(b"filesystem:");
    let Some(inner_parsed) = inner_parsed.filter(|inner| inner.scheme.is_valid()) else {
        return false;
    };
    let mut success = true;
    let mut inner_scheme_type = SchemeType::SchemeWithHostPortAndUserInformation;
    if compare_scheme_component(spec, inner_parsed.scheme, FILE_SCHEME) {
        new_inner_parsed.scheme = Component::create(output.len(), 4);
        output.extend_from_slice(b"file://");
        success &= canonicalize_path(
            inner_parsed.path.maybe_as_view_on(spec),
            output,
            &mut new_inner_parsed.path,
        );
    } else if get_standard_scheme_type(
        Some(inner_parsed.scheme.as_view_on(spec)),
        &mut inner_scheme_type,
    ) {
        // The inner URL's user info is stripped.
        if inner_scheme_type == SchemeType::SchemeWithHostPortAndUserInformation {
            inner_scheme_type = SchemeType::SchemeWithHostAndPort;
        }
        success = canonicalize_standard_url(
            spec,
            inner_parsed,
            inner_scheme_type,
            reborrow_converter(&mut charset_converter),
            output,
            &mut new_inner_parsed,
        );
    } else {
        return false;
    }
    // The storage type must be more than the leading slash.
    success &= new_inner_parsed.path.len > 1;
    success &= canonicalize_path(source.maybe_path(), output, &mut new_parsed.path);
    // The query's and ref's failures are ignored: the URL can still load.
    canonicalize_query(
        source.maybe_query(),
        charset_converter,
        output,
        &mut new_parsed.query,
    );
    canonicalize_ref(source.maybe_ref(), output, &mut new_parsed.r#ref);
    if success {
        new_parsed.set_inner_parsed(&new_inner_parsed);
    }
    success
}

/// CanonicalizeFileSystemUrl.
pub fn canonicalize_file_system_url<C: CanonChar>(
    spec: &[C],
    parsed: &Parsed,
    charset_converter: Option<&mut dyn CharsetConverter>,
    output: &mut Vec<u8>,
    new_parsed: &mut Parsed,
) -> bool {
    do_canonicalize_file_system_url(
        spec,
        &Replacements::from_spec(spec, parsed),
        charset_converter,
        output,
        new_parsed,
    )
}

/// ReplaceFileSystemUrl.
pub fn replace_file_system_url<R: ReplacementChar>(
    base: &[u8],
    base_parsed: &Parsed,
    replacements: &Replacements<'_, R>,
    charset_converter: Option<&mut dyn CharsetConverter>,
    output: &mut Vec<u8>,
    new_parsed: &mut Parsed,
) -> bool {
    let mut utf8 = Vec::new();
    let overridden = R::override_components(base, base_parsed, replacements, &mut utf8);
    do_canonicalize_file_system_url(base, &overridden, charset_converter, output, new_parsed)
}
