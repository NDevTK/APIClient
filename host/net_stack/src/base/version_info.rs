//! version_info (Chromium components/version_info): the version of Chrome this stack follows.

use super::version::Version;

/// PRODUCT_VERSION of the followed Chrome build.
pub const PRODUCT_VERSION: &str = "159.0.8154.112";

/// GetVersion.
pub fn get_version() -> Version {
    Version::parse(PRODUCT_VERSION).expect("PRODUCT_VERSION is a valid version")
}
