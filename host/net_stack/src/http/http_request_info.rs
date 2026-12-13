//! Chromium net/http/http_request_info.h at 155.0.8059.84: what a stream is asked to send, as the zone computed
//! it.
//!
//! Named residual. Not covered: load_flags, privacy_mode, the network anonymization key, the socket tag, the
//! idempotency, the reporting upload depth and the traffic annotation. Next diff: each with the network
//! process's Send field that carries it. Absence shows as a Send whose field the network process ignores.

use std::cell::RefCell;
use std::rc::Rc;

use url::Url;

use crate::base::upload_data_stream::UploadDataStream;

#[derive(Clone)]
pub struct HttpRequestInfo {
    pub url: Url,
    pub method: Vec<u8>,
    /// The request body, initialized before the stream sends it.
    pub upload_data_stream: Option<Rc<RefCell<dyn UploadDataStream>>>,
}
