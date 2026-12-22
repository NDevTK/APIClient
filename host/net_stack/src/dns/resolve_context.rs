//! net/dns/resolve_context.{h,cc} at 159.0.8154.112: what a profile's resolver keeps across DnsSessions, and each
//! nameserver's failures and round-trip times in the current one, which set the period before a transaction falls
//! back to its next attempt. The field trials GetDefaultFallbackPeriod and GetMaxFallbackPeriod read by connection
//! type have no group, so both are their defaults. The histograms are not ported.
//!
//! Named residual. Not covered: DoH servers' stats, availability, observers and iterator, and the host caches
//! (HostCache, HostResolverCache). Next diff: HostCache with HostResolverManager; the DoH half with
//! DnsOverHttpsConfig. Absence shows as every lookup of a name sending its queries again, and none going to a DoH
//! server.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use super::dns_config::DnsConfig;
use super::dns_server_iterator::ClassicDnsServerIterator;
use super::dns_session::DnsSession;
use crate::base::features;
use crate::base::metrics::bucket_ranges::{BucketRanges, Sample32};
use crate::base::metrics::sample_vector::SampleVector;
use crate::base::net_errors::{ERR_IO_PENDING, ERR_NAME_NOT_RESOLVED, NetError, OK};
use crate::base::time::{TickClock, TimeDelta, TimeTicks};
use crate::socket::client_socket_factory::ClientSocketFactory;

/// kMinFallbackPeriod, in case the server is a local DNS proxy.
const MIN_FALLBACK_PERIOD: TimeDelta = TimeDelta::from_milliseconds(10);
/// kDefaultMaxFallbackPeriod: the longest period backoff reaches.
const DEFAULT_MAX_FALLBACK_PERIOD: TimeDelta = TimeDelta::from_seconds(5);
/// kRttMax: the round trip the last bucket of an RTT histogram starts at.
const RTT_MAX: TimeDelta = TimeDelta::from_seconds(30);
/// kRttBucketCount.
const RTT_BUCKET_COUNT: usize = 350;
/// kRttPercentile: the percentile of observed round trips that is the fallback period.
const RTT_PERCENTILE: i32 = 99;
/// kNumSeeds: the samples of the initial period a histogram starts with.
const NUM_SEEDS: i32 = 2;

/// ServerStats: one nameserver in the current session.
struct ServerStats {
    /// The consecutive failures since the last success.
    last_failure_count: i32,
    /// When the last of them was; null after a success.
    last_failure: TimeTicks,
    rtt_histogram: SampleVector,
}

/// The current session, and its nameservers' stats, one each.
struct SessionData {
    session: Weak<DnsSession>,
    initial_fallback_period: TimeDelta,
    classic_server_stats: Vec<ServerStats>,
}

/// ResolveContext.
pub struct ResolveContext {
    this: Weak<ResolveContext>,
    client_socket_factory: Rc<dyn ClientSocketFactory>,
    tick_clock: Rc<dyn TickClock>,
    rtt_buckets: Rc<BucketRanges>,
    current: RefCell<Option<SessionData>>,
    /// The nameserver resolution begins with, which a rotating configuration moves each query.
    classic_server_index: Cell<usize>,
}

impl ResolveContext {
    /// The context whose transactions take their sockets from `client_socket_factory`.
    pub fn new(
        client_socket_factory: Rc<dyn ClientSocketFactory>,
        tick_clock: Rc<dyn TickClock>,
    ) -> Rc<Self> {
        let rtt_max = Sample32::try_from(RTT_MAX.in_milliseconds()).expect("kRttMax fits");
        Rc::new_cyclic(|this| Self {
            this: this.clone(),
            client_socket_factory,
            tick_clock,
            rtt_buckets: Rc::new(BucketRanges::exponential(1, rtt_max, RTT_BUCKET_COUNT)),
            current: RefCell::new(None),
            classic_server_index: Cell::new(0),
        })
    }

    /// Its URLRequestContext's client socket factory.
    pub fn client_socket_factory(&self) -> &Rc<dyn ClientSocketFactory> {
        &self.client_socket_factory
    }

