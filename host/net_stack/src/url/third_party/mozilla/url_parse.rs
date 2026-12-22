//! Chromium url/third_party/mozilla/url_parse.h and url_parse.cc at 159.0.8154.112: splitting a URL into its
//! components (URL Standard §4.4 URL parsing's state machine, as Chromium divides it between a parse and a
//! canonicalization), over 8-bit and 16-bit code units alike. Nothing here canonicalizes or validates.

use std::fmt;

use crate::url::url_canon_internal::CanonChar;
use crate::url::url_constants::{FILE_SCHEME, FILE_SYSTEM_SCHEME};
use crate::url::url_parse_file::parse_file_url;
use crate::url::url_parse_internal::{
    count_consecutive_slashes, count_consecutive_slashes_or_backslashes, is_slash_or_backslash,
    should_trim_from_url, trim_url,
};
use crate::url::url_util::is_standard;
use crate::url::url_util_internal::compare_scheme_component;

/// ParserMode: whether the URL being parsed is special (URL Standard §4.1 URL representation, is special).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParserMode {
    SpecialUrl,
    NonSpecialUrl,
}

/// Component: a substring of the spec by offset and length, in code units. A length of -1 is a component that is
/// not there, which differs from an empty one.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Component {
    pub begin: i32,
    pub len: i32,
}

impl Default for Component {
    /// Component(): not there.
    fn default() -> Self {
        Component { begin: 0, len: -1 }
    }
}

impl fmt::Debug for Component {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{{{}, {}}}", self.begin, self.len)
    }
}

impl Component {
    pub const fn new(begin: i32, len: i32) -> Self {
        Component { begin, len }
    }

    /// Component(view): the whole of `view`.
    pub fn whole<C>(view: &[C]) -> Self {
        Component::create(0, view.len())
    }

    /// Component::Create: a size_t offset and length, which must fit in an int.
    pub fn create(begin: usize, len: usize) -> Self {
        Component {
            begin: i32::try_from(begin).expect("a URL component's offset fits in an int"),
            len: i32::try_from(len).expect("a URL component's length fits in an int"),
        }
    }

    /// OffsetBy: the component moved later by `offset`.
    pub fn offset_by(&mut self, offset: usize) {
        self.begin = i32::try_from(self.begin as usize + offset)
            .expect("a URL component's offset fits in an int");
    }

    pub const fn end(&self) -> i32 {
        self.begin + self.len
    }

    /// CheckedEnd: end() as a size_t, for a component that is there.
    pub fn checked_end(&self) -> usize {
        usize::try_from(self.end()).expect("CheckedEnd of a component that is not there")
    }

    /// is_valid: whether the component is there, empty or not.
    pub const fn is_valid(&self) -> bool {
        self.len >= 0
    }

    /// is_empty: empty or not there.
    pub const fn is_empty(&self) -> bool {
        self.len <= 0
    }

    pub const fn is_nonempty(&self) -> bool {
        self.len > 0
    }

    pub fn reset(&mut self) {
        *self = Component::default();
    }

    /// AsViewOn: the component's units in `source`. Precondition: the component is there.
    pub fn as_view_on<'a, C>(&self, source: &'a [C]) -> &'a [C] {
        debug_assert!(self.is_valid(), "AsViewOn of a component that is not there");
        &source[self.begin as usize..self.end() as usize]
    }

    /// MaybeAsViewOn: the component's units in `source`, or None when it is not there.
    pub fn maybe_as_view_on<'a, C>(&self, source: &'a [C]) -> Option<&'a [C]> {
        if !self.is_valid() {
            return None;
        }
        Some(&source[self.begin as usize..self.end() as usize])
    }
}

/// MakeRange(int, int): the component from `begin` up to `end`.
pub const fn make_range(begin: i32, end: i32) -> Component {
    Component::new(begin, end - begin)
}

