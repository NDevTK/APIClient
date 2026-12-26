//! Chromium net/socket/ssl_client_socket_impl.cc at 159.0.8154.112: Chrome's TLS client socket over a transport
//! StreamSocket through a SocketBIOAdapter. Connect runs Init and the handshake loop, whose verify wait
//! VerifyCert answers with the verifier's verdict (HandleVerifyResult); ReadIfReady and Write carry application
//! data; the transport's readiness retries every blocked operation (RetryAllOperations). A completed pending
//! operation's callback is returned as Completions for the owner to run, and a task Chrome posts (DoPeek, the
//! adapter's CallOnReadReady) waits for the owner's `run_posted_tasks`.
//!
//! Named residual. Not covered: Read with a retained buffer (callers use ReadIfReady), ExportKeyingMaterial
//! and the NetLog; in VerifyCert and HandleVerifyResult the TransportSecurityState's static key pins
//! (CheckPublicKeyPins) and ShouldSSLErrorsBeFatal, allowed_bad_certs, the SCT auditing report and the
//! CertVerifier's cache. Next diff: the network process's sends through this socket over the zone's
//! connection, with the zone's TransportSecurityState. Absence shows as a chain with no key of its host's
//! static pin set completing where Chrome refuses it with ERR_SSL_PINNED_KEY_NOT_IN_CERT_CHAIN.

use std::rc::Rc;
use std::sync::Arc;

use crate::base::rand_util::CryptoRng;

use crate::base::host_port_pair::HostPortPair;
use crate::base::ip_address::IpAddress;
use crate::base::ip_endpoint::IpEndPoint;
use crate::base::net_errors::*;
use crate::base::network_anonymization_key::NetworkAnonymizationKey;
use crate::base::privacy_mode::PrivacyMode;
use crate::base::proxy_chain::ProxyChain;
use crate::base::session_usage::SessionUsage;
use crate::base::time::Time;
use crate::cert::cert_verify_proc::{CertVerifyProc, VerifyFlags};
use crate::cert::cert_verify_result::CertVerifyResult;
use crate::cert::x509_certificate::X509Certificate;
use crate::ssl::cipher_suites::{KeyExchange, tls12_cipher};
use crate::ssl::client_hello::Platform;
use crate::ssl::handshake::CertVerifyResult as SslVerifyResult;
use crate::ssl::openssl_ssl_util::{ACCESS_DENIED, map_openssl_error_with_details};
use crate::ssl::ssl_client_session_cache::{Key as SessionCacheKey, SslClientSessionCache};
use crate::ssl::ssl_config::{
    NextProto, SslConfig, SslContextConfig, TLS1_2_VERSION, TLS1_3_VERSION,
};
use crate::ssl::ssl_connection_status_flags::{
    SslVersion, ssl_connection_status_set_cipher_suite, ssl_connection_status_set_version,
};
use crate::ssl::ssl_info::{HandshakeType, SslInfo};
use crate::ssl::ssl_lib::{CurrentTimeCb, HandshakeStatus, ReadStatus, Ssl, WriteStatus};
use crate::ssl::ssl_session::SslSession;
use crate::ssl::tls_record::{Reason, SSL_AD_HANDSHAKE_FAILURE, SslError};

use super::socket_bio_adapter::{Bio, Ready, SocketBioAdapter};
use super::stream_socket::StreamSocket;

/// pending_read_error_'s value while no read result is deferred.
const NO_PENDING_RESULT: NetError = 1;

/// The size of the adapter's read buffer and write ring.
const K_DEFAULT_OPENSSL_BUFFER_SIZE: usize = 17 * 1024;

/// What every connection of a profile shares (SSLClientContext): its SSLContextConfig, the machine's AES
/// support the hello is built for, and the certificate verifier.
pub struct SslClientContext {
    pub config: SslContextConfig,
    pub platform: Platform,
    pub cert_verifier: Rc<dyn CertVerifyProc>,
}

/// The values one connection reads from its environment, which the zone stamps and records for the send:
/// the handshake's random draws and clock reads, and the verifier's time and the network time tracker's.
pub struct ConnectionInputs {
    pub rng: Box<dyn CryptoRng + Send>,
    pub current_time: CurrentTimeCb,
    pub verify_time: Time,
    pub network_time: Option<Time>,
}

/// The results of operations that had answered ERR_IO_PENDING, in the order Chrome runs their callbacks:
/// Connect's (OK or an error), ReadIfReady's (OK to read again, or an error), then Write's (a count or an
/// error).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Completions {
    pub connect: Option<NetError>,
    pub read: Option<NetError>,
    pub write: Option<NetError>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    None,
    Handshake,
    HandshakeComplete,
}

/// SSL_get_error's reading of a call over the BIO: its answer, or why it has none.
#[derive(Debug, PartialEq, Eq)]
enum SslIo<T> {
    Done(T),
    /// SSL_ERROR_WANT_READ or SSL_ERROR_WANT_WRITE: blocked on the transport.
    Pending,
    /// SSL_ERROR_SSL, with its error queue; a transport failure is its net error alone.
    Failed(SslError),
}

/// What SSL_read answered.
#[derive(Debug, PartialEq, Eq)]
enum SslRead {
    Bytes(usize),
    /// SSL_ERROR_ZERO_RETURN: the peer's close_notify.
    ZeroReturn,
    /// SSL_ERROR_WANT_X509_LOOKUP: a renegotiation's server asked for a client certificate.
    X509Lookup,
    Pending,
    Failed(SslError),
}

