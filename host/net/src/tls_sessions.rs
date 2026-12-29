//! The zone's TLS sessions (docs/net-stack-design.md §3, §4 step 7): the one SSLClientSessionCache, and what it
//! keeps of each TLS connection it handed the network process, which SSLClientSocketImpl keeps of itself in
//! Chrome: its session cache key (GetSessionCacheKey), the cache's generation number read when it was set up
//! (Init's lookup), and its peer's address, which keys a session an RSA key exchange made. A connection offers
//! the session Init's lookup finds, and each session it makes returns here against it (NewSessionCallback).
//!
//! The network process parses every server's bytes and may be compromised, so what it states is input: a session
//! for a connection the zone did not hand, or one that does not decode, or at a version other than TLS 1.2 or
//! 1.3, is refused as a broken protocol. The cache is live-network state no flow reads, and never enters a
//! recipe, a snapshot or the park store.

use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

use apiclient_net_stack::base::host_port_pair::HostPortPair;
use apiclient_net_stack::base::ip_address::IpAddress;
use apiclient_net_stack::base::network_anonymization_key::NetworkAnonymizationKey;
use apiclient_net_stack::base::privacy_mode::PrivacyMode;
use apiclient_net_stack::base::proxy_chain::ProxyChain;
use apiclient_net_stack::base::time::{Clock, Time, TimeTicks};
use apiclient_net_stack::socket::ssl_client_socket_impl::{
    get_session_cache_key, lookup_session, new_session_cache_key,
};
use apiclient_net_stack::ssl::ssl_client_session_cache::{
    Config, Key as SessionCacheKey, SslClientSessionCache,
};
use apiclient_net_stack::ssl::ssl_config::{TLS1_2_VERSION, TLS1_3_VERSION};
use apiclient_net_stack::ssl::ssl_session_asn1::{ssl_session_from_bytes, ssl_session_to_bytes};

/// The system clock, which the cache reads to expire sessions: a session's lifetime is the live network's.
struct SystemClock;

impl Clock for SystemClock {
    fn now(&mut self) -> Time {
        let since = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("the clock is after 1970");
        Time::from_milliseconds_since_unix_epoch(
            i64::try_from(since.as_millis()).expect("milliseconds since 1970 fit an i64"),
        )
    }

    fn now_ticks(&mut self) -> TimeTicks {
        unreachable!("the session cache reads only the wall clock")
    }
}

/// A handed TLS connection's part of SSLClientSocketImpl.
struct Connection {
    key: SessionCacheKey,
    generation_number: u64,
    peer: IpAddress,
}

pub struct TlsSessions {
    cache: SslClientSessionCache,
    connections: BTreeMap<u64, Connection>,
    next_connection: u64,
}

impl Default for TlsSessions {
    fn default() -> Self {
        Self::new(Box::new(SystemClock))
    }
}

impl TlsSessions {
    /// A cache of SSLClientSocketImpl's context's size, reading `clock`.
    pub fn new(clock: Box<dyn Clock>) -> Self {
        Self {
            cache: SslClientSessionCache::new(Config::default(), clock),
            connections: BTreeMap::new(),
            next_connection: 0,
        }
    }

    /// A TLS connection to `server` through `proxy_chain`, connected to `peer`, for a send in `partition` at
    /// `privacy_mode`: its number, and the session it offers (encoded), Init's lookup under its key.
    pub fn offer(
        &mut self,
        server: HostPortPair,
        partition: &str,
        privacy_mode: PrivacyMode,
        proxy_chain: &ProxyChain,
        peer: IpAddress,
    ) -> (u64, Option<Vec<u8>>) {
        let key = get_session_cache_key(
            server,
            &NetworkAnonymizationKey::create_same_site(partition),
            privacy_mode,
            proxy_chain,
        );
        let session = lookup_session(&mut self.cache, &key, &peer);
        let connection = self.next_connection;
        self.next_connection += 1;
        self.connections.insert(
            connection,
            Connection {
                key,
                generation_number: self.cache.generation_number(),
                peer,
            },
        );
        (connection, session.map(|s| ssl_session_to_bytes(&s)))
    }

    /// NewSessionCallback for each of `sessions` the process states connection `connection` made: each is kept
    /// under the connection's key, with its peer's address for an RSA key exchange.
    pub fn learn(&mut self, connection: u64, sessions: &[Vec<u8>]) -> Result<(), String> {
        let c = self.connections.get(&connection).ok_or_else(|| {
            format!("the network process stated sessions of connection {connection}, which it was not handed")
        })?;
        let mut decoded = Vec::new();
        for bytes in sessions {
            let session = ssl_session_from_bytes(bytes).ok_or_else(|| {
                format!("the network process stated a session of connection {connection} that does not decode")
            })?;
            if session.ssl_version != TLS1_2_VERSION && session.ssl_version != TLS1_3_VERSION {
                return Err(format!(
                    "the network process stated a session of connection {connection} at version {:#06x}",
                    session.ssl_version
                ));
            }
            decoded.push(session);
        }
        for session in decoded {
            let key = new_session_cache_key(&c.key, &session, &c.peer);
            self.cache.insert(c.generation_number, &key, session);
        }
        Ok(())
    }

