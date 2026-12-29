//! Chromium net/spdy/spdy_session_pool.cc at 159.0.8154.112 for the network process: the HTTP/2 sessions over the
//! pool's TLS connections, each available to new streams under its SpdySessionKey until it goes away, and let go
//! once it drained (RemoveUnavailableSession). It lives beside the sockets, as Chrome's lives in its network
//! service (docs/net-stack-design.md §4 step 9).
//!
//! Named residual. Not covered: IP pooling (the aliases map and CanPool, which wait on TransportSecurityState),
//! SpdySessionRequest's notifications (the transport pool hands waiting requests the session on its next run)
//! and the closes on network change. The next diff builds: those closes. Absence shows as a request on a session of a
//! network that is gone, which waits for its timeout.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::{Rc, Weak};

use crate::base::net_errors::*;
use crate::base::network_anonymization_key::NetworkAnonymizationKey;
use crate::base::scheme_host_port::SchemeHostPort;
use crate::base::single_thread_task_runner::SingleThreadTaskRunner;
use crate::base::weak_ptr::WeakPtr;
use crate::http::alternative_service::AlternativeServiceInfoVector;
use crate::http::http_network_session::default_spdy_session_params;
use crate::http::http_server_properties::HttpServerPropertiesWriter;
use crate::socket::stream_socket::StreamSocket;
use crate::socket::stream_socket_handle::StreamSocketHandle;
use crate::spdy::spdy_session::{self, SpdySession};
use crate::spdy::spdy_session_key::SpdySessionKey;

/// What the process's sessions learn of servers. Each write is to return in the Reply of the send that learnt
/// it, for the zone's HttpServerProperties of the sending world (docs/net-stack-design.md §4 step 9, What a send
/// learnt), which is unbuilt.
struct ServerPropertiesWriter;

impl HttpServerPropertiesWriter for ServerPropertiesWriter {
    fn set_alternative_services(
        &self,
        _origin: &SchemeHostPort,
        _network_anonymization_key: &NetworkAnonymizationKey,
        _alternative_service_info_vector: &AlternativeServiceInfoVector,
    ) {
        apiclient_check::dfail!(
            "an HTTP/2 session's ALTSVC write reaches the zone in the Reply of the send that learnt it; build \
             the zone's HttpServerProperties per world"
        );
    }

    fn set_http11_required(
        &self,
        _server: &SchemeHostPort,
        _network_anonymization_key: &NetworkAnonymizationKey,
    ) {
        apiclient_check::dfail!(
            "an HTTP/2 session's HTTP_1_1_REQUIRED write reaches the zone in the Reply of the send that learnt \
             it; build the zone's HttpServerProperties per world"
        );
    }
}

/// The pool; its sessions reach it through the Rc'd Sessions, which outlives every session's call into it, the
/// destructor's included.
pub struct SpdySessionPool {
    sessions: Rc<Sessions>,
}

/// What the sessions call into (spdy_session::SpdySessionPool).
struct Sessions {
    this: Weak<Sessions>,
    task_runner: Rc<SingleThreadTaskRunner>,
    /// sessions_: every session until it is removed.
    sessions: RefCell<Vec<Rc<SpdySession>>>,
    /// available_sessions_: the session each key's new streams go to.
    available_sessions: RefCell<BTreeMap<SpdySessionKey, WeakPtr<SpdySession>>>,
}

impl SpdySessionPool {
    /// A pool whose sessions run their tasks on `task_runner` and read its clock.
    pub fn new(task_runner: Rc<SingleThreadTaskRunner>) -> Self {
        Self {
            sessions: Rc::new_cyclic(|this| Sessions {
                this: this.clone(),
                task_runner,
                sessions: RefCell::default(),
                available_sessions: RefCell::default(),
            }),
        }
    }

    pub fn find_available_session(&self, key: &SpdySessionKey) -> Option<WeakPtr<SpdySession>> {
        self.sessions.find_available_session(key)
    }

    /// CloseCurrentIdleSessions.
    pub fn close_current_idle_sessions(&self) {
        let sessions = self.sessions.sessions.borrow().clone();
        for session in sessions {
            if !session.is_active() && !session.is_draining() {
                session.close_session_on_error(ERR_ABORTED, "Closing idle sessions.", true);
            }
        }
    }

    pub fn create_session(&self, key: &SpdySessionKey) -> Rc<SpdySession> {
        self.sessions.create_session(key)
    }

    pub fn create_available_session_from_socket_handle(
        &self,
        session: Rc<SpdySession>,
        stream_socket_handle: StreamSocketHandle<Box<dyn StreamSocket>>,
    ) -> Result<WeakPtr<SpdySession>, NetError> {
        self.sessions
            .create_available_session_from_socket_handle(session, stream_socket_handle)
    }

