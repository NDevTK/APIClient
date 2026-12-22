//! net/dns/resolve_context_unittest.cc at 159.0.8154.112, its classic DNS cases case for case. The cases about DoH
//! servers, the host caches, the platform resolver and SSLConfigService's ECH mode are not ported with what they
//! test; a case that reads both classic and DoH servers keeps its classic half.

use std::rc::Rc;

use super::dns_config::DnsConfig;
use super::dns_server_iterator::ClassicDnsServerIterator;
use super::dns_session::DnsSession;
use super::public::dns_protocol;
use super::resolve_context::ResolveContext;
use crate::base::features;
use crate::base::ip_address::IpAddress;
use crate::base::ip_endpoint::IpEndPoint;
use crate::base::net_errors::ERR_FAILED;
use crate::base::single_thread_task_runner::SingleThreadTaskRunner;
use crate::base::time::{Time, TimeDelta, TimeTicks};
use crate::socket::client_socket_factory::ClientSocketFactory;
use crate::socket::datagram_client_socket::{BindType, DatagramClientSocket};
use crate::socket::transport_client_socket::TransportClientSocket;

const MS_10: TimeDelta = TimeDelta::from_milliseconds(10);

fn clock() -> Rc<SingleThreadTaskRunner> {
    SingleThreadTaskRunner::new(Time::UNIX_EPOCH, TimeTicks::default())
}

/// No case starts a transaction.
struct NullSocketFactory;

impl ClientSocketFactory for NullSocketFactory {
    fn create_datagram_client_socket(&self, _: BindType) -> Rc<dyn DatagramClientSocket> {
        panic!("no case opens a socket")
    }
    fn create_transport_client_socket(&self, _: &[IpEndPoint]) -> Rc<dyn TransportClientSocket> {
        panic!("no case opens a socket")
    }
}

fn context() -> Rc<ResolveContext> {
    ResolveContext::new(Rc::new(NullSocketFactory), clock())
}

/// CreateDnsSession, whose random callback no case reaches.
fn create_dns_session(config: &DnsConfig) -> Rc<DnsSession> {
    let null_random_callback = Rc::new(|_, _| panic!("no case draws a query ID"));
    DnsSession::new(config.clone(), null_random_callback, clock())
}

/// CreateDnsConfig.
fn create_dns_config(num_servers: u8) -> DnsConfig {
    DnsConfig::new(
        (0..num_servers)
            .map(|i| {
                IpEndPoint::new(
                    IpAddress::from_bytes(&[192, 168, 1, i]),
                    dns_protocol::DEFAULT_PORT,
                )
            })
            .collect(),
    )
}

/// The servers of the first `n` attempts of a new query.
fn attempts(context: &ResolveContext, session: &Rc<DnsSession>, n: usize) -> Vec<usize> {
    let mut iterator: ClassicDnsServerIterator =
        context.get_classic_dns_iterator(session.config(), session);
    (0..n)
        .map(|_| {
            assert!(iterator.attempt_available());
            iterator.get_next_attempt_index()
        })
        .collect()
}

/// A new session at a dropped one's address is another session. Its context holds the old session's allocation
/// through a Weak, so the address is never reused; the case checks that a dropped session's data is not the new
/// one's.
#[test]
fn reused_session_pointer() {
    let config = create_dns_config(1);
    let context = context();
    let session = create_dns_session(&config);
    context.invalidate_caches_and_per_session_data(Some(&session));
    assert_eq!(attempts(&context, &session, 1), [0]);
    drop(session);

    let session = create_dns_session(&config);
    assert!(!context.is_current_session(&session));
    context.record_server_success(0, &session);
    assert!(
        !context
            .get_classic_dns_iterator(&config, &session)
            .attempt_available()
    );
}

#[test]
fn failures_consecutive() {
    let context = context();
    let config = create_dns_config(2);
    let session = create_dns_session(&config);
    context.invalidate_caches_and_per_session_data(Some(&session));

    // Expect server preference to change after |config.attempts| failures.
    for _ in 0..config.attempts {
        assert_eq!(attempts(&context, &session, 2), [0, 1]);
        context.record_server_failure(1, ERR_FAILED, &session);
    }
    assert_eq!(attempts(&context, &session, 2), [0, 0]);

    // Expect failures to be reset on successful request.
    context.record_server_success(1, &session);
    assert_eq!(attempts(&context, &session, 2), [0, 1]);
}

#[test]
fn failures_non_consecutive() {
    let context = context();
    let config = create_dns_config(2);
    let session = create_dns_session(&config);
    context.invalidate_caches_and_per_session_data(Some(&session));

    for _ in 0..config.attempts - 1 {
        assert_eq!(attempts(&context, &session, 2), [0, 1]);
        context.record_server_failure(1, ERR_FAILED, &session);
    }
    assert_eq!(attempts(&context, &session, 2), [0, 1]);

    context.record_server_success(1, &session);
    assert_eq!(attempts(&context, &session, 2), [0, 1]);

    // Expect server stay preferred through non-consecutive failures.
    context.record_server_failure(1, ERR_FAILED, &session);
    assert_eq!(attempts(&context, &session, 2), [0, 1]);
}

