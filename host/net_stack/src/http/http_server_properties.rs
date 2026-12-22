//! Chromium net/http/http_server_properties.cc at 159.0.8154.112: what the stack has learnt about servers, keyed
//! by server and NetworkAnonymizationKey: HTTP/2 support, alternative services and their brokenness, servers
//! requiring HTTP/1.1, network stats and QUIC server configs, with canonical-suffix sharing and QUIC hints. Not
//! ported: GetAlternativeServiceInfoAsValue (net-internals), the usage histogram and the NetLog.
//!
//! The state is a value: `fork` copies it, with its broken services' pending expirations, onto another world's
//! clock and task runner, so a forced world's writes stay in its copy (docs/net-stack-design.md §3).
//!
//! Named residual. Not covered: HttpServerPropertiesManager's persistence (PrefDelegate, OnPrefsLoaded,
//! MaybeQueueWriteProperties, WriteProperties), so no write is queued and IsInitialized is always true. Next
//! diff: the manager over the profile's stores, queued where Chrome's MaybeQueueWriteProperties is. Its absence
//! shows as an alternative service, a broken one or HTTP/2 support learnt in one session being unknown to the
//! next, where Chrome remembers it.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::{Rc, Weak};

use super::alternative_service::{
    AlternativeService, AlternativeServiceInfo, AlternativeServiceInfoVector,
};
use super::broken_alternative_services::{
    BrokenAlternativeService, BrokenAlternativeServiceList, BrokenAlternativeServices, Delegate,
    RecentlyBrokenAlternativeServices,
};
use crate::base::features;
use crate::base::host_port_pair::HostPortPair;
use crate::base::ip_address::IpAddress;
use crate::base::lru_cache::LruCache;
use crate::base::network_anonymization_key::NetworkAnonymizationKey;
use crate::base::privacy_mode::PrivacyMode;
use crate::base::single_thread_task_runner::{OnceClosure, SingleThreadTaskRunner};
use crate::base::string_number_conversions::string_to_int;
use crate::base::string_split::{SplitResult, WhitespaceHandling, split_string_piece};
use crate::base::time::{Clock, Time, TimeDelta};
use crate::base::url_util::{canonicalize_host, is_canonicalized_host_compliant};
use crate::quic::quic_context::default_supported_quic_versions;
use crate::quiche::quic::core::quic_bandwidth::QuicBandwidth;
use crate::quiche::quic::core::quic_server_id::QuicServerId;
use crate::quiche::quic::core::quic_versions::ParsedQuicVersion;
use crate::ssl::ssl_config::{NextProto, SslConfig};
use crate::url::scheme_host_port::SchemeHostPort;
use crate::url::url_canon_ip::CanonHostInfo;
use crate::url::url_constants::{HTTP_SCHEME, HTTPS_SCHEME, WS_SCHEME, WSS_SCHEME};

/// kMaxRecentlyBrokenAlternativeServiceEntries.
pub const MAX_RECENTLY_BROKEN_ALTERNATIVE_SERVICE_ENTRIES: usize = 200;
/// kDefaultMaxQuicServerEntries.
pub const DEFAULT_MAX_QUIC_SERVER_ENTRIES: usize = 5;
/// kMaxServerInfoEntries.
pub const MAX_SERVER_INFO_ENTRIES: usize = 500;
/// kMaxServersRequiringHttp11Entries.
pub const MAX_SERVERS_REQUIRING_HTTP11_ENTRIES: usize = 100;

/// The suffixes whose hosts share alternative services and QUIC server info with the suffix's last-set host.
const CANONICAL_SUFFIXES: [&str; 5] = [
    ".ggpht.com",
    ".c.youtube.com",
    ".googlevideo.com",
    ".googleusercontent.com",
    ".gvt1.com",
];

/// ServerNetworkStats: the smoothed RTT and bandwidth estimate a QUIC connection last measured.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ServerNetworkStats {
    pub srtt: TimeDelta,
    pub bandwidth_estimate: QuicBandwidth,
}

impl Default for ServerNetworkStats {
    fn default() -> Self {
        Self {
            srtt: TimeDelta::default(),
            bandwidth_estimate: QuicBandwidth::zero(),
        }
    }
}

/// ServerInfo: what is known about one server, each field absent until learnt.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ServerInfo {
    pub supports_spdy: Option<bool>,
    pub alternative_services: Option<AlternativeServiceInfoVector>,
    pub server_network_stats: Option<ServerNetworkStats>,
}

impl ServerInfo {
    pub fn empty(&self) -> bool {
        self.supports_spdy.is_none()
            && self.alternative_services.is_none()
            && self.server_network_stats.is_none()
    }
}

/// ServerInfoMapKey: a server, whose scheme is normalized (no ws or wss), and the key's NetworkAnonymizationKey,
/// empty unless keys are in use. Its order is the tuple's.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ServerInfoMapKey {
    pub server: SchemeHostPort,
    pub network_anonymization_key: NetworkAnonymizationKey,
}

impl ServerInfoMapKey {
    pub fn new(
        server: SchemeHostPort,
        network_anonymization_key: &NetworkAnonymizationKey,
        use_network_anonymization_key: bool,
    ) -> Self {
        debug_assert!(
            server.scheme() != WS_SCHEME && server.scheme() != WSS_SCHEME,
            "{server:?} is normalized before it keys server info"
        );
        Self {
            server,
            network_anonymization_key: if use_network_anonymization_key {
                network_anonymization_key.clone()
            } else {
                NetworkAnonymizationKey::default()
            },
        }
    }
}

/// ServerInfoMap: most recent first, at most kMaxServerInfoEntries.
pub type ServerInfoMap = LruCache<ServerInfoMapKey, ServerInfo>;

pub fn new_server_info_map() -> ServerInfoMap {
    LruCache::new(MAX_SERVER_INFO_ENTRIES)
}

/// QuicServerInfoMapKey. Its order is the tuple's.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct QuicServerInfoMapKey {
    pub server_id: QuicServerId,
    pub privacy_mode: PrivacyMode,
    pub network_anonymization_key: NetworkAnonymizationKey,
}

impl QuicServerInfoMapKey {
    pub fn new(
        server_id: QuicServerId,
        privacy_mode: PrivacyMode,
        network_anonymization_key: &NetworkAnonymizationKey,
        use_network_anonymization_key: bool,
    ) -> Self {
        Self {
            server_id,
            privacy_mode,
            network_anonymization_key: if use_network_anonymization_key {
                network_anonymization_key.clone()
            } else {
                NetworkAnonymizationKey::default()
            },
        }
    }
}

pub type QuicServerInfoMap = LruCache<QuicServerInfoMapKey, String>;

