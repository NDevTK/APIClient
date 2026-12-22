//! Chromium net/http/broken_alternative_services_unittest.cc at 159.0.8154.112, case for case, and this crate's
//! own case for `fork`. The fixture is the delegate; it records each expiry as BrokenAlternativeServicesTest
//! does.

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use super::alternative_service::AlternativeService;
use super::broken_alternative_services::{
    BrokenAlternativeService, BrokenAlternativeServiceList, BrokenAlternativeServices, Delegate,
    RecentlyBrokenAlternativeServices,
};
use crate::base::features::{
    BrokenAlternativeServiceFeatures, ScopedBrokenAlternativeServiceFeatures,
};
use crate::base::lru_cache::LruCache;
use crate::base::network_anonymization_key::NetworkAnonymizationKey;
use crate::base::single_thread_task_runner::SingleThreadTaskRunner;
use crate::base::time::{Time, TimeDelta, TimeTicks};
use crate::ssl::ssl_config::NextProto;

/// kBrokenAlternativeProtocolDelaySecs: the initial delay.
const BROKEN_ALTERNATIVE_PROTOCOL_DELAY_SECS: i64 = 300;

fn seconds(s: i64) -> TimeDelta {
    TimeDelta::from_seconds(s)
}

fn minutes(m: i64) -> TimeDelta {
    TimeDelta::from_minutes(m)
}

#[derive(Default)]
struct ExpiredAltSvcs(RefCell<Vec<BrokenAlternativeService>>);

impl Delegate for ExpiredAltSvcs {
    fn on_expire_broken_alternative_service(
        &self,
        expired_alternative_service: &AlternativeService,
        network_anonymization_key: &NetworkAnonymizationKey,
    ) {
        self.0.borrow_mut().push(BrokenAlternativeService::new(
            expired_alternative_service.clone(),
            network_anonymization_key,
            true,
        ));
    }
}

struct BrokenAlternativeServicesTest {
    test_task_runner: Rc<SingleThreadTaskRunner>,
    broken_services: BrokenAlternativeServices,
    expired_alt_svcs: Rc<ExpiredAltSvcs>,
    network_anonymization_key1: NetworkAnonymizationKey,
    network_anonymization_key2: NetworkAnonymizationKey,
}

impl BrokenAlternativeServicesTest {
    fn new() -> Self {
        let test_task_runner = SingleThreadTaskRunner::new(Time::UNIX_EPOCH, TimeTicks::default());
        let expired_alt_svcs = Rc::new(ExpiredAltSvcs::default());
        let broken_services =
            BrokenAlternativeServices::new(50, delegate(&expired_alt_svcs), &test_task_runner);
        Self {
            test_task_runner,
            broken_services,
            expired_alt_svcs,
            network_anonymization_key1: NetworkAnonymizationKey::create_same_site(
                "http://foo.test",
            ),
            network_anonymization_key2: NetworkAnonymizationKey::create_same_site(
                "http://bar.test",
            ),
        }
    }

    fn fast_forward_by(&self, delta: TimeDelta) {
        self.test_task_runner.fast_forward_by(delta);
    }

    fn now_ticks(&self) -> TimeTicks {
        self.test_task_runner.now_ticks()
    }

    fn expired(&self) -> Vec<BrokenAlternativeService> {
        self.expired_alt_svcs.0.borrow().clone()
    }

    /// EXPECT_EQ on IsBroken, then on WasRecentlyBroken.
    fn expect_state(
        &self,
        service: &BrokenAlternativeService,
        is_broken: bool,
        was_recently_broken: bool,
    ) {
        assert_eq!(
            self.broken_services.is_broken(service),
            is_broken,
            "IsBroken({service:?})"
        );
        assert_eq!(
            self.broken_services.was_recently_broken(service),
            was_recently_broken,
            "WasRecentlyBroken({service:?})"
        );
    }