#[test]
fn failures_no_session() {
    let context = context();
    let config = create_dns_config(2);
    let session = create_dns_session(&config);
    let available = || {
        context
            .get_classic_dns_iterator(&config, &session)
            .attempt_available()
    };

    // No expected change from recording failures.
    for _ in 0..config.attempts {
        assert!(!available());
        context.record_server_failure(1, ERR_FAILED, &session);
    }
    assert!(!available());
}

#[test]
fn failures_different_session() {
    let config1 = create_dns_config(1);
    let session1 = create_dns_session(&config1);
    let session2 = create_dns_session(&create_dns_config(2));
    let context = context();
    context.invalidate_caches_and_per_session_data(Some(&session2));

    // No change from recording failures to wrong session.
    for _ in 0..config1.attempts {
        assert_eq!(attempts(&context, &session2, 2), [0, 1]);
        context.record_server_failure(1, ERR_FAILED, &session1);
    }
    assert_eq!(attempts(&context, &session2, 2), [0, 1]);
}

/// 2 of 3 servers failing.
#[test]
fn two_failures() {
    let context = context();
    let mut config = create_dns_config(3);
    config.attempts = 1;
    let session = create_dns_session(&config);
    context.invalidate_caches_and_per_session_data(Some(&session));

    // Expect server preference to change after |config.attempts| failures.
    for _ in 0..config.attempts {
        assert_eq!(attempts(&context, &session, 3), [0, 1, 2]);
        context.record_server_failure(0, ERR_FAILED, &session);
        context.record_server_failure(1, ERR_FAILED, &session);
    }
    assert_eq!(attempts(&context, &session, 3), [2, 0, 1]);

    // Expect failures to be reset on successful request.
    context.record_server_success(0, &session);
    context.record_server_success(1, &session);
    assert_eq!(attempts(&context, &session, 3), [0, 1, 2]);
}

/// The context with a current session of `config`.
fn current(config: &DnsConfig) -> (Rc<ResolveContext>, Rc<DnsSession>) {
    let context = context();
    let session = create_dns_session(config);
    context.invalidate_caches_and_per_session_data(Some(&session));
    (context, session)
}

/// Expect default calculated fallback period to be within 10ms of |DnsConfig::fallback_period|.
#[test]
fn fallback_period_default() {
    let config = create_dns_config(2);
    let (context, session) = current(&config);
    let delta = context.next_classic_fallback_period(0, 0, &session) - config.fallback_period;
    assert!(delta <= MS_10, "{delta:?}");
}

/// Expect short calculated fallback period to be within 10ms of |DnsConfig::fallback_period|.
#[test]
fn fallback_period_short_configured() {
    let mut config = create_dns_config(2);
    config.fallback_period = TimeDelta::from_milliseconds(15);
    let (context, session) = current(&config);
    let delta = context.next_classic_fallback_period(0, 0, &session) - config.fallback_period;
    assert!(delta <= MS_10, "{delta:?}");
}

/// Expect a long fallback period, above the maximum, to be exactly |DnsConfig::fallback_period|.
#[test]
fn fallback_period_long_configured() {
    let mut config = create_dns_config(2);
    config.fallback_period = TimeDelta::from_seconds(15);
    let (context, session) = current(&config);
    assert_eq!(
        context.next_classic_fallback_period(0, 0, &session),
        config.fallback_period
    );
}

/// Expect fallback periods to increase on recording long round-trip times.
#[test]
fn fallback_period_long_rtt() {
    let config = create_dns_config(2);
    let (context, session) = current(&config);
    for _ in 0..50 {
        context.record_rtt(0, TimeDelta::from_minutes(10), &session);
    }
    let delta = context.next_classic_fallback_period(0, 0, &session) - config.fallback_period;
    assert!(delta > MS_10, "{delta:?}");
    // Servers without recorded RTT expected to remain the same (<=10ms).
    let delta = context.next_classic_fallback_period(1, 0, &session) - config.fallback_period;
    assert!(delta <= MS_10, "{delta:?}");
}

/// Expect recording round-trip times to have no affect on fallback period without a current session.
#[test]
fn fallback_period_no_session() {
    let context = context();
    let config = create_dns_config(2);
    let session = create_dns_session(&config);
    for _ in 0..50 {
        context.record_rtt(0, TimeDelta::from_minutes(10), &session);
    }
    let delta = context.next_classic_fallback_period(0, 0, &session) - config.fallback_period;
    assert!(delta <= MS_10, "{delta:?}");
}

