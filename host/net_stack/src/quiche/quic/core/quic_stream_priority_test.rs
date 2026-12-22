//! quiche/quic/core/quic_stream_priority_test.cc at ac027f30: the HttpStreamPriority and
//! SerializePriorityFieldValue cases, case for case. The WebTransportStreamPriority, QuicStreamPriority and
//! ParsePriorityFieldValue cases test what is not ported.

use super::quic_stream_priority::{HttpStreamPriority, serialize_priority_field_value};

fn p(urgency: i32, incremental: bool) -> HttpStreamPriority {
    HttpStreamPriority {
        urgency,
        incremental,
    }
}

#[test]
fn http_stream_priority_default_constructed() {
    let priority = HttpStreamPriority::default();

    assert_eq!(HttpStreamPriority::DEFAULT_URGENCY, priority.urgency);
    assert_eq!(
        HttpStreamPriority::DEFAULT_INCREMENTAL,
        priority.incremental
    );
}

#[test]
fn http_stream_priority_equals() {
    assert_eq!(
        HttpStreamPriority::default(),
        p(
            HttpStreamPriority::DEFAULT_URGENCY,
            HttpStreamPriority::DEFAULT_INCREMENTAL
        )
    );
    assert_eq!(p(5, true), p(5, true));
    assert_eq!(p(2, false), p(2, false));
    assert_eq!(p(11, true), p(11, true));

    assert_ne!(p(1, true), p(3, true));
    assert_ne!(p(4, false), p(4, true));
    assert_ne!(p(6, true), p(2, false));
    assert_ne!(p(12, true), p(9, true));
    assert_ne!(p(2, false), p(8, false));
}

#[test]
fn serialize_priority_field_value_test() {
    // The default value is left out.
    assert_eq!("", serialize_priority_field_value(p(3, false)));
    assert_eq!("u=5", serialize_priority_field_value(p(5, false)));
    assert_eq!("i", serialize_priority_field_value(p(3, true)));
    assert_eq!("u=0, i", serialize_priority_field_value(p(0, true)));
    // An urgency out of range is left out.
    assert_eq!("i", serialize_priority_field_value(p(9, true)));
}

/// The armed control: incremental is a bare key, so "i=?1" fails the comparison.
#[test]
#[should_panic(expected = "assertion `left == right` failed")]
fn negative_control_incremental_value() {
    assert_eq!("u=0, i=?1", serialize_priority_field_value(p(0, true)));
}
