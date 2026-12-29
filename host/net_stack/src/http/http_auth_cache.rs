//! Chromium net/http/http_auth_cache.cc at 159.0.8154.112: the credentials a profile has used, per challenger,
//! target, realm and scheme, with the paths each protects (RFC 7617 §2.2 Reusing Credentials: a path at or
//! below one the credentials were accepted on is in their protection space), so a request can send them before
//! being challenged. A server's entries may be keyed by the network anonymization key; a proxy's never are.
//!
//! Named residual. Not covered: ClearEntriesAddedBetween, which browsing-data removal calls, and the entries'
//! creation times it reads. Next diff: with the profile's stores and the person's clearing of them. Absence shows as clearing a time range of browsing data
//! leaving the HTTP authentication entries made in it.

use std::collections::VecDeque;

use super::http_auth::{Scheme, Target};
use crate::base::auth::AuthCredentials;
use crate::base::network_anonymization_key::NetworkAnonymizationKey;
use crate::base::scheme_host_port::SchemeHostPort;
use crate::base::time::{Clock, TimeTicks};

/// kMaxNumPathsPerRealmEntry.
pub const K_MAX_NUM_PATHS_PER_REALM_ENTRY: usize = 10;
/// kMaxNumRealmEntries.
pub const K_MAX_NUM_REALM_ENTRIES: usize = 20;

/// GetParentDirectory: `path` up to and including its last `/`; "" (a proxy's path) stays "".
fn get_parent_directory(path: &str) -> &str {
    match path.rfind('/') {
        Some(last_slash) => &path[..=last_slash],
        None => {
            debug_assert!(path.is_empty(), "only a proxy's path has no slash");
            path
        }
    }
}

/// IsEnclosingPath: `container` (a directory) encloses `path`; the empty path encloses only itself.
fn is_enclosing_path(container: &str, path: &str) -> bool {
    debug_assert!(
        container.is_empty() || container.ends_with('/'),
        "{container:?} is a directory"
    );
    (container.is_empty() && path.is_empty())
        || (!container.is_empty() && path.starts_with(container))
}

/// CheckSchemeHostPortIsValid.
fn check_scheme_host_port_is_valid(scheme_host_port: &SchemeHostPort) {
    debug_assert!(scheme_host_port.is_valid());
    debug_assert!(
        matches!(scheme_host_port.scheme(), "http" | "https" | "ws" | "wss"),
        "{scheme_host_port:?} is an HTTP or WebSocket challenger"
    );
}

/// CheckPathIsValid.
fn check_path_is_valid(path: &str) {
    debug_assert!(
        path.is_empty() || path.starts_with('/'),
        "{path:?} is absolute or a proxy's"
    );
}

/// HttpAuthCache::Entry: one realm's credentials at one challenger, and the directories they protect, most
/// recently used first.
#[derive(Clone, Debug, Default)]
pub struct Entry {
    scheme_host_port: SchemeHostPort,
    realm: String,
    scheme: Option<Scheme>,
    auth_challenge: Vec<u8>,
    credentials: AuthCredentials,
    nonce_count: i32,
    paths: VecDeque<String>,
    creation_time_ticks: TimeTicks,
    last_use_time_ticks: TimeTicks,
}

impl Entry {
    pub fn scheme_host_port(&self) -> &SchemeHostPort {
        &self.scheme_host_port
    }

    pub fn realm(&self) -> &str {
        &self.realm
    }

    pub fn scheme(&self) -> Scheme {
        self.scheme.expect("an added entry has its scheme")
    }

    /// The challenge the credentials last answered, from which a preemptive handler is made.
    pub fn auth_challenge(&self) -> &[u8] {
        &self.auth_challenge
    }

    pub fn credentials(&self) -> &AuthCredentials {
        &self.credentials
    }

    /// IncrementNonceCount: the next Digest nonce count.
    pub fn increment_nonce_count(&mut self) -> i32 {
        self.nonce_count += 1;
        self.nonce_count
    }

    pub fn creation_time_ticks(&self) -> TimeTicks {
        self.creation_time_ticks
    }

    pub fn paths(&self) -> &VecDeque<String> {
        &self.paths
    }