    /// TestExponentialBackoff.
    fn test_exponential_backoff(
        &self,
        initial_delay: TimeDelta,
        exponential_backoff_on_initial_delay: bool,
    ) {
        self.broken_services.set_delay_params(
            Some(initial_delay),
            Some(exponential_backoff_on_initial_delay),
        );

        let alternative_service = service(
            NextProto::Quic,
            "foo",
            443,
            &NetworkAnonymizationKey::default(),
        );

        self.broken_services.mark_broken(&alternative_service);
        self.fast_forward_by(initial_delay - seconds(1));
        assert!(self.broken_services.is_broken(&alternative_service));
        self.fast_forward_by(seconds(1));
        assert!(!self.broken_services.is_broken(&alternative_service));

        for broken_count in 1..20 {
            self.broken_services.mark_broken(&alternative_service);
            let mut broken_delay = if exponential_backoff_on_initial_delay {
                initial_delay * (1 << broken_count)
            } else {
                seconds(BROKEN_ALTERNATIVE_PROTOCOL_DELAY_SECS) * (1 << (broken_count - 1))
            };
            if broken_delay > TimeDelta::from_days(2) {
                broken_delay = TimeDelta::from_days(2);
            }
            self.fast_forward_by(broken_delay - seconds(1));
            assert!(self.broken_services.is_broken(&alternative_service));
            self.fast_forward_by(seconds(1));
            assert!(!self.broken_services.is_broken(&alternative_service));
        }
    }
}

fn delegate(expired_alt_svcs: &Rc<ExpiredAltSvcs>) -> Weak<dyn Delegate> {
    let delegate: Rc<dyn Delegate> = expired_alt_svcs.clone();
    Rc::downgrade(&delegate)
}

fn service(
    protocol: NextProto,
    host: &str,
    port: u16,
    key: &NetworkAnonymizationKey,
) -> BrokenAlternativeService {
    BrokenAlternativeService::new(
        AlternativeService::new(Some(protocol), host, port),
        key,
        true,
    )
}

#[test]
fn mark_broken() {
    let t = BrokenAlternativeServicesTest::new();
    let alternative_service1 = service(NextProto::Http2, "foo", 443, &t.network_anonymization_key1);
    let alternative_service2 =
        service(NextProto::Http2, "foo", 1234, &t.network_anonymization_key1);
    let alternative_service3 = service(NextProto::Http2, "foo", 443, &t.network_anonymization_key2);
    let broken = |expected: [bool; 3]| {
        assert_eq!(
            [
                t.broken_services.is_broken(&alternative_service1),
                t.broken_services.is_broken(&alternative_service2),
                t.broken_services.is_broken(&alternative_service3),
            ],
            expected
        );
    };

    broken([false, false, false]);
    t.broken_services.mark_broken(&alternative_service1);
    broken([true, false, false]);
    t.broken_services.mark_broken(&alternative_service2);
    broken([true, true, false]);
    t.broken_services.mark_broken(&alternative_service3);
    broken([true, true, true]);
    t.broken_services.confirm(&alternative_service1);
    broken([false, true, true]);
    t.broken_services.confirm(&alternative_service2);
    broken([false, false, true]);
    t.broken_services.confirm(&alternative_service3);
    broken([false, false, false]);

    assert_eq!(0, t.expired().len());
}

#[test]
fn mark_broken_until_default_network_changes() {
    let t = BrokenAlternativeServicesTest::new();
    let alternative_service1 = service(NextProto::Http2, "foo", 443, &t.network_anonymization_key1);
    let alternative_service2 =
        service(NextProto::Http2, "foo", 1234, &t.network_anonymization_key1);
    let alternative_service3 = service(NextProto::Http2, "foo", 443, &t.network_anonymization_key2);
    let states = |expected: [bool; 3]| {
        t.expect_state(&alternative_service1, expected[0], expected[0]);
        t.expect_state(&alternative_service2, expected[1], expected[1]);
        t.expect_state(&alternative_service3, expected[2], expected[2]);
    };
    states([false, false, false]);

    t.broken_services
        .mark_broken_until_default_network_changes(&alternative_service1);
    states([true, false, false]);

    t.broken_services
        .mark_broken_until_default_network_changes(&alternative_service2);
    states([true, true, false]);

    t.broken_services
        .mark_broken_until_default_network_changes(&alternative_service3);
    states([true, true, true]);

    t.broken_services.confirm(&alternative_service1);
    states([false, true, true]);

    t.broken_services.confirm(&alternative_service2);
    states([false, false, true]);

    t.broken_services.confirm(&alternative_service3);
    states([false, false, false]);

    assert_eq!(0, t.expired().len());
}

