//! HTML §7.1.3 Cross-origin opener policies: whether a page that another site opens stays in reach of it.

use apiclient_net::Header;
use fetch_metadata::{Origin, potentially_trustworthy};

use crate::fetch::get;

/// Whether a document of this response and origin is in a browsing context group of its own once a page of another origin opened it, by
/// §7.1.3.1 "obtain an opener policy" and §7.1.3.2 "match opener policy values" with an opener that has none. Nobody has the window that
/// it is in then: no message is posted to it, and its window has no name, whatever one it was opened with (asked of Chrome 159, with each
/// of the values, as a header that only reports, with a parameter and twice).
///
/// Residual. Not covered: the policy of a redirect on the way, which parts the two as well. The next diff builds: the headers of each
/// response of a navigation in its outcome. Absence shows as: a finding by a message or a window's name on a page that is reached through
/// such a redirect, and that does nothing in Chrome.
pub fn is_apart(headers: &[Header], origin: &Origin) -> bool {
    const APART: [&[u8]; 3] = [
        b"same-origin",
        b"same-origin-allow-popups",
        b"noopener-allow-popups",
    ];
    let policy = get(headers, "Cross-Origin-Opener-Policy").unwrap_or_default();
    // RFC 9651 §3.3 Items: a token, which may have parameters behind it.
    let token = policy
        .split(|byte| *byte == b';')
        .next()
        .unwrap_or_default();
    potentially_trustworthy(origin) && APART.contains(&token.trim_ascii())
}

#[cfg(test)]
mod tests {
    use super::*;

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
            is_apart(&headers, &origin)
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