/// NormalizeSchemeHostPort: ws and wss share http's and https's properties.
fn normalize_scheme_host_port(scheme_host_port: &SchemeHostPort) -> SchemeHostPort {
    match scheme_host_port.scheme() {
        WSS_SCHEME => SchemeHostPort::new(
            HTTPS_SCHEME,
            scheme_host_port.host(),
            scheme_host_port.port(),
        ),
        WS_SCHEME => SchemeHostPort::new(
            HTTP_SCHEME,
            scheme_host_port.host(),
            scheme_host_port.port(),
        ),
        _ => scheme_host_port.clone(),
    }
}

fn debug_assert_normalized(server: &SchemeHostPort) {
    debug_assert!(
        server.scheme() != WS_SCHEME && server.scheme() != WSS_SCHEME,
        "{server:?} was normalized"
    );
}

/// GetCanonicalSuffix: the canonical suffix `host` ends with, ignoring ASCII case.
fn get_canonical_suffix(host: &str) -> Option<&'static str> {
    CANONICAL_SUFFIXES.into_iter().find(|suffix| {
        host.len() >= suffix.len()
            && host.as_bytes()[host.len() - suffix.len()..].eq_ignore_ascii_case(suffix.as_bytes())
    })
}

/// Everything but the clocks and the broken alternative services: a value a world forks.
#[derive(Clone)]
struct State {
    use_network_anonymization_key: bool,
    server_info_map: ServerInfoMap,
    /// servers_requiring_http_11_, an LRUCacheSet.
    servers_requiring_http_11: LruCache<ServerInfoMapKey, ()>,
    last_local_address_when_quic_worked: IpAddress,
    /// The QUIC hints' alternative services, by server.
    known_alternative_service_map: BTreeMap<SchemeHostPort, AlternativeService>,
    /// The wildcard hints', by port and then by suffix, which starts with a dot.
    wildcard_known_alternative_service_map: BTreeMap<u16, BTreeMap<String, AlternativeService>>,
    /// An https server without alternative services, a hint or a canonical host is offered QUIC at its own port.
    try_quic_by_default: bool,
    /// Each canonical suffix's server key to the last server under it given alternative services.
    canonical_alt_svc_map: BTreeMap<ServerInfoMapKey, SchemeHostPort>,
    quic_server_info_map: QuicServerInfoMap,
    /// Each canonical suffix's QUIC key to the most recently used server under it.
    canonical_server_info_map: BTreeMap<QuicServerInfoMapKey, QuicServerId>,
    max_server_configs_stored_in_properties: usize,
}

/// The key BrokenAlternativeServices knows a service by.
fn broken_service(
    alternative_service: &AlternativeService,
    network_anonymization_key: &NetworkAnonymizationKey,
    use_network_anonymization_key: bool,
) -> BrokenAlternativeService {
    BrokenAlternativeService::new(
        alternative_service.clone(),
        network_anonymization_key,
        use_network_anonymization_key,
    )
}

/// The info for `alternative_service`, a copy of `it` but for the service, which has its host substituted.
fn substituted_info(
    alternative_service: AlternativeService,
    it: &AlternativeServiceInfo,
) -> AlternativeServiceInfo {
    if alternative_service.protocol == Some(NextProto::Quic) {
        AlternativeServiceInfo::create_quic_alternative_service_info(
            alternative_service,
            it.expiration(),
            it.advertised_versions().to_vec(),
        )
    } else {
        AlternativeServiceInfo::create_http2_alternative_service_info(
            alternative_service,
            it.expiration(),
        )
    }
}

impl State {
    fn create_server_info_key(
        &self,
        server: &SchemeHostPort,
        network_anonymization_key: &NetworkAnonymizationKey,
    ) -> ServerInfoMapKey {
        ServerInfoMapKey::new(
            server.clone(),
            network_anonymization_key,
            self.use_network_anonymization_key,
        )
    }

    fn create_quic_server_info_key(
        &self,
        server_id: &QuicServerId,
        privacy_mode: PrivacyMode,
        network_anonymization_key: &NetworkAnonymizationKey,
    ) -> QuicServerInfoMapKey {
        QuicServerInfoMapKey::new(
            server_id.clone(),
            privacy_mode,
            network_anonymization_key,
            self.use_network_anonymization_key,
        )
    }

    fn is_alternative_service_broken(
        &self,
        broken: &BrokenAlternativeServices,
        alternative_service: &AlternativeService,
        network_anonymization_key: &NetworkAnonymizationKey,
    ) -> bool {
        broken.is_broken(&broken_service(
            alternative_service,
            network_anonymization_key,
            self.use_network_anonymization_key,
        ))
    }

    /// ServerInfoMap::GetOrPut.
    fn server_info_get_or_put(&mut self, key: &ServerInfoMapKey) -> &mut ServerInfo {
        if self.server_info_map.get(key).is_none() {
            self.server_info_map.put(key.clone(), ServerInfo::default());
        }
        self.server_info_map
            .peek_mut(key)
            .expect("an entry just got or put is in the map")
    }

    /// ServerInfoMap::EraseIfEmpty.
    fn server_info_erase_if_empty(&mut self, key: &ServerInfoMapKey) {
        if self
            .server_info_map
            .peek(key)
            .is_some_and(ServerInfo::empty)
        {
            self.server_info_map.erase(key);
        }
    }

    /// GetSupportsSpdy, for an http or https server.
    fn get_supports_spdy(
        &mut self,
        server: &SchemeHostPort,
        network_anonymization_key: &NetworkAnonymizationKey,
    ) -> bool {
        assert!(
            server.scheme() == HTTP_SCHEME || server.scheme() == HTTPS_SCHEME,
            "HTTP/2 support is asked of {server:?}"
        );
        if server.host().is_empty() {
            return false;
        }
        let key = self.create_server_info_key(server, network_anonymization_key);
        self.server_info_map
            .get(&key)
            .is_some_and(|info| info.supports_spdy.unwrap_or(false))
    }

