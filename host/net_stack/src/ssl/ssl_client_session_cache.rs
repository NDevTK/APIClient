//! Chromium net/ssl/ssl_client_session_cache.cc at 159.0.8154.112: the sessions a later connection may resume,
//! by the key of the connection that made them. The zone holds the one cache and reads its clock
//! (docs/net-stack-design.md §3); the network process is handed the session a connection offers.
//!
//! Two parts of the C++ class are not here. ClearEarlyData's one caller runs only under kEnableTLS13EarlyData,
//! which is disabled by default. The memory-pressure flushes (OnReleaseMemory) answer the host machine's memory,
//! which is no flow's input: the cache keeps what Chrome keeps on a machine under no memory pressure.

use std::collections::BTreeSet;

use crate::base::host_port_pair::HostPortPair;
use crate::base::ip_address::IpAddress;
use crate::base::lru_cache::LruCache;
use crate::base::network_anonymization_key::NetworkAnonymizationKey;
use crate::base::privacy_mode::PrivacyMode;
use crate::base::proxy_chain::ProxyChain;
use crate::base::session_usage::SessionUsage;
use crate::base::time::Clock;

use super::ssl_session::SslSession;

/// SSLClientSessionCache::Config, whose defaults are the ones SSLClientSocketImpl's context uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Config {
    /// The most keys the cache holds sessions for.
    pub max_entries: usize,
    /// The number of Lookups between two walks that drop every expired session.
    pub expiration_check_count: usize,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            max_entries: 1024,
            expiration_check_count: 256,
        }
    }
}

/// SSLClientSessionCache::Key: what a connection's sessions are kept under (SSLClientSocketImpl's
/// GetSessionCacheKey). Its comparison is over every field, as the C++ TieKeyFields compares them.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Key {
    pub server: HostPortPair,
    /// The peer's address, for a session whose key exchange was RSA (NewSessionCallback), so it resumes only to
    /// the address that decrypted its premaster secret.
    pub dest_ip_addr: Option<IpAddress>,
    pub network_anonymization_key: NetworkAnonymizationKey,
    pub privacy_mode: PrivacyMode,
    pub session_usage: SessionUsage,
    pub proxy_chain: ProxyChain,
    pub proxy_chain_index: usize,
}

impl Default for Key {
    fn default() -> Self {
        Self {
            server: HostPortPair::default(),
            dest_ip_addr: None,
            network_anonymization_key: NetworkAnonymizationKey::default(),
            privacy_mode: PrivacyMode::Disabled,
            session_usage: SessionUsage::Destination,
            proxy_chain: ProxyChain::direct(),
            proxy_chain_index: 0,
        }
    }
}

/// SSLClientSessionCache::Entry: the newest session first; a second slot keeps the one it displaced while that
/// one is single-use, so two TLS 1.3 tickets from one connection serve two later connections.
#[derive(Default)]
struct Entry {
    sessions: [Option<SslSession>; 2],
}

impl Entry {
    /// Push: `session` first, the one it displaces kept second when single-use and dropped otherwise.
    fn push(&mut self, session: SslSession) {
        if self.sessions[0]
            .as_ref()
            .is_some_and(SslSession::should_be_single_use)
        {
            self.sessions[1] = self.sessions[0].take();
        }
        self.sessions[0] = Some(session);
    }

    /// Pop: the newest session, removed when single-use.
    fn pop(&mut self) -> Option<SslSession> {
        let session = self.sessions[0].clone()?;
        if session.should_be_single_use() {
            self.sessions[0] = self.sessions[1].take();
        }
        Some(session)
    }

    /// ExpireSessions: drops the expired sessions, answering whether the entry is left empty.
    fn expire_sessions(&mut self, now: i64) -> bool {
        let Some(first) = &self.sessions[0] else {
            return true;
        };
        if SslClientSessionCache::is_expired(first, now) {
            return true;
        }
        if self.sessions[1]
            .as_ref()
            .is_some_and(|s| SslClientSessionCache::is_expired(s, now))
        {
            self.sessions[1] = None;
        }
        false
    }
}

