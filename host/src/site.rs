//! HTML §7.1.1.1 Sites: what the requests, the cookies and the stores of a page are kept apart by. That of an origin which is no one else's is no one
//! else's either, though a page reads both as `null`: Chromium has a NetworkIsolationKey with such a one be transient.

use fetch_metadata::Origin;
use std::fmt;
use url::Url;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Site(Of);

#[derive(Clone, Debug, PartialEq, Eq)]
enum Of {
    /// Its scheme and its registrable domain, or its host where it has none, as an address has them.
    Servers(String),
    /// The zone's number of the origin, which none has that is 0.
    Alone(u64),
    /// Another program of the person's.
    Program,
}

impl Site {
    /// Who gives this host an address without the person's typing it here: it has no address, and is no site's own.
    pub const PROGRAM: Site = Site(Of::Program);
    /// One of which nothing is known but that it is none of the others.
    pub const NOBODY: Site = Site(Of::Alone(0));

    /// That of an address which a request is sent to. URL §3.2 gives only a domain a public suffix, so an IP address is its own host. A WebSocket's
    /// is that of the address with the HTTP scheme, as net::SchemefulSite::ConvertWebSocketToHttp has it.
    pub fn of_url(url: &Url) -> Site {
        let host = host(url).unwrap_or_else(|| {
            panic!(
                "the site of {url}, which has no host, was asked; a client's site is its origin's"
            )
        });
        let scheme = match url.scheme() {
            "ws" => "http",
            "wss" => "https",
            scheme => scheme,
        };
        Site(Of::Servers(format!("{scheme}://{host}")))
    }

    pub fn of_origin(origin: &Origin) -> Site {
        match origin {
            Origin::Tuple { scheme, host, .. } => {
                let url = Url::parse(&format!("{scheme}://{host}/"), None);
                Site::of_url(
                    &url.unwrap_or_else(|| panic!("the tuple origin {origin:?} is not a URL's")),
                )
            }
            Origin::Opaque(number) => Site(Of::Alone(*number)),
        }
    }

    /// That of a key of a session before. Of one that was no one else's nothing is known any more.
    pub fn kept(key: &str) -> Site {
        if key == Site::PROGRAM.key() {
            return Site::PROGRAM;
        }
        let url = Url::parse(key, None).filter(|url| matches!(url.scheme(), "http" | "https"));
        url.map_or(Site::NOBODY, |url| Site::of_url(&url))
    }

    /// What `host` gives for its addresses.
    pub fn host(&self) -> Option<&str> {
        match &self.0 {
            Of::Servers(site) => site.split_once("://").map(|(_, host)| host),
            Of::Alone(_) | Of::Program => None,
        }
    }

    /// Whether no address is of it.
    pub fn is_alone(&self) -> bool {
        !matches!(self.0, Of::Servers(_))
    }

    /// The text by which what belongs to it is kept, which no other site has.
    pub fn key(&self) -> String {
        match &self.0 {
            Of::Servers(site) => site.clone(),
            Of::Alone(number) => format!("opaque:{number}"),
            Of::Program => "program:".to_owned(),
        }
    }
}

/// As a page reads it.
impl fmt::Display for Site {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        to.write_str(match &self.0 {
            Of::Servers(site) => site,
            Of::Alone(_) | Of::Program => "null",
        })
    }
}

/// Whether an address is of the site of this host.
pub fn is_at(address: &str, of: &str) -> bool {
    Url::parse(address, None).is_some_and(|url| host(&url) == Some(of))
}

/// The host of an address's site, whatever the scheme. None for one that has none.
pub fn host(url: &Url) -> Option<&str> {
    let host = url.host_str()?;
    match url.host()? {
        url::Host::Domain(_) | url::Host::Opaque(_) => {
            Some(public_suffix::registrable_domain(host).unwrap_or(host))
        }
        url::Host::V4(_) | url::Host::V6(_) => Some(host),
        url::Host::Empty => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_null_origin_has_a_site_of_its_own() {
        let of = |number| Site::of_origin(&Origin::Opaque(number));
        assert!(of(1) == of(1) && of(1) != of(2) && of(1).key() != of(2).key());
        assert_eq!((of(1).to_string(), of(1).is_alone()), ("null".into(), true));
    }

    #[test]
    fn hosts_of_one_domain_are_one_site() {
        let of = |url| Site::of_url(&Url::parse(url, None).expect("an address"));
        assert_eq!(of("https://a.b.test/"), of("wss://c.b.test:1/x"));
        assert!(of("https://b.test/") != of("http://b.test/"));
        assert_eq!(of("https://127.0.0.1:8/").key(), "https://127.0.0.1");
        let origin = Origin::Tuple {
            scheme: "https".into(),
            host: "a.b.test".into(),
            port: Some(8),
        };
        assert_eq!(Site::of_origin(&origin), of("https://b.test/"));
    }

    #[test]
    fn a_later_session_knows_it_by_its_key() {
        let served = Site::of_url(&Url::parse("http://a.b.test:8/", None).expect("an address"));
        for of in [served, Site::PROGRAM, Site::NOBODY] {
            assert_eq!(Site::kept(&of.key()), of);
        }
        let own = Site::of_origin(&Origin::Opaque(7));
        assert_eq!(Site::kept(&own.key()), Site::NOBODY);
    }
}
