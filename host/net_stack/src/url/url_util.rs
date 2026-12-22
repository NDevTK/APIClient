//! Chromium url/url_util.h and url_util.cc at 159.0.8154.112: the scheme registry, and canonicalizing, resolving
//! and replacing a whole URL by dispatching on its scheme.

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, RwLock};

use super::third_party::mozilla::url_parse::{
    Component, Parsed, extract_scheme, parse_file_system_url, parse_non_special_url_internal,
    parse_path_url, parse_standard_url,
};
use super::url_canon::{
    CharsetConverter, ReplacementChar, Replacements, SchemeType, reborrow_converter,
};
use super::url_canon_etc::{canonicalize_scheme, remove_url_whitespace};
use super::url_canon_filesystemurl::{canonicalize_file_system_url, replace_file_system_url};
use super::url_canon_fileurl::{canonicalize_file_url, replace_file_url};
use super::url_canon_internal::{
    CanonChar, append_escaped_char, append_utf16_value, decode_escaped, is_component_char,
};
use super::url_canon_ip::{CanonHostInfo, canonicalize_ip_address};
use super::url_canon_non_special_url::{canonicalize_non_special_url, replace_non_special_url};
use super::url_canon_pathurl::{canonicalize_path_url, replace_path_url};
use super::url_canon_relative::{is_relative_url, resolve_relative_url};
use super::url_canon_stdurl::{canonicalize_standard_url, replace_standard_url};
use super::url_constants::{
    ABOUT_SCHEME, ANDROID_SCHEME, CHROMEOS_STEAM_SCHEME, DATA_SCHEME, DRIVEFS_SCHEME, FILE_SCHEME,
    FILE_SYSTEM_SCHEME, FTP_SCHEME, HTTP_SCHEME, HTTPS_SCHEME, JAVASCRIPT_SCHEME,
    MATERIALIZED_VIEW_SCHEME, STEAM_SCHEME, WS_SCHEME, WSS_SCHEME,
};
#[cfg(windows)]
use super::url_file::{does_begin_unc_path, does_begin_windows_drive_spec};
use super::url_parse_file::parse_file_url;
use super::url_parse_internal::{count_consecutive_slashes_or_backslashes, trim_url};

/// SchemeRegistry: the registered schemes and what each list grants them, at url/'s defaults.
#[derive(Clone, Debug)]
pub struct SchemeRegistry {
    /// Standard (special) schemes. A file URL may have a host but never a port, and its host may be empty.
    pub standard_schemes: Vec<(String, SchemeType)>,
    /// Schemes allowed for referrers; each must be standard with tuple origins.
    pub referrer_schemes: Vec<(String, SchemeType)>,
    /// Schemes that raise no mixed-content warning.
    pub secure_schemes: Vec<String>,
    /// Schemes normal pages cannot link to or access, as file URLs.
    pub local_schemes: Vec<String>,
    /// Schemes whose pages have no access to pages of any other scheme.
    pub no_access_schemes: Vec<String>,
    /// Schemes CORS requests may be sent to.
    pub cors_enabled_schemes: Vec<String>,
    /// Schemes the web may store data under.
    pub web_storage_schemes: Vec<String>,
    /// Schemes that bypass Content-Security-Policy checks.
    pub csp_bypassing_schemes: Vec<String>,
    /// Schemes that are strictly empty documents, committing synchronously.
    pub empty_document_schemes: Vec<String>,
    /// Non-special schemes kept as opaque path URLs for compatibility (crrev.com/c/5465607 and the opt-outs
    /// after it).
    pub opaque_non_special_schemes: Vec<String>,
    /// Schemes with a predefined custom handler, as normalized protocol handler parameters (HTML §8.9.1.3).
    pub predefined_handler_schemes: Vec<(String, String)>,
    pub allow_non_standard_schemes: bool,
}

fn strings(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| (*s).to_owned()).collect()
}