#[test]
fn mark_recently_broken() {
    let t = BrokenAlternativeServicesTest::new();
    let alternative_service1 = service(NextProto::Http2, "foo", 443, &t.network_anonymization_key1);
    let alternative_service2 = service(NextProto::Http2, "foo", 443, &t.network_anonymization_key2);

    t.expect_state(&alternative_service1, false, false);
    t.expect_state(&alternative_service2, false, false);

    t.broken_services
        .mark_recently_broken(&alternative_service1);
    t.expect_state(&alternative_service1, false, true);
    t.expect_state(&alternative_service2, false, false);

    t.broken_services
        .mark_recently_broken(&alternative_service2);
    t.expect_state(&alternative_service1, false, true);
    t.expect_state(&alternative_service2, false, true);

    t.broken_services.confirm(&alternative_service1);
    t.expect_state(&alternative_service1, false, false);
    t.expect_state(&alternative_service2, false, true);

    t.broken_services.confirm(&alternative_service2);
    t.expect_state(&alternative_service1, false, false);
    t.expect_state(&alternative_service2, false, false);
}

#[test]
fn on_default_network_changed() {
    let t = BrokenAlternativeServicesTest::new();
    let alternative_service1 = service(NextProto::Quic, "foo", 443, &t.network_anonymization_key1);
    let alternative_service2 = service(NextProto::Quic, "bar", 443, &t.network_anonymization_key1);
    let alternative_service3 = service(NextProto::Quic, "foo", 443, &t.network_anonymization_key2);

    t.expect_state(&alternative_service1, false, false);
    t.expect_state(&alternative_service2, false, false);
    t.expect_state(&alternative_service3, false, false);

    // Broken until the default network changes: broken and recently broken, with its expiration task posted.
    t.broken_services
        .mark_broken_until_default_network_changes(&alternative_service1);
    t.expect_state(&alternative_service1, true, true);
    t.expect_state(&alternative_service2, false, false);
    t.expect_state(&alternative_service3, false, false);
    assert_eq!(1, t.test_task_runner.get_pending_task_count());

    // One second before its brokenness expires, then at its expiry.
    t.fast_forward_by(minutes(5) - seconds(1));
    t.expect_state(&alternative_service1, true, true);
    t.fast_forward_by(seconds(1));
    t.expect_state(&alternative_service1, false, true);

    t.broken_services
        .mark_broken_until_default_network_changes(&alternative_service2);
    t.expect_state(&alternative_service2, true, true);
    t.expect_state(&alternative_service1, false, true);
    t.expect_state(&alternative_service3, false, false);

    t.broken_services.mark_broken(&alternative_service3);
    t.expect_state(&alternative_service3, true, true);
    t.expect_state(&alternative_service2, true, true);
    t.expect_state(&alternative_service1, false, true);

    // The default network changes: the two marked until it did work; the one marked broken is unaffected.
    t.broken_services.on_default_network_changed();
    t.expect_state(&alternative_service1, false, false);
    t.expect_state(&alternative_service2, false, false);
    t.expect_state(&alternative_service3, true, true);
}

/// ExpireBrokenAlternativeServiceOnDefaultNetwork and ExpireBrokenAlternateProtocolMappings, which differ in
/// how the service was marked.
fn expire_broken_alternative_service(on_default_network: bool) {
    let t = BrokenAlternativeServicesTest::new();
    let alternative_service = service(NextProto::Quic, "foo", 443, &t.network_anonymization_key1);

    if on_default_network {
        t.broken_services
            .mark_broken_until_default_network_changes(&alternative_service);
    } else {
        t.broken_services.mark_broken(&alternative_service);
    }
    assert_eq!(1, t.test_task_runner.get_pending_task_count());

    // One time quantum before its brokenness expires.
    t.fast_forward_by(minutes(5) - seconds(1));
    assert!(t.broken_services.is_broken(&alternative_service));
    assert_eq!(0, t.expired().len());
    assert_eq!(1, t.test_task_runner.get_pending_task_count());

    // Its brokenness expires, and it stays recently broken.
    t.fast_forward_by(seconds(1));
    assert!(!t.broken_services.is_broken(&alternative_service));
    assert!(!t.test_task_runner.has_pending_task());
    assert_eq!(t.expired(), std::slice::from_ref(&alternative_service));
    assert!(t.broken_services.was_recently_broken(&alternative_service));
}

#[test]
fn expire_broken_alternative_service_on_default_network() {
    expire_broken_alternative_service(true);
}

#[test]
fn expire_broken_alternate_protocol_mappings() {
    expire_broken_alternative_service(false);
}

