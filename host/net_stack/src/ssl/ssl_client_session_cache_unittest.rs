//! net/ssl/ssl_client_session_cache_unittest.cc at 159.0.8154.112, case for case, except the four memory-pressure
//! cases (TestFlushOnMemoryNotifications, MemoryPressure, IgnoresMemoryPressureWhenFeatureEnabled and
//! ClearsCacheOnMemoryPressureWhenFeatureDisabled), whose flushes are not ported. The C++ cases compare sessions
//! by pointer; here each new session carries its own session ID, so equal values are the same session.

use std::cell::Cell;
use std::collections::BTreeSet;
use std::rc::Rc;

use super::ssl_client_session_cache::{Config, Key, SslClientSessionCache};
use super::ssl_config::{TLS1_2_VERSION, TLS1_3_VERSION};
use super::ssl_session::SslSession;
use crate::base::host_port_pair::HostPortPair;
use crate::base::ip_address::IpAddress;
use crate::base::network_anonymization_key::NetworkAnonymizationKey;
use crate::base::privacy_mode::PrivacyMode;
use crate::base::proxy_chain::ProxyChain;
use crate::base::proxy_server::{ProxyServer, Scheme};
use crate::base::session_usage::SessionUsage;
use crate::base::time::{Clock, Time, TimeDelta, TimeTicks};

/// SSL_DEFAULT_SESSION_TIMEOUT, the timeout SSL_SESSION_new gives a session.
const SSL_DEFAULT_SESSION_TIMEOUT: u32 = 2 * 60 * 60;

/// base::SimpleTestClock: a time the test sets and advances.
struct TestClock(Rc<Cell<Time>>);

impl Clock for TestClock {
    fn now(&mut self) -> Time {
        self.0.get()
    }
    fn now_ticks(&mut self) -> TimeTicks {
        unreachable!("the session cache reads no tick clock")
    }
}

/// MakeTestClock: a clock at 1000000000 seconds past the epoch.
fn make_test_clock() -> Rc<Cell<Time>> {
    Rc::new(Cell::new(Time::from_time_t(1_000_000_000)))
}

fn advance(clock: &Rc<Cell<Time>>, by: TimeDelta) {
    clock.set(clock.get() + by);
}

struct Fixture {
    clock: Rc<Cell<Time>>,
    next_session: Cell<u32>,
}

impl Fixture {
    fn new() -> Self {
        Self {
            clock: make_test_clock(),
            next_session: Cell::new(0),
        }
    }

    fn cache(&self, config: Config) -> SslClientSessionCache {
        SslClientSessionCache::new(config, Box::new(TestClock(self.clock.clone())))
    }

    /// NewSSLSession: SSL_SESSION_new's session, stamped now with the default timeout, at `version`.
    fn new_ssl_session(&self, version: u16) -> SslSession {
        let n = self.next_session.get();
        self.next_session.set(n + 1);
        SslSession {
            ssl_version: version,
            session_id: n.to_be_bytes().to_vec(),
            time: u64::try_from(self.clock.get().to_time_t()).expect("after the epoch"),
            timeout: SSL_DEFAULT_SESSION_TIMEOUT,
            auth_timeout: SSL_DEFAULT_SESSION_TIMEOUT,
            ..SslSession::default()
        }
    }

    /// MakeTestSession: a TLS 1.2 session stamped `now` with `timeout`.
    fn make_test_session(&self, now: Time, timeout: TimeDelta) -> SslSession {
        let mut session = self.new_ssl_session(TLS1_2_VERSION);
        session.time = u64::try_from(now.to_time_t()).expect("after the epoch");
        session.timeout = u32::try_from(timeout.in_seconds_floored()).expect("a timeout in range");
        session
    }
}

fn make_test_key(s: &str) -> Key {
    Key {
        server: HostPortPair::new(s, 443),
        ..Key::default()
    }
}

fn add_proxy_chain(mut key: Key) -> Key {
    key.proxy_chain = ProxyChain::single(ProxyServer::new(
        Scheme::Https,
        HostPortPair::new("proxy", 999),
    ));
    key.proxy_chain_index = 0;
    key
}

fn with_proxy_usage(mut key: Key) -> Key {
    key.session_usage = SessionUsage::Proxy;
    key
}

fn servers(list: &[(&str, u16)]) -> BTreeSet<HostPortPair> {
    list.iter().map(|(h, p)| HostPortPair::new(h, *p)).collect()
}