impl Default for SchemeRegistry {
    fn default() -> Self {
        use SchemeType::*;
        SchemeRegistry {
            standard_schemes: vec![
                (HTTPS_SCHEME.into(), SchemeWithHostPortAndUserInformation),
                (HTTP_SCHEME.into(), SchemeWithHostPortAndUserInformation),
                (FILE_SCHEME.into(), SchemeWithHost),
                (FTP_SCHEME.into(), SchemeWithHostPortAndUserInformation),
                (WSS_SCHEME.into(), SchemeWithHostPortAndUserInformation),
                (WS_SCHEME.into(), SchemeWithHostPortAndUserInformation),
                (FILE_SYSTEM_SCHEME.into(), SchemeWithoutAuthority),
            ],
            referrer_schemes: vec![
                (HTTPS_SCHEME.into(), SchemeWithHostPortAndUserInformation),
                (HTTP_SCHEME.into(), SchemeWithHostPortAndUserInformation),
            ],
            secure_schemes: strings(&[HTTPS_SCHEME, WSS_SCHEME, DATA_SCHEME, ABOUT_SCHEME]),
            local_schemes: strings(&[FILE_SCHEME]),
            no_access_schemes: strings(&[ABOUT_SCHEME, JAVASCRIPT_SCHEME, DATA_SCHEME]),
            cors_enabled_schemes: strings(&[HTTPS_SCHEME, HTTP_SCHEME, DATA_SCHEME]),
            web_storage_schemes: strings(&[
                HTTPS_SCHEME,
                HTTP_SCHEME,
                FILE_SCHEME,
                FTP_SCHEME,
                WSS_SCHEME,
                WS_SCHEME,
            ]),
            csp_bypassing_schemes: Vec::new(),
            empty_document_schemes: strings(&[ABOUT_SCHEME]),
            opaque_non_special_schemes: strings(&[
                ANDROID_SCHEME,
                DRIVEFS_SCHEME,
                CHROMEOS_STEAM_SCHEME,
                STEAM_SCHEME,
                MATERIALIZED_VIEW_SCHEME,
            ]),
            predefined_handler_schemes: Vec::new(),
            allow_non_standard_schemes: false,
        }
    }
}

/// The process's registry with its two DCHECK flags: whether it has been read, and whether LockSchemeRegistries
/// ran. A scheme added after either is a startup ordering bug.
struct RegistryState {
    registry: SchemeRegistry,
    locked: bool,
}

static REGISTRY: LazyLock<RwLock<RegistryState>> = LazyLock::new(|| {
    RwLock::new(RegistryState {
        registry: SchemeRegistry::default(),
        locked: false,
    })
});
static REGISTRY_USED: AtomicBool = AtomicBool::new(false);

thread_local! {
    /// ScopedSchemeRegistryForTests: a test's own registry, on its own thread, since Rust runs tests in parallel
    /// where gtest runs them one after another.
    static TEST_REGISTRY: RefCell<Option<(SchemeRegistry, bool, bool)>> = const { RefCell::new(None) };
}

/// GetSchemeRegistry: the registry as it stands, marked as read.
fn with_scheme_registry<T>(f: impl FnOnce(&SchemeRegistry) -> T) -> T {
    let scoped = TEST_REGISTRY.with(|scoped| {
        scoped.borrow_mut().as_mut().map(|(registry, used, _)| {
            *used = true;
            registry.clone()
        })
    });
    if let Some(registry) = scoped {
        return f(&registry);
    }
    REGISTRY_USED.store(true, Ordering::Relaxed);
    f(&REGISTRY
        .read()
        .expect("the scheme registry's lock is not poisoned")
        .registry)
}

/// GetSchemeRegistryWithoutLocking plus DoSchemeModificationPreamble: the registry to add a scheme to, which must
/// not yet have been read or locked.
fn modify_scheme_registry(f: impl FnOnce(&mut SchemeRegistry)) {
    let scoped = TEST_REGISTRY.with(|scoped| scoped.borrow().is_some());
    if scoped {
        TEST_REGISTRY.with(|scoped| {
            let mut scoped = scoped.borrow_mut();
            let (registry, used, locked) = scoped.as_mut().expect("checked above");
            debug_assert!(
                !*used,
                "a scheme is added after the scheme lists have been used"
            );
            debug_assert!(
                !*locked,
                "a scheme is added after the scheme lists have been locked"
            );
            f(registry);
        });
        return;
    }
    debug_assert!(
        !REGISTRY_USED.load(Ordering::Relaxed),
        "a scheme is added after the scheme lists have been used; add it before any URL is canonicalized"
    );
    let mut state = REGISTRY
        .write()
        .expect("the scheme registry's lock is not poisoned");
    debug_assert!(
        !state.locked,
        "a scheme is added after LockSchemeRegistries"
    );
    f(&mut state.registry);
}

/// ScopedSchemeRegistryForTests: while it lives, this thread's scheme additions go to a copy of the registry,
/// which may be modified even after URLs have been canonicalized.
pub struct ScopedSchemeRegistryForTests(());