    /// GetClassicDnsIterator: the servers of one query. One made for a session that is not current has no attempt
    /// available.
    pub fn get_classic_dns_iterator(
        &self,
        config: &DnsConfig,
        session: &Rc<DnsSession>,
    ) -> ClassicDnsServerIterator {
        ClassicDnsServerIterator::new(
            config.nameservers.len(),
            self.first_server_index(session),
            config.attempts,
            config.attempts,
            self.this.clone(),
            session,
        )
    }

    /// RecordServerFailure: the server failed with `rv`, or did not answer within the fallback period. Nothing where
    /// `session` is not current.
    pub fn record_server_failure(
        &self,
        server_index: usize,
        rv: NetError,
        session: &Rc<DnsSession>,
    ) {
        debug_assert!(
            rv != OK && rv != ERR_NAME_NOT_RESOLVED && rv != ERR_IO_PENDING,
            "{rv} is no server failure"
        );
        let now = self.tick_clock.now_ticks();
        self.with_server_stats(server_index, session, |stats| {
            stats.last_failure_count += 1;
            stats.last_failure = now;
        });
    }

    /// RecordServerSuccess: the server answered. Nothing where `session` is not current.
    pub fn record_server_success(&self, server_index: usize, session: &Rc<DnsSession>) {
        self.with_server_stats(server_index, session, |stats| {
            stats.last_failure_count = 0;
            stats.last_failure = TimeTicks::default();
        });
    }

    /// RecordRtt: the server took `rtt` to answer. Nothing where `session` is not current.
    pub fn record_rtt(&self, server_index: usize, rtt: TimeDelta, session: &Rc<DnsSession>) {
        // A negative RTT is clipped to 0, and a long one saturates below the last boundary.
        let sample = rtt.in_milliseconds().clamp(0, i64::from(Sample32::MAX) - 1);
        let sample = Sample32::try_from(sample).expect("clamped");
        self.with_server_stats(server_index, session, |stats| {
            stats.rtt_histogram.accumulate(sample, 1);
        });
    }

    /// NextClassicFallbackPeriod: how long attempt number `attempt` (from 0) to the server runs before the next one
    /// starts beside it; each round of the servers doubles it.
    pub fn next_classic_fallback_period(
        &self,
        classic_server_index: usize,
        attempt: usize,
        session: &Rc<DnsSession>,
    ) -> TimeDelta {
        if !self.is_current_session(session) {
            return session
                .config()
                .fallback_period
                .min(DEFAULT_MAX_FALLBACK_PERIOD);
        }
        let current = self.current.borrow();
        let current = current.as_ref().expect("a current session has its data");
        self.next_fallback_period_helper(
            current,
            &current.classic_server_stats[classic_server_index],
            attempt / session.config().nameservers.len(),
        )
    }

    /// ClassicTransactionTimeout: how long after its Start a transaction with no attempt left waits for the ones
    /// pending.
    pub fn classic_transaction_timeout(&self, session: &Rc<DnsSession>) -> TimeDelta {
        if !self.is_current_session(session) {
            return features::DNS_MIN_TRANSACTION_TIMEOUT;
        }
        let current = self.current.borrow();
        let current = current.as_ref().expect("a current session has its data");
        // TransactionTimeoutHelper.
        let shortest_fallback_period = current
            .classic_server_stats
            .iter()
            .map(|stats| self.next_fallback_period_helper(current, stats, 0))
            .min()
            .expect("a transaction over classic DNS has a nameserver");
        let ratio_based_timeout = shortest_fallback_period.in_microseconds() as f64
            * features::DNS_TRANSACTION_TIMEOUT_MULTIPLIER;
        features::DNS_MIN_TRANSACTION_TIMEOUT
            .max(TimeDelta::from_microseconds(ratio_based_timeout as i64))
    }