/// MakeRange(size_t, size_t). Precondition: begin <= end, both fitting in an int.
pub fn make_range_usize(begin: usize, end: usize) -> Component {
    assert!(begin <= end, "MakeRange from {begin} to the earlier {end}");
    Component::create(begin, end - begin)
}

/// Parsed::ComponentType, ordered as the components appear in a URL.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ComponentType {
    Scheme,
    Username,
    Password,
    Host,
    Port,
    Path,
    Query,
    Ref,
}

/// Parsed: where each component of a URL is in its spec, which it does not hold. A filesystem: URL keeps its
/// inner URL's components in `inner_parsed`.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Parsed {
    pub scheme: Component,
    pub username: Component,
    pub password: Component,
    pub host: Component,
    pub port: Component,
    pub path: Component,
    pub query: Component,
    pub r#ref: Component,
    /// Whether whitespace removal saw a `<` in a URL that held removable whitespace (a sign of dangling markup).
    pub potentially_dangling_markup: bool,
    /// Whether the URL has an opaque path (URL Standard §4.1 URL representation, has an opaque path).
    pub has_opaque_path: bool,
    inner_parsed: Option<Box<Parsed>>,
}

impl fmt::Debug for Parsed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{{ scheme: {:?}, username: {:?}, password: {:?}, host: {:?}, port: {:?}, path: {:?}, query: {:?}, \
             ref: {:?}, has_opaque_path: {} }}",
            self.scheme,
            self.username,
            self.password,
            self.host,
            self.port,
            self.path,
            self.query,
            self.r#ref,
            self.has_opaque_path
        )
    }
}

impl Parsed {
    /// Length: the end of the last component that is there. For some invalid URLs ("http://") this is short of
    /// the spec's length.
    pub fn length(&self) -> i32 {
        if self.r#ref.is_valid() {
            return self.r#ref.end();
        }
        self.count_characters_before(ComponentType::Ref, false)
    }

    /// CountCharactersBefore: the offset of the component `ty`, or where it would be if it were there, with
    /// `include_delimiter` moving it back over its delimiter (the port's `:`, the query's `?`, the ref's `#`).
    pub fn count_characters_before(&self, ty: ComponentType, include_delimiter: bool) -> i32 {
        if ty == ComponentType::Scheme {
            return self.scheme.begin;
        }
        // Some characters follow the scheme, "://" or fewer; search forwards for the next component there is.
        let mut cur = 0;
        if self.scheme.is_valid() {
            cur = self.scheme.end() + 1;
        }
        if self.username.is_valid() {
            if ty <= ComponentType::Username {
                return self.username.begin;
            }
            cur = self.username.end() + 1;
        }
        if self.password.is_valid() {
            if ty <= ComponentType::Password {
                return self.password.begin;
            }
            cur = self.password.end() + 1;
        }
        if self.host.is_valid() {
            if ty <= ComponentType::Host {
                return self.host.begin;
            }
            cur = self.host.end();
        }
        if self.port.is_valid() {
            if ty < ComponentType::Port || (ty == ComponentType::Port && include_delimiter) {
                return self.port.begin - 1;
            }
            if ty == ComponentType::Port {
                return self.port.begin;
            }
            cur = self.port.end();
        }
        if self.path.is_valid() {
            if ty <= ComponentType::Path {
                return self.path.begin;
            }
            cur = self.path.end();
        }
        if self.query.is_valid() {
            if ty < ComponentType::Query || (ty == ComponentType::Query && include_delimiter) {
                return self.query.begin - 1;
            }
            if ty == ComponentType::Query {
                return self.query.begin;
            }
            cur = self.query.end();
        }
        if self.r#ref.is_valid() {
            if ty == ComponentType::Ref && !include_delimiter {
                return self.r#ref.begin;
            }
            // The component asked for comes before the ref and is not there, so it would begin at the `#`.
            return self.r#ref.begin - 1;
        }
        cur
    }

    /// GetContent: everything after the scheme's `:`, or a component that is not there when that is empty.
    pub fn get_content(&self) -> Component {
        let begin = self.count_characters_before(ComponentType::Username, false);
        let len = self.length() - begin;
        if len != 0 {
            Component::new(begin, len)
        } else {
            Component::default()
        }
    }

    pub fn inner_parsed(&self) -> Option<&Parsed> {
        self.inner_parsed.as_deref()
    }

    pub fn inner_parsed_mut(&mut self) -> Option<&mut Parsed> {
        self.inner_parsed.as_deref_mut()
    }

    pub fn set_inner_parsed(&mut self, inner_parsed: &Parsed) {
        self.inner_parsed = Some(Box::new(inner_parsed.clone()));
    }

    pub fn clear_inner_parsed(&mut self) {
        self.inner_parsed = None;
    }
}

