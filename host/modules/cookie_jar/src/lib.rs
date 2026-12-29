//! RFC 6265bis-22 Cookies: HTTP State Management Mechanism, §5 "User Agent Requirements": the trusted zone's
//! cookie store. The zone keeps one `Jar`, as the followed Chromium keeps one store, so a cross-site request
//! carries the cookies Chrome's defaults send; whether a forced or tool-composed request may carry them at all
//! is the egress decision's credential-state signal.
//!
//! Every host this crate is handed is canonical (§5.1.2 Canonicalized Host Names, which the zone's URL parser
//! has run), and the clock is the caller's, in seconds since the epoch, so a re-execution answers it from its
//! record. "Secure" connections (§5.7 step 13) are the caller's to decide, as the user agent defines them.
//!
//! Modelled fields of §5.7 Storage Model: name, value, expiry-time with the persistent-flag, domain, path, creation-time, host-only,
//! secure-only, http-only, same-site and last-access-time.

#[cfg(test)]
mod chrome_rows;
mod excess;

pub use cookies::{Host, Ignored, Priority, SameSite, Source, Uri};
use cookies::{domain_match, path_match};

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

/// CHIPS §2.2: what a cookie that is `Partitioned` is kept by too, the page that it was set in, and whether a document around who set it is of
/// another site than that (Chromium's CookiePartitionKey with its AncestorChainBit).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Partition {
    /// A text that no other site has.
    pub site: String,
    pub is_within_another: bool,
}

/// Where cookies are set and asked for.
pub type Place<'a> = (Uri<'a>, &'a Partition);

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Cookie {
    /// None for one that is not `Partitioned`.
    pub partition: Option<Partition>,
    pub name: Vec<u8>,
    pub value: Vec<u8>,
    /// None for one that lasts as long as the session does.
    pub expiry: Option<i64>,
    pub domain: Vec<u8>,
    pub domain_is_ip: bool,
    pub path: Vec<u8>,
    /// The creation-time, and the order of insertion among cookies created in the same second.
    pub creation: (i64, u64),
    pub host_only: bool,
    pub secure_only: bool,
    pub http_only: bool,
    pub same_site: SameSite,
    pub priority: Priority,
    /// The last-access-time, by which too many of them go. As in Chrome 159 it is as much as `USED` behind.
    pub used: i64,
}

impl Cookie {
    fn is_expired(&self, now: i64) -> bool {
        self.expiry.is_some_and(|expiry| expiry < now)
    }

    /// The registrable domain that it is of, or the host where that has none.
    /// Whether it is one of this site, or is kept in its pages alone.
    pub fn is_of(&self, site: &str) -> bool {
        let host = self
            .partition
            .as_ref()
            .and_then(|of| of.site.rsplit("//").next());
        self.site() == site || host == Some(site)
    }

    pub fn site(&self) -> &str {
        let domain = std::str::from_utf8(&self.domain).expect("CHAR is ASCII");
        let own = public_suffix::registrable_domain(domain).filter(|_| !self.domain_is_ip);
        own.unwrap_or(domain)
    }

    /// §5.8.3 step 3.
    fn is_for(&self, (uri, partition): Place<'_>, retrieval: Retrieval) -> bool {
        let c = self;
        let host = uri.host.text();
        let host_name = matches!(uri.host, Host::Domain(_));
        let path = uri.path.as_bytes();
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
            && c.partition.as_ref().is_none_or(|own| own == partition)
            && path_match(path, &c.path)
            && (!c.secure_only || uri.secure)
            && !(c.http_only && matches!(retrieval, Retrieval::NonHttp { .. }))
            && same_site
    }
}

/// So many seconds after the last use another one counts.
const USED: i64 = 60;

/// One cookie store.
#[derive(Default)]
pub struct Jar {
    cookies: Vec<Cookie>,
    inserted: u64,
    /// Another number for each change of what is in `cookies`.
    revision: u64,
}

impl Jar {
    pub fn new() -> Jar {
        Jar::default()
    }