/// Basic insertion and lookup operations.
#[test]
fn basic() {
    let f = Fixture::new();
    let mut cache = f.cache(Config::default());
    let [s1, s2, s3, s4, s5] = std::array::from_fn(|_| f.new_ssl_session(TLS1_2_VERSION));

    assert_eq!(cache.lookup(&make_test_key("key1")), None);
    assert_eq!(cache.lookup(&make_test_key("key2")), None);
    assert_eq!(cache.size(), 0);

    cache.insert(
        cache.generation_number(),
        &make_test_key("key1"),
        s1.clone(),
    );
    assert_eq!(cache.lookup(&make_test_key("key1")), Some(s1.clone()));
    assert_eq!(cache.lookup(&make_test_key("key2")), None);
    assert_eq!(cache.size(), 1);

    cache.insert(
        cache.generation_number(),
        &make_test_key("key2"),
        s2.clone(),
    );
    assert_eq!(cache.lookup(&make_test_key("key1")), Some(s1.clone()));
    assert_eq!(cache.lookup(&make_test_key("key2")), Some(s2.clone()));
    assert_eq!(cache.size(), 2);

    cache.insert(
        cache.generation_number(),
        &make_test_key("key1"),
        s3.clone(),
    );
    assert_eq!(cache.lookup(&make_test_key("key1")), Some(s3.clone()));
    assert_eq!(cache.lookup(&make_test_key("key2")), Some(s2.clone()));
    assert_eq!(cache.size(), 2);

    let proxied = add_proxy_chain(make_test_key("key1"));
    cache.insert(cache.generation_number(), &proxied, s4.clone());
    assert_eq!(cache.lookup(&make_test_key("key1")), Some(s3.clone()));
    assert_eq!(cache.lookup(&proxied), Some(s4));
    assert_eq!(cache.size(), 3);

    let proxy_usage = with_proxy_usage(make_test_key("key1"));
    cache.insert(cache.generation_number(), &proxy_usage, s5.clone());
    assert_eq!(cache.lookup(&make_test_key("key1")), Some(s3));
    assert_eq!(cache.lookup(&proxy_usage), Some(s5));
    assert_eq!(cache.size(), 4);

    cache.flush();
    for key in [
        make_test_key("key1"),
        make_test_key("key2"),
        make_test_key("key3"),
        proxied,
        proxy_usage,
    ] {
        assert_eq!(cache.lookup(&key), None);
    }
    assert_eq!(cache.size(), 0);
}

/// Basic insertion and lookup operations with single-use sessions.
#[test]
fn basic_single_use() {
    let f = Fixture::new();
    let mut cache = f.cache(Config::default());
    let [s1, s2, s3] = std::array::from_fn(|_| f.new_ssl_session(TLS1_3_VERSION));
    let (key1, key2, key3) = (
        make_test_key("key1"),
        make_test_key("key2"),
        make_test_key("key3"),
    );

    assert_eq!(cache.lookup(&key1), None);
    assert_eq!(cache.lookup(&key2), None);
    assert_eq!(cache.size(), 0);

    cache.insert(cache.generation_number(), &key1, s1.clone());
    assert_eq!(cache.lookup(&key1), Some(s1.clone()));
    assert_eq!(cache.lookup(&key2), None);
    assert_eq!(cache.size(), 0);

    assert_eq!(cache.lookup(&key1), None);

    cache.insert(cache.generation_number(), &key1, s1.clone());
    cache.insert(cache.generation_number(), &key1, s1.clone());
    cache.insert(cache.generation_number(), &key2, s2.clone());

    assert_eq!(cache.lookup(&key1), Some(s1.clone()));
    assert_eq!(cache.lookup(&key2), Some(s2.clone()));
    assert_eq!(cache.size(), 1);

    assert_eq!(cache.lookup(&key1), Some(s1.clone()));
    assert_eq!(cache.lookup(&key2), None);

    cache.insert(cache.generation_number(), &key1, s1.clone());
    cache.insert(cache.generation_number(), &key1, s3.clone());
    cache.insert(cache.generation_number(), &key2, s2.clone());
    assert_eq!(cache.lookup(&key1), Some(s3.clone()));
    assert_eq!(cache.lookup(&key1), Some(s1.clone()));
    assert_eq!(cache.lookup(&key2), Some(s2.clone()));
    assert_eq!(cache.size(), 0);

    cache.flush();
    assert_eq!(cache.lookup(&key1), None);
    assert_eq!(cache.lookup(&key2), None);
    assert_eq!(cache.lookup(&key3), None);
    assert_eq!(cache.size(), 0);

    cache.insert(cache.generation_number(), &key1, s1);
    cache.insert(cache.generation_number(), &key1, s2.clone());
    cache.insert(cache.generation_number(), &key1, s3.clone());
    assert_eq!(cache.lookup(&key1), Some(s3));
    assert_eq!(cache.lookup(&key1), Some(s2));
    assert_eq!(cache.lookup(&key1), None);
}