/// SpecialPort: ParsePort's answers that are not a port number.
pub const PORT_UNSPECIFIED: i32 = -1;
pub const PORT_INVALID: i32 = -2;

fn is(ch: impl Into<u32>, ascii: u8) -> bool {
    ch.into() == u32::from(ascii)
}

/// IsPortDigit.
fn is_port_digit(ch: u32) -> bool {
    (u32::from(b'0')..=u32::from(b'9')).contains(&ch)
}

/// FindNextAuthorityTerminator: the offset of the first authority terminator at or after `start_offset`, or the
/// spec's length.
fn find_next_authority_terminator<C: CanonChar>(
    spec: &[C],
    start_offset: usize,
    parser_mode: ParserMode,
) -> usize {
    (start_offset..spec.len())
        .find(|&i| is_authority_terminator(spec[i].into(), parser_mode))
        .unwrap_or(spec.len())
}

/// ParseUserInfo: `user` split at its first `:` into the username and the password.
fn parse_user_info<C: CanonChar>(
    spec: &[C],
    user: Component,
    username: &mut Component,
    password: &mut Component,
) {
    let mut colon_offset = 0;
    while colon_offset < user.len && !is(spec[(user.begin + colon_offset) as usize], b':') {
        colon_offset += 1;
    }
    if colon_offset < user.len {
        *username = Component::new(user.begin, colon_offset);
        *password = make_range(user.begin + colon_offset + 1, user.begin + user.len);
    } else {
        *username = user;
        *password = Component::default();
    }
}

/// ParseServerInfo: `serverinfo` split into the host name and the port at its last `:` that follows any `]`. A
/// leading `[` makes the whole an IPv6 literal unless a `]` ends it sooner.
fn parse_server_info<C: CanonChar>(
    spec: &[C],
    serverinfo: Component,
    hostname: &mut Component,
    port_num: &mut Component,
) {
    if serverinfo.len == 0 {
        hostname.reset();
        port_num.reset();
        return;
    }
    let mut ipv6_terminator = if is(spec[serverinfo.begin as usize], b'[') {
        serverinfo.end()
    } else {
        -1
    };
    let mut colon = -1;
    for i in serverinfo.begin..serverinfo.end() {
        let ch: u32 = spec[i as usize].into();
        if ch == u32::from(b']') {
            ipv6_terminator = i;
        } else if ch == u32::from(b':') {
            colon = i;
        }
    }
    if colon > ipv6_terminator {
        *hostname = make_range(serverinfo.begin, colon);
        if hostname.len == 0 {
            hostname.reset();
        }
        *port_num = make_range(colon + 1, serverinfo.end());
    } else {
        *hostname = serverinfo;
        port_num.reset();
    }
}