    /// GetAlternativeServiceInfosInternal: the origin's unexpired alternative services, except an HTTP/2 one at
    /// the origin itself; else a QUIC hint's, or none when that is broken; else its canonical host's that are
    /// not broken, with the origin's host where they had none; else QUIC at the origin itself, when tried by
    /// default and not broken. Expired entries are dropped on the way, and a list left empty counts as none.
    fn get_alternative_service_infos_internal(
        &mut self,
        broken: &BrokenAlternativeServices,
        now: Time,
        origin: &SchemeHostPort,
        network_anonymization_key: &NetworkAnonymizationKey,
    ) -> AlternativeServiceInfoVector {
        debug_assert_normalized(origin);
        let mut valid_alternative_service_infos = AlternativeServiceInfoVector::new();
        let key = self.create_server_info_key(origin, network_anonymization_key);
        if let Some(server_info) = self.server_info_map.get(&key)
            && let Some(service_info) = server_info.alternative_services.as_mut()
        {
            let host_port_pair = HostPortPair::new(origin.host(), origin.port());
            service_info.retain(|it| {
                if it.expiration() < now {
                    return false;
                }
                let mut alternative_service = it.alternative_service().clone();
                if alternative_service.host.is_empty() {
                    alternative_service.host = origin.host().to_owned();
                }
                // An HTTP/2 alternative at the origin itself is the origin.
                if host_port_pair == alternative_service.get_host_port_pair()
                    && alternative_service.protocol == Some(NextProto::Http2)
                {
                    return true;
                }
                valid_alternative_service_infos.push(substituted_info(alternative_service, it));
                true
            });
            if service_info.is_empty() {
                server_info.alternative_services = None;
                self.server_info_erase_if_empty(&key);
            } else {
                return valid_alternative_service_infos;
            }
        }

        if let Some(mut known_alternative_service) = self.get_known_alt_svc_host(origin) {
            // The full host rather than a wildcard suffix.
            known_alternative_service.host = origin.host().to_owned();
            if known_alternative_service.protocol == Some(NextProto::Quic)
                && !self.is_alternative_service_broken(
                    broken,
                    &known_alternative_service,
                    network_anonymization_key,
                )
            {
                valid_alternative_service_infos.push(
                    AlternativeServiceInfo::create_quic_alternative_service_info(
                        known_alternative_service,
                        Time::MAX,
                        default_supported_quic_versions(),
                    ),
                );
            }
            return valid_alternative_service_infos;
        }

        if let Some(infos) = self.get_canonical_alternative_service_infos(
            broken,
            now,
            origin,
            network_anonymization_key,
        ) {
            return infos;
        }

        if self.try_quic_by_default
            && origin.scheme() == HTTPS_SCHEME
            && origin.port() != 0
            && !origin.host().is_empty()
        {
            let default_alternative_service =
                AlternativeService::new(Some(NextProto::Quic), origin.host(), origin.port());
            if !self.is_alternative_service_broken(
                broken,
                &default_alternative_service,
                network_anonymization_key,
            ) {
                valid_alternative_service_infos.push(
                    AlternativeServiceInfo::create_quic_alternative_service_info(
                        default_alternative_service,
                        Time::MAX,
                        default_supported_quic_versions(),
                    ),
                );
            }
        }
        valid_alternative_service_infos
    }

    /// The canonical host's part of GetAlternativeServiceInfosInternal: its unbroken alternative services for
    /// `origin`, or None when it has none that is unexpired.
    fn get_canonical_alternative_service_infos(
        &mut self,
        broken: &BrokenAlternativeServices,
        now: Time,
        origin: &SchemeHostPort,
        network_anonymization_key: &NetworkAnonymizationKey,
    ) -> Option<AlternativeServiceInfoVector> {
        let canonical_server = self
            .get_canonical_alt_svc_host(origin, network_anonymization_key)?
            .clone();
        let canonical_key =
            self.create_server_info_key(&canonical_server, network_anonymization_key);
        let use_network_anonymization_key = self.use_network_anonymization_key;
        let server_info = self.server_info_map.get(&canonical_key)?;
        let service_info = server_info.alternative_services.as_mut()?;
        let mut valid_alternative_service_infos = AlternativeServiceInfoVector::new();
        let is_broken = |alternative_service: &AlternativeService| {
            broken.is_broken(&broken_service(
                alternative_service,
                network_anonymization_key,
                use_network_anonymization_key,
            ))
        };
        service_info.retain(|it| {
            if it.expiration() < now {
                return false;
            }
            let mut alternative_service = it.alternative_service().clone();
            if alternative_service.host.is_empty() {
                alternative_service.host = canonical_server.host().to_owned();
                if is_broken(&alternative_service) {
                    return true;
                }
                alternative_service.host = origin.host().to_owned();
            } else if is_broken(&alternative_service) {
                return true;
            }
            valid_alternative_service_infos.push(substituted_info(alternative_service, it));
            true
        });
        if service_info.is_empty() {
            server_info.alternative_services = None;
            self.server_info_erase_if_empty(&canonical_key);
            return None;
        }
        Some(valid_alternative_service_infos)
    }

    /// SetAlternativeServicesInternal.
    fn set_alternative_services_internal(
        &mut self,
        broken: &BrokenAlternativeServices,
        now: Time,
        origin: &SchemeHostPort,
        network_anonymization_key: &NetworkAnonymizationKey,
        alternative_service_info_vector: &AlternativeServiceInfoVector,
    ) {
        debug_assert_normalized(origin);
        let key = self.create_server_info_key(origin, network_anonymization_key);
        if alternative_service_info_vector.is_empty() {
            self.remove_alt_svc_canonical_host(origin, network_anonymization_key);
            // Erasing does not make the entry the most recent.
            let Some(server_info) = self
                .server_info_map
                .peek_mut(&key)
                .filter(|info| info.alternative_services.is_some())
            else {
                return;
            };
            server_info.alternative_services = None;
            self.server_info_erase_if_empty(&key);
            return;
        }

        self.server_info_get_or_put(&key);
        let previously_no_alternative_services = !self.get_iterator_with_alternative_service_info(
            broken,
            origin,
            network_anonymization_key,
        );
        self.server_info_map
            .peek_mut(&key)
            .expect("the origin's entry was just put")
            .alternative_services = Some(alternative_service_info_vector.clone());
        // This read feeds Chrome's usage histogram, which is not ported; it changes the map's recency and drops
        // expired entries, so it is made.
        if previously_no_alternative_services {
            self.get_alternative_service_infos_internal(
                broken,
                now,
                origin,
                network_anonymization_key,
            );
        }

        // A host under a canonical suffix becomes the suffix's canonical host.
        if origin.scheme() == HTTPS_SCHEME
            && let Some(canonical_suffix) = get_canonical_suffix(origin.host())
        {
            let canonical_server =
                SchemeHostPort::new(HTTPS_SCHEME, canonical_suffix, origin.port());
            let canonical_key =
                self.create_server_info_key(&canonical_server, network_anonymization_key);
            self.canonical_alt_svc_map
                .insert(canonical_key, origin.clone());
        }
    }

    /// GetIteratorWithAlternativeServiceInfo, answering whether there is an entry: the server's own alternative
    /// services, or its canonical host's when one of them is not broken. A canonical host whose services are all
    /// broken stops being canonical.
    fn get_iterator_with_alternative_service_info(
        &mut self,
        broken: &BrokenAlternativeServices,
        server: &SchemeHostPort,
        network_anonymization_key: &NetworkAnonymizationKey,
    ) -> bool {
        let key = self.create_server_info_key(server, network_anonymization_key);
        if self
            .server_info_map
            .get(&key)
            .is_some_and(|info| info.alternative_services.is_some())
        {
            return true;
        }
        let Some(canonical_server) = self
            .get_canonical_alt_svc_host(server, network_anonymization_key)
            .cloned()
        else {
            return false;
        };
        let canonical_key =
            self.create_server_info_key(&canonical_server, network_anonymization_key);
        let Some(alternative_services) = self
            .server_info_map
            .get(&canonical_key)
            .and_then(|info| info.alternative_services.clone())
        else {
            return false;
        };
        for alternative_service_info in &alternative_services {
            let mut alternative_service = alternative_service_info.alternative_service().clone();
            if alternative_service.host.is_empty() {
                alternative_service.host = canonical_server.host().to_owned();
            }
            if !self.is_alternative_service_broken(
                broken,
                &alternative_service,
                network_anonymization_key,
            ) {
                return true;
            }
        }
        self.remove_alt_svc_canonical_host(&canonical_server, network_anonymization_key);
        false
    }

