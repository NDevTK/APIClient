//! net/dns/dns_udp_tracker_unittest.cc at 159.0.8154.112, case for case.

use std::rc::Rc;

use super::dns_udp_tracker::*;
use crate::base::net_errors::{ERR_FAILED, ERR_INSUFFICIENT_RESOURCES};
use crate::base::single_thread_task_runner::SingleThreadTaskRunner;
use crate::base::time::{Time, TimeDelta, TimeTicks};

/// DnsUdpTrackerTest: the tracker over a clock the case moves.
fn tracker() -> (DnsUdpTracker, Rc<SingleThreadTaskRunner>) {
    let clock = SingleThreadTaskRunner::new(Time::UNIX_EPOCH, TimeTicks::default());
    (DnsUdpTracker::new(clock.clone()), clock)
}

const OLD_ID: u16 = 786;

/// `threshold` queries each answered with OLD_ID: low entropy only once the last is recorded.
fn answer_with_old_id(tracker: &mut DnsUdpTracker, threshold: usize) {
    let (mut port, mut id) = (3889, 3456);
    for _ in 0..threshold {
        assert!(!tracker.low_entropy());
        port += 1;
        id += 1;
        tracker.record_query(port, id);
        tracker.record_response_id(id, OLD_ID);
    }
    assert!(tracker.low_entropy());
}

#[test]
fn matching_id() {
    let (mut tracker, _) = tracker();
    let (mut port, mut id) = (416, 56);
    for _ in 0..RECOGNIZED_ID_MISMATCH_THRESHOLD {
        port += 1;
        id += 1;
        tracker.record_query(port, id);
        tracker.record_response_id(id, id);
        assert!(!tracker.low_entropy());
    }
}

#[test]
fn reused_mismatches() {
    let (mut tracker, _) = tracker();
    tracker.record_query(123, OLD_ID);
    answer_with_old_id(&mut tracker, RECOGNIZED_ID_MISMATCH_THRESHOLD);
}

/// The query record has expired, so the ID is treated as unrecognized.
#[test]
fn reused_mismatches_expired() {
    let (mut tracker, clock) = tracker();
    tracker.record_query(123, OLD_ID);
    clock.advance_tick_clock(MAX_AGE + TimeDelta::from_milliseconds(1));
    answer_with_old_id(&mut tracker, UNRECOGNIZED_ID_MISMATCH_THRESHOLD);
}

/// The ID is still in the recorded queries, but not recent enough to be recognized.
#[test]
fn reused_mismatches_old() {
    let (mut tracker, clock) = tracker();
    tracker.record_query(123, OLD_ID);
    clock.advance_tick_clock(MAX_RECOGNIZED_ID_AGE + TimeDelta::from_milliseconds(1));
    answer_with_old_id(&mut tracker, UNRECOGNIZED_ID_MISMATCH_THRESHOLD);
}

#[test]
fn reused_mismatches_full() {
    let (mut tracker, _) = tracker();
    tracker.record_query(123, OLD_ID);
    let (mut port, mut id) = (124, 3457);
    for _ in 0..MAX_RECORDED_QUERIES {
        port += 1;
        id += 1;
        tracker.record_query(port, id);
    }
    // Expect the ID to be treated as unrecognized.
    for _ in 0..UNRECOGNIZED_ID_MISMATCH_THRESHOLD {
        assert!(!tracker.low_entropy());
        tracker.record_response_id(id, OLD_ID);
    }
    assert!(tracker.low_entropy());
}

#[test]
fn unknown_mismatches() {
    let (mut tracker, _) = tracker();
    let (mut port, mut id) = (10014, 4332);
    for _ in 0..UNRECOGNIZED_ID_MISMATCH_THRESHOLD {
        assert!(!tracker.low_entropy());
        port += 1;
        id += 1;
        tracker.record_query(port, id);
        tracker.record_response_id(id, 743);
    }
    assert!(tracker.low_entropy());
}

#[test]
fn reused_port() {
    let (mut tracker, _) = tracker();
    tracker.record_query(2135, 579);
    let mut id = 580;
    for _ in 0..PORT_REUSE_THRESHOLD {
        assert!(!tracker.low_entropy());
        id += 1;
        tracker.record_query(2135, id);
        tracker.record_response_id(id, id);
    }
    assert!(tracker.low_entropy());
}

#[test]
fn reused_port_expired() {
    let (mut tracker, clock) = tracker();
    tracker.record_query(2135, 579);
    clock.advance_tick_clock(MAX_AGE + TimeDelta::from_milliseconds(1));
    assert!(!tracker.low_entropy());
    let mut id = 580;
    for _ in 0..PORT_REUSE_THRESHOLD {
        id += 1;
        tracker.record_query(2135, id);
        tracker.record_response_id(id, id);
        assert!(!tracker.low_entropy());
    }
}

#[test]
fn reused_port_full() {
    let (mut tracker, _) = tracker();
    tracker.record_query(2135, 579);
    let (mut port, mut id) = (124, 3457);
    for _ in 0..MAX_RECORDED_QUERIES {
        port += 1;
        id += 1;
        tracker.record_query(port, id);
    }
    assert!(!tracker.low_entropy());
    for _ in 0..PORT_REUSE_THRESHOLD {
        id += 1;
        tracker.record_query(2135, id);
        tracker.record_response_id(id, id);
        assert!(!tracker.low_entropy());
    }
}

#[test]
fn connection_error() {
    let (mut tracker, _) = tracker();
    tracker.record_connection_error(ERR_FAILED);
    assert!(!tracker.low_entropy());
}

#[test]
fn connection_error_insufficient_resources() {
    let (mut tracker, _) = tracker();
    tracker.record_connection_error(ERR_INSUFFICIENT_RESOURCES);
    assert!(tracker.low_entropy());
}
