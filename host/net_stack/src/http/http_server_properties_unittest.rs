//! Chromium net/http/http_server_properties_unittest.cc at 159.0.8154.112, case for case, and this crate's own
//! case for `fork`.
//!
//! The fixture is HttpServerPropertiesTest's: MOCK_TIME on a task runner for the tick clock, a separate
//! SimpleTestClock advanced 12345 seconds for the wall clock, and kPartitionConnectionsByNetworkIsolationKey
//! disabled. Where a case reads base::Time::Now() for an expiration a day away, the test clock's now is read,
//! which the properties read too.

use std::cell::Cell;
use std::rc::Rc;

use super::alternative_service::{
    AlternativeService, AlternativeServiceInfo, AlternativeServiceInfoVector,
};
use super::http_server_properties::{
    HttpServerProperties, QuicServerInfoMap, QuicServerInfoMapKey, ServerInfoMap, ServerInfoMapKey,
    ServerNetworkStats, new_server_info_map,
};
use crate::base::features::{QuicHintsFeature, ScopedQuicHintsFeature};
use crate::base::ip_address::IpAddress;
use crate::base::lru_cache::LruCache;
use crate::base::network_anonymization_key::{
    NetworkAnonymizationKey, ScopedPartitionConnectionsByNetworkIsolationKey,
};
use crate::base::privacy_mode::PrivacyMode;
use crate::base::scheme_host_port::SchemeHostPort;
use crate::base::single_thread_task_runner::SingleThreadTaskRunner;
use crate::base::time::{Clock, Time, TimeDelta, TimeTicks};
use crate::quic::quic_context::default_supported_quic_versions;
use crate::quiche::quic::core::quic_bandwidth::QuicBandwidth;
use crate::quiche::quic::core::quic_server_id::QuicServerId;
use crate::ssl::ssl_config::{NextProto, SslConfig};
use url::Url;

/// kBrokenAlternativeProtocolDelaySecs: the backoff's first delays, in seconds.
const BROKEN_ALTERNATIVE_PROTOCOL_DELAY_SECS: [i64; 10] = [
    300, 600, 1200, 2400, 4800, 9600, 19200, 38400, 76800, 153600,
];

fn nak() -> NetworkAnonymizationKey {
    NetworkAnonymizationKey::default()
}

fn days(d: i64) -> TimeDelta {
    TimeDelta::from_days(d)
}

fn seconds(s: i64) -> TimeDelta {
    TimeDelta::from_seconds(s)
}

fn shp(scheme: &str, host: &str, port: u16) -> SchemeHostPort {
    SchemeHostPort::new(scheme, host, port)
}

fn alt(protocol: NextProto, host: &str, port: u16) -> AlternativeService {
    AlternativeService::new(Some(protocol), host, port)
}

/// CreateSimpleKey: a ServerInfoMapKey without a NetworkAnonymizationKey.
fn create_simple_key(server: &SchemeHostPort) -> ServerInfoMapKey {
    ServerInfoMapKey::new(server.clone(), &nak(), false)
}

/// base::SimpleTestClock: a wall clock the test sets, shared with the properties.
#[derive(Clone)]
struct SimpleTestClock(Rc<Cell<Time>>);

impl SimpleTestClock {
    fn now(&self) -> Time {
        self.0.get()
    }

    fn advance(&self, delta: TimeDelta) {
        self.0.set(self.0.get() + delta);
    }
}

impl Clock for SimpleTestClock {
    fn now(&mut self) -> Time {
        self.0.get()
    }

    fn now_ticks(&mut self) -> TimeTicks {
        unreachable!("the properties read their tick clock from their task runner")
    }
}

struct HttpServerPropertiesTest {
    task_environment: Rc<SingleThreadTaskRunner>,
    test_clock: SimpleTestClock,
    network_anonymization_key1: NetworkAnonymizationKey,
    network_anonymization_key2: NetworkAnonymizationKey,
    /// Disables kPartitionConnectionsByNetworkIsolationKey before `impl_` is made, which reads it.
    _disabled_features: ScopedPartitionConnectionsByNetworkIsolationKey,
    impl_: HttpServerProperties,
}

impl HttpServerPropertiesTest {
    fn new() -> Self {
        let disabled_features = ScopedPartitionConnectionsByNetworkIsolationKey::new(false);
        let task_environment = SingleThreadTaskRunner::new(Time::UNIX_EPOCH, TimeTicks::default());
        let test_clock = SimpleTestClock(Rc::new(Cell::new(Time::default())));
        let impl_ = HttpServerProperties::new(Box::new(test_clock.clone()), &task_environment);
        // Some random time.
        test_clock.advance(seconds(12345));
        Self {
            task_environment,
            test_clock,
            network_anonymization_key1: NetworkAnonymizationKey::create_same_site(
                "https://foo.test",
            ),
            network_anonymization_key2: NetworkAnonymizationKey::create_same_site(
                "https://bar.test",
            ),
            _disabled_features: disabled_features,
            impl_,
        }
    }

    /// Another HttpServerProperties on the fixture's clocks, reading the features in force now.
    fn new_properties(&self) -> HttpServerProperties {
        HttpServerProperties::new(Box::new(self.test_clock.clone()), &self.task_environment)
    }

    fn fast_forward_by(&self, delta: TimeDelta) {
        self.task_environment.fast_forward_by(delta);
    }

    fn now_ticks(&self) -> TimeTicks {
        self.task_environment.now_ticks()
    }

    fn has_alternative_service(
        &self,
        origin: &SchemeHostPort,
        network_anonymization_key: &NetworkAnonymizationKey,
    ) -> bool {
        !self
            .impl_
            .get_alternative_service_infos(origin, network_anonymization_key)
            .is_empty()
    }

    fn set_alternative_service(
        &self,
        origin: &SchemeHostPort,
        alternative_service: &AlternativeService,
    ) {
        let expiration = self.test_clock.now() + days(1);
        if alternative_service.protocol == Some(NextProto::Quic) {
            self.impl_.set_quic_alternative_service(
                origin,
                &nak(),
                alternative_service,
                expiration,
                &default_supported_quic_versions(),
            );
        } else {
            self.impl_.set_http2_alternative_service(
                origin,
                &nak(),
                alternative_service,
                expiration,
            );
        }
    }

    fn infos(
        &self,
        origin: &SchemeHostPort,
        network_anonymization_key: &NetworkAnonymizationKey,
    ) -> AlternativeServiceInfoVector {
        self.impl_
            .get_alternative_service_infos(origin, network_anonymization_key)
    }
}

/// ExpectHttp11Required: required, and MaybeForceHTTP11 leaves HTTP/1.1 alone in the ALPN list.
fn expect_http11_required(
    properties: &HttpServerProperties,
    server: &SchemeHostPort,
    nak: &NetworkAnonymizationKey,
) {
    assert!(
        properties.requires_http11(server, nak),
        "{server:?} requires HTTP/1.1"
    );
    let mut ssl_config = SslConfig::https();
    ssl_config.alpn_protos = vec![NextProto::Http2, NextProto::Http11];
    properties.maybe_force_http11(server, nak, &mut ssl_config);
    assert_eq!(ssl_config.alpn_protos, [NextProto::Http11]);
}

/// ExpectHttp11NotRequired: not required, and MaybeForceHTTP11 leaves the ALPN list as it was.
fn expect_http11_not_required(
    properties: &HttpServerProperties,
    server: &SchemeHostPort,
    nak: &NetworkAnonymizationKey,
) {
    assert!(
        !properties.requires_http11(server, nak),
        "{server:?} does not require HTTP/1.1"
    );
    let mut ssl_config = SslConfig::https();
    ssl_config.alpn_protos = vec![NextProto::Http2, NextProto::Http11];
    properties.maybe_force_http11(server, nak, &mut ssl_config);
    assert_eq!(
        ssl_config.alpn_protos,
        [NextProto::Http2, NextProto::Http11]
    );
}

/// The map's servers, the most recent first, each key's NetworkAnonymizationKey asserted empty.
fn servers_in_mru_order(properties: &HttpServerProperties) -> Vec<SchemeHostPort> {
    properties
        .server_info_map()
        .into_iter()
        .map(|(key, _)| {
            assert!(key.network_anonymization_key.is_empty());
            key.server
        })
        .collect()
}

/// A ServerInfoMap entry's alternative services set as ServerInfoMap::GetOrPut's caller sets them.
fn put_alternative_services(
    map: &mut ServerInfoMap,
    key: ServerInfoMapKey,
    infos: AlternativeServiceInfoVector,
) {
    if map.get(&key).is_none() {
        map.put(key.clone(), Default::default());
    }
    map.get(&key)
        .expect("the entry was just put")
        .alternative_services = Some(infos);
}

#[test]
fn set_supports_spdy() {
    let t = HttpServerPropertiesTest::new();
    let https_www_server = shp("https", "www.google.com", 443);
    let http_photo_server = shp("http", "photos.google.com", 80);
    let https_mail_server = shp("https", "mail.google.com", 443);
    // A port equal to the scheme's default drops out of Serialize().
    let http_google_server = shp("http", "www.google.com", 443);
    let https_photos_server = shp("https", "photos.google.com", 443);
    let valid_google_server =
        SchemeHostPort::from_url(&Url::parse("https://www.google.com", None).expect("an address"));

    t.impl_.set_supports_spdy(&https_www_server, &nak(), true);
    t.impl_.set_supports_spdy(&http_photo_server, &nak(), true);
    t.impl_.set_supports_spdy(&https_mail_server, &nak(), false);
    let check = |server: &SchemeHostPort, expected: bool| {
        assert_eq!(
            t.impl_.get_supports_spdy(server, &nak()),
            expected,
            "{server:?}"
        );
        assert_eq!(
            t.impl_.supports_request_priority(server, &nak()),
            expected,
            "{server:?}"
        );
    };
    check(&https_www_server, true);
    check(&http_photo_server, true);
    check(&https_mail_server, false);
    check(&http_google_server, false);
    check(&https_photos_server, false);
    check(&valid_google_server, true);

    // Flip two servers' values.
    t.impl_.set_supports_spdy(&https_www_server, &nak(), false);
    t.impl_.set_supports_spdy(&https_mail_server, &nak(), true);
    check(&https_www_server, false);
    check(&https_mail_server, true);
}

#[test]
fn set_supports_spdy_with_network_isolation_key() {
    let t = HttpServerPropertiesTest::new();
    let server = shp("https", "foo.test", 443);
    let check =
        |properties: &HttpServerProperties, key: &NetworkAnonymizationKey, expected: bool| {
            assert_eq!(
                properties.get_supports_spdy(&server, key),
                expected,
                "{key:?}"
            );
            assert_eq!(
                properties.supports_request_priority(&server, key),
                expected,
                "{key:?}"
            );
        };

    check(&t.impl_, &t.network_anonymization_key1, false);
    check(&t.impl_, &nak(), false);

    // Without keys in use, a NetworkAnonymizationKey has no effect.
    for network_anonymization_key_to_set in [nak(), t.network_anonymization_key1.clone()] {
        t.impl_
            .set_supports_spdy(&server, &network_anonymization_key_to_set, true);
        check(&t.impl_, &t.network_anonymization_key1, true);
        check(&t.impl_, &nak(), true);

        t.impl_
            .set_supports_spdy(&server, &network_anonymization_key_to_set, false);
        check(&t.impl_, &t.network_anonymization_key1, false);
        check(&t.impl_, &nak(), false);
    }

    // With keys in use, the key is respected. The properties read the feature when made.
    let _feature = ScopedPartitionConnectionsByNetworkIsolationKey::new(true);
    let properties = t.new_properties();

    check(&properties, &t.network_anonymization_key1, false);
    check(&properties, &nak(), false);

    properties.set_supports_spdy(&server, &t.network_anonymization_key1, true);
    check(&properties, &t.network_anonymization_key1, true);
    check(&properties, &nak(), false);

    properties.set_supports_spdy(&server, &nak(), true);
    check(&properties, &t.network_anonymization_key1, true);
    check(&properties, &nak(), true);

    properties.set_supports_spdy(&server, &t.network_anonymization_key1, false);
    check(&properties, &t.network_anonymization_key1, false);
    check(&properties, &nak(), true);

    properties.set_supports_spdy(&server, &nak(), false);
    check(&properties, &t.network_anonymization_key1, false);
    check(&properties, &nak(), false);
}