/// Insertion and lookup operations with both single-use and reusable sessions.
#[test]
fn mixed_use() {
    let f = Fixture::new();
    let mut cache = f.cache(Config::default());
    let single = f.new_ssl_session(TLS1_3_VERSION);
    let reuse = f.new_ssl_session(TLS1_2_VERSION);
    let (key1, key2) = (make_test_key("key1"), make_test_key("key2"));

    assert_eq!(cache.lookup(&key1), None);
    assert_eq!(cache.size(), 0);

    cache.insert(cache.generation_number(), &key1, reuse.clone());
    assert_eq!(cache.lookup(&key1), Some(reuse.clone()));
    assert_eq!(cache.size(), 1);

    cache.insert(cache.generation_number(), &key1, single.clone());
    assert_eq!(cache.lookup(&key1), Some(single.clone()));
    assert_eq!(cache.lookup(&key1), None);
    assert_eq!(cache.size(), 0);

    assert_eq!(cache.lookup(&key2), None);
    assert_eq!(cache.size(), 0);

    cache.insert(cache.generation_number(), &key2, single.clone());
    cache.insert(cache.generation_number(), &key2, single.clone());
    assert_eq!(cache.size(), 1);

    assert_eq!(cache.lookup(&key2), Some(single.clone()));
    assert_eq!(cache.lookup(&key2), Some(single.clone()));
    assert_eq!(cache.lookup(&key2), None);
    assert_eq!(cache.size(), 0);

    cache.insert(cache.generation_number(), &key2, single);
    cache.insert(cache.generation_number(), &key2, reuse.clone());
    assert_eq!(cache.lookup(&key2), Some(reuse.clone()));
    assert_eq!(cache.lookup(&key2), Some(reuse));
    assert_eq!(cache.size(), 1);
}

/// A session may be inserted at two different keys. This should never be necessary, but the API doesn't
/// prohibit it.
#[test]
fn double_insert() {
    let f = Fixture::new();
    let mut cache = f.cache(Config::default());
    let session = f.new_ssl_session(TLS1_2_VERSION);
    let (key1, key2) = (make_test_key("key1"), make_test_key("key2"));

    assert_eq!(cache.lookup(&key1), None);
    assert_eq!(cache.lookup(&key2), None);
    assert_eq!(cache.size(), 0);

    cache.insert(cache.generation_number(), &key1, session.clone());
    assert_eq!(cache.lookup(&key1), Some(session.clone()));
    assert_eq!(cache.lookup(&key2), None);
    assert_eq!(cache.size(), 1);

    cache.insert(cache.generation_number(), &key2, session.clone());
    assert_eq!(cache.lookup(&key1), Some(session.clone()));
    assert_eq!(cache.lookup(&key2), Some(session));
    assert_eq!(cache.size(), 2);

    cache.flush();
    assert_eq!(cache.lookup(&key1), None);
    assert_eq!(cache.lookup(&key2), None);
    assert_eq!(cache.size(), 0);
}

