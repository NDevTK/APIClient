//! Chromium url/url_features.cc at 155.0.8059.84: the //url base::Features the host canonicalizer reads.

/// The features' states. Default is each feature's default state, which is what the canonicalizer runs with.
/// kUseIDNAContextJRules (enabled by default) is not a field: the UTS 46 binding always checks ContextJ.
#[derive(Clone, Copy, Debug, Default)]
pub struct UrlFeatures {
    /// kDisallowSpaceCharacterInURLHostParsing, disabled by default: a space in a special or opaque host fails
    /// canonicalization rather than being escaped.
    pub disallow_space_character_in_url_host_parsing: bool,
}