    /// GetKnownAltSvcHost: an https server's QUIC hint, exact or by the longest wildcard suffix it ends with.
    fn get_known_alt_svc_host(&self, server: &SchemeHostPort) -> Option<AlternativeService> {
        if server.scheme() != HTTPS_SCHEME {
            return None;
        }
        if let Some(known) = self.known_alternative_service_map.get(server) {
            return Some(known.clone());
        }
        let wildcards = self
            .wildcard_known_alternative_service_map
            .get(&server.port())?;
        let host = server.host();
        host.match_indices('.')
            .find_map(|(dot_pos, _)| wildcards.get(&host[dot_pos..]))
            .cloned()
    }

    /// GetCanonicalAltSvcHost: the canonical host of an https server under a canonical suffix, if one is set.
    fn get_canonical_alt_svc_host(
        &self,
        server: &SchemeHostPort,
        network_anonymization_key: &NetworkAnonymizationKey,
    ) -> Option<&SchemeHostPort> {
        if server.scheme() != HTTPS_SCHEME {
            return None;
        }
        let canonical_suffix = get_canonical_suffix(server.host())?;
        let canonical_server = SchemeHostPort::new(HTTPS_SCHEME, canonical_suffix, server.port());
        self.canonical_alt_svc_map
            .get(&self.create_server_info_key(&canonical_server, network_anonymization_key))
    }

    /// GetCanonicalServerInfoHost.
    fn get_canonical_server_info_host(&self, key: &QuicServerInfoMapKey) -> Option<&QuicServerId> {
        let canonical_suffix = get_canonical_suffix(key.server_id.host())?;
        let canonical_server_id = QuicServerId::new(canonical_suffix, key.server_id.port());
        self.canonical_server_info_map
            .get(&self.create_quic_server_info_key(
                &canonical_server_id,
                key.privacy_mode,
                &key.network_anonymization_key,
            ))
    }

    /// RemoveAltSvcCanonicalHost: the server's canonical suffix has no canonical host.
    fn remove_alt_svc_canonical_host(
        &mut self,
        server: &SchemeHostPort,
        network_anonymization_key: &NetworkAnonymizationKey,
    ) {
        if server.scheme() != HTTPS_SCHEME {
            return;
        }
        let Some(canonical_suffix) = get_canonical_suffix(server.host()) else {
            return;
        };
        let canonical_server = SchemeHostPort::new(HTTPS_SCHEME, canonical_suffix, server.port());
        let canonical_key =
            self.create_server_info_key(&canonical_server, network_anonymization_key);
        self.canonical_alt_svc_map.remove(&canonical_key);
    }

    /// UpdateCanonicalServerInfoMap: the key's server is its canonical suffix's most recent.
    fn update_canonical_server_info_map(&mut self, key: &QuicServerInfoMapKey) {
        let Some(suffix) = get_canonical_suffix(key.server_id.host()) else {
            return;
        };
        let canonical_server = QuicServerId::new(suffix, key.server_id.port());
        let canonical_key = self.create_quic_server_info_key(
            &canonical_server,
            key.privacy_mode,
            &key.network_anonymization_key,
        );
        self.canonical_server_info_map
            .insert(canonical_key, key.server_id.clone());
    }

    /// OnExpireBrokenAlternativeService: every occurrence of the service under the key is removed, and an
    /// origin left with none loses its list and its canonical-host role.
    fn on_expire_broken_alternative_service(
        &mut self,
        expired_alternative_service: &AlternativeService,
        network_anonymization_key: &NetworkAnonymizationKey,
    ) {
        let mut emptied = Vec::new();
        self.server_info_map.erase_if(|key, server_info| {
            if key.network_anonymization_key != *network_anonymization_key {
                return false;
            }
            let Some(service_info) = server_info.alternative_services.as_mut() else {
                return false;
            };
            service_info.retain(|it| {
                // An empty host is the key's.
                let mut alternative_service = it.alternative_service().clone();
                if alternative_service.host.is_empty() {
                    alternative_service.host = key.server.host().to_owned();
                }
                alternative_service != *expired_alternative_service
            });
            if !service_info.is_empty() {
                return false;
            }
            emptied.push(key.server.clone());
            server_info.alternative_services = None;
            server_info.empty()
        });
        for server in emptied {
            self.remove_alt_svc_canonical_host(&server, network_anonymization_key);
        }
    }

    /// ValidateAndMaybeAddQuicHint: a hint whose host is an IP address or a compliant host name (a wildcard's,
    /// a suffix starting with a dot) and whose ports are in 1..=65535.
    fn validate_and_maybe_add_quic_hint(
        &mut self,
        host: &str,
        port_string: &str,
        alternate_port_string: &str,
        is_suffix: bool,
    ) {
        let mut host_info = CanonHostInfo::default();
        let Ok(canon_host) = String::from_utf8(canonicalize_host(host.as_bytes(), &mut host_info))
        else {
            return;
        };
        if is_suffix {
            // A suffix starts with a dot, so "evil-example.com" does not match "example.com".
            if !canon_host.starts_with('.') {
                return;
            }
        } else if !host_info.is_ip_address()
            && !is_canonicalized_host_compliant(canon_host.as_bytes())
        {
            return;
        }
        let port_in_range = |s: &str| match string_to_int(s) {
            (port, true) => u16::try_from(port).ok().filter(|&port| port > 0),
            (_, false) => None,
        };
        let Some(port) = port_in_range(port_string) else {
            return;
        };
        let Some(alternate_port) = port_in_range(alternate_port_string) else {
            return;
        };
        self.set_known_quic_alternative_service(&canon_host, port, alternate_port, is_suffix);
    }

    /// SetKnownQuicAlternativeService.
    fn set_known_quic_alternative_service(
        &mut self,
        canon_host: &str,
        port: u16,
        alternate_port: u16,
        is_suffix: bool,
    ) {
        if !is_suffix {
            let quic_server = SchemeHostPort::new(HTTPS_SCHEME, canon_host, port);
            let alternative_service =
                AlternativeService::new(Some(NextProto::Quic), canon_host, alternate_port);
            self.known_alternative_service_map
                .insert(quic_server, alternative_service);
            return;
        }
        let alternative_service =
            AlternativeService::new(Some(NextProto::Quic), canon_host, alternate_port);
        self.wildcard_known_alternative_service_map
            .entry(port)
            .or_default()
            .insert(canon_host.to_owned(), alternative_service);
    }