/// DoParseAuthority: `auth` split into user info and server info at its last `@`. A non-special URL's empty
/// authority is an empty host, which differs from a host that is not there ("git:///" against "git:/").
fn do_parse_authority<C: CanonChar>(
    spec: &[C],
    auth: Component,
    parser_mode: ParserMode,
    username: &mut Component,
    password: &mut Component,
    hostname: &mut Component,
    port_num: &mut Component,
) {
    debug_assert!(
        auth.is_valid(),
        "DoParseAuthority of an authority that is not there"
    );
    if auth.len == 0 {
        username.reset();
        password.reset();
        match parser_mode {
            ParserMode::SpecialUrl => hostname.reset(),
            ParserMode::NonSpecialUrl => *hostname = Component::new(auth.begin, 0),
        }
        port_num.reset();
        return;
    }
    let mut i = auth.begin + auth.len - 1;
    while i > auth.begin && !is(spec[i as usize], b'@') {
        i -= 1;
    }
    if is(spec[i as usize], b'@') {
        parse_user_info(
            spec,
            Component::new(auth.begin, i - auth.begin),
            username,
            password,
        );
        parse_server_info(
            spec,
            make_range(i + 1, auth.begin + auth.len),
            hostname,
            port_num,
        );
    } else {
        username.reset();
        password.reset();
        parse_server_info(spec, auth, hostname, port_num);
    }
}

/// FindQueryAndRefParts: the offsets of the first `?` and the first `#` in `path`, the `?` only before the `#`.
fn find_query_and_ref_parts<C: CanonChar>(
    spec: &[C],
    path: Component,
) -> (Option<usize>, Option<usize>) {
    let path_begin = path.begin as usize;
    let path_end = path.checked_end();
    let ref_separator = (path_begin..path_end).find(|&i| is(spec[i], b'#'));
    let len_before_fragment = ref_separator.unwrap_or(path_end);
    let query_separator = (path_begin..len_before_fragment).find(|&i| is(spec[i], b'?'));
    (query_separator, ref_separator)
}

/// ParsePath: `path` split into the file path, the query after the first `?` and the ref after the first `#`.
/// An empty file path is not there.
fn parse_path<C: CanonChar>(
    spec: &[C],
    path: Component,
    filepath: &mut Component,
    query: &mut Component,
    r#ref: &mut Component,
) {
    debug_assert!(path.is_valid(), "ParsePath of a path that is not there");
    let (query_separator, ref_separator) = find_query_and_ref_parts(spec, path);
    let path_end = path.checked_end();
    let mut file_end;
    let query_end;
    match ref_separator {
        Some(ref_separator) => {
            file_end = ref_separator;
            query_end = ref_separator;
            *r#ref = make_range_usize(ref_separator + 1, path_end);
        }
        None => {
            file_end = path_end;
            query_end = path_end;
            r#ref.reset();
        }
    }
    match query_separator {
        Some(query_separator) => {
            file_end = query_separator;
            *query = make_range_usize(query_separator + 1, query_end);
        }
        None => query.reset(),
    }
    let path_begin = path.begin as usize;
    if file_end != path_begin {
        *filepath = make_range_usize(path_begin, file_end);
    } else {
        filepath.reset();
    }
}

/// DoExtractScheme: the scheme up to the first `:`, after leading spaces and controls; false when the URL is
/// blank or has no `:`.
fn do_extract_scheme<C: CanonChar>(url: &[C], scheme: &mut Component) -> bool {
    let mut begin = 0;
    while begin < url.len() && should_trim_from_url(url[begin].into()) {
        begin += 1;
    }
    if begin == url.len() {
        return false;
    }
    for (i, &ch) in url.iter().enumerate().skip(begin) {
        if is(ch, b':') {
            *scheme = make_range_usize(begin, i);
            return true;
        }
    }
    false
}

/// DoParseAfterSpecialScheme: every component but the scheme, after `after_scheme`. Any number of slashes and
/// backslashes, none included, leads the authority.
fn do_parse_after_special_scheme<C: CanonChar>(
    spec: &[C],
    after_scheme: usize,
    parsed: &mut Parsed,
) {
    let num_slashes = count_consecutive_slashes_or_backslashes(spec, after_scheme);
    let mut after_slashes = after_scheme + num_slashes;
    let end_auth = find_next_authority_terminator(spec, after_slashes, ParserMode::SpecialUrl);
    // A scheme with no `:` after it (ParseStandardUrl's no-scheme case) can put after_slashes past the end.
    after_slashes = after_slashes.min(end_auth);
    let authority = make_range_usize(after_slashes, end_auth);
    let full_path = make_range_usize(end_auth, spec.len());
    do_parse_authority(
        spec,
        authority,
        ParserMode::SpecialUrl,
        &mut parsed.username,
        &mut parsed.password,
        &mut parsed.host,
        &mut parsed.port,
    );
    parse_path(
        spec,
        full_path,
        &mut parsed.path,
        &mut parsed.query,
        &mut parsed.r#ref,
    );
}