    /// SSLClientContext::ClearSSLSessionCache: no session stays, and none that a connection of before now makes is kept.
    pub fn forgets(&mut self) {
        self.cache.flush();
    }

    /// The connection `connection` is gone, and what was kept for it with it.
    pub fn release(&mut self, connection: u64) -> Result<(), String> {
        self.connections
            .remove(&connection)
            .map(drop)
            .ok_or_else(|| {
                format!(
                    "the network process released connection {connection}, which it was not handed"
                )
            })
    }

    /// The process that had the connections is gone, and what it stated with it: who had it do as they like knows the secrets of the sessions that
    /// it made up, and would be the server of one that the next process offers.
    pub fn process_ended(&mut self) {
        self.connections.clear();
        self.cache.flush();
    }

    /// How many handed connections are kept, for the tests of the process's statements.
    pub fn connections(&self) -> usize {
        self.connections.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use apiclient_net_stack::ssl::ssl_session::SslSession;

    struct FixedClock(i64);

    impl Clock for FixedClock {
        fn now(&mut self) -> Time {
            Time::from_time_t(self.0)
        }
        fn now_ticks(&mut self) -> TimeTicks {
            unreachable!()
        }
    }

    fn session(version: u16, ticket: &[u8]) -> Vec<u8> {
        ssl_session_to_bytes(&SslSession {
            ssl_version: version,
            cipher: if version == TLS1_3_VERSION {
                0x1301
            } else {
                0xc02f
            },
            secret: vec![0x61; 48],
            ticket: ticket.to_vec(),
            time: 1000,
            timeout: 3600,
            auth_timeout: 3600,
            ..SslSession::default()
        })
    }

    fn sessions() -> TlsSessions {
        TlsSessions::new(Box::new(FixedClock(1100)))
    }

    fn offer(s: &mut TlsSessions, privacy_mode: PrivacyMode) -> (u64, Option<Vec<u8>>) {
        s.offer(
            HostPortPair::new("example.test", 443),
            "https://example.test",
            privacy_mode,
            &ProxyChain::direct(),
            IpAddress::from_bytes(&[127, 0, 0, 1]),
        )
    }

    /// A session the first connection made is offered to the next connection of its key, once: a TLS 1.3
    /// session is single-use. A connection at another privacy mode is keyed apart, as Chrome's `omit` fetch is.
    #[test]
    fn a_learnt_session_is_offered_once_to_its_key() {
        let mut s = sessions();
        let (first, none) = offer(&mut s, PrivacyMode::Disabled);
        assert_eq!(none, None);
        let ticket = session(TLS1_3_VERSION, b"ticket");
        s.learn(first, std::slice::from_ref(&ticket)).unwrap();
        assert_eq!(offer(&mut s, PrivacyMode::Enabled).1, None);
        let (_, offered) = offer(&mut s, PrivacyMode::Disabled);
        assert_eq!(
            ssl_session_from_bytes(&offered.unwrap()).unwrap().ticket,
            b"ticket"
        );
        assert_eq!(offer(&mut s, PrivacyMode::Disabled).1, None, "single-use");
        assert_eq!(s.connections(), 4);
        s.release(first).unwrap();
        assert_eq!(s.connections(), 3);
    }

    #[test]
    fn no_session_outlives_the_process_that_stated_it() {
        let mut s = sessions();
        let (first, _) = offer(&mut s, PrivacyMode::Disabled);
        let ticket = session(TLS1_2_VERSION, b"ticket");
        s.learn(first, std::slice::from_ref(&ticket)).unwrap();
        s.process_ended();
        assert_eq!(offer(&mut s, PrivacyMode::Disabled).1, None);
        assert_eq!(s.connections(), 1);
    }

    /// What the process states is input: an unknown or released connection, a session that does not decode, and
    /// one at TLS 1.1 are each refused, and nothing of a refused statement is kept.
    #[test]
    fn statements_of_the_process_are_refused_where_malformed() {
        let mut s = sessions();
        let (c, _) = offer(&mut s, PrivacyMode::Disabled);
        assert!(s.learn(c + 1, &[]).is_err());
        assert!(s.release(c + 1).is_err());
        assert!(s.learn(c, &[vec![0x30, 0x01]]).is_err());
        let old = session(0x0302, b"tls11");
        assert!(
            s.learn(c, &[session(TLS1_2_VERSION, b"kept"), old])
                .is_err()
        );
        let (_, offered) = offer(&mut s, PrivacyMode::Disabled);
        assert_eq!(
            offered, None,
            "a refused statement keeps none of its sessions"
        );
        s.release(c).unwrap();
        assert!(
            s.learn(c, &[]).is_err(),
            "a released connection states nothing"
        );
    }
}