    /// MaybeProcessQuicHints: "host,port,alternate_port" triples, then wildcard ".suffix,port,alternate_port"
    /// triples, each list taken only when it is a whole number of triples.
    fn maybe_process_quic_hints(&mut self) {
        if !features::configure_quic_hints_enabled() {
            return;
        }
        for (comma_separated, is_suffix) in [
            (features::quic_hint_host_port_pairs(), false),
            (features::wildcard_quic_hint_host_port_pairs(), true),
        ] {
            let split = split_string_piece(
                &comma_separated,
                ",",
                WhitespaceHandling::KeepWhitespace,
                SplitResult::WantAll,
            );
            if !split.is_empty() && split.len().is_multiple_of(3) {
                for hint in split.chunks_exact(3) {
                    self.validate_and_maybe_add_quic_hint(hint[0], hint[1], hint[2], is_suffix);
                }
            }
        }
    }
}

/// HttpServerPropertiesWriter: the writes a session makes of what it learnt, the HttpServerProperties methods
/// Chrome's SpdySession calls. The contract for the network process's implementation: each write returns in the
/// Reply of the send that learnt it, and the zone applies it to the sending world's properties
/// (docs/net-stack-design.md §3). A session's tests pass HttpServerProperties itself.
pub trait HttpServerPropertiesWriter {
    /// SetAlternativeServices.
    fn set_alternative_services(
        &self,
        origin: &SchemeHostPort,
        network_anonymization_key: &NetworkAnonymizationKey,
        alternative_service_info_vector: &AlternativeServiceInfoVector,
    );
    /// SetHTTP11Required.
    fn set_http11_required(
        &self,
        server: &SchemeHostPort,
        network_anonymization_key: &NetworkAnonymizationKey,
    );
}

impl HttpServerPropertiesWriter for HttpServerProperties {
    fn set_alternative_services(
        &self,
        origin: &SchemeHostPort,
        network_anonymization_key: &NetworkAnonymizationKey,
        alternative_service_info_vector: &AlternativeServiceInfoVector,
    ) {
        HttpServerProperties::set_alternative_services(
            self,
            origin,
            network_anonymization_key,
            alternative_service_info_vector,
        );
    }

    fn set_http11_required(
        &self,
        server: &SchemeHostPort,
        network_anonymization_key: &NetworkAnonymizationKey,
    ) {
        HttpServerProperties::set_http11_required(self, server, network_anonymization_key);
    }
}

/// The delegate BrokenAlternativeServices tells of expiries: the properties' state.
struct ExpiryDelegate {
    state: Weak<RefCell<State>>,
}

impl Delegate for ExpiryDelegate {
    fn on_expire_broken_alternative_service(
        &self,
        expired_alternative_service: &AlternativeService,
        network_anonymization_key: &NetworkAnonymizationKey,
    ) {
        self.state
            .upgrade()
            .expect("the properties outlive their broken alternative services")
            .borrow_mut()
            .on_expire_broken_alternative_service(
                expired_alternative_service,
                network_anonymization_key,
            );
    }
}

pub struct HttpServerProperties {
    state: Rc<RefCell<State>>,
    /// The wall clock alternative services expire by.
    clock: RefCell<Box<dyn Clock>>,
    /// The tick clock brokenness expires by, and where Clear's callback is posted.
    task_runner: Rc<SingleThreadTaskRunner>,
    broken_alternative_services: BrokenAlternativeServices,
    _expiry_delegate: Rc<dyn Delegate>,
}

impl HttpServerProperties {
    /// HttpServerProperties without a PrefDelegate: `clock` is the wall clock, `task_runner` the tick clock and
    /// where tasks run. Whether NetworkAnonymizationKeys key the properties is read now, and QUIC hints are
    /// processed now.
    pub fn new(clock: Box<dyn Clock>, task_runner: &Rc<SingleThreadTaskRunner>) -> Self {
        let mut state = State {
            use_network_anonymization_key: NetworkAnonymizationKey::is_partitioning_enabled(),
            server_info_map: new_server_info_map(),
            servers_requiring_http_11: LruCache::new(MAX_SERVERS_REQUIRING_HTTP11_ENTRIES),
            last_local_address_when_quic_worked: IpAddress::default(),
            known_alternative_service_map: BTreeMap::new(),
            wildcard_known_alternative_service_map: BTreeMap::new(),
            try_quic_by_default: false,
            canonical_alt_svc_map: BTreeMap::new(),
            quic_server_info_map: LruCache::new(DEFAULT_MAX_QUIC_SERVER_ENTRIES),
            canonical_server_info_map: BTreeMap::new(),
            max_server_configs_stored_in_properties: DEFAULT_MAX_QUIC_SERVER_ENTRIES,
        };
        state.maybe_process_quic_hints();
        let state = Rc::new(RefCell::new(state));
        let expiry_delegate: Rc<dyn Delegate> = Rc::new(ExpiryDelegate {
            state: Rc::downgrade(&state),
        });
        let broken_alternative_services = BrokenAlternativeServices::new(
            MAX_RECENTLY_BROKEN_ALTERNATIVE_SERVICE_ENTRIES,
            Rc::downgrade(&expiry_delegate),
            task_runner,
        );
        Self {
            state,
            clock: RefCell::new(clock),
            task_runner: task_runner.clone(),
            broken_alternative_services,
            _expiry_delegate: expiry_delegate,
        }
    }

    /// A copy for another world, on its own clock and task runner: the properties, the broken alternative
    /// services and their pending expirations. Neither copy's later writes reach the other.
    pub fn fork(&self, clock: Box<dyn Clock>, task_runner: &Rc<SingleThreadTaskRunner>) -> Self {
        let state = Rc::new(RefCell::new(self.state.borrow().clone()));
        let expiry_delegate: Rc<dyn Delegate> = Rc::new(ExpiryDelegate {
            state: Rc::downgrade(&state),
        });
        let broken_alternative_services = self
            .broken_alternative_services
            .fork(Rc::downgrade(&expiry_delegate), task_runner);
        Self {
            state,
            clock: RefCell::new(clock),
            task_runner: task_runner.clone(),
            broken_alternative_services,
            _expiry_delegate: expiry_delegate,
        }
    }

    fn now(&self) -> Time {
        self.clock.borrow_mut().now()
    }

    /// Clear: forgets every server's info, the broken alternative services, the canonical hosts, the last local
    /// address QUIC worked from and the QUIC server info; `callback` then runs as a posted task.
    pub fn clear(&self, callback: Option<OnceClosure>) {
        {
            let mut state = self.state.borrow_mut();
            state.server_info_map.clear();
            self.broken_alternative_services.clear();
            state.canonical_alt_svc_map.clear();
            state.last_local_address_when_quic_worked = IpAddress::default();
            state.quic_server_info_map.clear();
            state.canonical_server_info_map.clear();
        }
        if let Some(callback) = callback {
            self.task_runner.post_task(crate::from_here!(), callback);
        }
    }