/// DoParseStandardUrl: a special URL, trimmed of leading and trailing spaces and controls.
fn do_parse_standard_url<C: CanonChar>(url: &[C]) -> Parsed {
    let (begin, url_len) = trim_url(url, true);
    let url = &url[..url_len];
    let mut parsed = Parsed::default();
    let after_scheme = if do_extract_scheme(url, &mut parsed.scheme) {
        parsed.scheme.checked_end() + 1
    } else {
        parsed.scheme.reset();
        begin
    };
    do_parse_after_special_scheme(url, after_scheme, &mut parsed);
    parsed
}

/// DoParseAfterNonSpecialScheme: every component but the scheme, after `after_scheme`, following the URL
/// Standard's path or authority state: "//" leads an authority, "/" a path, and anything else an opaque path.
fn do_parse_after_non_special_scheme<C: CanonChar>(
    spec: &[C],
    after_scheme: usize,
    parsed: &mut Parsed,
) {
    let num_slashes = count_consecutive_slashes(spec, after_scheme);
    let spec_len = spec.len();
    if num_slashes >= 2 {
        parsed.has_opaque_path = false;
        let after_slashes = after_scheme + 2;
        let end_auth =
            find_next_authority_terminator(spec, after_slashes, ParserMode::NonSpecialUrl);
        let authority = make_range_usize(after_slashes, end_auth);
        do_parse_authority(
            spec,
            authority,
            ParserMode::NonSpecialUrl,
            &mut parsed.username,
            &mut parsed.password,
            &mut parsed.host,
            &mut parsed.port,
        );
        let full_path = make_range_usize(end_auth, spec_len);
        parse_path(
            spec,
            full_path,
            &mut parsed.path,
            &mut parsed.query,
            &mut parsed.r#ref,
        );
        return;
    }
    parsed.has_opaque_path = num_slashes != 1;
    parsed.username.reset();
    parsed.password.reset();
    // A host that is not there, as opposed to an empty one.
    parsed.host.reset();
    parsed.port.reset();
    parse_path(
        spec,
        make_range_usize(after_scheme, spec_len),
        &mut parsed.path,
        &mut parsed.query,
        &mut parsed.r#ref,
    );
}

/// DoParseNonSpecialUrl: a non-special URL, trimmed of leading spaces and controls, and of trailing ones when
/// `trim_path_end`.
fn do_parse_non_special_url<C: CanonChar>(url: &[C], trim_path_end: bool) -> Parsed {
    let (_, url_len) = trim_url(url, trim_path_end);
    let url = &url[..url_len];
    let mut parsed = Parsed::default();
    let after_scheme = if do_extract_scheme(url, &mut parsed.scheme) {
        parsed.scheme.checked_end() + 1
    } else {
        parsed.scheme.reset();
        0
    };
    do_parse_after_non_special_scheme(url, after_scheme, &mut parsed);
    parsed
}

