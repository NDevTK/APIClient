//! Chromium url/url_features.cc at 159.0.8154.112: the //url base::Features the canonicalizers read, each at its
//! default state unless a test overrides it on its own thread, as base::test::ScopedFeatureList does for a
//! gtest.

use std::cell::Cell;

/// The features' states.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UrlFeatures {
    /// kDisallowSpaceCharacterInURLHostParsing, disabled by default: a space in a special or opaque host fails
    /// canonicalization rather than being escaped.
    pub disallow_space_character_in_url_host_parsing: bool,
    /// kUseIDNAContextJRules, enabled by default: UTS 46 processing checks the CONTEXTJ rules.
    pub use_idna_context_j_rules: bool,
    /// kNonSpecialLeadingSlashHandling, enabled by default: only `/` is a non-special URL path's leading slash.
    pub non_special_leading_slash_handling: bool,
    /// kPreservePercentEncodedDotInPath, enabled by default: a `%2e` that is not a dot segment keeps its escape.
    pub preserve_percent_encoded_dot_in_path: bool,
}

impl Default for UrlFeatures {
    fn default() -> Self {
        UrlFeatures {
            disallow_space_character_in_url_host_parsing: false,
            use_idna_context_j_rules: true,
            non_special_leading_slash_handling: true,
            preserve_percent_encoded_dot_in_path: true,
        }
    }
}

thread_local! {
    static FEATURES: Cell<UrlFeatures> = Cell::new(UrlFeatures::default());
}

fn features() -> UrlFeatures {
    FEATURES.with(Cell::get)
}

/// IsDisallowingSpaceCharacterInURLHostParsing.
pub fn is_disallowing_space_character_in_url_host_parsing() -> bool {
    features().disallow_space_character_in_url_host_parsing
}

/// IsUsingIDNAContextJRules.
pub fn is_using_idna_context_j_rules() -> bool {
    features().use_idna_context_j_rules
}

/// IsNonSpecialLeadingSlashHandlingEnabled.
pub fn is_non_special_leading_slash_handling_enabled() -> bool {
    features().non_special_leading_slash_handling
}

/// IsPreservingPercentEncodedDotInPath.
pub fn is_preserving_percent_encoded_dot_in_path() -> bool {
    features().preserve_percent_encoded_dot_in_path
}

/// The features this thread canonicalizes with replaced until the guard drops (base::test::ScopedFeatureList).
pub struct ScopedUrlFeatures {
    previous: UrlFeatures,
}

impl ScopedUrlFeatures {
    pub fn new(features: UrlFeatures) -> Self {
        ScopedUrlFeatures {
            previous: FEATURES.with(|f| f.replace(features)),
        }
    }
}

impl Drop for ScopedUrlFeatures {
    fn drop(&mut self) {
        FEATURES.with(|f| f.set(self.previous));
    }
}
