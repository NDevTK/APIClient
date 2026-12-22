//! Chromium net/spdy/http2_priority_dependencies_unittest.cc at 159.0.8154.112, case for case.

use super::http2_priority_dependencies::{DependencyUpdate, Http2PriorityDependencies};
use crate::quiche::http2::core::spdy_protocol::{
    SpdyPriority, SpdyStreamId, V3_HIGHEST_PRIORITY, V3_LOWEST_PRIORITY,
    spdy3_priority_to_http2_weight,
};

const HIGHEST: SpdyPriority = V3_HIGHEST_PRIORITY;
const MEDIUM: SpdyPriority = HIGHEST + 1;
const LOW: SpdyPriority = MEDIUM + 1;
const LOWEST: SpdyPriority = V3_LOWEST_PRIORITY;

/// HttpPriorityDependencyTest's fixture.
#[derive(Default)]
struct Fixture {
    next_id: SpdyStreamId,
    dependency_state: Http2PriorityDependencies,
}

impl Fixture {
    fn get_id(&mut self) -> SpdyStreamId {
        self.next_id += 1;
        self.next_id
    }

    fn test_stream_creation(
        &mut self,
        new_id: SpdyStreamId,
        priority: SpdyPriority,
        expected_parent_id: SpdyStreamId,
    ) {
        let expected_weight = spdy3_priority_to_http2_weight(priority);
        assert_eq!(
            Some((expected_parent_id, expected_weight, true)),
            self.dependency_state.on_stream_creation(new_id, priority),
            "OnStreamCreation({new_id}, {priority})"
        );
    }

    /// `expected` holds (id, parent_id, weight) for each update, all exclusive.
    fn test_stream_update(
        &mut self,
        id: SpdyStreamId,
        new_priority: SpdyPriority,
        expected: &[(SpdyStreamId, SpdyStreamId, i32)],
    ) {
        let value = self.dependency_state.on_stream_update(id, new_priority);
        let expected_value: Vec<DependencyUpdate> = expected
            .iter()
            .map(|&(id, parent_stream_id, weight)| DependencyUpdate {
                id,
                parent_stream_id,
                weight,
                exclusive: true,
            })
            .collect();
        assert_eq!(
            expected_value, value,
            "OnStreamUpdate({id}, {new_priority})"
        );
    }

    fn on_stream_destruction(&mut self, id: SpdyStreamId) {
        self.dependency_state.on_stream_destruction(id);
    }
}

/// Dependencies are right for entries at the same priority.
#[test]
fn same_priority() {
    let mut t = Fixture::default();
    let first_id = t.get_id();
    let second_id = t.get_id();
    let third_id = t.get_id();

    t.test_stream_creation(first_id, MEDIUM, 0);
    t.test_stream_creation(second_id, MEDIUM, first_id);
    t.test_stream_creation(third_id, MEDIUM, second_id);
}

/// Dependencies are right for entries at different priorities, increasing.
#[test]
fn different_priority_increasing() {
    let mut t = Fixture::default();
    let first_id = t.get_id();
    let second_id = t.get_id();
    let third_id = t.get_id();

    t.test_stream_creation(first_id, LOWEST, 0);
    t.test_stream_creation(second_id, MEDIUM, 0);
    t.test_stream_creation(third_id, HIGHEST, 0);
}

/// Dependencies are right for entries at different priorities, decreasing.
#[test]
fn different_priority_decreasing() {
    let mut t = Fixture::default();
    let first_id = t.get_id();
    let second_id = t.get_id();
    let third_id = t.get_id();

    t.test_stream_creation(first_id, HIGHEST, 0);
    t.test_stream_creation(second_id, MEDIUM, first_id);
    t.test_stream_creation(third_id, LOWEST, second_id);
}

/// Dependencies are right when each request completes before the next is issued.
#[test]
fn completion_before_issue() {
    let mut t = Fixture::default();
    let first_id = t.get_id();
    let second_id = t.get_id();
    let third_id = t.get_id();

    t.test_stream_creation(first_id, HIGHEST, 0);
    t.on_stream_destruction(first_id);
    t.test_stream_creation(second_id, MEDIUM, 0);
    t.on_stream_destruction(second_id);
    t.test_stream_creation(third_id, LOWEST, 0);
}

/// Dependencies are right when some requests complete before the next is issued.
#[test]
fn some_completions() {
    let mut t = Fixture::default();
    let first_id = t.get_id();
    let second_id = t.get_id();
    let third_id = t.get_id();

    t.test_stream_creation(first_id, HIGHEST, 0);
    t.test_stream_creation(second_id, MEDIUM, first_id);
    t.on_stream_destruction(second_id);
    t.test_stream_creation(third_id, LOWEST, first_id);
}