/// DoParseFileSystemUrl: "filesystem:" followed by a file or special inner URL, whose path's first segment
/// (the storage type) stays with the inner URL while the rest, the query and the ref belong to the outer one.
fn do_parse_file_system_url<C: CanonChar>(url: &[C]) -> Parsed {
    let (begin, url_len) = trim_url(url, true);
    if begin == url_len {
        return Parsed::default();
    }
    let mut parsed = Parsed::default();
    if !do_extract_scheme(&url[begin..url_len], &mut parsed.scheme) {
        return Parsed::default();
    }
    parsed.scheme.offset_by(begin);
    let scheme_end = parsed.scheme.checked_end();
    if scheme_end == url_len - 1 {
        return parsed;
    }
    let inner_start = scheme_end + 1;
    let mut inner_scheme = Component::default();
    let inner_url = &url[inner_start..url_len];
    if !do_extract_scheme(inner_url, &mut inner_scheme) {
        // The best that can be made of it is "filesystem:".
        return parsed;
    }
    inner_scheme.offset_by(inner_start);
    if inner_scheme.checked_end() == url_len - 1 {
        return parsed;
    }
    let mut inner_parsed = if compare_scheme_component(url, inner_scheme, FILE_SCHEME) {
        parse_file_url(inner_url)
    } else if compare_scheme_component(url, inner_scheme, FILE_SYSTEM_SCHEME) {
        // Filesystem URLs do not nest.
        return parsed;
    } else if is_standard(inner_scheme.as_view_on(url)) {
        do_parse_standard_url(inner_url)
    } else {
        return parsed;
    };
    let inner_start = i32::try_from(inner_start).expect("a URL component's offset fits in an int");
    for component in [
        &mut inner_parsed.scheme,
        &mut inner_parsed.username,
        &mut inner_parsed.password,
        &mut inner_parsed.host,
        &mut inner_parsed.port,
        &mut inner_parsed.query,
        &mut inner_parsed.r#ref,
        &mut inner_parsed.path,
    ] {
        component.begin += inner_start;
    }
    parsed.query = inner_parsed.query;
    inner_parsed.query.reset();
    parsed.r#ref = inner_parsed.r#ref;
    inner_parsed.r#ref.reset();
    parsed.set_inner_parsed(&inner_parsed);
    if !inner_parsed.scheme.is_valid()
        || !inner_parsed.path.is_valid()
        || inner_parsed.inner_parsed().is_some()
    {
        return parsed;
    }
    // The inner path keeps its leading slash and the storage type up to the next slash; a path ending before that
    // second slash still says what was meant.
    if !is_slash_or_backslash(url[inner_parsed.path.begin as usize].into()) {
        return parsed;
    }
    let mut inner_path_end = inner_parsed.path.begin + 1;
    while (inner_path_end as usize) < url_len
        && !is_slash_or_backslash(url[inner_path_end as usize].into())
    {
        inner_path_end += 1;
    }
    parsed.path.begin = inner_path_end;
    let new_inner_path_length = inner_path_end - inner_parsed.path.begin;
    parsed.path.len = inner_parsed.path.len - new_inner_path_length;
    parsed
        .inner_parsed_mut()
        .expect("set_inner_parsed ran above")
        .path
        .len = new_inner_path_length;
    parsed
}

/// DoParsePathUrl: a scheme followed by a path, such as "about:foo" or "javascript:alert('bar');".
fn do_parse_path_url<C: CanonChar>(url: &[C], trim_path_end: bool) -> Parsed {
    let (scheme_begin, url_len) = trim_url(url, trim_path_end);
    if scheme_begin == url_len {
        return Parsed::default();
    }
    let mut parsed = Parsed::default();
    let path_begin = if extract_scheme(&url[scheme_begin..url_len], &mut parsed.scheme) {
        parsed.scheme.offset_by(scheme_begin);
        parsed.scheme.checked_end() + 1
    } else {
        parsed.scheme.reset();
        scheme_begin
    };
    if path_begin == url_len {
        return parsed;
    }
    debug_assert!(
        path_begin < url_len,
        "the path of a path URL begins inside it"
    );
    parse_path(
        url,
        make_range_usize(path_begin, url_len),
        &mut parsed.path,
        &mut parsed.query,
        &mut parsed.r#ref,
    );
    parsed
}

