//! net/dns/dns_udp_tracker.{h,cc} at 159.0.8154.112: a DnsSession's recent UDP queries and the reply IDs that did not
//! match them. Once they show that ports or IDs are guessable (`low_entropy`), the session's queries go over TCP.
//! The histograms are not ported.

use std::collections::VecDeque;
use std::rc::Rc;

use crate::base::net_errors::{ERR_INSUFFICIENT_RESOURCES, NetError};
use crate::base::time::{TickClock, TimeDelta, TimeTicks};

/// kMaxAge.
pub const MAX_AGE: TimeDelta = TimeDelta::from_minutes(10);
/// kMaxRecordedQueries.
pub const MAX_RECORDED_QUERIES: usize = 256;
/// kMaxRecognizedIdAge: how recently a query must have used an ID for a mismatched reply's ID to be recognized.
pub const MAX_RECOGNIZED_ID_AGE: TimeDelta = TimeDelta::from_seconds(15);
/// kUnrecognizedIdMismatchThreshold: the mismatches that set `low_entropy`, and the most that are recorded.
pub const UNRECOGNIZED_ID_MISMATCH_THRESHOLD: usize = 8;
/// kRecognizedIdMismatchThreshold.
pub const RECOGNIZED_ID_MISMATCH_THRESHOLD: usize = 128;
/// kPortReuseThreshold: the reuses of one port that set `low_entropy`.
pub const PORT_REUSE_THRESHOLD: usize = 3;

struct QueryData {
    port: u16,
    query_id: u16,
    time: TimeTicks,
}

/// DnsUdpTracker.
pub struct DnsUdpTracker {
    tick_clock: Rc<dyn TickClock>,
    low_entropy: bool,
    recent_queries: VecDeque<QueryData>,
    /// The times of recent mismatches, by whether a recent query used the reply's ID.
    recent_unrecognized_id_hits: VecDeque<TimeTicks>,
    recent_recognized_id_hits: VecDeque<TimeTicks>,
}

impl DnsUdpTracker {
    pub fn new(tick_clock: Rc<dyn TickClock>) -> Self {
        Self {
            tick_clock,
            low_entropy: false,
            recent_queries: VecDeque::new(),
            recent_unrecognized_id_hits: VecDeque::new(),
            recent_recognized_id_hits: VecDeque::new(),
        }
    }

    /// low_entropy: the randomness of UDP ports and DNS IDs looks low.
    pub fn low_entropy(&self) -> bool {
        self.low_entropy
    }

    pub fn record_query(&mut self, port: u16, query_id: u16) {
        self.purge_old_records();
        let reused_port_count = self
            .recent_queries
            .iter()
            .filter(|query| query.port == port)
            .count();
        if reused_port_count >= PORT_REUSE_THRESHOLD {
            self.low_entropy = true;
        }
        self.save_query(QueryData {
            port,
            query_id,
            time: self.tick_clock.now_ticks(),
        });
    }

    pub fn record_response_id(&mut self, query_id: u16, response_id: u16) {
        self.purge_old_records();
        if query_id != response_id {
            self.save_id_mismatch(response_id);
        }
    }

    /// RecordConnectionError: ERR_INSUFFICIENT_RESOURCES is this process at its UDP socket limit, which may be an
    /// attack on port entropy.
    pub fn record_connection_error(&mut self, connection_error: NetError) {
        if connection_error == ERR_INSUFFICIENT_RESOURCES {
            self.low_entropy = true;
        }
    }

    fn purge_old_records(&mut self) {
        let now = self.tick_clock.now_ticks();
        while self
            .recent_queries
            .front()
            .is_some_and(|query| now - query.time > MAX_AGE)
        {
            self.recent_queries.pop_front();
        }
        for hits in [
            &mut self.recent_unrecognized_id_hits,
            &mut self.recent_recognized_id_hits,
        ] {
            while hits.front().is_some_and(|&hit| now - hit > MAX_AGE) {
                hits.pop_front();
            }
        }
    }

    fn save_query(&mut self, query: QueryData) {
        if self.recent_queries.len() == MAX_RECORDED_QUERIES {
            self.recent_queries.pop_front();
        }
        debug_assert!(self.recent_queries.len() < MAX_RECORDED_QUERIES);
        debug_assert!(
            self.recent_queries
                .back()
                .is_none_or(|last| query.time >= last.time),
            "a query is recorded before the one recorded last"
        );
        self.recent_queries.push_back(query);
    }

    fn save_id_mismatch(&mut self, id: u16) {
        // No need to track mismatches if already flagged for low entropy.
        if self.low_entropy {
            return;
        }
        let now = self.tick_clock.now_ticks();
        let is_recognized = self
            .recent_queries
            .iter()
            .any(|query| query.query_id == id && now - query.time <= MAX_RECOGNIZED_ID_AGE);
        let (hits, threshold) = if is_recognized {
            (
                &mut self.recent_recognized_id_hits,
                RECOGNIZED_ID_MISMATCH_THRESHOLD,
            )
        } else {
            (
                &mut self.recent_unrecognized_id_hits,
                UNRECOGNIZED_ID_MISMATCH_THRESHOLD,
            )
        };
        debug_assert!(hits.len() < threshold);
        if hits.len() == threshold - 1 {
            self.low_entropy = true;
            return;
        }
        debug_assert!(hits.back().is_none_or(|&last| now >= last));
        hits.push_back(now);
    }
}
