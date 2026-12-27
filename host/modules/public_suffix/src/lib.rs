//! URL §3.2 Host miscellaneous: obtaining a domain's public suffix and registrable domain, as the trusted zone
//! answers them for sites and the cookie jar; and Chromium net/base/registry_controlled_domains/
//! registry_controlled_domain.cc at 159.0.8154.112's registry lookup, whose private and unknown filters the
//! certificate name check asks.
//!
//! The list is table.rs, which tools/pslgen.mjs writes from Chromium's rule map at the pinned tag (the
//! effective_tld_names.gperf that tld_cleanup derives from effective_tld_names.dat). The matching is registry_controlled_domain.cc's longest-rule lookup, where a wildcard rule's parent is
//! itself a public suffix. Rules are A-labels, and so is every domain a caller hands (URL §3.3 IDNA has run on it).

#[rustfmt::skip]
mod table;

use table::PSL_RULES;
pub use table::{PSL_SHA256, PSL_VERSION};

/// DomainRuleTag::kException's bit: `!rule`.
const EXCEPTION: u8 = 1;
/// DomainRuleTag::kWildcard's bit: `*.rule`.
const WILDCARD: u8 = 2;
/// DomainRuleTag::kPrivate's bit: the rule is in the list's PRIVATE section.
const PRIVATE: u8 = 4;

/// PrivateRegistryFilter: whether rules from the list's PRIVATE section count.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrivateRegistryFilter {
    ExcludePrivateRegistries,
    IncludePrivateRegistries,
}

/// UnknownRegistryFilter: whether a host matching no rule has its last label as its registry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnknownRegistryFilter {
    ExcludeUnknownRegistries,
    IncludeUnknownRegistries,
}

/// RegistryResult: the host's registry, empty when there is none or the host is itself one, in which case
/// is_registry_identifier is true.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RegistryResult<'a> {
    pub registry: &'a str,
    pub is_registry_identifier: bool,
}

/// The tags of the rule whose body is `suffix`, if any.
fn rule_tags(rules: &[(&str, u8)], suffix: &str) -> Option<u8> {
    rules
        .binary_search_by(|(body, _)| (*body).cmp(suffix))
        .ok()
        .map(|i| rules[i].1)
}

/// LookupSuffixInReversedSet: the longest suffix of `host` that starts at a label and is a rule, with its tags,
/// read right to left; a PRIVATE rule ends the search when private rules are excluded.
fn lookup_suffix<'a>(
    rules: &[(&str, u8)],
    include_private: bool,
    host: &'a str,
) -> Option<(&'a str, u8)> {
    let mut result = None;
    let starts = std::iter::once(0).chain(host.match_indices('.').map(|(i, _)| i + 1));
    let starts: Vec<usize> = starts.collect();
    for &at in starts.iter().rev() {
        let suffix = &host[at..];
        if let Some(tags) = rule_tags(rules, suffix) {
            if tags & PRIVATE != 0 && !include_private {
                break;
            }
            result = Some((suffix, tags));
        }
    }
    result
}

/// GetRegistryInTrimmedHost: `host` has no leading dots and no trailing dot.
fn registry_in_trimmed_host<'a>(
    rules: &[(&str, u8)],
    host: &'a str,
    unknown_filter: UnknownRegistryFilter,
    private_filter: PrivateRegistryFilter,
) -> RegistryResult<'a> {
    let none = RegistryResult {
        registry: "",
        is_registry_identifier: false,
    };
    let identifier = RegistryResult {
        registry: "",
        is_registry_identifier: true,
    };
    let include_private = private_filter == PrivateRegistryFilter::IncludePrivateRegistries;
    let Some((suffix, tags)) = lookup_suffix(rules, include_private, host) else {
        if unknown_filter == UnknownRegistryFilter::IncludeUnknownRegistries
            && let Some(last_dot) = host.rfind('.')
        {
            return RegistryResult {
                registry: &host[last_dot + 1..],
                is_registry_identifier: false,
            };
        }
        return none;
    };
    let length = suffix.len();
    // An exception overrides a wildcard when the host is an exact match; a wildcard wins over a subdomain.
    if tags & WILDCARD != 0 {
        if length == host.len() {
            return identifier;
        }
        assert!(length + 2 <= host.len() && host.as_bytes()[host.len() - length - 1] == b'.');
        return match host[..host.len() - length - 1].rfind('.') {
            None => identifier,
            Some(preceding_dot) => RegistryResult {
                registry: &host[preceding_dot + 1..],
                is_registry_identifier: false,
            },
        };
    }
    if tags & EXCEPTION != 0 {
        let first_dot = suffix
            .find('.')
            .expect("an exception rule names at least two labels");
        return RegistryResult {
            registry: &suffix[first_dot + 1..],
            is_registry_identifier: false,
        };
    }
    if length == host.len() {
        return identifier;
    }
    RegistryResult {
        registry: suffix,
        is_registry_identifier: false,
    }
}

