//! RFC 6265bis-22 Cookies: HTTP State Management Mechanism: what a set-cookie-string says and whether it may be set from where it
//! came. Who keeps cookies has the rest of §5.7 Storage Model and §5.8 Retrieval Model.
//!
//! Every host is canonical (§5.1.2 Canonicalized Host Names), which the parser of URLs sees to, and the clock is the caller's, in
//! seconds since the epoch.
#![forbid(unsafe_code)]

mod parse;

pub use parse::{Priority, SameSite};

/// A request-uri's canonicalized host: a domain (lower-case A-labels) or an IP address as the URL serializer
/// writes it. §5.1.3 Domain Matching admits a suffix match only for a host name.
#[derive(Clone, Copy, Debug)]
pub enum Host<'a> {
    Domain(&'a str),
    Ip(&'a str),
}

impl Host<'_> {
    pub fn text(&self) -> &[u8] {
        match self {
            Host::Domain(d) | Host::Ip(d) => d.as_bytes(),
        }
    }
}

/// The request-uri of a receive or the URI of a retrieval: its host, its path as the URL serializer writes it,
/// and whether it denotes a "secure" connection.
#[derive(Clone, Copy, Debug)]
pub struct Uri<'a> {
    pub host: Host<'a>,
    pub path: &'a str,
    pub secure: bool,
}

/// Where a cookie was received from, with the facts §5.7 step 18 reads.
#[derive(Clone, Copy, Debug)]
pub enum Source {
    /// A response's Set-Cookie field: whether its request was same-site (§5.2), and whether it navigated a
    /// top-level traversable.
    Http {
        same_site: bool,
        top_level_navigation: bool,
    },
    /// A non-HTTP API, called from a document whose site for cookies is or is not same-site with the
    /// top-level origin.
    NonHttp { same_site: bool },
}

/// Why §5.6 or §5.7 ignored a cookie, by the step that did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ignored {
    /// §5.6 steps 1 and 5, and §5.7 steps 2 to 4.
    Unparsable,
    /// Step 8: the domain-attribute has a character outside CHAR.
    DomainNotChar,
    /// Step 9: the domain-attribute is a public suffix other than the request-host.
    PublicSuffix,
    /// Step 10.
    DomainMismatch,
    /// Step 13.
    SecureFromInsecure,
    /// Steps 15 and 23.2.
    HttpOnlyFromNonHttp,
    /// Step 16.
    OverlaysSecure,
    /// Step 18.
    SameSiteCrossSite,
    /// Step 19.
    SameSiteNoneInsecure,
    /// Steps 20 to 22.
    Prefix,
}

/// A cookie that may be set, as §5.7 has it before it is stored.
#[derive(Clone, Debug)]
pub struct Cookie<'s> {
    pub name: &'s [u8],
    pub value: &'s [u8],
    /// The latest that there is for a cookie that says nothing of it.
    pub expiry: i64,
    pub domain: Vec<u8>,
    pub path: Vec<u8>,
    pub host_only: bool,
    pub secure_only: bool,
    pub http_only: bool,
    pub same_site: SameSite,
    /// CHIPS §2.1: whether it is kept by its top-level site too.
    pub partitioned: bool,
    pub priority: Priority,
}

/// §5.1.3 Domain Matching: whether `s` domain-matches `d`.
pub fn domain_match(s: &[u8], s_is_host_name: bool, d: &[u8]) -> bool {
    s == d
        || (s_is_host_name
            && !d.is_empty()
            && s.len() > d.len()
            && s.ends_with(d)
            && s[s.len() - d.len() - 1] == b'.')
}

/// §5.1.4 Paths and Path-Match: the default-path of a request-uri's path.
fn default_path(uri_path: &[u8]) -> Vec<u8> {
    match uri_path.iter().rposition(|&b| b == b'/') {
        Some(i) if uri_path.first() == Some(&b'/') && i > 0 => uri_path[..i].to_vec(),
        _ => b"/".to_vec(),
    }
}

/// §5.1.4: whether `request` path-matches `cookie`.
pub fn path_match(request: &[u8], cookie: &[u8]) -> bool {
    debug_assert!(
        !cookie.is_empty(),
        "a stored cookie-path is a default-path or begins with /, so is never empty"
    );
    request == cookie
        || (request.starts_with(cookie)
            && (cookie.ends_with(b"/") || request[cookie.len()] == b'/'))
}