#[test]
fn load_supports_spdy() {
    let t = HttpServerPropertiesTest::new();
    let supports_spdy = super::http_server_properties::ServerInfo {
        supports_spdy: Some(true),
        ..Default::default()
    };
    let no_spdy = super::http_server_properties::ServerInfo {
        supports_spdy: Some(false),
        ..Default::default()
    };

    let spdy_server_google = shp("https", "www.google.com", 443);
    let spdy_server_photos = shp("https", "photos.google.com", 443);
    let spdy_server_docs = shp("https", "docs.google.com", 443);
    let spdy_server_mail = shp("https", "mail.google.com", 443);

    // Loading an empty map.
    t.impl_.on_server_info_loaded(new_server_info_map());
    assert!(!t.impl_.get_supports_spdy(&spdy_server_google, &nak()));

    // Loading google, which speaks HTTP/2, and photos, which does not.
    let mut spdy_servers1 = new_server_info_map();
    spdy_servers1.put(
        create_simple_key(&spdy_server_google),
        supports_spdy.clone(),
    );
    spdy_servers1.put(create_simple_key(&spdy_server_photos), no_spdy.clone());
    t.impl_.on_server_info_loaded(spdy_servers1);
    // These reads change the recency order.
    assert!(t.impl_.get_supports_spdy(&spdy_server_google, &nak()));
    assert!(!t.impl_.get_supports_spdy(&spdy_server_photos, &nak()));

    let entries = |expected: &[(&SchemeHostPort, bool)]| {
        let map = t.impl_.server_info_map();
        assert_eq!(map.len(), expected.len());
        for ((key, info), (server, spdy)) in map.iter().zip(expected) {
            assert_eq!(key.server, **server);
            assert!(key.network_anonymization_key.is_empty());
            assert_eq!(info.supports_spdy, Some(*spdy), "{server:?}");
        }
    };
    entries(&[(&spdy_server_photos, false), (&spdy_server_google, true)]);

    // Loading mail and docs: the entries already in memory go ahead of the loaded ones.
    let mut spdy_servers2 = new_server_info_map();
    spdy_servers2.put(create_simple_key(&spdy_server_mail), supports_spdy.clone());
    spdy_servers2.put(create_simple_key(&spdy_server_docs), supports_spdy.clone());
    t.impl_.on_server_info_loaded(spdy_servers2);
    entries(&[
        (&spdy_server_photos, false),
        (&spdy_server_google, true),
        (&spdy_server_docs, true),
        (&spdy_server_mail, true),
    ]);

    // Read in reverse recency order, which leaves the order as it is.
    assert!(t.impl_.get_supports_spdy(&spdy_server_mail, &nak()));
    assert!(t.impl_.get_supports_spdy(&spdy_server_docs, &nak()));
    assert!(t.impl_.get_supports_spdy(&spdy_server_google, &nak()));
    assert!(!t.impl_.get_supports_spdy(&spdy_server_photos, &nak()));

    // Loaded values win over learnt ones, and the recency order stays.
    let mut spdy_servers3 = new_server_info_map();
    spdy_servers3.put(create_simple_key(&spdy_server_mail), no_spdy);
    spdy_servers3.put(create_simple_key(&spdy_server_photos), supports_spdy);
    t.impl_.on_server_info_loaded(spdy_servers3);
    entries(&[
        (&spdy_server_photos, true),
        (&spdy_server_google, true),
        (&spdy_server_docs, true),
        (&spdy_server_mail, false),
    ]);

    assert!(!t.impl_.get_supports_spdy(&spdy_server_mail, &nak()));
    assert!(t.impl_.get_supports_spdy(&spdy_server_docs, &nak()));
    assert!(t.impl_.get_supports_spdy(&spdy_server_google, &nak()));
    assert!(t.impl_.get_supports_spdy(&spdy_server_photos, &nak()));
}

#[test]
fn supports_request_priority() {
    let t = HttpServerPropertiesTest::new();
    let spdy_server_empty = shp("https", "", 443);
    assert!(
        !t.impl_
            .supports_request_priority(&spdy_server_empty, &nak())
    );

    // www.google.com:443 speaks HTTP/2.
    let spdy_server_google = shp("https", "www.google.com", 443);
    t.impl_.set_supports_spdy(&spdy_server_google, &nak(), true);
    assert!(
        t.impl_
            .supports_request_priority(&spdy_server_google, &nak())
    );

    // mail.google.com:443 does not.
    let spdy_server_mail = shp("https", "mail.google.com", 443);
    assert!(!t.impl_.supports_request_priority(&spdy_server_mail, &nak()));

    // docs.google.com:443 does.
    let spdy_server_docs = shp("https", "docs.google.com", 443);
    t.impl_.set_supports_spdy(&spdy_server_docs, &nak(), true);
    assert!(t.impl_.supports_request_priority(&spdy_server_docs, &nak()));

    // www.youtube.com:443 has a QUIC alternative.
    let youtube_server = shp("https", "www.youtube.com", 443);
    let alternative_service1 = alt(NextProto::Quic, "www.youtube.com", 443);
    t.set_alternative_service(&youtube_server, &alternative_service1);
    assert!(t.impl_.supports_request_priority(&youtube_server, &nak()));

    // www.example.com:443 has two alternatives, one of them QUIC.
    let example_server = shp("https", "www.example.com", 443);
    let alternative_service2 = alt(NextProto::Http2, "", 443);
    t.set_alternative_service(&example_server, &alternative_service2);
    t.set_alternative_service(&example_server, &alternative_service1);
    assert!(t.impl_.supports_request_priority(&example_server, &nak()));

    // Nothing else changed.
    assert!(
        t.impl_
            .supports_request_priority(&spdy_server_google, &nak())
    );
    assert!(!t.impl_.supports_request_priority(&spdy_server_mail, &nak()));
    assert!(t.impl_.supports_request_priority(&spdy_server_docs, &nak()));
    assert!(t.impl_.supports_request_priority(&youtube_server, &nak()));
    assert!(t.impl_.supports_request_priority(&example_server, &nak()));
}

#[test]
fn clear_supports_spdy() {
    let t = HttpServerPropertiesTest::new();
    let spdy_server_google = shp("https", "www.google.com", 443);
    t.impl_.set_supports_spdy(&spdy_server_google, &nak(), true);
    let spdy_server_mail = shp("https", "mail.google.com", 443);
    t.impl_.set_supports_spdy(&spdy_server_mail, &nak(), true);

    assert!(t.impl_.get_supports_spdy(&spdy_server_google, &nak()));
    assert!(t.impl_.get_supports_spdy(&spdy_server_mail, &nak()));

    let callback_invoked = Rc::new(Cell::new(false));
    let invoked = callback_invoked.clone();
    t.impl_.clear(Some(Box::new(move || invoked.set(true))));
    assert!(!t.impl_.get_supports_spdy(&spdy_server_google, &nak()));
    assert!(!t.impl_.get_supports_spdy(&spdy_server_mail, &nak()));

    // The callback runs as a posted task.
    assert!(!callback_invoked.get());
    t.task_environment.run_until_idle();
    assert!(callback_invoked.get());
}

#[test]
fn mru_of_server_info_map() {
    let t = HttpServerPropertiesTest::new();
    let spdy_server_google = shp("https", "www.google.com", 443);
    let spdy_server_mail = shp("https", "mail.google.com", 443);

    t.impl_.set_supports_spdy(&spdy_server_google, &nak(), true);
    assert_eq!(
        servers_in_mru_order(&t.impl_),
        std::slice::from_ref(&spdy_server_google)
    );

    t.impl_.set_supports_spdy(&spdy_server_mail, &nak(), true);
    assert_eq!(
        servers_in_mru_order(&t.impl_),
        [spdy_server_mail.clone(), spdy_server_google.clone()]
    );

    // Reading google makes it the most recent.
    assert!(t.impl_.get_supports_spdy(&spdy_server_google, &nak()));
    assert_eq!(
        servers_in_mru_order(&t.impl_),
        [spdy_server_google, spdy_server_mail]
    );
}

// AlternateProtocolServerPropertiesTest is HttpServerPropertiesTest.

#[test]
fn alternate_protocol_basic() {
    let t = HttpServerPropertiesTest::new();
    let test_server = shp("http", "foo", 80);
    assert!(!t.has_alternative_service(&test_server, &nak()));

    let alternative_service = alt(NextProto::Http2, "foo", 443);
    t.set_alternative_service(&test_server, &alternative_service);
    let alternative_service_info_vector = t.infos(&test_server, &nak());
    assert_eq!(1, alternative_service_info_vector.len());
    assert_eq!(
        alternative_service,
        *alternative_service_info_vector[0].alternative_service()
    );

    t.impl_.clear(None);
    assert!(!t.has_alternative_service(&test_server, &nak()));
}

#[test]
fn alternate_protocol_exclude_origin() {
    let t = HttpServerPropertiesTest::new();
    let expiration = t.test_clock.now() + days(1);
    // Same host, same port, TCP: ignored.
    let alternative_service_info1 = AlternativeServiceInfo::create_http2_alternative_service_info(
        alt(NextProto::Http2, "foo", 443),
        expiration,
    );
    // Another host: returned.
    let alternative_service_info2 = AlternativeServiceInfo::create_http2_alternative_service_info(
        alt(NextProto::Http2, "bar", 443),
        expiration,
    );
    // Another port: returned too.
    let alternative_service_info3 = AlternativeServiceInfo::create_http2_alternative_service_info(
        alt(NextProto::Http2, "foo", 80),
        expiration,
    );
    // QUIC: returned too.
    let alternative_service_info4 = AlternativeServiceInfo::create_quic_alternative_service_info(
        alt(NextProto::Quic, "foo", 443),
        expiration,
        default_supported_quic_versions(),
    );
    let alternative_service_info_vector = vec![
        alternative_service_info1,
        alternative_service_info2.clone(),
        alternative_service_info3.clone(),
        alternative_service_info4.clone(),
    ];

    let test_server = shp("https", "foo", 443);
    t.impl_
        .set_alternative_services(&test_server, &nak(), &alternative_service_info_vector);

    assert_eq!(
        t.infos(&test_server, &nak()),
        [
            alternative_service_info2,
            alternative_service_info3,
            alternative_service_info4
        ]
    );
}

#[test]
fn alternate_protocol_set() {
    let t = HttpServerPropertiesTest::new();
    // test_server1's alternative service stays, since the loaded map has no entry for it.
    let test_server1 = shp("http", "foo1", 80);
    let alternative_service1 = alt(NextProto::Http2, "bar1", 443);
    let now = t.test_clock.now();
    let expiration1 = now + days(1);
    // The memory's first entry.
    t.impl_.set_http2_alternative_service(
        &test_server1,
        &nak(),
        &alternative_service1,
        expiration1,
    );

    // test_server2's is overwritten, since the loaded map has an entry for it.
    let alternative_service2 = alt(NextProto::Http2, "bar2", 443);
    let expiration2 = now + days(2);
    let test_server2 = shp("http", "foo2", 80);
    // The memory's 0th entry.
    t.impl_.set_alternative_services(
        &test_server2,
        &nak(),
        &vec![
            AlternativeServiceInfo::create_http2_alternative_service_info(
                alternative_service2,
                expiration2,
            ),
        ],
    );

    // The map to load.
    let mut server_info_map = new_server_info_map();
    let alternative_service3 = alt(NextProto::Http2, "bar3", 123);
    let expiration3 = now + days(3);
    // The preferences' data for the 0th entry.
    put_alternative_services(
        &mut server_info_map,
        create_simple_key(&test_server2),
        vec![
            AlternativeServiceInfo::create_http2_alternative_service_info(
                alternative_service3.clone(),
                expiration3,
            ),
        ],
    );

    let test_server3 = shp("http", "foo3", 80);
    let alternative_service4 = alt(NextProto::Http2, "bar4", 1234);
    let expiration4 = now + days(4);
    // An old entry from the preferences, which goes to the end of the recency list.
    put_alternative_services(
        &mut server_info_map,
        create_simple_key(&test_server3),
        vec![
            AlternativeServiceInfo::create_http2_alternative_service_info(
                alternative_service4.clone(),
                expiration4,
            ),
        ],
    );

    // The recency order is test_server2, test_server1, test_server3.
    t.impl_.on_server_info_loaded(server_info_map);

    let map = t.impl_.server_info_map();
    assert_eq!(3, map.len());
    for ((key, info), (server, service, expiration)) in map.iter().zip([
        (&test_server2, &alternative_service3, expiration3),
        (&test_server1, &alternative_service1, expiration1),
        (&test_server3, &alternative_service4, expiration4),
    ]) {
        assert_eq!(key.server, *server);
        assert!(key.network_anonymization_key.is_empty());
        let service_info = info
            .alternative_services
            .as_ref()
            .expect("the entry has alternative services");
        assert_eq!(1, service_info.len());
        assert_eq!(*service, *service_info[0].alternative_service());
        assert_eq!(expiration, service_info[0].expiration());
    }
}

#[test]
fn alternate_protocol_set_web_sockets() {
    let t = HttpServerPropertiesTest::new();
    // https and wss are one server, as are http and ws.
    let https_server = shp("https", "www.test.com", 443);
    let wss_server = shp("wss", "www.test.com", 443);
    let http_server = shp("http", "www.test.com", 443);
    let ws_server = shp("ws", "www.test.com", 443);

    let alternative_service = alt(NextProto::Http2, "bar", 443);
    let counts = |expected: [usize; 4]| {
        assert_eq!(
            [
                t.infos(&https_server, &nak()).len(),
                t.infos(&wss_server, &nak()).len(),
                t.infos(&http_server, &nak()).len(),
                t.infos(&ws_server, &nak()).len(),
            ],
            expected
        );
    };

    counts([0, 0, 0, 0]);

    t.set_alternative_service(&wss_server, &alternative_service);
    counts([1, 1, 0, 0]);

    t.set_alternative_service(&http_server, &alternative_service);
    counts([1, 1, 1, 1]);

    t.impl_
        .set_alternative_services(&https_server, &nak(), &AlternativeServiceInfoVector::new());
    counts([0, 0, 1, 1]);

    t.impl_
        .set_alternative_services(&ws_server, &nak(), &AlternativeServiceInfoVector::new());
    counts([0, 0, 0, 0]);
}