/// GetRegistryImpl over `rules`: None for an empty host; leading dots are skipped, and a single trailing dot is
/// left out of the lookup and kept in the answered registry.
fn registry_impl<'a>(
    rules: &[(&str, u8)],
    host: &'a str,
    unknown_filter: UnknownRegistryFilter,
    private_filter: PrivateRegistryFilter,
) -> Option<RegistryResult<'a>> {
    if host.is_empty() {
        return None;
    }
    let Some(begin) = host.find(|c| c != '.') else {
        return Some(RegistryResult {
            registry: "",
            is_registry_identifier: false,
        });
    };
    let trimmed = &host[begin..];
    let trimmed = trimmed.strip_suffix('.').unwrap_or(trimmed);
    let output = registry_in_trimmed_host(rules, trimmed, unknown_filter, private_filter);
    if output.registry.is_empty() {
        return Some(output);
    }
    // The registry is a suffix of `trimmed`; the answered one runs to the end of `host`, trailing dot included.
    let offset = begin + (output.registry.as_ptr() as usize - trimmed.as_ptr() as usize);
    Some(RegistryResult {
        registry: &host[offset..],
        is_registry_identifier: false,
    })
}

/// GetCanonicalHostRegistry: the registry of `canon_host`, a host CanonicalizeHost leaves unchanged; None for an
/// empty host.
pub fn get_canonical_host_registry(
    canon_host: &str,
    unknown_filter: UnknownRegistryFilter,
    private_filter: PrivateRegistryFilter,
) -> Option<&str> {
    registry_impl(PSL_RULES, canon_host, unknown_filter, private_filter).map(|r| r.registry)
}

/// HostIsRegistryIdentifier: whether `canon_host`, a non-empty canonical host that is not an IP address, is
/// itself a registry.
pub fn host_is_registry_identifier(
    canon_host: &str,
    private_filter: PrivateRegistryFilter,
) -> bool {
    assert!(
        !canon_host.is_empty(),
        "HostIsRegistryIdentifier takes a non-empty host"
    );
    registry_impl(
        PSL_RULES,
        canon_host,
        UnknownRegistryFilter::ExcludeUnknownRegistries,
        private_filter,
    )
    .is_some_and(|r| r.is_registry_identifier)
}

/// Whether no letter of a host is upper-case, but for the digits of the escapes that GURL leaves in one: `*` is `%2A`.
fn is_canonical(domain: &str) -> bool {
    let bytes = domain.as_bytes();
    let is_escape = |at: usize| bytes[at.saturating_sub(2)..at].contains(&b'%');
    let is_one =
        |(at, byte): (usize, &u8)| byte.is_ascii() && (!byte.is_ascii_uppercase() || is_escape(at));
    !bytes.is_empty() && bytes.iter().enumerate().all(is_one)
}