impl ScopedSchemeRegistryForTests {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        let registry = REGISTRY
            .read()
            .expect("the scheme registry's lock is not poisoned")
            .registry
            .clone();
        TEST_REGISTRY.with(|scoped| *scoped.borrow_mut() = Some((registry, false, false)));
        ScopedSchemeRegistryForTests(())
    }
}

impl Drop for ScopedSchemeRegistryForTests {
    fn drop(&mut self) {
        TEST_REGISTRY.with(|scoped| *scoped.borrow_mut() = None);
    }
}

fn eq_ignore_ascii_case<C: CanonChar>(a: &[C], b: &[u8]) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|(&a, &b)| {
            let a: u32 = a.into();
            u8::try_from(a).is_ok_and(|a| a.eq_ignore_ascii_case(&b))
        })
}

/// DoCompareSchemeComponent: whether `spec[component]` is the lower-case `compare_to`, ASCII case-insensitively;
/// an empty component matches only the empty scheme.
pub(super) fn do_compare_scheme_component<C: CanonChar>(
    spec: &[C],
    component: Component,
    compare_to: &str,
) -> bool {
    if component.is_empty() {
        return compare_to.is_empty();
    }
    eq_ignore_ascii_case(component.as_view_on(spec), compare_to.as_bytes())
}

/// DoIsInSchemes: whether `input` is in `schemes`, with its SchemeType; an empty or absent scheme is in none.
fn do_is_in_schemes<C: CanonChar>(
    input: Option<&[C]>,
    ty: &mut SchemeType,
    schemes: &[(String, SchemeType)],
) -> bool {
    let Some(input) = input.filter(|input| !input.is_empty()) else {
        return false;
    };
    for (scheme, scheme_type) in schemes {
        if eq_ignore_ascii_case(input, scheme.as_bytes()) {
            *ty = *scheme_type;
            return true;
        }
    }
    false
}

fn do_is_standard<C: CanonChar>(input: Option<&[C]>, ty: &mut SchemeType) -> bool {
    with_scheme_registry(|registry| do_is_in_schemes(input, ty, &registry.standard_schemes))
}

fn do_is_opaque_non_special<C: CanonChar>(spec: &[C], scheme: Component) -> bool {
    if scheme.is_empty() {
        return false;
    }
    let scheme_view = scheme.as_view_on(spec);
    with_scheme_registry(|registry| {
        registry
            .opaque_non_special_schemes
            .iter()
            .any(|s| eq_ignore_ascii_case(scheme_view, s.as_bytes()))
    })
}

/// DoFindAndCompareScheme: whether the scheme of `str`, its tabs and newlines removed first as Canonicalize
/// removes them, is `compare`.
fn do_find_and_compare_scheme<C: CanonChar>(
    str: &[C],
    compare: &str,
    found_scheme: Option<&mut Component>,
) -> bool {
    let mut whitespace_buffer = Vec::new();
    let spec = remove_url_whitespace(str, &mut whitespace_buffer, None);
    let mut our_scheme = Component::default();
    if !extract_scheme(spec, &mut our_scheme) {
        if let Some(found_scheme) = found_scheme {
            *found_scheme = Component::default();
        }
        return false;
    }
    if let Some(found_scheme) = found_scheme {
        *found_scheme = our_scheme;
    }
    do_compare_scheme_component(spec, our_scheme, compare)
}

/// WhitespaceRemovalPolicy.
#[derive(Clone, Copy, PartialEq, Eq)]
enum WhitespaceRemovalPolicy {
    RemoveWhitespace,
    DoNotRemoveWhitespace,
}