#[test]
fn alternate_protocol_set_with_network_isolation_key() {
    let t = HttpServerPropertiesTest::new();
    let server = shp("https", "foo.test", 443);
    let alternative_services = vec![
        AlternativeServiceInfo::create_http2_alternative_service_info(
            alt(NextProto::Http2, "foo", 443),
            t.test_clock.now() + days(1),
        ),
    ];
    let key1 = t.network_anonymization_key1.clone();

    assert!(t.infos(&server, &key1).is_empty());
    assert!(t.infos(&server, &nak()).is_empty());

    // Without keys in use, a NetworkAnonymizationKey has no effect.
    for network_anonymization_key_to_set in [nak(), key1.clone()] {
        t.impl_.set_alternative_services(
            &server,
            &network_anonymization_key_to_set,
            &alternative_services,
        );
        assert_eq!(alternative_services, t.infos(&server, &key1));
        assert_eq!(alternative_services, t.infos(&server, &nak()));

        t.impl_.set_alternative_services(
            &server,
            &network_anonymization_key_to_set,
            &AlternativeServiceInfoVector::new(),
        );
        assert!(t.infos(&server, &key1).is_empty());
        assert!(t.infos(&server, &nak()).is_empty());
    }

    // With keys in use, the key is respected.
    let _feature = ScopedPartitionConnectionsByNetworkIsolationKey::new(true);
    let properties = t.new_properties();
    let infos =
        |key: &NetworkAnonymizationKey| properties.get_alternative_service_infos(&server, key);

    properties.set_alternative_services(&server, &key1, &alternative_services);
    assert_eq!(alternative_services, infos(&key1));
    assert!(infos(&nak()).is_empty());

    properties.set_alternative_services(&server, &nak(), &alternative_services);
    assert_eq!(alternative_services, infos(&key1));
    assert_eq!(alternative_services, infos(&nak()));

    properties.set_alternative_services(&server, &key1, &AlternativeServiceInfoVector::new());
    assert!(infos(&key1).is_empty());
    assert_eq!(alternative_services, infos(&nak()));

    properties.set_alternative_services(&server, &nak(), &AlternativeServiceInfoVector::new());
    assert!(infos(&key1).is_empty());
    assert!(infos(&nak()).is_empty());
}

/// Loading server info does not crash on an alternative service with an empty host (crbug.com/504032).
#[test]
fn alternate_protocol_set_with_empty_hostname() {
    let t = HttpServerPropertiesTest::new();
    let server = shp("https", "foo", 443);
    let alternative_service_with_empty_hostname = alt(NextProto::Http2, "", 1234);
    let alternative_service_with_foo_hostname = alt(NextProto::Http2, "foo", 1234);
    t.set_alternative_service(&server, &alternative_service_with_empty_hostname);
    t.impl_
        .mark_alternative_service_broken(&alternative_service_with_foo_hostname, &nak());

    t.impl_.on_server_info_loaded(new_server_info_map());

    assert!(
        t.impl_
            .is_alternative_service_broken(&alternative_service_with_foo_hostname, &nak())
    );
    let alternative_service_info_vector = t.infos(&server, &nak());
    assert_eq!(1, alternative_service_info_vector.len());
    assert_eq!(
        alternative_service_with_foo_hostname,
        *alternative_service_info_vector[0].alternative_service()
    );
}

/// GetAlternativeServiceInfos removes an entry whose list it empties.
#[test]
fn alternate_protocol_empty_vector() {
    let t = HttpServerPropertiesTest::new();
    let server = shp("https", "foo", 443);
    let alternative_service = alt(NextProto::Http2, "bar", 443);
    let expiration = t.test_clock.now() - days(1);
    let alternative_service_info = AlternativeServiceInfo::create_http2_alternative_service_info(
        alternative_service,
        expiration,
    );
    let mut server_info_map = new_server_info_map();
    put_alternative_services(
        &mut server_info_map,
        create_simple_key(&server),
        vec![alternative_service_info.clone()],
    );

    // One key with one expired alternative service.
    t.impl_.on_server_info_loaded(server_info_map);

    // The read removes the expired service, emptying the server's list.
    assert!(t.infos(&server, &nak()).is_empty());

    // The read removed the key, and setting does not crash.
    t.impl_
        .set_alternative_services(&server, &nak(), &vec![alternative_service_info]);

    // The server still has no alternative service.
    assert!(t.infos(&server, &nak()).is_empty());
}

/// The same for the canonical host (crbug.com/516486).
#[test]
fn alternate_protocol_empty_vector_for_canonical() {
    let t = HttpServerPropertiesTest::new();
    let server = shp("https", "foo.c.youtube.com", 443);
    let canonical_server = shp("https", "bar.c.youtube.com", 443);
    let alternative_service = alt(NextProto::Http2, "", 443);
    let expiration = t.test_clock.now() - days(1);
    let alternative_service_info = AlternativeServiceInfo::create_http2_alternative_service_info(
        alternative_service,
        expiration,
    );
    let mut server_info_map = new_server_info_map();
    put_alternative_services(
        &mut server_info_map,
        create_simple_key(&canonical_server),
        vec![alternative_service_info.clone()],
    );

    t.impl_.on_server_info_loaded(server_info_map);

    // Reading the server's empties its canonical host's list.
    assert!(t.infos(&server, &nak()).is_empty());

    // Setting does not crash.
    t.impl_
        .set_alternative_services(&canonical_server, &nak(), &vec![alternative_service_info]);

    // The canonical host still has no alternative service.
    assert!(t.infos(&canonical_server, &nak()).is_empty());
}

#[test]
fn alternate_protocol_clear_server_with_canonical() {
    let t = HttpServerPropertiesTest::new();
    let server = shp("https", "foo.c.youtube.com", 443);
    let canonical_server = shp("https", "bar.c.youtube.com", 443);
    let alternative_service = alt(NextProto::Quic, "", 443);
    let expiration = t.test_clock.now() + days(1);
    let alternative_service_info = AlternativeServiceInfo::create_quic_alternative_service_info(
        alternative_service,
        expiration,
        default_supported_quic_versions(),
    );

    t.impl_
        .set_alternative_services(&canonical_server, &nak(), &vec![alternative_service_info]);

    // The canonical host's service is the other server's.
    let alternative_service_info_vector = t.infos(&server, &nak());
    assert_eq!(1, alternative_service_info_vector.len());
    assert_eq!(
        Some(NextProto::Quic),
        alternative_service_info_vector[0]
            .alternative_service()
            .protocol
    );
    assert_eq!(
        443,
        alternative_service_info_vector[0]
            .alternative_service()
            .port
    );

    // Clearing the other server's alternatives stays cleared.
    t.impl_
        .set_alternative_services(&server, &nak(), &AlternativeServiceInfoVector::new());

    assert!(t.infos(&server, &nak()).is_empty());
}

#[test]
fn alternate_protocol_mru_of_get_alternative_service_infos() {
    let t = HttpServerPropertiesTest::new();
    let test_server1 = shp("http", "foo1", 80);
    let alternative_service1 = alt(NextProto::Http2, "foo1", 443);
    t.set_alternative_service(&test_server1, &alternative_service1);
    let test_server2 = shp("http", "foo2", 80);
    let alternative_service2 = alt(NextProto::Http2, "foo2", 1234);
    t.set_alternative_service(&test_server2, &alternative_service2);

    let first = |server: &SchemeHostPort, service: &AlternativeService| {
        let map = t.impl_.server_info_map();
        let (key, info) = &map[0];
        assert_eq!(key.server, *server);
        assert!(key.network_anonymization_key.is_empty());
        let services = info
            .alternative_services
            .as_ref()
            .expect("alternative services");
        assert_eq!(1, services.len());
        assert_eq!(*service, *services[0].alternative_service());
    };
    first(&test_server2, &alternative_service2);

    let alternative_service_info_vector = t.infos(&test_server1, &nak());
    assert_eq!(1, alternative_service_info_vector.len());
    assert_eq!(
        alternative_service1,
        *alternative_service_info_vector[0].alternative_service()
    );

    // The read reorders the map.
    first(&test_server1, &alternative_service1);
}

/// SetBroken and SetBrokenUntilDefaultNetworkChanges: a broken alternative service is still returned and still
/// set, and stays broken.
fn alternate_protocol_set_broken_case(until_default_network_changes: bool) {
    let t = HttpServerPropertiesTest::new();
    let test_server = shp("http", "foo", 80);
    let alternative_service1 = alt(NextProto::Http2, "foo", 443);
    t.set_alternative_service(&test_server, &alternative_service1);
    let services = |t: &HttpServerPropertiesTest| -> Vec<AlternativeService> {
        t.infos(&test_server, &nak())
            .iter()
            .map(|info| info.alternative_service().clone())
            .collect()
    };
    assert_eq!(services(&t), std::slice::from_ref(&alternative_service1));
    assert!(
        !t.impl_
            .is_alternative_service_broken(&alternative_service1, &nak())
    );

    // The broken service is still returned.
    if until_default_network_changes {
        t.impl_
            .mark_alternative_service_broken_until_default_network_changes(
                &alternative_service1,
                &nak(),
            );
    } else {
        t.impl_
            .mark_alternative_service_broken(&alternative_service1, &nak());
    }
    assert_eq!(services(&t), std::slice::from_ref(&alternative_service1));
    assert!(
        t.impl_
            .is_alternative_service_broken(&alternative_service1, &nak())
    );

    // SetAlternativeServices keeps a broken service in the map.
    let expiration = t.test_clock.now() + days(1);
    let alternative_service2 = alt(NextProto::Http2, "foo", 1234);
    t.impl_.set_alternative_services(
        &test_server,
        &nak(),
        &vec![
            AlternativeServiceInfo::create_http2_alternative_service_info(
                alternative_service1.clone(),
                expiration,
            ),
            AlternativeServiceInfo::create_http2_alternative_service_info(
                alternative_service2.clone(),
                expiration,
            ),
        ],
    );
    assert_eq!(
        services(&t),
        [alternative_service1.clone(), alternative_service2.clone()]
    );
    assert!(
        t.impl_
            .is_alternative_service_broken(&alternative_service1, &nak())
    );
    assert!(
        !t.impl_
            .is_alternative_service_broken(&alternative_service2, &nak())
    );

    // So does SetAlternativeService.
    t.set_alternative_service(&test_server, &alternative_service1);
    assert_eq!(services(&t), std::slice::from_ref(&alternative_service1));
    assert!(
        t.impl_
            .is_alternative_service_broken(&alternative_service1, &nak())
    );
}

#[test]
fn alternate_protocol_set_broken() {
    alternate_protocol_set_broken_case(false);
}

#[test]
fn alternate_protocol_set_broken_until_default_network_changes() {
    alternate_protocol_set_broken_case(true);
}

/// MaxAge and MaxAgeCanonical: an alternative that expired a day ago is not returned, one expiring in a day is.
fn alternate_protocol_max_age_case(set_on: SchemeHostPort, read_from: SchemeHostPort) {
    let t = HttpServerPropertiesTest::new();
    let now = t.test_clock.now();
    let one_day = days(1);
    let alternative_service1 = alt(NextProto::Http2, "foo", 443);
    let alternative_service2 = alt(NextProto::Http2, "bar", 1234);
    t.impl_.set_alternative_services(
        &set_on,
        &nak(),
        &vec![
            AlternativeServiceInfo::create_http2_alternative_service_info(
                alternative_service1,
                now - one_day,
            ),
            AlternativeServiceInfo::create_http2_alternative_service_info(
                alternative_service2.clone(),
                now + one_day,
            ),
        ],
    );

    let alternative_service_info_vector2 = t.infos(&read_from, &nak());
    assert_eq!(1, alternative_service_info_vector2.len());
    assert_eq!(
        alternative_service2,
        *alternative_service_info_vector2[0].alternative_service()
    );
}

#[test]
fn alternate_protocol_max_age() {
    alternate_protocol_max_age_case(shp("http", "foo", 80), shp("http", "foo", 80));
}

#[test]
fn alternate_protocol_max_age_canonical() {
    alternate_protocol_max_age_case(
        shp("https", "bar.c.youtube.com", 443),
        shp("https", "foo.c.youtube.com", 443),
    );
}

/// The first map entry's server and alternative services.
fn expect_first_entry(
    properties: &HttpServerProperties,
    server: &SchemeHostPort,
    services: &[&AlternativeService],
) {
    let map = properties.server_info_map();
    let (key, info) = map.first().expect("the map has an entry");
    assert_eq!(key.server, *server);
    assert!(key.network_anonymization_key.is_empty());
    let alternative_services = info
        .alternative_services
        .as_ref()
        .expect("alternative services");
    let actual: Vec<&AlternativeService> = alternative_services
        .iter()
        .map(AlternativeServiceInfo::alternative_service)
        .collect();
    assert_eq!(actual, services);
}

#[test]
fn alternate_protocol_alternative_service_with_scheme() {
    let t = HttpServerPropertiesTest::new();
    let alternative_service1 = alt(NextProto::Http2, "foo", 443);
    let expiration = t.test_clock.now() + days(1);
    let alternative_service2 = alt(NextProto::Http2, "bar", 1234);
    let alternative_service_info_vector = vec![
        AlternativeServiceInfo::create_http2_alternative_service_info(
            alternative_service1.clone(),
            expiration,
        ),
        AlternativeServiceInfo::create_http2_alternative_service_info(
            alternative_service2.clone(),
            expiration,
        ),
    ];
    // The list for http_server.
    let http_server = shp("http", "foo", 80);
    t.impl_
        .set_alternative_services(&http_server, &nak(), &alternative_service_info_vector);
    expect_first_entry(
        &t.impl_,
        &http_server,
        &[&alternative_service1, &alternative_service2],
    );

    // None for https_server.
    let https_server = shp("https", "foo", 80);
    assert_eq!(0, t.infos(&https_server, &nak()).len());

    // The list for https_server.
    t.impl_
        .set_alternative_services(&https_server, &nak(), &alternative_service_info_vector);
    assert_eq!(2, t.infos(&https_server, &nak()).len());
    assert_eq!(2, t.infos(&http_server, &nak()).len());

    // Clearing http_server's.
    t.impl_
        .set_alternative_services(&http_server, &nak(), &AlternativeServiceInfoVector::new());
    assert_eq!(0, t.infos(&http_server, &nak()).len());
    assert_eq!(2, t.infos(&https_server, &nak()).len());
}

