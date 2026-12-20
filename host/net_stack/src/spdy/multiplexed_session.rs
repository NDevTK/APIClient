//! Chromium net/spdy/multiplexed_session.cc at 155.0.8059.84: what an HTTP stream reads of the HTTP/2 or QUIC
//! session it runs over, through a handle that keeps answering once the session is gone.
//!
//! Named residual. Not covered: GetAcceptChViaAlps, the ACCEPT_CH value the server sent through ALPS for an
//! origin, which the session does not keep yet (the residual at SpdySession's on_alt_svc). Next diff: the
//! session's ACCEPT_CH entries, with this method on both. Absence shows as a request's Client Hints lacking
//! what the server asked for in its ALPS ACCEPT_CH frame, where Chrome's sends them.

use std::cell::RefCell;

use crate::base::ip_endpoint::IpEndPoint;
use crate::base::net_errors::*;
use crate::base::weak_ptr::WeakPtr;
use crate::ssl::ssl_info::SslInfo;

/// MultiplexedSession: SpdySession, and QuicChromiumClientSession once it is ported.
pub trait MultiplexedSession {
    /// GetSSLInfo: the connection's TLS details; None when it is not TLS.
    fn get_ssl_info(&self) -> Option<SslInfo>;

    /// GetRemoteEndpoint: the address of the peer the session's socket is connected to, or the error saying
    /// there is none.
    fn get_remote_endpoint(&self) -> Result<IpEndPoint, NetError>;
}

/// MultiplexedSessionHandle: the session, and its TLS details as last saved, which outlive it.
pub struct MultiplexedSessionHandle {
    session: WeakPtr<dyn MultiplexedSession>,
    /// ssl_info_ when has_ssl_info_.
    ssl_info: RefCell<Option<SslInfo>>,
}

impl MultiplexedSessionHandle {
    /// A handle over `session`, with its TLS details saved.
    pub fn new(session: WeakPtr<dyn MultiplexedSession>) -> Self {
        let handle = Self {
            session,
            ssl_info: RefCell::new(None),
        };
        handle.save_ssl_info();
        handle
    }

    /// GetRemoteEndpoint: the session's, or ERR_SOCKET_NOT_CONNECTED once it is gone.
    pub fn get_remote_endpoint(&self) -> Result<IpEndPoint, NetError> {
        match self.session.get() {
            Some(session) => session.get_remote_endpoint(),
            None => Err(ERR_SOCKET_NOT_CONNECTED),
        }
    }

    /// GetSSLInfo: the details last saved.
    pub fn get_ssl_info(&self) -> Option<SslInfo> {
        self.ssl_info.borrow().clone()
    }

    /// SaveSSLInfo: the session's details, while it lives; once it is gone the last ones saved remain.
    pub fn save_ssl_info(&self) {
        if let Some(session) = self.session.get() {
            self.ssl_info.replace(session.get_ssl_info());
        }
    }
}