/// GetNetSSLVersion (openssl_ssl_util.cc): SSL_version as connection_status records it. This client
/// negotiates only TLS 1.2 and 1.3.
fn get_net_ssl_version(ssl: &Ssl) -> SslVersion {
    match ssl.version() {
        TLS1_2_VERSION => SslVersion::Tls1_2,
        TLS1_3_VERSION => SslVersion::Tls1_3,
        v => unreachable!("{v:#06x} is not a version this client negotiates"),
    }
}

/// OpenSSLPutNetError: a transport's failure as the error queue holds it.
fn transport_error(e: NetError) -> SslError {
    SslError::no_alert(Reason::NetError(e))
}

pub struct SslClientSocketImpl {
    stream_socket: Box<dyn StreamSocket>,
    /// host_and_port_.host(): the name connected to (an IPv6 literal without brackets).
    host: String,
    context_config: SslContextConfig,
    platform: Platform,
    ssl_config: SslConfig,
    verify_flags: VerifyFlags,
    cert_verifier: Rc<dyn CertVerifyProc>,
    /// The handshake's random source and clock until Init hands them to the Ssl.
    hello_inputs: Option<(Box<dyn CryptoRng + Send>, CurrentTimeCb)>,
    verify_time: Time,
    network_time: Option<Time>,
    ssl: Option<Ssl>,
    transport_adapter: Option<SocketBioAdapter>,
    /// Sealed bytes the adapter's ring had no room for yet: what BoringSSL keeps when BIO_write retries.
    /// SSL_write seals a whole write here at once, and a later one waits while any remains.
    pending_output: Vec<u8>,
    /// SSL_read's partial record (s3->pending_app_data): plaintext read and not yet returned.
    pending_app_data: Vec<u8>,
    next_handshake_state: State,
    completed_connect: bool,
    disconnected: bool,
    was_ever_used: bool,
    /// user_connect_callback_, user_read_callback_ (a ReadIfReady), and user_write_buf_ with its bytes.
    user_connect_pending: bool,
    user_read_pending: bool,
    user_write_buf: Option<Vec<u8>>,
    /// A read's result deferred behind the bytes returned with it, or NO_PENDING_RESULT.
    pending_read_error: NetError,
    peek_complete: bool,
    peek_posted: bool,
    negotiated_protocol: Option<NextProto>,
    /// server_cert_: the chain the server sent, once VerifyCert has read it.
    server_cert: Option<Arc<X509Certificate>>,
    server_cert_verify_result: CertVerifyResult,
    /// What this socket answered the handshake's WantCertificateVerify with: the verifier's result for the
    /// server's chain, or ERR_SSL_SERVER_CERT_BAD_FORMAT for a chain it could not hold.
    verify_answer: Option<NetError>,
}

impl SslClientSocketImpl {
    /// `host` is host_and_port_.host(); `verify_flags` is GetCertVerifyFlags of the SSLConfig.
    pub fn new(
        context: &SslClientContext,
        stream_socket: Box<dyn StreamSocket>,
        host: &str,
        ssl_config: SslConfig,
        verify_flags: VerifyFlags,
        inputs: ConnectionInputs,
    ) -> Self {
        Self {
            stream_socket,
            host: host.to_owned(),
            context_config: context.config.clone(),
            platform: context.platform,
            ssl_config,
            verify_flags,
            cert_verifier: context.cert_verifier.clone(),
            hello_inputs: Some((inputs.rng, inputs.current_time)),
            verify_time: inputs.verify_time,
            network_time: inputs.network_time,
            ssl: None,
            transport_adapter: None,
            pending_output: Vec::new(),
            pending_app_data: Vec::new(),
            next_handshake_state: State::None,
            completed_connect: false,
            disconnected: false,
            was_ever_used: false,
            user_connect_pending: false,
            user_read_pending: false,
            user_write_buf: None,
            pending_read_error: NO_PENDING_RESULT,
            peek_complete: false,
            peek_posted: false,
            negotiated_protocol: None,
            server_cert: None,
            verify_answer: None,
            server_cert_verify_result: CertVerifyResult::default(),
        }
    }

    /// Connect: Init, then the handshake loop. ERR_IO_PENDING completes in a later Completions' `connect`.
    pub fn connect(&mut self) -> NetError {
        // Layered sockets have never supported reconnecting after Disconnect.
        assert!(!self.disconnected, "an SSL socket is not reconnected");
        let rv = self.init();
        if rv != OK {
            return rv;
        }
        self.next_handshake_state = State::Handshake;
        let rv = self.do_handshake_loop(OK);
        if rv == ERR_IO_PENDING {
            self.user_connect_pending = true;
        }
        rv.min(OK)
    }

    /// Disconnect: every pending operation is dropped, and the transport closed.
    pub fn disconnect(&mut self) {
        self.disconnected = true;
        self.transport_adapter = None;
        self.user_connect_pending = false;
        self.user_read_pending = false;
        self.user_write_buf = None;
        self.peek_posted = false;
        self.stream_socket.disconnect();
    }

    /// ConfirmHandshake: OK at once, since a connection that offers no early data is never in it
    /// (SSL_in_early_data); kEnableTLS13EarlyData is disabled by default.
    pub fn confirm_handshake(&mut self) -> NetError {
        assert!(self.completed_connect);
        OK
    }

    pub fn is_connected(&self) -> bool {
        if !self.completed_connect || self.disconnected {
            return false;
        }
        if self.user_write_buf.is_some() {
            return true;
        }
        self.stream_socket.is_connected()
    }

