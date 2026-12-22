//! Chromium base/metrics at 159.0.8154.112, the part that decides something: the bucketed samples ResolveContext
//! reads a DNS server's round-trip percentile from. Nothing here is reported.

pub mod bucket_ranges;
pub mod sample_vector;
