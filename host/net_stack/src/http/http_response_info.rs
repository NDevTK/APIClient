//! Chromium net/http/http_response_info.h at 159.0.8154.112: what a response's stream learnt about it.
//!
//! Named residual. Not covered: the HTTP cache's fields and pickling, the proxy chain, cert_request_info, ssl_info, DNS aliases and the shared-dictionary flags; and the ALPN fields of an HTTP/1.1
//! response, which HttpNetworkTransaction sets. Next diff: ssl_info and HTTP/1.1's ALPN with the network process's
//! send (docs/net-stack-design.md §4 step 9), then each field with the consumer that reads it. Absence shows as a
//! reply the zone receives without a fact Chrome's response carries for the same exchange.

use super::http_connection_info::HttpConnectionInfo;
use super::http_response_headers::HttpResponseHeaders;
use crate::base::auth::AuthChallengeInfo;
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
    /// Whether ALPN was negotiated for the connection.
    pub was_alpn_negotiated: bool,
    /// The protocol ALPN negotiated, Resource Timing's nextHopProtocol.
    pub alpn_negotiated_protocol: String,
    /// The challenge to ask the person about, set with a 401 or 407 for which no identity is left to try.
    pub auth_challenge: Option<AuthChallengeInfo>,
}
