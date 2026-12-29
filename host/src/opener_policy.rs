//! HTML §7.1.3 Cross-origin opener policies: whether a page that another site opens stays in reach of it.

use apiclient_net::Header;
use fetch_metadata::{Origin, potentially_trustworthy};

use crate::fetch::get;

/// "Opener policy value". That which goes with an embedder policy is as `SameOrigin`, which it stands for in `parts` too.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Policy {
    #[default]
    UnsafeNone,
    SameOrigin,
    SameOriginAllowPopups,
    NoopenerAllowPopups,
}

/// The policy and the origin of the document that a tab shows, or of the one that began with it.
#[derive(Clone, Debug)]
pub struct Stands {
    pub policy: Policy,
    pub origin: Origin,
    /// Whether it is the `about:blank` that a window begins with.
    pub is_initial: bool,
}

/// A response of a navigation that sent it on, in their order: its own origin, and the policy that it stated.
#[derive(Clone, Debug)]
pub struct SentOn {
    pub origin: Origin,
    pub policy: Policy,
}

/// §7.3.1.7 "The rules for choosing a navigable": whether a document of this origin in the page opens windows as if by `noopener`, by which none of
/// what it opens is among the windows that reach the page.
pub fn opens_alone(page: &Stands, origin: &Origin) -> bool {
    page.policy == Policy::SameOrigin && page.origin != *origin
}

/// §7.1.3.2 "enforce a response's opener policy", for each response on the way and for that of the document: whether a tab that goes from one
/// document to another leaves the tabs that it was opened from or that it opened. `is_walled`: `isolation` keeps the new one from what stood there, or
/// from what stands in one of these.
pub fn parts(
    from: &Stands,
    way: &[SentOn],
    (to, origin): (Policy, &Origin),
    is_walled: bool,
) -> bool {
    if is_walled {
        return true;
    }
    let way = way.iter().map(|of| (of.policy, &of.origin));
    let mut from = from.clone();
    way.chain([(to, origin)]).any(|(policy, origin)| {
        let is_initial = from.is_initial;
        let next = Stands {
            policy,
            origin: origin.clone(),
            is_initial,
        };
        switches(&std::mem::replace(&mut from, next), (policy, origin))
    })
}

/// §7.1.3.2 "check if COOP values require a browsing context group switch".
fn switches(from: &Stands, (to, origin): (Policy, &Origin)) -> bool {
    use Policy::{NoopenerAllowPopups, SameOriginAllowPopups, UnsafeNone};
    let from_pops_up = matches!(from.policy, SameOriginAllowPopups | NoopenerAllowPopups);
    if from.is_initial && to == NoopenerAllowPopups {
        return true;
    }
    if from.is_initial && from_pops_up && to == UnsafeNone {
        return false;
    }
    let is_one = from.policy == to && (to == UnsafeNone || from.origin == *origin);
    !is_one
}