/// The session cache's size is bounded.
#[test]
fn max_entries() {
    let f = Fixture::new();
    let mut cache = f.cache(Config {
        max_entries: 3,
        ..Config::default()
    });
    let [s1, s2, s3, s4] = std::array::from_fn(|_| f.new_ssl_session(TLS1_2_VERSION));
    let [k1, k2, k3, k4] = ["key1", "key2", "key3", "key4"].map(make_test_key);

    // Insert three entries.
    cache.insert(cache.generation_number(), &k1, s1.clone());
    cache.insert(cache.generation_number(), &k2, s2.clone());
    cache.insert(cache.generation_number(), &k3, s3.clone());
    assert_eq!(cache.lookup(&k1), Some(s1.clone()));
    assert_eq!(cache.lookup(&k2), Some(s2.clone()));
    assert_eq!(cache.lookup(&k3), Some(s3.clone()));
    assert_eq!(cache.size(), 3);

    // On insertion of a fourth, the first is removed.
    cache.insert(cache.generation_number(), &k4, s4.clone());
    assert_eq!(cache.lookup(&k1), None);
    assert_eq!(cache.lookup(&k4), Some(s4));
    assert_eq!(cache.lookup(&k3), Some(s3.clone()));
    assert_eq!(cache.lookup(&k2), Some(s2.clone()));
    assert_eq!(cache.size(), 3);

    // Despite being newest, the next to be removed is session4 as it was accessed least recently.
    cache.insert(cache.generation_number(), &k1, s1.clone());
    assert_eq!(cache.lookup(&k1), Some(s1));
    assert_eq!(cache.lookup(&k2), Some(s2));
    assert_eq!(cache.lookup(&k3), Some(s3));
    assert_eq!(cache.lookup(&k4), None);
    assert_eq!(cache.size(), 3);
}

/// Session expiration.
#[test]
fn expiration() {
    const NUM_ENTRIES: usize = 20;
    const EXPIRATION_CHECK_COUNT: usize = 10;
    let timeout = TimeDelta::from_seconds(1000);

    let f = Fixture::new();
    let mut cache = f.cache(Config {
        expiration_check_count: EXPIRATION_CHECK_COUNT,
        ..Config::default()
    });

    // Add NUM_ENTRIES - 1 entries.
    for i in 0..NUM_ENTRIES - 1 {
        let session = f.make_test_session(f.clock.get(), timeout);
        cache.insert(
            cache.generation_number(),
            &make_test_key(&i.to_string()),
            session,
        );
    }
    assert_eq!(cache.size(), NUM_ENTRIES - 1);

    // Expire all the previous entries and insert one more entry.
    advance(&f.clock, TimeDelta::from_seconds(2 * 1000));
    let session = f.make_test_session(f.clock.get(), timeout);
    cache.insert(
        cache.generation_number(),
        &make_test_key("key"),
        session.clone(),
    );

    // All entries are still in the cache.
    assert_eq!(cache.size(), NUM_ENTRIES);

    // Perform one fewer lookup than needed to trigger the expiration check. This shall not expire any session.
    for _ in 0..EXPIRATION_CHECK_COUNT - 1 {
        cache.lookup(&make_test_key("key"));
    }

    // All entries are still in the cache.
    assert_eq!(cache.size(), NUM_ENTRIES);

    // Perform one more lookup. This will expire all sessions but the last one.
    cache.lookup(&make_test_key("key"));
    assert_eq!(cache.size(), 1);
    assert_eq!(cache.lookup(&make_test_key("key")), Some(session));
    for i in 0..NUM_ENTRIES - 1 {
        assert_eq!(cache.lookup(&make_test_key(&i.to_string())), None, "{i}");
    }
}

/// Lookup performs an expiration check before returning a cached session.
#[test]
fn lookup_expiration_check() {
    // The expiration check count is large enough that the automated pruning never triggers.
    let timeout = TimeDelta::from_seconds(1000);
    let f = Fixture::new();
    let mut cache = f.cache(Config {
        expiration_check_count: 1000,
        ..Config::default()
    });
    let key = make_test_key("key");

    // Insert an entry into the session cache.
    let mut session = f.make_test_session(f.clock.get(), timeout);
    cache.insert(cache.generation_number(), &key, session.clone());
    assert_eq!(cache.lookup(&key), Some(session.clone()));
    assert_eq!(cache.size(), 1);

    // Expire the session.
    advance(&f.clock, TimeDelta::from_seconds(2 * 1000));

    // The entry has not been removed yet.
    assert_eq!(cache.size(), 1);

    // But it will not be returned on lookup and gets pruned at that point.
    assert_eq!(cache.lookup(&key), None);
    assert_eq!(cache.size(), 0);

    // Re-inserting a session does not refresh the lifetime. The expiration information in the session is used.
    cache.insert(cache.generation_number(), &key, session);
    assert_eq!(cache.lookup(&key), None);
    assert_eq!(cache.size(), 0);

    // Re-insert a fresh copy of the session.
    session = f.make_test_session(f.clock.get(), timeout);
    cache.insert(cache.generation_number(), &key, session.clone());
    assert_eq!(cache.lookup(&key), Some(session));
    assert_eq!(cache.size(), 1);

    // Sessions also are treated as expired if the clock rewinds.
    advance(&f.clock, TimeDelta::from_seconds(-2));
    assert_eq!(cache.lookup(&key), None);
    assert_eq!(cache.size(), 0);
}

