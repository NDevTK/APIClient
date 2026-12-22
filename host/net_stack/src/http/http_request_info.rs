//! Chromium net/http/http_request_info.h at 159.0.8154.112: what a stream is asked to send, as the zone computed
//! it.
//!
//! Named residual. Not covered: load_flags (the zone composes the cache fields they set), the network anonymization key, the socket tag, the
//! idempotency, the reporting upload depth and the traffic annotation. Next diff: each with the network
//! process's Send field that carries it. Absence shows as a Send whose field the network process ignores.

use std::cell::RefCell;
use std::rc::Rc;

use super::http_request_headers::HttpRequestHeaders;
use crate::base::privacy_mode::PrivacyMode;
use crate::base::request_priority::DEFAULT_PRIORITY_INCREMENTAL;
use crate::base::upload_data_stream::UploadDataStream;
use crate::url::gurl::Gurl;

#[derive(Clone)]
pub struct HttpRequestInfo {
    pub url: Gurl,
    pub method: Vec<u8>,
    /// The fields the zone computed, in their order; HttpNetworkTransaction's BuildRequestHeaders merges them
    /// after its own.
    pub extra_headers: HttpRequestHeaders,
    /// The request body, initialized before the stream sends it. HttpStreamParser reads it over HTTP/1.1, and
    /// SpdyHttpStream into DATA frames over HTTP/2.
    pub upload_data_stream: Option<Rc<RefCell<dyn UploadDataStream>>>,
    /// Whether the response may be processed alongside others of its priority (RFC 9218 §4.2 Incremental), which
    /// an HTTP/2 or HTTP/3 request's Priority field states. Chrome's default is
    /// request_priority::DEFAULT_PRIORITY_INCREMENTAL.
    pub priority_incremental: bool,
    /// URLRequestHttpJob::DeterminePrivacyMode's answer, which keys the connections and TLS sessions the request
    /// may share.
    pub privacy_mode: PrivacyMode,
}

/// HttpRequestInfo(): an empty URL and method, no fields, no body, the default incremental flag and
/// PRIVACY_MODE_DISABLED.
impl Default for HttpRequestInfo {
    fn default() -> Self {
        Self {
            url: Gurl::default(),
            method: Vec::new(),
            extra_headers: HttpRequestHeaders::new(),
            upload_data_stream: None,
            priority_incremental: DEFAULT_PRIORITY_INCREMENTAL,
            privacy_mode: PrivacyMode::Disabled,
        }
    }
}