    pub fn is_connected_and_idle(&self) -> bool {
        if !self.completed_connect || self.disconnected || self.user_write_buf.is_some() {
            return false;
        }
        // Data read from the network and not yet consumed makes the connection not idle.
        if self.has_pending_read_data() {
            return false;
        }
        self.stream_socket.is_connected_and_idle()
    }

    pub fn was_ever_used(&self) -> bool {
        self.was_ever_used
    }

    /// GetNegotiatedProtocol: the ALPN protocol, or None for kProtoUnknown.
    pub fn negotiated_protocol(&self) -> Option<NextProto> {
        self.negotiated_protocol
    }

    /// GetPeerApplicationSettings: the server's ALPS data, where the session negotiated ALPS
    /// (SSL_has_application_settings, then SSL_get0_peer_application_settings).
    pub fn get_peer_application_settings(&self) -> Option<Vec<u8>> {
        let session = self.ssl.as_ref()?.session()?;
        session
            .has_application_settings
            .then(|| session.peer_application_settings.clone())
    }

    /// The verifier's result for the server's chain, once asked.
    pub fn server_cert_verify_result(&self) -> &CertVerifyResult {
        &self.server_cert_verify_result
    }

    /// GetSSLInfo: what the connection established, once its chain was verified; None before. Version,
    /// suite, group and signature algorithm are SSL_get_session's, so a False Start reports the handshake's
    /// own session.
    pub fn get_ssl_info(&self) -> Option<SslInfo> {
        let server_cert = self.server_cert.as_ref()?;
        let result = &self.server_cert_verify_result;
        let ssl = self
            .ssl
            .as_ref()
            .expect("a verified chain came through the Ssl");
        let session = ssl
            .session()
            .expect("a handshake that reached the verifier has a session");
        let mut connection_status = 0;
        ssl_connection_status_set_cipher_suite(session.cipher, &mut connection_status);
        ssl_connection_status_set_version(get_net_ssl_version(ssl), &mut connection_status);
        Some(SslInfo {
            cert: result.verified_cert.clone(),
            unverified_cert: Some(server_cert.clone()),
            cert_status: result.cert_status,
            is_issued_by_known_root: result.is_issued_by_known_root,
            public_key_hashes: result.public_key_hashes.clone(),
            signed_certificate_timestamps: result.scts.clone(),
            ct_policy_compliance: result.policy_compliance,
            crs_root_id: result.crs_root_id,
            key_exchange_group: session.group_id,
            peer_signature_algorithm: session.peer_signature_algorithm,
            connection_status,
            handshake_type: if ssl.session_reused() {
                HandshakeType::Resume
            } else {
                HandshakeType::Full
            },
        })
    }

    /// The resumable sessions made since the last call, which NewSessionCallback hands to the zone's
    /// SSLClientSessionCache.
    pub fn take_new_sessions(&mut self) -> Vec<SslSession> {
        self.ssl
            .as_mut()
            .map_or_else(Vec::new, Ssl::take_new_sessions)
    }

    /// ReadIfReady: bytes into `buf`, 0 at the peer's end, an error, or ERR_IO_PENDING, after which a later
    /// Completions' `read` says when to call again.
    pub fn read_if_ready(&mut self, buf: &mut [u8]) -> NetError {
        assert!(!buf.is_empty());
        let rv = self.do_payload_read(buf);
        if rv == ERR_IO_PENDING {
            self.user_read_pending = true;
        } else if rv > 0 {
            self.was_ever_used = true;
        }
        rv
    }

    /// CancelReadIfReady: the pending ReadIfReady's completion is dropped; the transport read under it
    /// continues and its readiness finds no read to report.
    pub fn cancel_read_if_ready(&mut self) -> NetError {
        assert!(self.user_read_pending);
        self.user_read_pending = false;
        OK
    }

    /// Write: `buf` sealed and handed to the transport, its length returned; or ERR_IO_PENDING, when this
    /// socket keeps the bytes and a later Completions' `write` returns the count.
    pub fn write(&mut self, buf: &[u8]) -> NetError {
        assert!(self.user_write_buf.is_none(), "one write at a time");
        self.user_write_buf = Some(buf.to_vec());
        let rv = self.do_payload_write();
        if rv == ERR_IO_PENDING {
            return rv;
        }
        if rv > 0 {
            assert!(rv as usize <= buf.len());
            self.was_ever_used = true;
        }
        self.user_write_buf = None;
        rv
    }

    /// The transport's owner: a ReadIfReady that answered ERR_IO_PENDING may be retried (OK) or failed
    /// (OnSocketReadIfReadyComplete, then the delegate's OnReadReady).
    pub fn on_transport_read_ready(&mut self, result: NetError) -> Completions {
        let adapter = self
            .transport_adapter
            .as_mut()
            .expect("a transport read waits on the adapter");
        let ready = adapter.on_socket_read_if_ready_complete(result);
        self.on_ready(ready)
    }

    /// The transport's owner: a Write that answered ERR_IO_PENDING wrote `result` bytes, or failed
    /// (OnSocketWriteComplete).
    pub fn on_transport_write_complete(&mut self, result: NetError) -> Completions {
        let adapter = self
            .transport_adapter
            .as_mut()
            .expect("a transport write waits on the adapter");
        let ready = adapter.on_socket_write_complete(&mut *self.stream_socket, result);
        self.on_ready(ready)
    }

    /// Whether a task this socket posted waits for `run_posted_tasks`.
    pub fn has_posted_tasks(&self) -> bool {
        self.peek_posted
            || self
                .transport_adapter
                .as_ref()
                .is_some_and(SocketBioAdapter::read_ready_posted)
    }