#[test]
fn fallback_period_different_session() {
    let config1 = create_dns_config(1);
    let session1 = create_dns_session(&config1);
    let (context, session2) = current(&create_dns_config(2));

    // Record RTT's to increase fallback periods for current session.
    for _ in 0..50 {
        context.record_rtt(0, TimeDelta::from_minutes(10), &session2);
    }
    // Expect normal short fallback periods for other session.
    let delta = context.next_classic_fallback_period(0, 0, &session1) - config1.fallback_period;
    assert!(delta <= MS_10, "{delta:?}");

    // Recording RTT's for other session should have no effect on current session fallback periods.
    let fallback_period = context.next_classic_fallback_period(0, 0, &session2);
    for _ in 0..50 {
        context.record_rtt(0, TimeDelta::from_milliseconds(1), &session1);
    }
    assert_eq!(
        fallback_period,
        context.next_classic_fallback_period(0, 0, &session2)
    );
}

/// Expect minimum timeout will be used when fallback period is small.
#[test]
fn classic_transaction_timeout_small_fallback_period() {
    let mut config = create_dns_config(1);
    config.fallback_period = TimeDelta::default();
    let (context, session) = current(&config);
    assert_eq!(
        context.classic_transaction_timeout(&session),
        features::DNS_MIN_TRANSACTION_TIMEOUT
    );
}

/// Expect multiplier on fallback period to be used when larger than minimum timeout.
#[test]
fn classic_transaction_timeout_long_fallback_period() {
    let mut config = create_dns_config(1);
    config.fallback_period = TimeDelta::from_minutes(5);
    let (context, session) = current(&config);
    // 5 minutes times 7.5.
    let expected = TimeDelta::from_seconds(2250);
    assert!(expected > features::DNS_MIN_TRANSACTION_TIMEOUT);
    assert_eq!(context.classic_transaction_timeout(&session), expected);
}

#[test]
fn classic_transaction_timeout_long_rtt() {
    let mut config = create_dns_config(2);
    config.fallback_period = TimeDelta::default();
    let (context, session) = current(&config);

    // Record long RTTs for only 1 server.
    for _ in 0..50 {
        context.record_rtt(1, TimeDelta::from_minutes(10), &session);
    }
    // No expected change from recording RTT to single server because lowest fallback period is used.
    assert_eq!(
        context.classic_transaction_timeout(&session),
        features::DNS_MIN_TRANSACTION_TIMEOUT
    );

    // Record long RTTs for remaining server.
    for _ in 0..50 {
        context.record_rtt(0, TimeDelta::from_minutes(10), &session);
    }
    // Expect longer timeouts.
    assert!(context.classic_transaction_timeout(&session) > features::DNS_MIN_TRANSACTION_TIMEOUT);
}

#[test]
fn classic_transaction_timeout_different_session() {
    let mut config1 = create_dns_config(1);
    config1.fallback_period = TimeDelta::from_minutes(5);
    let (context, session1) = current(&config1);
    let session2 = create_dns_session(&create_dns_config(2));

    // Confirm that if session data were used, the timeout would be higher than the min.
    assert!(context.classic_transaction_timeout(&session1) > features::DNS_MIN_TRANSACTION_TIMEOUT);
    // Expect timeout always minimum with wrong session.
    assert_eq!(
        context.classic_transaction_timeout(&session2),
        features::DNS_MIN_TRANSACTION_TIMEOUT
    );
}

/// Reported negative RTT values don't cause a crash (https://crbug.com/753568).
#[test]
fn negative_rtt() {
    let (context, session) = current(&create_dns_config(2));
    context.record_rtt(0, TimeDelta::from_milliseconds(-1), &session);
}

/// The index stays valid when the rotating configuration changes (https://crbug.com/441324507).
#[test]
fn classic_dns_server_index_rotation() {
    let mut config1 = create_dns_config(4);
    config1.rotate = true;
    let (context, session1) = current(&config1);
    // When rotation is enabled, each new iterator starts at an incremented index.
    for expected in 0..3 {
        assert_eq!(attempts(&context, &session1, 1), [expected]);
    }

    let mut config2 = create_dns_config(2);
    config2.rotate = false;
    let session2 = create_dns_session(&config2);
    context.invalidate_caches_and_per_session_data(Some(&session2));
    assert!(attempts(&context, &session2, 1)[0] < 2);
}

/// Each round of the servers doubles the period, up to the maximum: with the default second, the periods a resolver
/// that never answers sees between queries. Not an upstream case; it holds the values the wire shows.
#[test]
fn fallback_period_backoff() {
    let mut config = create_dns_config(2);
    config.attempts = 5;
    let (context, session) = current(&config);
    let base = context
        .next_classic_fallback_period(0, 0, &session)
        .in_milliseconds();
    assert!((1000..=1010).contains(&base), "{base}");
    for (attempt, expected) in [
        (1, base),
        (2, 2 * base),
        (3, 2 * base),
        (4, 4 * base),
        (6, 5000),
    ] {
        assert_eq!(
            context
                .next_classic_fallback_period(0, attempt, &session)
                .in_milliseconds(),
            expected,
            "attempt {attempt}"
        );
    }
}