#[test]
fn alternate_protocol_clear_alternative_services() {
    let t = HttpServerPropertiesTest::new();
    let alternative_service1 = alt(NextProto::Http2, "foo", 443);
    let expiration = t.test_clock.now() + days(1);
    let alternative_service2 = alt(NextProto::Http2, "bar", 1234);
    let test_server = shp("http", "foo", 80);
    t.impl_.set_alternative_services(
        &test_server,
        &nak(),
        &vec![
            AlternativeServiceInfo::create_http2_alternative_service_info(
                alternative_service1.clone(),
                expiration,
            ),
            AlternativeServiceInfo::create_http2_alternative_service_info(
                alternative_service2.clone(),
                expiration,
            ),
        ],
    );
    expect_first_entry(
        &t.impl_,
        &test_server,
        &[&alternative_service1, &alternative_service2],
    );

    t.impl_
        .set_alternative_services(&test_server, &nak(), &AlternativeServiceInfoVector::new());
    assert!(t.impl_.server_info_map().is_empty());
}

/// A broken alternative service an origin maps to carries meaning, so SetAlternativeService keeps it, and it
/// shadows the canonical host's.
#[test]
fn alternate_protocol_broken_shadows_canonical() {
    let t = HttpServerPropertiesTest::new();
    let test_server = shp("https", "foo.c.youtube.com", 443);
    let canonical_server = shp("https", "bar.c.youtube.com", 443);
    let canonical_alternative_service = alt(NextProto::Quic, "bar.c.youtube.com", 1234);
    t.set_alternative_service(&canonical_server, &canonical_alternative_service);
    let alternative_service_info_vector = t.infos(&test_server, &nak());
    assert_eq!(1, alternative_service_info_vector.len());
    assert_eq!(
        canonical_alternative_service,
        *alternative_service_info_vector[0].alternative_service()
    );

    let broken_alternative_service = alt(NextProto::Http2, "foo", 443);
    t.impl_
        .mark_alternative_service_broken(&broken_alternative_service, &nak());
    assert!(
        t.impl_
            .is_alternative_service_broken(&broken_alternative_service, &nak())
    );

    t.set_alternative_service(&test_server, &broken_alternative_service);
    let alternative_service_info_vector = t.infos(&test_server, &nak());
    assert_eq!(1, alternative_service_info_vector.len());
    assert_eq!(
        broken_alternative_service,
        *alternative_service_info_vector[0].alternative_service()
    );
    assert!(
        t.impl_
            .is_alternative_service_broken(&broken_alternative_service, &nak())
    );
}

#[test]
fn alternate_protocol_clear_broken() {
    let t = HttpServerPropertiesTest::new();
    let test_server = shp("http", "foo", 80);
    let alternative_service = alt(NextProto::Http2, "foo", 443);
    t.set_alternative_service(&test_server, &alternative_service);
    t.impl_
        .mark_alternative_service_broken(&alternative_service, &nak());
    assert!(t.has_alternative_service(&test_server, &nak()));
    assert!(
        t.impl_
            .is_alternative_service_broken(&alternative_service, &nak())
    );
    // Clearing the list leaves the service broken.
    t.impl_
        .set_alternative_services(&test_server, &nak(), &AlternativeServiceInfoVector::new());
    assert!(
        t.impl_
            .is_alternative_service_broken(&alternative_service, &nak())
    );
}

/// EXPECT_EQ on IsAlternativeServiceBroken, then WasAlternativeServiceRecentlyBroken, under each key in turn.
fn expect_broken_states(
    properties: &HttpServerProperties,
    alternative_service: &AlternativeService,
    keys: &[&NetworkAnonymizationKey],
    expected: &[(bool, bool)],
) {
    for (key, &(broken, recently_broken)) in keys.iter().zip(expected) {
        assert_eq!(
            properties.is_alternative_service_broken(alternative_service, key),
            broken,
            "{key:?}"
        );
        assert_eq!(
            properties.was_alternative_service_recently_broken(alternative_service, key),
            recently_broken,
            "{key:?}"
        );
    }
}

/// How a case marks a service.
#[derive(Clone, Copy)]
enum Mark {
    Broken,
    RecentlyBroken,
    BrokenUntilDefaultNetworkChanges,
}

fn mark(
    properties: &HttpServerProperties,
    how: Mark,
    alternative_service: &AlternativeService,
    key: &NetworkAnonymizationKey,
) {
    match how {
        Mark::Broken => properties.mark_alternative_service_broken(alternative_service, key),
        Mark::RecentlyBroken => {
            properties.mark_alternative_service_recently_broken(alternative_service, key)
        }
        Mark::BrokenUntilDefaultNetworkChanges => properties
            .mark_alternative_service_broken_until_default_network_changes(
                alternative_service,
                key,
            ),
    }
}

/// MarkBroken-, MarkRecentlyBroken- and MarkBrokenUntilDefaultNetworkChangesWithNetworkIsolationKey: without keys
/// in use the key is ignored; with them, each key's state is its own.
fn mark_with_network_isolation_key_case(how: Mark) {
    let t = HttpServerPropertiesTest::new();
    let server = shp("http", "foo", 80);
    let alternative_service = alt(NextProto::Http2, "foo", 443);
    let expiration = t.test_clock.now() + days(1);
    let (key1, key2) = (&t.network_anonymization_key1, &t.network_anonymization_key2);
    let keys = [key1, key2];
    // Broken is the mark's own state; recently broken comes with any mark.
    let marked = (!matches!(how, Mark::RecentlyBroken), true);
    let unmarked = (false, false);

    // Without keys in use, the key is ignored.
    t.impl_
        .set_http2_alternative_service(&server, key1, &alternative_service, expiration);
    expect_broken_states(&t.impl_, &alternative_service, &keys, &[unmarked, unmarked]);

    mark(&t.impl_, how, &alternative_service, key1);
    expect_broken_states(&t.impl_, &alternative_service, &keys, &[marked, marked]);

    t.impl_
        .confirm_alternative_service(&alternative_service, key2);
    expect_broken_states(&t.impl_, &alternative_service, &keys, &[unmarked, unmarked]);

    let _feature = ScopedPartitionConnectionsByNetworkIsolationKey::new(true);
    let properties = t.new_properties();

    properties.set_http2_alternative_service(&server, key1, &alternative_service, expiration);
    properties.set_http2_alternative_service(&server, key2, &alternative_service, expiration);
    expect_broken_states(
        &properties,
        &alternative_service,
        &keys,
        &[unmarked, unmarked],
    );

    mark(&properties, how, &alternative_service, key1);
    expect_broken_states(
        &properties,
        &alternative_service,
        &keys,
        &[marked, unmarked],
    );

    mark(&properties, how, &alternative_service, key2);
    expect_broken_states(&properties, &alternative_service, &keys, &[marked, marked]);

    properties.confirm_alternative_service(&alternative_service, key1);
    expect_broken_states(
        &properties,
        &alternative_service,
        &keys,
        &[unmarked, marked],
    );

    properties.confirm_alternative_service(&alternative_service, key2);
    expect_broken_states(
        &properties,
        &alternative_service,
        &keys,
        &[unmarked, unmarked],
    );
}

#[test]
fn alternate_protocol_mark_broken_with_network_isolation_key() {
    mark_with_network_isolation_key_case(Mark::Broken);
}

/// MarkRecentlyBroken and MarkBrokenUntilDefaultNetworkChanges: marked, then confirmed.
fn mark_then_confirm_case(how: Mark) {
    let t = HttpServerPropertiesTest::new();
    let server = shp("http", "foo", 80);
    let alternative_service = alt(NextProto::Http2, "foo", 443);
    t.set_alternative_service(&server, &alternative_service);
    let keys = [&nak()];

    expect_broken_states(&t.impl_, &alternative_service, &keys, &[(false, false)]);

    mark(&t.impl_, how, &alternative_service, &nak());
    let marked = (!matches!(how, Mark::RecentlyBroken), true);
    expect_broken_states(&t.impl_, &alternative_service, &keys, &[marked]);

    t.impl_
        .confirm_alternative_service(&alternative_service, &nak());
    expect_broken_states(&t.impl_, &alternative_service, &keys, &[(false, false)]);
}

#[test]
fn alternate_protocol_mark_recently_broken() {
    mark_then_confirm_case(Mark::RecentlyBroken);
}

#[test]
fn alternate_protocol_mark_recently_broken_with_network_isolation_key() {
    mark_with_network_isolation_key_case(Mark::RecentlyBroken);
}

#[test]
fn alternate_protocol_mark_broken_until_default_network_changes() {
    mark_then_confirm_case(Mark::BrokenUntilDefaultNetworkChanges);
}

#[test]
fn alternate_protocol_mark_broken_until_default_network_changes_with_network_isolation_key() {
    mark_with_network_isolation_key_case(Mark::BrokenUntilDefaultNetworkChanges);
}

#[test]
fn alternate_protocol_on_default_network_changed() {
    let t = HttpServerPropertiesTest::new();
    let server = shp("http", "foo", 80);
    let alternative_service = alt(NextProto::Http2, "foo", 443);
    let keys = [&nak()];
    let state = |expected: bool| {
        expect_broken_states(
            &t.impl_,
            &alternative_service,
            &keys,
            &[(expected, expected)],
        )
    };

    t.set_alternative_service(&server, &alternative_service);
    state(false);

    t.impl_
        .mark_alternative_service_broken_until_default_network_changes(
            &alternative_service,
            &nak(),
        );
    state(true);

    // The change clears a service broken until it.
    t.impl_.on_default_network_changed();
    state(false);

    t.impl_
        .mark_alternative_service_broken_until_default_network_changes(
            &alternative_service,
            &nak(),
        );
    state(true);

    t.impl_
        .mark_alternative_service_broken(&alternative_service, &nak());
    state(true);

    // The change leaves a service whose last mark was MarkBroken.
    t.impl_.on_default_network_changed();
    state(true);

    t.impl_
        .mark_alternative_service_broken_until_default_network_changes(
            &alternative_service,
            &nak(),
        );
    state(true);

    // It clears one whose last mark was until the change, even one first marked broken.
    t.impl_.on_default_network_changed();
    state(false);
}

#[test]
fn alternate_protocol_on_default_network_changed_with_network_isolation_key() {
    let t = HttpServerPropertiesTest::new();
    let server = shp("http", "foo", 80);
    let alternative_service = alt(NextProto::Http2, "foo", 443);

    let _feature = ScopedPartitionConnectionsByNetworkIsolationKey::new(true);
    let properties = t.new_properties();
    let (key1, key2) = (&t.network_anonymization_key1, &t.network_anonymization_key2);
    let keys = [key1, key2];

    let expiration = t.test_clock.now() + days(1);
    properties.set_http2_alternative_service(&server, key1, &alternative_service, expiration);
    properties.set_http2_alternative_service(&server, key2, &alternative_service, expiration);
    expect_broken_states(
        &properties,
        &alternative_service,
        &keys,
        &[(false, false), (false, false)],
    );

    properties
        .mark_alternative_service_broken_until_default_network_changes(&alternative_service, key1);
    properties
        .mark_alternative_service_broken_until_default_network_changes(&alternative_service, key2);
    expect_broken_states(
        &properties,
        &alternative_service,
        &keys,
        &[(true, true), (true, true)],
    );

    // The change clears both.
    properties.on_default_network_changed();
    expect_broken_states(
        &properties,
        &alternative_service,
        &keys,
        &[(false, false), (false, false)],
    );
}

/// The QUIC service at bar.c.youtube.com:1234 and the HTTP/2 one with an empty host at port 443, a day from now.
fn canonical_alternative_services(
    t: &HttpServerPropertiesTest,
) -> (
    AlternativeService,
    AlternativeService,
    AlternativeServiceInfoVector,
) {
    let canonical_alternative_service1 = alt(NextProto::Quic, "bar.c.youtube.com", 1234);
    let canonical_alternative_service2 = alt(NextProto::Http2, "", 443);
    let expiration = t.test_clock.now() + days(1);
    let infos = vec![
        AlternativeServiceInfo::create_quic_alternative_service_info(
            canonical_alternative_service1.clone(),
            expiration,
            default_supported_quic_versions(),
        ),
        AlternativeServiceInfo::create_http2_alternative_service_info(
            canonical_alternative_service2.clone(),
            expiration,
        ),
    ];
    (
        canonical_alternative_service1,
        canonical_alternative_service2,
        infos,
    )
}

#[test]
fn alternate_protocol_canonical() {
    let t = HttpServerPropertiesTest::new();
    let test_server = shp("https", "foo.c.youtube.com", 443);
    assert!(!t.has_alternative_service(&test_server, &nak()));

    let canonical_server = shp("https", "bar.c.youtube.com", 443);
    assert!(!t.has_alternative_service(&canonical_server, &nak()));

    let (
        canonical_alternative_service1,
        canonical_alternative_service2,
        alternative_service_info_vector,
    ) = canonical_alternative_services(&t);
    t.impl_
        .set_alternative_services(&canonical_server, &nak(), &alternative_service_info_vector);

    // The server has no alternative service of its own, so it gets its canonical host's.
    let alternative_service_info_vector2 = t.infos(&test_server, &nak());
    assert_eq!(2, alternative_service_info_vector2.len());
    assert_eq!(
        canonical_alternative_service1,
        *alternative_service_info_vector2[0].alternative_service()
    );

    // The empty host is the origin's.
    let second = alternative_service_info_vector2[1].alternative_service();
    assert_eq!(test_server.host(), second.host);
    assert_eq!(canonical_alternative_service2.protocol, second.protocol);
    assert_eq!(canonical_alternative_service2.port, second.port);

    // The canonical suffix.
    assert_eq!(
        Some(".c.youtube.com"),
        HttpServerProperties::get_canonical_suffix(test_server.host())
    );
    assert_eq!(
        Some(".c.youtube.com"),
        HttpServerProperties::get_canonical_suffix(canonical_server.host())
    );
}

