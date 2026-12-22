//! Chromium url/url_canon.h at 159.0.8154.112: the types the canonicalizers share. Chromium's CanonOutput is a
//! growable buffer of code units, which here is a Vec; each canonicalizer is in the file that defines it.

use super::third_party::mozilla::url_parse::{Component, Parsed};
use super::url_canon_internal::{CanonChar, convert_utf16_to_utf8};

/// CanonMode: which of the URL Standard's parsers a component is canonicalized for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CanonMode {
    SpecialUrl,
    NonSpecialUrl,
    FileUrl,
}

/// CharsetConverter: an embedder's conversion of a query from UTF-16 to a document's encoding (URL Standard
/// §4.4 URL parsing, query state, the encoding). It never fails: a character the encoding lacks is written as
/// an escaped decimal HTML entity ("%26%2320320%3B").
pub trait CharsetConverter {
    fn convert_from_utf16(&mut self, input: &[u16], output: &mut Vec<u8>);
}

/// The converter reborrowed for one call, so a caller that passes it twice keeps it for the second.
pub fn reborrow_converter<'a>(
    converter: &'a mut Option<&mut dyn CharsetConverter>,
) -> Option<&'a mut dyn CharsetConverter> {
    match converter {
        Some(converter) => Some(&mut **converter),
        None => None,
    }
}

/// SchemeType: what the authority of a URL with the scheme may hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SchemeType {
    /// "username:password@host:port", the host not empty and a default port omitted (http, https, ftp).
    SchemeWithHostPortAndUserInformation,
    /// "host:port", for the inner URL of a filesystem: URL of a network origin.
    SchemeWithHostAndPort,
    /// "host" alone, for hosts that are not network addresses.
    SchemeWithHost,
    /// No authority.
    SchemeWithoutAuthority,
}

/// UrlComponentSource: the spec each component of a Replacements is read from. None is a component left as it
/// is, while Some with a component that is not there removes it.
pub struct UrlComponentSource<'a, C> {
    pub scheme: Option<&'a [C]>,
    pub username: Option<&'a [C]>,
    pub password: Option<&'a [C]>,
    pub host: Option<&'a [C]>,
    pub port: Option<&'a [C]>,
    pub path: Option<&'a [C]>,
    pub query: Option<&'a [C]>,
    pub r#ref: Option<&'a [C]>,
}

impl<C> Clone for UrlComponentSource<'_, C> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<C> Copy for UrlComponentSource<'_, C> {}

impl<C> Default for UrlComponentSource<'_, C> {
    fn default() -> Self {
        UrlComponentSource {
            scheme: None,
            username: None,
            password: None,
            host: None,
            port: None,
            path: None,
            query: None,
            r#ref: None,
        }
    }
}

impl<'a, C> UrlComponentSource<'a, C> {
    /// UrlComponentSource(default_value): every component read from `default_value`.
    pub fn new(default_value: &'a [C]) -> Self {
        UrlComponentSource {
            scheme: Some(default_value),
            username: Some(default_value),
            password: Some(default_value),
            host: Some(default_value),
            port: Some(default_value),
            path: Some(default_value),
            query: Some(default_value),
            r#ref: Some(default_value),
        }
    }
}

/// The source a cleared component reads from: there, but empty.
fn placeholder<'a, C>() -> Option<&'a [C]> {
    Some(&[])
}

macro_rules! replacement_accessors {
    ($field:ident, $set:ident, $set_str:ident, $clear:ident, $maybe:ident, $overridden:ident) => {
        pub fn $set(&mut self, s: &'a [C], comp: Component) {
            self.sources.$field = Some(s);
            self.components.$field = comp;
        }
        pub fn $set_str(&mut self, s: &'a [C]) {
            self.$set(s, Component::whole(s));
        }
        pub fn $clear(&mut self) {
            self.sources.$field = placeholder();
            self.components.$field = Component::default();
        }
        pub fn $maybe(&self) -> Option<&'a [C]> {
            self.components
                .$field
                .maybe_as_view_on(self.sources.$field.unwrap_or(&[]))
        }
        pub fn $overridden(&self) -> bool {
            self.sources.$field.is_some()
        }
    };
}

/// Replacements: the components a ReplaceComponents call overrides, each with the spec it is read from.
pub struct Replacements<'a, C> {
    sources: UrlComponentSource<'a, C>,
    components: Parsed,
}

impl<C> Clone for Replacements<'_, C> {
    fn clone(&self) -> Self {
        Replacements {
            sources: self.sources,
            components: self.components.clone(),
        }
    }
}

