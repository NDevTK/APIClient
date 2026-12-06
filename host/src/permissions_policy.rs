//! Permissions Policy §4.2's inherited policy as the zone records a child navigable's: the answer of §9.5 Create
//! a Permissions Policy for a navigable, which the instance holding the container element computes and states
//! on its `navigable.create` notice (core/permissions_policy/permissions_policy.c's
//! permissions_policy_serialize: `<feature>=Enabled|Disabled` pairs joined by `;`, or `null` for no container).
//! The zone floors that statement with its own record of the creating document's permissions policy, its
//! navigable's inherited policy and its response's declared policy, as it floors sandboxing flags, so an
//! instance can make its children stricter and never looser than the zone's record of the creator.
//!
//! Named residual. Not covered: §4.7's same origin-domain (the zone does not track `document.domain`) and CSP's
//! url-matches-expression for an allowlist's source expressions; the zone answers matches for every origin whose
//! answer either could change, which is looser than the standard. Next diff builds the expression match in the
//! zone. Its absence shows as a child holding a feature its creator's header limited to other origins, under an
//! instance that misstates §9.5.

use fetch_metadata::Origin;

/// §4.1's supported features, in core/permissions_policy/permissions_policy.h's PERMISSIONS_POLICY_FEATURES
/// order, which is the order the engine serializes them in.
pub const FEATURES: [&str; 4] = [
    "autoplay",
    "cross-origin-isolated",
    "focus-without-user-activation",
    "fullscreen",
];

/// The word a record states for a navigable with no container (PERMISSIONS_POLICY_SERIALIZED_NO_CONTAINER).
pub const NO_CONTAINER: &str = "null";

/// §4.2's inherited policy: each supported feature `Enabled` (true) or `Disabled`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InheritedPolicy {
    enabled: [bool; FEATURES.len()],
}

impl InheritedPolicy {
    /// §9.7 Define an inherited policy for feature in container at origin, step 1: "If container is null,
    /// return `Enabled`", so a top-level traversable's document inherits every feature.
    pub const TOP_LEVEL: InheritedPolicy = InheritedPolicy {
        enabled: [true; FEATURES.len()],
    };

    /// A container's record read back: None for `null` (no container); Err names what is not the engine's
    /// grammar. §4.3 gives an initialized policy a value for every supported feature, so a record missing one,
    /// stating one twice or naming one outside §4.1's set is refused, never defaulted.
    pub fn parse(text: &str) -> Result<Option<InheritedPolicy>, &'static str> {
        if text == NO_CONTAINER {
            return Ok(None);
        }
        let mut seen = [false; FEATURES.len()];
        let mut enabled = [false; FEATURES.len()];
        for pair in text.split(';') {
            let (name, value) = pair
                .split_once('=')
                .ok_or("a segment that is not a `<feature>=<value>` pair")?;
            let f = FEATURES
                .iter()
                .position(|t| *t == name)
                .ok_or("a feature outside §4.1's supported set")?;
            if seen[f] {
                return Err("one feature twice");
            }
            seen[f] = true;
            enabled[f] = match value {
                "Enabled" => true,
                "Disabled" => false,
                _ => return Err("a value that is neither `Enabled` nor `Disabled`"),
            };
        }
        if seen.contains(&false) {
            return Err("no value for a supported feature");
        }
        Ok(Some(InheritedPolicy { enabled }))
    }

    /// Each feature enabled in either policy: what a document may hold when the zone cannot tell which of two
    /// records is its own.
    pub fn either(self, other: InheritedPolicy) -> InheritedPolicy {
        let mut enabled = self.enabled;
        for (on, o) in enabled.iter_mut().zip(other.enabled) {
            *on |= o;
        }
        InheritedPolicy { enabled }
    }

    /// The record's text, in the engine's order.
    pub fn serialize(&self) -> String {
        FEATURES
            .iter()
            .zip(self.enabled)
            .map(|(f, on)| format!("{f}={}", if on { "Enabled" } else { "Disabled" }))
            .collect::<Vec<_>>()
            .join(";")
    }

    /// §9.7 steps 2 and 3 over the zone's record of the container document: a feature for which §9.8 Get feature
    /// value for origin answers `Disabled` at the container document's own origin or at `origin`, the child
    /// document's, is not given to the child, whatever the instance states; every other feature is the
    /// statement's.
    pub fn floored(
        self,
        container_document: &DocumentPolicy,
        container_origin: &Origin,
        origin: &Origin,
    ) -> InheritedPolicy {
        let mut enabled = self.enabled;
        for (f, on) in enabled.iter_mut().enumerate() {
            *on &= container_document.feature_value(f, container_origin)
                && container_document.feature_value(f, origin);
        }
        InheritedPolicy { enabled }
    }
}