/// SSLClientSessionCache.
pub struct SslClientSessionCache {
    clock: Box<dyn Clock>,
    generation_number: u64,
    config: Config,
    cache: LruCache<Key, Entry>,
    lookups_since_flush: usize,
}

impl SslClientSessionCache {
    /// A cache reading `clock`, which the zone supplies.
    pub fn new(config: Config, clock: Box<dyn Clock>) -> Self {
        Self {
            clock,
            generation_number: 0,
            config,
            cache: LruCache::new(config.max_entries),
            lookups_since_flush: 0,
        }
    }

    /// IsExpired at `now`, in seconds since the Unix epoch: past its timeout, or stamped more than a second
    /// after `now`, the wiggle room for a session stamped by the handshake's own reading of the clock. A
    /// session stamped at the epoch is expired, as the C++ unsigned subtraction wraps.
    pub fn is_expired(session: &SslSession, now: i64) -> bool {
        let Ok(now) = u64::try_from(now) else {
            return true;
        };
        session.time.checked_sub(1).is_none_or(|t| now < t)
            || now >= session.time.saturating_add(u64::from(session.timeout))
    }

    pub fn size(&self) -> usize {
        self.cache.size()
    }

    pub fn max_size(&self) -> usize {
        self.cache.max_size()
    }

    /// The generation a connection reads when it is set up and inserts its sessions with, so a session made
    /// under a configuration a flush has since retired is not kept.
    pub fn generation_number(&self) -> u64 {
        self.generation_number
    }

    /// Lookup: the session to offer for `cache_key`, made the most recent key; a single-use session is
    /// removed. Every `expiration_check_count` lookups, every expired session is dropped first.
    pub fn lookup(&mut self, cache_key: &Key) -> Option<SslSession> {
        self.lookups_since_flush += 1;
        if self.lookups_since_flush >= self.config.expiration_check_count {
            self.lookups_since_flush = 0;
            self.flush_expired_sessions();
        }
        let entry = self.cache.get(cache_key)?;
        let now = self.clock.now().to_time_t();
        let session = entry
            .pop()
            .expect("an entry in the cache holds a session: an emptied one is erased");
        if entry.expire_sessions(now) {
            self.cache.erase(cache_key);
        }
        (!Self::is_expired(&session, now)).then_some(session)
    }

    /// Insert: `session` kept under `cache_key`, unless `generation_number`, read when its connection was set
    /// up, is no longer the cache's.
    pub fn insert(&mut self, generation_number: u64, cache_key: &Key, session: SslSession) {
        if generation_number != self.generation_number {
            return;
        }
        if self.cache.get(cache_key).is_none()
            && self
                .cache
                .put(cache_key.clone(), Entry::default())
                .is_none()
        {
            assert_eq!(
                self.cache.max_size(),
                0,
                "only a cache of no entries refuses an insertion"
            );
            return;
        }
        self.cache
            .get(cache_key)
            .expect("the key was just found or put")
            .push(session);
    }

    /// FlushForServers: the sessions of every key whose server is one of `servers` are dropped, and the
    /// generation moves on, so a connection set up before it keeps none of its sessions, whatever its server.
    pub fn flush_for_servers(&mut self, servers: &BTreeSet<HostPortPair>) {
        self.generation_number += 1;
        self.cache.erase_if(|k, _| servers.contains(&k.server));
    }

    /// Flush: every session is dropped, and the generation moves on.
    pub fn flush(&mut self) {
        self.generation_number += 1;
        self.cache.clear();
    }

    /// FlushExpiredSessions.
    fn flush_expired_sessions(&mut self) {
        let now = self.clock.now().to_time_t();
        self.cache.erase_if(|_, entry| entry.expire_sessions(now));
    }
}
