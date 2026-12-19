//! Chromium net/http/http_response_info.h at 155.0.8059.84: what a response's stream learnt about it.
//!
//! Named residual. Not covered: the HTTP cache's fields and pickling, the proxy chain, auth_challenge,
//! cert_request_info, ssl_info, ALPN, DNS aliases and the shared-dictionary flags. Next diff: ssl_info and ALPN
//! with HttpBasicStream, then each field with the consumer that reads it. Absence shows as a reply the zone
//! receives without a fact Chrome's response carries for the same exchange.

use super::http_connection_info::HttpConnectionInfo;
use super::http_response_headers::HttpResponseHeaders;
use crate::base::ip_endpoint::IpEndPoint;
use crate::base::time::Time;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HttpResponseInfo {
    /// The peer the request was sent to.
    pub remote_endpoint: IpEndPoint,
    pub connection_info: HttpConnectionInfo,
    /// When the first byte of the request was sent.
    pub request_time: Time,
    /// When the first byte of the response headers was read.
    pub response_time: Time,
    /// response_time, kept when a revalidation updates response_time.
    pub original_response_time: Time,
    pub headers: Option<HttpResponseHeaders>,
    /// Whether the response came over HTTP/2.
    pub was_fetched_via_spdy: bool,
}