/// §4.7's allowlist, as §9.2 Construct policy from dictionary and origin builds one from a header member.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Allowlist {
    /// The special value `*`.
    All,
    /// The struct: its self-origin, and its expressions (§9.2 has no src-origin for a header).
    Set {
        self_origin: Option<Origin>,
        expressions: Vec<String>,
    },
}

impl Allowlist {
    /// §4.7's "matches" for `origin`, looser than the standard where the zone cannot decide (the module's
    /// residual): a self-origin matches every tuple origin of its scheme and site, which `document.domain`
    /// could make same origin-domain with it, and a tuple origin matches any source expression.
    pub fn matches(&self, origin: &Origin) -> bool {
        let Allowlist::Set {
            self_origin,
            expressions,
        } = self
        else {
            return true;
        };
        if self_origin
            .as_ref()
            .is_some_and(|s| may_be_same_origin_domain(s, origin))
        {
            return true;
        }
        match origin {
            Origin::Opaque(_) => false,
            Origin::Tuple { .. } => !expressions.is_empty(),
        }
    }
}

/// Whether `a` and `b` are, or a `document.domain` write could make them, same origin-domain (HTML §7.1.1).
fn may_be_same_origin_domain(a: &Origin, b: &Origin) -> bool {
    match (a, b) {
        (
            Origin::Tuple {
                scheme: sa,
                host: ha,
                ..
            },
            Origin::Tuple {
                scheme: sb,
                host: hb,
                ..
            },
        ) => {
            let site = |h: &str| public_suffix::registrable_domain(h).unwrap_or(h).to_owned();
            a == b || (sa == sb && site(ha) == site(hb))
        }
        _ => a == b,
    }
}

/// §4.2's declared policy's declarations, for §4.1's supported features; a feature with none is absent.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DeclaredPolicy {
    declarations: [Option<Allowlist>; FEATURES.len()],
}

impl DeclaredPolicy {
    /// §9.1 Process response policy for a response whose header list is `headers`, of a document of `origin`,
    /// report-only false: Fetch §2.2.2's get a structured field value of `Permissions-Policy` as a dictionary
    /// (the values of every header of that name combined with ", "), an empty policy where there is none or it
    /// does not parse, else §9.2's construction over §4.1's supported features.
    pub fn from_response<'a>(
        headers: impl IntoIterator<Item = (&'a [u8], &'a [u8])>,
        origin: &Origin,
    ) -> DeclaredPolicy {
        let values: Vec<&[u8]> = headers
            .into_iter()
            .filter(|(n, _)| n.eq_ignore_ascii_case(b"permissions-policy"))
            .map(|(_, v)| v)
            .collect();
        if values.is_empty() {
            return DeclaredPolicy::default();
        }
        let combined = values.join(&b", "[..]);
        let Ok(dictionary) = sfv::Parser::new(&combined).parse::<sfv::Dictionary>() else {
            return DeclaredPolicy::default();
        };
        let mut declarations: [Option<Allowlist>; FEATURES.len()] = Default::default();
        for (name, value) in &dictionary {
            let Some(f) = FEATURES.iter().position(|t| *t == name.as_str()) else {
                continue;
            };
            declarations[f] = Some(construct_allowlist(value, origin));
        }
        DeclaredPolicy { declarations }
    }

    /// §9.8 step 3: None where the feature has no declaration, else whether its allowlist matches `origin`.
    fn allows(&self, f: usize, origin: &Origin) -> Option<bool> {
        self.declarations[f].as_ref().map(|a| a.matches(origin))
    }
}