#[test]
fn is_broken() {
    let t = BrokenAlternativeServicesTest::new();
    let alternative_service = service(
        NextProto::Quic,
        "foo",
        443,
        &NetworkAnonymizationKey::default(),
    );

    assert!(!t.broken_services.is_broken(&alternative_service));
    assert_eq!(
        None,
        t.broken_services
            .brokenness_expiration(&alternative_service)
    );

    t.broken_services.mark_broken(&alternative_service);
    assert!(t.broken_services.is_broken(&alternative_service));
    assert_eq!(
        Some(t.now_ticks() + minutes(5)),
        t.broken_services
            .brokenness_expiration(&alternative_service)
    );

    t.fast_forward_by(minutes(5));
    assert!(!t.broken_services.is_broken(&alternative_service));
    assert_eq!(
        None,
        t.broken_services
            .brokenness_expiration(&alternative_service)
    );

    t.broken_services.mark_broken(&alternative_service);
    assert!(t.broken_services.is_broken(&alternative_service));
    assert_eq!(
        Some(t.now_ticks() + minutes(10)),
        t.broken_services
            .brokenness_expiration(&alternative_service)
    );

    t.broken_services.confirm(&alternative_service);
    assert!(!t.broken_services.is_broken(&alternative_service));
    assert_eq!(
        None,
        t.broken_services
            .brokenness_expiration(&alternative_service)
    );
}

/// Backoff applies whichever MarkBroken was used: broken on the default network, expired after one delay,
/// marked broken, the default network changes, and the brokenness expires after two delays.
#[test]
fn broken_after_broken_on_default_network() {
    let t = BrokenAlternativeServicesTest::new();
    let alternative_service = service(
        NextProto::Quic,
        "foo",
        443,
        &NetworkAnonymizationKey::default(),
    );
    let delay = seconds(BROKEN_ALTERNATIVE_PROTOCOL_DELAY_SECS);

    t.broken_services
        .mark_broken_until_default_network_changes(&alternative_service);
    t.expect_state(&alternative_service, true, true);

    t.fast_forward_by(delay - seconds(1));
    t.expect_state(&alternative_service, true, true);
    t.fast_forward_by(seconds(1));
    t.expect_state(&alternative_service, false, true);

    t.broken_services.mark_broken(&alternative_service);
    t.expect_state(&alternative_service, true, true);

    // The delay has doubled.
    t.fast_forward_by(delay * 2 - seconds(1));
    t.expect_state(&alternative_service, true, true);

    t.broken_services.on_default_network_changed();
    t.expect_state(&alternative_service, true, true);

    t.fast_forward_by(seconds(1));
    t.expect_state(&alternative_service, false, true);
}

/// Backoff applies whichever MarkBroken was used: marked broken, expired after one delay, broken on the default
/// network, expired after two delays, and the default network changes.
#[test]
fn broken_on_default_network_after_broken() {
    let t = BrokenAlternativeServicesTest::new();
    let alternative_service = service(
        NextProto::Quic,
        "foo",
        443,
        &NetworkAnonymizationKey::default(),
    );
    let delay = seconds(BROKEN_ALTERNATIVE_PROTOCOL_DELAY_SECS);

    t.broken_services.mark_broken(&alternative_service);
    t.expect_state(&alternative_service, true, true);

    t.fast_forward_by(delay - seconds(1));
    t.expect_state(&alternative_service, true, true);

    t.fast_forward_by(seconds(1));
    t.expect_state(&alternative_service, false, true);

    t.broken_services
        .mark_broken_until_default_network_changes(&alternative_service);
    // The delay has doubled.
    t.fast_forward_by(delay * 2 - seconds(1));
    t.expect_state(&alternative_service, true, true);

    t.fast_forward_by(seconds(1));
    t.expect_state(&alternative_service, false, true);

    // The default network changes, and the service works.
    t.broken_services.on_default_network_changed();
    t.expect_state(&alternative_service, false, false);
}

/// Backoff applies to a service marked broken until the default network changes, and the change clears it.
#[test]
fn broken_until_default_network_change_with_exponential_backoff() {
    let t = BrokenAlternativeServicesTest::new();
    let alternative_service = service(
        NextProto::Quic,
        "foo",
        443,
        &NetworkAnonymizationKey::default(),
    );
    let delay = seconds(BROKEN_ALTERNATIVE_PROTOCOL_DELAY_SECS);

    t.broken_services
        .mark_broken_until_default_network_changes(&alternative_service);
    t.expect_state(&alternative_service, true, true);
    assert_eq!(1, t.test_task_runner.get_pending_task_count());
    assert_eq!(delay, t.test_task_runner.next_pending_task_delay());
    // The first expiry.
    t.fast_forward_by(delay - seconds(1));
    t.expect_state(&alternative_service, true, true);
    t.fast_forward_by(seconds(1));
    t.expect_state(&alternative_service, false, true);

    t.broken_services
        .mark_broken_until_default_network_changes(&alternative_service);
    t.expect_state(&alternative_service, true, true);
    assert_eq!(1, t.test_task_runner.get_pending_task_count());
    assert_eq!(delay * 2, t.test_task_runner.next_pending_task_delay());

    // The second expiry.
    t.fast_forward_by(delay * 2 - seconds(1));
    t.expect_state(&alternative_service, true, true);
    t.fast_forward_by(seconds(1));
    t.expect_state(&alternative_service, false, true);

    // The default network changes, and the service works.
    t.broken_services.on_default_network_changed();
    t.expect_state(&alternative_service, false, false);

    // The backoff is cleared.
    t.broken_services
        .mark_broken_until_default_network_changes(&alternative_service);
    t.expect_state(&alternative_service, true, true);
    assert_eq!(1, t.test_task_runner.get_pending_task_count());
    assert_eq!(delay, t.test_task_runner.next_pending_task_delay());
}

