//! Chromium url/url_canon_non_special_url.cc at 159.0.8154.112: canonicalizing a non-special URL that has no
//! opaque path, whose host is opaque and may be empty, and whose authority, if any, ReplaceComponents must keep
//! valid ("git:///" with a username set stays "git:///").

use super::third_party::mozilla::url_parse::{PORT_UNSPECIFIED, Parsed};
use super::url_canon::{CanonMode, CharsetConverter, ReplacementChar, Replacements};
use super::url_canon_etc::{
    canonicalize_port, canonicalize_ref, canonicalize_scheme, canonicalize_user_info,
};
use super::url_canon_host::canonicalize_non_special_host;
use super::url_canon_internal::CanonChar;
use super::url_canon_path::canonicalize_path_with_mode;
use super::url_canon_pathurl::{canonicalize_path_url, replace_path_url};
use super::url_canon_query::canonicalize_query;

/// DoCanonicalizeNonSpecialUrl. The user info and port need a non-empty host (URL Standard §4.1, cannot have a
/// username/password/port); an authority with no host ("git://@/") is invalid.
fn do_canonicalize_non_special_url<C: CanonChar>(
    source: &Replacements<'_, C>,
    query_converter: Option<&mut dyn CharsetConverter>,
    output: &mut Vec<u8>,
    new_parsed: &mut Parsed,
) -> bool {
    debug_assert!(
        !source.components().has_opaque_path,
        "an opaque path goes to CanonicalizePathUrl"
    );
    let mut success = canonicalize_scheme(source.maybe_scheme(), output, &mut new_parsed.scheme);
    let parsed = source.components().clone();
    let have_authority = parsed.username.is_valid()
        || parsed.password.is_valid()
        || parsed.host.is_valid()
        || parsed.port.is_valid();
    if have_authority {
        if parsed.scheme.is_valid() {
            output.extend_from_slice(b"//");
        }
        if parsed.host.is_nonempty() {
            success &= canonicalize_user_info(
                source.maybe_username(),
                source.maybe_password(),
                output,
                &mut new_parsed.username,
                &mut new_parsed.password,
            );
        } else {
            new_parsed.username.reset();
            new_parsed.password.reset();
        }
        if parsed.host.is_valid() {
            success &= canonicalize_non_special_host(
                source.spec_until_host_or_empty(),
                parsed.host,
                output,
                &mut new_parsed.host,
            );
        } else {
            new_parsed.host.reset();
            success = false;
        }
        if parsed.host.is_nonempty() {
            success &= canonicalize_port(
                source.maybe_port(),
                PORT_UNSPECIFIED,
                output,
                &mut new_parsed.port,
            );
        } else {
            new_parsed.port.reset();
        }
    } else {
        new_parsed.host.reset();
        new_parsed.username.reset();
        new_parsed.password.reset();
        new_parsed.port.reset();
    }
    if parsed.path.is_valid() {
        if !parsed.host.is_valid() && parsed.path.is_empty() {
            // A path-only URL's path cannot be erased: "git:/a" with an empty pathname is "git:/" (URL Standard
            // §6.1 URL class, the pathname setter).
            new_parsed.path =
                super::third_party::mozilla::url_parse::Component::create(output.len(), 1);
            output.push(b'/');
        } else {
            success &= canonicalize_path_with_mode(
                source.maybe_path(),
                CanonMode::NonSpecialUrl,
                output,
                &mut new_parsed.path,
            );
            if !parsed.host.is_valid()
                && new_parsed.path.is_valid()
                && new_parsed.path.as_view_on(output).starts_with(b"//")
            {
                // URL Standard §4.5 URL serializing step 3: with no host and a path beginning with an empty
                // segment, "/." keeps the path from reading as an authority ("git:/.//a").
                let at = new_parsed.path.begin as usize;
                output.splice(at..at, *b"/.");
                new_parsed.path.begin += 2;
            }
        }
    } else {
        new_parsed.path.reset();
    }
    canonicalize_query(
        source.maybe_query(),
        query_converter,
        output,
        &mut new_parsed.query,
    );
    canonicalize_ref(source.maybe_ref(), output, &mut new_parsed.r#ref);
    if parsed.potentially_dangling_markup {
        new_parsed.potentially_dangling_markup = true;
    }
    success
}

/// CanonicalizeNonSpecialUrl: a URL with an opaque path goes to CanonicalizePathUrl.
pub fn canonicalize_non_special_url<C: CanonChar>(
    spec: &[C],
    parsed: &Parsed,
    query_converter: Option<&mut dyn CharsetConverter>,
    output: &mut Vec<u8>,
    new_parsed: &mut Parsed,
) -> bool {
    new_parsed.has_opaque_path = parsed.has_opaque_path;
    if parsed.has_opaque_path {
        return canonicalize_path_url(spec, parsed, output, new_parsed);
    }
    do_canonicalize_non_special_url(
        &Replacements::from_spec(spec, parsed),
        query_converter,
        output,
        new_parsed,
    )
}

/// ReplaceNonSpecialUrl.
pub fn replace_non_special_url<R: ReplacementChar>(
    base: &[u8],
    base_parsed: &Parsed,
    replacements: &Replacements<'_, R>,
    query_converter: Option<&mut dyn CharsetConverter>,
    output: &mut Vec<u8>,
    new_parsed: &mut Parsed,
) -> bool {
    new_parsed.has_opaque_path = base_parsed.has_opaque_path;
    if base_parsed.has_opaque_path {
        return replace_path_url(base, base_parsed, replacements, output, new_parsed);
    }
    let mut utf8 = Vec::new();
    let overridden = R::override_components(base, base_parsed, replacements, &mut utf8);
    do_canonicalize_non_special_url(&overridden, query_converter, output, new_parsed)
}