    /// UpdateStaleChallenge: a stale nonce's fresh challenge restarts the nonce count.
    fn update_stale_challenge(&mut self, auth_challenge: &[u8]) {
        self.auth_challenge = auth_challenge.to_vec();
        self.nonce_count = 1;
    }

    /// IsEqualForTesting: the same challenger, realm, scheme, challenge, credentials and set of paths.
    pub fn is_equal_for_testing(&self, other: &Entry) -> bool {
        let set = |e: &Entry| {
            let mut paths: Vec<String> = e.paths.iter().cloned().collect();
            paths.sort();
            paths.dedup();
            paths
        };
        self.scheme_host_port == other.scheme_host_port
            && self.realm == other.realm
            && self.scheme == other.scheme
            && self.auth_challenge == other.auth_challenge
            && self.credentials.equals(&other.credentials)
            && set(self) == set(other)
    }

    /// AddPath: `path`'s directory, unless a directory already held encloses it; directories it encloses are
    /// dropped, and past kMaxNumPathsPerRealmEntry the least recently used goes.
    pub fn add_path(&mut self, path: &str) {
        let parent_dir = get_parent_directory(path).to_owned();
        if self.has_enclosing_path(&parent_dir).is_none() {
            self.paths.retain(|x| !is_enclosing_path(&parent_dir, x));
            if self.paths.len() >= K_MAX_NUM_PATHS_PER_REALM_ENTRY {
                self.paths.pop_back();
            }
            self.paths.push_front(parent_dir);
        }
    }

    /// HasEnclosingPath: the length of a held directory enclosing `dir`, which moves one place towards the
    /// front as it is used.
    fn has_enclosing_path(&mut self, dir: &str) -> Option<usize> {
        debug_assert_eq!(get_parent_directory(dir), dir, "{dir:?} is a directory");
        let i = self.paths.iter().position(|p| is_enclosing_path(p, dir))?;
        let len = self.paths[i].len();
        if i > 0 {
            self.paths.swap(i, i - 1);
        }
        Some(len)
    }
}

/// EntryMapKey: a server's entries are keyed by the network anonymization key only while the cache keys them
/// so; a proxy's never are.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct EntryMapKey {
    scheme_host_port: SchemeHostPort,
    target: Target,
    network_anonymization_key: NetworkAnonymizationKey,
}

impl EntryMapKey {
    fn new(
        scheme_host_port: &SchemeHostPort,
        target: Target,
        network_anonymization_key: &NetworkAnonymizationKey,
        key_server_entries_by_network_anonymization_key: bool,
    ) -> Self {
        Self {
            scheme_host_port: scheme_host_port.clone(),
            target,
            network_anonymization_key: if target == Target::Server
                && key_server_entries_by_network_anonymization_key
            {
                network_anonymization_key.clone()
            } else {
                NetworkAnonymizationKey::default()
            },
        }
    }
}

/// HttpAuthCache. Entries are kept as Chrome's std::multimap keeps them: ordered by key, and in insertion order
/// among equal keys.
pub struct HttpAuthCache {
    key_server_entries_by_network_anonymization_key: bool,
    entries: Vec<(EntryMapKey, Entry)>,
    clock: Box<dyn Clock>,
}

impl HttpAuthCache {
    /// A cache reading `clock`'s ticks, which the zone supplies, for its LRU order.
    pub fn new(
        key_server_entries_by_network_anonymization_key: bool,
        clock: Box<dyn Clock>,
    ) -> Self {
        Self {
            key_server_entries_by_network_anonymization_key,
            entries: Vec::new(),
            clock,
        }
    }

    pub fn key_server_entries_by_network_anonymization_key(&self) -> bool {
        self.key_server_entries_by_network_anonymization_key
    }

    /// SetKeyServerEntriesByNetworkAnonymizationKey: changing the keying drops every server entry.
    pub fn set_key_server_entries_by_network_anonymization_key(&mut self, key: bool) {
        if self.key_server_entries_by_network_anonymization_key == key {
            return;
        }
        self.key_server_entries_by_network_anonymization_key = key;
        self.entries.retain(|(k, _)| k.target != Target::Server);
    }

