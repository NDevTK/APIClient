//! Chromium net/base/registry_controlled_domains/registry_controlled_domain.cc at 159.0.8154.112: the questions
//! about a host's registry that take an uncanonicalized host, over the public_suffix module's lookup.

use public_suffix::{PrivateRegistryFilter, UnknownRegistryFilter, get_canonical_host_registry};

use super::url_util::canonicalize_host;

/// HostHasRegistryControlledDomain: whether `host` has a non-empty registry under the filters; an IP address
/// has none.
pub fn host_has_registry_controlled_domain(
    host: &[u8],
    unknown_filter: UnknownRegistryFilter,
    private_filter: PrivateRegistryFilter,
) -> bool {
    if host.is_empty() {
        return false;
    }
    let Some(host) = canonicalize_host(host) else {
        apiclient_check::dfail!(
            "PermissiveGetHostRegistry is not built: port DoPermissiveGetHostRegistry's per-label \
             canonicalization for a host CanonicalizeHost refuses"
        );
        return false;
    };
    if host.ip().is_some() {
        return false;
    }
    let host = host.to_string();
    let rcd = get_canonical_host_registry(&host, unknown_filter, private_filter);
    rcd.is_some_and(|registry| !registry.is_empty())
}