/// DoCanonicalize: `spec` trimmed, its tabs and newlines removed, parsed by its scheme's parser and canonicalized.
/// On Windows a drive letter or UNC path is a file URL, as Chrome on Windows reads it.
fn do_canonicalize<C: CanonChar>(
    spec: &[C],
    trim_path_end: bool,
    whitespace_policy: WhitespaceRemovalPolicy,
    charset_converter: Option<&mut dyn CharsetConverter>,
    output: &mut Vec<u8>,
    output_parsed: &mut Parsed,
) -> bool {
    let (begin, end) = trim_url(spec, trim_path_end);
    let spec = &spec[begin..end];
    output.reserve(spec.len());
    let mut whitespace_buffer = Vec::new();
    let spec = if whitespace_policy == WhitespaceRemovalPolicy::RemoveWhitespace {
        remove_url_whitespace(
            spec,
            &mut whitespace_buffer,
            Some(&mut output_parsed.potentially_dangling_markup),
        )
    } else {
        spec
    };
    #[cfg(windows)]
    if does_begin_unc_path(spec, 0, false) || does_begin_windows_drive_spec(spec, 0) {
        return canonicalize_file_url(
            spec,
            &parse_file_url(spec),
            charset_converter,
            output,
            output_parsed,
        );
    }
    let mut scheme = Component::default();
    if !extract_scheme(spec, &mut scheme) {
        return false;
    }
    let mut scheme_type = SchemeType::SchemeWithHostPortAndUserInformation;
    if do_compare_scheme_component(spec, scheme, FILE_SCHEME) {
        canonicalize_file_url(
            spec,
            &parse_file_url(spec),
            charset_converter,
            output,
            output_parsed,
        )
    } else if do_compare_scheme_component(spec, scheme, FILE_SYSTEM_SCHEME) {
        canonicalize_file_system_url(
            spec,
            &parse_file_system_url(spec),
            charset_converter,
            output,
            output_parsed,
        )
    } else if do_is_standard(Some(scheme.as_view_on(spec)), &mut scheme_type) {
        canonicalize_standard_url(
            spec,
            &parse_standard_url(spec),
            scheme_type,
            charset_converter,
            output,
            output_parsed,
        )
    } else if !do_is_opaque_non_special(spec, scheme) {
        canonicalize_non_special_url(
            spec,
            &parse_non_special_url_internal(spec, trim_path_end),
            charset_converter,
            output,
            output_parsed,
        )
    } else {
        canonicalize_path_url(
            spec,
            &parse_path_url(spec, trim_path_end),
            output,
            output_parsed,
        )
    }
}

/// DoResolveRelative: `in_relative` resolved against the canonical `base_spec`, or canonicalized alone when it
/// is absolute. A non-hierarchical base with an authority ("data://host/") resolves as a standard URL would and
/// is then canonicalized again.
fn do_resolve_relative<C: ReplacementChar>(
    base_spec: &[u8],
    base_parsed: &Parsed,
    in_relative: &[C],
    mut charset_converter: Option<&mut dyn CharsetConverter>,
    output: &mut Vec<u8>,
    output_parsed: &mut Parsed,
) -> bool {
    let mut whitespace_buffer = Vec::new();
    let relative = remove_url_whitespace(
        in_relative,
        &mut whitespace_buffer,
        Some(&mut output_parsed.potentially_dangling_markup),
    );
    let mut base_is_authority_based = false;
    let mut base_is_hierarchical = false;
    if base_parsed.scheme.is_nonempty() {
        let after_scheme = (base_parsed.scheme.end() + 1) as usize;
        let num_slashes = count_consecutive_slashes_or_backslashes(base_spec, after_scheme);
        base_is_authority_based = num_slashes > 1;
        base_is_hierarchical = num_slashes > 0;
    }
    let is_hierarchical_base = base_parsed.scheme.is_nonempty() && !base_parsed.has_opaque_path;
    let mut is_relative = false;
    let mut relative_component = Component::default();
    if !is_relative_url(
        base_spec,
        base_parsed,
        relative,
        base_is_hierarchical || is_hierarchical_base,
        &mut is_relative,
        &mut relative_component,
    ) {
        return false;
    }
    if is_relative && base_is_authority_based && !is_hierarchical_base {
        let base_parsed_authority = parse_standard_url(base_spec);
        if base_parsed_authority.host.is_nonempty() {
            let mut temporary_output = Vec::new();
            let did_resolve_succeed = resolve_relative_url(
                base_spec,
                &base_parsed_authority,
                false,
                relative,
                relative_component,
                reborrow_converter(&mut charset_converter),
                &mut temporary_output,
                output_parsed,
            );
            // output_parsed describes the standard-URL reading of the base, so it is made again.
            do_canonicalize(
                &temporary_output,
                true,
                WhitespaceRemovalPolicy::RemoveWhitespace,
                charset_converter,
                output,
                output_parsed,
            );
            return did_resolve_succeed;
        }
    } else if is_relative {
        let file_base_scheme = base_parsed.scheme.is_nonempty()
            && do_compare_scheme_component(base_spec, base_parsed.scheme, FILE_SCHEME);
        return resolve_relative_url(
            base_spec,
            base_parsed,
            file_base_scheme,
            relative,
            relative_component,
            charset_converter,
            output,
            output_parsed,
        );
    }
    do_canonicalize(
        relative,
        true,
        WhitespaceRemovalPolicy::DoNotRemoveWhitespace,
        charset_converter,
        output,
        output_parsed,
    )
}