/// The five keys FlushForServer and FlushForServers insert, the second differing from the first in every field
/// but its server.
fn flush_keys() -> [Key; 5] {
    let site_a = "https://a.test";
    let site_b = "https://b.test";
    let key1 = Key {
        server: HostPortPair::new("a.test", 443),
        ..Key::default()
    };
    let key2 = Key {
        server: HostPortPair::new("a.test", 443),
        dest_ip_addr: Some(IpAddress::from_bytes(&[127, 0, 0, 1])),
        network_anonymization_key: NetworkAnonymizationKey::create_same_site(site_b),
        privacy_mode: PrivacyMode::Enabled,
        ..Key::default()
    };
    let key3 = Key {
        server: HostPortPair::new("a.test", 444),
        ..Key::default()
    };
    let key4 = Key {
        server: HostPortPair::new("b.test", 443),
        ..Key::default()
    };
    let key5 = Key {
        server: HostPortPair::new("b.test", 443),
        network_anonymization_key: NetworkAnonymizationKey::create_same_site(site_a),
        ..Key::default()
    };
    [key1, key2, key3, key4, key5]
}

#[test]
fn flush_for_server() {
    let f = Fixture::new();
    let mut cache = f.cache(Config::default());
    let keys = flush_keys();
    let sessions: [SslSession; 5] = std::array::from_fn(|_| f.new_ssl_session(TLS1_2_VERSION));

    // Insert a number of cache entries.
    for (k, s) in keys.iter().zip(&sessions) {
        cache.insert(cache.generation_number(), k, s.clone());
    }
    let looked_up = |cache: &mut SslClientSessionCache| {
        keys.iter().map(|k| cache.lookup(k)).collect::<Vec<_>>()
    };
    let expect = |present: [bool; 5]| {
        present
            .iter()
            .zip(&sessions)
            .map(|(p, s)| p.then(|| s.clone()))
            .collect::<Vec<_>>()
    };

    // Flush an unrelated server. The cache should be unaffected.
    cache.flush_for_servers(&servers(&[("c.test", 443)]));
    assert_eq!(cache.size(), 5);
    assert_eq!(looked_up(&mut cache), expect([true; 5]));

    // Flush a.test:443. key1 and key2 should match, but not the others.
    cache.flush_for_servers(&servers(&[("a.test", 443)]));
    assert_eq!(cache.size(), 3);
    assert_eq!(
        looked_up(&mut cache),
        expect([false, false, true, true, true])
    );

    // Flush b.test:443. key4 and key5 match, but not key3.
    cache.flush_for_servers(&servers(&[("b.test", 443)]));
    assert_eq!(cache.size(), 1);
    assert_eq!(
        looked_up(&mut cache),
        expect([false, false, true, false, false])
    );

    // Flush the last host, a.test:444.
    cache.flush_for_servers(&servers(&[("a.test", 444)]));
    assert_eq!(cache.size(), 0);
    assert_eq!(looked_up(&mut cache), expect([false; 5]));
}

#[test]
fn flush_for_servers() {
    let f = Fixture::new();
    let mut cache = f.cache(Config::default());
    let keys = flush_keys();
    let sessions: [SslSession; 5] = std::array::from_fn(|_| f.new_ssl_session(TLS1_2_VERSION));
    for (k, s) in keys.iter().zip(&sessions) {
        cache.insert(cache.generation_number(), k, s.clone());
    }

    // An unrelated server, which has no effect; a.test:443, which key1 and key2 match; and b.test:443, which
    // key4 and key5 match, but not key3.
    cache.flush_for_servers(&servers(&[
        ("c.test", 443),
        ("a.test", 443),
        ("b.test", 443),
    ]));
    assert_eq!(cache.size(), 1);
    let got: Vec<_> = keys.iter().map(|k| cache.lookup(k)).collect();
    assert_eq!(
        got,
        [None, None, Some(sessions[2].clone()), None, None].to_vec()
    );
}

