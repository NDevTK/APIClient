//! A client connection (BoringSSL's SSL from ssl/ssl_lib.cc) over a byte stream the caller owns: its handshake
//! driver (ssl/handshake.cc's ssl_run_handshake), application data in both directions with the post-handshake
//! messages read among it, and shutdown. The caller hands in what the socket read and writes out what the
//! connection flushed; resumable sessions (a TLS 1.2 handshake's, TLS 1.3's NewSessionTickets) are handed out
//! for the zone, which keeps them.

use rand_core::CryptoRng;

use super::client_hello::{ClientHello, Platform, client_hello, client_hello_for_renegotiation};
use super::handshake::{CertVerifyResult, SslHandshake, Wait};
use super::handshake_client::{SSL3_MT_HELLO_REQUEST, ssl_client_handshake};
use super::ssl_config::TLS1_3_VERSION;
use super::ssl_config::{SslConfig, SslContextConfig};
use super::ssl_session::SslSession;
use super::tls_record::{
    Open, Reason, SSL_AD_CLOSE_NOTIFY, SSL_AD_DECODE_ERROR, SSL_AD_HANDSHAKE_FAILURE,
    SSL_AD_NO_RENEGOTIATION, SSL3_AL_FATAL, SSL3_AL_WARNING, Shutdown, Ssl3State, SslError,
};
use super::tls13_both::tls13_post_handshake;

/// What SSL_do_handshake answered when it did not fail.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandshakeStatus {
    /// SSL_ERROR_WANT_READ: hand in more bytes from the socket.
    WantRead,
    /// SSL_ERROR_WANT_X509_LOOKUP: the server asked for a client certificate and the configuration has no
    /// choice, so the connection fails as Chrome's does, ERR_SSL_CLIENT_AUTH_CERT_NEEDED.
    WantClientCertificate,
    /// SSL_ERROR_WANT_CERTIFICATE_VERIFY: the server's chain waits on the verifier; hand its answer to
    /// set_certificate_verify_result and call again.
    WantCertificateVerify,
    /// The handshake completed, or returned early for TLS 1.2 False Start (SSL_in_false_start), when the
    /// connection may write and a read finishes the handshake first.
    Complete,
}

/// What SSL_read answered when it did not fail.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReadStatus {
    /// One record's application data.
    Data(Vec<u8>),
    WantRead,
    /// SSL_ERROR_WANT_X509_LOOKUP in a renegotiation: the server asked for a client certificate, as
    /// HandshakeStatus::WantClientCertificate.
    WantClientCertificate,
    /// The peer's close_notify (SSL_ERROR_ZERO_RETURN): no more data will come.
    CloseNotify,
}

/// What SSL_write answered when it did not fail.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WriteStatus {
    /// The data was sealed and flushed.
    Written,
    /// A renegotiation is in progress and needs the server's bytes before the write can go out
    /// (SSL_ERROR_WANT_READ); write again after handing them in.
    WantRead,
    /// A renegotiation's server asked for a client certificate, as HandshakeStatus::WantClientCertificate.
    WantClientCertificate,
}

/// SSL_CTX_set_current_time_cb's callback, which ssl_ctx_get_current_time reads: seconds since the Unix epoch.
/// The stack reads no clock of its own; each call is a clock read its caller answers, which in the network
/// process is a value the zone stamps and records, so a replay answers it from the flow's recipe.
pub type CurrentTimeCb = Box<dyn FnMut() -> u64 + Send>;

/// Why SSL_read and SSL_write never wait on the verifier: the chain is verified before False Start returns,
/// and a renegotiation's is compared with the established one instead (ssl_verify_peer_cert).
const RENEGOTIATION_VERIFIES_BY_COMPARISON: &str =
    "only the first handshake asks the verifier, before it returns";

/// SSL_CONFIG: what every handshake of the connection is made from, kept between handshakes because Chrome
/// may renegotiate (ssl_maybe_shed_handshake_config never sheds it while ssl_can_renegotiate).
struct HandshakeConfig {
    host: String,
    context: SslContextConfig,
    config: SslConfig,
    platform: Platform,
    rng: Box<dyn CryptoRng + Send>,
    current_time: CurrentTimeCb,
}

impl HandshakeConfig {
    /// What a completed handshake hands back to the connection.
    fn of(hs: SslHandshake) -> Self {
        Self {
            host: hs.host,
            context: hs.context,
            config: hs.config,
            platform: hs.platform,
            rng: hs.rng,
            current_time: hs.current_time,
        }
    }
}

/// SSL for a client.
pub struct Ssl {
    s3: Ssl3State,
    /// The handshake in progress; None once it completed.
    hs: Option<Box<SslHandshake>>,
    /// The connection's configuration while no handshake holds it.
    config: Option<HandshakeConfig>,
    /// Bytes read from the socket and not yet consumed as records (s3->read_buffer).
    read_buffer: Vec<u8>,
    /// Flushed bytes for the socket, in order.
    output: Vec<u8>,
    /// The first fatal error, which every later call answers (hs->error, ssl_set_read_error).
    error: Option<SslError>,
    /// Sessions from NewSessionTickets not yet taken (the new_session_cb Chrome's session cache receives).
    new_sessions: Vec<SslSession>,
}

/// TLSEXT_MAXLEN_host_name (include/openssl/tls1.h at b780f192).
const TLSEXT_MAXLEN_HOST_NAME: usize = 255;

/// SSL_set_tlsext_host_name (ssl/ssl_lib.cc at b780f192): an empty name or one longer than
/// TLSEXT_MAXLEN_host_name is refused with SSL_R_SSL3_EXT_INVALID_SERVERNAME.
fn ssl_set_tlsext_host_name(name: &str) -> Result<(), SslError> {
    if name.is_empty() || name.len() > TLSEXT_MAXLEN_HOST_NAME {
        return Err(SslError::no_alert(Reason::SSL3_EXT_INVALID_SERVERNAME));
    }
    Ok(())
}

impl Ssl {
    /// SSL_new, SSL_set_tlsext_host_name for a `host` that is not an IP literal, and SSL_set_connect_state,
    /// with the ClientHello built at once (do_start_connect) from `rng` and `current_time`, which the
    /// connection keeps for every later random draw and clock read. A server name refused, or a hello too
    /// long for its prefixes, fails with no alert, and no connection is made.
    pub fn connect(
        host: &str,
        context: SslContextConfig,
        config: SslConfig,
        platform: Platform,
        mut rng: Box<dyn CryptoRng + Send>,
        mut current_time: CurrentTimeCb,
    ) -> Result<Self, SslError> {
        if host.parse::<std::net::IpAddr>().is_err() {
            ssl_set_tlsext_host_name(host)?;
        }
        let hello = client_hello(
            host,
            &context,
            &config,
            platform,
            &mut *rng,
            &mut *current_time,
        )?;
        Ok(Self::connect_with_hello(
            host,
            context,
            config,
            platform,
            hello,
            rng,
            current_time,
        ))
    }