    /// One with these, which `cookies` gave.
    pub fn of(cookies: Vec<Cookie>, now: i64) -> Jar {
        let last = cookies.iter().map(|of| of.creation.1).max();
        let mut jar = Jar {
            cookies,
            inserted: last.unwrap_or_default(),
            revision: 0,
        };
        jar.evict_expired(now);
        jar
    }

    pub fn cookies(&self) -> &[Cookie] {
        &self.cookies
    }

    /// Another one than before where something of its cookies is.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Those of a site go, and those that are kept in its pages alone, or all.
    pub fn removes(&mut self, site: Option<&str>) {
        self.revision += 1;
        let stays = |of: &Cookie| site.is_some_and(|site| !of.is_of(site));
        self.cookies.retain(stays);
    }

    /// Takes those of a site out, and those that are kept in its pages alone.
    pub fn takes(&mut self, site: &str) -> Vec<Cookie> {
        self.revision += 1;
        let all = std::mem::take(&mut self.cookies).into_iter();
        let (its, others) = all.partition(|of| of.is_of(site));
        self.cookies = others;
        its
    }

    /// Those that were taken out are there again.
    pub fn gives(&mut self, cookies: Vec<Cookie>, now: i64) {
        self.revision += 1;
        self.cookies.extend(cookies);
        self.evict_expired(now);
    }

    /// Those of a site go that are not partitioned, and those that are by these pages: Clear Site Data §4.2.3 "Clear cookies for origin", as Chrome 159
    /// does it.
    pub fn clears(&mut self, site: &str, within: &Partition) {
        self.revision += 1;
        self.cookies.retain(|of| {
            of.site() != site || of.partition.as_ref().is_some_and(|own| own != within)
        });
    }

    /// §5.7: "the user agent MUST evict all expired cookies from the cookie store if, at any time, an expired
    /// cookie exists"; a cookie is expired once its expiry date is in the past.
    fn evict_expired(&mut self, now: i64) {
        let had = self.cookies.len();
        self.cookies.retain(|c| !c.is_expired(now));
        self.revision += u64::from(self.cookies.len() != had);
    }