    /// Runs the tasks posted since the owner's last turn, in the order they were posted.
    pub fn run_posted_tasks(&mut self) -> Completions {
        let mut completions = Completions::default();
        if std::mem::take(&mut self.peek_posted) {
            self.do_peek();
        }
        if let Some(adapter) = self.transport_adapter.as_mut() {
            let ready = adapter.call_on_read_ready();
            completions = self.on_ready(ready);
        }
        completions
    }

    /// OnWriteReady, then OnReadReady: each retries every blocked operation.
    fn on_ready(&mut self, ready: Ready) -> Completions {
        let mut completions = Completions::default();
        for signalled in [ready.write, ready.read] {
            if signalled {
                let c = self.retry_all_operations();
                completions.connect = completions.connect.or(c.connect);
                completions.read = completions.read.or(c.read);
                completions.write = completions.write.or(c.write);
            }
        }
        completions
    }

    /// Init: the Ssl for this connection. The server name SSL_set_tlsext_host_name refuses, and a TLS
    /// version range below TLS 1.2, are ERR_UNEXPECTED. Every other setting Init makes is SslConfig's.
    fn init(&mut self) -> NetError {
        assert!(self.ssl.is_none());
        if self.context_config.version_min < TLS1_2_VERSION
            || self.context_config.version_max < TLS1_2_VERSION
        {
            return ERR_UNEXPECTED;
        }
        let (rng, current_time) = self.hello_inputs.take().expect("Init runs once");
        match Ssl::connect(
            &self.host,
            self.context_config.clone(),
            self.ssl_config.clone(),
            self.platform,
            rng,
            current_time,
        ) {
            Ok(ssl) => self.ssl = Some(ssl),
            Err(e) if e.reason == Reason::SSL3_EXT_INVALID_SERVERNAME => return ERR_UNEXPECTED,
            // BoringSSL builds the hello in SSL_do_handshake, so its failure is the handshake's.
            Err(e) => return self.map_last_openssl_error(&e).0,
        }
        self.transport_adapter = Some(SocketBioAdapter::new(
            K_DEFAULT_OPENSSL_BUFFER_SIZE,
            K_DEFAULT_OPENSSL_BUFFER_SIZE,
        ));
        OK
    }

    fn ssl(&mut self) -> &mut Ssl {
        self.ssl.as_mut().expect("Init made the Ssl")
    }

    fn has_pending_read_data(&self) -> bool {
        self.transport_adapter
            .as_ref()
            .is_some_and(SocketBioAdapter::has_pending_read_data)
            || self.ssl.as_ref().is_some_and(Ssl::has_buffered_input)
    }

    /// BIO_write of what the Ssl sealed: true once all of it is in the adapter, false while the ring is full,
    /// or the transport's error.
    fn flush(&mut self) -> Result<bool, NetError> {
        let out = self.ssl().take_output();
        self.pending_output.extend(out);
        while !self.pending_output.is_empty() {
            let Some(adapter) = self.transport_adapter.as_mut() else {
                return Err(ERR_UNEXPECTED);
            };
            match adapter.bio_write(&mut *self.stream_socket, &self.pending_output) {
                Bio::Bytes(n) => {
                    self.pending_output.drain(..n);
                }
                Bio::Retry => return Ok(false),
                Bio::Error(e) => return Err(e),
            }
        }
        Ok(true)
    }

    /// BIO_read into the Ssl: Ok(true) once bytes were handed in, Ok(false) while the transport has none.
    fn fill(&mut self) -> Result<bool, NetError> {
        let mut buf = vec![0u8; K_DEFAULT_OPENSSL_BUFFER_SIZE];
        let Some(adapter) = self.transport_adapter.as_mut() else {
            return Err(ERR_UNEXPECTED);
        };
        match adapter.bio_read(&mut *self.stream_socket, &mut buf) {
            Bio::Bytes(n) => {
                self.ssl().provide_input(&buf[..n]);
                Ok(true)
            }
            Bio::Retry => Ok(false),
            Bio::Error(e) => Err(e),
        }
    }

    /// One BoringSSL call as it runs over the BIO: `op`, the bytes it sealed flushed, and while it waits on
    /// the server, the transport's bytes handed in and `op` run again. A call whose flight the ring cannot take
    /// yet is blocked when `must_flush` says it is a handshake's; an SSL_write's sealed bytes stay buffered.
    fn drive<T>(
        &mut self,
        op: &mut dyn FnMut(&mut Ssl) -> Result<T, SslError>,
        wants_read: fn(&T) -> bool,
        must_flush: bool,
    ) -> SslIo<T> {
        loop {
            let result = op(self.ssl());
            let flushed = self.flush();
            let value = match result {
                // An alert that cannot be written changes nothing: the failure already queued comes first.
                Err(e) => return SslIo::Failed(e),
                Ok(value) => value,
            };
            match flushed {
                Err(e) => return SslIo::Failed(transport_error(e)),
                Ok(false) if must_flush || wants_read(&value) => return SslIo::Pending,
                Ok(_) => {}
            }
            if !wants_read(&value) {
                return SslIo::Done(value);
            }
            match self.fill() {
                Ok(true) => {}
                Ok(false) => return SslIo::Pending,
                Err(e) => return SslIo::Failed(transport_error(e)),
            }
        }
    }

