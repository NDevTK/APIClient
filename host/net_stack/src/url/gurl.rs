//! Chromium url/gurl.h and gurl.cc at 159.0.8154.112: GURL, a URL canonicalized on construction, holding its
//! canonical spec and where each component is in it. An invalid URL keeps the output canonicalization made, as
//! close to canonical as it could be.

use std::cmp::Ordering;
use std::fmt;
use std::hash::{Hash, Hasher};

use super::third_party::mozilla::url_parse::{
    Component, ComponentType, PORT_UNSPECIFIED, Parsed, extract_file_name, parse_port,
};
use super::url_canon::{ReplacementChar, Replacements};
use super::url_canon_internal::CanonChar;
use super::url_canon_stdurl::default_port_for_scheme;
use super::url_constants::{
    ABOUT_BLANK_PATH, ABOUT_SCHEME, ABOUT_SRCDOC_PATH, BLOB_SCHEME, DATA_SCHEME, FILE_SCHEME,
    FILE_SYSTEM_SCHEME, HTTP_SCHEME, HTTPS_SCHEME, JAVASCRIPT_SCHEME, WS_SCHEME, WSS_SCHEME,
};
use super::url_util;

/// GURL.
#[derive(Clone, Default)]
pub struct Gurl {
    /// The canonical spec, which is ASCII: every canonicalizer escapes what is not.
    spec: String,
    is_valid: bool,
    parsed: Parsed,
    /// A valid filesystem: URL's inner URL.
    inner_url: Option<Box<Gurl>>,
}

/// The canonical output as the spec. Every canonicalizer writes ASCII, escaping anything else.
fn spec_from_output(output: Vec<u8>) -> String {
    String::from_utf8(output).expect("canonical URL output is ASCII")
}

impl Gurl {
    /// GURL(): the empty, invalid URL.
    pub fn empty() -> Self {
        Gurl::default()
    }

    /// GURL(std::string_view): `url_string` canonicalized, trimmed of leading and trailing spaces and controls.
    pub fn new(url_string: &str) -> Self {
        Gurl::from_units(url_string.as_bytes(), true)
    }

    /// GURL(std::string_view) over bytes that need not be UTF-8: each undecodable sequence is U+FFFD.
    pub fn from_bytes(url_string: &[u8]) -> Self {
        Gurl::from_units(url_string, true)
    }

    /// GURL(std::u16string_view).
    pub fn from_utf16(url_string: &[u16]) -> Self {
        Gurl::from_units(url_string, true)
    }

    /// GURL(url_string, RETAIN_TRAILING_PATH_WHITEPACE): a path URL keeps its trailing spaces.
    pub fn new_retaining_trailing_path_whitespace(url_string: &str) -> Self {
        Gurl::from_units(url_string.as_bytes(), false)
    }

    /// InitCanonical.
    fn from_units<C: CanonChar>(input_spec: &[C], trim_path_end: bool) -> Self {
        let mut output = Vec::new();
        let mut parsed = Parsed::default();
        let is_valid =
            url_util::canonicalize(input_spec, trim_path_end, None, &mut output, &mut parsed);
        let mut url = Gurl {
            spec: spec_from_output(output),
            is_valid,
            parsed,
            inner_url: None,
        };
        url.set_inner_url();
        debug_assert!(
            !url.is_valid || !url.spec.is_empty(),
            "a valid URL has a spec"
        );
        url
    }

    /// GURL(canonical_spec, parsed, is_valid): a spec already canonical, with its Parsed. In a dev build the
    /// spec is canonicalized again and must come out the same.
    pub fn from_canonical(canonical_spec: String, parsed: &Parsed, is_valid: bool) -> Self {
        let mut url = Gurl {
            spec: canonical_spec,
            is_valid,
            parsed: parsed.clone(),
            inner_url: None,
        };
        url.initialize_from_canonical_spec();
        url
    }