/// A more complex example parallel to a simple web page.
#[test]
fn complex() {
    let mut t = Fixture::default();
    let first_id = t.get_id();
    let second_id = t.get_id();
    let third_id = t.get_id();
    let fourth_id = t.get_id();
    let fifth_id = t.get_id();
    let sixth_id = t.get_id();
    let seventh_id = t.get_id();
    let eighth_id = t.get_id();
    let nineth_id = t.get_id();
    let tenth_id = t.get_id();

    t.test_stream_creation(first_id, HIGHEST, 0);
    t.test_stream_creation(second_id, MEDIUM, first_id);
    t.test_stream_creation(third_id, MEDIUM, second_id);
    t.on_stream_destruction(first_id);
    t.test_stream_creation(fourth_id, MEDIUM, third_id);
    t.test_stream_creation(fifth_id, LOWEST, fourth_id);
    t.test_stream_creation(sixth_id, MEDIUM, fourth_id);
    t.on_stream_destruction(third_id);
    t.test_stream_creation(seventh_id, MEDIUM, sixth_id);
    t.test_stream_creation(eighth_id, LOW, seventh_id);
    t.on_stream_destruction(second_id);
    t.on_stream_destruction(fourth_id);
    t.on_stream_destruction(fifth_id);
    t.on_stream_destruction(sixth_id);
    t.on_stream_destruction(seventh_id);
    t.test_stream_creation(nineth_id, MEDIUM, 0);
    t.test_stream_creation(tenth_id, HIGHEST, 0);
}

/// Updates with just one stream are all no-ops.
#[test]
fn update_single_stream() {
    let mut t = Fixture::default();
    let id = t.get_id();

    t.test_stream_creation(id, HIGHEST, 0);

    t.test_stream_update(id, HIGHEST, &[]);
    t.test_stream_update(id, MEDIUM, &[]);
    t.test_stream_update(id, LOWEST, &[]);
    t.test_stream_update(id, HIGHEST, &[]);
}

/// Dependencies are right after updates with three streams.
#[test]
fn update_three_streams() {
    let mut t = Fixture::default();
    let first_id = t.get_id();
    let second_id = t.get_id();
    let third_id = t.get_id();

    t.test_stream_creation(first_id, HIGHEST, 0);
    t.test_stream_creation(second_id, MEDIUM, first_id);
    t.test_stream_creation(third_id, LOWEST, second_id);

    let highest_weight = spdy3_priority_to_http2_weight(HIGHEST);
    let medium_weight = spdy3_priority_to_http2_weight(MEDIUM);
    let lowest_weight = spdy3_priority_to_http2_weight(LOWEST);

    // no-op: still at top.
    t.test_stream_update(first_id, HIGHEST, &[]);

    // no-op: still below first.
    t.test_stream_update(second_id, MEDIUM, &[]);

    // no-op: still below second.
    t.test_stream_update(third_id, LOWEST, &[]);

    // second moves to top, first moves below second.
    t.test_stream_update(
        first_id,
        MEDIUM,
        &[
            (second_id, 0, medium_weight),
            (first_id, second_id, medium_weight),
        ],
    );

    // third moves to top.
    t.test_stream_update(third_id, HIGHEST, &[(third_id, 0, highest_weight)]);

    // third moves to bottom.
    t.test_stream_update(
        third_id,
        LOWEST,
        &[
            (second_id, 0, medium_weight),
            (third_id, first_id, lowest_weight),
        ],
    );

    // first moves to top.
    t.test_stream_update(
        first_id,
        HIGHEST,
        &[
            (third_id, second_id, lowest_weight),
            (first_id, 0, highest_weight),
        ],
    );
}

/// A more complex example parallel to a simple web page with pushed responses.
#[test]
fn update_complex() {
    let mut t = Fixture::default();
    let first_id = t.get_id();
    let second_id = t.get_id(); // pushed
    let third_id = t.get_id(); // pushed
    let fourth_id = t.get_id();
    let fifth_id = t.get_id();
    let sixth_id = t.get_id();
    let seventh_id = t.get_id();

    t.test_stream_creation(first_id, HIGHEST, 0);
    t.test_stream_creation(second_id, LOWEST, first_id);
    t.test_stream_creation(third_id, LOWEST, second_id);
    t.test_stream_creation(fourth_id, HIGHEST, first_id);
    t.test_stream_creation(fifth_id, MEDIUM, fourth_id);
    t.test_stream_creation(sixth_id, MEDIUM, fifth_id);
    t.test_stream_creation(seventh_id, LOW, sixth_id);

    let highest_weight = spdy3_priority_to_http2_weight(HIGHEST);
    let medium_weight = spdy3_priority_to_http2_weight(MEDIUM);
    let lowest_weight = spdy3_priority_to_http2_weight(LOWEST);

    // second matches a HIGHEST priority response: 3 moves under 7, 2 moves under 4.
    t.test_stream_update(
        second_id,
        HIGHEST,
        &[
            (third_id, seventh_id, lowest_weight),
            (second_id, fourth_id, highest_weight),
        ],
    );

    // third matches a MEDIUM priority response: 3 moves under 6.
    t.test_stream_update(third_id, MEDIUM, &[(third_id, sixth_id, medium_weight)]);
}

/// The armed control: a parent the chain does not give fails the creation check.
#[test]
#[should_panic(expected = "OnStreamCreation(2, 1)")]
fn negative_control_wrong_parent() {
    let mut t = Fixture::default();
    let first_id = t.get_id();
    let second_id = t.get_id();
    t.test_stream_creation(first_id, HIGHEST, 0);
    t.test_stream_creation(second_id, MEDIUM, 0);
}