    /// SupportsRequestPriority: an http or https server that speaks HTTP/2, or any server with a QUIC
    /// alternative.
    pub fn supports_request_priority(
        &self,
        server: &SchemeHostPort,
        network_anonymization_key: &NetworkAnonymizationKey,
    ) -> bool {
        if server.host().is_empty() {
            return false;
        }
        if (server.scheme() == HTTP_SCHEME || server.scheme() == HTTPS_SCHEME)
            && self.get_supports_spdy(server, network_anonymization_key)
        {
            return true;
        }
        self.get_alternative_service_infos(server, network_anonymization_key)
            .iter()
            .any(|info| info.alternative_service().protocol == Some(NextProto::Quic))
    }

    /// GetSupportsSpdy, for an http or https server.
    pub fn get_supports_spdy(
        &self,
        server: &SchemeHostPort,
        network_anonymization_key: &NetworkAnonymizationKey,
    ) -> bool {
        self.state
            .borrow_mut()
            .get_supports_spdy(server, network_anonymization_key)
    }

    /// SetSupportsSpdy, for an http or https server.
    pub fn set_supports_spdy(
        &self,
        server: &SchemeHostPort,
        network_anonymization_key: &NetworkAnonymizationKey,
        supports_spdy: bool,
    ) {
        assert!(
            server.scheme() == HTTP_SCHEME || server.scheme() == HTTPS_SCHEME,
            "HTTP/2 support is set for {server:?}"
        );
        if server.host().is_empty() {
            return;
        }
        let mut state = self.state.borrow_mut();
        let key = state.create_server_info_key(server, network_anonymization_key);
        state.server_info_get_or_put(&key).supports_spdy = Some(supports_spdy);
    }

    /// RequiresHTTP11.
    pub fn requires_http11(
        &self,
        server: &SchemeHostPort,
        network_anonymization_key: &NetworkAnonymizationKey,
    ) -> bool {
        let mut state = self.state.borrow_mut();
        if state.servers_requiring_http_11.size() == 0 {
            return false;
        }
        let server = normalize_scheme_host_port(server);
        if server.host().is_empty() {
            return false;
        }
        let key = state.create_server_info_key(&server, network_anonymization_key);
        state.servers_requiring_http_11.get(&key).is_some()
    }

    /// SetHTTP11Required: the server answered HTTP_1_1_REQUIRED. It is not persisted.
    pub fn set_http11_required(
        &self,
        server: &SchemeHostPort,
        network_anonymization_key: &NetworkAnonymizationKey,
    ) {
        let server = normalize_scheme_host_port(server);
        if server.host().is_empty() {
            return;
        }
        let mut state = self.state.borrow_mut();
        let key = state.create_server_info_key(&server, network_anonymization_key);
        state.servers_requiring_http_11.put(key, ());
    }

    /// MaybeForceHTTP11: a server that requires HTTP/1.1 is offered it alone.
    pub fn maybe_force_http11(
        &self,
        server: &SchemeHostPort,
        network_anonymization_key: &NetworkAnonymizationKey,
        ssl_config: &mut SslConfig,
    ) {
        if self.requires_http11(server, network_anonymization_key) {
            ssl_config.alpn_protos = vec![NextProto::Http11];
        }
    }

    /// GetAlternativeServiceInfos.
    pub fn get_alternative_service_infos(
        &self,
        origin: &SchemeHostPort,
        network_anonymization_key: &NetworkAnonymizationKey,
    ) -> AlternativeServiceInfoVector {
        let now = self.now();
        self.state
            .borrow_mut()
            .get_alternative_service_infos_internal(
                &self.broken_alternative_services,
                now,
                &normalize_scheme_host_port(origin),
                network_anonymization_key,
            )
    }

    /// SetKnownQuicAlternativeService: https servers at `port` whose host is `canon_host`, or ends with it when
    /// `is_suffix`, speak QUIC at `alternate_port`. A suffix starts with a dot, and the longest one matches.
    pub fn set_known_quic_alternative_service(
        &self,
        canon_host: &str,
        port: u16,
        alternate_port: u16,
        is_suffix: bool,
    ) {
        debug_assert!(
            !is_suffix || canon_host.starts_with('.'),
            "the suffix {canon_host} starts with a dot"
        );
        self.state.borrow_mut().set_known_quic_alternative_service(
            canon_host,
            port,
            alternate_port,
            is_suffix,
        );
    }

    /// SetTryQuicByDefault: whether an https server nothing is known of is offered QUIC at its own port.
    pub fn set_try_quic_by_default(&self, enable: bool) {
        self.state.borrow_mut().try_quic_by_default = enable;
    }

    /// SetHttp2AlternativeService: the origin's one alternative.
    pub fn set_http2_alternative_service(
        &self,
        origin: &SchemeHostPort,
        network_anonymization_key: &NetworkAnonymizationKey,
        alternative_service: &AlternativeService,
        expiration: Time,
    ) {
        debug_assert_eq!(alternative_service.protocol, Some(NextProto::Http2));
        self.set_alternative_services(
            origin,
            network_anonymization_key,
            &vec![
                AlternativeServiceInfo::create_http2_alternative_service_info(
                    alternative_service.clone(),
                    expiration,
                ),
            ],
        );
    }

    /// SetQuicAlternativeService: the origin's one alternative.
    pub fn set_quic_alternative_service(
        &self,
        origin: &SchemeHostPort,
        network_anonymization_key: &NetworkAnonymizationKey,
        alternative_service: &AlternativeService,
        expiration: Time,
        advertised_versions: &[ParsedQuicVersion],
    ) {
        debug_assert_eq!(alternative_service.protocol, Some(NextProto::Quic));
        self.set_alternative_services(
            origin,
            network_anonymization_key,
            &vec![
                AlternativeServiceInfo::create_quic_alternative_service_info(
                    alternative_service.clone(),
                    expiration,
                    advertised_versions.to_vec(),
                ),
            ],
        );
    }

    /// SetAlternativeServices: replaces the origin's alternatives; an empty vector clears them. Alternatives
    /// received over the network must have come over a connection whose certificate covers `origin` with no error,
    /// a bypassed one included; the caller ensures it.
    pub fn set_alternative_services(
        &self,
        origin: &SchemeHostPort,
        network_anonymization_key: &NetworkAnonymizationKey,
        alternative_service_info_vector: &AlternativeServiceInfoVector,
    ) {
        let now = self.now();
        self.state.borrow_mut().set_alternative_services_internal(
            &self.broken_alternative_services,
            now,
            &normalize_scheme_host_port(origin),
            network_anonymization_key,
            alternative_service_info_vector,
        );
    }

    fn broken_service(
        &self,
        alternative_service: &AlternativeService,
        network_anonymization_key: &NetworkAnonymizationKey,
    ) -> BrokenAlternativeService {
        broken_service(
            alternative_service,
            network_anonymization_key,
            self.state.borrow().use_network_anonymization_key,
        )
    }