/// DoReplaceComponents: the canonical `spec` with the components `replacements` overrides, re-canonicalized by
/// its scheme's rules. A new scheme is substituted as text and the whole re-parsed, which is what script
/// building a URL through the location object expects.
fn do_replace_components<R: ReplacementChar>(
    spec: &[u8],
    parsed: &Parsed,
    replacements: &Replacements<'_, R>,
    mut charset_converter: Option<&mut dyn CharsetConverter>,
    output: &mut Vec<u8>,
    out_parsed: &mut Parsed,
) -> bool {
    if replacements.is_scheme_overridden() {
        let mut scheme_replaced = Vec::new();
        let mut scheme_replaced_parsed = Component::default();
        canonicalize_scheme(
            replacements.maybe_scheme(),
            &mut scheme_replaced,
            &mut scheme_replaced_parsed,
        );
        // The input is canonical, so a colon always follows the scheme or where it would be.
        let spec_after_colon = if parsed.scheme.is_valid() {
            (parsed.scheme.end() + 1) as usize
        } else {
            1
        };
        if spec.len() > spec_after_colon {
            scheme_replaced.extend_from_slice(&spec[spec_after_colon..]);
        }
        let mut recanonicalized = Vec::new();
        let mut recanonicalized_parsed = Parsed::default();
        do_canonicalize(
            &scheme_replaced,
            true,
            WhitespaceRemovalPolicy::RemoveWhitespace,
            reborrow_converter(&mut charset_converter),
            &mut recanonicalized,
            &mut recanonicalized_parsed,
        );
        // The recursion re-checks every component, so a failure above may be repaired by a replacement.
        let mut replacements_no_scheme = replacements.clone();
        replacements_no_scheme.set_scheme_unchanged();
        // A replacement may remove the dangling markup; the mark is kept, failing closed.
        if parsed.potentially_dangling_markup {
            out_parsed.potentially_dangling_markup = true;
        }
        return do_replace_components(
            &recanonicalized,
            &recanonicalized_parsed,
            &replacements_no_scheme,
            charset_converter,
            output,
            out_parsed,
        );
    }
    output.reserve(spec.len());
    if do_compare_scheme_component(spec, parsed.scheme, FILE_SCHEME) {
        return replace_file_url(
            spec,
            parsed,
            replacements,
            charset_converter,
            output,
            out_parsed,
        );
    }
    if do_compare_scheme_component(spec, parsed.scheme, FILE_SYSTEM_SCHEME) {
        return replace_file_system_url(
            spec,
            parsed,
            replacements,
            charset_converter,
            output,
            out_parsed,
        );
    }
    let mut scheme_type = SchemeType::SchemeWithHostPortAndUserInformation;
    if do_is_standard(parsed.scheme.maybe_as_view_on(spec), &mut scheme_type) {
        return replace_standard_url(
            spec,
            parsed,
            replacements,
            scheme_type,
            charset_converter,
            output,
            out_parsed,
        );
    }
    if !do_is_opaque_non_special(spec, parsed.scheme) {
        return replace_non_special_url(
            spec,
            parsed,
            replacements,
            charset_converter,
            output,
            out_parsed,
        );
    }
    replace_path_url(spec, parsed, replacements, output, out_parsed)
}

fn add_scheme(new_scheme: &str, schemes: impl FnOnce(&mut SchemeRegistry) -> &mut Vec<String>) {
    debug_assert!(!new_scheme.is_empty(), "an empty scheme is registered");
    debug_assert_eq!(
        new_scheme.to_ascii_lowercase(),
        new_scheme,
        "a registered scheme is lower case"
    );
    modify_scheme_registry(|registry| {
        let schemes = schemes(registry);
        debug_assert!(
            !schemes.iter().any(|s| s == new_scheme),
            "{new_scheme} is registered twice"
        );
        schemes.push(new_scheme.to_owned());
    });
}

fn add_scheme_with_type(
    new_scheme: &str,
    ty: SchemeType,
    schemes: impl FnOnce(&mut SchemeRegistry) -> &mut Vec<(String, SchemeType)>,
) {
    debug_assert!(!new_scheme.is_empty(), "an empty scheme is registered");
    debug_assert_eq!(
        new_scheme.to_ascii_lowercase(),
        new_scheme,
        "a registered scheme is lower case"
    );
    modify_scheme_registry(|registry| {
        let schemes = schemes(registry);
        debug_assert!(
            !schemes.iter().any(|(s, _)| s == new_scheme),
            "{new_scheme} is registered twice"
        );
        schemes.push((new_scheme.to_owned(), ty));
    });
}

