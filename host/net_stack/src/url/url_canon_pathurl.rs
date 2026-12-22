//! Chromium url/url_canon_pathurl.cc at 159.0.8154.112: canonicalizing a "path URL", one with no authority and an
//! opaque path, such as "javascript:" and "data:" (URL Standard §4.4 URL parsing, opaque path state).

use super::third_party::mozilla::url_parse::{Component, Parsed};
use super::url_canon::{ReplacementChar, Replacements};
use super::url_canon_etc::{canonicalize_ref, canonicalize_scheme};
use super::url_canon_internal::{
    CanonChar, append_utf8_escaped_char, is_in_c0_control_percent_encode_set,
};
use super::url_canon_query::canonicalize_query;

/// DoCanonicalizePathComponent: `source` with the C0 control percent-encode set escaped as UTF-8 and everything
/// else left as it is, which keeps a javascript: URL readable; a component that is not there stays so.
fn do_canonicalize_path_component<C: CanonChar>(
    source: Option<&[C]>,
    output: &mut Vec<u8>,
    new_component: &mut Component,
) {
    let Some(source) = source else {
        new_component.reset();
        return;
    };
    let begin = output.len();
    let mut i = 0;
    while i < source.len() {
        if is_in_c0_control_percent_encode_set(source[i]) {
            append_utf8_escaped_char(source, &mut i, output);
        } else {
            output.push(source[i].into() as u8);
        }
        i += 1;
    }
    *new_component = Component::create(begin, output.len() - begin);
}

/// DoCanonicalizePathUrl: the scheme, the opaque path, and the query in UTF-8 (never a document's encoding) and
/// the ref. The path never fails.
fn do_canonicalize_path_url<C: CanonChar>(
    source: &Replacements<'_, C>,
    output: &mut Vec<u8>,
    new_parsed: &mut Parsed,
) -> bool {
    let success = canonicalize_scheme(source.maybe_scheme(), output, &mut new_parsed.scheme);
    new_parsed.username.reset();
    new_parsed.password.reset();
    new_parsed.host.reset();
    new_parsed.port.reset();
    do_canonicalize_path_component(source.maybe_path(), output, &mut new_parsed.path);
    canonicalize_query(source.maybe_query(), None, output, &mut new_parsed.query);
    canonicalize_ref(source.maybe_ref(), output, &mut new_parsed.r#ref);
    success
}

/// CanonicalizePathUrl.
pub fn canonicalize_path_url<C: CanonChar>(
    spec: &[C],
    parsed: &Parsed,
    output: &mut Vec<u8>,
    new_parsed: &mut Parsed,
) -> bool {
    do_canonicalize_path_url(&Replacements::from_spec(spec, parsed), output, new_parsed)
}

/// CanonicalizePathUrlPath: an opaque path alone.
pub fn canonicalize_path_url_path<C: CanonChar>(
    source: Option<&[C]>,
    output: &mut Vec<u8>,
    new_component: &mut Component,
) {
    do_canonicalize_path_component(source, output, new_component);
}

/// ReplacePathUrl.
pub fn replace_path_url<R: ReplacementChar>(
    base: &[u8],
    base_parsed: &Parsed,
    replacements: &Replacements<'_, R>,
    output: &mut Vec<u8>,
    new_parsed: &mut Parsed,
) -> bool {
    let mut utf8 = Vec::new();
    let overridden = R::override_components(base, base_parsed, replacements, &mut utf8);
    do_canonicalize_path_url(&overridden, output, new_parsed)
}