/// The delay doubles with each mark until the tenth, from which the maximum, 2 days, holds.
#[test]
fn exponential_backoff() {
    let t = BrokenAlternativeServicesTest::new();
    let alternative_service = service(
        NextProto::Quic,
        "foo",
        443,
        &NetworkAnonymizationKey::default(),
    );

    for delay_minutes in [5, 10, 20, 40, 80, 160, 320, 640, 1280, 2560, 2880, 2880] {
        t.broken_services.mark_broken(&alternative_service);
        t.fast_forward_by(minutes(delay_minutes) - seconds(1));
        assert!(
            t.broken_services.is_broken(&alternative_service),
            "{delay_minutes} minutes"
        );
        t.fast_forward_by(seconds(1));
        assert!(
            !t.broken_services.is_broken(&alternative_service),
            "{delay_minutes} minutes"
        );
    }
}

#[test]
fn exponential_backoff_one_second_true() {
    BrokenAlternativeServicesTest::new().test_exponential_backoff(seconds(1), true);
}

#[test]
fn exponential_backoff_one_second_false() {
    BrokenAlternativeServicesTest::new().test_exponential_backoff(seconds(1), false);
}

#[test]
fn exponential_backoff_five_seconds_true() {
    BrokenAlternativeServicesTest::new().test_exponential_backoff(seconds(5), true);
}

#[test]
fn exponential_backoff_five_seconds_false() {
    BrokenAlternativeServicesTest::new().test_exponential_backoff(seconds(5), false);
}

#[test]
fn exponential_backoff_ten_seconds_true() {
    BrokenAlternativeServicesTest::new().test_exponential_backoff(seconds(10), true);
}

#[test]
fn exponential_backoff_ten_seconds_false() {
    BrokenAlternativeServicesTest::new().test_exponential_backoff(seconds(10), false);
}

#[test]
fn exponential_backoff_five_minutes_true() {
    BrokenAlternativeServicesTest::new()
        .test_exponential_backoff(seconds(BROKEN_ALTERNATIVE_PROTOCOL_DELAY_SECS), true);
}

#[test]
fn exponential_backoff_five_minutes_false() {
    BrokenAlternativeServicesTest::new()
        .test_exponential_backoff(seconds(BROKEN_ALTERNATIVE_PROTOCOL_DELAY_SECS), false);
}

/// RemoveExpiredBrokenAltSvc and its NetworkAnonymizationKey twin: service A, marked broken many times, is
/// marked again just before service B's first mark; B's brokenness expires first.
fn remove_expired_broken_alt_svc_case(
    alternative_service1: &BrokenAlternativeService,
    alternative_service2: &BrokenAlternativeService,
    t: &BrokenAlternativeServicesTest,
) {
    // Mark A broken and let the brokenness expire, a few times.
    for (delay_minutes, expired) in [(5, 1), (10, 2), (20, 3)] {
        t.broken_services.mark_broken(alternative_service1);
        assert_eq!(1, t.test_task_runner.get_pending_task_count());
        t.fast_forward_by(minutes(delay_minutes));
        assert_eq!(expired, t.expired().len());
        assert_eq!(t.expired().last(), Some(alternative_service1));
    }

    t.expired_alt_svcs.0.borrow_mut().clear();

    // A takes the longer delay, B the shorter.
    t.broken_services.mark_broken(alternative_service1);
    t.broken_services.mark_broken(alternative_service2);

    assert!(t.broken_services.is_broken(alternative_service1));
    assert!(t.broken_services.is_broken(alternative_service2));

    // One time quantum before B's brokenness expires.
    t.fast_forward_by(minutes(5) - seconds(1));

    assert!(t.broken_services.is_broken(alternative_service1));
    assert!(t.broken_services.is_broken(alternative_service2));
    assert_eq!(0, t.expired().len());

    // B is no longer broken.
    t.fast_forward_by(seconds(1));

    assert!(t.broken_services.is_broken(alternative_service1));
    assert!(!t.broken_services.is_broken(alternative_service2));
    assert_eq!(t.expired(), std::slice::from_ref(alternative_service2));

    // One time quantum before A's brokenness expires.
    t.fast_forward_by(minutes(40) - minutes(5) - seconds(1));

    assert!(t.broken_services.is_broken(alternative_service1));
    assert!(!t.broken_services.is_broken(alternative_service2));
    assert_eq!(t.expired(), std::slice::from_ref(alternative_service2));

    // A is no longer broken.
    t.fast_forward_by(seconds(1));

    assert!(!t.broken_services.is_broken(alternative_service1));
    assert!(!t.broken_services.is_broken(alternative_service2));
    assert_eq!(
        t.expired(),
        [alternative_service2.clone(), alternative_service1.clone()]
    );
}