    /// InitializeFromCanonicalSpec.
    fn initialize_from_canonical_spec(&mut self) {
        self.set_inner_url();
        if cfg!(debug_assertions) && self.is_valid {
            debug_assert!(!self.spec.is_empty(), "a valid URL has a spec");
            // A filesystem URL's inner URL's spec runs on into the outer URL, so it is not checked here.
            let mut scheme = Component::default();
            if !url_util::find_and_compare_scheme(
                self.spec.as_bytes(),
                FILE_SYSTEM_SCHEME,
                Some(&mut scheme),
            ) || scheme.begin == self.parsed.scheme.begin
            {
                // A path URL's trailing whitespace is kept: a "foo:hello #ref" URL without its ref ends in a space.
                let test_url = Gurl::new_retaining_trailing_path_whitespace(&self.spec);
                debug_assert_eq!(
                    test_url.is_valid, self.is_valid,
                    "{} is canonical",
                    self.spec
                );
                debug_assert_eq!(test_url.spec, self.spec, "{} is canonical", self.spec);
                for (t, p) in [
                    (test_url.parsed.scheme, self.parsed.scheme),
                    (test_url.parsed.username, self.parsed.username),
                    (test_url.parsed.password, self.parsed.password),
                    (test_url.parsed.host, self.parsed.host),
                    (test_url.parsed.port, self.parsed.port),
                    (test_url.parsed.path, self.parsed.path),
                    (test_url.parsed.query, self.parsed.query),
                    (test_url.parsed.r#ref, self.parsed.r#ref),
                ] {
                    debug_assert_eq!(
                        t, p,
                        "{}'s Parsed is the one canonicalization makes",
                        self.spec
                    );
                }
            }
        }
    }

    /// The inner URL of a valid filesystem: URL (ProcessFileSystemURLAfterReplaceComponents), and the cached
    /// scheme test.
    fn set_inner_url(&mut self) {
        self.inner_url = None;
        if self.is_valid && self.scheme_is_file_system() {
            let inner_parsed = self
                .parsed
                .inner_parsed()
                .expect("a valid filesystem URL has an inner URL")
                .clone();
            self.inner_url = Some(Box::new(Gurl::from_canonical(
                self.parsed_spec_view().to_owned(),
                &inner_parsed,
                true,
            )));
        }
    }

    pub fn is_valid(&self) -> bool {
        self.is_valid
    }

    pub fn is_empty(&self) -> bool {
        self.spec.is_empty()
    }

    /// spec: the canonical spec of a valid URL. An invalid URL's spec is "" and asking for it is a caller's bug
    /// (crbug.com/40580068), which Chromium dumps without crashing.
    pub fn spec(&self) -> &str {
        if self.is_valid || self.spec.is_empty() {
            return &self.spec;
        }
        ""
    }

    pub fn possibly_invalid_spec(&self) -> &str {
        &self.spec
    }

    pub fn parsed_for_possibly_invalid_spec(&self) -> &Parsed {
        &self.parsed
    }

    /// Resolve: `relative` resolved against this URL (HTML's parse a URL with this as the base), or the empty
    /// URL when this is invalid or resolution fails.
    pub fn resolve(&self, relative: &str) -> Gurl {
        self.resolve_units(relative.as_bytes())
    }

    /// Resolve(std::u16string_view).
    pub fn resolve_utf16(&self, relative: &[u16]) -> Gurl {
        self.resolve_units(relative)
    }

    fn resolve_units<C: ReplacementChar>(&self, relative: &[C]) -> Gurl {
        if !self.is_valid {
            return Gurl::empty();
        }
        let mut output = Vec::new();
        let mut parsed = Parsed::default();
        if !url_util::resolve_relative(
            self.spec.as_bytes(),
            &self.parsed,
            relative,
            None,
            &mut output,
            &mut parsed,
        ) {
            return Gurl::empty();
        }
        let mut result = Gurl {
            spec: spec_from_output(output),
            is_valid: true,
            parsed,
            inner_url: None,
        };
        result.set_inner_url();
        result
    }

    /// ReplaceComponents: this URL with the components `replacements` overrides, canonicalized again; the empty
    /// URL when this is invalid.
    pub fn replace_components<R: ReplacementChar>(
        &self,
        replacements: &Replacements<'_, R>,
    ) -> Gurl {
        if !self.is_valid {
            return Gurl::empty();
        }
        let mut output = Vec::new();
        let mut parsed = Parsed::default();
        let is_valid = url_util::replace_components(
            self.spec.as_bytes(),
            &self.parsed,
            replacements,
            None,
            &mut output,
            &mut parsed,
        );
        let mut result = Gurl {
            spec: spec_from_output(output),
            is_valid,
            parsed,
            inner_url: None,
        };
        result.set_inner_url();
        result
    }

    /// DeprecatedGetOriginAsURL: scheme, host and port with an empty path; the empty URL for an invalid or
    /// non-standard URL, and the inner URL's for a filesystem: URL.
    pub fn deprecated_get_origin_as_url(&self) -> Gurl {
        if !self.is_valid || !self.is_standard() {
            return Gurl::empty();
        }
        if self.scheme_is_file_system() {
            return self
                .inner_url()
                .expect("a valid filesystem URL has an inner URL")
                .deprecated_get_origin_as_url();
        }
        let mut replacements = Replacements::<u8>::default();
        replacements.clear_username();
        replacements.clear_password();
        replacements.clear_path();
        replacements.clear_query();
        replacements.clear_ref();
        self.replace_components(&replacements)
    }

    /// GetAsReferrer: this URL without its ref and credentials, or the empty URL when its scheme may not be a
    /// referrer.
    pub fn get_as_referrer(&self) -> Gurl {
        if !self.is_valid
            || !url_util::is_referrer_scheme(
                self.parsed.scheme.maybe_as_view_on(self.spec.as_bytes()),
            )
        {
            return Gurl::empty();
        }
        if !self.has_ref() && !self.has_username() && !self.has_password() {
            return self.clone();
        }
        let mut replacements = Replacements::<u8>::default();
        replacements.clear_ref();
        replacements.clear_username();
        replacements.clear_password();
        self.replace_components(&replacements)
    }

    /// GetWithEmptyPath: everything before the path, then "/".
    pub fn get_with_empty_path(&self) -> Gurl {
        if !self.is_valid || !self.is_standard() {
            return Gurl::empty();
        }
        let mut other = self.clone();
        if self.parsed.path.len == 0 {
            return other;
        }
        other.parsed.query.reset();
        other.parsed.r#ref.reset();
        let path_begin = other.parsed.path.begin as usize;
        other.spec.truncate(path_begin);
        other.spec.push('/');
        other.parsed.path.len = 1;
        other
    }

    /// GetWithoutFilename: this URL resolved against ".".
    pub fn get_without_filename(&self) -> Gurl {
        self.resolve(".")
    }

    /// GetWithoutRef.
    pub fn get_without_ref(&self) -> Gurl {
        if !self.has_ref() {
            return self.clone();
        }
        let mut replacements = Replacements::<u8>::default();
        replacements.clear_ref();
        self.replace_components(&replacements)
    }

    /// IsStandard: whether the scheme is a registered standard (special) scheme.
    pub fn is_standard(&self) -> bool {
        url_util::is_standard_opt(self.parsed.scheme.maybe_as_view_on(self.spec.as_bytes()))
    }

    pub fn is_about_blank(&self) -> bool {
        self.is_about_url(ABOUT_BLANK_PATH)
    }

    pub fn is_about_srcdoc(&self) -> bool {
        self.is_about_url(ABOUT_SRCDOC_PATH)
    }

    /// SchemeIs. Precondition: `lower_ascii_scheme` is lower-case ASCII.
    pub fn scheme_is(&self, lower_ascii_scheme: &str) -> bool {
        debug_assert!(
            lower_ascii_scheme.is_ascii(),
            "SchemeIs({lower_ascii_scheme}) is ASCII"
        );
        debug_assert_eq!(
            lower_ascii_scheme.to_ascii_lowercase(),
            lower_ascii_scheme,
            "SchemeIs takes a lower-case scheme"
        );
        self.scheme() == lower_ascii_scheme
    }

    pub fn scheme_is_http_or_https(&self) -> bool {
        self.scheme_is(HTTPS_SCHEME) || self.scheme_is(HTTP_SCHEME)
    }

    pub fn scheme_is_ws_or_wss(&self) -> bool {
        self.scheme_is(WS_SCHEME) || self.scheme_is(WSS_SCHEME)
    }

    pub fn scheme_is_file(&self) -> bool {
        self.scheme_is(FILE_SCHEME)
    }

    pub fn scheme_is_file_system(&self) -> bool {
        self.scheme_is(FILE_SYSTEM_SCHEME)
    }

    /// SchemeIsCryptographic: https or wss.
    pub fn scheme_is_cryptographic(&self) -> bool {
        self.has_scheme() && Gurl::scheme_is_cryptographic_scheme(self.scheme())
    }

    /// SchemeIsCryptographic(lower_ascii_scheme).
    pub fn scheme_is_cryptographic_scheme(lower_ascii_scheme: &str) -> bool {
        debug_assert!(
            lower_ascii_scheme.is_ascii(),
            "SchemeIsCryptographic({lower_ascii_scheme}) is ASCII"
        );
        debug_assert_eq!(
            lower_ascii_scheme.to_ascii_lowercase(),
            lower_ascii_scheme,
            "SchemeIsCryptographic takes a lower-case scheme"
        );
        lower_ascii_scheme == HTTPS_SCHEME || lower_ascii_scheme == WSS_SCHEME
    }

    pub fn scheme_is_blob(&self) -> bool {
        self.scheme_is(BLOB_SCHEME)
    }

    /// SchemeIsLocal: Fetch §2.1 URL's local schemes (about, blob, data), plus filesystem, which Chromium still
    /// supports.
    pub fn scheme_is_local(&self) -> bool {
        self.scheme_is(ABOUT_SCHEME)
            || self.scheme_is(BLOB_SCHEME)
            || self.scheme_is(DATA_SCHEME)
            || self.scheme_is(FILE_SYSTEM_SCHEME)
    }

    /// GetContent: everything after the scheme's `:`, without the ref unless this is a javascript: URL.
    pub fn get_content(&self) -> &str {
        if !self.is_valid {
            return "";
        }
        let mut content_component = self.parsed.get_content();
        if !self.scheme_is(JAVASCRIPT_SCHEME) && self.parsed.r#ref.is_valid() {
            content_component.len -= self.parsed.r#ref.len + 1;
        }
        self.component_string_view(content_component)
    }

