//! Chromium net/spdy/multiplexed_http_stream.cc at 159.0.8154.112: the part of an HttpStream that SpdyHttpStream
//! and QuicHttpStream share, over a handle to their session. Chrome's base class is a member here, and each
//! stream's HttpStream methods call it.
//!
//! Not ported: Drain, which Chrome's never reaches (NOTREACHED), as no multiplexed stream is drained. The raw
//! request headers' callback is the HttpStream trait's named residual.

use std::rc::Rc;

use super::multiplexed_session::MultiplexedSessionHandle;
use crate::base::ip_endpoint::IpEndPoint;
use crate::base::net_errors::NetError;
use crate::http::http_stream::HttpStream;
use crate::ssl::ssl_info::SslInfo;

pub struct MultiplexedHttpStream {
    session: MultiplexedSessionHandle,
}

impl MultiplexedHttpStream {
    pub fn new(session: MultiplexedSessionHandle) -> Self {
        Self { session }
    }

    /// GetRemoteEndpoint: the session's.
    pub fn get_remote_endpoint(&self) -> Result<IpEndPoint, NetError> {
        self.session.get_remote_endpoint()
    }

    /// GetSSLInfo: refreshed from the live session first, since what is known only once the handshake completes
    /// (early data's acceptance) may postdate the details saved when the stream was made.
    pub fn get_ssl_info(&self) -> Option<SslInfo> {
        self.session.save_ssl_info();
        self.session.get_ssl_info()
    }

    /// SaveSSLInfo: keeps the session's TLS details for after it is gone.
    pub fn save_ssl_info(&self) {
        self.session.save_ssl_info();
    }

    /// RenewStreamForAuth: none, as a multiplexed connection's next request needs no stream of this one's.
    pub fn renew_stream_for_auth(&self) -> Option<Rc<dyn HttpStream>> {
        None
    }

    /// SetConnectionReused: nothing to record, as a multiplexed connection is not handed back for reuse.
    pub fn set_connection_reused(&self) {}

    /// CanReuseConnection: false, as a multiplexed stream's connection is not handed back for reuse.
    pub fn can_reuse_connection(&self) -> bool {
        false
    }
}
