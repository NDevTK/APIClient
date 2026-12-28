//! Chromium net/base/load_timing_info.h at 159.0.8154.112: when a request blocked on each phase of its load, the
//! times Resource Timing's phases are read from. A phase that did not apply holds the null TimeTicks.
//!
//! Not ported: socket_log_id, the socket's NetLog source id, as the stack has no NetLog; the service worker times,
//! which the service worker code outside //net sets; push_start and push_end, which neither net/spdy nor
//! HttpNetworkTransaction sets in Chrome 155.
//!
//! Named residual. Not covered: request_start_time, request_start, proxy_resolve_start, proxy_resolve_end, send_end and
//! receive_headers_end, which HttpNetworkTransaction and URLRequestHttpJob set. Next diff: the first page that a proxy's lookup is seen
//! in the times of. Absence shows as a `fetchStart` that counts the wait for the proxy's address.

use super::time::TimeTicks;

/// LoadTimingInfo::ConnectTiming: the times of establishing the connection, which the connect sets. DNS times
/// are null for a connection through a proxy, and SSL times for one that is not TLS to the destination.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ConnectTiming {
    pub domain_lookup_start: TimeTicks,
    pub domain_lookup_end: TimeTicks,
    /// connectStart and connectEnd; the span includes TCP and TLS.
    pub connect_start: TimeTicks,
    pub connect_end: TimeTicks,
    /// secureConnectionStart, and the end of the TLS handshake.
    pub ssl_start: TimeTicks,
    pub ssl_end: TimeTicks,
}

/// LoadTimingInfo.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LoadTimingInfo {
    /// The socket carried an earlier request, so every connect time is null.
    pub socket_reused: bool,
    pub connect_timing: ConnectTiming,
    /// requestStart: the request's first byte is handed to the stream.
    pub send_start: TimeTicks,
    /// responseStart: the first byte of the first response headers, a 1xx's included.
    pub receive_headers_start: TimeTicks,
    /// The first byte of the response headers that are not a 1xx's.
    pub receive_non_informational_headers_start: TimeTicks,
    /// The first 103 Early Hints response.
    pub first_early_hints_time: TimeTicks,
}