    /// HostIsIPAddress.
    pub fn host_is_ip_address(&self) -> bool {
        self.is_valid && url_util::host_is_ip_address(self.host().as_bytes())
    }

    pub fn has_scheme(&self) -> bool {
        self.parsed.scheme.is_valid()
    }

    pub fn scheme(&self) -> &str {
        self.component_string_view(self.parsed.scheme)
    }

    pub fn has_username(&self) -> bool {
        self.parsed.username.is_valid()
    }

    pub fn username(&self) -> &str {
        self.component_string_view(self.parsed.username)
    }

    pub fn has_password(&self) -> bool {
        self.parsed.password.is_valid()
    }

    pub fn password(&self) -> &str {
        self.component_string_view(self.parsed.password)
    }

    /// has_host: a non-empty host (a non-special URL's empty host does not count).
    pub fn has_host(&self) -> bool {
        self.parsed.host.is_nonempty()
    }

    pub fn host(&self) -> &str {
        self.component_string_view(self.parsed.host)
    }

    pub fn has_port(&self) -> bool {
        self.parsed.port.is_valid()
    }

    pub fn port(&self) -> &str {
        self.component_string_view(self.parsed.port)
    }

    pub fn has_path(&self) -> bool {
        self.parsed.path.is_valid()
    }

