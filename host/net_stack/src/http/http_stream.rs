//! Chromium net/http/http_stream.h at 155.0.8059.84: a stream that sends one HTTP request and reads its response,
//! whichever protocol carries it, as HttpNetworkTransaction drives it. An implementor lives in an Rc and its
//! methods take &self, since the session it may run over re-enters it. An operation answers OK, an error, or
//! ERR_IO_PENDING and then runs its callback once with the result. Not ported: PopulateLoadTimingInternalInfo,
//! whose LoadTimingInternalInfo holds Chrome's internal measurements, never exposed to the web.
//!
//! Named residual. Not covered: HttpBasicStream as an implementor, since it returns a pending operation's result
//! from the socket signal its owner forwards; Drain, GetAlternativeService, PopulateNetErrorDetails,
//! SetRequestHeadersCallback, GetDnsAliases and GetAcceptChViaAlps; and QUIC's GetQuicConnectionDetails and
//! SetRequestIdempotency. Next diff: HttpBasicStream runs its callbacks and implements this trait, then each method
//! with the network process's send (docs/net-stack-design.md §4 step 9), which reads it. Absence shows as the
//! network process unable to drive an HTTP/1.1 stream through this trait.

use std::cell::RefCell;
use std::rc::Rc;

use super::http_request_headers::HttpRequestHeaders;
use super::http_request_info::HttpRequestInfo;
use super::http_response_info::HttpResponseInfo;
use crate::base::completion_once_callback::CompletionOnceCallback;
use crate::base::io_buffer::IoBuffer;
use crate::base::ip_endpoint::IpEndPoint;
use crate::base::load_timing_info::LoadTimingInfo;
use crate::base::net_errors::NetError;
use crate::base::request_priority::RequestPriority;
use crate::ssl::ssl_info::SslInfo;

pub trait HttpStream {
    /// RegisterRequest: the request the stream sends. The stream lets go of it once it no longer reads it, so the
    /// stream may outlive the request's owner.
    fn register_request(&self, request_info: Rc<HttpRequestInfo>);

    /// InitializeStream: readies the stream at `priority`; unless `can_send_early`, once the handshake is
    /// confirmed.
    fn initialize_stream(
        &self,
        can_send_early: bool,
        priority: RequestPriority,
        callback: CompletionOnceCallback,
    ) -> NetError;

    /// SendRequest: sends the request with `request_headers`. `response` is the caller's, and the stream fills it
    /// as the response arrives.
    fn send_request(
        &self,
        request_headers: &HttpRequestHeaders,
        response: Rc<RefCell<HttpResponseInfo>>,
        callback: CompletionOnceCallback,
    ) -> NetError;

    /// ReadResponseHeaders: OK once the response's headers are in the response SendRequest was given.
    fn read_response_headers(&self, callback: CompletionOnceCallback) -> NetError;

    /// ReadResponseBody: up to `buf_len` bytes of the body into `buf`; 0 at its end.
    fn read_response_body(
        &self,
        buf: &IoBuffer,
        buf_len: usize,
        callback: CompletionOnceCallback,
    ) -> NetError;

    /// Close: the stream is done; no callback runs after. `not_reusable` says the connection carries nothing more.
    fn close(&self, not_reusable: bool);

    fn is_response_body_complete(&self) -> bool;

    /// IsConnectionReused: whether the connection carried an earlier request.
    fn is_connection_reused(&self) -> bool;

    fn set_connection_reused(&self);

    /// CanReuseConnection: whether the connection can carry another request once this one is done.
    fn can_reuse_connection(&self) -> bool;

    /// GetTotalReceivedBytes: what the stream read over the network, frame headers included.
    fn get_total_received_bytes(&self) -> u64;

    /// GetTotalSentBytes: what the stream wrote over the network, frame headers included.
    fn get_total_sent_bytes(&self) -> u64;

    /// GetLoadTimingInfo: sets the stream's part of `load_timing_info`; false while it has none.
    fn get_load_timing_info(&self, load_timing_info: &mut LoadTimingInfo) -> bool;

    /// GetSSLInfo: the connection's TLS details; None when it is not TLS.
    fn get_ssl_info(&self) -> Option<SslInfo>;

    /// GetRemoteEndpoint: the address of the peer the stream's connection is connected to.
    fn get_remote_endpoint(&self) -> Result<IpEndPoint, NetError>;

    fn set_priority(&self, priority: RequestPriority);

    /// RenewStreamForAuth: a stream for the next request of an authentication exchange on this connection, or
    /// None when the connection cannot carry it.
    fn renew_stream_for_auth(&self) -> Option<Rc<dyn HttpStream>>;

    /// SetHTTP11Required: the request is to be retried over HTTP/1.1, which its authentication scheme needs; a
    /// stream that is HTTP/1.1 already does nothing.
    fn set_http11_required(&self) {}

    /// ~HttpStream, where Chrome deletes the stream: no callback runs after it.
    fn destroy(&self);
}