    /// MapLastOpenSSLError: MapOpenSSLErrorWithDetails, then the client's own readings of the server's alert.
    /// TLS has no alert for a missing client certificate, so a handshake_failure after a CertificateRequest
    /// this connection answered without one is ERR_BAD_SSL_CLIENT_AUTH_CERT (crbug.com/646567); access_denied
    /// with no CertificateRequest is a firewall's, so a protocol error (crbug.com/630883).
    fn map_last_openssl_error(&self, e: &SslError) -> (NetError, Option<Reason>) {
        let (mut net_error, info) = map_openssl_error_with_details(e);
        let certificate_requested = self.ssl.as_ref().is_some_and(Ssl::certificate_requested);
        match info {
            Some(Reason::PeerAlert(SSL_AD_HANDSHAKE_FAILURE))
                if certificate_requested && self.ssl_config.send_client_cert =>
            {
                net_error = ERR_BAD_SSL_CLIENT_AUTH_CERT;
            }
            Some(Reason::PeerAlert(ACCESS_DENIED)) if !certificate_requested => {
                net_error = ERR_SSL_PROTOCOL_ERROR;
            }
            _ => {}
        }
        (net_error, info)
    }

    /// DoHandshakeLoop.
    fn do_handshake_loop(&mut self, last_io_result: NetError) -> NetError {
        let mut rv = last_io_result;
        loop {
            let state = std::mem::replace(&mut self.next_handshake_state, State::None);
            rv = match state {
                State::Handshake => self.do_handshake(),
                State::HandshakeComplete => self.do_handshake_complete(rv),
                State::None => unreachable!("the handshake loop runs with a state to enter"),
            };
            if rv == ERR_IO_PENDING || self.next_handshake_state == State::None {
                return rv;
            }
        }
    }

    /// DoHandshake: SSL_do_handshake, with each verify wait answered by VerifyCert at once.
    fn do_handshake(&mut self) -> NetError {
        let net_error = loop {
            match self.drive(
                &mut Ssl::do_handshake,
                |s| *s == HandshakeStatus::WantRead,
                true,
            ) {
                SslIo::Done(HandshakeStatus::WantCertificateVerify) => {
                    let answer = self.verify_cert();
                    self.ssl().set_certificate_verify_result(answer);
                }
                SslIo::Done(HandshakeStatus::Complete) => {
                    // A handshake completes past the server's certificate only on the verifier's OK: a full
                    // handshake asked WantCertificateVerify and verify_cert answered it, and a resumption
                    // carries the verified session the zone offered.
                    let reused = self.ssl().session_reused();
                    assert!(
                        reused || self.verify_answer == Some(OK),
                        "a handshake completed (resumed: {reused}) with the verifier's answer {:?}",
                        self.verify_answer
                    );
                    break OK;
                }
                SslIo::Done(HandshakeStatus::WantClientCertificate) => {
                    assert!(
                        !self.ssl_config.send_client_cert,
                        "with the person's choice the handshake does not stop to ask"
                    );
                    return ERR_SSL_CLIENT_AUTH_CERT_NEEDED;
                }
                SslIo::Done(HandshakeStatus::WantRead) => {
                    unreachable!("drive reads while the handshake wants to")
                }
                SslIo::Pending => {
                    self.next_handshake_state = State::Handshake;
                    return ERR_IO_PENDING;
                }
                SslIo::Failed(e) => break self.map_last_openssl_error(&e).0,
            }
        };
        self.next_handshake_state = State::HandshakeComplete;
        net_error
    }

    /// DoHandshakeComplete: the negotiated protocol, and a peek posted to read what follows the handshake
    /// (TLS 1.3 tickets, a False Start's server Finished) without waiting for a ReadIfReady.
    fn do_handshake_complete(&mut self, result: NetError) -> NetError {
        if result < 0 {
            return result;
        }
        self.negotiated_protocol = match self.ssl().alpn_selected() {
            b"h2" => Some(NextProto::Http2),
            b"http/1.1" => Some(NextProto::Http11),
            _ => None,
        };
        // GetSSLInfo's CHECK: the verify callback ran and filled server_cert_.
        assert!(
            self.server_cert.is_some(),
            "a completed handshake verified the server's chain"
        );
        self.completed_connect = true;
        self.next_handshake_state = State::None;
        self.peek_posted = true;
        OK
    }

    /// SSL_read into `buf`: the partial record first, else the next record's data.
    fn ssl_read(&mut self, buf: &mut [u8]) -> SslRead {
        if self.pending_app_data.is_empty() {
            match self.drive(&mut Ssl::read, |s| *s == ReadStatus::WantRead, false) {
                SslIo::Done(ReadStatus::Data(data)) => self.pending_app_data = data,
                SslIo::Done(ReadStatus::CloseNotify) => return SslRead::ZeroReturn,
                SslIo::Done(ReadStatus::WantClientCertificate) => return SslRead::X509Lookup,
                SslIo::Done(ReadStatus::WantRead) => {
                    unreachable!("drive reads while the read wants to")
                }
                SslIo::Pending => return SslRead::Pending,
                SslIo::Failed(e) => return SslRead::Failed(e),
            }
        }
        let n = buf.len().min(self.pending_app_data.len());
        buf[..n].copy_from_slice(&self.pending_app_data[..n]);
        self.pending_app_data.drain(..n);
        SslRead::Bytes(n)
    }