/// ClearSchemesForTests: the registry back to its defaults.
pub fn clear_schemes_for_tests() {
    modify_scheme_registry(|registry| *registry = SchemeRegistry::default());
}

/// EnableNonStandardSchemesForAndroidWebView.
pub fn enable_non_standard_schemes_for_android_web_view() {
    modify_scheme_registry(|registry| registry.allow_non_standard_schemes = true);
}

/// AllowNonStandardSchemesForAndroidWebView.
pub fn allow_non_standard_schemes_for_android_web_view() -> bool {
    with_scheme_registry(|registry| registry.allow_non_standard_schemes)
}

/// AddStandardScheme.
pub fn add_standard_scheme(new_scheme: &str, ty: SchemeType) {
    add_scheme_with_type(new_scheme, ty, |r| &mut r.standard_schemes);
}

/// GetStandardSchemes.
pub fn get_standard_schemes() -> Vec<String> {
    with_scheme_registry(|registry| {
        registry
            .standard_schemes
            .iter()
            .map(|(s, _)| s.clone())
            .collect()
    })
}

/// AddReferrerScheme.
pub fn add_referrer_scheme(new_scheme: &str, ty: SchemeType) {
    add_scheme_with_type(new_scheme, ty, |r| &mut r.referrer_schemes);
}

/// AddSecureScheme.
pub fn add_secure_scheme(new_scheme: &str) {
    add_scheme(new_scheme, |r| &mut r.secure_schemes);
}

/// GetSecureSchemes.
pub fn get_secure_schemes() -> Vec<String> {
    with_scheme_registry(|registry| registry.secure_schemes.clone())
}

/// AddLocalScheme.
pub fn add_local_scheme(new_scheme: &str) {
    add_scheme(new_scheme, |r| &mut r.local_schemes);
}

/// GetLocalSchemes.
pub fn get_local_schemes() -> Vec<String> {
    with_scheme_registry(|registry| registry.local_schemes.clone())
}

/// AddNoAccessScheme.
pub fn add_no_access_scheme(new_scheme: &str) {
    add_scheme(new_scheme, |r| &mut r.no_access_schemes);
}

/// GetNoAccessSchemes.
pub fn get_no_access_schemes() -> Vec<String> {
    with_scheme_registry(|registry| registry.no_access_schemes.clone())
}

/// AddCorsEnabledScheme.
pub fn add_cors_enabled_scheme(new_scheme: &str) {
    add_scheme(new_scheme, |r| &mut r.cors_enabled_schemes);
}

/// GetCorsEnabledSchemes.
pub fn get_cors_enabled_schemes() -> Vec<String> {
    with_scheme_registry(|registry| registry.cors_enabled_schemes.clone())
}

/// AddWebStorageScheme.
pub fn add_web_storage_scheme(new_scheme: &str) {
    add_scheme(new_scheme, |r| &mut r.web_storage_schemes);
}

/// GetWebStorageSchemes.
pub fn get_web_storage_schemes() -> Vec<String> {
    with_scheme_registry(|registry| registry.web_storage_schemes.clone())
}

/// AddCSPBypassingScheme.
pub fn add_csp_bypassing_scheme(new_scheme: &str) {
    add_scheme(new_scheme, |r| &mut r.csp_bypassing_schemes);
}

/// GetCSPBypassingSchemes.
pub fn get_csp_bypassing_schemes() -> Vec<String> {
    with_scheme_registry(|registry| registry.csp_bypassing_schemes.clone())
}

/// AddEmptyDocumentScheme.
pub fn add_empty_document_scheme(new_scheme: &str) {
    add_scheme(new_scheme, |r| &mut r.empty_document_schemes);
}

/// GetEmptyDocumentSchemes.
pub fn get_empty_document_schemes() -> Vec<String> {
    with_scheme_registry(|registry| registry.empty_document_schemes.clone())
}