    /// A connection whose first ClientHello is `hello`, built for this host and configuration.
    pub fn connect_with_hello(
        host: &str,
        context: SslContextConfig,
        config: SslConfig,
        platform: Platform,
        hello: ClientHello,
        rng: Box<dyn CryptoRng + Send>,
        current_time: CurrentTimeCb,
    ) -> Self {
        let mut hs = Box::new(SslHandshake::new(
            host,
            context,
            config,
            platform,
            hello,
            rng,
            current_time,
        ));
        hs.session = hs.hello.session.clone();
        Self {
            s3: Ssl3State::new(),
            hs: Some(hs),
            config: None,
            read_buffer: Vec::new(),
            output: Vec::new(),
            error: None,
            new_sessions: Vec::new(),
        }
    }

    /// Bytes the socket read, in order.
    pub fn provide_input(&mut self, data: &[u8]) {
        self.read_buffer.extend_from_slice(data);
    }

    /// The bytes flushed for the socket since the last call.
    pub fn take_output(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.output)
    }

    /// The negotiated ALPN protocol, empty when none (SSL_get0_alpn_selected).
    pub fn alpn_selected(&self) -> &[u8] {
        &self.s3.alpn_selected
    }

    /// SSL_get_session: once the initial handshake completed, the session it (or the latest renegotiation)
    /// established; before that the handshake's own (ssl_handshake_session: the session being negotiated, else
    /// the one offered), which a False Start reports.
    pub fn session(&self) -> Option<&SslSession> {
        if let Some(established) = &self.s3.established_session {
            return Some(established);
        }
        let hs = self.hs.as_ref()?;
        hs.new_session.as_ref().or(hs.session.as_ref())
    }

    /// SSL_version: the negotiated version, TLS 1.2 before one is negotiated.
    pub fn version(&self) -> u16 {
        self.s3
            .version()
            .unwrap_or(super::ssl_config::TLS1_2_VERSION)
    }

    /// The session whose chain waits on the verifier: its certs, ocsp_response and signed_cert_timestamp_list
    /// are CertVerifier::RequestParams' inputs (SSL_get0_peer_certificates and the stapled data).
    pub fn certificate_verify_session(&self) -> &SslSession {
        let hs = self
            .hs
            .as_ref()
            .filter(|hs| hs.wait == Wait::CertificateVerify)
            .expect("the handshake waits on the verifier");
        hs.handshake_session()
    }

    /// The verifier's answer for the chain the handshake waits on; the next call resumes it.
    pub fn set_certificate_verify_result(&mut self, result: CertVerifyResult) {
        let hs = self
            .hs
            .as_mut()
            .filter(|hs| hs.wait == Wait::CertificateVerify && hs.cert_verify_result.is_none())
            .expect("the handshake waits on the verifier and has no answer yet");
        hs.cert_verify_result = Some(result);
    }

    /// SSL_session_reused: the handshake resumed the session the zone offered.
    pub fn session_reused(&self) -> bool {
        self.s3.session_reused
    }

    /// SSL_total_renegotiations.
    pub fn total_renegotiations(&self) -> u32 {
        self.s3.total_renegotiations
    }

    /// SSL_used_hello_retry_request: the server answered the first ClientHello with a HelloRetryRequest.
    pub fn used_hello_retry_request(&self) -> bool {
        self.s3.used_hello_retry_request
    }

    /// SSL_get_extms_support: TLS 1.3 always reports it; TLS 1.2 reports the established session's, or during
    /// the first handshake (a False Start) the handshake's; false before a version is negotiated.
    pub fn extms_support(&self) -> bool {
        if self.s3.version().is_none() {
            return false;
        }
        if self.version() >= TLS1_3_VERSION {
            return true;
        }
        if let Some(session) = &self.s3.established_session {
            return session.extended_master_secret;
        }
        self.hs
            .as_ref()
            .expect("a negotiated version with no established session is a handshake's")
            .extended_master_secret
    }

    /// SSL_get_secure_renegotiation_support: once the first handshake completed, TLS 1.3, or TLS 1.2 with the
    /// server's renegotiation_info (RFC 5746).
    pub fn secure_renegotiation_support(&self) -> bool {
        self.s3.initial_handshake_complete
            && (self.version() >= TLS1_3_VERSION || self.s3.send_connection_binding)
    }

    /// Whether the server asked for a client certificate in a handshake that reached the client's answer
    /// (the certificate callback's certificate_requested_).
    pub fn certificate_requested(&self) -> bool {
        self.s3.certificate_requested
    }

    /// Bytes handed in that no call has consumed yet, which a read may open without the socket.
    pub fn has_buffered_input(&self) -> bool {
        !self.read_buffer.is_empty()
    }

    /// SSL_in_false_start: the handshake reported completion early and has not ended.
    pub fn in_false_start(&self) -> bool {
        self.hs.as_ref().is_some_and(|hs| hs.in_false_start)
    }

    /// The resumable sessions made since the last call, for the zone's session cache: a TLS 1.2 handshake's
    /// at its end (ssl_update_cache), TLS 1.3's from NewSessionTickets.
    pub fn take_new_sessions(&mut self) -> Vec<SslSession> {
        std::mem::take(&mut self.new_sessions)
    }

    /// SSL_read through ssl_read_impl once the handshake completed or returned early for False Start: a
    /// handshake in progress (False Start's, or a renegotiation's) is finished first; then post-handshake
    /// messages as they complete, any of which may begin a renegotiation; then the next record's application
    /// data. A record with no data to return (an empty record, a handshake fragment, a skipped alert) is
    /// consumed and the next one read.
    pub fn read(&mut self) -> Result<ReadStatus, SslError> {
        if let Some(e) = self.error {
            return Err(e);
        }
        assert!(
            self.hs
                .as_ref()
                .is_none_or(|hs| hs.in_false_start || self.s3.initial_handshake_complete),
            "SSL_read follows a completed handshake or False Start"
        );
        loop {
            if self.hs.is_some() {
                match self.do_handshake()? {
                    HandshakeStatus::WantRead => return Ok(ReadStatus::WantRead),
                    HandshakeStatus::WantClientCertificate => {
                        return Ok(ReadStatus::WantClientCertificate);
                    }
                    HandshakeStatus::WantCertificateVerify => {
                        unreachable!("{RENEGOTIATION_VERIFIES_BY_COMPARISON}")
                    }
                    HandshakeStatus::Complete if self.hs.is_some() => {
                        unreachable!("False Start returns early once, and a read finishes it")
                    }
                    HandshakeStatus::Complete => {}
                }
            }
            if let Some(msg) = self.s3.get_message() {
                let result = if self.s3.version() >= Some(TLS1_3_VERSION) {
                    let config = self
                        .config
                        .as_mut()
                        .expect("a TLS 1.3 handshake ended, returning the configuration");
                    tls13_post_handshake(
                        &mut self.s3,
                        &msg,
                        &mut self.new_sessions,
                        &mut *config.current_time,
                    )
                } else {
                    ssl_check_hello_request(&msg)
                };
                if let Err(e) = result {
                    return Err(self.fail(e));
                }
                self.s3.next_message();
                if self.s3.version() < Some(TLS1_3_VERSION)
                    && let Err(e) = self.ssl_renegotiate()
                {
                    return Err(self.fail(e));
                }
                continue;
            }
            match self.s3.open_app_data(&self.read_buffer) {
                Open::Partial(_) => return Ok(ReadStatus::WantRead),
                Open::Discard(n) => {
                    self.read_buffer.drain(..n);
                }
                Open::Success(n, data) => {
                    self.read_buffer.drain(..n);
                    self.s3.key_update_count = 0;
                    return Ok(ReadStatus::Data(data));
                }
                Open::CloseNotify(n) => {
                    self.read_buffer.drain(..n);
                    return Ok(ReadStatus::CloseNotify);
                }
                Open::Error(e) => return Err(self.fail(e)),
            }
        }
    }

    /// A HelloRequest under Chrome's policy. Chrome sets ssl_renegotiate_explicit and, once the first handshake
    /// ends, ssl_renegotiate_never unless IsRenegotiationAllowed. Where renegotiation is not allowed,
    /// ssl_do_post_handshake's SSL_renegotiate fails with no_renegotiation. Where it is allowed, SSL_read reports
    /// SSL_ERROR_WANT_RENEGOTIATE and Chrome calls SSL_renegotiate at once. That needs an idle write side, and
    /// begins a new handshake over the connection.
    fn ssl_renegotiate(&mut self) -> Result<(), SslError> {
        let config = self
            .config
            .as_ref()
            .expect("a completed handshake returned the configuration");
        let alpn = &self.s3.alpn_selected;
        let allowed = if alpn.is_empty() {
            config.config.renego_allowed_default
        } else {
            config
                .config
                .renego_allowed_for_protos
                .iter()
                .any(|p| p.wire() == alpn.as_slice())
        };
        if !allowed {
            return Err(SslError::alert(
                Reason::NO_RENEGOTIATION,
                SSL_AD_NO_RENEGOTIATION,
            ));
        }
        if self.s3.write_shutdown != Shutdown::None {
            return Err(SslError::no_alert(Reason::NO_RENEGOTIATION));
        }
        debug_assert!(
            self.s3.write_buffer.is_empty() && self.s3.pending_hs_data.is_empty(),
            "every write flushes"
        );
        let HandshakeConfig {
            host,
            context,
            mut config,
            platform,
            mut rng,
            current_time,
        } = self.config.take().expect("checked above");
        config.session = None;
        let hello = client_hello_for_renegotiation(
            &host,
            &context,
            &config,
            platform,
            &self.s3.previous_client_finished,
            &mut *rng,
        )?;
        self.s3.begin_renegotiation();
        self.hs = Some(Box::new(SslHandshake::new(
            &host,
            context,
            config,
            platform,
            hello,
            rng,
            current_time,
        )));
        Ok(())
    }

    /// SSL_write once the handshake completed or returned early for False Start: a renegotiation in progress
    /// is finished first (ssl_can_write); then any queued handshake flight (a KeyUpdate acknowledgment) and
    /// `data` as application data records, all flushed. A write clears key_update_pending.
    pub fn write(&mut self, data: &[u8]) -> Result<WriteStatus, SslError> {
        if let Some(e) = self.error {
            return Err(e);
        }
        assert!(
            self.hs
                .as_ref()
                .is_none_or(|hs| hs.can_early_write || self.s3.initial_handshake_complete),
            "SSL_write follows a completed handshake or False Start"
        );
        if self.hs.as_ref().is_some_and(|hs| !hs.can_early_write) {
            match self.do_handshake()? {
                HandshakeStatus::WantRead => return Ok(WriteStatus::WantRead),
                HandshakeStatus::WantClientCertificate => {
                    return Ok(WriteStatus::WantClientCertificate);
                }
                HandshakeStatus::WantCertificateVerify => {
                    unreachable!("{RENEGOTIATION_VERIFIES_BY_COMPARISON}")
                }
                HandshakeStatus::Complete => {}
            }
        }
        if let Err(e) = self.s3.write_app_data(data) {
            return Err(self.fail(e));
        }
        self.s3.key_update_pending = false;
        self.output.extend(self.s3.take_output());
        Ok(WriteStatus::Written)
    }

    /// SSL_shutdown's first stage: a close_notify after anything queued, flushed. During a handshake nothing
    /// is sent, as BoringSSL's shutdown silently succeeds there.
    pub fn shutdown(&mut self) {
        if self.hs.is_none() {
            self.s3.send_alert(SSL3_AL_WARNING, SSL_AD_CLOSE_NOTIFY);
            self.output.extend(self.s3.take_output());
        }
    }

    /// ssl_update_cache for a client, after a handshake that made a session: it goes to the zone's cache when
    /// the server can find it again (a TLS 1.3 handshake's never can; its tickets come after).
    fn ssl_update_cache(&mut self) {
        let session = self
            .s3
            .established_session
            .as_ref()
            .expect("a completed handshake established its session");
        if session.is_resumable() {
            self.new_sessions.push(session.clone());
        }
    }

    /// Fails the connection with `e`: its alert, if any, is the last record flushed.
    fn fail(&mut self, e: SslError) -> SslError {
        if let Some(alert) = e.alert {
            self.s3.send_alert(SSL3_AL_FATAL, alert);
        }
        self.output.extend(self.s3.take_output());
        self.error = Some(e);
        e
    }

    /// SSL_do_handshake through ssl_run_handshake: resolves what the handshake waits on, reading one record
    /// at a time from the bytes handed in, and runs the state machine until it needs more input or completes.
    pub fn do_handshake(&mut self) -> Result<HandshakeStatus, SslError> {
        if let Some(e) = self.error {
            return Err(e);
        }
        loop {
            let Some(hs) = self.hs.as_mut() else {
                return Ok(HandshakeStatus::Complete);
            };
            match hs.wait {
                Wait::Ok => {}
                Wait::Flush => {
                    if let Err(e) = self.s3.flush() {
                        return Err(self.fail(e));
                    }
                    self.output.extend(self.s3.take_output());
                }
                wait @ (Wait::ReadMessage | Wait::ReadServerHello) => {
                    // ssl_open_handshake and ssl_handle_open_record: a record that only advances the read
                    // state (a skipped ChangeCipherSpec or warning alert) is retried at once.
                    match self.s3.open_handshake(&self.read_buffer) {
                        Open::Partial(_) => return Ok(HandshakeStatus::WantRead),
                        Open::Discard(n) => {
                            self.read_buffer.drain(..n);
                            continue;
                        }
                        Open::Success(n, ()) => {
                            self.read_buffer.drain(..n);
                        }
                        Open::CloseNotify(n) => {
                            self.read_buffer.drain(..n);
                            return Err(self.fail(SslError::no_alert(Reason::ZeroReturn)));
                        }
                        Open::Error(e) => {
                            let on_client_hello = wait == Wait::ReadServerHello
                                && e.reason == Reason::PeerAlert(SSL_AD_HANDSHAKE_FAILURE);
                            return Err(self.fail(if on_client_hello {
                                SslError::no_alert(Reason::HANDSHAKE_FAILURE_ON_CLIENT_HELLO)
                                    .after(e.reason)
                            } else {
                                e
                            }));
                        }
                    }
                }
                Wait::ReadChangeCipherSpec => {
                    match self.s3.open_change_cipher_spec(&self.read_buffer) {
                        Open::Partial(_) => return Ok(HandshakeStatus::WantRead),
                        Open::Discard(n) => {
                            self.read_buffer.drain(..n);
                            continue;
                        }
                        Open::Success(n, ()) => {
                            self.read_buffer.drain(..n);
                        }
                        Open::CloseNotify(n) => {
                            self.read_buffer.drain(..n);
                            return Err(self.fail(SslError::no_alert(Reason::ZeroReturn)));
                        }
                        Open::Error(e) => return Err(self.fail(e)),
                    }
                }
                Wait::X509Lookup => return Ok(HandshakeStatus::WantClientCertificate),
                Wait::CertificateVerify if hs.cert_verify_result.is_none() => {
                    return Ok(HandshakeStatus::WantCertificateVerify);
                }
                Wait::CertificateVerify => {}
                Wait::EarlyReturn => {
                    hs.wait = Wait::Ok;
                    return Ok(HandshakeStatus::Complete);
                }
            }
            let hs = self.hs.as_mut().expect("checked above");
            hs.wait = Wait::Ok;
            match ssl_client_handshake(&mut self.s3, hs) {
                Ok(Wait::Ok) => {
                    let hs = *self.hs.take().expect("checked above");
                    let has_new_session = hs.has_new_session;
                    self.config = Some(HandshakeConfig::of(hs));
                    if has_new_session {
                        self.ssl_update_cache();
                    }
                    return Ok(HandshakeStatus::Complete);
                }
                Ok(wait) => hs.wait = wait,
                Err(e) => return Err(self.fail(e)),
            }
        }
    }
}

