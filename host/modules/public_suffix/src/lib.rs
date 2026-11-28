//! URL §3.2 Host miscellaneous: obtaining a domain's public suffix and registrable domain, as the trusted zone
//! answers them for sites and the cookie jar.
//!
//! The list and the matching are Chromium's, as the engine's core/url/public_suffix.c carries them: the list is
//! table.rs, which engine/pslgen.mjs writes from the same pinned effective_tld_names.dat as the engine's table;
//! the matching is registry_controlled_domain.cc's longest-entry lookup, where a wildcard rule's parent is itself
//! a public suffix. Rules are A-labels, and so is every domain a caller hands (URL §3.3 IDNA has run on it).

mod table;

use table::{PSL_EXCEPTION, PSL_NORMAL, PSL_WILDCARD};
pub use table::{PSL_SHA256, PSL_VERSION};

fn has(rules: &[&str], s: &str) -> bool {
    rules.binary_search(&s).is_ok()
}

/// URL §3.2's "obtain the public suffix" for a host that is a domain: a suffix of `domain`, its trailing dot
/// included when it has one. A domain matching no rule is its own last label (the list's prevailing rule `*`).
pub fn public_suffix(domain: &str) -> &str {
    debug_assert!(
        !domain.is_empty()
            && !domain
                .bytes()
                .any(|b| b.is_ascii_uppercase() || !b.is_ascii()),
        "a domain reaching the Public Suffix List is a non-empty lower-case A-label string, and this is {domain:?}"
    );
    let core = domain.strip_suffix('.').unwrap_or(domain);
    // Each label start, leftmost first; the leftmost entry that matches is the longest.
    let starts: Vec<usize> = std::iter::once(0)
        .chain(core.match_indices('.').map(|(i, _)| i + 1))
        .collect();
    for (k, &at) in starts.iter().enumerate() {
        let s = &core[at..];
        let (normal, wildcard, exception) = (
            has(PSL_NORMAL, s),
            has(PSL_WILDCARD, s),
            has(PSL_EXCEPTION, s),
        );
        if wildcard {
            // A host that is the wildcard's body is itself a public suffix; otherwise the label before joins it.
            return &domain[if k == 0 { 0 } else { starts[k - 1] }..];
        }
        if exception {
            let next = starts.get(k + 1).copied();
            debug_assert!(
                next.is_some(),
                "an exception rule matched {domain:?}'s last label, and an exception names at least two labels"
            );
            return &domain[next.unwrap_or(at)..];
        }
        if normal {
            return &domain[at..];
        }
    }
    &domain[*starts.last().expect("a domain has a first label")..]
}

/// Whether `domain` is its own public suffix: RFC 6265bis-22 §5.7 Storage Model step 9 and §5.8.3 Retrieval
/// Algorithm step 3 ask it of a cookie's domain.
pub fn is_public_suffix(domain: &str) -> bool {
    public_suffix(domain) == domain
}

/// URL §3.2's "obtain the registrable domain": the public suffix and the label before it, or None when the
/// domain is its own public suffix.
pub fn registrable_domain(domain: &str) -> Option<&str> {
    let suffix = public_suffix(domain);
    if suffix == domain {
        return None;
    }
    let head = &domain[..domain.len() - suffix.len() - 1];
    Some(&domain[head.rfind('.').map_or(0, |i| i + 1)..])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tables_are_sorted() {
        for rules in [PSL_NORMAL, PSL_WILDCARD, PSL_EXCEPTION] {
            assert!(rules.windows(2).all(|w| w[0] < w[1]));
        }
    }

    /// The hosts public_suffix.c's header names, each answered as engine/psl.mjs answers it over the same list.
    #[test]
    fn rows() {
        let rows: &[(&str, &str, Option<&str>)] = &[
            ("com", "com", None),
            ("example.com", "com", Some("example.com")),
            ("www.example.com.", "com.", Some("example.com.")),
            ("user.github.io", "github.io", Some("user.github.io")),
            ("github.io", "github.io", None),
            ("ck", "ck", None),
            ("foo.ck", "foo.ck", None),
            ("a.foo.ck", "foo.ck", Some("a.foo.ck")),
            ("www.ck", "ck", Some("www.ck")),
            ("a.www.ck", "ck", Some("www.ck")),
            ("x.compute.amazonaws.com", "x.compute.amazonaws.com", None),
            ("localhost", "localhost", None),
            ("intranet.invalid", "invalid", Some("intranet.invalid")),
        ];
        for &(host, suffix, registrable) in rows {
            assert_eq!(
                (public_suffix(host), registrable_domain(host)),
                (suffix, registrable),
                "{host}"
            );
        }
    }
}