#[test]
fn alternate_protocol_clear_canonical() {
    let t = HttpServerPropertiesTest::new();
    let test_server = shp("https", "foo.c.youtube.com", 443);
    let canonical_server = shp("https", "bar.c.youtube.com", 443);
    let canonical_alternative_service = alt(NextProto::Quic, "bar.c.youtube.com", 1234);

    t.set_alternative_service(&canonical_server, &canonical_alternative_service);
    t.impl_.set_alternative_services(
        &canonical_server,
        &nak(),
        &AlternativeServiceInfoVector::new(),
    );
    assert!(!t.has_alternative_service(&test_server, &nak()));
}

#[test]
fn alternate_protocol_canonical_with_network_isolation_key() {
    let t = HttpServerPropertiesTest::new();
    let _feature = ScopedPartitionConnectionsByNetworkIsolationKey::new(true);
    let properties = t.new_properties();
    let (key1, key2) = (&t.network_anonymization_key1, &t.network_anonymization_key2);

    let test_server = shp("https", "foo.c.youtube.com", 443);
    // Chrome's case asks the fixture's properties here.
    assert!(!t.has_alternative_service(&test_server, key1));

    let canonical_server1 = shp("https", "bar.c.youtube.com", 443);
    assert!(!t.has_alternative_service(&canonical_server1, key1));

    let (canonical_alternative_service1, _, alternative_service_info_vector) =
        canonical_alternative_services(&t);
    properties.set_alternative_services(&canonical_server1, key1, &alternative_service_info_vector);

    // The server gets its canonical host's.
    let alternative_service_info_vector2 =
        properties.get_alternative_service_infos(&test_server, key1);
    assert_eq!(2, alternative_service_info_vector2.len());
    assert_eq!(
        canonical_alternative_service1,
        *alternative_service_info_vector2[0].alternative_service()
    );

    // Not under other keys.
    assert!(
        properties
            .get_alternative_service_infos(&test_server, key2)
            .is_empty()
    );
    assert!(
        properties
            .get_alternative_service_infos(&test_server, &nak())
            .is_empty()
    );

    // Another server under the same suffix, under key2.
    let canonical_server2 = shp("https", "shrimp.c.youtube.com", 443);
    properties.set_alternative_services(
        &canonical_server2,
        key2,
        &vec![alternative_service_info_vector[0].clone()],
    );

    // Each key reaches its own canonical host.
    assert_eq!(
        1,
        properties
            .get_alternative_service_infos(&test_server, key2)
            .len()
    );
    assert_eq!(
        2,
        properties
            .get_alternative_service_infos(&test_server, key1)
            .len()
    );
    assert!(
        properties
            .get_alternative_service_infos(&test_server, &nak())
            .is_empty()
    );

    // Clearing key1's canonical host affects key1 alone.
    properties.set_alternative_services(
        &canonical_server1,
        key1,
        &AlternativeServiceInfoVector::new(),
    );
    assert_eq!(
        1,
        properties
            .get_alternative_service_infos(&test_server, key2)
            .len()
    );
    assert!(
        properties
            .get_alternative_service_infos(&test_server, key1)
            .is_empty()
    );
    assert!(
        properties
            .get_alternative_service_infos(&test_server, &nak())
            .is_empty()
    );
}

/// CanonicalBroken and CanonicalBrokenUntilDefaultNetworkChanges: a broken canonical service is not the
/// server's.
fn alternate_protocol_canonical_broken_case(how: Mark) {
    let t = HttpServerPropertiesTest::new();
    let test_server = shp("https", "foo.c.youtube.com", 443);
    let canonical_server = shp("https", "bar.c.youtube.com", 443);
    let canonical_alternative_service = alt(NextProto::Quic, "bar.c.youtube.com", 1234);

    t.set_alternative_service(&canonical_server, &canonical_alternative_service);
    assert!(t.has_alternative_service(&test_server, &nak()));
    mark(&t.impl_, how, &canonical_alternative_service, &nak());
    assert!(!t.has_alternative_service(&test_server, &nak()));
}

#[test]
fn alternate_protocol_canonical_broken() {
    alternate_protocol_canonical_broken_case(Mark::Broken);
}

#[test]
fn alternate_protocol_canonical_broken_until_default_network_changes() {
    alternate_protocol_canonical_broken_case(Mark::BrokenUntilDefaultNetworkChanges);
}

/// An alternative service for a new host makes it the canonical host.
#[test]
fn alternate_protocol_canonical_override() {
    let t = HttpServerPropertiesTest::new();
    let foo_server = shp("https", "foo.c.youtube.com", 443);
    let bar_server = shp("https", "bar.c.youtube.com", 443);
    let bar_alternative_service = alt(NextProto::Quic, "bar.c.youtube.com", 1234);
    t.set_alternative_service(&bar_server, &bar_alternative_service);
    let alternative_service_info_vector = t.infos(&foo_server, &nak());
    assert_eq!(1, alternative_service_info_vector.len());
    assert_eq!(
        bar_alternative_service,
        *alternative_service_info_vector[0].alternative_service()
    );

    let qux_server = shp("https", "qux.c.youtube.com", 443);
    let qux_alternative_service = alt(NextProto::Quic, "qux.c.youtube.com", 443);
    t.set_alternative_service(&qux_server, &qux_alternative_service);
    let alternative_service_info_vector = t.infos(&foo_server, &nak());
    assert_eq!(1, alternative_service_info_vector.len());
    assert_eq!(
        qux_alternative_service,
        *alternative_service_info_vector[0].alternative_service()
    );
}

#[test]
fn alternate_protocol_clear_with_canonical() {
    let t = HttpServerPropertiesTest::new();
    let test_server = shp("https", "foo.c.youtube.com", 443);
    let canonical_server = shp("https", "bar.c.youtube.com", 443);
    let canonical_alternative_service = alt(NextProto::Quic, "bar.c.youtube.com", 1234);

    t.set_alternative_service(&canonical_server, &canonical_alternative_service);
    t.impl_.clear(None);
    assert!(!t.has_alternative_service(&test_server, &nak()));
}

#[test]
fn alternate_protocol_expire_broken_alternate_protocol_mappings() {
    let t = HttpServerPropertiesTest::new();
    let server = shp("https", "foo", 443);
    let alternative_service = alt(NextProto::Quic, "foo", 443);
    let keys = [&nak()];
    t.set_alternative_service(&server, &alternative_service);
    assert!(t.has_alternative_service(&server, &nak()));
    expect_broken_states(&t.impl_, &alternative_service, &keys, &[(false, false)]);

    let past = t.now_ticks() - seconds(42);
    t.impl_
        .add_broken_alternative_service_with_expiration_time(&alternative_service, past, &nak());
    expect_broken_states(&t.impl_, &alternative_service, &keys, &[(true, true)]);

    t.impl_.expire_broken_alternate_protocol_mappings();
    assert!(!t.has_alternative_service(&server, &nak()));
    expect_broken_states(&t.impl_, &alternative_service, &keys, &[(false, true)]);
}

#[test]
fn alternate_protocol_expire_broken_alternate_protocol_mappings_with_network_isolation_key() {
    let t = HttpServerPropertiesTest::new();
    let server = shp("https", "foo", 443);
    let alternative_service = alt(NextProto::Http2, "foo", 444);
    let past = t.now_ticks() - seconds(42);
    let future = t.now_ticks() + seconds(42);
    let alt_service_expiration = t.test_clock.now() + days(1);

    let _feature = ScopedPartitionConnectionsByNetworkIsolationKey::new(true);
    let properties = t.new_properties();
    let (key1, key2) = (&t.network_anonymization_key1, &t.network_anonymization_key2);
    let keys = [key1, key2];

    properties.set_http2_alternative_service(
        &server,
        key1,
        &alternative_service,
        alt_service_expiration,
    );
    properties.set_http2_alternative_service(
        &server,
        key2,
        &alternative_service,
        alt_service_expiration,
    );

    assert!(
        !properties
            .get_alternative_service_infos(&server, key1)
            .is_empty()
    );
    assert!(
        !properties
            .get_alternative_service_infos(&server, key2)
            .is_empty()
    );
    expect_broken_states(
        &properties,
        &alternative_service,
        &keys,
        &[(false, false), (false, false)],
    );

    // Broken until the past under key1.
    properties.add_broken_alternative_service_with_expiration_time(
        &alternative_service,
        past,
        key1,
    );
    expect_broken_states(
        &properties,
        &alternative_service,
        &keys,
        &[(true, true), (false, false)],
    );

    // Broken until the future under key2.
    properties.add_broken_alternative_service_with_expiration_time(
        &alternative_service,
        future,
        key2,
    );
    expect_broken_states(
        &properties,
        &alternative_service,
        &keys,
        &[(true, true), (true, true)],
    );

    // Only key1's expires.
    properties.expire_broken_alternate_protocol_mappings();
    assert!(
        properties
            .get_alternative_service_infos(&server, key1)
            .is_empty()
    );
    assert!(
        !properties
            .get_alternative_service_infos(&server, key2)
            .is_empty()
    );
    expect_broken_states(
        &properties,
        &alternative_service,
        &keys,
        &[(false, true), (true, true)],
    );
}

/// Expiring a broken service removes it from every origin that maps to it, an empty host being the origin's
/// (crbug.com/505413).
#[test]
fn alternate_protocol_remove_expired_broken_alt_svc() {
    let t = HttpServerPropertiesTest::new();
    let foo_server = shp("https", "foo", 443);
    let bar_alternative_service = alt(NextProto::Quic, "bar", 443);
    t.set_alternative_service(&foo_server, &bar_alternative_service);
    assert!(t.has_alternative_service(&foo_server, &nak()));

    let bar_server1 = shp("http", "bar", 80);
    let nohost_alternative_service = alt(NextProto::Quic, "", 443);
    t.set_alternative_service(&bar_server1, &nohost_alternative_service);
    assert!(t.has_alternative_service(&bar_server1, &nak()));

    let bar_server2 = shp("https", "bar", 443);
    let baz_alternative_service = alt(NextProto::Quic, "baz", 1234);
    t.set_alternative_service(&bar_server2, &baz_alternative_service);
    assert!(t.has_alternative_service(&bar_server2, &nak()));

    // bar:443 is broken until the past, and expires.
    let past = t.now_ticks() - seconds(42);
    t.impl_.add_broken_alternative_service_with_expiration_time(
        &bar_alternative_service,
        past,
        &nak(),
    );
    t.impl_.expire_broken_alternate_protocol_mappings();

    // foo:443 and bar:80 lose it; bar:443's own is unaffected.
    assert!(!t.has_alternative_service(&foo_server, &nak()));
    assert!(!t.has_alternative_service(&bar_server1, &nak()));
    assert!(t.has_alternative_service(&bar_server2, &nak()));

    assert!(
        t.impl_
            .was_alternative_service_recently_broken(&bar_alternative_service, &nak())
    );
    assert!(
        !t.impl_
            .was_alternative_service_recently_broken(&baz_alternative_service, &nak())
    );
}

/// SetBrokenAlternativeServicesDelayParams1 and 2: the delays the parameters give, each expiry run by the one
/// task posted for it.
fn set_broken_alternative_services_delay_params_case(initial_delay: TimeDelta, exponential: bool) {
    let t = HttpServerPropertiesTest::new();
    let server = shp("https", "foo", 443);
    let alternative_service = alt(NextProto::Quic, "foo", 443);
    t.set_alternative_service(&server, &alternative_service);

    t.impl_
        .set_broken_alternative_services_delay_params(Some(initial_delay), Some(exponential));
    for i in 0..10 {
        t.impl_
            .mark_alternative_service_broken(&alternative_service, &nak());
        // The expiry is posted.
        assert_eq!(1, t.task_environment.get_pending_task_count());
        assert!(
            t.impl_
                .is_alternative_service_broken(&alternative_service, &nak())
        );

        // Just enough time for the brokenness to expire.
        t.fast_forward_by(if exponential {
            initial_delay * (1 << i)
        } else if i == 0 {
            initial_delay
        } else {
            seconds(300) * (1 << (i - 1))
        });

        assert_eq!(0, t.task_environment.get_pending_task_count());
        assert!(
            !t.impl_
                .is_alternative_service_broken(&alternative_service, &nak())
        );
    }
}

#[test]
fn alternate_protocol_set_broken_alternative_services_delay_params1() {
    set_broken_alternative_services_delay_params_case(seconds(1), true);
}

#[test]
fn alternate_protocol_set_broken_alternative_services_delay_params2() {
    set_broken_alternative_services_delay_params_case(seconds(5), false);
}

/// A service marked broken many times, marked again just before another's first mark, expires after it
/// (crbug.com/724302).
#[test]
fn alternate_protocol_remove_expired_broken_alt_svc2() {
    let t = HttpServerPropertiesTest::new();
    let server1 = shp("https", "foo", 443);
    let alternative_service1 = alt(NextProto::Quic, "foo", 443);
    t.set_alternative_service(&server1, &alternative_service1);

    let server2 = shp("https", "bar", 443);
    let alternative_service2 = alt(NextProto::Quic, "bar", 443);
    t.set_alternative_service(&server2, &alternative_service2);

    // Service 1's delay grows with each mark that expires.
    for delay in &BROKEN_ALTERNATIVE_PROTOCOL_DELAY_SECS[..3] {
        t.impl_
            .mark_alternative_service_broken(&alternative_service1, &nak());
        assert_eq!(1, t.task_environment.get_pending_task_count());
        assert!(
            t.impl_
                .is_alternative_service_broken(&alternative_service1, &nak())
        );

        t.fast_forward_by(seconds(*delay));

        assert_eq!(0, t.task_environment.get_pending_task_count());
        assert!(
            !t.impl_
                .is_alternative_service_broken(&alternative_service1, &nak())
        );
    }

    t.impl_
        .mark_alternative_service_broken(&alternative_service1, &nak());
    t.impl_
        .mark_alternative_service_broken(&alternative_service2, &nak());

    assert!(
        t.impl_
            .is_alternative_service_broken(&alternative_service2, &nak())
    );

    // Service 2's expires first.
    t.fast_forward_by(seconds(BROKEN_ALTERNATIVE_PROTOCOL_DELAY_SECS[0]));

    assert!(
        t.impl_
            .is_alternative_service_broken(&alternative_service1, &nak())
    );
    assert!(
        !t.impl_
            .is_alternative_service_broken(&alternative_service2, &nak())
    );

    // Then service 1's.
    t.fast_forward_by(seconds(
        BROKEN_ALTERNATIVE_PROTOCOL_DELAY_SECS[3] - BROKEN_ALTERNATIVE_PROTOCOL_DELAY_SECS[0],
    ));

    assert!(
        !t.impl_
            .is_alternative_service_broken(&alternative_service1, &nak())
    );
    assert!(
        !t.impl_
            .is_alternative_service_broken(&alternative_service2, &nak())
    );
}

