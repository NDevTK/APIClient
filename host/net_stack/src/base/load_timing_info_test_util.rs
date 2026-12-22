//! Chromium net/base/load_timing_info_test_util.cc at 159.0.8154.112: checks of a LoadTimingInfo's null and
//! ordered times, over the fields LoadTimingInfo holds; the request, proxy and send times are its named residual,
//! and push_start and push_end are not ported.

use super::load_timing_info::{ConnectTiming, LoadTimingInfo};

/// ConnectTimeFlags: which of a ConnectTiming's times are set.
pub const CONNECT_TIMING_HAS_DNS_TIMES: u32 = 1 << 0;
pub const CONNECT_TIMING_HAS_SSL_TIMES: u32 = 1 << 1;

/// ExpectConnectTimingHasNoTimes.
pub fn expect_connect_timing_has_no_times(connect_timing: &ConnectTiming) {
    assert_eq!(*connect_timing, ConnectTiming::default());
}

/// ExpectConnectTimingHasTimes: the connect times are set and ordered, and the DNS and SSL times are set and
/// ordered within them as `connect_timing_flags` says, else null.
pub fn expect_connect_timing_has_times(connect_timing: &ConnectTiming, connect_timing_flags: u32) {
    assert!(!connect_timing.connect_start.is_null());
    assert!(connect_timing.connect_start <= connect_timing.connect_end);

    if connect_timing_flags & CONNECT_TIMING_HAS_DNS_TIMES == 0 {
        assert!(connect_timing.domain_lookup_start.is_null());
        assert!(connect_timing.domain_lookup_end.is_null());
    } else {
        assert!(!connect_timing.domain_lookup_start.is_null());
        assert!(connect_timing.domain_lookup_start <= connect_timing.domain_lookup_end);
        assert!(connect_timing.domain_lookup_end <= connect_timing.connect_start);
    }

    if connect_timing_flags & CONNECT_TIMING_HAS_SSL_TIMES == 0 {
        assert!(connect_timing.ssl_start.is_null());
        assert!(connect_timing.ssl_end.is_null());
    } else {
        assert!(!connect_timing.ssl_start.is_null());
        assert!(connect_timing.connect_start <= connect_timing.ssl_start);
        assert!(connect_timing.ssl_start <= connect_timing.ssl_end);
        assert!(connect_timing.ssl_end <= connect_timing.connect_end);
    }
}

/// ExpectLoadTimingHasOnlyConnectionTimes: no early hints time, the one time it checks that the struct holds.
pub fn expect_load_timing_has_only_connection_times(load_timing_info: &LoadTimingInfo) {
    assert!(load_timing_info.first_early_hints_time.is_null());
}
