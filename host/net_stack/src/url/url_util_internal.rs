//! Chromium url/url_util_internal.h at 159.0.8154.112: the scheme comparison url_parse and the canonicalizers
//! share with url_util.

use super::third_party::mozilla::url_parse::Component;
use super::url_canon_internal::CanonChar;
use super::url_util::do_compare_scheme_component;

/// CompareSchemeComponent: whether `spec[component]` is the lower-case scheme `compare_to`, ASCII
/// case-insensitively.
pub fn compare_scheme_component<C: CanonChar>(
    spec: &[C],
    component: Component,
    compare_to: &str,
) -> bool {
    do_compare_scheme_component(spec, component, compare_to)
}