    pub fn path(&self) -> &str {
        self.component_string_view(self.parsed.path)
    }

    pub fn has_query(&self) -> bool {
        self.parsed.query.is_valid()
    }

    pub fn query(&self) -> &str {
        self.component_string_view(self.parsed.query)
    }

    pub fn has_ref(&self) -> bool {
        self.parsed.r#ref.is_valid()
    }

    pub fn r#ref(&self) -> &str {
        self.component_string_view(self.parsed.r#ref)
    }

    /// IntPort: the port, or PORT_UNSPECIFIED when there is none (the scheme's default is not filled in).
    pub fn int_port(&self) -> i32 {
        if self.parsed.port.is_nonempty() {
            return parse_port(self.spec.as_bytes(), self.parsed.port);
        }
        PORT_UNSPECIFIED
    }

    /// EffectiveIntPort: the port, or a standard scheme's default.
    pub fn effective_int_port(&self) -> i32 {
        let int_port = self.int_port();
        if int_port == PORT_UNSPECIFIED && self.is_standard() {
            return default_port_for_scheme(self.scheme().as_bytes());
        }
        int_port
    }

    /// ExtractFileName: the path's last segment up to its `;`.
    pub fn extract_file_name(&self) -> &str {
        let mut file_component = Component::default();
        extract_file_name(self.spec.as_bytes(), self.parsed.path, &mut file_component);
        self.component_string_view(file_component)
    }