    pub fn mark_alternative_service_broken(
        &self,
        alternative_service: &AlternativeService,
        network_anonymization_key: &NetworkAnonymizationKey,
    ) {
        self.broken_alternative_services
            .mark_broken(&self.broken_service(alternative_service, network_anonymization_key));
    }

    pub fn mark_alternative_service_broken_until_default_network_changes(
        &self,
        alternative_service: &AlternativeService,
        network_anonymization_key: &NetworkAnonymizationKey,
    ) {
        self.broken_alternative_services
            .mark_broken_until_default_network_changes(
                &self.broken_service(alternative_service, network_anonymization_key),
            );
    }

    pub fn mark_alternative_service_recently_broken(
        &self,
        alternative_service: &AlternativeService,
        network_anonymization_key: &NetworkAnonymizationKey,
    ) {
        self.broken_alternative_services.mark_recently_broken(
            &self.broken_service(alternative_service, network_anonymization_key),
        );
    }

    pub fn is_alternative_service_broken(
        &self,
        alternative_service: &AlternativeService,
        network_anonymization_key: &NetworkAnonymizationKey,
    ) -> bool {
        self.broken_alternative_services
            .is_broken(&self.broken_service(alternative_service, network_anonymization_key))
    }

    pub fn was_alternative_service_recently_broken(
        &self,
        alternative_service: &AlternativeService,
        network_anonymization_key: &NetworkAnonymizationKey,
    ) -> bool {
        self.broken_alternative_services.was_recently_broken(
            &self.broken_service(alternative_service, network_anonymization_key),
        )
    }

    pub fn confirm_alternative_service(
        &self,
        alternative_service: &AlternativeService,
        network_anonymization_key: &NetworkAnonymizationKey,
    ) {
        self.broken_alternative_services
            .confirm(&self.broken_service(alternative_service, network_anonymization_key));
    }

    pub fn on_default_network_changed(&self) {
        self.broken_alternative_services
            .on_default_network_changed();
    }

    pub fn was_last_local_address_when_quic_worked(&self, local_address: &IpAddress) -> bool {
        let state = self.state.borrow();
        !state.last_local_address_when_quic_worked.is_empty()
            && state.last_local_address_when_quic_worked == *local_address
    }

    pub fn has_last_local_address_when_quic_worked(&self) -> bool {
        !self
            .state
            .borrow()
            .last_local_address_when_quic_worked
            .is_empty()
    }

    pub fn set_last_local_address_when_quic_worked(
        &self,
        last_local_address_when_quic_worked: IpAddress,
    ) {
        debug_assert!(
            !last_local_address_when_quic_worked.is_empty(),
            "a local address QUIC worked from is an address"
        );
        self.state.borrow_mut().last_local_address_when_quic_worked =
            last_local_address_when_quic_worked;
    }

    pub fn clear_last_local_address_when_quic_worked(&self) {
        self.state.borrow_mut().last_local_address_when_quic_worked = IpAddress::default();
    }

    pub fn set_server_network_stats(
        &self,
        server: &SchemeHostPort,
        network_anonymization_key: &NetworkAnonymizationKey,
        stats: ServerNetworkStats,
    ) {
        let server = normalize_scheme_host_port(server);
        let mut state = self.state.borrow_mut();
        let key = state.create_server_info_key(&server, network_anonymization_key);
        state.server_info_get_or_put(&key).server_network_stats = Some(stats);
    }

    /// ClearServerNetworkStats: the entry is not made the most recent.
    pub fn clear_server_network_stats(
        &self,
        server: &SchemeHostPort,
        network_anonymization_key: &NetworkAnonymizationKey,
    ) {
        let server = normalize_scheme_host_port(server);
        let mut state = self.state.borrow_mut();
        let key = state.create_server_info_key(&server, network_anonymization_key);
        let Some(server_info) = state
            .server_info_map
            .peek_mut(&key)
            .filter(|info| info.server_network_stats.is_some())
        else {
            return;
        };
        server_info.server_network_stats = None;
        state.server_info_erase_if_empty(&key);
    }

    pub fn get_server_network_stats(
        &self,
        server: &SchemeHostPort,
        network_anonymization_key: &NetworkAnonymizationKey,
    ) -> Option<ServerNetworkStats> {
        let server = normalize_scheme_host_port(server);
        let mut state = self.state.borrow_mut();
        let key = state.create_server_info_key(&server, network_anonymization_key);
        state
            .server_info_map
            .get(&key)
            .and_then(|info| info.server_network_stats)
    }

    pub fn set_quic_server_info(
        &self,
        server_id: &QuicServerId,
        privacy_mode: PrivacyMode,
        network_anonymization_key: &NetworkAnonymizationKey,
        server_info: &str,
    ) {
        let mut state = self.state.borrow_mut();
        let key =
            state.create_quic_server_info_key(server_id, privacy_mode, network_anonymization_key);
        state
            .quic_server_info_map
            .put(key.clone(), server_info.to_owned());
        state.update_canonical_server_info_map(&key);
    }

    /// GetQuicServerInfo: the server's own info, made the most recent; else, without changing the recency, the
    /// info of its canonical suffix's most recent server.
    pub fn get_quic_server_info(
        &self,
        server_id: &QuicServerId,
        privacy_mode: PrivacyMode,
        network_anonymization_key: &NetworkAnonymizationKey,
    ) -> Option<String> {
        let mut state = self.state.borrow_mut();
        let key =
            state.create_quic_server_info_key(server_id, privacy_mode, network_anonymization_key);
        if let Some(server_info) = state.quic_server_info_map.get(&key).cloned() {
            // The canonical map names the most recent host.
            state.update_canonical_server_info_map(&key);
            return Some(server_info);
        }
        let canonical_server_id = state.get_canonical_server_info_host(&key)?.clone();
        let canonical_key = state.create_quic_server_info_key(
            &canonical_server_id,
            privacy_mode,
            network_anonymization_key,
        );
        state.quic_server_info_map.peek(&canonical_key).cloned()
    }

    /// quic_server_info_map: a copy, the most recent entry first.
    pub fn quic_server_info_map(&self) -> QuicServerInfoMap {
        self.state.borrow().quic_server_info_map.clone()
    }

    pub fn max_server_configs_stored_in_properties(&self) -> usize {
        self.state.borrow().max_server_configs_stored_in_properties
    }