/// DoParseMailtoUrl: "mailto:" followed by a path and a query after the first `?`; a mailto URL has no ref.
fn do_parse_mailto_url<C: CanonChar>(url: &[C]) -> Parsed {
    let (begin, url_len) = trim_url(url, true);
    if begin == url_len {
        return Parsed::default();
    }
    let mut parsed = Parsed::default();
    let mut path_range = None;
    if extract_scheme(&url[begin..url_len], &mut parsed.scheme) {
        parsed.scheme.offset_by(begin);
        let scheme_end = parsed.scheme.checked_end();
        if scheme_end != url_len - 1 {
            path_range = Some((scheme_end + 1, url_len));
        }
    } else {
        parsed.scheme.reset();
        path_range = Some((begin, url_len));
    }
    let Some((path_begin, mut path_end)) = path_range else {
        parsed.path.reset();
        return parsed;
    };
    if let Some(i) = (path_begin..path_end).find(|&i| is(url[i], b'?')) {
        parsed.query = make_range_usize(i + 1, path_end);
        path_end = i;
    }
    // As the standard parser does, an empty path is not there.
    if path_begin == path_end {
        parsed.path.reset();
    } else {
        parsed.path = make_range_usize(path_begin, path_end);
    }
    parsed
}

/// DoParsePort: the port number `component` spells, PORT_UNSPECIFIED when it is empty, and PORT_INVALID when
/// it holds a non-digit or exceeds 65535. Leading zeros are skipped first, so "000080" is port 80.
fn do_parse_port<C: CanonChar>(spec: &[C], component: Component) -> i32 {
    const MAX_DIGITS: i32 = 5;
    if component.is_empty() {
        return PORT_UNSPECIFIED;
    }
    let mut digits_comp = Component::new(component.end(), 0);
    for i in 0..component.len {
        if !is(spec[(component.begin + i) as usize], b'0') {
            digits_comp = make_range(component.begin + i, component.end());
            break;
        }
    }
    if digits_comp.len == 0 {
        return 0;
    }
    if digits_comp.len > MAX_DIGITS {
        return PORT_INVALID;
    }
    let mut port = 0;
    for &ch in digits_comp.as_view_on(spec) {
        let ch: u32 = ch.into();
        if !is_port_digit(ch) {
            return PORT_INVALID;
        }
        port = port * 10 + (ch - u32::from(b'0')) as i32;
    }
    if port > 65535 {
        return PORT_INVALID;
    }
    port
}

/// DoExtractFileName: the last segment of `path`, up to its first `;`.
fn do_extract_file_name<C: CanonChar>(spec: &[C], path: Component, file_name: &mut Component) {
    if path.is_empty() {
        file_name.reset();
        return;
    }
    let mut file_end = path.end();
    let mut i = path.end() - 1;
    while i >= path.begin {
        let ch: u32 = spec[i as usize].into();
        if ch == u32::from(b';') {
            file_end = i;
        } else if is_slash_or_backslash(ch) {
            *file_name = make_range(i + 1, file_end);
            return;
        }
        i -= 1;
    }
    // A path with no slash is degenerate; all of it is the file name.
    *file_name = make_range(path.begin, file_end);
}

/// DoExtractQueryKeyValue: the first `key=value` pair of `query`, which is moved past it and its `&`.
fn do_extract_query_key_value<C: CanonChar>(
    spec: &[C],
    query: &mut Component,
    key: &mut Component,
    value: &mut Component,
) -> bool {
    if !query.is_nonempty() {
        return false;
    }
    let mut cur = query.begin;
    let end = query.end();
    key.begin = cur;
    while cur < end && !is(spec[cur as usize], b'&') && !is(spec[cur as usize], b'=') {
        cur += 1;
    }
    key.len = cur - key.begin;
    if cur < end && is(spec[cur as usize], b'=') {
        cur += 1;
    }
    value.begin = cur;
    while cur < end && !is(spec[cur as usize], b'&') {
        cur += 1;
    }
    value.len = cur - value.begin;
    if cur < end && is(spec[cur as usize], b'&') {
        cur += 1;
    }
    *query = make_range(cur, end);
    true
}