impl<C> Default for Replacements<'_, C> {
    fn default() -> Self {
        Replacements {
            sources: UrlComponentSource::default(),
            components: Parsed::default(),
        }
    }
}

impl<'a, C: CanonChar> Replacements<'a, C> {
    /// Replacements(spec, parsed): every component of `spec` as `parsed` places it, which is how a
    /// canonicalizer reads its input.
    pub fn from_spec(spec: &'a [C], parsed: &Parsed) -> Self {
        Replacements {
            sources: UrlComponentSource::new(spec),
            components: parsed.clone(),
        }
    }

    replacement_accessors!(
        scheme,
        set_scheme,
        set_scheme_str,
        clear_scheme,
        maybe_scheme,
        is_scheme_overridden
    );
    replacement_accessors!(
        username,
        set_username,
        set_username_str,
        clear_username,
        maybe_username,
        is_username_overridden
    );
    replacement_accessors!(
        password,
        set_password,
        set_password_str,
        clear_password,
        maybe_password,
        is_password_overridden
    );
    replacement_accessors!(
        host,
        set_host,
        set_host_str,
        clear_host,
        maybe_host,
        is_host_overridden
    );
    replacement_accessors!(
        port,
        set_port,
        set_port_str,
        clear_port,
        maybe_port,
        is_port_overridden
    );
    replacement_accessors!(
        path,
        set_path,
        set_path_str,
        clear_path,
        maybe_path,
        is_path_overridden
    );
    replacement_accessors!(
        query,
        set_query,
        set_query_str,
        clear_query,
        maybe_query,
        is_query_overridden
    );
    replacement_accessors!(
        r#ref,
        set_ref,
        set_ref_str,
        clear_ref,
        maybe_ref,
        is_ref_overridden
    );

    /// SetSchemeUnchanged: the scheme is left as it is.
    pub fn set_scheme_unchanged(&mut self) {
        self.sources.scheme = None;
        self.components.scheme = Component::default();
    }

    /// SpecUntilHostOrEmpty: the host's source up to the host's end, the spec the host canonicalizer is handed.
    pub fn spec_until_host_or_empty(&self) -> &'a [C] {
        let host = self.sources.host.unwrap_or(&[]);
        let end = if self.components.host.is_valid() {
            self.components.host.end() as usize
        } else {
            0
        };
        &host[..end]
    }

    pub fn sources(&self) -> &UrlComponentSource<'a, C> {
        &self.sources
    }

    pub fn components(&self) -> &Parsed {
        &self.components
    }
}

/// SetupOverrideComponents: `overridden` with every component `repl` overrides taken from `repl`.
pub fn setup_override_components<'a>(
    repl: &Replacements<'a, u8>,
    overridden: &mut Replacements<'a, u8>,
) {
    let repl_source = repl.sources;
    let repl_parsed = &repl.components;
    let source = &mut overridden.sources;
    let parsed = &mut overridden.components;
    for (override_source, override_component, dest, dest_component) in [
        (
            repl_source.scheme,
            repl_parsed.scheme,
            &mut source.scheme,
            &mut parsed.scheme,
        ),
        (
            repl_source.username,
            repl_parsed.username,
            &mut source.username,
            &mut parsed.username,
        ),
        (
            repl_source.password,
            repl_parsed.password,
            &mut source.password,
            &mut parsed.password,
        ),
        (
            repl_source.host,
            repl_parsed.host,
            &mut source.host,
            &mut parsed.host,
        ),
        (
            repl_source.port,
            repl_parsed.port,
            &mut source.port,
            &mut parsed.port,
        ),
        (
            repl_source.path,
            repl_parsed.path,
            &mut source.path,
            &mut parsed.path,
        ),
        (
            repl_source.query,
            repl_parsed.query,
            &mut source.query,
            &mut parsed.query,
        ),
        (
            repl_source.r#ref,
            repl_parsed.r#ref,
            &mut source.r#ref,
            &mut parsed.r#ref,
        ),
    ] {
        // DoOverrideComponent.
        if override_source.is_some() {
            *dest = override_source;
            *dest_component = override_component;
        }
    }
}

/// PrepareUtf16OverrideComponent: an overridden component converted to UTF-8 at the end of `utf8_buffer`, with
/// its range there in `dest_component`; a removed component stays removed.
fn prepare_utf16_override_component(
    should_override: bool,
    override_source: Option<&[u16]>,
    utf8_buffer: &mut Vec<u8>,
    dest_component: &mut Component,
) -> bool {
    if !should_override {
        return true;
    }
    let Some(override_source) = override_source else {
        *dest_component = Component::default();
        return true;
    };
    let begin = utf8_buffer.len();
    let success = convert_utf16_to_utf8(override_source, utf8_buffer);
    *dest_component = Component::create(begin, utf8_buffer.len() - begin);
    success
}