    /// SetMaxServerConfigsStoredInProperties: the QUIC server info map is rebuilt at the new size, its most
    /// recent entries kept in their order, and the canonical map with it.
    pub fn set_max_server_configs_stored_in_properties(
        &self,
        max_server_configs_stored_in_properties: usize,
    ) {
        let mut state = self.state.borrow_mut();
        if state.max_server_configs_stored_in_properties == max_server_configs_stored_in_properties
        {
            return;
        }
        state.max_server_configs_stored_in_properties = max_server_configs_stored_in_properties;
        state
            .quic_server_info_map
            .shrink_to_size(max_server_configs_stored_in_properties);
        let mut temp_map = LruCache::new(max_server_configs_stored_in_properties);
        state.canonical_server_info_map.clear();
        let entries: Vec<(QuicServerInfoMapKey, String)> = state
            .quic_server_info_map
            .iter()
            .rev()
            .map(|(key, info)| (key.clone(), info.clone()))
            .collect();
        for (key, server_info) in entries {
            temp_map.put(key.clone(), server_info);
            state.update_canonical_server_info_map(&key);
        }
        state.quic_server_info_map.swap(&mut temp_map);
    }

    pub fn set_broken_alternative_services_delay_params(
        &self,
        initial_delay: Option<TimeDelta>,
        exponential_backoff_on_initial_delay: Option<bool>,
    ) {
        self.broken_alternative_services
            .set_delay_params(initial_delay, exponential_backoff_on_initial_delay);
    }

    /// IsInitialized: always, without a PrefDelegate to wait on.
    pub fn is_initialized(&self) -> bool {
        true
    }

    /// OnServerInfoLoaded: the loaded entries take the memory's place in the recency order, behind the
    /// memory's own entries, and a loaded field wins over a learnt one; then each https server under a canonical
    /// suffix becomes its canonical host unless the suffix's port-443 key has alternative services of its own.
    pub fn on_server_info_loaded(&self, mut server_info_map: ServerInfoMap) {
        let mut state = self.state.borrow_mut();
        if !state.use_network_anonymization_key {
            debug_assert!(
                server_info_map
                    .iter()
                    .all(|(key, _)| key.network_anonymization_key.is_empty()),
                "loaded server info has keys that are not in use"
            );
        }
        state.server_info_map.swap(&mut server_info_map);
        for (key, server_info) in server_info_map.iter().rev() {
            let Some(old_entry) = state.server_info_map.get(key) else {
                state.server_info_map.put(key.clone(), server_info.clone());
                continue;
            };
            if old_entry.supports_spdy.is_none() {
                old_entry.supports_spdy = server_info.supports_spdy;
            }
            if old_entry.alternative_services.is_none() {
                old_entry.alternative_services = server_info.alternative_services.clone();
            }
            if old_entry.server_network_stats.is_none() {
                old_entry.server_network_stats = server_info.server_network_stats;
            }
        }

        const CANONICAL_PORT: u16 = 443;
        let candidates: Vec<(ServerInfoMapKey, SchemeHostPort)> = state
            .server_info_map
            .iter()
            .filter(|(key, info)| {
                info.alternative_services.is_some() && key.server.scheme() == HTTPS_SCHEME
            })
            .filter_map(|(key, _)| {
                let canonical_suffix = get_canonical_suffix(key.server.host())?;
                let canonical_key = state.create_server_info_key(
                    &SchemeHostPort::new(HTTPS_SCHEME, canonical_suffix, CANONICAL_PORT),
                    &key.network_anonymization_key,
                );
                Some((canonical_key, key.server.clone()))
            })
            .collect();
        for (canonical_key, server) in candidates {
            if state.canonical_alt_svc_map.contains_key(&canonical_key)
                && state
                    .server_info_map
                    .peek(&canonical_key)
                    .is_some_and(|info| info.alternative_services.is_some())
            {
                continue;
            }
            state.canonical_alt_svc_map.insert(canonical_key, server);
        }
    }

    /// OnLastLocalAddressWhenQuicWorkedLoaded.
    pub fn on_last_local_address_when_quic_worked_loaded(
        &self,
        last_local_address_when_quic_worked: &IpAddress,
    ) {
        self.state.borrow_mut().last_local_address_when_quic_worked =
            last_local_address_when_quic_worked.clone();
    }

    /// OnQuicServerInfoMapLoaded: the loaded entries, then the memory's that they lack ahead of them, and the
    /// canonical map rebuilt.
    pub fn on_quic_server_info_map_loaded(&self, mut quic_server_info_map: QuicServerInfoMap) {
        let mut state = self.state.borrow_mut();
        debug_assert_eq!(
            quic_server_info_map.max_size(),
            state.quic_server_info_map.max_size(),
            "the loaded map has the properties' size"
        );
        state.quic_server_info_map.swap(&mut quic_server_info_map);
        for (key, server_info) in quic_server_info_map.iter().rev() {
            if state.quic_server_info_map.get(key).is_none() {
                state
                    .quic_server_info_map
                    .put(key.clone(), server_info.clone());
            }
        }
        state.canonical_server_info_map.clear();
        let keys: Vec<QuicServerInfoMapKey> = state
            .quic_server_info_map
            .iter()
            .rev()
            .map(|(key, _)| key.clone())
            .collect();
        for key in keys {
            state.update_canonical_server_info_map(&key);
        }
    }

    /// OnBrokenAndRecentlyBrokenAlternativeServicesLoaded.
    pub fn on_broken_and_recently_broken_alternative_services_loaded(
        &self,
        broken_alternative_service_list: BrokenAlternativeServiceList,
        recently_broken_alternative_services: RecentlyBrokenAlternativeServices,
    ) {
        self.broken_alternative_services
            .set_broken_and_recently_broken_alternative_services(
                broken_alternative_service_list,
                recently_broken_alternative_services,
            );
    }

    /// The server info map, the most recent first (server_info_map_for_testing).
    pub fn server_info_map(&self) -> Vec<(ServerInfoMapKey, ServerInfo)> {
        self.state
            .borrow()
            .server_info_map
            .iter()
            .map(|(key, info)| (key.clone(), info.clone()))
            .collect()
    }

    /// broken_alternative_services_for_testing.
    pub fn broken_alternative_services(&self) -> &BrokenAlternativeServices {
        &self.broken_alternative_services
    }

    /// GetCanonicalSuffixForTesting.
    pub fn get_canonical_suffix(host: &str) -> Option<&'static str> {
        get_canonical_suffix(host)
    }
}

#[cfg(test)]
impl HttpServerProperties {
    /// HttpServerPropertiesPeer::AddBrokenAlternativeServiceWithExpirationTime.
    pub(crate) fn add_broken_alternative_service_with_expiration_time(
        &self,
        alternative_service: &AlternativeService,
        when: crate::base::time::TimeTicks,
        network_anonymization_key: &NetworkAnonymizationKey,
    ) {
        self.broken_alternative_services
            .add_broken_alternative_service_with_expiration_time(
                &BrokenAlternativeService::new(
                    alternative_service.clone(),
                    network_anonymization_key,
                    true,
                ),
                when,
            );
    }

    /// HttpServerPropertiesPeer::ExpireBrokenAlternateProtocolMappings.
    pub(crate) fn expire_broken_alternate_protocol_mappings(&self) {
        self.broken_alternative_services
            .expire_broken_alternate_protocol_mappings();
    }
}