/// AddPredefinedHandlerScheme.
pub fn add_predefined_handler_scheme(new_scheme: &str, handler: &str) {
    debug_assert!(!new_scheme.is_empty(), "an empty scheme is registered");
    debug_assert!(
        !handler.is_empty(),
        "{new_scheme} is registered with an empty handler"
    );
    debug_assert_eq!(
        new_scheme.to_ascii_lowercase(),
        new_scheme,
        "a registered scheme is lower case"
    );
    modify_scheme_registry(|registry| {
        let schemes = &mut registry.predefined_handler_schemes;
        debug_assert!(
            !schemes.iter().any(|(s, _)| s == new_scheme),
            "{new_scheme} is registered twice"
        );
        schemes.push((new_scheme.to_owned(), handler.to_owned()));
    });
}

/// GetPredefinedHandlerSchemes.
pub fn get_predefined_handler_schemes() -> Vec<(String, String)> {
    with_scheme_registry(|registry| registry.predefined_handler_schemes.clone())
}

/// LockSchemeRegistries: no scheme may be added after this.
pub fn lock_scheme_registries() {
    let locked_scoped = TEST_REGISTRY.with(|scoped| {
        scoped
            .borrow_mut()
            .as_mut()
            .map(|(_, _, locked)| *locked = true)
            .is_some()
    });
    if !locked_scoped {
        REGISTRY
            .write()
            .expect("the scheme registry's lock is not poisoned")
            .locked = true;
    }
}

/// IsStandard: whether `scheme` is a registered standard (special) scheme.
pub fn is_standard<C: CanonChar>(scheme: &[C]) -> bool {
    let mut unused_scheme_type = SchemeType::SchemeWithHostPortAndUserInformation;
    do_is_standard(Some(scheme), &mut unused_scheme_type)
}

/// IsStandard over a scheme that may not be there.
pub fn is_standard_opt<C: CanonChar>(scheme: Option<&[C]>) -> bool {
    let mut unused_scheme_type = SchemeType::SchemeWithHostPortAndUserInformation;
    do_is_standard(scheme, &mut unused_scheme_type)
}

/// IsStandardScheme.
pub fn is_standard_scheme(scheme: &str) -> bool {
    is_standard(scheme.as_bytes())
}

/// GetStandardSchemeType.
pub fn get_standard_scheme_type<C: CanonChar>(scheme: Option<&[C]>, ty: &mut SchemeType) -> bool {
    do_is_standard(scheme, ty)
}

/// IsReferrerScheme.
pub fn is_referrer_scheme(scheme: Option<&[u8]>) -> bool {
    let mut unused_scheme_type = SchemeType::SchemeWithHostPortAndUserInformation;
    with_scheme_registry(|registry| {
        do_is_in_schemes(scheme, &mut unused_scheme_type, &registry.referrer_schemes)
    })
}

/// FindAndCompareScheme.
pub fn find_and_compare_scheme<C: CanonChar>(
    str: &[C],
    compare: &str,
    found_scheme: Option<&mut Component>,
) -> bool {
    do_find_and_compare_scheme(str, compare, found_scheme)
}

/// DomainIs: whether the canonical host is `canonical_domain` or a subdomain of it, a trailing dot on the host
/// alone ignored.
pub fn domain_is(canonical_host: &[u8], canonical_domain: &[u8]) -> bool {
    if canonical_host.is_empty() || canonical_domain.is_empty() {
        return false;
    }
    let mut host_len = canonical_host.len();
    if canonical_host.last() == Some(&b'.') && canonical_domain.last() != Some(&b'.') {
        host_len -= 1;
    }
    if host_len < canonical_domain.len() {
        return false;
    }
    let host_first_pos = host_len - canonical_domain.len();
    if &canonical_host[host_first_pos..host_len] != canonical_domain {
        return false;
    }
    // "www.iamnotgoogle.com" is not in "google.com": a dot must precede the match.
    if canonical_domain[0] != b'.'
        && host_len > canonical_domain.len()
        && canonical_host[host_first_pos - 1] != b'.'
    {
        return false;
    }
    true
}

/// HostIsIPAddress.
pub fn host_is_ip_address(host: &[u8]) -> bool {
    let mut ignored_output = Vec::new();
    let mut host_info = CanonHostInfo::default();
    canonicalize_ip_address(host, &mut ignored_output, &mut host_info);
    host_info.is_ip_address()
}

/// Canonicalize: `spec` as a whole URL, into `output` and `output_parsed`. False when the URL is invalid; the
/// output is then as close to canonical as it can be.
pub fn canonicalize<C: CanonChar>(
    spec: &[C],
    trim_path_end: bool,
    charset_converter: Option<&mut dyn CharsetConverter>,
    output: &mut Vec<u8>,
    output_parsed: &mut Parsed,
) -> bool {
    do_canonicalize(
        spec,
        trim_path_end,
        WhitespaceRemovalPolicy::RemoveWhitespace,
        charset_converter,
        output,
        output_parsed,
    )
}