/// ssl_do_post_handshake below TLS 1.3, where the only post-handshake message is an empty HelloRequest (RFC
/// 5246 §7.4.1.1), which asks for a renegotiation.
fn ssl_check_hello_request(msg: &super::s3_both::SslMessage) -> Result<(), SslError> {
    if msg.msg_type != SSL3_MT_HELLO_REQUEST || !msg.body().is_empty() {
        return Err(SslError::alert(
            Reason::BAD_HELLO_REQUEST,
            SSL_AD_DECODE_ERROR,
        ));
    }
    Ok(())
}

/// For tests: SSL_do_handshake with every chain the verifier is asked about answered valid.
#[cfg(test)]
impl Ssl {
    pub(crate) fn do_handshake_trusting(&mut self) -> Result<HandshakeStatus, SslError> {
        loop {
            match self.do_handshake() {
                Ok(HandshakeStatus::WantCertificateVerify) => {
                    self.set_certificate_verify_result(CertVerifyResult::Ok);
                }
                r => return r,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crypto::fipsmodule::digest::EvpMd;
    use crate::crypto::fipsmodule::sha::sha256::sha256;
    use crate::ssl::client_hello::ext;
    use crate::ssl::extensions::{K_NUM_EXTENSIONS, tls_extension_find};
    use crate::ssl::key_share::SslKeyShare;
    use crate::ssl::ssl_aead_ctx::{SslAeadContext, TLS1_3_AES_128_GCM_SHA256};
    use crate::ssl::ssl_config::TLS1_3_VERSION;
    use crate::ssl::ssl_session::{
        SSL_DEFAULT_SESSION_AUTH_TIMEOUT, SSL_DEFAULT_SESSION_PSK_DHE_TIMEOUT,
    };
    use crate::ssl::ssl_transcript::SslTranscript;
    use crate::ssl::tls_record::{
        SSL_AD_DECODE_ERROR, SSL_AD_DECRYPT_ERROR, SSL_AD_ILLEGAL_PARAMETER,
        SSL_AD_UNEXPECTED_MESSAGE, SSL_AD_UNSUPPORTED_EXTENSION,
    };
    use crate::ssl::tls13_both::{handshake_message, server_cert_verify_signature_input};
    use crate::ssl::tls13_enc::{
        CLIENT_HANDSHAKE_TRAFFIC, EXPORTER_MASTER, KeySchedule, SERVER_HANDSHAKE_TRAFFIC,
        traffic_key, verify_data,
    };
    use crate::ssl::tls13_enc::{Direction, tls13_rotate_traffic_key, tls13_set_traffic_key};
    use crate::ssl::{ParsedClientHello, test_vector};
    use crate::test::rsa_private::RsaPrivateKey;

    const MESSAGES: &str = include_str!("testdata/rfc8448_simple_1rtt_messages.txt");
    const RECORDS: &str = include_str!("testdata/rfc8448_simple_1rtt_records.txt");
    const CCS: [u8; 6] = [20, 3, 3, 0, 1, 1];

    /// RFC 8448 §3's x25519 shared secret (its "extract secret handshake" IKM).
    const RFC_SHARED_SECRET: &str =
        "8bd4054fb55b9d63fdfbacf9f04b9f0d35e6d63f537563efd46272900f89492d";

    fn hex(s: &str) -> Vec<u8> {
        (0..s.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
            .collect()
    }

    fn rfc(name: &str) -> Vec<u8> {
        test_vector(MESSAGES, name)
    }

    fn record(content_type: u8, version: u16, payload: &[u8]) -> Vec<u8> {
        let mut r = vec![content_type];
        r.extend(version.to_be_bytes());
        r.extend((payload.len() as u16).to_be_bytes());
        r.extend(payload);
        r
    }

    fn rng() -> Box<dyn CryptoRng + Send> {
        Box::new(rand_core::UnwrapErr(getrandom::SysRng))
    }

    /// RFC 8448 §3's ClientHello as this client's first hello, with the RFC's x25519 private key.
    fn rfc_hello() -> ClientHello {
        let message = rfc("client_hello");
        let mut extensions_sent = 0;
        for (t, _) in ParsedClientHello::new(&message).extensions {
            if let Some(i) = tls_extension_find(t) {
                extensions_sent |= 1 << i;
            }
        }
        let key: [u8; 32] = rfc("client_private_key").try_into().unwrap();
        let mut extension_permutation = [0u8; K_NUM_EXTENSIONS];
        for (i, p) in extension_permutation.iter_mut().enumerate() {
            *p = i as u8;
        }
        ClientHello {
            client_random: message[6..38].try_into().unwrap(),
            message,
            session_id: vec![],
            key_shares: vec![SslKeyShare::X25519(key)],
            key_share_bytes: vec![],
            grease_seed: [0; 8],
            extension_permutation,
            ech_outer: None,
            extensions_sent,
            previous_client_finished: vec![],
            session: None,
            pre_shared_keys: vec![],
        }
    }

    fn connect(hello: ClientHello) -> Ssl {
        Ssl::connect_with_hello(
            "server",
            SslContextConfig::chrome(),
            SslConfig::https(),
            Platform { aes_hardware: true },
            hello,
            rng(),
            crate::ssl::test_clock(),
        )
    }

    /// RFC 8448 §2's server RSA key.
    fn server_key() -> RsaPrivateKey {
        RsaPrivateKey::new(
            &rfc("server_rsa_modulus"),
            &rfc("server_rsa_public_exponent"),
            &rfc("server_rsa_private_exponent"),
        )
    }

    fn seal(secret: &[u8], inner: &[u8]) -> Vec<u8> {
        let (key, iv) = traffic_key(EvpMd::Sha256, secret, 16);
        let mut aead = SslAeadContext::tls13(TLS1_3_AES_128_GCM_SHA256, &key, &iv);
        let header = [23, 3, 3, 0, 0];
        let mut header = header;
        header[3..].copy_from_slice(&((inner.len() + 16) as u16).to_be_bytes());
        let mut out = header.to_vec();
        out.extend(aead.seal(&header, inner).unwrap());
        out
    }

    /// The server's encrypted flight after ServerHello, for a transcript through ServerHello and the shared
    /// secret: `ee`, RFC 8448's Certificate, a CertificateVerify by its RSA key and the server's Finished,
    /// in one record. Returns that record, the client's expected second flight after `client_messages`, and
    /// the exporter secret.
    struct Flight {
        server_record: Vec<u8>,
        client_record: Vec<u8>,
        exporter: Vec<u8>,
    }

    /// A server mistake a flight carries.
    #[derive(Clone, Copy, PartialEq)]
    enum Tamper {
        None,
        Signature,
        Finished,
        /// The Certificate as an RFC 8879 CompressedCertificate of this algorithm and declared length delta.
        Compressed(u16, i32),
    }

    /// A Brotli stream (RFC 7932) holding `data` in one uncompressed meta-block: a 16-bit window (WBITS 0),
    /// ISLAST 0, four MLEN nibbles, ISUNCOMPRESSED 1 and padding to the byte, the data, then an empty last
    /// meta-block (ISLAST 1, ISLASTEMPTY 1).
    fn brotli_stored(data: &[u8]) -> Vec<u8> {
        assert!(!data.is_empty() && data.len() <= 1 << 16);
        let header = (((data.len() - 1) as u32) << 4) | (1 << 20);
        let mut out = header.to_le_bytes()[..3].to_vec();
        out.extend(data);
        out.push(0x03);
        out
    }

    fn server_flight(t: SslTranscript, shared: &[u8], ee: &[u8], client_messages: &[u8]) -> Flight {
        tampered_flight(t, shared, ee, client_messages, Tamper::None)
    }

    fn tampered_flight(
        mut t: SslTranscript,
        shared: &[u8],
        ee: &[u8],
        client_messages: &[u8],
        tamper: Tamper,
    ) -> Flight {
        let mut ks = KeySchedule::new(EvpMd::Sha256, None);
        ks.advance(shared);
        let hash = t.get_hash();
        let (client_hs, server_hs) = (
            ks.derive_secret(CLIENT_HANDSHAKE_TRAFFIC, &hash),
            ks.derive_secret(SERVER_HANDSHAKE_TRAFFIC, &hash),
        );
        let mut certificate = rfc("certificate");
        if let Tamper::Compressed(alg, delta) = tamper {
            let body = certificate[4..].to_vec();
            certificate = handshake_message(25, |c| {
                c.add_u16(alg);
                let len = (body.len() as i32 + delta) as u32;
                c.add_bytes(&len.to_be_bytes()[1..]);
                c.add_u24_length_prefixed(|c| c.add_bytes(&brotli_stored(&body)))
                    .unwrap();
            });
        }
        t.update(ee);
        t.update(&certificate);
        let hashed = EvpMd::Sha256.digest(&server_cert_verify_signature_input(&t.get_hash()));
        let mut signature = server_key().sign_pss(EvpMd::Sha256, &hashed);
        if tamper == Tamper::Signature {
            signature[9] ^= 1;
        }
        let cv = handshake_message(15, |c| {
            c.add_u16(0x0804);
            c.add_u16_length_prefixed(|c| c.add_bytes(&signature))
                .unwrap();
        });
        t.update(&cv);
        let mut verify = verify_data(EvpMd::Sha256, &server_hs, &t.get_hash());
        if tamper == Tamper::Finished {
            verify[31] ^= 1;
        }
        let fin = handshake_message(20, |c| c.add_bytes(&verify));
        t.update(&fin);
        let server_finished_hash = t.get_hash();
        ks.advance_to_master();
        let exporter = ks.derive_secret(EXPORTER_MASTER, &server_finished_hash);
        t.update(client_messages);
        let client_fin = handshake_message(20, |c| {
            c.add_bytes(&verify_data(EvpMd::Sha256, &client_hs, &t.get_hash()))
        });
        let inner = [ee, &certificate, &cv, &fin, &[22]].concat();
        let client_inner = [client_messages, &client_fin, &[22]].concat();
        Flight {
            server_record: seal(&server_hs, &inner),
            client_record: seal(&client_hs, &client_inner),
            exporter,
        }
    }

    fn server_hello_record() -> Vec<u8> {
        record(22, 0x0303, &rfc("server_hello"))
    }

    /// RFC 8448 §3's own flight, byte for byte: the ServerHello is taken and its handshake keys open the
    /// server's encrypted record, whose EncryptedExtensions carries record_size_limit (RFC 8449), an extension
    /// BoringSSL's kExtensions has no entry for. The client refuses it as Chrome does, with unsupported_extension
    /// under its handshake key, after the ChangeCipherSpec queued for its next flight.
    #[test]
    fn rfc8448_refuses_record_size_limit() {
        let mut ssl = connect(rfc_hello());
        assert_eq!(ssl.do_handshake_trusting(), Ok(HandshakeStatus::WantRead));
        assert_eq!(ssl.take_output(), record(22, 0x0301, &rfc("client_hello")));
        ssl.provide_input(&server_hello_record());
        ssl.provide_input(&test_vector(RECORDS, "server_handshake_record"));
        let refused = Err(SslError::alert(
            Reason::UNEXPECTED_EXTENSION,
            SSL_AD_UNSUPPORTED_EXTENSION,
        ));
        assert_eq!(ssl.do_handshake_trusting(), refused);
        assert_eq!(ssl.do_handshake_trusting(), refused, "the error is sticky");
        let out = ssl.take_output();
        assert_eq!(out[..6], CCS);
        // RFC 8448 §3's client_handshake_traffic_secret.
        let secret = hex("b3eddb126e067f35a780b3abf45e2d8f3b1a950738f52e9600746a0e27a55a21");
        let (key, iv) = traffic_key(EvpMd::Sha256, &secret, 16);
        let mut aead = SslAeadContext::tls13(TLS1_3_AES_128_GCM_SHA256, &key, &iv);
        let alert = &out[6..];
        assert_eq!(alert.len(), 5 + 3 + 16);
        assert_eq!(
            aead.open(alert[..5].try_into().unwrap(), &alert[5..])
                .unwrap(),
            [2, 110, 21]
        );
    }

    /// RFC 8448 §3's flight with record_size_limit removed from EncryptedExtensions, so the CertificateVerify
    /// is re-signed with §2's RSA key and the Finished recomputed: the client completes, its second flight is
    /// the queued ChangeCipherSpec and its Finished, and the transcript through ServerHello hashes to the RFC's.
    #[test]
    fn rfc8448_flight_without_record_size_limit() {
        let mut t = SslTranscript::new();
        t.update(&rfc("client_hello"));
        t.init_hash(EvpMd::Sha256);
        t.update(&rfc("server_hello"));
        assert_eq!(
            t.get_hash(),
            hex("860c06edc07858ee8e78f0e7428c58edd6b43f2ca3e6e95f02ed063cf0e1cad8")
        );
        // supported_groups and the empty server_name stay; record_size_limit (00 1c 00 02 40 01) goes.
        let ee = rfc("encrypted_extensions");
        let exts = [&ee[6..6 + 24], &ee[6 + 30..]].concat();
        let ee = handshake_message(8, |c| c.add_u16_length_prefixed(|c| c.add_bytes(&exts)));
        let shared = hex(RFC_SHARED_SECRET);
        let flight = server_flight(t, &shared, &ee, &[]);

        let mut ssl = connect(rfc_hello());
        assert_eq!(ssl.do_handshake_trusting(), Ok(HandshakeStatus::WantRead));
        ssl.take_output();
        ssl.provide_input(&server_hello_record());
        assert_eq!(ssl.do_handshake_trusting(), Ok(HandshakeStatus::WantRead));
        ssl.provide_input(&flight.server_record);
        assert_eq!(ssl.do_handshake_trusting(), Ok(HandshakeStatus::Complete));
        assert_eq!(
            ssl.take_output(),
            [&CCS[..], &flight.client_record].concat()
        );
        assert_eq!(ssl.s3.exporter_secret, flight.exporter);
        let session = ssl.session().unwrap();
        assert_eq!(
            (
                session.cipher,
                session.group_id,
                session.peer_signature_algorithm
            ),
            (0x1301, 29, 0x0804)
        );
        assert_eq!(session.certs.len(), 1);
        assert!(ssl.alpn_selected().is_empty());
        assert_eq!(ssl.do_handshake_trusting(), Ok(HandshakeStatus::Complete));
    }

    /// A signature or Finished that does not verify is decrypt_error; a message out of order is
    /// unexpected_message.
    #[test]
    fn tampered_flights() {
        let mut t = SslTranscript::new();
        t.update(&rfc("client_hello"));
        t.init_hash(EvpMd::Sha256);
        t.update(&rfc("server_hello"));
        let shared = hex(RFC_SHARED_SECRET);
        let ee = handshake_message(8, |c| c.add_u16_length_prefixed(|_| {}));
        for (tamper, reason) in [
            (Tamper::Signature, Reason::BAD_SIGNATURE),
            (Tamper::Finished, Reason::DIGEST_CHECK_FAILED),
        ] {
            let flight = tampered_flight(t.clone(), &shared, &ee, &[], tamper);
            let mut ssl = connect(rfc_hello());
            ssl.do_handshake_trusting().unwrap();
            ssl.provide_input(&server_hello_record());
            ssl.provide_input(&flight.server_record);
            assert_eq!(
                ssl.do_handshake_trusting(),
                Err(SslError::alert(reason, SSL_AD_DECRYPT_ERROR))
            );
        }
        // An unexpected message where EncryptedExtensions belongs.
        let flight = server_flight(t, &shared, &handshake_message(11, |_| {}), &[]);
        let mut ssl = connect(rfc_hello());
        ssl.do_handshake_trusting().unwrap();
        ssl.provide_input(&server_hello_record());
        ssl.provide_input(&flight.server_record);
        assert_eq!(
            ssl.do_handshake_trusting(),
            Err(SslError::alert(
                Reason::UNEXPECTED_MESSAGE,
                SSL_AD_UNEXPECTED_MESSAGE
            ))
        );
    }

    /// RFC 8879: a brotli CompressedCertificate is decompressed to exactly its declared length and enters the
    /// transcript as sent; another algorithm, or a declared length the stream does not fill, is refused.
    #[test]
    fn compressed_certificate() {
        let mut t = SslTranscript::new();
        t.update(&rfc("client_hello"));
        t.init_hash(EvpMd::Sha256);
        t.update(&rfc("server_hello"));
        let shared = hex(RFC_SHARED_SECRET);
        let ee = handshake_message(8, |c| c.add_u16_length_prefixed(|_| {}));
        let run = |tamper| {
            let flight = tampered_flight(t.clone(), &shared, &ee, &[], tamper);
            let mut ssl = connect(rfc_hello());
            ssl.do_handshake_trusting().unwrap();
            ssl.take_output();
            ssl.provide_input(&server_hello_record());
            ssl.provide_input(&flight.server_record);
            ssl.do_handshake_trusting()
                .map(|s| (s, ssl.take_output()[6..] == flight.client_record))
        };
        assert_eq!(
            run(Tamper::Compressed(2, 0)),
            Ok((HandshakeStatus::Complete, true))
        );
        assert_eq!(
            run(Tamper::Compressed(1, 0)),
            Err(SslError::alert(
                Reason::UNKNOWN_CERT_COMPRESSION_ALG,
                SSL_AD_ILLEGAL_PARAMETER
            ))
        );
        for delta in [-1, 1] {
            assert_eq!(
                run(Tamper::Compressed(2, delta)),
                Err(SslError::alert(
                    Reason::CERT_DECOMPRESSION_FAILED,
                    SSL_AD_DECODE_ERROR
                ))
            );
        }
    }

    /// A server that chooses a suite the client did not offer.
    #[test]
    fn wrong_cipher() {
        let mut sh = rfc("server_hello");
        sh[4 + 2 + 32 + 1] = 0x13;
        sh[4 + 2 + 32 + 2] = 0x04;
        let mut ssl = connect(rfc_hello());
        ssl.do_handshake_trusting().unwrap();
        ssl.provide_input(&record(22, 0x0303, &sh));
        assert_eq!(
            ssl.do_handshake_trusting(),
            Err(SslError::alert(
                Reason::WRONG_CIPHER_RETURNED,
                SSL_AD_ILLEGAL_PARAMETER
            ))
        );
    }

    /// Chrome's own hello through a HelloRetryRequest for P-256 with a cookie: the second ClientHello keeps the
    /// random, session ID and extension order, shares only P-256 with no GREASE share, and echoes the cookie;
    /// then ALPN h2 and ALPS are negotiated, so the client's second flight carries its EncryptedExtensions.
    fn connect_to(host: &str) -> Result<Ssl, SslError> {
        Ssl::connect(
            host,
            SslContextConfig::chrome(),
            SslConfig::https(),
            Platform { aes_hardware: true },
            rng(),
            crate::ssl::test_clock(),
        )
    }

    /// SSL_set_tlsext_host_name's bound: a server name of 255 bytes is sent, one of 256 or an empty one is
    /// refused with no alert before any hello is built, and an IP literal sets no server name.
    #[test]
    fn connect_refuses_a_server_name_over_255_bytes() {
        let refused = Some(SslError::no_alert(Reason::SSL3_EXT_INVALID_SERVERNAME));
        let mut ssl = connect_to(&"a".repeat(255)).expect("255 bytes is the limit");
        assert_eq!(ssl.do_handshake_trusting(), Ok(HandshakeStatus::WantRead));
        let hello = ssl.take_output();
        assert!(hello.windows(255).any(|w| w == "a".repeat(255).as_bytes()));
        assert_eq!(connect_to(&"a".repeat(256)).err(), refused);
        assert_eq!(connect_to(&"a".repeat(1 << 16)).err(), refused);
        assert_eq!(connect_to("").err(), refused);
        assert!(connect_to("127.0.0.1").is_ok());
        assert!(connect_to("::1").is_ok());
    }

    #[test]
    fn hello_retry_request_and_alps() {
        let mut ssl = Ssl::connect(
            "hrr.test",
            SslContextConfig::chrome(),
            SslConfig::https(),
            Platform { aes_hardware: true },
            rng(),
            crate::ssl::test_clock(),
        )
        .expect("the test's hello fits");
        assert_eq!(ssl.do_handshake_trusting(), Ok(HandshakeStatus::WantRead));
        let ch1 = ssl.take_output()[5..].to_vec();
        let session_id = ch1[4 + 2 + 32 + 1..4 + 2 + 32 + 1 + 32].to_vec();
        let hrr = handshake_message(2, |c| {
            c.add_u16(0x0303);
            c.add_bytes(&crate::ssl::handshake_client::K_HELLO_RETRY_REQUEST);
            c.add_u8_length_prefixed(|c| c.add_bytes(&session_id))
                .unwrap();
            c.add_u16(0x1301);
            c.add_u8(0);
            c.add_u16_length_prefixed(|c| {
                c.add_u16(ext::SUPPORTED_VERSIONS);
                c.add_u16_length_prefixed(|c| c.add_u16(0x0304)).unwrap();
                c.add_u16(ext::KEY_SHARE);
                c.add_u16_length_prefixed(|c| c.add_u16(23)).unwrap();
                c.add_u16(ext::COOKIE);
                c.add_u16_length_prefixed(|c| c.add_u16_length_prefixed(|c| c.add_bytes(b"abc")))
                    .unwrap();
            })
            .unwrap();
        });
        ssl.provide_input(&record(22, 0x0303, &hrr));
        assert_eq!(ssl.do_handshake_trusting(), Ok(HandshakeStatus::WantRead));
        let out = ssl.take_output();
        assert_eq!(out[..6], CCS);
        let ch2 = out[6 + 5..].to_vec();
        assert_eq!(out.len(), 6 + 5 + ch2.len());
        assert_eq!(ch1[4..4 + 2 + 32 + 1 + 32], ch2[4..4 + 2 + 32 + 1 + 32]);
        let (e1, e2) = (
            ParsedClientHello::new(&ch1).extensions,
            ParsedClientHello::new(&ch2).extensions,
        );
        let types = |e: &[(u16, Vec<u8>)]| {
            e.iter()
                .map(|x| x.0)
                .filter(|&t| t != ext::COOKIE)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            types(&e1),
            types(&e2),
            "the same extensions in the same order, and the cookie"
        );
        let body = |e: &[(u16, Vec<u8>)], t| e.iter().find(|x| x.0 == t).map(|x| x.1.clone());
        assert_eq!(body(&e2, ext::COOKIE).unwrap(), b"\x00\x03abc");
        assert_eq!(
            body(&e1, ext::ENCRYPTED_CLIENT_HELLO),
            body(&e2, ext::ENCRYPTED_CLIENT_HELLO)
        );
        let ks = body(&e2, ext::KEY_SHARE).unwrap();
        assert_eq!(
            ks[..6],
            [0, 69, 0, 23, 0, 65],
            "one P-256 share, no GREASE share"
        );
        let client_point = p256::PublicKey::from_sec1_bytes(&ks[6..]).unwrap();

        use elliptic_curve::Generate;
        let server =
            p256::NonZeroScalar::generate_from_rng(&mut rand_core::UnwrapErr(getrandom::SysRng));
        let shared = p256::ecdh::diffie_hellman(server, client_point.as_affine());
        use elliptic_curve::sec1::ToSec1Point;
        let server_point = p256::PublicKey::from_secret_scalar(&server).to_sec1_point(false);
        let sh = handshake_message(2, |c| {
            c.add_u16(0x0303);
            c.add_bytes(&[7; 32]);
            c.add_u8_length_prefixed(|c| c.add_bytes(&session_id))
                .unwrap();
            c.add_u16(0x1301);
            c.add_u8(0);
            c.add_u16_length_prefixed(|c| {
                c.add_u16(ext::KEY_SHARE);
                c.add_u16_length_prefixed(|c| {
                    c.add_u16(23);
                    c.add_u16_length_prefixed(|c| c.add_bytes(server_point.as_bytes()))
                        .unwrap();
                })
                .unwrap();
                c.add_u16(ext::SUPPORTED_VERSIONS);
                c.add_u16_length_prefixed(|c| c.add_u16(0x0304)).unwrap();
            })
            .unwrap();
        });
        let mut t = SslTranscript::new();
        t.update(&ch1);
        t.init_hash(EvpMd::Sha256);
        t.update_for_hello_retry_request();
        t.update(&hrr);
        t.update(&ch2);
        t.update(&sh);
        let ee = handshake_message(8, |c| {
            c.add_u16_length_prefixed(|c| {
                c.add_u16(ext::ALPN);
                c.add_u16_length_prefixed(|c| {
                    c.add_u16_length_prefixed(|c| c.add_u8_length_prefixed(|c| c.add_bytes(b"h2")))
                })
                .unwrap();
                c.add_u16(ext::APPLICATION_SETTINGS);
                c.add_u16_length_prefixed(|c| c.add_bytes(b"server settings"))
                    .unwrap();
            })
        });
        let client_ee = handshake_message(8, |c| {
            c.add_u16_length_prefixed(|c| {
                c.add_u16(ext::APPLICATION_SETTINGS);
                c.add_u16_length_prefixed(|_| {}).unwrap();
            })
        });
        let flight = server_flight(t, &shared.raw_secret_bytes()[..], &ee, &client_ee);
        ssl.provide_input(&record(22, 0x0303, &sh));
        ssl.provide_input(&flight.server_record);
        assert_eq!(ssl.do_handshake_trusting(), Ok(HandshakeStatus::Complete));
        assert_eq!(
            ssl.take_output(),
            flight.client_record,
            "no second ChangeCipherSpec"
        );
        assert_eq!(ssl.alpn_selected(), b"h2");
        let session = ssl.session().unwrap();
        assert_eq!(session.group_id, 23);
        assert_eq!(session.peer_application_settings, b"server settings");
        assert!(ssl.s3.used_hello_retry_request);
    }

    /// A second HelloRetryRequest, and a retry for a group the first hello already shared.
    #[test]
    fn hello_retry_request_refusals() {
        let run = |group: u16, second: bool| {
            let mut ssl = Ssl::connect(
                "hrr.test",
                SslContextConfig::chrome(),
                SslConfig::https(),
                Platform { aes_hardware: true },
                rng(),
                crate::ssl::test_clock(),
            )
            .expect("the test's hello fits");
            ssl.do_handshake_trusting().unwrap();
            let ch1 = ssl.take_output()[5..].to_vec();
            let session_id = ch1[4 + 2 + 32 + 1..4 + 2 + 32 + 1 + 32].to_vec();
            let hrr = handshake_message(2, |c| {
                c.add_u16(0x0303);
                c.add_bytes(&crate::ssl::handshake_client::K_HELLO_RETRY_REQUEST);
                c.add_u8_length_prefixed(|c| c.add_bytes(&session_id))
                    .unwrap();
                c.add_u16(0x1301);
                c.add_u8(0);
                c.add_u16_length_prefixed(|c| {
                    c.add_u16(ext::SUPPORTED_VERSIONS);
                    c.add_u16_length_prefixed(|c| c.add_u16(0x0304)).unwrap();
                    c.add_u16(ext::KEY_SHARE);
                    c.add_u16_length_prefixed(|c| c.add_u16(group)).unwrap();
                })
                .unwrap();
            });
            ssl.provide_input(&record(22, 0x0303, &hrr));
            if second {
                ssl.do_handshake_trusting().unwrap();
                ssl.provide_input(&record(22, 0x0303, &hrr));
            }
            ssl.do_handshake_trusting()
        };
        assert_eq!(
            run(29, false),
            Err(SslError::alert(
                Reason::WRONG_CURVE,
                SSL_AD_ILLEGAL_PARAMETER
            ))
        );
        assert_eq!(
            run(25, false),
            Err(SslError::alert(
                Reason::WRONG_CURVE,
                SSL_AD_ILLEGAL_PARAMETER
            ))
        );
        assert_eq!(
            run(24, true),
            Err(SslError::alert(
                Reason::UNEXPECTED_MESSAGE,
                SSL_AD_UNEXPECTED_MESSAGE
            ))
        );
    }

    /// A connection in RFC 8448 §3's state after its handshake: TLS 1.3 with TLS_AES_128_GCM_SHA256, the RFC's
    /// application traffic secrets and resumption master secret.
    fn rfc_established() -> Ssl {
        let mut ssl = connect(rfc_hello());
        ssl.s3.set_version(TLS1_3_VERSION);
        ssl.s3.established_session = Some(SslSession {
            ssl_version: TLS1_3_VERSION,
            cipher: TLS1_3_AES_128_GCM_SHA256,
            secret: rfc("resumption_master_secret"),
            timeout: SSL_DEFAULT_SESSION_PSK_DHE_TIMEOUT,
            auth_timeout: SSL_DEFAULT_SESSION_AUTH_TIMEOUT,
            ..SslSession::default()
        });
        let cipher = TLS1_3_AES_128_GCM_SHA256;
        tls13_set_traffic_key(
            &mut ssl.s3,
            Direction::Seal,
            cipher,
            &rfc("client_application_traffic_secret"),
        )
        .unwrap();
        tls13_set_traffic_key(
            &mut ssl.s3,
            Direction::Open,
            cipher,
            &rfc("server_application_traffic_secret"),
        )
        .unwrap();
        ssl.s3.on_handshake_complete();
        ssl.config = Some(HandshakeConfig::of(*ssl.hs.take().unwrap()));
        ssl
    }

    /// RFC 8448 §3 after the handshake, byte for byte: the server's NewSessionTicket becomes a session whose PSK
    /// is the RFC's, its lifetime capped at the ticket's 30 seconds and its max_early_data 1024; the server's
    /// application data reads as the RFC's payload and its close_notify ends the reads; the client's payload
    /// writes as the RFC's record and its close_notify as the RFC's alert record.
    #[test]
    fn rfc8448_application_data_and_ticket() {
        let mut ssl = rfc_established();
        for name in [
            "server_ticket_record",
            "server_application_record",
            "server_alert_record",
        ] {
            ssl.provide_input(&test_vector(RECORDS, name));
        }
        assert_eq!(
            ssl.read(),
            Ok(ReadStatus::Data(test_vector(
                RECORDS,
                "server_application_payload"
            )))
        );
        let sessions = ssl.take_new_sessions();
        assert_eq!(sessions.len(), 1);
        let session = &sessions[0];
        assert_eq!(session.secret, rfc("ticket_psk"));
        let nst = rfc("new_session_ticket");
        assert_eq!(
            session.ticket,
            nst[4 + 4 + 4 + 1 + 2 + 2..4 + 4 + 4 + 1 + 2 + 2 + 0xb2]
        );
        assert_eq!(
            (
                session.timeout,
                session.ticket_age_add,
                session.ticket_max_early_data
            ),
            (30, 0xfad6aac5, 1024)
        );
        assert_eq!(session.session_id, sha256(&session.ticket).to_vec());
        assert_eq!(ssl.read(), Ok(ReadStatus::CloseNotify));
        ssl.write(&rfc("client_application_payload")).unwrap();
        assert_eq!(ssl.take_output(), rfc("client_application_record"));
        ssl.shutdown();
        assert_eq!(ssl.take_output(), rfc("client_alert_record"));
    }

    /// RFC 8446 §4.6.3: a KeyUpdate that requests one advances the read key, and the client's answer goes out
    /// under the old write key before its next data under the new one; 33 updates without data end the
    /// connection; any other post-handshake message is unexpected.
    #[test]
    fn key_update() {
        let cipher = TLS1_3_AES_128_GCM_SHA256;
        let mut server = Ssl3State::new();
        server.set_version(TLS1_3_VERSION);
        server.established_session = Some(SslSession {
            cipher,
            ..SslSession::default()
        });
        tls13_set_traffic_key(
            &mut server,
            Direction::Seal,
            cipher,
            &rfc("server_application_traffic_secret"),
        )
        .unwrap();
        tls13_set_traffic_key(
            &mut server,
            Direction::Open,
            cipher,
            &rfc("client_application_traffic_secret"),
        )
        .unwrap();
        server.on_handshake_complete();

        let mut ssl = rfc_established();
        server.add_message(&[24, 0, 0, 1, 1]).unwrap();
        tls13_rotate_traffic_key(&mut server, Direction::Seal).unwrap();
        server.write_app_data(b"after").unwrap();
        ssl.provide_input(&server.take_output());
        assert_eq!(ssl.read(), Ok(ReadStatus::Data(b"after".to_vec())));
        assert!(
            ssl.take_output().is_empty(),
            "the answer waits for the next write"
        );
        ssl.write(b"reply").unwrap();
        let out = ssl.take_output();
        let Open::Success(n, ()) = server.open_handshake(&out) else {
            panic!()
        };
        assert_eq!(
            server.get_message().map(|m| m.raw),
            Some(vec![24, 0, 0, 1, 0])
        );
        server.next_message();
        tls13_rotate_traffic_key(&mut server, Direction::Open).unwrap();
        assert_eq!(
            server.open_app_data(&out[n..]),
            Open::Success(out.len() - n, b"reply".to_vec())
        );

        let mut ssl = rfc_established();
        let mut server = Ssl3State::new();
        server.set_version(TLS1_3_VERSION);
        server.established_session = Some(SslSession {
            cipher,
            ..SslSession::default()
        });
        tls13_set_traffic_key(
            &mut server,
            Direction::Seal,
            cipher,
            &rfc("server_application_traffic_secret"),
        )
        .unwrap();
        server.on_handshake_complete();
        for _ in 0..33 {
            server.add_message(&[24, 0, 0, 1, 0]).unwrap();
            tls13_rotate_traffic_key(&mut server, Direction::Seal).unwrap();
        }
        ssl.provide_input(&server.take_output());
        assert_eq!(
            ssl.read(),
            Err(SslError::alert(
                Reason::TOO_MANY_KEY_UPDATES,
                SSL_AD_UNEXPECTED_MESSAGE
            ))
        );

        let mut ssl = rfc_established();
        let mut server = Ssl3State::new();
        server.set_version(TLS1_3_VERSION);
        tls13_set_traffic_key(
            &mut server,
            Direction::Seal,
            cipher,
            &rfc("server_application_traffic_secret"),
        )
        .unwrap();
        server.on_handshake_complete();
        server.add_message(&[13, 0, 0, 0]).unwrap();
        server.flush().unwrap();
        ssl.provide_input(&server.take_output());
        assert_eq!(
            ssl.read(),
            Err(SslError::alert(
                Reason::UNEXPECTED_MESSAGE,
                SSL_AD_UNEXPECTED_MESSAGE
            ))
        );
    }
}