/// Expiry walks past a server info entry without alternative services (crbug.com/994537).
#[test]
fn alternate_protocol_remove_expired_broken_alt_svc3() {
    let t = HttpServerPropertiesTest::new();
    let server1 = shp("https", "foo", 443);
    let alt_service = alt(NextProto::Quic, "bar", 443);
    t.set_alternative_service(&server1, &alt_service);
    assert!(t.has_alternative_service(&server1, &nak()));

    // Another server's entry, without alternative services.
    let server2 = shp("http", "bar", 80);
    t.impl_.set_supports_spdy(&server2, &nak(), false);

    let past = t.now_ticks() - seconds(42);
    t.impl_
        .add_broken_alternative_service_with_expiration_time(&alt_service, past, &nak());

    t.impl_.expire_broken_alternate_protocol_mappings();

    assert!(!t.has_alternative_service(&server1, &nak()));
}

// GetAlternativeServiceInfoAsValue is not ported: it feeds net-internals only.

fn ipv4_localhost() -> IpAddress {
    IpAddress::from_bytes(&[127, 0, 0, 1])
}

fn ipv6_localhost() -> IpAddress {
    IpAddress::from_bytes(&[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1])
}

/// HasLastLocalAddressWhenQuicWorked, then WasLastLocalAddressWhenQuicWorked of the empty address and the two
/// valid ones.
fn expect_last_local_address(properties: &HttpServerProperties, expected: Option<&IpAddress>) {
    assert_eq!(
        properties.has_last_local_address_when_quic_worked(),
        expected.is_some()
    );
    for address in [IpAddress::default(), ipv4_localhost(), ipv6_localhost()] {
        assert_eq!(
            properties.was_last_local_address_when_quic_worked(&address),
            expected == Some(&address),
            "{address:?}"
        );
    }
}

#[test]
fn load_last_local_address_when_quic_worked() {
    let t = HttpServerPropertiesTest::new();
    let empty_address = IpAddress::default();

    // The empty address is not one QUIC worked from.
    t.impl_
        .on_last_local_address_when_quic_worked_loaded(&empty_address);
    expect_last_local_address(&t.impl_, None);

    t.impl_
        .on_last_local_address_when_quic_worked_loaded(&ipv4_localhost());
    expect_last_local_address(&t.impl_, Some(&ipv4_localhost()));

    t.impl_
        .on_last_local_address_when_quic_worked_loaded(&ipv6_localhost());
    expect_last_local_address(&t.impl_, Some(&ipv6_localhost()));

    // Loading the empty address clears the current one.
    t.impl_
        .on_last_local_address_when_quic_worked_loaded(&empty_address);
    expect_last_local_address(&t.impl_, None);
}

#[test]
fn set_last_local_address_when_quic_worked() {
    let t = HttpServerPropertiesTest::new();
    expect_last_local_address(&t.impl_, None);

    t.impl_
        .set_last_local_address_when_quic_worked(ipv4_localhost());
    expect_last_local_address(&t.impl_, Some(&ipv4_localhost()));

    // Clearing this value alone.
    t.impl_.clear_last_local_address_when_quic_worked();
    expect_last_local_address(&t.impl_, None);

    t.impl_
        .set_last_local_address_when_quic_worked(ipv6_localhost());
    expect_last_local_address(&t.impl_, Some(&ipv6_localhost()));

    // Clearing everything.
    t.impl_.clear(None);
    expect_last_local_address(&t.impl_, None);
}

fn stats(srtt_us: i64, bits_per_second: i64) -> ServerNetworkStats {
    ServerNetworkStats {
        srtt: TimeDelta::from_microseconds(srtt_us),
        bandwidth_estimate: QuicBandwidth::from_bits_per_second(bits_per_second),
    }
}

/// A ServerInfoMap entry's stats set as ServerInfoMap::GetOrPut's caller sets them.
fn put_server_network_stats(
    map: &mut ServerInfoMap,
    key: ServerInfoMapKey,
    stats: ServerNetworkStats,
) {
    if map.get(&key).is_none() {
        map.put(key.clone(), Default::default());
    }
    map.get(&key)
        .expect("the entry was just put")
        .server_network_stats = Some(stats);
}

#[test]
fn load_server_network_stats() {
    let t = HttpServerPropertiesTest::new();
    let google_server = shp("https", "www.google.com", 443);

    // An empty load.
    t.impl_.on_server_info_loaded(new_server_info_map());
    assert_eq!(
        None,
        t.impl_.get_server_network_stats(&google_server, &nak())
    );

    // Loading www.google.com:443.
    let stats_google = stats(10, 100);
    let mut load_server_info_map = new_server_info_map();
    put_server_network_stats(
        &mut load_server_info_map,
        create_simple_key(&google_server),
        stats_google,
    );
    t.impl_.on_server_info_loaded(load_server_info_map);

    assert_eq!(1, t.impl_.server_info_map().len());
    assert_eq!(
        Some(stats_google),
        t.impl_.get_server_network_stats(&google_server, &nak())
    );

    // Recency and overwriting: docs_server's stats are overwritten by the load, which has an entry for it.
    let docs_server = shp("https", "docs.google.com", 443);
    let stats_docs = stats(20, 200);
    // The recency order is docs_server, google_server.
    t.impl_
        .set_server_network_stats(&docs_server, &nak(), stats_docs);

    let mut server_info_map = new_server_info_map();
    // New values for docs_server.
    let new_stats_docs = stats(25, 250);
    put_server_network_stats(
        &mut server_info_map,
        create_simple_key(&docs_server),
        new_stats_docs,
    );
    // Data for mail.google.com:443.
    let mail_server = shp("https", "mail.google.com", 443);
    let stats_mail = stats(30, 300);
    put_server_network_stats(
        &mut server_info_map,
        create_simple_key(&mail_server),
        stats_mail,
    );

    // The recency order is docs_server, google_server, mail_server.
    t.impl_.on_server_info_loaded(server_info_map);

    let map = t.impl_.server_info_map();
    assert_eq!(3, map.len());
    for ((key, info), (server, expected)) in map.iter().zip([
        (&docs_server, new_stats_docs),
        (&google_server, stats_google),
        (&mail_server, stats_mail),
    ]) {
        assert_eq!(key.server, *server);
        assert!(key.network_anonymization_key.is_empty());
        assert_eq!(info.server_network_stats, Some(expected));
    }
}

#[test]
fn set_server_network_stats() {
    let t = HttpServerPropertiesTest::new();
    let foo_http_server = shp("http", "foo", 443);
    let foo_https_server = shp("https", "foo", 443);
    assert_eq!(
        None,
        t.impl_.get_server_network_stats(&foo_http_server, &nak())
    );
    assert_eq!(
        None,
        t.impl_.get_server_network_stats(&foo_https_server, &nak())
    );

    t.impl_
        .set_server_network_stats(&foo_http_server, &nak(), stats(10, 100));

    let stats2 = t
        .impl_
        .get_server_network_stats(&foo_http_server, &nak())
        .expect("stats were set");
    assert_eq!(10, stats2.srtt.in_microseconds());
    assert_eq!(100, stats2.bandwidth_estimate.to_bits_per_second());
    // The https server has none.
    assert_eq!(
        None,
        t.impl_.get_server_network_stats(&foo_https_server, &nak())
    );

    t.impl_.clear(None);
    assert_eq!(
        None,
        t.impl_.get_server_network_stats(&foo_http_server, &nak())
    );
    assert_eq!(
        None,
        t.impl_.get_server_network_stats(&foo_https_server, &nak())
    );
}

#[test]
fn clear_server_network_stats() {
    let t = HttpServerPropertiesTest::new();
    let foo_https_server = shp("https", "foo", 443);
    t.impl_
        .set_server_network_stats(&foo_https_server, &nak(), stats(10, 100));

    t.impl_
        .clear_server_network_stats(&foo_https_server, &nak());
    assert_eq!(
        None,
        t.impl_.get_server_network_stats(&foo_https_server, &nak())
    );
}

fn quic_key(server_id: &QuicServerId, privacy_mode: PrivacyMode) -> QuicServerInfoMapKey {
    QuicServerInfoMapKey::new(server_id.clone(), privacy_mode, &nak(), false)
}

/// The QUIC server info map's entries, the most recent first.
fn quic_entries(properties: &HttpServerProperties) -> Vec<(QuicServerInfoMapKey, String)> {
    properties
        .quic_server_info_map()
        .iter()
        .map(|(key, info)| (key.clone(), info.clone()))
        .collect()
}

#[test]
fn on_quic_server_info_map_loaded() {
    let t = HttpServerPropertiesTest::new();
    let google_quic_server_id = QuicServerId::new("www.google.com", 443);
    let google_key = quic_key(&google_quic_server_id, PrivacyMode::Enabled);

    const MAX_QUIC_SERVER_ENTRIES: usize = 10;
    t.impl_
        .set_max_server_configs_stored_in_properties(MAX_QUIC_SERVER_ENTRIES);
    assert_eq!(10, t.impl_.quic_server_info_map().max_size());

    // An empty load.
    let init_quic_server_info_map: QuicServerInfoMap = LruCache::new(MAX_QUIC_SERVER_ENTRIES);
    t.impl_
        .on_quic_server_info_map_loaded(init_quic_server_info_map);
    assert_eq!(0, t.impl_.quic_server_info_map().size());

    // Loading www.google.com:443.
    let google_server_info = "google_quic_server_info".to_owned();
    let mut init_quic_server_info_map: QuicServerInfoMap = LruCache::new(MAX_QUIC_SERVER_ENTRIES);
    init_quic_server_info_map.put(google_key.clone(), google_server_info.clone());
    t.impl_
        .on_quic_server_info_map_loaded(init_quic_server_info_map);

    assert_eq!(1, t.impl_.quic_server_info_map().size());
    assert_eq!(
        Some(google_server_info.clone()),
        t.impl_
            .get_quic_server_info(&google_quic_server_id, PrivacyMode::Enabled, &nak())
    );

    // Recency and overwriting: docs_server's info is overwritten by the load, which has an entry for it.
    let docs_quic_server_id = QuicServerId::new("docs.google.com", 443);
    let docs_key = quic_key(&docs_quic_server_id, PrivacyMode::Enabled);
    let docs_server_info = "docs_quic_server_info".to_owned();
    t.impl_.set_quic_server_info(
        &docs_quic_server_id,
        PrivacyMode::Enabled,
        &nak(),
        &docs_server_info,
    );

    // The recency order is docs_server, google_server.
    assert_eq!(
        quic_entries(&t.impl_),
        [
            (docs_key.clone(), docs_server_info),
            (google_key.clone(), google_server_info.clone())
        ]
    );

    let mut quic_server_info_map: QuicServerInfoMap = LruCache::new(MAX_QUIC_SERVER_ENTRIES);
    // New values for docs_server.
    let new_docs_server_info = "new_docs_quic_server_info".to_owned();
    quic_server_info_map.put(docs_key.clone(), new_docs_server_info.clone());
    // Data for mail.google.com:443.
    let mail_quic_server_id = QuicServerId::new("mail.google.com", 443);
    let mail_key = quic_key(&mail_quic_server_id, PrivacyMode::Enabled);
    let mail_server_info = "mail_quic_server_info".to_owned();
    quic_server_info_map.put(mail_key.clone(), mail_server_info.clone());
    t.impl_.on_quic_server_info_map_loaded(quic_server_info_map);

    // The recency order is docs_server, google_server, mail_server.
    assert_eq!(
        quic_entries(&t.impl_),
        [
            (docs_key.clone(), new_docs_server_info.clone()),
            (google_key.clone(), google_server_info.clone()),
            (mail_key, mail_server_info)
        ]
    );

    // Shrinking the map keeps the recency order.
    t.impl_.set_max_server_configs_stored_in_properties(2);
    assert_eq!(2, t.impl_.quic_server_info_map().max_size());
    assert_eq!(
        quic_entries(&t.impl_),
        [
            (docs_key, new_docs_server_info),
            (google_key, google_server_info)
        ]
    );
    // mail's info is gone.
    assert_eq!(
        None,
        t.impl_
            .get_quic_server_info(&mail_quic_server_id, PrivacyMode::Enabled, &nak())
    );
}