/// ExtractScheme: the scheme of `url` up to its first `:`, after leading spaces and controls.
pub fn extract_scheme<C: CanonChar>(url: &[C], scheme: &mut Component) -> bool {
    do_extract_scheme(url, scheme)
}

/// IsAuthorityTerminator (URL Standard §4.4 URL parsing, authority state step 2): `/`, `?` and `#`, and `\` in a
/// special URL.
pub fn is_authority_terminator(ch: u32, parser_mode: ParserMode) -> bool {
    match parser_mode {
        ParserMode::SpecialUrl => {
            is_slash_or_backslash(ch) || ch == u32::from(b'?') || ch == u32::from(b'#')
        }
        ParserMode::NonSpecialUrl => {
            ch == u32::from(b'/') || ch == u32::from(b'?') || ch == u32::from(b'#')
        }
    }
}

/// ExtractFileName.
pub fn extract_file_name<C: CanonChar>(url: &[C], path: Component, file_name: &mut Component) {
    do_extract_file_name(url, path, file_name);
}

/// ExtractQueryKeyValue.
pub fn extract_query_key_value<C: CanonChar>(
    url: &[C],
    query: &mut Component,
    key: &mut Component,
    value: &mut Component,
) -> bool {
    do_extract_query_key_value(url, query, key, value)
}

/// ParseAuthority: `auth`, which must be there, split into user name, password, host and port.
pub fn parse_authority<C: CanonChar>(
    spec: &[C],
    auth: Component,
    parser_mode: ParserMode,
    username: &mut Component,
    password: &mut Component,
    hostname: &mut Component,
    port_num: &mut Component,
) {
    do_parse_authority(
        spec,
        auth,
        parser_mode,
        username,
        password,
        hostname,
        port_num,
    );
}

/// ParsePort.
pub fn parse_port<C: CanonChar>(url: &[C], port: Component) -> i32 {
    do_parse_port(url, port)
}

/// ParseStandardUrl.
pub fn parse_standard_url<C: CanonChar>(url: &[C]) -> Parsed {
    do_parse_standard_url(url)
}

/// ParseNonSpecialUrl.
pub fn parse_non_special_url<C: CanonChar>(url: &[C]) -> Parsed {
    do_parse_non_special_url(url, true)
}

/// ParseNonSpecialUrlInternal: ParseNonSpecialUrl, keeping trailing spaces and controls unless
/// `trim_path_end`.
pub fn parse_non_special_url_internal<C: CanonChar>(url: &[C], trim_path_end: bool) -> Parsed {
    do_parse_non_special_url(url, trim_path_end)
}

/// ParsePathUrl.
pub fn parse_path_url<C: CanonChar>(url: &[C], trim_path_end: bool) -> Parsed {
    do_parse_path_url(url, trim_path_end)
}

/// ParseFileSystemUrl.
pub fn parse_file_system_url<C: CanonChar>(url: &[C]) -> Parsed {
    do_parse_file_system_url(url)
}

/// ParseMailtoUrl.
pub fn parse_mailto_url<C: CanonChar>(url: &[C]) -> Parsed {
    do_parse_mailto_url(url)
}

/// ParsePathInternal: everything after the authority split into path, query and ref, for the file URL parser.
pub fn parse_path_internal<C: CanonChar>(
    spec: &[C],
    path: Component,
    filepath: &mut Component,
    query: &mut Component,
    r#ref: &mut Component,
) {
    parse_path(spec, path, filepath, query, r#ref);
}

/// ParseAfterSpecialScheme.
pub fn parse_after_special_scheme<C: CanonChar>(
    spec: &[C],
    after_scheme: usize,
    parsed: &mut Parsed,
) {
    do_parse_after_special_scheme(spec, after_scheme, parsed);
}

/// ParseAfterNonSpecialScheme.
pub fn parse_after_non_special_scheme<C: CanonChar>(
    spec: &[C],
    after_scheme: usize,
    parsed: &mut Parsed,
) {
    do_parse_after_non_special_scheme(spec, after_scheme, parsed);
}