    /// §5.7's "receive a cookie" of `set_cookie` from `uri`: what the store has a part in, steps 16, 23 and 24, behind the others.
    pub fn receive(
        &mut self,
        (uri, partition): Place<'_>,
        set_cookie: &[u8],
        source: Source,
        now: i64,
    ) -> Result<(), Ignored> {
        let is_public = |domain: &str| public_suffix::is_public_suffix(domain);
        let c = cookies::receive(uri, set_cookie, source, &is_public, now)?;
        self.evict_expired(now);
        let non_http = matches!(source, Source::NonHttp { .. });
        let host_name = matches!(uri.host, Host::Domain(_));
        // Step 16.
        if !c.secure_only
            && !uri.secure
            && self.cookies.iter().any(|old| {
                old.name == c.name
                    && old.secure_only
                    && (domain_match(&old.domain, !old.domain_is_ip, &c.domain)
                        || domain_match(&c.domain, host_name, &old.domain))
                    && path_match(&c.path, &old.path)
            })
        {
            return Err(Ignored::OverlaysSecure);
        }
        self.inserted += 1;
        self.revision += 1;
        let mut cookie = Cookie {
            partition: c.partitioned.then(|| partition.clone()),
            name: c.name.to_vec(),
            value: c.value.to_vec(),
            expiry: Some(c.expiry).filter(|expiry| *expiry != i64::MAX),
            domain: c.domain,
            domain_is_ip: !host_name,
            path: c.path,
            creation: (now, self.inserted),
            host_only: c.host_only,
            secure_only: c.secure_only,
            http_only: c.http_only,
            same_site: c.same_site,
            priority: c.priority,
            used: now,
        };
        // Step 23.
        if let Some(i) = self.cookies.iter().position(|c| {
            c.name == cookie.name
                && c.domain == cookie.domain
                && c.host_only == cookie.host_only
                && c.path == cookie.path
                && c.partition == cookie.partition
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
        let is_expired = cookie.is_expired(now);
        self.cookies.push(cookie);
        self.evict_expired(now);
        if !is_expired {
            self.evict_excess(now);
        }
        Ok(())
    }

    /// §5.8.3 Retrieval Algorithm: the cookie-string for `uri`, empty when no cookie is retrieved.
    pub fn cookie_string(&mut self, place: Place<'_>, retrieval: Retrieval, now: i64) -> Vec<u8> {
        self.uses(place, retrieval, now);
        let list = self.retrieve(place, retrieval, now);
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

    /// The names of the cookies `cookie_string` answers, in its order, an empty one a cookie with no name. This is no use of them.
    pub fn cookie_names(
        &mut self,
        place: Place<'_>,
        retrieval: Retrieval,
        now: i64,
    ) -> Vec<Vec<u8>> {
        let list = self.retrieve(place, retrieval, now);
        list.iter().map(|c| c.name.clone()).collect()
    }

    /// What a document at `uri` may see of the store: each cookie §5.8.2's non-HTTP retrieval answers, as a
    /// set-cookie-string (§4.1.1 Syntax) that stores that same cookie when §5.7 receives it from `uri`, so an
    /// engine instance's own store is filled with the document-visible view and never an HttpOnly cookie.
    pub fn document_view(&mut self, place: Place<'_>, same_site: bool, now: i64) -> Vec<Vec<u8>> {
        let list = self.retrieve(place, Retrieval::NonHttp { same_site }, now);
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
                if let Some(expiry) = c.expiry {
                    let left = (expiry - now).max(0);
                    s.extend_from_slice(format!("; Max-Age={left}").as_bytes());
                }
                if c.secure_only {
                    s.extend_from_slice(b"; Secure");
                }
                if c.partition.is_some() {
                    s.extend_from_slice(b"; Partitioned");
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

    /// Those that `uri` retrieves are used now: §5.8.3 step 5.
    fn uses(&mut self, place: Place<'_>, retrieval: Retrieval, now: i64) {
        let its = self.cookies.iter_mut();
        let its = its.filter(|c| now - c.used >= USED && c.is_for(place, retrieval));
        let mut count = 0;
        its.for_each(|c| {
            c.used = now;
            count += 1;
        });
        self.revision += count;
    }

    /// §5.8.3 steps 1 to 4: the cookies `uri` retrieves, in the order step 4 sorts them.
    fn retrieve(&mut self, place: Place<'_>, retrieval: Retrieval, now: i64) -> Vec<&Cookie> {
        self.evict_expired(now);
        // Step 3.
        let its = self.cookies.iter();
        let mut list: Vec<&Cookie> = its.filter(|c| c.is_for(place, retrieval)).collect();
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
        let partition = Partition::default();
        let place = (uri, &partition);
        let http = Source::Http {
            same_site: true,
            top_level_navigation: true,
        };
        let mut jar = Jar::new();
        for f in [
            "h=1; HttpOnly",
            "v=2; Domain=a.test; Path=/; Max-Age=60; Secure; SameSite=Lax",
            "s=3",
            "s=4; Secure; Partitioned",
        ] {
            jar.receive(place, f.as_bytes(), http, 1000).unwrap();
        }
        let view = jar.document_view(place, true, 1000);
        let text: Vec<String> = view
            .iter()
            .map(|v| String::from_utf8_lossy(v).into_owned())
            .collect();
        assert_eq!(
            text,
            [
                "s=3; Path=/p",
                "s=4; Path=/p; Secure; Partitioned",
                "v=2; Path=/; Domain=a.test; Max-Age=60; Secure; SameSite=Lax"
            ]
        );
        let mut again = Jar::new();
        for v in &view {
            again.receive(place, v, http, 1000).unwrap();
        }
        let r = Retrieval::NonHttp { same_site: true };
        assert_eq!(
            again.cookie_string(place, r, 1000),
            jar.cookie_string(place, r, 1000)
        );
    }
}