    /// DoPayloadRead: records read into `buf` while bytes are at hand; a failure behind returned bytes waits
    /// for the next call. A server's end without close_notify is read as a clean end, as most servers end so.
    fn do_payload_read(&mut self, buf: &mut [u8]) -> NetError {
        if self.pending_read_error != NO_PENDING_RESULT {
            return std::mem::replace(&mut self.pending_read_error, NO_PENDING_RESULT);
        }
        let mut filled = 0;
        let last = loop {
            let r = self.ssl_read(&mut buf[filled..]);
            let SslRead::Bytes(n) = r else {
                break r;
            };
            filled += n;
            if filled == buf.len() || !self.has_pending_read_data() {
                break r;
            }
        };
        if !matches!(last, SslRead::Bytes(_)) {
            self.pending_read_error = match last {
                SslRead::ZeroReturn => 0,
                SslRead::X509Lookup => {
                    assert!(
                        !self.ssl_config.send_client_cert,
                        "with the person's choice a renegotiation does not stop to ask"
                    );
                    ERR_SSL_CLIENT_AUTH_CERT_NEEDED
                }
                SslRead::Pending => ERR_IO_PENDING,
                SslRead::Failed(e) => self.map_last_openssl_error(&e).0,
                SslRead::Bytes(_) => unreachable!("checked above"),
            };
            if self.pending_read_error == ERR_CONNECTION_CLOSED {
                self.pending_read_error = 0;
            }
        }
        if filled > 0 {
            // Too little data is no error to report: the next call reads the transport again.
            if self.pending_read_error == ERR_IO_PENDING {
                self.pending_read_error = NO_PENDING_RESULT;
            }
            return filled as NetError;
        }
        debug_assert_ne!(self.pending_read_error, NO_PENDING_RESULT);
        std::mem::replace(&mut self.pending_read_error, NO_PENDING_RESULT)
    }

    /// DoPayloadWrite: SSL_write of the held bytes.
    fn do_payload_write(&mut self) -> NetError {
        let data = self.user_write_buf.take().expect("a write is held");
        let rv = self.ssl_write(&data);
        self.user_write_buf = Some(data);
        rv
    }

    /// SSL_write: `data` sealed whole and flushed as far as the ring takes it. A write while an earlier one's
    /// sealed bytes still wait for the ring is SSL_ERROR_WANT_WRITE. A renegotiation's request for a client
    /// certificate has no special case here and maps as SSL_ERROR_WANT_X509_LOOKUP does, to a protocol error.
    fn ssl_write(&mut self, data: &[u8]) -> NetError {
        let r = match self.flush() {
            Err(e) => SslIo::Failed(transport_error(e)),
            Ok(false) => SslIo::Pending,
            Ok(true) => self.drive(
                &mut |ssl| ssl.write(data),
                |s| *s == WriteStatus::WantRead,
                false,
            ),
        };
        match r {
            SslIo::Done(WriteStatus::Written) => data.len() as NetError,
            SslIo::Done(WriteStatus::WantClientCertificate) => ERR_SSL_PROTOCOL_ERROR,
            SslIo::Done(WriteStatus::WantRead) => {
                unreachable!("drive reads while the write wants to")
            }
            SslIo::Pending => ERR_IO_PENDING,
            SslIo::Failed(e) => self.map_last_openssl_error(&e).0,
        }
    }

    /// DoPeek: a one-byte SSL_peek, until one answers anything but a wait on the transport. What it read stays
    /// for the next read, as does a failure: the Ssl's error and the adapter's read result are sticky, and a
    /// close_notify answers every later read.
    fn do_peek(&mut self) {
        if !self.completed_connect || self.peek_complete {
            return;
        }
        if self.pending_app_data.is_empty() {
            match self.drive(&mut Ssl::read, |s| *s == ReadStatus::WantRead, false) {
                SslIo::Pending => return,
                SslIo::Done(ReadStatus::Data(data)) => self.pending_app_data = data,
                _ => {}
            }
        }
        self.peek_complete = true;
    }

    /// RetryAllOperations: the handshake if it waits, the peek, then the pending ReadIfReady and Write.
    fn retry_all_operations(&mut self) -> Completions {
        let mut completions = Completions::default();
        if self.next_handshake_state == State::Handshake {
            let rv = self.do_handshake_loop(OK);
            if rv != ERR_IO_PENDING && std::mem::take(&mut self.user_connect_pending) {
                completions.connect = Some(rv.min(OK));
            }
        }
        self.do_peek();
        // A ReadIfReady is told to read again rather than read here.
        if std::mem::take(&mut self.user_read_pending) {
            completions.read = Some(OK);
        }
        if self.user_write_buf.is_some() {
            let rv = self.do_payload_write();
            if rv != ERR_IO_PENDING {
                if rv > 0 {
                    self.was_ever_used = true;
                }
                self.user_write_buf = None;
                completions.write = Some(rv);
            }
        }
        completions
    }

    /// VerifyCert: the chain SSL_get0_peer_certificates gives, verified for the host with the stapled OCSP
    /// response and the SCT list. A chain X509Certificate cannot hold is a protocol error,
    /// ERR_SSL_SERVER_CERT_BAD_FORMAT, not a certificate error. The verifier answers at once, so the verify is
    /// never pending (ERR_IO_PENDING). The ECH name override is always empty: this stack offers only ECH
    /// GREASE (client_hello.rs's residual), and BoringSSL asks for the public name only after a rejected ECH.
    fn verify_cert(&mut self) -> SslVerifyResult {
        // BoringSSL makes exactly one verification per connection: renegotiation compares chains instead.
        assert!(
            self.server_cert.is_none(),
            "a connection's chain is verified once"
        );
        let ssl = self.ssl.as_ref().expect("Init made the Ssl");
        let session = ssl.certificate_verify_session();
        let mut buffers = session
            .certs
            .iter()
            .map(|c| Arc::<[u8]>::from(c.as_slice()));
        let server_cert = buffers
            .next()
            .and_then(|leaf| X509Certificate::create_from_buffer(leaf, buffers.collect()));
        let Some(server_cert) = server_cert else {
            self.verify_answer = Some(ERR_SSL_SERVER_CERT_BAD_FORMAT);
            return SslVerifyResult::Invalid {
                net_error: Some(ERR_SSL_SERVER_CERT_BAD_FORMAT),
            };
        };
        let result = self.cert_verifier.verify(
            &server_cert,
            &self.host,
            session.ocsp_response.as_deref().unwrap_or_default(),
            session
                .signed_cert_timestamp_list
                .as_deref()
                .unwrap_or_default(),
            self.verify_flags,
            self.verify_time,
            self.network_time,
            &mut self.server_cert_verify_result,
        );
        self.server_cert = Some(server_cert);
        self.verify_answer = Some(result);
        Self::handle_verify_result(result)
    }