    /// PathForRequestPiece: the path and query, without the ref, as an HTTP request line names them. An inner
    /// URL's spec runs on into the outer URL, so the length is computed from the components. Precondition: the
    /// path is not empty.
    pub fn path_for_request(&self) -> &str {
        debug_assert!(
            self.parsed.path.is_nonempty(),
            "a request URL's canonical path is not empty"
        );
        let begin = self.parsed.path.begin as usize;
        if self.parsed.r#ref.is_valid() {
            return &self.spec[begin..(self.parsed.r#ref.begin - 1) as usize];
        }
        let mut path_len = self.parsed.path.len;
        if self.parsed.query.is_valid() {
            path_len = self.parsed.query.end() - self.parsed.path.begin;
        }
        &self.spec[begin..begin + path_len as usize]
    }

    /// HostNoBracketsPiece: the host, an IPv6 literal without its brackets.
    pub fn host_no_brackets(&self) -> &str {
        let mut h = self.parsed.host;
        let spec = self.spec.as_bytes();
        if h.len >= 2 && spec[h.begin as usize] == b'[' && spec[(h.end() - 1) as usize] == b']' {
            h.begin += 1;
            h.len -= 2;
        }
        self.component_string_view(h)
    }

    /// DomainIs: whether the host is `canonical_domain` or a subdomain of it; a filesystem: URL asks its inner
    /// URL.
    pub fn domain_is(&self, canonical_domain: &str) -> bool {
        if !self.is_valid {
            return false;
        }
        if let Some(inner_url) = self.inner_url.as_deref()
            && self.scheme_is_file_system()
        {
            return inner_url.domain_is(canonical_domain);
        }
        url_util::domain_is(self.host().as_bytes(), canonical_domain.as_bytes())
    }

    /// EqualsIgnoringRef.
    pub fn equals_ignoring_ref(&self, other: &Gurl) -> bool {
        let ref_position = self
            .parsed
            .count_characters_before(ComponentType::Ref, true) as usize;
        let ref_position_other = other
            .parsed
            .count_characters_before(ComponentType::Ref, true)
            as usize;
        self.spec[..ref_position.min(self.spec.len())]
            == other.spec[..ref_position_other.min(other.spec.len())]
    }

    pub fn inner_url(&self) -> Option<&Gurl> {
        self.inner_url.as_deref()
    }

    /// IsAboutUrl: an about: URL with no authority whose path is `allowed_path`, with or without one trailing `/`.
    fn is_about_url(&self, allowed_path: &str) -> bool {
        let has_wrong_components =
            self.has_host() || self.has_username() || self.has_password() || self.has_port();
        self.scheme_is(ABOUT_SCHEME)
            && !has_wrong_components
            && Gurl::is_about_path(self.path(), allowed_path)
    }

    /// IsAboutPath.
    pub fn is_about_path(actual_path: &str, allowed_path: &str) -> bool {
        actual_path == allowed_path
            || (actual_path.len() == allowed_path.len() + 1
                && actual_path.ends_with('/')
                && actual_path.starts_with(allowed_path))
    }

    /// ParsedSpecView: the spec up to the end of its last component.
    fn parsed_spec_view(&self) -> &str {
        &self.spec[..self.parsed.length() as usize]
    }

    /// ComponentStringView: the component's text, "" when it is empty or not there.
    fn component_string_view(&self, comp: Component) -> &str {
        if comp.is_empty() {
            return "";
        }
        &self.spec[comp.begin as usize..comp.end() as usize]
    }
}

impl fmt::Debug for Gurl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.spec)
    }
}

impl fmt::Display for Gurl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.spec)
    }
}

/// operator==: GURLs compare by their possibly invalid spec.
impl PartialEq for Gurl {
    fn eq(&self, other: &Self) -> bool {
        self.spec == other.spec
    }
}

impl Eq for Gurl {}

impl PartialOrd for Gurl {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Gurl {
    fn cmp(&self, other: &Self) -> Ordering {
        self.spec.cmp(&other.spec)
    }
}

impl Hash for Gurl {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.spec.hash(state);
    }
}