/// SetupUtf16OverrideComponents: every component `repl` overrides converted to UTF-8 into `utf8_buffer`, and
/// `overridden` (Replacements over `base`) reading those from it. False when a component held an unpaired
/// surrogate, which is written as U+FFFD.
pub fn setup_utf16_override_components<'a>(
    base: &'a [u8],
    base_parsed: &Parsed,
    repl: &Replacements<'_, u16>,
    utf8_buffer: &'a mut Vec<u8>,
) -> (bool, Replacements<'a, u8>) {
    let mut parsed = base_parsed.clone();
    let mut success = true;
    success &= prepare_utf16_override_component(
        repl.is_scheme_overridden(),
        repl.maybe_scheme(),
        utf8_buffer,
        &mut parsed.scheme,
    );
    success &= prepare_utf16_override_component(
        repl.is_username_overridden(),
        repl.maybe_username(),
        utf8_buffer,
        &mut parsed.username,
    );
    success &= prepare_utf16_override_component(
        repl.is_password_overridden(),
        repl.maybe_password(),
        utf8_buffer,
        &mut parsed.password,
    );
    success &= prepare_utf16_override_component(
        repl.is_host_overridden(),
        repl.maybe_host(),
        utf8_buffer,
        &mut parsed.host,
    );
    success &= prepare_utf16_override_component(
        repl.is_port_overridden(),
        repl.maybe_port(),
        utf8_buffer,
        &mut parsed.port,
    );
    success &= prepare_utf16_override_component(
        repl.is_path_overridden(),
        repl.maybe_path(),
        utf8_buffer,
        &mut parsed.path,
    );
    success &= prepare_utf16_override_component(
        repl.is_query_overridden(),
        repl.maybe_query(),
        utf8_buffer,
        &mut parsed.query,
    );
    success &= prepare_utf16_override_component(
        repl.is_ref_overridden(),
        repl.maybe_ref(),
        utf8_buffer,
        &mut parsed.r#ref,
    );
    // The buffer is final, so the overridden components can now point into it.
    let utf8: &'a [u8] = utf8_buffer;
    let mut overridden = Replacements::from_spec(base, &parsed);
    let source = &mut overridden.sources;
    for (is_overridden, dest) in [
        (repl.is_scheme_overridden(), &mut source.scheme),
        (repl.is_username_overridden(), &mut source.username),
        (repl.is_password_overridden(), &mut source.password),
        (repl.is_host_overridden(), &mut source.host),
        (repl.is_port_overridden(), &mut source.port),
        (repl.is_path_overridden(), &mut source.path),
        (repl.is_query_overridden(), &mut source.query),
        (repl.is_ref_overridden(), &mut source.r#ref),
    ] {
        if is_overridden {
            *dest = Some(utf8);
        }
    }
    (success, overridden)
}

/// The code units a Replacements may be spelled in, each with its way of overriding a canonical 8-bit spec's
/// components: in place for UTF-8, through a UTF-8 conversion buffer for UTF-16.
pub trait ReplacementChar: CanonChar {
    fn override_components<'a>(
        base: &'a [u8],
        base_parsed: &Parsed,
        replacements: &Replacements<'a, Self>,
        utf8_buffer: &'a mut Vec<u8>,
    ) -> Replacements<'a, u8>;
}

impl ReplacementChar for u8 {
    fn override_components<'a>(
        base: &'a [u8],
        base_parsed: &Parsed,
        replacements: &Replacements<'a, u8>,
        _utf8_buffer: &'a mut Vec<u8>,
    ) -> Replacements<'a, u8> {
        let mut overridden = Replacements::from_spec(base, base_parsed);
        setup_override_components(replacements, &mut overridden);
        overridden
    }
}

impl ReplacementChar for u16 {
    fn override_components<'a>(
        base: &'a [u8],
        base_parsed: &Parsed,
        replacements: &Replacements<'a, u16>,
        utf8_buffer: &'a mut Vec<u8>,
    ) -> Replacements<'a, u8> {
        // The Replace*Url callers ignore an unpaired surrogate here: it is written as U+FFFD, which is valid.
        setup_utf16_override_components(base, base_parsed, replacements, utf8_buffer).1
    }
}