#[test]
fn set_quic_server_info() {
    let t = HttpServerPropertiesTest::new();
    let server1 = QuicServerId::new("foo", 80);
    let server2 = QuicServerId::new("foo", 80);
    let (info1, info2, info3) = (
        "quic_server_info1",
        "quic_server_info2",
        "quic_server_info3",
    );
    let key1 = &t.network_anonymization_key1;
    // GetQuicServerInfo for server1 without privacy, server2 with it, under the empty key, then the same under
    // key1.
    let expect = |properties: &HttpServerProperties, expected: [Option<&str>; 4]| {
        let actual = [
            properties.get_quic_server_info(&server1, PrivacyMode::Disabled, &nak()),
            properties.get_quic_server_info(&server2, PrivacyMode::Enabled, &nak()),
            properties.get_quic_server_info(&server1, PrivacyMode::Disabled, key1),
            properties.get_quic_server_info(&server2, PrivacyMode::Enabled, key1),
        ];
        assert_eq!(actual, expected.map(|info| info.map(str::to_owned)));
    };

    // Without keys in use, a NetworkAnonymizationKey has no effect.
    t.impl_
        .set_quic_server_info(&server1, PrivacyMode::Disabled, &nak(), info1);
    expect(&t.impl_, [Some(info1), None, Some(info1), None]);

    t.impl_
        .set_quic_server_info(&server2, PrivacyMode::Enabled, key1, info2);
    expect(
        &t.impl_,
        [Some(info1), Some(info2), Some(info1), Some(info2)],
    );

    t.impl_
        .set_quic_server_info(&server1, PrivacyMode::Disabled, key1, info3);
    expect(
        &t.impl_,
        [Some(info3), Some(info2), Some(info3), Some(info2)],
    );

    t.impl_.clear(None);
    expect(&t.impl_, [None, None, None, None]);

    let _feature = ScopedPartitionConnectionsByNetworkIsolationKey::new(true);
    let properties = t.new_properties();

    properties.set_quic_server_info(&server1, PrivacyMode::Disabled, &nak(), info1);
    expect(&properties, [Some(info1), None, None, None]);

    properties.set_quic_server_info(&server1, PrivacyMode::Disabled, key1, info2);
    expect(&properties, [Some(info1), None, Some(info2), None]);

    properties.set_quic_server_info(&server2, PrivacyMode::Enabled, key1, info3);
    expect(&properties, [Some(info1), None, Some(info2), Some(info3)]);

    properties.clear(None);
    expect(&properties, [None, None, None, None]);
}

/// GetQuicServerInfo answers with the info of a host under the same canonical suffix when the host has none.
#[test]
fn quic_server_info_canonical_suffix_match() {
    let t = HttpServerPropertiesTest::new();
    // A host under a canonical suffix.
    let foo_server_id = QuicServerId::new("foo.googlevideo.com", 443);
    let foo_server_info = "foo_server_info";
    t.impl_.set_quic_server_info(
        &foo_server_id,
        PrivacyMode::Disabled,
        &nak(),
        foo_server_info,
    );

    // A host under another suffix.
    let baz_server_id = QuicServerId::new("baz.video.com", 443);
    t.impl_.set_quic_server_info(
        &baz_server_id,
        PrivacyMode::Disabled,
        &nak(),
        "baz_server_info",
    );

    // A host under the first suffix gets foo's info.
    let bar_server_id = QuicServerId::new("bar.googlevideo.com", 443);
    assert_eq!(
        Some(foo_server_info.to_owned()),
        t.impl_
            .get_quic_server_info(&bar_server_id, PrivacyMode::Disabled, &nak())
    );
}

/// Canonical suffixes respect NetworkAnonymizationKeys in the QuicServerInfo methods.
#[test]
fn quic_server_info_canonical_suffix_match_with_network_isolation_key() {
    let t = HttpServerPropertiesTest::new();
    // Two servers under one canonical suffix.
    let server1 = QuicServerId::new("foo.googlevideo.com", 80);
    let server2 = QuicServerId::new("bar.googlevideo.com", 80);
    let (server_info1, server_info2) = ("server_info1", "server_info2");

    let _feature = ScopedPartitionConnectionsByNetworkIsolationKey::new(true);
    let properties = t.new_properties();
    let (key1, key2) = (&t.network_anonymization_key1, &t.network_anonymization_key2);
    // Each server under key1, key2 and the empty key.
    let expect = |expected: [Option<&str>; 6]| {
        let mut actual = Vec::new();
        for key in [key1, key2, &nak()] {
            for server in [&server1, &server2] {
                actual.push(properties.get_quic_server_info(server, PrivacyMode::Disabled, key));
            }
        }
        assert_eq!(actual, expected.map(|info| info.map(str::to_owned)));
    };

    // One suffix's info under key1 is reached through the other server under key1 alone.
    properties.set_quic_server_info(&server1, PrivacyMode::Disabled, key1, server_info1);
    expect([
        Some(server_info1),
        Some(server_info1),
        None,
        None,
        None,
        None,
    ]);

    // Other info for the suffix under key2: each key reaches its own.
    properties.set_quic_server_info(&server1, PrivacyMode::Disabled, key2, server_info2);
    expect([
        Some(server_info1),
        Some(server_info1),
        Some(server_info2),
        Some(server_info2),
        None,
        None,
    ]);

    // Clearing destroys it all.
    properties.clear(None);
    expect([None; 6]);
}

/// Of several hosts under a canonical suffix, the most recently used one's info is the answer.
#[test]
fn quic_server_info_canonical_suffix_match_returns_mru_entry() {
    let t = HttpServerPropertiesTest::new();
    let h1_server_id = QuicServerId::new("h1.googlevideo.com", 443);
    let h1_server_info = "h1_server_info";
    t.impl_
        .set_quic_server_info(&h1_server_id, PrivacyMode::Disabled, &nak(), h1_server_info);

    let h2_server_id = QuicServerId::new("h2.googlevideo.com", 443);
    let h2_server_info = "h2_server_info";
    t.impl_
        .set_quic_server_info(&h2_server_id, PrivacyMode::Disabled, &nak(), h2_server_info);

    let foo_server_id = QuicServerId::new("foo.googlevideo.com", 443);

    // h2 is the most recent.
    assert_eq!(
        Some(h2_server_info.to_owned()),
        t.impl_
            .get_quic_server_info(&foo_server_id, PrivacyMode::Disabled, &nak())
    );

    // Reading h1 makes it the most recent.
    t.impl_
        .get_quic_server_info(&h1_server_id, PrivacyMode::Disabled, &nak());

    assert_eq!(
        Some(h1_server_info.to_owned()),
        t.impl_
            .get_quic_server_info(&foo_server_id, PrivacyMode::Disabled, &nak())
    );
}

/// A canonical match does not change the QUIC server info map's recency order.
#[test]
fn quic_server_info_canonical_suffix_match_doesnt_change_order() {
    let t = HttpServerPropertiesTest::new();
    // A host under a canonical suffix.
    let h1_server_id = QuicServerId::new("h1.googlevideo.com", 443);
    let h1_key = quic_key(&h1_server_id, PrivacyMode::Disabled);
    t.impl_.set_quic_server_info(
        &h1_server_id,
        PrivacyMode::Disabled,
        &nak(),
        "h1_server_info",
    );

    // A host under none.
    let h2_server_id = QuicServerId::new("h2.video.com", 443);
    let h2_key = quic_key(&h2_server_id, PrivacyMode::Disabled);
    t.impl_.set_quic_server_info(
        &h2_server_id,
        PrivacyMode::Disabled,
        &nak(),
        "h2_server_info",
    );

    let most_recent = || quic_entries(&t.impl_)[0].0.clone();
    assert_eq!(h2_key, most_recent());

    // A canonical match for h1's suffix.
    let foo_server_id = QuicServerId::new("foo.googlevideo.com", 443);
    assert!(
        t.impl_
            .get_quic_server_info(&foo_server_id, PrivacyMode::Disabled, &nak())
            .is_some()
    );

    // The order is unchanged.
    assert_eq!(h2_key, most_recent());

    // Reading h1 directly makes it the most recent.
    t.impl_
        .get_quic_server_info(&h1_server_id, PrivacyMode::Disabled, &nak());
    assert_eq!(h1_key, most_recent());
}

/// Canonical matching covers info set in memory and info loaded.
#[test]
fn quic_server_info_canonical_suffix_match_set_info_map() {
    let t = HttpServerPropertiesTest::new();
    // Info in the memory cache.
    let h1_server_id = QuicServerId::new("h1.googlevideo.com", 443);
    let h1_server_info = "h1_server_info_memory_cache";
    t.impl_
        .set_quic_server_info(&h1_server_id, PrivacyMode::Disabled, &nak(), h1_server_info);

    // Info loaded from disk.
    let h2_server_id = QuicServerId::new("h2.googlevideo.com", 443);
    let h2_key = quic_key(&h2_server_id, PrivacyMode::Disabled);
    let h3_server_id = QuicServerId::new("h3.ggpht.com", 443);
    let h3_key = quic_key(&h3_server_id, PrivacyMode::Disabled);
    let h3_server_info = "h3_server_info_from_disk";

    const MAX_QUIC_SERVER_ENTRIES: usize = 10;
    t.impl_
        .set_max_server_configs_stored_in_properties(MAX_QUIC_SERVER_ENTRIES);

    let mut quic_server_info_map: QuicServerInfoMap = LruCache::new(MAX_QUIC_SERVER_ENTRIES);
    quic_server_info_map.put(h2_key, "h2_server_info_from_disk".to_owned());
    quic_server_info_map.put(h3_key, h3_server_info.to_owned());
    t.impl_.on_quic_server_info_map_loaded(quic_server_info_map);

    // The memory's entries go ahead of the loaded ones, so its info is the most recent.
    let foo_server_id = QuicServerId::new("foo.googlevideo.com", 443);
    assert_eq!(
        Some(h1_server_info.to_owned()),
        t.impl_
            .get_quic_server_info(&foo_server_id, PrivacyMode::Disabled, &nak())
    );

    // Loaded info is found too.
    let foo_server_id = QuicServerId::new("foo.ggpht.com", 443);
    assert_eq!(
        Some(h3_server_info.to_owned()),
        t.impl_
            .get_quic_server_info(&foo_server_id, PrivacyMode::Disabled, &nak())
    );
}

/// kTestQuicHints.
const TEST_QUIC_HINTS: &str = "www.example.test,443,443,\
www.example.com,443,8443,\
.example.test,443,443,\
www.example.org,www.example.org,443,\
www.example.net,443,www.example.net,\
www.broken-example.test,443,443";

/// kTestWildcardQuicHints.
const TEST_WILDCARD_QUIC_HINTS: &str = ".example1.test,443,443,\
.example2.test,443,8443,\
www.example3.test,443,443,\
.broken-example1.test,443,443";

/// HttpServerPropertiesQuicHintsTest: properties made with kConfigureQuicHints enabled with the test hints, or
/// disabled, on the fixture's clocks.
struct HttpServerPropertiesQuicHintsTest {
    _fixture: HttpServerPropertiesTest,
    enabled: bool,
    properties: HttpServerProperties,
}

impl HttpServerPropertiesQuicHintsTest {
    fn new(enabled: bool) -> Self {
        let fixture = HttpServerPropertiesTest::new();
        let _feature = ScopedQuicHintsFeature::new(QuicHintsFeature {
            enabled,
            quic_hints: if enabled {
                TEST_QUIC_HINTS.to_owned()
            } else {
                String::new()
            },
            wildcard_quic_hints: if enabled {
                TEST_WILDCARD_QUIC_HINTS.to_owned()
            } else {
                String::new()
            },
        });
        let properties = fixture.new_properties();
        Self {
            _fixture: fixture,
            enabled,
            properties,
        }
    }

    fn infos(&self, server: &SchemeHostPort) -> AlternativeServiceInfoVector {
        self.properties
            .get_alternative_service_infos(server, &nak())
    }

    /// One hint at the server's host and `port`, unexpiring, with the default QUIC versions, when enabled;
    /// none when not.
    fn expect_hint(&self, server: &SchemeHostPort, port: u16) {
        let alternative_services = self.infos(server);
        if !self.enabled {
            assert!(alternative_services.is_empty());
            return;
        }
        assert_eq!(1, alternative_services.len());
        let first_hint = &alternative_services[0];
        assert_eq!(first_hint.alternative_service().host, server.host());
        assert_eq!(first_hint.alternative_service().port, port);
        assert_eq!(first_hint.expiration(), Time::MAX);
        assert_eq!(
            first_hint.advertised_versions(),
            default_supported_quic_versions()
        );
    }

    /// The server's hint is one service when enabled, and gone once that service is marked broken.
    fn expect_hint_until_broken(&self, server: &SchemeHostPort) {
        assert_eq!(self.infos(server).len(), usize::from(self.enabled));
        let alternative_service = alt(NextProto::Quic, server.host(), server.port());
        self.properties
            .mark_alternative_service_broken(&alternative_service, &nak());
        assert!(self.infos(server).is_empty());
    }
}

fn quic_hints_same_port(enabled: bool) {
    let t = HttpServerPropertiesQuicHintsTest::new(enabled);
    t.expect_hint(&shp("https", "www.example.test", 443), 443);
}

fn quic_hints_different_port(enabled: bool) {
    let t = HttpServerPropertiesQuicHintsTest::new(enabled);
    t.expect_hint(&shp("https", "www.example.com", 443), 8443);
}

fn quic_hints_invalid_host(enabled: bool) {
    let t = HttpServerPropertiesQuicHintsTest::new(enabled);
    assert!(t.infos(&shp("https", ".example.test", 443)).is_empty());
}

fn quic_hints_invalid_port(enabled: bool) {
    let t = HttpServerPropertiesQuicHintsTest::new(enabled);
    assert!(t.infos(&shp("https", "www.example.org", 443)).is_empty());
}

fn quic_hints_invalid_alternate_port(enabled: bool) {
    let t = HttpServerPropertiesQuicHintsTest::new(enabled);
    assert!(t.infos(&shp("https", "www.example.net", 443)).is_empty());
}

fn quic_hints_broken_alternative_service(enabled: bool) {
    let t = HttpServerPropertiesQuicHintsTest::new(enabled);
    t.expect_hint_until_broken(&shp("https", "www.broken-example.test", 443));
}