#[test]
fn insert_stale_config_id() {
    let f = Fixture::new();
    let mut cache = f.cache(Config::default());
    let s: [SslSession; 9] = std::array::from_fn(|_| f.new_ssl_session(TLS1_2_VERSION));
    let (key1, key2) = (make_test_key("key1"), make_test_key("key2"));

    assert_eq!(cache.lookup(&key1), None);
    assert_eq!(cache.size(), 0);

    let generation_number_0 = cache.generation_number();

    cache.insert(generation_number_0, &key1, s[0].clone());
    assert_eq!(cache.lookup(&key1), Some(s[0].clone()));
    assert_eq!(cache.size(), 1);

    cache.flush();
    assert_eq!(cache.size(), 0);

    cache.insert(generation_number_0, &key1, s[1].clone());
    assert_eq!(cache.lookup(&key1), None);
    assert_eq!(cache.size(), 0);

    let generation_number_1 = cache.generation_number();

    cache.insert(generation_number_1, &key1, s[2].clone());
    assert_eq!(cache.lookup(&key1), Some(s[2].clone()));
    assert_eq!(cache.size(), 1);

    cache.flush();
    assert_eq!(cache.size(), 0);

    cache.insert(generation_number_0, &key1, s[3].clone());
    assert_eq!(cache.lookup(&key1), None);
    assert_eq!(cache.size(), 0);

    cache.insert(generation_number_1, &key1, s[4].clone());
    assert_eq!(cache.lookup(&key1), None);
    assert_eq!(cache.size(), 0);

    let generation_number_2 = cache.generation_number();

    cache.insert(generation_number_2, &key1, s[5].clone());
    assert_eq!(cache.lookup(&key1), Some(s[5].clone()));
    assert_eq!(cache.size(), 1);

    cache.insert(generation_number_2, &key2, s[6].clone());
    assert_eq!(cache.lookup(&key2), Some(s[6].clone()));
    assert_eq!(cache.size(), 2);

    // FlushForServers also increments the generation_number, but only clears entries for the specified
    // HostPortPair.
    cache.flush_for_servers(&servers(&[("key2", 443)]));
    assert_eq!(cache.lookup(&key2), None);
    // The other cached entries that don't match the flushed server should still exist.
    assert_eq!(cache.lookup(&key1), Some(s[5].clone()));
    assert_eq!(cache.size(), 1);

    cache.insert(generation_number_2, &key2, s[7].clone());
    assert_eq!(cache.lookup(&key2), None);
    assert_eq!(cache.size(), 1);

    let generation_number_3 = cache.generation_number();

    cache.insert(generation_number_3, &key2, s[8].clone());
    assert_eq!(cache.lookup(&key2), Some(s[8].clone()));
    assert_eq!(cache.size(), 2);
}

/// SSLClientSocketImpl's halves around the cache: a session whose key exchange was RSA is kept under the peer's
/// address too, and Init finds it there once the key without an address holds nothing; an ECDHE or TLS 1.3
/// session is kept under the key alone, which another peer's connection finds.
#[test]
fn rsa_sessions_are_keyed_by_the_peer_address() {
    use crate::socket::ssl_client_socket_impl::{lookup_session, new_session_cache_key};

    let f = Fixture::new();
    let mut cache = f.cache(Config::default());
    let key = make_test_key("a.test");
    let peer = IpAddress::from_bytes(&[192, 0, 2, 1]);
    let other_peer = IpAddress::from_bytes(&[192, 0, 2, 2]);

    let mut rsa = f.new_ssl_session(TLS1_2_VERSION);
    rsa.cipher = 0x009c;
    let rsa_key = new_session_cache_key(&key, &rsa, &peer);
    assert_eq!(rsa_key.dest_ip_addr, Some(peer.clone()));
    cache.insert(cache.generation_number(), &rsa_key, rsa.clone());
    assert_eq!(lookup_session(&mut cache, &key, &other_peer), None);
    assert_eq!(lookup_session(&mut cache, &key, &peer), Some(rsa));

    let mut ecdhe = f.new_ssl_session(TLS1_2_VERSION);
    ecdhe.cipher = 0xc02f;
    let mut tls13 = f.new_ssl_session(TLS1_3_VERSION);
    tls13.cipher = 0x1301;
    for s in [ecdhe, tls13] {
        let k = new_session_cache_key(&key, &s, &peer);
        assert_eq!(k, key);
        cache.insert(cache.generation_number(), &k, s.clone());
        assert_eq!(lookup_session(&mut cache, &key, &other_peer), Some(s));
    }
}