/// §9.2 step 3's allowlist for one member's value.
fn construct_allowlist(value: &sfv::ListEntry, origin: &Origin) -> Allowlist {
    let token = |i: &sfv::Item, t: &str| i.bare_item.as_token().is_some_and(|k| k.as_str() == t);
    let items: &[sfv::Item] = match value {
        sfv::ListEntry::Item(i) => std::slice::from_ref(i),
        sfv::ListEntry::InnerList(l) => &l.items,
    };
    if items.iter().any(|i| token(i, "*")) {
        return Allowlist::All;
    }
    let mut self_origin = None;
    let mut expressions = Vec::new();
    for i in items {
        if token(i, "self") {
            self_origin = Some(origin.clone());
        } else if let (sfv::ListEntry::InnerList(_), Some(s)) = (value, i.bare_item.as_string()) {
            expressions.push(s.as_str().to_owned());
        }
    }
    Allowlist::Set {
        self_origin,
        expressions,
    }
}

/// A document's permissions policy (§4.2) as the zone records it: its navigable's inherited policy and its
/// response's declared policy.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DocumentPolicy {
    pub inherited: InheritedPolicy,
    pub declared: DeclaredPolicy,
}

impl DocumentPolicy {
    /// §9.8 Get feature value for origin, report-only false, for feature `f` at `origin`: `Disabled` (false)
    /// where the inherited policy disables it or a declaration does not match `origin`.
    pub fn feature_value(&self, f: usize, origin: &Origin) -> bool {
        self.inherited.enabled[f] && self.declared.allows(f, origin).unwrap_or(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// FEATURES and NO_CONTAINER are permissions_policy.h's, the header the engine serializes by.
    #[test]
    fn engine_grammar() {
        let s =
            include_str!("../../engine/host/browser/core/permissions_policy/permissions_policy.h");
        let list = &s[s
            .find("#define PERMISSIONS_POLICY_FEATURES(X)")
            .expect("permissions_policy.h declares PERMISSIONS_POLICY_FEATURES(X)")..];
        let list = &list[..list.find("\n\n").expect("the list ends at a blank line")];
        let tokens: Vec<&str> = list
            .split("X(")
            .skip(1)
            .map(|x| x.split('"').nth(1).expect("an entry's token is quoted"))
            .collect();
        assert_eq!(tokens, FEATURES, "permissions_policy.h's feature list");
        assert!(s.contains("#define PERMISSIONS_POLICY_SERIALIZED_NO_CONTAINER \"null\""));
    }

    #[test]
    fn records() {
        let all = "autoplay=Enabled;cross-origin-isolated=Enabled;focus-without-user-activation=Enabled;\
                   fullscreen=Enabled";
        assert_eq!(
            InheritedPolicy::parse(all),
            Ok(Some(InheritedPolicy::TOP_LEVEL))
        );
        assert_eq!(InheritedPolicy::TOP_LEVEL.serialize(), all);
        assert_eq!(InheritedPolicy::parse("null"), Ok(None));
        let reordered = "fullscreen=Disabled;autoplay=Enabled;focus-without-user-activation=Enabled;\
                         cross-origin-isolated=Disabled";
        let p = InheritedPolicy::parse(reordered).unwrap().unwrap();
        assert_eq!(
            p.serialize(),
            "autoplay=Enabled;cross-origin-isolated=Disabled;focus-without-user-activation=Enabled;\
             fullscreen=Disabled"
        );
        for bad in [
            "",
            "autoplay=Enabled",
            "autoplay=Enabled;autoplay=Enabled;cross-origin-isolated=Enabled;fullscreen=Enabled",
            "autoplay=enabled;cross-origin-isolated=Enabled;focus-without-user-activation=Enabled;\
             fullscreen=Enabled",
            "autoplay=Enabled;cross-origin-isolated=Enabled;focus-without-user-activation=Enabled;\
             fullscreen=Enabled;camera=Enabled",
            "autoplay;cross-origin-isolated=Enabled;focus-without-user-activation=Enabled;\
             fullscreen=Enabled",
        ] {
            assert!(InheritedPolicy::parse(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn floor() {
        let creator = InheritedPolicy::parse(
            "autoplay=Enabled;cross-origin-isolated=Disabled;focus-without-user-activation=Enabled;\
             fullscreen=Disabled",
        )
        .unwrap()
        .unwrap();
        let stated = InheritedPolicy::parse(
            "autoplay=Disabled;cross-origin-isolated=Enabled;focus-without-user-activation=Enabled;\
             fullscreen=Enabled",
        )
        .unwrap()
        .unwrap();
        let a = tuple("https", "a.test");
        let creator = DocumentPolicy {
            inherited: creator,
            declared: DeclaredPolicy::default(),
        };
        assert_eq!(
            stated.floored(&creator, &a, &a).serialize(),
            "autoplay=Disabled;cross-origin-isolated=Disabled;focus-without-user-activation=Enabled;\
             fullscreen=Disabled"
        );
        let top = DocumentPolicy {
            inherited: InheritedPolicy::TOP_LEVEL,
            declared: DeclaredPolicy::default(),
        };
        assert_eq!(stated.floored(&top, &a, &a), stated);
    }

    fn tuple(scheme: &str, host: &str) -> Origin {
        Origin::Tuple {
            scheme: scheme.to_owned(),
            host: host.to_owned(),
            port: None,
        }
    }

    fn declared(value: &str, origin: &Origin) -> DeclaredPolicy {
        DeclaredPolicy::from_response([(&b"Permissions-Policy"[..], value.as_bytes())], origin)
    }

    /// §9.1 and §9.2 over a header, and §4.7's matching of what they construct.
    #[test]
    fn header() {
        let a = tuple("https", "a.test");
        let sub = tuple("https", "www.a.test");
        let b = tuple("https", "b.test");
        let fullscreen = 3;
        let p = declared("fullscreen=()", &a);
        assert_eq!(p.allows(fullscreen, &a), Some(false));
        assert_eq!(p.allows(0, &a), None);
        let p = declared("fullscreen=self, autoplay=*", &a);
        assert_eq!(p.allows(fullscreen, &a), Some(true));
        assert_eq!(p.allows(fullscreen, &b), Some(false));
        assert_eq!(p.allows(fullscreen, &Origin::Opaque(7)), Some(false));
        // A same-site origin may be made same origin-domain by `document.domain`, which the zone does not see.
        assert_eq!(p.allows(fullscreen, &sub), Some(true));
        assert_eq!(p.allows(0, &b), Some(true));
        let p = declared("fullscreen=(self \"https://b.test\")", &a);
        assert_eq!(p.allows(fullscreen, &b), Some(true));
        assert_eq!(p.allows(fullscreen, &Origin::Opaque(7)), Some(false));
        // A bare string is no list, so §9.2 appends no expression from it.
        assert_eq!(
            declared("fullscreen=\"https://b.test\"", &a).allows(fullscreen, &b),
            Some(false)
        );
        assert_eq!(
            declared("fullscreen=(\"x\" *)", &a).allows(fullscreen, &b),
            Some(true)
        );
        // Several fields are one value; a value that does not parse is no policy; an unknown feature is skipped.
        let two = DeclaredPolicy::from_response(
            [
                (&b"permissions-policy"[..], &b"autoplay=()"[..]),
                (&b"Permissions-Policy"[..], &b"fullscreen=()"[..]),
            ],
            &a,
        );
        assert_eq!(two.allows(0, &a), Some(false));
        assert_eq!(two.allows(fullscreen, &a), Some(false));
        assert_eq!(declared("fullscreen=(", &a), DeclaredPolicy::default());
        assert_eq!(declared("camera=()", &a), DeclaredPolicy::default());
        assert_eq!(
            DeclaredPolicy::from_response([(&b"Content-Type"[..], &b"text/html"[..])], &a),
            DeclaredPolicy::default()
        );
    }

    /// §9.7 steps 2 and 3 read the container document's declared policy at both origins.
    #[test]
    fn declared_floor() {
        let a = tuple("https", "a.test");
        let b = tuple("https", "b.test");
        let creator = DocumentPolicy {
            inherited: InheritedPolicy::TOP_LEVEL,
            declared: declared("fullscreen=self, autoplay=()", &a),
        };
        let stated = InheritedPolicy::TOP_LEVEL;
        assert_eq!(
            stated.floored(&creator, &a, &a).serialize(),
            "autoplay=Disabled;cross-origin-isolated=Enabled;focus-without-user-activation=Enabled;\
             fullscreen=Enabled"
        );
        assert_eq!(
            stated.floored(&creator, &a, &b).serialize(),
            "autoplay=Disabled;cross-origin-isolated=Enabled;focus-without-user-activation=Enabled;\
             fullscreen=Disabled"
        );
    }
}
