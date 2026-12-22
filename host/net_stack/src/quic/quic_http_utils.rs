//! Chromium net/quic/quic_http_utils.cc at 159.0.8154.112: a request's priority as an RFC 9218 urgency, which HTTP/3
//! and HTTP/2 requests send in their Priority field. The NetLog parameters are not ported.

use crate::base::request_priority::RequestPriority;
use crate::quiche::http2::core::spdy_protocol::SpdyPriority;

/// ConvertRequestPriorityToQuicPriority: HIGHEST is urgency 0, and each lower priority one more.
pub fn convert_request_priority_to_quic_priority(priority: RequestPriority) -> SpdyPriority {
    RequestPriority::Highest as SpdyPriority - priority as SpdyPriority
}

/// ConvertQuicPriorityToRequestPriority: the inverse, with an urgency past IDLE's read as IDLE.
pub fn convert_quic_priority_to_request_priority(priority: SpdyPriority) -> RequestPriority {
    if priority >= 5 {
        return RequestPriority::Idle;
    }
    RequestPriority::ALL[usize::from(RequestPriority::Highest as SpdyPriority - priority)]
}

#[cfg(test)]
mod tests {
    //! net/quic/quic_http_utils_test.cc at 159.0.8154.112, case for case.

    use super::*;
    use RequestPriority::*;

    #[test]
    fn convert_request_priority_to_quic_priority_test() {
        assert_eq!(0, convert_request_priority_to_quic_priority(Highest));
        assert_eq!(1, convert_request_priority_to_quic_priority(Medium));
        assert_eq!(2, convert_request_priority_to_quic_priority(Low));
        assert_eq!(3, convert_request_priority_to_quic_priority(Lowest));
        assert_eq!(4, convert_request_priority_to_quic_priority(Idle));
    }

    #[test]
    fn convert_quic_priority_to_request_priority_test() {
        assert_eq!(Highest, convert_quic_priority_to_request_priority(0));
        assert_eq!(Medium, convert_quic_priority_to_request_priority(1));
        assert_eq!(Low, convert_quic_priority_to_request_priority(2));
        assert_eq!(Lowest, convert_quic_priority_to_request_priority(3));
        assert_eq!(Idle, convert_quic_priority_to_request_priority(4));
        // Invalid values, which still map.
        for i in 5..u8::MAX {
            assert_eq!(Idle, convert_quic_priority_to_request_priority(i));
        }
    }

    /// The armed control: THROTTLED is not urgency 4.
    #[test]
    #[should_panic(expected = "assertion `left == right` failed")]
    fn negative_control_throttled() {
        assert_eq!(4, convert_request_priority_to_quic_priority(Throttled));
    }
}
