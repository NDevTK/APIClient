//! RFC 6265bis-22 Cookies: HTTP State Management Mechanism, §5 "User Agent Requirements": the trusted zone's
//! cookie store. The zone keeps one `Jar`, as the followed Chromium keeps one store, so a cross-site request
//! carries the cookies Chrome's defaults send; whether a forced or tool-composed request may carry them at all
//! is the egress decision's credential-state signal.
//!
//! Every host this crate is handed is canonical (§5.1.2 Canonicalized Host Names, which the zone's URL parser
//! has run), and the clock is the caller's, in seconds since the epoch, so a re-execution answers it from its
//! record. "Secure" connections (§5.7 step 13) are the caller's to decide, as the user agent defines them.
//!
//! Modelled fields of §5.7 Storage Model: name, value, expiry-time, domain, path, creation-time, host-only,
//! secure-only, http-only and same-site. The persistent-flag is read only when the session is over, and the
//! last-access-time only by "remove excess cookies", a MAY this store does not take.

mod parse;

#[cfg(test)]
mod chrome_rows;

pub use parse::SameSite;

/// A request-uri's canonicalized host: a domain (lower-case A-labels) or an IP address as the URL serializer
/// writes it. §5.1.3 Domain Matching admits a suffix match only for a host name.
#[derive(Clone, Copy, Debug)]
pub enum Host<'a> {
    Domain(&'a str),
    Ip(&'a str),
}

impl Host<'_> {
    fn text(&self) -> &[u8] {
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

/// A retrieval's type and same-site status (§5.8.1 The Cookie Header Field, §5.8.2 Non-HTTP APIs), with the
/// facts §5.8.3 step 3's SameSite requirement reads of an HTTP one.
#[derive(Clone, Copy, Debug)]
pub enum Retrieval {
    Http {
        same_site: bool,
        safe_method: bool,
        top_level_navigation: bool,
    },
    NonHttp {
        same_site: bool,
    },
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

#[derive(Clone, Debug)]
struct Cookie {
    name: Vec<u8>,
    value: Vec<u8>,
    expiry: i64,
    domain: Vec<u8>,
    domain_is_ip: bool,
    path: Vec<u8>,
    /// The creation-time, and the order of insertion among cookies created in the same second.
    creation: (i64, u64),
    host_only: bool,
    secure_only: bool,
    http_only: bool,
    same_site: SameSite,
}

/// One cookie store.
#[derive(Default)]
pub struct Jar {
    cookies: Vec<Cookie>,
    inserted: u64,
}

/// §5.1.3 Domain Matching: whether `s` domain-matches `d`.
fn domain_match(s: &[u8], s_is_host_name: bool, d: &[u8]) -> bool {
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
fn path_match(request: &[u8], cookie: &[u8]) -> bool {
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

impl Jar {
    pub fn new() -> Jar {
        Jar::default()
    }

    /// §5.7: "the user agent MUST evict all expired cookies from the cookie store if, at any time, an expired
    /// cookie exists"; a cookie is expired once its expiry date is in the past.
    fn evict_expired(&mut self, now: i64) {
        self.cookies.retain(|c| c.expiry >= now);
    }

    /// §5.6's parse of `set_cookie` and §5.7's "receive a cookie" from `uri`.
    pub fn receive(
        &mut self,
        uri: Uri<'_>,
        set_cookie: &[u8],
        source: Source,
        now: i64,
    ) -> Result<(), Ignored> {
        let p = parse::set_cookie_string(set_cookie, now).ok_or(Ignored::Unparsable)?;
        self.store(uri, p, source, now)
    }

    /// §5.7 Storage Model, steps 2 to 24.
    fn store(
        &mut self,
        uri: Uri<'_>,
        p: parse::Parsed,
        source: Source,
        now: i64,
    ) -> Result<(), Ignored> {
        self.evict_expired(now);
        let non_http = matches!(source, Source::NonHttp { .. });
        // Steps 2 to 4.
        if (p.name.is_empty() && p.value.is_empty())
            || parse::has_ctl(&p.name)
            || parse::has_ctl(&p.value)
            || p.name.len() + p.value.len() > 4096
        {
            return Err(Ignored::Unparsable);
        }
        // Step 6; a cookie with neither attribute expires at the latest representable date.
        let expiry = p.attrs.max_age.or(p.attrs.expires).unwrap_or(i64::MAX);
        // Steps 7 and 8.
        let mut domain_attr = p.attrs.domain.clone().unwrap_or_default();
        if !domain_attr.is_ascii() || domain_attr.contains(&0) {
            return Err(Ignored::DomainNotChar);
        }
        let host = uri.host.text();
        // Step 9: a domain-attribute that is a public suffix is the request-host or nothing.
        if !domain_attr.is_empty() {
            let attr = std::str::from_utf8(&domain_attr).expect("CHAR is ASCII");
            if public_suffix::is_public_suffix(attr) {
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
        let host_name = matches!(uri.host, Host::Domain(_));
        // Step 16.
        if !secure_only
            && !uri.secure
            && self.cookies.iter().any(|c| {
                c.name == p.name
                    && c.secure_only
                    && (domain_match(&c.domain, !c.domain_is_ip, &domain)
                        || domain_match(&domain, host_name, &c.domain))
                    && path_match(&path, &c.path)
            })
        {
            return Err(Ignored::OverlaysSecure);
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
        // Step 19.
        if same_site == SameSite::None && !secure_only {
            return Err(Ignored::SameSiteNoneInsecure);
        }
        // Steps 20 to 22.
        if (starts_with_ci(&p.name, "__Secure-") && !secure_only)
            || (starts_with_ci(&p.name, "__Host-")
                && !(secure_only
                    && host_only
                    && matches!(&p.attrs.path, Some(Some(path)) if path == b"/")))
            || (p.name.is_empty()
                && (starts_with_ci(&p.value, "__Secure-") || starts_with_ci(&p.value, "__Host-")))
        {
            return Err(Ignored::Prefix);
        }
        self.inserted += 1;
        let mut cookie = Cookie {
            name: p.name,
            value: p.value,
            expiry,
            domain,
            domain_is_ip: !host_name,
            path,
            creation: (now, self.inserted),
            host_only,
            secure_only,
            http_only,
            same_site,
        };
        // Step 23.
        if let Some(i) = self.cookies.iter().position(|c| {
            c.name == cookie.name
                && c.domain == cookie.domain
                && c.host_only == cookie.host_only
                && c.path == cookie.path
        }) {
            if non_http && self.cookies[i].http_only {
                return Err(Ignored::HttpOnlyFromNonHttp);
            }
            // Step 23.3 keeps the old cookie's creation-time. Chrome 155 keeps it only when the value is
            // unchanged: testing/cookie_jar_site.mjs's replacement rows read `o2=1; o1=2` after o1's value
            // changed and `o3=1; o4=1` and `o9=1; oa=1` after a rewrite with the same value.
            let old = self.cookies.remove(i);
            if old.value == cookie.value {
                cookie.creation = old.creation;
            }
        }
        // Step 24, then the eviction a cookie that is already expired needs.
        self.cookies.push(cookie);
        self.evict_expired(now);
        Ok(())
    }

    /// §5.8.3 Retrieval Algorithm: the cookie-string for `uri`, empty when no cookie is retrieved.
    pub fn cookie_string(&mut self, uri: Uri<'_>, retrieval: Retrieval, now: i64) -> Vec<u8> {
        let list = self.retrieve(uri, retrieval, now);
        // Step 6.
        let mut out = Vec::new();
        for (i, c) in list.iter().enumerate() {
            if i > 0 {
                out.extend_from_slice(b"; ");
            }
            if !c.name.is_empty() {
                out.extend_from_slice(&c.name);
                out.push(b'=');
            }
            out.extend_from_slice(&c.value);
        }
        out
    }

    /// The names of the cookies `cookie_string` answers, in its order, an empty one a cookie with no name.
    pub fn cookie_names(&mut self, uri: Uri<'_>, retrieval: Retrieval, now: i64) -> Vec<Vec<u8>> {
        let list = self.retrieve(uri, retrieval, now);
        list.iter().map(|c| c.name.clone()).collect()
    }

    /// What a document at `uri` may see of the store: each cookie §5.8.2's non-HTTP retrieval answers, as a
    /// set-cookie-string (§4.1.1 Syntax) that stores that same cookie when §5.7 receives it from `uri`, so an
    /// engine instance's own store is filled with the document-visible view and never an HttpOnly cookie.
    pub fn document_view(&mut self, uri: Uri<'_>, same_site: bool, now: i64) -> Vec<Vec<u8>> {
        let list = self.retrieve(uri, Retrieval::NonHttp { same_site }, now);
        list.iter()
            .map(|c| {
                debug_assert!(
                    !c.http_only,
                    "a non-HTTP retrieval answered an HttpOnly cookie"
                );
                let mut s = Vec::new();
                if !c.name.is_empty() {
                    s.extend_from_slice(&c.name);
                    s.push(b'=');
                }
                s.extend_from_slice(&c.value);
                s.extend_from_slice(b"; Path=");
                s.extend_from_slice(&c.path);
                if !c.host_only {
                    s.extend_from_slice(b"; Domain=");
                    s.extend_from_slice(&c.domain);
                }
                if c.expiry != i64::MAX {
                    s.extend_from_slice(
                        format!("; Max-Age={}", (c.expiry - now).max(0)).as_bytes(),
                    );
                }
                if c.secure_only {
                    s.extend_from_slice(b"; Secure");
                }
                match c.same_site {
                    SameSite::Default => {}
                    SameSite::None => s.extend_from_slice(b"; SameSite=None"),
                    SameSite::Strict => s.extend_from_slice(b"; SameSite=Strict"),
                    SameSite::Lax => s.extend_from_slice(b"; SameSite=Lax"),
                }
                s
            })
            .collect()
    }

    /// §5.8.3 steps 1 to 4: the cookies `uri` retrieves, in the order step 4 sorts them.
    fn retrieve(&mut self, uri: Uri<'_>, retrieval: Retrieval, now: i64) -> Vec<&Cookie> {
        self.evict_expired(now);
        let host = uri.host.text();
        let host_name = matches!(uri.host, Host::Domain(_));
        let path = uri.path.as_bytes();
        // Step 3.
        let mut list: Vec<&Cookie> = self
            .cookies
            .iter()
            .filter(|c| {
                let domain = if c.host_only {
                    host == c.domain.as_slice()
                } else {
                    domain_match(host, host_name, &c.domain)
                        && !(!c.domain_is_ip
                            && public_suffix::is_public_suffix(
                                std::str::from_utf8(&c.domain).expect("CHAR is ASCII"),
                            ))
                };
                let same_site = match (c.same_site, retrieval) {
                    (SameSite::None, _) => true,
                    (_, Retrieval::NonHttp { same_site }) => same_site,
                    (
                        s,
                        Retrieval::Http {
                            same_site,
                            safe_method,
                            top_level_navigation,
                        },
                    ) => {
                        same_site
                            || (matches!(s, SameSite::Lax | SameSite::Default)
                                && safe_method
                                && top_level_navigation)
                    }
                };
                domain
                    && path_match(path, &c.path)
                    && (!c.secure_only || uri.secure)
                    && !(c.http_only && matches!(retrieval, Retrieval::NonHttp { .. }))
                    && same_site
            })
            .collect();
        // Step 4: longer paths first, then earlier creation-times.
        list.sort_by(|a, b| {
            b.path
                .len()
                .cmp(&a.path.len())
                .then(a.creation.cmp(&b.creation))
        });
        list
    }
}

#[cfg(test)]
mod view_tests {
    use super::*;

    /// The document-visible view holds no HttpOnly cookie, and each string stores its cookie again.
    #[test]
    fn document_view_round_trips() {
        let uri = Uri {
            host: Host::Domain("www.a.test"),
            path: "/p/q",
            secure: true,
        };
        let http = Source::Http {
            same_site: true,
            top_level_navigation: true,
        };
        let mut jar = Jar::new();
        for f in [
            "h=1; HttpOnly",
            "v=2; Domain=a.test; Path=/; Max-Age=60; Secure; SameSite=Lax",
            "s=3",
        ] {
            jar.receive(uri, f.as_bytes(), http, 1000).unwrap();
        }
        let view = jar.document_view(uri, true, 1000);
        let text: Vec<String> = view
            .iter()
            .map(|v| String::from_utf8_lossy(v).into_owned())
            .collect();
        assert_eq!(
            text,
            [
                "s=3; Path=/p",
                "v=2; Path=/; Domain=a.test; Max-Age=60; Secure; SameSite=Lax"
            ]
        );
        let mut again = Jar::new();
        for v in &view {
            again.receive(uri, v, http, 1000).unwrap();
        }
        let r = Retrieval::NonHttp { same_site: true };
        assert_eq!(
            again.cookie_string(uri, r, 1000),
            jar.cookie_string(uri, r, 1000)
        );
    }
}