    /// HandleVerifyResult: OK is ssl_verify_ok; anything else is ssl_verify_invalid with the error put on the
    /// error queue (OpenSSLPutNetError). ignore_certificate_errors is false, as in Chrome without its switch.
    fn handle_verify_result(result: NetError) -> SslVerifyResult {
        if result == OK {
            return SslVerifyResult::Ok;
        }
        SslVerifyResult::Invalid {
            net_error: Some(result),
        }
    }
}

/// The TLS socket is the stream a layer above it, HTTP/1.1's parser, reads and writes. Its owner forwards the
/// transport's signals and runs the Completions they return.
impl StreamSocket for SslClientSocketImpl {
    fn read_if_ready(&mut self, buf: &mut [u8]) -> NetError {
        SslClientSocketImpl::read_if_ready(self, buf)
    }

    fn write(&mut self, buf: &[u8]) -> NetError {
        SslClientSocketImpl::write(self, buf)
    }

    fn disconnect(&mut self) {
        SslClientSocketImpl::disconnect(self)
    }

    fn is_connected(&self) -> bool {
        SslClientSocketImpl::is_connected(self)
    }

    fn is_connected_and_idle(&self) -> bool {
        SslClientSocketImpl::is_connected_and_idle(self)
    }

    /// GetPeerAddress: the transport's.
    fn get_peer_address(&self) -> Result<IpEndPoint, NetError> {
        self.stream_socket.get_peer_address()
    }

    fn was_ever_used(&self) -> bool {
        SslClientSocketImpl::was_ever_used(self)
    }

    fn get_ssl_info(&self) -> Option<SslInfo> {
        SslClientSocketImpl::get_ssl_info(self)
    }

    fn confirm_handshake(&mut self) -> NetError {
        SslClientSocketImpl::confirm_handshake(self)
    }

    fn get_negotiated_protocol(&self) -> Option<NextProto> {
        self.negotiated_protocol()
    }
}

/// GetSessionCacheKey with no destination address, for a connection to `server` through `proxy_chain` as its
/// endpoint (session usage kDestination, proxy_chain_index the chain's length): the network anonymization key
/// counts only while connections are partitioned by it (IsPartitioningEnabled).
pub fn get_session_cache_key(
    server: HostPortPair,
    network_anonymization_key: &NetworkAnonymizationKey,
    privacy_mode: PrivacyMode,
    proxy_chain: &ProxyChain,
) -> SessionCacheKey {
    SessionCacheKey {
        server,
        dest_ip_addr: None,
        network_anonymization_key: if NetworkAnonymizationKey::is_partitioning_enabled() {
            network_anonymization_key.clone()
        } else {
            NetworkAnonymizationKey::default()
        },
        privacy_mode,
        session_usage: SessionUsage::Destination,
        proxy_chain: proxy_chain.clone(),
        proxy_chain_index: proxy_chain.length(),
    }
}

/// Init's lookup in SSLClientSessionCache, which the zone makes when it hands a connection over: the session
/// under `key` (GetSessionCacheKey with no destination address), else the one an RSA key exchange keyed by the
/// connected `peer`'s address. `key` holds no address.
pub fn lookup_session(
    cache: &mut SslClientSessionCache,
    key: &SessionCacheKey,
    peer: &IpAddress,
) -> Option<SslSession> {
    assert!(
        key.dest_ip_addr.is_none(),
        "Init looks a session up by its key without a destination address first"
    );
    cache.lookup(key).or_else(|| {
        cache.lookup(&SessionCacheKey {
            dest_ip_addr: Some(peer.clone()),
            ..key.clone()
        })
    })
}