    /// InvalidateCachesAndPerSessionData: `new_session` is current from here, its servers' stats new; the stats of
    /// a session that stays current are kept, since its configuration is the same.
    pub fn invalidate_caches_and_per_session_data(&self, new_session: Option<&Rc<DnsSession>>) {
        if new_session.is_some_and(|session| self.is_current_session(session)) {
            return;
        }
        self.current.replace(new_session.map(|session| {
            let initial_fallback_period = session.config().fallback_period;
            SessionData {
                session: Rc::downgrade(session),
                initial_fallback_period,
                classic_server_stats: session
                    .config()
                    .nameservers
                    .iter()
                    .map(|_| ServerStats {
                        last_failure_count: 0,
                        last_failure: TimeTicks::default(),
                        rtt_histogram: self.get_rtt_histogram(initial_fallback_period),
                    })
                    .collect(),
            }
        }));
    }

    /// IsCurrentSession.
    pub(super) fn is_current_session(&self, session: &Rc<DnsSession>) -> bool {
        let current = self.current.borrow();
        let Some(current) = current.as_ref() else {
            return false;
        };
        if !Weak::ptr_eq(&current.session, &Rc::downgrade(session)) {
            return false;
        }
        assert_eq!(
            session.config().nameservers.len(),
            current.classic_server_stats.len(),
            "the current session's nameservers and their stats"
        );
        true
    }

    /// The failures of server `index` of the current session: how many in a row, and when the last was.
    pub(super) fn classic_server_failures(&self, index: usize) -> (i32, TimeTicks) {
        let current = self.current.borrow();
        let current = current.as_ref().expect("a current session has its data");
        let stats = &current.classic_server_stats[index];
        (stats.last_failure_count, stats.last_failure)
    }

    /// GetServerStats, where `session` is current.
    fn with_server_stats(
        &self,
        server_index: usize,
        session: &Rc<DnsSession>,
        update: impl FnOnce(&mut ServerStats),
    ) {
        if !self.is_current_session(session) {
            return;
        }
        let mut current = self.current.borrow_mut();
        let current = current.as_mut().expect("a current session has its data");
        update(&mut current.classic_server_stats[server_index]);
    }

    /// FirstServerIndex: the server a query of `session` begins with, 0 where it is not current.
    fn first_server_index(&self, session: &Rc<DnsSession>) -> usize {
        if !self.is_current_session(session) {
            return 0;
        }
        let config = session.config();
        let index = self.classic_server_index.get() % config.nameservers.len();
        if config.rotate {
            self.classic_server_index
                .set((self.classic_server_index.get() + 1) % config.nameservers.len());
        }
        index
    }

    /// GetRttHistogram: a server's histogram, seeded with the estimate.
    fn get_rtt_histogram(&self, rtt_estimate: TimeDelta) -> SampleVector {
        let mut histogram = SampleVector::new(self.rtt_buckets.clone());
        let estimate = Sample32::try_from(rtt_estimate.in_milliseconds())
            .expect("a configured fallback period fits a sample");
        histogram.accumulate(estimate, NUM_SEEDS);
        histogram
    }

    /// NextFallbackPeriodHelper: the server's RTT percentile, doubled `num_backoffs` times within the maximum.
    fn next_fallback_period_helper(
        &self,
        current: &SessionData,
        server_stats: &ServerStats,
        num_backoffs: usize,
    ) -> TimeDelta {
        // An initial period above the maximum is the configuration's own.
        if current.initial_fallback_period > DEFAULT_MAX_FALLBACK_PERIOD {
            return current.initial_fallback_period;
        }
        let samples = &server_stats.rtt_histogram;
        let mut remaining_count = RTT_PERCENTILE * samples.total_count() / 100;
        let mut index = 0;
        while remaining_count > 0 && index < self.rtt_buckets.size() {
            remaining_count -= samples.get_count_at_index(index);
            index += 1;
        }
        let fallback_period =
            TimeDelta::from_milliseconds(i64::from(self.rtt_buckets.range(index)))
                .max(MIN_FALLBACK_PERIOD);
        (fallback_period * (1i64 << num_backoffs)).min(DEFAULT_MAX_FALLBACK_PERIOD)
    }
}