/// The policy of a document of this response and origin: §7.1.3.1 "obtain an opener policy". Nobody who has none has a hold on the window of one
/// with another than the first: no message is posted to it, and its window has no name, whatever one it was opened with (asked of Chrome 159, with
/// each of the values, as a header that only reports, with a parameter and twice).
pub fn stated(headers: &[Header], origin: &Origin) -> Policy {
    let policy = get(headers, "Cross-Origin-Opener-Policy").unwrap_or_default();
    // RFC 9651 §3.3 Items: a token, which may have parameters behind it.
    let token = policy
        .split(|byte| *byte == b';')
        .next()
        .unwrap_or_default();
    match token.trim_ascii() {
        _ if !potentially_trustworthy(origin) => Policy::UnsafeNone,
        b"same-origin" => Policy::SameOrigin,
        b"same-origin-allow-popups" => Policy::SameOriginAllowPopups,
        b"noopener-allow-popups" => Policy::NoopenerAllowPopups,
        _ => Policy::UnsafeNone,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_parts_from_its_opener_where_their_policies_are_not_one() {
        use Policy::*;
        let origin = |host: &str| Origin::Tuple {
            scheme: "https".to_owned(),
            host: host.to_owned(),
            port: None,
        };
        let goes = |is_initial, policy, to, host| {
            let from = Stands {
                policy,
                origin: origin("a.test"),
                is_initial,
            };
            parts(&from, &[], (to, &origin(host)), false)
        };
        for is_initial in [true, false] {
            assert!(!goes(is_initial, UnsafeNone, UnsafeNone, "b.test"));
            assert!(goes(
                is_initial,
                UnsafeNone,
                SameOriginAllowPopups,
                "a.test"
            ));
            assert!(!goes(is_initial, SameOrigin, SameOrigin, "a.test"));
            assert!(goes(is_initial, SameOrigin, SameOrigin, "b.test"));
            assert!(goes(is_initial, SameOrigin, UnsafeNone, "a.test"));
            let pops_up = goes(is_initial, SameOriginAllowPopups, UnsafeNone, "b.test");
            assert_eq!(pops_up, !is_initial);
            let is_alone = goes(
                is_initial,
                NoopenerAllowPopups,
                NoopenerAllowPopups,
                "a.test",
            );
            assert_eq!(is_alone, is_initial);
        }
    }

    #[test]
    fn a_redirect_on_the_way_parts_them_too() {
        use Policy::{SameOrigin, UnsafeNone};
        let origin = Origin::Tuple {
            scheme: "https".to_owned(),
            host: "a.test".to_owned(),
            port: None,
        };
        let goes = |policy, by: Policy, to| {
            let from = Stands {
                policy,
                origin: origin.clone(),
                is_initial: true,
            };
            let way = SentOn {
                origin: origin.clone(),
                policy: by,
            };
            parts(&from, &[way], (to, &origin), false)
        };
        assert!(!goes(UnsafeNone, UnsafeNone, UnsafeNone));
        assert!(goes(UnsafeNone, SameOrigin, UnsafeNone));
        assert!(goes(SameOrigin, UnsafeNone, SameOrigin));
        assert!(!goes(SameOrigin, SameOrigin, SameOrigin));
    }

    #[test]
    fn a_frame_of_another_origin_opens_windows_alone() {
        let origin = |host: &str| Origin::Tuple {
            scheme: "https".to_owned(),
            host: host.to_owned(),
            port: None,
        };
        let opens = |policy, host| {
            let page = Stands {
                policy,
                origin: origin("a.test"),
                is_initial: false,
            };
            opens_alone(&page, &origin(host))
        };
        assert!(opens(Policy::SameOrigin, "b.test") && !opens(Policy::SameOrigin, "a.test"));
        for policy in [
            Policy::UnsafeNone,
            Policy::SameOriginAllowPopups,
            Policy::NoopenerAllowPopups,
        ] {
            assert!(!opens(policy, "b.test"));
        }
    }

    #[test]
    fn a_policy_parts_a_page_from_who_opens_it() {
        let of = |scheme: &str, all: &[(&str, &str)]| {
            let header = |(name, value): &(&str, &str)| Header {
                name: name.as_bytes().to_vec(),
                value: value.as_bytes().to_vec(),
            };
            let headers: Vec<Header> = all.iter().map(header).collect();
            let origin = Origin::Tuple {
                scheme: scheme.to_owned(),
                host: "a.test".to_owned(),
                port: None,
            };
            stated(&headers, &origin) != Policy::UnsafeNone
        };
        const NAME: &str = "cross-origin-opener-policy";
        for value in [
            "same-origin",
            "same-origin-allow-popups",
            "noopener-allow-popups",
            " same-origin ; report-to=\"x\"",
        ] {
            assert!(of("https", &[(NAME, value)]), "{value}");
            assert!(!of("http", &[(NAME, value)]), "{value}");
        }
        for value in ["unsafe-none", "restrict-properties", "Same-Origin", ""] {
            assert!(!of("https", &[(NAME, value)]), "{value}");
        }
        assert!(!of("https", &[]));
        assert!(!of(
            "https",
            &[(NAME, "same-origin"), (NAME, "same-origin")]
        ));
        let reports = "cross-origin-opener-policy-report-only";
        assert!(!of("https", &[(reports, "same-origin")]));
    }
}