/// ResolveRelative.
pub fn resolve_relative<C: ReplacementChar>(
    base_spec: &[u8],
    base_parsed: &Parsed,
    relative: &[C],
    charset_converter: Option<&mut dyn CharsetConverter>,
    output: &mut Vec<u8>,
    output_parsed: &mut Parsed,
) -> bool {
    do_resolve_relative(
        base_spec,
        base_parsed,
        relative,
        charset_converter,
        output,
        output_parsed,
    )
}

/// ReplaceComponents.
pub fn replace_components<R: ReplacementChar>(
    spec: &[u8],
    parsed: &Parsed,
    replacements: &Replacements<'_, R>,
    charset_converter: Option<&mut dyn CharsetConverter>,
    output: &mut Vec<u8>,
    out_parsed: &mut Parsed,
) -> bool {
    do_replace_components(
        spec,
        parsed,
        replacements,
        charset_converter,
        output,
        out_parsed,
    )
}

/// DecodeUrlMode: what DecodeUrlEscapeSequences makes of bytes that are not UTF-8.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecodeUrlMode {
    /// Each invalid sequence is U+FFFD.
    Utf8,
    /// When any sequence is invalid, every byte is its own code point (isomorphic decode).
    Utf8OrIsomorphic,
}

/// DecodeUrlEscapeSequences: `input` unescaped and decoded as `mode` says, appended to `output` as UTF-16. An
/// invalid escape keeps its `%`.
pub fn decode_url_escape_sequences(input: &[u8], mode: DecodeUrlMode, output: &mut Vec<u16>) {
    if input.is_empty() {
        return;
    }
    let mut unescaped_chars = Vec::with_capacity(input.len());
    let mut i = 0;
    while i < input.len() {
        if input[i] == b'%' {
            unescaped_chars.push(decode_escaped(input, &mut i).unwrap_or(b'%'));
        } else {
            unescaped_chars.push(input[i]);
        }
        i += 1;
    }
    let output_initial_length = output.len();
    let mut i = 0;
    while i < unescaped_chars.len() {
        let uch = unescaped_chars[i];
        if uch < 0x80 {
            output.push(u16::from(uch));
        } else {
            let mut next_character = i;
            let mut code_point = 0;
            if u8::read_utf_char_lossy(&unescaped_chars, &mut next_character, &mut code_point) {
                append_utf16_value(code_point, output);
                i = next_character;
            } else if mode == DecodeUrlMode::Utf8 {
                debug_assert_eq!(
                    code_point, 0xFFFD,
                    "a lossy read writes U+FFFD for an invalid sequence"
                );
                append_utf16_value(code_point, output);
                i = next_character;
            } else {
                output.truncate(output_initial_length);
                output.extend(unescaped_chars.iter().map(|&b| u16::from(b)));
                break;
            }
        }
        i += 1;
    }
}

/// DecodeUrlEscapeSequences to UTF-8.
pub fn decode_url_escape_sequences_to_string(input: &[u8], mode: DecodeUrlMode) -> String {
    let mut output = Vec::new();
    decode_url_escape_sequences(input, mode, &mut output);
    String::from_utf16_lossy(&output)
}

/// EncodeUriComponent: `input` with every byte encodeURIComponent escapes escaped (ECMA-262 §19.2.6.5).
pub fn encode_uri_component(input: &[u8], output: &mut Vec<u8>) {
    for &c in input {
        if is_component_char(c) {
            output.push(c);
        } else {
            append_escaped_char(u32::from(c), output);
        }
    }
}

/// IsUriComponentChar.
pub fn is_uri_component_char(c: u8) -> bool {
    is_component_char(c)
}

/// HasInvalidUrlEscapeSequences: whether a `%` in `input` is not followed by two hex digits.
pub fn has_invalid_url_escape_sequences(input: &[u8]) -> bool {
    let mut i = 0;
    while i < input.len() {
        if input[i] == b'%' && decode_escaped(input, &mut i).is_none() {
            return true;
        }
        i += 1;
    }
    false
}

/// IsAndroidWebViewHackEnabledScheme.
pub fn is_android_web_view_hack_enabled_scheme(scheme: &str) -> bool {
    allow_non_standard_schemes_for_android_web_view() && !is_standard_scheme(scheme)
}