    fn key(
        &self,
        scheme_host_port: &SchemeHostPort,
        target: Target,
        network_anonymization_key: &NetworkAnonymizationKey,
    ) -> EntryMapKey {
        EntryMapKey::new(
            scheme_host_port,
            target,
            network_anonymization_key,
            self.key_server_entries_by_network_anonymization_key,
        )
    }

    /// LookupEntryIt: the index of the realm's entry for `scheme`, its last use stamped.
    fn lookup_entry_it(
        &mut self,
        scheme_host_port: &SchemeHostPort,
        target: Target,
        realm: &str,
        scheme: Scheme,
        network_anonymization_key: &NetworkAnonymizationKey,
    ) -> Option<usize> {
        check_scheme_host_port_is_valid(scheme_host_port);
        let key = self.key(scheme_host_port, target, network_anonymization_key);
        let i = self.entries.iter().position(|(k, entry)| {
            *k == key && entry.scheme == Some(scheme) && entry.realm == realm
        })?;
        debug_assert_eq!(self.entries[i].1.scheme_host_port, *scheme_host_port);
        self.entries[i].1.last_use_time_ticks = self.clock.now_ticks();
        Some(i)
    }

    /// Lookup: the entry for the realm and scheme at the challenger.
    pub fn lookup(
        &mut self,
        scheme_host_port: &SchemeHostPort,
        target: Target,
        realm: &str,
        scheme: Scheme,
        network_anonymization_key: &NetworkAnonymizationKey,
    ) -> Option<&mut Entry> {
        let i = self.lookup_entry_it(
            scheme_host_port,
            target,
            realm,
            scheme,
            network_anonymization_key,
        )?;
        Some(&mut self.entries[i].1)
    }

    /// LookupByPath: the entry whose protection space holds `path` with the longest enclosing directory (RFC 2617
    /// §2: every path at or below the last directory of a request's path is in its space). A proxy's path is "".
    pub fn lookup_by_path(
        &mut self,
        scheme_host_port: &SchemeHostPort,
        target: Target,
        network_anonymization_key: &NetworkAnonymizationKey,
        path: &str,
    ) -> Option<&mut Entry> {
        check_scheme_host_port_is_valid(scheme_host_port);
        check_path_is_valid(path);
        let parent_dir = get_parent_directory(path);
        let key = self.key(scheme_host_port, target, network_anonymization_key);
        let mut best_match: Option<(usize, usize)> = None;
        for (i, (k, entry)) in self.entries.iter_mut().enumerate() {
            if *k != key {
                continue;
            }
            debug_assert_eq!(entry.scheme_host_port, *scheme_host_port);
            if let Some(len) = entry.has_enclosing_path(parent_dir)
                && best_match.is_none_or(|(_, best_len)| len > best_len)
            {
                best_match = Some((i, len));
            }
        }
        let (i, _) = best_match?;
        let entry = &mut self.entries[i].1;
        entry.last_use_time_ticks = self.clock.now_ticks();
        Some(entry)
    }

    /// Add: the credentials that answered `auth_challenge` for the realm, replacing the entry's, with `path`'s
    /// directory added. A new entry past kMaxNumRealmEntries evicts the least recently used.
    #[allow(clippy::too_many_arguments)]
    pub fn add(
        &mut self,
        scheme_host_port: &SchemeHostPort,
        target: Target,
        realm: &str,
        scheme: Scheme,
        network_anonymization_key: &NetworkAnonymizationKey,
        auth_challenge: &[u8],
        credentials: &AuthCredentials,
        path: &str,
    ) -> &mut Entry {
        check_scheme_host_port_is_valid(scheme_host_port);
        check_path_is_valid(path);
        let now_ticks = self.clock.now_ticks();
        let i = match self.lookup_entry_it(
            scheme_host_port,
            target,
            realm,
            scheme,
            network_anonymization_key,
        ) {
            Some(i) => i,
            None => {
                if self.entries.len() >= K_MAX_NUM_REALM_ENTRIES {
                    self.evict_least_recently_used_entry();
                }
                let key = self.key(scheme_host_port, target, network_anonymization_key);
                let entry = Entry {
                    scheme_host_port: scheme_host_port.clone(),
                    realm: realm.to_owned(),
                    scheme: Some(scheme),
                    creation_time_ticks: now_ticks,
                    ..Entry::default()
                };
                // multimap::insert places an entry after those with an equal key.
                let at = self.entries.partition_point(|(k, _)| *k <= key);
                self.entries.insert(at, (key, entry));
                at
            }
        };
        let entry = &mut self.entries[i].1;
        debug_assert_eq!(entry.scheme_host_port, *scheme_host_port);
        debug_assert_eq!(entry.realm, realm);
        debug_assert_eq!(entry.scheme, Some(scheme));
        entry.auth_challenge = auth_challenge.to_vec();
        entry.credentials = credentials.clone();
        entry.nonce_count = 1;
        entry.add_path(path);
        entry.last_use_time_ticks = now_ticks;
        entry
    }