#[test]
fn remove_expired_broken_alt_svc() {
    let t = BrokenAlternativeServicesTest::new();
    let alternative_service1 = service(NextProto::Quic, "foo", 443, &t.network_anonymization_key1);
    let alternative_service2 = service(NextProto::Quic, "bar", 443, &t.network_anonymization_key2);
    remove_expired_broken_alt_svc_case(&alternative_service1, &alternative_service2, &t);
}

/// The same with one alternative service under two NetworkAnonymizationKeys.
#[test]
fn remove_expired_broken_alt_svc_with_network_anonymization_key() {
    let t = BrokenAlternativeServicesTest::new();
    let alternative_service1 = service(NextProto::Quic, "foo", 443, &t.network_anonymization_key1);
    let alternative_service2 = service(NextProto::Quic, "foo", 443, &t.network_anonymization_key2);
    remove_expired_broken_alt_svc_case(&alternative_service1, &alternative_service2, &t);
}

#[test]
fn set_broken_alternative_services() {
    let t = BrokenAlternativeServicesTest::new();
    let alternative_service1 = service(
        NextProto::Quic,
        "foo1",
        443,
        &NetworkAnonymizationKey::default(),
    );
    let alternative_service2 = service(
        NextProto::Quic,
        "foo2",
        443,
        &NetworkAnonymizationKey::default(),
    );

    let delay1 = minutes(1);

    let broken_list: BrokenAlternativeServiceList =
        vec![(alternative_service1.clone(), t.now_ticks() + delay1)];

    let mut recently_broken_map: RecentlyBrokenAlternativeServices = LruCache::new(10);
    recently_broken_map.put(alternative_service1.clone(), 1);
    recently_broken_map.put(alternative_service2.clone(), 2);

    t.broken_services
        .set_broken_and_recently_broken_alternative_services(broken_list, recently_broken_map);

    assert!(t.broken_services.is_broken(&alternative_service1));
    assert!(!t.broken_services.is_broken(&alternative_service2));

    assert!(t.broken_services.was_recently_broken(&alternative_service1));
    assert!(t.broken_services.was_recently_broken(&alternative_service2));

    // Service 1 expires after the listed delay.
    t.fast_forward_by(delay1 - seconds(1));
    assert!(t.broken_services.is_broken(&alternative_service1));

    t.fast_forward_by(seconds(1));
    assert!(!t.broken_services.is_broken(&alternative_service1));

    // The given broken counts set the next delays.
    t.broken_services.mark_broken(&alternative_service2);
    t.broken_services.mark_broken(&alternative_service1);

    t.fast_forward_by(minutes(10) - seconds(1));
    assert!(t.broken_services.is_broken(&alternative_service1));
    assert!(t.broken_services.is_broken(&alternative_service2));

    t.fast_forward_by(seconds(1));
    assert!(!t.broken_services.is_broken(&alternative_service1));
    assert!(t.broken_services.is_broken(&alternative_service2));

    t.fast_forward_by(minutes(20) - minutes(10) - seconds(1));
    assert!(!t.broken_services.is_broken(&alternative_service1));
    assert!(t.broken_services.is_broken(&alternative_service2));

    t.fast_forward_by(seconds(1));
    assert!(!t.broken_services.is_broken(&alternative_service1));
    assert!(!t.broken_services.is_broken(&alternative_service2));
}

