//! Permissions Policy §4.2's inherited policy as the zone records a child navigable's: the answer of §9.5 Create
//! a Permissions Policy for a navigable, which the instance holding the container element computes and states
//! on its `navigable.create` notice (core/permissions_policy/permissions_policy.c's
//! permissions_policy_serialize: `<feature>=Enabled|Disabled` pairs joined by `;`, or `null` for no container).
//! The zone floors that statement with its own record of the creating document's navigable, as it floors
//! sandboxing flags, so an instance can make its children stricter and never looser than its own record.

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

    /// The record's text, in the engine's order.
    pub fn serialize(&self) -> String {
        FEATURES
            .iter()
            .zip(self.enabled)
            .map(|(f, on)| format!("{f}={}", if on { "Enabled" } else { "Disabled" }))
            .collect::<Vec<_>>()
            .join(";")
    }

    /// §9.7 steps 2 and 3 over the zone's record: each runs §9.8 Get feature value for origin on the container
    /// document's policy, whose step 2 returns `Disabled` wherever that policy's inherited policy is
    /// `Disabled`, at any origin. So a feature the creator's navigable was not given is not given to its child,
    /// whatever the instance states; every other feature is the statement's.
    pub fn floored(self, container_document: InheritedPolicy) -> InheritedPolicy {
        let mut enabled = self.enabled;
        for (on, floor) in enabled.iter_mut().zip(container_document.enabled) {
            *on &= floor;
        }
        InheritedPolicy { enabled }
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
        assert_eq!(
            stated.floored(creator).serialize(),
            "autoplay=Disabled;cross-origin-isolated=Disabled;focus-without-user-activation=Enabled;\
             fullscreen=Disabled"
        );
        assert_eq!(stated.floored(InheritedPolicy::TOP_LEVEL), stated);
    }
}
