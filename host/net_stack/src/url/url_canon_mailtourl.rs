//! Chromium url/url_canon_mailtourl.cc at 159.0.8154.112: canonicalizing a mailto: URL, which has only a scheme,
//! a path and a query.

use super::third_party::mozilla::url_parse::{Component, Parsed};
use super::url_canon::{ReplacementChar, Replacements};
use super::url_canon_internal::{CanonChar, append_utf8_escaped_char};
use super::url_canon_query::canonicalize_query;

/// ShouldEncodeMailboxCharacter: what a mailto path escapes beyond the C0 control set, against command injection
/// through mailto handlers (crbug.com/711020): space, `"`, `<`, `>`, `` ` ``, `{`, `|`, `}` and non-ASCII.
fn should_encode_mailbox_character(uch: u32) -> bool {
    !(0x21..=0x7e).contains(&uch) || matches!(uch, 0x22 | 0x3c | 0x3e | 0x60 | 0x7b | 0x7c | 0x7d)
}

/// DoCanonicalizeMailtoUrl: "mailto:", the path and the query in UTF-8; false when the path held an undecodable
/// sequence.
fn do_canonicalize_mailto_url<C: CanonChar>(
    source: &Replacements<'_, C>,
    output: &mut Vec<u8>,
    new_parsed: &mut Parsed,
) -> bool {
    new_parsed.username = Component::default();
    new_parsed.password = Component::default();
    new_parsed.host = Component::default();
    new_parsed.port = Component::default();
    new_parsed.r#ref = Component::default();
    new_parsed.scheme = Component::create(output.len(), 6);
    output.extend_from_slice(b"mailto:");
    let mut success = true;
    if source.components().path.is_valid() {
        let begin = output.len();
        let path_view = source.maybe_path().expect("the path is there");
        let mut i = 0;
        while i < path_view.len() {
            let uch: u32 = path_view[i].into();
            if should_encode_mailbox_character(uch) {
                success &= append_utf8_escaped_char(path_view, &mut i, output);
            } else {
                output.push(uch as u8);
            }
            i += 1;
        }
        new_parsed.path = Component::create(begin, output.len() - begin);
    } else {
        new_parsed.path.reset();
    }
    canonicalize_query(source.maybe_query(), None, output, &mut new_parsed.query);
    success
}

/// CanonicalizeMailtoUrl.
pub fn canonicalize_mailto_url<C: CanonChar>(
    spec: &[C],
    parsed: &Parsed,
    output: &mut Vec<u8>,
    new_parsed: &mut Parsed,
) -> bool {
    do_canonicalize_mailto_url(&Replacements::from_spec(spec, parsed), output, new_parsed)
}

/// ReplaceMailtoUrl.
pub fn replace_mailto_url<R: ReplacementChar>(
    base: &[u8],
    base_parsed: &Parsed,
    replacements: &Replacements<'_, R>,
    output: &mut Vec<u8>,
    new_parsed: &mut Parsed,
) -> bool {
    let mut utf8 = Vec::new();
    let overridden = R::override_components(base, base_parsed, replacements, &mut utf8);
    do_canonicalize_mailto_url(&overridden, output, new_parsed)
}
