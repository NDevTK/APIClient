//! Chromium net/base/request_priority.cc at 159.0.8154.112: the priority a request carries through the stack, which
//! orders HTTP/2 writes (SpdyWriteQueue) and becomes the stream's HTTP/2 weight and RFC 9218 urgency.

/// RequestPriority, lowest first, so a priority indexes an array of NUM_PRIORITIES entries.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
#[repr(u8)]
pub enum RequestPriority {
    /// Signals that resources should be reserved for requests of higher priority expected to follow.
    Throttled = 0,
    /// "As resources available".
    Idle = 1,
    Lowest = 2,
    Low = 3,
    Medium = 4,
    Highest = 5,
}

pub const MINIMUM_PRIORITY: RequestPriority = RequestPriority::Throttled;
pub const DEFAULT_PRIORITY: RequestPriority = RequestPriority::Lowest;
pub const MAXIMUM_PRIORITY: RequestPriority = RequestPriority::Highest;
pub const NUM_PRIORITIES: usize = MAXIMUM_PRIORITY as usize + 1;

/// kDefaultPriorityIncremental: the incremental flag of an RFC 9218 priority the stack sends when the request
/// sets none. RFC 9218's own default is false; Chrome's is true.
pub const DEFAULT_PRIORITY_INCREMENTAL: bool = true;

impl RequestPriority {
    /// Every priority, indexed by its value.
    pub const ALL: [RequestPriority; NUM_PRIORITIES] = [
        RequestPriority::Throttled,
        RequestPriority::Idle,
        RequestPriority::Lowest,
        RequestPriority::Low,
        RequestPriority::Medium,
        RequestPriority::Highest,
    ];
}

/// RequestPriorityToString.
pub fn request_priority_to_string(priority: RequestPriority) -> &'static str {
    match priority {
        RequestPriority::Throttled => "THROTTLED",
        RequestPriority::Idle => "IDLE",
        RequestPriority::Lowest => "LOWEST",
        RequestPriority::Low => "LOW",
        RequestPriority::Medium => "MEDIUM",
        RequestPriority::Highest => "HIGHEST",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// request_priority.h's values: logs persist them, and arrays of NUM_PRIORITIES are indexed by them.
    #[test]
    fn values() {
        let values: Vec<u8> = RequestPriority::ALL.iter().map(|&p| p as u8).collect();
        assert_eq!(vec![0, 1, 2, 3, 4, 5], values);
        assert_eq!(0, MINIMUM_PRIORITY as usize);
        assert_eq!(RequestPriority::Lowest, DEFAULT_PRIORITY);
        assert_eq!(6, NUM_PRIORITIES);
    }

    #[test]
    fn to_string() {
        let names: Vec<&str> = RequestPriority::ALL
            .iter()
            .map(|&p| request_priority_to_string(p))
            .collect();
        assert_eq!(
            vec!["THROTTLED", "IDLE", "LOWEST", "LOW", "MEDIUM", "HIGHEST"],
            names
        );
    }

    #[test]
    #[should_panic(expected = "assertion `left == right` failed")]
    fn negative_control_wrong_default() {
        assert_eq!(RequestPriority::Idle, DEFAULT_PRIORITY);
    }
}