/// URL §3.2's "obtain the public suffix" for a host that is a domain: a suffix of `domain`, its trailing dot
/// included when it has one. Every rule counts, and a domain matching no rule has its last label as its public
/// suffix (the list's prevailing rule `*`); a domain that is itself a registry, or has one label, is its own.
pub fn public_suffix(domain: &str) -> &str {
    debug_assert!(
        is_canonical(domain),
        "a domain reaching the Public Suffix List is a non-empty lower-case A-label string, and this is {domain:?}"
    );
    let registry = registry_impl(
        PSL_RULES,
        domain,
        UnknownRegistryFilter::IncludeUnknownRegistries,
        PrivateRegistryFilter::IncludePrivateRegistries,
    )
    .expect("a domain is not empty")
    .registry;
    if registry.is_empty() {
        domain
    } else {
        registry
    }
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
    fn table_is_sorted() {
        assert!(PSL_RULES.windows(2).all(|w| w[0].0 < w[1].0));
        assert!(
            PSL_RULES
                .iter()
                .all(|(_, tags)| tags & (EXCEPTION | WILDCARD) != EXCEPTION | WILDCARD)
        );
    }

    /// Hosts under rules of each kind: plain, wildcard, exception, private, and none.
    #[test]
    fn rows() {
        let rows: &[(&str, &str, Option<&str>)] = &[
            ("com", "com", None),
            ("example.com", "com", Some("example.com")),
            ("b.a%2Ab.test", "test", Some("a%2Ab.test")),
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

/// net/base/registry_controlled_domains/registry_controlled_domain_unittest.cc at 159.0.8154.112: the cases over
/// GetRegistry and GetCanonicalHostRegistry, HostIsRegistryIdentifier and the private filter, case for case. A
/// GURL case is asked of the host GURL parses from it. The cases over GetDomainAndRegistry, SameDomainOrHost,
/// HostHasRegistryControlledDomain and PermissiveGetHostRegistry need CanonicalizeHost, which this crate does not
/// have; the DAFSA cases test an encoding this table does not use.
#[cfg(test)]
mod registry_controlled_domain_unittest {
    use super::PrivateRegistryFilter::{ExcludePrivateRegistries, IncludePrivateRegistries};
    use super::UnknownRegistryFilter::{ExcludeUnknownRegistries, IncludeUnknownRegistries};
    use super::*;

    /// effective_tld_names_unittest1.gperf, sorted.
    const TEST1: &[(&str, u8)] = &[
        ("ac.jp", 0),
        ("b.c", 1),
        ("bar.baz.com", 0),
        ("bar.jp", 2),
        ("baz.bar.jp", 2),
        ("c", 2),
        ("er", 2),
        ("jp", 0),
        ("no", 0),
        ("pref.bar.jp", 1),
        ("priv.no", 4),
        ("private", 4),
        ("xn--fiqs8s", 0),
    ];

    fn registry(host: &str, unknown: UnknownRegistryFilter) -> Option<&str> {
        registry_impl(TEST1, host, unknown, ExcludePrivateRegistries).map(|r| r.registry)
    }

    fn registry_including_private(host: &str, unknown: UnknownRegistryFilter) -> Option<&str> {
        registry_impl(TEST1, host, unknown, IncludePrivateRegistries).map(|r| r.registry)
    }

    fn is_registry_identifier(host: &str, private_filter: PrivateRegistryFilter) -> bool {
        registry_impl(TEST1, host, ExcludeUnknownRegistries, private_filter)
            .expect("a non-empty host")
            .is_registry_identifier
    }

    #[test]
    fn test1_is_sorted() {
        assert!(TEST1.windows(2).all(|w| w[0].0 < w[1].0));
    }

    #[test]
    fn test_host_is_registry_identifier() {
        assert!(!is_registry_identifier("blah.jp", ExcludePrivateRegistries));
        assert!(!is_registry_identifier(
            ".blah.jp",
            IncludePrivateRegistries
        ));
        assert!(!is_registry_identifier(
            ".blah.jp.",
            IncludePrivateRegistries
        ));
        assert!(!is_registry_identifier("priv.no", ExcludePrivateRegistries));
        assert!(is_registry_identifier("priv.no", IncludePrivateRegistries));
        assert!(is_registry_identifier(
            ".priv.no.",
            IncludePrivateRegistries
        ));
        assert!(is_registry_identifier("jp", ExcludePrivateRegistries));
        assert!(is_registry_identifier("jp", IncludePrivateRegistries));
        assert!(is_registry_identifier(".jp", ExcludePrivateRegistries));
        assert!(is_registry_identifier(".jp", IncludePrivateRegistries));
        assert!(is_registry_identifier(".jp.", ExcludePrivateRegistries));
        assert!(is_registry_identifier(".jp.", IncludePrivateRegistries));
        assert!(is_registry_identifier(
            "blah.bar.jp",
            IncludePrivateRegistries
        ));
        assert!(!is_registry_identifier(
            "blah.blah.bar.jp",
            ExcludePrivateRegistries
        ));
    }

    #[test]
    fn test_get_registry() {
        let x = ExcludeUnknownRegistries;
        let i = IncludeUnknownRegistries;
        // The GURL half, by each URL's host.
        let gurl_cases: &[(&str, UnknownRegistryFilter, Option<&str>)] = &[
            ("a.baz.jp", x, Some("jp")),
            ("a.baz.jp.", x, Some("jp.")),
            ("ac.jp", x, Some("")),
            ("a.bar.jp", x, Some("")),
            ("bar.jp", x, Some("")),
            ("xbar.jp", x, Some("jp")),
            ("baz.bar.jp", x, Some("")),
            (".baz.bar.jp", x, Some("")),
            ("..baz.bar.jp", x, Some("")),
            ("foo..baz.bar.jp", x, Some(".baz.bar.jp")),
            ("xbaz.bar.jp", x, Some("")),
            ("x.xbaz.bar.jp", x, Some("xbaz.bar.jp")),
            ("a.b.baz.bar.jp", x, Some("b.baz.bar.jp")),
            ("baz.pref.bar.jp", x, Some("bar.jp")),
            ("z.baz.pref.bar.jp", x, Some("bar.jp")),
            ("p.ref.bar.jp", x, Some("ref.bar.jp")),
            ("xpref.bar.jp", x, Some("")),
            ("baz.xpref.bar.jp", x, Some("xpref.bar.jp")),
            ("baz..pref.bar.jp", x, Some("bar.jp")),
            ("a.b.bar.baz.com", x, Some("bar.baz.com")),
            ("a.d.c", x, Some("d.c")),
            (".a.d.c", x, Some("d.c")),
            ("..a.d.c", x, Some("d.c")),
            ("a.b.c", x, Some("c")),
            ("baz.com", x, Some("")),
            ("baz.com.", x, Some("")),
            ("baz.com", i, Some("com")),
            ("baz.com.", i, Some("com.")),
            // An empty URL, `http://` and a file URL have no host.
            ("", x, None),
            ("foo.com..", x, Some("")),
            ("...", x, Some("")),
            ("192.168.0.1", x, Some("")),
            ("localhost", x, Some("")),
            ("localhost", i, Some("")),
            ("localhost.", x, Some("")),
            ("localhost.", i, Some("")),
            // http:////Comment's host.
            ("comment", x, Some("")),
        ];
        for &(host, unknown, expected) in gurl_cases {
            assert_eq!(registry(host, unknown), expected, "{host:?}");
        }
        // The string half.
        let string_cases: &[(&str, UnknownRegistryFilter, Option<&str>)] = &[
            ("a.baz.jp", x, Some("jp")),
            ("a.baz.jp.", x, Some("jp.")),
            ("ac.jp", x, Some("")),
            ("a.bar.jp", x, Some("")),
            ("bar.jp", x, Some("")),
            ("baz.bar.jp", x, Some("")),
            ("a.b.baz.bar.jp", x, Some("b.baz.bar.jp")),
            ("baz.pref.bar.jp", x, Some("bar.jp")),
            ("a.b.bar.baz.com", x, Some("bar.baz.com")),
            ("a.d.c", x, Some("d.c")),
            (".a.d.c", x, Some("d.c")),
            ("..a.d.c", x, Some("d.c")),
            ("a.b.c", x, Some("c")),
            ("baz.com", x, Some("")),
            ("baz.com.", x, Some("")),
            ("baz.com", i, Some("com")),
            ("baz.com.", i, Some("com.")),
            ("", x, None),
            ("foo.com..", x, Some("")),
            ("..", x, Some("")),
            ("192.168.0.1", x, Some("")),
            ("localhost", x, Some("")),
            ("localhost", i, Some("")),
            ("localhost.", x, Some("")),
            ("localhost.", i, Some("")),
            ("foo.xn--fiqs8s", x, Some("xn--fiqs8s")),
        ];
        for &(host, unknown, expected) in string_cases {
            assert_eq!(registry(host, unknown), expected, "{host:?}");
        }
    }

    #[test]
    fn test_default_data() {
        let canonical = |host| {
            get_canonical_host_registry(host, ExcludeUnknownRegistries, ExcludePrivateRegistries)
        };
        assert_eq!(canonical("google.com"), Some("com"));
        assert_eq!(canonical("stanford.edu"), Some("edu"));
        assert_eq!(canonical("ustreas.gov"), Some("gov"));
        assert_eq!(canonical("icann.net"), Some("net"));
        assert_eq!(canonical("ferretcentral.org"), Some("org"));
        assert_eq!(canonical("nowhere.notavaliddomain"), Some(""));
        assert_eq!(
            get_canonical_host_registry(
                "nowhere.notavaliddomain",
                IncludeUnknownRegistries,
                ExcludePrivateRegistries
            ),
            Some("notavaliddomain")
        );
    }

    #[test]
    fn test_private_registry_handling() {
        let x = ExcludeUnknownRegistries;
        let i = IncludeUnknownRegistries;
        // Non-private registries.
        assert_eq!(registry("priv.no", x), Some("no"));
        assert_eq!(registry("foo.priv.no", x), Some("no"));
        assert_eq!(registry("foo.jp", x), Some("jp"));
        assert_eq!(registry("www.foo.jp", x), Some("jp"));
        assert_eq!(registry("private", x), Some(""));
        assert_eq!(registry("foo.private", x), Some(""));
        assert_eq!(registry("private", i), Some(""));
        assert_eq!(registry("foo.private", i), Some("private"));
        // Private registries.
        assert_eq!(registry_including_private("priv.no", x), Some(""));
        assert_eq!(
            registry_including_private("foo.priv.no", x),
            Some("priv.no")
        );
        assert_eq!(registry_including_private("foo.jp", x), Some("jp"));
        assert_eq!(registry_including_private("www.foo.jp", x), Some("jp"));
        assert_eq!(registry_including_private("private", x), Some(""));
        assert_eq!(
            registry_including_private("foo.private", x),
            Some("private")
        );
        assert_eq!(registry_including_private("private", i), Some(""));
        assert_eq!(
            registry_including_private("foo.private", i),
            Some("private")
        );
    }

    /// This port's own, over the compiled list: a PRIVATE rule counts only with INCLUDE_PRIVATE_REGISTRIES, and
    /// the private rule ends the search, so a longer rule beneath it is not reached either.
    #[test]
    fn compiled_private_rules() {
        let canonical = |host, private_filter| {
            get_canonical_host_registry(host, IncludeUnknownRegistries, private_filter)
        };
        assert_eq!(
            canonical("foo.appspot.com", ExcludePrivateRegistries),
            Some("com")
        );
        assert_eq!(
            canonical("foo.appspot.com", IncludePrivateRegistries),
            Some("appspot.com")
        );
        assert_eq!(
            canonical("a.b.compute.amazonaws.com", ExcludePrivateRegistries),
            Some("com")
        );
        assert_eq!(
            canonical("a.b.compute.amazonaws.com", IncludePrivateRegistries),
            Some("b.compute.amazonaws.com")
        );
        assert_eq!(
            canonical("www.example.co.uk", ExcludePrivateRegistries),
            Some("co.uk")
        );
        assert!(host_is_registry_identifier(
            "github.io",
            IncludePrivateRegistries
        ));
        assert!(!host_is_registry_identifier(
            "github.io",
            ExcludePrivateRegistries
        ));
    }
}