/// NewSessionCallback's key for `session`, made on a connection to `peer` whose sessions are kept under `key`:
/// with the peer's address where the key exchange was RSA, so the session resumes only to the address that
/// decrypted its premaster secret.
pub fn new_session_cache_key(
    key: &SessionCacheKey,
    session: &SslSession,
    peer: &IpAddress,
) -> SessionCacheKey {
    assert!(
        key.dest_ip_addr.is_none(),
        "a connection's key holds no destination address"
    );
    let rsa = tls12_cipher(session.cipher).is_some_and(|c| c.mkey == KeyExchange::Rsa);
    SessionCacheKey {
        dest_ip_addr: rsa.then(|| peer.clone()),
        ..key.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::rand_util::OsRng;
    use crate::cert::cert_verify_proc::InstanceParams;
    use crate::cert::cert_verify_proc_builtin::CertVerifyProcBuiltin;
    use crate::cert::crl_set::CrlSet;
    use crate::cert::ct_policy_enforcer::DefaultCtPolicyEnforcer;
    use crate::cert::do_nothing_ct_verifier::DoNothingCtVerifier;
    use crate::cert::ev_root_ca_metadata::EvRootCaMetadata;
    use crate::cert::internal::platform_trust_store::PlatformTrustStore;
    use crate::cert::internal::system_trust_store::create_ssl_system_trust_store_chrome_root;
    use crate::cert::internal::trust_store_chrome::TrustStoreChrome;
    use crate::socket::socket_test_util::{MockData, MockTransport};
    use crate::ssl::tls_record::SSL_AD_PROTOCOL_VERSION;
    use std::cell::RefCell;

    fn socket(host: &str) -> (SslClientSocketImpl, Rc<RefCell<MockData>>) {
        let context = SslClientContext {
            config: SslContextConfig::chrome(),
            platform: Platform { aes_hardware: true },
            cert_verifier: Rc::new(CertVerifyProcBuiltin::new(
                CrlSet::empty_crl_set_for_testing(),
                Box::new(DoNothingCtVerifier),
                Rc::new(DefaultCtPolicyEnforcer),
                create_ssl_system_trust_store_chrome_root(
                    TrustStoreChrome::new(),
                    PlatformTrustStore::empty(),
                ),
                &InstanceParams::default(),
                EvRootCaMetadata::compiled(),
            )),
        };
        let (transport, data) = MockTransport::new();
        let inputs = ConnectionInputs {
            rng: Box::new(OsRng),
            current_time: crate::ssl::test_clock(),
            verify_time: Time::from_time_t(1_765_000_000),
            network_time: None,
        };
        let socket = SslClientSocketImpl::new(
            &context,
            Box::new(transport),
            host,
            SslConfig::https(),
            0,
            inputs,
        );
        (socket, data)
    }

    fn connected(net_error: NetError) -> Completions {
        Completions {
            connect: Some(net_error),
            ..Default::default()
        }
    }

    /// Init refuses a server name SSL_set_tlsext_host_name refuses with ERR_UNEXPECTED, before any byte is
    /// written; an IP literal sends no name and connects.
    #[test]
    fn init_refuses_server_name() {
        let (mut s, data) = socket("");
        assert_eq!(s.connect(), ERR_UNEXPECTED);
        assert!(data.borrow().writes.is_empty());
        let (mut s, data) = socket(&"a".repeat(256));
        assert_eq!(s.connect(), ERR_UNEXPECTED);
        assert!(data.borrow().writes.is_empty());
        let (mut s, data) = socket("192.0.2.1");
        assert_eq!(s.connect(), ERR_IO_PENDING);
        assert_eq!(data.borrow().writes.len(), 1);
    }

    /// The transport's failures during the handshake are Connect's: its end of stream is
    /// ERR_CONNECTION_CLOSED, a read error is itself, and a write error reaches the waiting read.
    #[test]
    fn transport_failures() {
        let (mut s, data) = socket("example.test");
        data.borrow_mut().add_eof();
        assert_eq!(s.connect(), ERR_CONNECTION_CLOSED);

        let (mut s, data) = socket("example.test");
        assert_eq!(s.connect(), ERR_IO_PENDING);
        data.borrow_mut().add_read_error(ERR_CONNECTION_RESET);
        assert_eq!(
            s.on_transport_read_ready(OK),
            connected(ERR_CONNECTION_RESET)
        );

        let (mut s, data) = socket("example.test");
        data.borrow_mut().write_results.push_back(
            crate::socket::socket_test_util::TransportWrite::Error(ERR_CONNECTION_RESET),
        );
        assert_eq!(s.connect(), ERR_CONNECTION_RESET);
    }

    /// A server's alert in answer to the hello maps as Chrome's MapOpenSSLErrorSSL does: protocol_version is a
    /// version or cipher mismatch, and so is handshake_failure there, where it is a protocol error elsewhere.
    #[test]
    fn server_alerts() {
        for (alert, net_error) in [
            (SSL_AD_PROTOCOL_VERSION, ERR_SSL_VERSION_OR_CIPHER_MISMATCH),
            (SSL_AD_HANDSHAKE_FAILURE, ERR_SSL_VERSION_OR_CIPHER_MISMATCH),
            (ACCESS_DENIED, ERR_SSL_PROTOCOL_ERROR),
            (
                crate::ssl::tls_record::SSL_AD_DECRYPT_ERROR,
                ERR_SSL_DECRYPT_ERROR_ALERT,
            ),
        ] {
            let (mut s, data) = socket("example.test");
            assert_eq!(s.connect(), ERR_IO_PENDING);
            data.borrow_mut().add_read(&[21, 3, 3, 0, 2, 2, alert]);
            assert_eq!(
                s.on_transport_read_ready(OK),
                connected(net_error),
                "{alert}"
            );
            assert!(!s.is_connected());
        }
    }

    /// A transport write that pends leaves the hello in the ring, and the handshake waits on the server
    /// meanwhile; the write's completion has nothing waiting on it to retry.
    #[test]
    fn pending_transport_write() {
        let (mut s, data) = socket("example.test");
        data.borrow_mut()
            .write_results
            .push_back(crate::socket::socket_test_util::TransportWrite::Pending);
        assert_eq!(s.connect(), ERR_IO_PENDING);
        let hello_len = data.borrow().writes[0].len();
        // The hello fits the ring; the handshake then waits on the server, not on the write.
        assert_eq!(
            s.on_transport_write_complete(hello_len as NetError),
            Completions::default()
        );
        data.borrow_mut().add_eof();
        assert_eq!(
            s.on_transport_read_ready(OK),
            connected(ERR_CONNECTION_CLOSED)
        );
    }
}
