//! quiche/quic/core/quic_stream_priority.cc at 0b2bc13f: HttpStreamPriority, an HTTP request's RFC 9218 priority,
//! and SerializePriorityFieldValue, which writes it as a Priority field value (RFC 9218 §5 The Priority HTTP
//! Header Field). HTTP/2 requests carry it too. The WebTransport priority and the field's parse are QUIC's and
//! are not ported here.

use crate::quiche::common::structured_headers::{
    Dictionary, Item, ParameterizedMember, serialize_dictionary,
};

/// HttpStreamPriority: an urgency of 0 (most urgent) to 7, and whether the response may be processed
/// incrementally (RFC 9218 §4 Priority Parameters).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct HttpStreamPriority {
    pub urgency: i32,
    pub incremental: bool,
}

impl HttpStreamPriority {
    pub const MINIMUM_URGENCY: i32 = 0;
    pub const MAXIMUM_URGENCY: i32 = 7;
    pub const DEFAULT_URGENCY: i32 = 3;
    pub const DEFAULT_INCREMENTAL: bool = false;
    pub const URGENCY_KEY: &'static [u8] = b"u";
    pub const INCREMENTAL_KEY: &'static [u8] = b"i";
}

impl Default for HttpStreamPriority {
    fn default() -> Self {
        Self {
            urgency: Self::DEFAULT_URGENCY,
            incremental: Self::DEFAULT_INCREMENTAL,
        }
    }
}

/// SerializePriorityFieldValue: the Priority field value of `priority`, each parameter written only when it is
/// not the default; an urgency out of range is left out.
pub fn serialize_priority_field_value(priority: HttpStreamPriority) -> String {
    let mut dictionary = Dictionary::default();

    if priority.urgency != HttpStreamPriority::DEFAULT_URGENCY
        && (HttpStreamPriority::MINIMUM_URGENCY..=HttpStreamPriority::MAXIMUM_URGENCY)
            .contains(&priority.urgency)
    {
        *dictionary.get_or_insert(HttpStreamPriority::URGENCY_KEY) =
            ParameterizedMember::item(Item::Integer(i64::from(priority.urgency)), Vec::new());
    }

    if priority.incremental != HttpStreamPriority::DEFAULT_INCREMENTAL {
        *dictionary.get_or_insert(HttpStreamPriority::INCREMENTAL_KEY) =
            ParameterizedMember::item(Item::Boolean(priority.incremental), Vec::new());
    }

    let priority_field_value = serialize_dictionary(&dictionary);
    debug_assert!(
        priority_field_value.is_some(),
        "a priority's dictionary serializes"
    );
    priority_field_value.unwrap_or_default()
}