    /// Remove: the realm's entry, if its credentials are `credentials`.
    pub fn remove(
        &mut self,
        scheme_host_port: &SchemeHostPort,
        target: Target,
        realm: &str,
        scheme: Scheme,
        network_anonymization_key: &NetworkAnonymizationKey,
        credentials: &AuthCredentials,
    ) -> bool {
        let Some(i) = self.lookup_entry_it(
            scheme_host_port,
            target,
            realm,
            scheme,
            network_anonymization_key,
        ) else {
            return false;
        };
        if credentials.equals(&self.entries[i].1.credentials) {
            self.entries.remove(i);
            return true;
        }
        false
    }

    /// ClearAllEntries: whether any entry was dropped.
    pub fn clear_all_entries(&mut self) -> bool {
        if self.entries.is_empty() {
            return false;
        }
        self.entries.clear();
        true
    }

    /// Drops the entries of which this is true: of their server, and of the site that they were given in.
    pub fn removes(&mut self, is_its: impl Fn(&SchemeHostPort, Option<&str>) -> bool) {
        self.entries.retain(|(key, _)| {
            let site = key.network_anonymization_key.top_frame_site();
            !is_its(&key.scheme_host_port, site)
        });
    }

    /// UpdateStaleChallenge: the realm's entry takes the stale nonce's fresh challenge; false with no entry.
    pub fn update_stale_challenge(
        &mut self,
        scheme_host_port: &SchemeHostPort,
        target: Target,
        realm: &str,
        scheme: Scheme,
        network_anonymization_key: &NetworkAnonymizationKey,
        auth_challenge: &[u8],
    ) -> bool {
        let now_ticks = self.clock.now_ticks();
        let Some(entry) = self.lookup(
            scheme_host_port,
            target,
            realm,
            scheme,
            network_anonymization_key,
        ) else {
            return false;
        };
        entry.update_stale_challenge(auth_challenge);
        entry.last_use_time_ticks = now_ticks;
        true
    }

    /// CopyProxyEntriesFrom: `other`'s proxy entries, each with its paths in their order and its nonce count.
    pub fn copy_proxy_entries_from(&mut self, other: &HttpAuthCache) {
        for (key, e) in &other.entries {
            if key.target != Target::Proxy {
                continue;
            }
            debug_assert!(
                key.network_anonymization_key.is_empty(),
                "proxy entries are not keyed"
            );
            let oldest_path = e.paths.back().expect("an added entry has a path");
            let entry = self.add(
                &e.scheme_host_port,
                key.target,
                &e.realm,
                e.scheme(),
                &key.network_anonymization_key,
                &e.auth_challenge,
                &e.credentials,
                oldest_path,
            );
            for path in e.paths.iter().rev().skip(1) {
                entry.add_path(path);
            }
            entry.nonce_count = e.nonce_count;
        }
    }

    pub fn get_entries_size_for_testing(&self) -> usize {
        self.entries.len()
    }

    /// EvictLeastRecentlyUsedEntry: the entry used longest ago; the first in order among equals.
    fn evict_least_recently_used_entry(&mut self) {
        debug_assert_eq!(self.entries.len(), K_MAX_NUM_REALM_ENTRIES);
        let oldest = self
            .entries
            .iter()
            .enumerate()
            .min_by_key(|(i, (_, entry))| (entry.last_use_time_ticks, *i))
            .map(|(i, _)| i)
            .expect("a full cache has an entry");
        self.entries.remove(oldest);
    }
}