#[test]
fn set_broken_alternative_services_with_existing() {
    let t = BrokenAlternativeServicesTest::new();
    let alternative_service1 = service(
        NextProto::Quic,
        "foo1",
        443,
        &NetworkAnonymizationKey::default(),
    );
    let alternative_service2 = service(NextProto::Quic, "foo2", 443, &t.network_anonymization_key1);
    let alternative_service3 = service(NextProto::Quic, "foo3", 443, &t.network_anonymization_key2);

    let broken_list: BrokenAlternativeServiceList = vec![
        (alternative_service1.clone(), t.now_ticks() + minutes(3)),
        (alternative_service3.clone(), t.now_ticks() + minutes(1)),
    ];

    let mut recently_broken_map: RecentlyBrokenAlternativeServices = LruCache::new(10);
    recently_broken_map.put(alternative_service1.clone(), 1);
    recently_broken_map.put(alternative_service3.clone(), 1);

    t.broken_services.mark_broken(&alternative_service1);
    t.broken_services.mark_broken(&alternative_service2);

    // Services 1 and 2 expire in 5 minutes. The list overwrites 1's expiration with 3 minutes and adds 3 with
    // 1 minute.
    t.broken_services
        .set_broken_and_recently_broken_alternative_services(broken_list, recently_broken_map);

    let broken = |expected: [bool; 3]| {
        assert_eq!(
            [
                t.broken_services.is_broken(&alternative_service1),
                t.broken_services.is_broken(&alternative_service2),
                t.broken_services.is_broken(&alternative_service3),
            ],
            expected
        );
    };
    broken([true, true, true]);

    // Service 3's brokenness expires in 1 minute.
    t.fast_forward_by(minutes(1) - seconds(1));
    broken([true, true, true]);
    t.fast_forward_by(seconds(1));
    broken([true, true, false]);

    // Service 1's in 2 more minutes.
    t.fast_forward_by(minutes(2) - seconds(1));
    broken([true, true, false]);
    t.fast_forward_by(seconds(1));
    broken([false, true, false]);

    // Service 2's in 2 more minutes.
    t.fast_forward_by(minutes(2) - seconds(1));
    broken([false, true, false]);
    t.fast_forward_by(seconds(1));
    broken([false, false, false]);

    // The recency order: a service in the given map that was not recently broken here, only service 3, goes
    // behind those that were.
    let order: Vec<BrokenAlternativeService> = t
        .broken_services
        .recently_broken_alternative_services()
        .into_iter()
        .map(|(service, _)| service)
        .collect();
    assert_eq!(
        order,
        [
            alternative_service2,
            alternative_service1,
            alternative_service3
        ]
    );
}

/// When a broken service expires, the next one's expiration task is scheduled.
#[test]
fn schedule_expire_task_after_expire() {
    let t = BrokenAlternativeServicesTest::new();
    let alternative_service1 = service(
        NextProto::Quic,
        "foo",
        443,
        &NetworkAnonymizationKey::default(),
    );
    let alternative_service2 = service(
        NextProto::Quic,
        "bar",
        443,
        &NetworkAnonymizationKey::default(),
    );

    // Service 1's next delay grows.
    t.broken_services.mark_broken(&alternative_service1);
    t.fast_forward_by(minutes(5));
    assert!(!t.broken_services.is_broken(&alternative_service1));
    assert!(!t.test_task_runner.has_pending_task());

    // Service 2's brokenness expires first.
    t.broken_services.mark_broken(&alternative_service1);
    t.broken_services.mark_broken(&alternative_service2);

    t.fast_forward_by(minutes(5));
    assert!(!t.broken_services.is_broken(&alternative_service2));
    assert!(t.broken_services.is_broken(&alternative_service1));

    // Service 1's expiration is scheduled.
    assert!(t.test_task_runner.has_pending_task());
}