    /// The number of sessions not yet removed.
    #[cfg(test)]
    pub fn session_count(&self) -> usize {
        self.sessions.sessions.borrow().len()
    }
}

impl Sessions {
    /// FindAvailableSession without IP pooling: the session available under `key`.
    pub fn find_available_session(&self, key: &SpdySessionKey) -> Option<WeakPtr<SpdySession>> {
        let session = self.available_sessions.borrow().get(key).cloned()?;
        debug_assert!(
            session.get().is_some_and(|s| s.is_available()),
            "an available session's entry goes when it becomes unavailable"
        );
        Some(session)
    }

    /// CreateSession: a session for `key`, not yet over a socket, whose TimeFunc is the runner's clock.
    pub fn create_session(&self, key: &SpdySessionKey) -> Rc<SpdySession> {
        let runner = self.task_runner.clone();
        SpdySession::new(
            key.clone(),
            default_spdy_session_params(Rc::new(ServerPropertiesWriter)),
            &self.task_runner,
            Box::new(move || runner.now_ticks()),
        )
    }

    /// CreateAvailableSessionFromSocketHandle after its CreateSession: `session` runs over
    /// `stream_socket_handle`'s TLS socket and is available under its key (InsertSession), or the error its
    /// post-insertion checks failed with: a TLS version or suite HTTP/2 does not allow
    /// (ERR_HTTP2_INADEQUATE_TRANSPORT_SECURITY), or ALPS data that does not parse. A failed session drains and is
    /// removed as any other.
    pub fn create_available_session_from_socket_handle(
        &self,
        session: Rc<SpdySession>,
        stream_socket_handle: StreamSocketHandle<Box<dyn StreamSocket>>,
    ) -> Result<WeakPtr<SpdySession>, NetError> {
        let key = session.spdy_session_key().clone();
        let alps_data = stream_socket_handle
            .socket()
            .expect("a session is made over a connected socket")
            .get_peer_application_settings();
        let pool: Weak<dyn spdy_session::SpdySessionPool> = self.this.clone();
        session.initialize_with_socket_handle(stream_socket_handle, pool);
        let available_session = session.get_weak_ptr();
        self.sessions.borrow_mut().push(session.clone());
        let previous = self
            .available_sessions
            .borrow_mut()
            .insert(key, available_session.clone());
        assert!(
            previous.is_none(),
            "a key's second session is made only once its first is unavailable"
        );
        if !session.has_acceptable_transport_security() {
            session.close_session_on_error(ERR_HTTP2_INADEQUATE_TRANSPORT_SECURITY, "", false);
            return Err(ERR_HTTP2_INADEQUATE_TRANSPORT_SECURITY);
        }
        let rv = session.parse_alps(alps_data.as_deref());
        if rv != OK {
            debug_assert_ne!(rv, ERR_IO_PENDING);
            return Err(rv);
        }
        Ok(available_session)
    }
}

impl Drop for SpdySessionPool {
    /// ~SpdySessionPool: CloseAllSessions, then every session left is removed, its queued writes unwritten.
    fn drop(&mut self) {
        let sessions = self.sessions.sessions.borrow().clone();
        for session in &sessions {
            if !session.is_draining() {
                session.close_session_on_error(ERR_ABORTED, "Closing all sessions.", false);
            }
        }
        loop {
            let first = self.sessions.sessions.borrow().first().cloned();
            let Some(session) = first else { break };
            spdy_session::SpdySessionPool::remove_unavailable_session(
                &*self.sessions,
                &session.get_weak_ptr(),
            );
        }
    }
}

impl spdy_session::SpdySessionPool for Sessions {
    /// MakeSessionUnavailable: the session's key no longer maps to it.
    fn make_session_unavailable(&self, session: &WeakPtr<SpdySession>) {
        let live = session.get().expect("a session going unavailable is alive");
        let key = live.spdy_session_key();
        let mut available = self.available_sessions.borrow_mut();
        let removed = available.remove(key);
        assert!(
            removed.is_some_and(|s| s.ptr_eq(session)),
            "the session was its key's available session"
        );
    }

    /// RemoveUnavailableSession: the drained session is destroyed and let go; its socket's handle returns the
    /// socket to the transport pool as it drops.
    fn remove_unavailable_session(&self, session: &WeakPtr<SpdySession>) {
        let live = session.get().expect("a removed session is alive");
        debug_assert!(
            self.available_sessions
                .borrow()
                .values()
                .all(|s| !s.ptr_eq(session)),
            "a removed session is unavailable"
        );
        live.destroy();
        let mut sessions = self.sessions.borrow_mut();
        let index = sessions
            .iter()
            .position(|held| Rc::ptr_eq(held, &live))
            .expect("a removed session is held");
        sessions.remove(index);
    }
}
