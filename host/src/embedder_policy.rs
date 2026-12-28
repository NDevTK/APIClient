//! HTML §7.1.4 Cross-origin embedder policies, and Fetch §3.7 `Cross-Origin-Resource-Policy` header: what of other origins a document may have in it, by
//! the word of who serves that.
//!
//! Residual. Not covered: the policies that only report, and the reports. The next diff builds: the Reporting API's endpoints, to which the zone sends
//! what would have been refused. Absence shows as: no request to an endpoint of `report-to` where Chrome sends one.

use apiclient_net::Header;
use fetch_metadata::{Origin, potentially_trustworthy};

use crate::fetch::get;
use crate::opener_policy;

/// "Embedder policy value".
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Policy {
    #[default]
    UnsafeNone,
    Credentialless,
    RequireCorp,
}

impl Policy {
    /// "Compatible with cross-origin isolation".
    pub fn isolates(self) -> bool {
        self != Policy::UnsafeNone
    }
}

/// §7.1.4.1 "obtain an embedder policy" of a response of this origin: the token of a header that is there once.
pub fn stated(headers: &[Header], origin: &Origin) -> Policy {
    let policy = get(headers, "Cross-Origin-Embedder-Policy").unwrap_or_default();
    // RFC 9651 §3.3 Items: parameters may be behind it.
    let token = policy.split(|byte| *byte == b';').next();
    match token.unwrap_or_default().trim_ascii() {
        _ if !potentially_trustworthy(origin) => Policy::UnsafeNone,
        b"require-corp" => Policy::RequireCorp,
        b"credentialless" => Policy::Credentialless,
        _ => Policy::UnsafeNone,
    }
}

/// §7.1.3.1 "obtain an opener policy", where it comes to `same-origin-plus-COEP`: whether the page of a tab is isolated, and its scripts may share
/// memory (§7.3.2.3 "cross-origin isolation mode").
pub fn is_isolated(opener: opener_policy::Policy, embedder: Policy) -> bool {
    opener == opener_policy::Policy::SameOrigin && embedder.isolates()
}

/// What of a response decides whether a document may have it.
pub struct Response<'a> {
    pub headers: &'a [Header],
    /// That of its URL.
    pub origin: &'a Origin,
    /// Whether its request had credentials.
    pub is_credentialed: bool,
}

/// Fetch §3.7 "cross-origin resource policy check": whether a document or worker of the origin with this policy may have the response, as what a frame
/// in it shows (`is_framed`), or as a resource that it reads nothing of.
pub fn may_have(
    (origin, policy): (&Origin, Policy),
    response: &Response<'_>,
    is_framed: bool,
) -> bool {
    if is_framed && !policy.isolates() {
        return true;
    }
    let stated = get(response.headers, "Cross-Origin-Resource-Policy").unwrap_or_default();
    match (&stated[..], policy) {
        (b"cross-origin", _) => true,
        (b"same-site", _) => is_of_site(origin, response.origin),
        (b"same-origin", _) | (_, Policy::RequireCorp) => origin == response.origin,
        (_, Policy::Credentialless) if response.is_credentialed || is_framed => {
            origin == response.origin
        }
        _ => true,
    }
}

/// `same-site`: a page that came by HTTP has nothing of that kind that came by HTTPS.
fn is_of_site(origin: &Origin, of: &Origin) -> bool {
    let site = |host: &str| {
        let domain = public_suffix::registrable_domain(host);
        domain.unwrap_or(host).to_owned()
    };
    match (origin, of) {
        (
            Origin::Tuple { scheme, host, .. },
            Origin::Tuple {
                scheme: its,
                host: other,
                ..
            },
        ) => (scheme == "https" || its != "https") && site(host) == site(other),
        _ => origin == of,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn origin(of: &str) -> Origin {
        let (scheme, host) = of.split_once("://").expect("a scheme");
        Origin::Tuple {
            scheme: scheme.to_owned(),
            host: host.to_owned(),
            port: None,
        }
    }

    fn headers(name: &str, values: &[&str]) -> Vec<Header> {
        let header = |value: &&str| Header {
            name: name.as_bytes().to_vec(),
            value: value.as_bytes().to_vec(),
        };
        values.iter().map(header).collect()
    }

    #[test]
    fn a_policy_is_one_token_of_a_secure_page() {
        let of = |scheme: &str, values: &[&str]| {
            stated(
                &headers("cross-origin-embedder-policy", values),
                &origin(scheme),
            )
        };
        let page = "https://a.test";
        assert_eq!(of(page, &["require-corp"]), Policy::RequireCorp);
        let with = "credentialless; report-to=\"x\"";
        assert_eq!(of(page, &[with]), Policy::Credentialless);
        for none in [&["require-corp", "require-corp"][..], &["x"], &[]] {
            assert_eq!(of(page, none), Policy::UnsafeNone);
        }
        assert_eq!(of("http://a.test", &["require-corp"]), Policy::UnsafeNone);
    }

    #[test]
    fn who_serves_it_says_who_has_it() {
        use Policy::{Credentialless, RequireCorp, UnsafeNone};
        let has =
            |by: &str, policy, of: &str, corp: &[&str], [is_credentialed, is_framed]: [bool; 2]| {
                let response = Response {
                    headers: &headers("Cross-Origin-Resource-Policy", corp),
                    origin: &origin(of),
                    is_credentialed,
                };
                may_have((&origin(by), policy), &response, is_framed)
            };
        let (own, sister, other) = ("https://a.test", "https://b.a.test", "https://c.test");
        let plain = [true, false];
        assert!(has(own, UnsafeNone, other, &[], plain));
        assert!(!has(own, UnsafeNone, other, &["same-origin"], plain));
        assert!(has(own, UnsafeNone, other, &["same-origin"], [true, true]));
        assert!(has(own, UnsafeNone, sister, &["same-site"], plain));
        assert!(!has(own, UnsafeNone, sister, &["same-origin"], plain));
        assert!(!has(own, UnsafeNone, other, &["same-site"], plain));
        assert!(!has(
            "http://a.test",
            UnsafeNone,
            own,
            &["same-site"],
            plain
        ));
        assert!(has(
            own,
            UnsafeNone,
            other,
            &["same-site", "same-site"],
            plain
        ));
        assert!(!has(own, RequireCorp, other, &[], plain));
        assert!(has(own, RequireCorp, other, &["cross-origin"], plain));
        assert!(has(own, RequireCorp, own, &[], plain));
        assert!(!has(own, Credentialless, other, &[], plain));
        assert!(has(own, Credentialless, other, &[], [false, false]));
        assert!(!has(own, Credentialless, other, &[], [false, true]));
    }
}