fn quic_hints_wildcard_same_port(enabled: bool) {
    let t = HttpServerPropertiesQuicHintsTest::new(enabled);
    t.expect_hint(&shp("https", "www.example1.test", 443), 443);
}

fn quic_hints_wildcard_different_port(enabled: bool) {
    let t = HttpServerPropertiesQuicHintsTest::new(enabled);
    t.expect_hint(&shp("https", "www.example2.test", 443), 8443);
}

/// A wildcard hint starts with a dot.
fn quic_hints_wildcard_missing_dot_prefix(enabled: bool) {
    let t = HttpServerPropertiesQuicHintsTest::new(enabled);
    assert!(t.infos(&shp("https", "www.example3.test", 443)).is_empty());
}

/// Breaking one host's wildcard hint leaves the other hosts under the wildcard theirs.
fn quic_hints_wildcard_broken_alternative_service(enabled: bool) {
    let t = HttpServerPropertiesQuicHintsTest::new(enabled);
    t.expect_hint_until_broken(&shp("https", "www.broken-example1.test", 443));
    t.expect_hint(&shp("https", "test.broken-example1.test", 443), 443);
}

/// The suite's cases, each instantiated for false and true as testing::Bool() does.
macro_rules! quic_hints_cases {
    ($($case:ident),* $(,)?) => {
        mod quic_hints {
            $(
                #[test]
                fn $case() {
                    for enabled in [false, true] {
                        super::$case(enabled);
                    }
                }
            )*
        }
    };
}

quic_hints_cases!(
    quic_hints_same_port,
    quic_hints_different_port,
    quic_hints_invalid_host,
    quic_hints_invalid_port,
    quic_hints_invalid_alternate_port,
    quic_hints_broken_alternative_service,
    quic_hints_wildcard_same_port,
    quic_hints_wildcard_different_port,
    quic_hints_wildcard_missing_dot_prefix,
    quic_hints_wildcard_broken_alternative_service,
);

/// TryQuicByDefault: https servers alone are offered QUIC at their own port, until it is broken.
#[test]
fn try_quic_by_default() {
    let t = HttpServerPropertiesTest::new();
    let https_server1 = shp("https", "foo.test", 443);
    let https_server2 = shp("https", "bar.test", 8443);
    let http_server = shp("http", "foo.test", 80);
    let key = &t.network_anonymization_key1;
    let infos = |server| t.impl_.get_alternative_service_infos(server, key);

    assert!(infos(&https_server1).is_empty());
    t.impl_.set_try_quic_by_default(true);

    let alt_svc1 = infos(&https_server1);
    assert_eq!(1, alt_svc1.len());
    let service1 = alt_svc1[0].alternative_service();
    assert_eq!(*service1, alt(NextProto::Quic, "foo.test", 443));
    assert_eq!(Time::MAX, alt_svc1[0].expiration());
    assert_eq!(
        default_supported_quic_versions(),
        alt_svc1[0].advertised_versions()
    );
    let alt_svc2 = infos(&https_server2);
    assert_eq!(1, alt_svc2.len());
    assert_eq!(
        *alt_svc2[0].alternative_service(),
        alt(NextProto::Quic, "bar.test", 8443)
    );
    assert!(infos(&http_server).is_empty());

    t.impl_.mark_alternative_service_broken(service1, key);
    assert!(infos(&https_server1).is_empty());
    assert_eq!(1, infos(&https_server2).len());
    t.fast_forward_by(TimeDelta::from_minutes(5));
    assert_eq!(1, infos(&https_server1).len());

    t.impl_
        .mark_alternative_service_broken_until_default_network_changes(service1, key);
    assert!(infos(&https_server1).is_empty());
    t.impl_.on_default_network_changed();
    assert_eq!(1, infos(&https_server1).len());

    t.impl_.set_try_quic_by_default(false);
    assert!(infos(&https_server1).is_empty());
}

/// TryQuicByDefaultWithNetworkIsolationKey: a service broken under one key is offered under another.
#[test]
fn try_quic_by_default_with_network_isolation_key() {
    let t = HttpServerPropertiesTest::new();
    let _feature = ScopedPartitionConnectionsByNetworkIsolationKey::new(true);
    let properties = t.new_properties();
    properties.set_try_quic_by_default(true);
    let (key1, key2) = (&t.network_anonymization_key1, &t.network_anonymization_key2);
    let https_server = shp("https", "foo.test", 443);

    let alt_svc = properties.get_alternative_service_infos(&https_server, key1);
    assert_eq!(1, alt_svc.len());
    properties.mark_alternative_service_broken(alt_svc[0].alternative_service(), key1);
    assert!(
        properties
            .get_alternative_service_infos(&https_server, key1)
            .is_empty()
    );
    assert_eq!(
        1,
        properties
            .get_alternative_service_infos(&https_server, key2)
            .len()
    );
}

/// The alternative ports `server` is offered.
fn alternative_ports(t: &HttpServerPropertiesTest, server: &SchemeHostPort) -> Vec<u16> {
    t.impl_
        .get_alternative_service_infos(server, &t.network_anonymization_key1)
        .iter()
        .map(|info| {
            let service = info.alternative_service();
            assert_eq!(service.protocol, Some(NextProto::Quic));
            assert_eq!(service.host, server.host());
            service.port
        })
        .collect()
}

/// DynamicWildcardQuicHints: a wildcard set after construction holds for the hosts under it, each broken alone.
#[test]
fn dynamic_wildcard_quic_hints() {
    let t = HttpServerPropertiesTest::new();
    let subdomain1 = shp("https", "mail.example.test", 443);
    let subdomain2 = shp("https", "docs.example.test", 443);
    assert!(alternative_ports(&t, &subdomain1).is_empty());

    t.impl_
        .set_known_quic_alternative_service(".example.test", 443, 443, true);
    assert_eq!(alternative_ports(&t, &subdomain1), [443]);
    assert_eq!(alternative_ports(&t, &subdomain2), [443]);
    assert!(alternative_ports(&t, &shp("https", "notexample.test", 443)).is_empty());

    t.impl_.mark_alternative_service_broken(
        &alt(NextProto::Quic, "mail.example.test", 443),
        &t.network_anonymization_key1,
    );
    assert!(alternative_ports(&t, &subdomain1).is_empty());
    assert_eq!(alternative_ports(&t, &subdomain2), [443]);
}

/// NestedWildcardQuicHints: the longest wildcard a host is under wins, whatever the order of its siblings.
#[test]
fn nested_wildcard_quic_hints() {
    let t = HttpServerPropertiesTest::new();
    for (suffix, alternate_port) in [
        (".google.com", 443),
        (".subdomaina.google.com", 8443),
        (".subdomainb.google.com", 9443),
    ] {
        t.impl_
            .set_known_quic_alternative_service(suffix, 443, alternate_port, true);
    }
    for (host, port) in [
        ("test.subdomaina.google.com", 8443),
        ("test.subdomainb.google.com", 9443),
        ("api.google.com", 443),
        ("mail.google.com", 443),
        ("video.google.com", 443),
        ("zoo.google.com", 443),
        ("subdomaina.google.com", 443),
    ] {
        assert_eq!(
            alternative_ports(&t, &shp("https", host, 443)),
            [port],
            "{host}"
        );
    }
    assert!(alternative_ports(&t, &shp("https", "google.com", 443)).is_empty());
}

/// TryQuicByDefaultPrecedence: a hint or a canonical host precedes the default, broken or not.
#[test]
fn try_quic_by_default_precedence() {
    let t = HttpServerPropertiesTest::new();
    t.impl_.set_try_quic_by_default(true);
    t.impl_
        .set_known_quic_alternative_service("exact.test", 443, 8443, false);
    t.impl_
        .set_known_quic_alternative_service(".wildcard.test", 443, 9443, true);
    for (host, port) in [
        ("exact.test", 8443),
        ("sub.wildcard.test", 9443),
        ("fallback.test", 443),
    ] {
        assert_eq!(
            alternative_ports(&t, &shp("https", host, 443)),
            [port],
            "{host}"
        );
    }

    // A broken hint is no reason to try the origin's own port.
    let key = &t.network_anonymization_key1;
    t.impl_
        .mark_alternative_service_broken(&alt(NextProto::Quic, "exact.test", 8443), key);
    assert!(alternative_ports(&t, &shp("https", "exact.test", 443)).is_empty());

    // Nor is a canonical host's broken alternative service.
    let canonical_alt_svc = alt(NextProto::Quic, "canonical.test", 443);
    t.impl_.set_quic_alternative_service(
        &shp("https", "bar.c.youtube.com", 443),
        key,
        &canonical_alt_svc,
        t.test_clock.0.get() + TimeDelta::from_days(1),
        &default_supported_quic_versions(),
    );
    let canonical_match_server = shp("https", "foo.c.youtube.com", 443);
    let infos = || {
        t.impl_
            .get_alternative_service_infos(&canonical_match_server, key)
    };
    assert_eq!(1, infos().len());
    assert_eq!(canonical_alt_svc, *infos()[0].alternative_service());
    t.impl_
        .mark_alternative_service_broken(&canonical_alt_svc, key);
    assert!(infos().is_empty());
}

/// RequiresHTTP11 and MaybeForceHTTP11, partitioned, so the key is respected; wss is https.
#[test]
fn requires_http11() {
    let t = HttpServerPropertiesTest::new();
    let _feature = ScopedPartitionConnectionsByNetworkIsolationKey::new(true);
    let properties = t.new_properties();
    let (key1, key2) = (&t.network_anonymization_key1, &t.network_anonymization_key2);

    // HTTP/2 is never used for http, so https and wss alone.
    let server1 = shp("https", "foo.test", 443);
    let server2 = shp("https", "bar.test", 443);
    let server1_wss = shp("wss", "foo.test", 443);
    let server2_wss = shp("wss", "bar.test", 443);
    let expect = |expected: [bool; 6]| {
        for ((server, key), required) in [
            (&server1, key1),
            (&server1, key2),
            (&server2, key1),
            (&server2, key2),
            (&server1_wss, key1),
            (&server2_wss, key1),
        ]
        .into_iter()
        .zip(expected)
        {
            if required {
                expect_http11_required(&properties, server, key);
            } else {
                expect_http11_not_required(&properties, server, key);
            }
        }
    };

    expect([false; 6]);

    properties.set_http11_required(&server1, key1);
    expect([true, false, false, false, true, false]);

    properties.set_http11_required(&server2_wss, key1);
    expect([true, false, true, false, true, true]);

    properties.set_http11_required(&server1, key2);
    expect([true, true, true, false, true, true]);

    // Eviction: add kMaxServersRequiringHttp11Entries servers, rechecking the first ones after each, so the
    // least recently used are the loop's first three.
    let max = u16::try_from(super::http_server_properties::MAX_SERVERS_REQUIRING_HTTP11_ENTRIES)
        .expect("the maximum is a port");
    for i in 0..max {
        let server = shp("https", "foo.test", i + 1);
        properties.set_http11_required(&server, key1);
        expect_http11_required(&properties, &server, key1);

        expect_http11_required(&properties, &server1, key1);
        expect_http11_required(&properties, &server1, key2);
        expect_http11_required(&properties, &server2, key1);
        expect_http11_not_required(&properties, &server2, key2);
    }

    // The three least recently used were evicted.
    for i in 0..max {
        let server = shp("https", "foo.test", i + 1);
        if i < 3 {
            expect_http11_not_required(&properties, &server, key1);
        } else {
            expect_http11_required(&properties, &server, key1);
        }
    }
}

/// This crate's case: a fork on another world's clock and runner holds the properties, broken services and
/// pending expirations it was made with; neither world's later writes reach the other, and each world's expiry
/// runs on its own clock.
#[test]
fn fork_keeps_worlds_apart() {
    let t = HttpServerPropertiesTest::new();
    let server = shp("https", "foo.test", 443);
    let other_server = shp("https", "bar.test", 443);
    let alternative_service = alt(NextProto::Quic, "foo.test", 443);
    t.set_alternative_service(&server, &alternative_service);
    t.impl_.set_supports_spdy(&server, &nak(), true);
    t.impl_
        .mark_alternative_service_broken(&alternative_service, &nak());

    let forced_runner = SingleThreadTaskRunner::new(Time::UNIX_EPOCH, t.now_ticks());
    let forced_clock = SimpleTestClock(Rc::new(Cell::new(t.test_clock.now())));
    let forced = t.impl_.fork(Box::new(forced_clock), &forced_runner);
    assert!(forced.get_supports_spdy(&server, &nak()));
    assert!(forced.is_alternative_service_broken(&alternative_service, &nak()));
    assert_eq!(1, forced_runner.get_pending_task_count());

    // Writes stay in their own world.
    forced.set_http11_required(&other_server, &nak());
    forced.set_supports_spdy(&server, &nak(), false);
    t.impl_.set_supports_spdy(&other_server, &nak(), true);
    assert!(forced.requires_http11(&other_server, &nak()));
    assert!(!t.impl_.requires_http11(&other_server, &nak()));
    assert!(!forced.get_supports_spdy(&server, &nak()));
    assert!(t.impl_.get_supports_spdy(&server, &nak()));
    assert!(!forced.get_supports_spdy(&other_server, &nak()));

    // The observed world's expiry removes the service from its own map alone.
    t.fast_forward_by(seconds(300));
    assert!(
        !t.impl_
            .is_alternative_service_broken(&alternative_service, &nak())
    );
    assert!(!t.has_alternative_service(&server, &nak()));
    assert!(forced.is_alternative_service_broken(&alternative_service, &nak()));
    assert_eq!(
        1,
        forced.get_alternative_service_infos(&server, &nak()).len()
    );

    forced_runner.fast_forward_by(seconds(300));
    assert!(!forced.is_alternative_service_broken(&alternative_service, &nak()));
    assert!(
        forced
            .get_alternative_service_infos(&server, &nak())
            .is_empty()
    );
}