fn starts_with_ci(s: &[u8], prefix: &str) -> bool {
    s.len() >= prefix.len() && s[..prefix.len()].eq_ignore_ascii_case(prefix.as_bytes())
}

/// §5.7 Storage Model, steps 2 to 22 but 16, for what §5.6 reads of `set_cookie`.
pub fn receive<'s>(
    uri: Uri<'_>,
    set_cookie: &'s [u8],
    source: Source,
    is_public_suffix: &dyn Fn(&str) -> bool,
    now: i64,
) -> Result<Cookie<'s>, Ignored> {
    let p = parse::set_cookie_string(set_cookie, now).ok_or(Ignored::Unparsable)?;
    let non_http = matches!(source, Source::NonHttp { .. });
    // Steps 2 to 4.
    if p.name.is_empty() && p.value.is_empty() {
        return Err(Ignored::Unparsable);
    }
    // Step 6; a cookie with neither attribute expires at the latest representable date.
    let expiry = p.attrs.max_age.or(p.attrs.expires).unwrap_or(i64::MAX);
    // Steps 7 and 8.
    let mut domain_attr = p.attrs.domain.unwrap_or_default();
    if !domain_attr.is_ascii() || domain_attr.contains(&0) {
        return Err(Ignored::DomainNotChar);
    }
    let host = uri.host.text();
    // Step 9: a domain-attribute that is a public suffix is the request-host or nothing.
    if !domain_attr.is_empty() {
        let attr = std::str::from_utf8(&domain_attr).expect("CHAR is ASCII");
        if is_public_suffix(attr) {
            if domain_attr != host {
                return Err(Ignored::PublicSuffix);
            }
            domain_attr.clear();
        }
    }
    // Step 10.
    let host_only = domain_attr.is_empty();
    if !host_only && !domain_match(host, matches!(uri.host, Host::Domain(_)), &domain_attr) {
        return Err(Ignored::DomainMismatch);
    }
    let domain = if host_only {
        host.to_vec()
    } else {
        domain_attr
    };
    // Step 11.
    let path = match &p.attrs.path {
        Some(Some(path)) => path.clone(),
        _ => default_path(uri.path.as_bytes()),
    };
    // Steps 12 and 13.
    let secure_only = p.attrs.secure;
    if !uri.secure && secure_only {
        return Err(Ignored::SecureFromInsecure);
    }
    // Steps 14 and 15.
    let http_only = p.attrs.http_only;
    if non_http && http_only {
        return Err(Ignored::HttpOnlyFromNonHttp);
    }
    // Step 17.
    let same_site = match p.attrs.same_site {
        Some(s @ (SameSite::Strict | SameSite::Lax | SameSite::None)) => s,
        _ => SameSite::Default,
    };
    // Step 18.
    if same_site != SameSite::None {
        let allowed = match source {
            Source::NonHttp { same_site } => same_site,
            Source::Http {
                same_site,
                top_level_navigation,
            } => same_site || top_level_navigation,
        };
        if !allowed {
            return Err(Ignored::SameSiteCrossSite);
        }
    }
    // Step 19, and CHIPS §2.1 of a cookie that is `Partitioned`.
    if (same_site == SameSite::None || p.attrs.partitioned) && !secure_only {
        return Err(Ignored::SameSiteNoneInsecure);
    }
    // Steps 20 to 22, and the two prefixes that ask for HttpOnly, which Chrome has.
    let begins = |prefix| starts_with_ci(p.name, prefix);
    let is_host =
        secure_only && host_only && matches!(&p.attrs.path, Some(Some(path)) if path == b"/");
    if begins("__Secure-") && !secure_only
        || begins("__Host-") && !is_host
        || (begins("__Http-") || begins("__Host-Http-")) && !(secure_only && http_only)
        || p.name.is_empty()
            && ["__Secure-", "__Host-", "__Http-"]
                .iter()
                .any(|prefix| starts_with_ci(p.value, prefix))
    {
        return Err(Ignored::Prefix);
    }
    Ok(Cookie {
        name: p.name,
        value: p.value,
        expiry,
        domain,
        path,
        host_only,
        secure_only,
        http_only,
        same_site,
        partitioned: p.attrs.partitioned,
        priority: p.attrs.priority,
    })
}
