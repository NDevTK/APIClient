//! Chromium net/base/registry_controlled_domains/registry_controlled_domain.cc at 159.0.8154.112: the questions
//! about a host's registry that take an uncanonicalized host, over the public_suffix module's lookup.

use public_suffix::{PrivateRegistryFilter, UnknownRegistryFilter, get_canonical_host_registry};

use super::url_util::canonicalize_host;
use crate::url::url_canon_ip::{CanonHostInfo, Family};

/// HostHasRegistryControlledDomain: whether `host` has a non-empty registry under the filters; an IP address
/// has none.
pub fn host_has_registry_controlled_domain(
    host: &[u8],
    unknown_filter: UnknownRegistryFilter,
    private_filter: PrivateRegistryFilter,
) -> bool {
    let mut host_info = CanonHostInfo::default();
    let canon_host = canonicalize_host(host, &mut host_info);
    let rcd = match host_info.family {
        Family::Ipv4 | Family::Ipv6 => return false,
        Family::Broken => {
            apiclient_check::dfail!(
                "PermissiveGetHostRegistry is not built: port DoPermissiveGetHostRegistry's per-label \
                 canonicalization for a host CanonicalizeHost refuses"
            );
            return false;
        }
        Family::Neutral => {
            let canon_host =
                std::str::from_utf8(&canon_host).expect("CanonicalizeHost writes ASCII");
            get_canonical_host_registry(canon_host, unknown_filter, private_filter)
        }
    };
    rcd.is_some_and(|registry| !registry.is_empty())
}
