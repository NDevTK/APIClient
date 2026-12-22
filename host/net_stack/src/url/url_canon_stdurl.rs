//! Chromium url/url_canon_stdurl.cc at 159.0.8154.112: canonicalizing a special ("standard") URL, one with an
//! authority holding a host.

use super::third_party::mozilla::url_parse::{Component, PORT_UNSPECIFIED, Parsed};
use super::url_canon::{CharsetConverter, ReplacementChar, Replacements, SchemeType};
use super::url_canon_etc::{
    canonicalize_port, canonicalize_ref, canonicalize_scheme, canonicalize_user_info,
};
use super::url_canon_host::canonicalize_special_host;
use super::url_canon_internal::CanonChar;
use super::url_canon_path::canonicalize_path;
use super::url_canon_query::canonicalize_query;
use super::url_constants::{FTP_SCHEME, HTTP_SCHEME, HTTPS_SCHEME, WS_SCHEME, WSS_SCHEME};

/// DoCanonicalizeStandardUrl: the components of `source` canonicalized into `output` as a URL of `scheme_type`.
/// False when a component is invalid or there is no host, which a special URL must have.
fn do_canonicalize_standard_url<C: CanonChar>(
    source: &Replacements<'_, C>,
    scheme_type: SchemeType,
    query_converter: Option<&mut dyn CharsetConverter>,
    output: &mut Vec<u8>,
    new_parsed: &mut Parsed,
) -> bool {
    let parsed = source.components();
    debug_assert!(!parsed.has_opaque_path, "a special URL has no opaque path");
    let mut success = canonicalize_scheme(source.maybe_scheme(), output, &mut new_parsed.scheme);
    let scheme_supports_user_info = scheme_type == SchemeType::SchemeWithHostPortAndUserInformation;
    let scheme_supports_ports = matches!(
        scheme_type,
        SchemeType::SchemeWithHostPortAndUserInformation | SchemeType::SchemeWithHostAndPort
    );
    let have_authority = (scheme_supports_user_info
        && (parsed.username.is_valid() || parsed.password.is_valid()))
        || parsed.host.is_nonempty()
        || (scheme_supports_ports && parsed.port.is_valid());
    if have_authority {
        // The authority's slashes are written only after a scheme.
        if parsed.scheme.is_valid() {
            output.extend_from_slice(b"//");
        }
        if scheme_supports_user_info {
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
        success &= canonicalize_special_host(
            source.spec_until_host_or_empty(),
            parsed.host,
            output,
            &mut new_parsed.host,
        );
        if parsed.host.is_empty() {
            success = false;
        }
        if scheme_supports_ports {
            let default_port = default_port_for_scheme(new_parsed.scheme.as_view_on(output));
            success &= canonicalize_port(
                source.maybe_port(),
                default_port,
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
        success = false;
    }
    if parsed.path.is_valid() {
        success &= canonicalize_path(source.maybe_path(), output, &mut new_parsed.path);
    } else if have_authority || parsed.query.is_valid() || parsed.r#ref.is_valid() {
        // An empty path is "/" when an authority or something after the path is there.
        new_parsed.path = Component::create(output.len(), 1);
        output.push(b'/');
    } else {
        new_parsed.path.reset();
    }
    canonicalize_query(
        source.maybe_query(),
        query_converter,
        output,
        &mut new_parsed.query,
    );
    // A ref's failure is ignored: the page can still load.
    canonicalize_ref(source.maybe_ref(), output, &mut new_parsed.r#ref);
    if parsed.potentially_dangling_markup {
        new_parsed.potentially_dangling_markup = true;
    }
    success
}

/// DefaultPortForScheme: the default port of a canonical scheme (URL Standard §4.1 URL representation, default
/// port), or PORT_UNSPECIFIED.
pub fn default_port_for_scheme(scheme: &[u8]) -> i32 {
    match scheme {
        s if s == HTTP_SCHEME.as_bytes() => 80,
        s if s == HTTPS_SCHEME.as_bytes() => 443,
        s if s == FTP_SCHEME.as_bytes() => 21,
        s if s == WSS_SCHEME.as_bytes() => 443,
        s if s == WS_SCHEME.as_bytes() => 80,
        _ => PORT_UNSPECIFIED,
    }
}

/// CanonicalizeStandardUrl.
pub fn canonicalize_standard_url<C: CanonChar>(
    spec: &[C],
    parsed: &Parsed,
    scheme_type: SchemeType,
    query_converter: Option<&mut dyn CharsetConverter>,
    output: &mut Vec<u8>,
    new_parsed: &mut Parsed,
) -> bool {
    do_canonicalize_standard_url(
        &Replacements::from_spec(spec, parsed),
        scheme_type,
        query_converter,
        output,
        new_parsed,
    )
}

/// ReplaceStandardUrl: `base` with the components `replacements` overrides, every component re-canonicalized
/// (DoReplaceComponents relies on that). 16-bit replacements are converted to UTF-8 first.
pub fn replace_standard_url<R: ReplacementChar>(
    base: &[u8],
    base_parsed: &Parsed,
    replacements: &Replacements<'_, R>,
    scheme_type: SchemeType,
    query_converter: Option<&mut dyn CharsetConverter>,
    output: &mut Vec<u8>,
    new_parsed: &mut Parsed,
) -> bool {
    let mut utf8 = Vec::new();
    let overridden = R::override_components(base, base_parsed, replacements, &mut utf8);
    do_canonicalize_standard_url(
        &overridden,
        scheme_type,
        query_converter,
        output,
        new_parsed,
    )
}