#[test]
fn clear() {
    let t = BrokenAlternativeServicesTest::new();
    let alternative_service1 = service(
        NextProto::Quic,
        "foo",
        443,
        &NetworkAnonymizationKey::default(),
    );
    let alternative_service2 = service(
        NextProto::Quic,
        "bar",
        443,
        &NetworkAnonymizationKey::default(),
    );

    t.broken_services.mark_broken(&alternative_service1);
    t.broken_services
        .mark_recently_broken(&alternative_service2);

    assert!(t.broken_services.is_broken(&alternative_service1));
    assert!(t.broken_services.was_recently_broken(&alternative_service1));
    assert!(t.broken_services.was_recently_broken(&alternative_service2));

    t.broken_services.clear();

    assert!(!t.broken_services.is_broken(&alternative_service1));
    assert!(!t.broken_services.was_recently_broken(&alternative_service1));
    assert!(!t.broken_services.was_recently_broken(&alternative_service2));

    let broken_list: BrokenAlternativeServiceList =
        vec![(alternative_service1.clone(), t.now_ticks() + minutes(1))];

    let mut recently_broken_map: RecentlyBrokenAlternativeServices = LruCache::new(10);
    recently_broken_map.put(alternative_service2.clone(), 2);

    t.broken_services
        .set_broken_and_recently_broken_alternative_services(broken_list, recently_broken_map);

    assert!(t.broken_services.is_broken(&alternative_service1));
    assert!(t.broken_services.was_recently_broken(&alternative_service1));
    assert!(t.broken_services.was_recently_broken(&alternative_service2));

    t.broken_services.clear();

    assert!(!t.broken_services.is_broken(&alternative_service1));
    assert!(!t.broken_services.was_recently_broken(&alternative_service1));
    assert!(!t.broken_services.was_recently_broken(&alternative_service2));
}

#[test]
fn initial_delay_finch_flag() {
    let t = BrokenAlternativeServicesTest::new();
    let _feature_list =
        ScopedBrokenAlternativeServiceFeatures::new(BrokenAlternativeServiceFeatures {
            initial_delay_for_broken_alternative_service: Some(seconds(10)),
            ..Default::default()
        });

    let broken_services =
        BrokenAlternativeServices::new(50, delegate(&t.expired_alt_svcs), &t.test_task_runner);
    let alternative_service = service(NextProto::Http2, "foo", 443, &t.network_anonymization_key1);

    broken_services.mark_broken(&alternative_service);
    assert_eq!(
        Some(t.now_ticks() + seconds(10)),
        broken_services.brokenness_expiration(&alternative_service)
    );
}

#[test]
fn max_delay_finch_flag() {
    let t = BrokenAlternativeServicesTest::new();
    let _feature_list =
        ScopedBrokenAlternativeServiceFeatures::new(BrokenAlternativeServiceFeatures {
            max_delay_for_broken_alternative_service: Some(seconds(100)),
            ..Default::default()
        });

    let broken_services =
        BrokenAlternativeServices::new(50, delegate(&t.expired_alt_svcs), &t.test_task_runner);
    let alternative_service = service(NextProto::Http2, "foo", 443, &t.network_anonymization_key1);

    broken_services.mark_broken(&alternative_service);
    t.fast_forward_by(seconds(300));
    broken_services.mark_broken(&alternative_service);

    assert_eq!(
        Some(t.now_ticks() + seconds(100)),
        broken_services.brokenness_expiration(&alternative_service)
    );
}

/// This crate's case: a fork on another world's runner keeps the marks, counts and pending expirations it was
/// made with, runs its expirations on its own clock, and neither world's later writes reach the other.
#[test]
fn fork_keeps_worlds_apart() {
    let t = BrokenAlternativeServicesTest::new();
    let alternative_service1 = service(NextProto::Quic, "foo", 443, &t.network_anonymization_key1);
    let alternative_service2 = service(NextProto::Quic, "bar", 443, &t.network_anonymization_key1);
    t.broken_services.mark_broken(&alternative_service1);

    let forced_runner = SingleThreadTaskRunner::new(Time::UNIX_EPOCH, t.now_ticks());
    let forced_expired = Rc::new(ExpiredAltSvcs::default());
    let forced = t
        .broken_services
        .fork(delegate(&forced_expired), &forced_runner);
    assert_eq!(1, forced_runner.get_pending_task_count());
    assert_eq!(minutes(5), forced_runner.next_pending_task_delay());

    forced.mark_broken(&alternative_service2);
    forced.confirm(&alternative_service1);
    t.expect_state(&alternative_service1, true, true);
    t.expect_state(&alternative_service2, false, false);
    assert!(!forced.is_broken(&alternative_service1));
    assert!(forced.is_broken(&alternative_service2));

    // The observed world's expiry is told to its own delegate only.
    t.fast_forward_by(minutes(5));
    assert_eq!(t.expired(), std::slice::from_ref(&alternative_service1));
    assert!(forced_expired.0.borrow().is_empty());
    assert!(forced.is_broken(&alternative_service2));
    forced_runner.fast_forward_by(minutes(5));
    assert_eq!(
        *forced_expired.0.borrow(),
        std::slice::from_ref(&alternative_service2)
    );
    assert_eq!(t.expired(), [alternative_service1]);
}
