//! SSL_SESSION (BoringSSL's ssl/ssl_session.cc): what a handshake established, for the connection and for
//! resumption. A session that outlives its connection is the zone's state, carried by the send that may offer it.

/// The fields of SSL_SESSION a client's handshake fills.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SslSession {
    pub ssl_version: u16,
    /// The negotiated cipher suite's value.
    pub cipher: u16,
    /// The key exchange group (RFC 8446 §4.2.7).
    pub group_id: u16,
    /// The server's certificate chain as sent, leaf first (CRYPTO_BUFFERs, never parsed beyond the leaf's key).
    pub certs: Vec<Vec<u8>>,
    /// The leaf's stapled OCSP response and SignedCertificateTimestampList (RFC 6962 §3.3), as sent.
    pub ocsp_response: Option<Vec<u8>>,
    pub signed_cert_timestamp_list: Option<Vec<u8>>,
    /// The algorithm of the server's CertificateVerify or ServerKeyExchange signature.
    pub peer_signature_algorithm: u16,
    /// The ALPN protocol negotiated with this session (early_alpn).
    pub early_alpn: Vec<u8>,
    /// ALPS (draft-vvv-tls-alps): whether it was negotiated, and each side's settings.
    pub has_application_settings: bool,
    pub local_application_settings: Vec<u8>,
    pub peer_application_settings: Vec<u8>,
    /// TLS 1.3's resumption_master_secret (RFC 8446 §7.1); in a session made from a ticket, the ticket's PSK
    /// derived from it (§4.6.1).
    pub secret: Vec<u8>,
    /// The clock read (ssl_ctx_get_current_time, in seconds) the timeouts count from: when the session was made,
    /// or last rebased.
    pub time: u64,
    /// How long, in seconds from `time`, the session may be offered, and may authenticate the server (timeout,
    /// auth_timeout).
    pub timeout: u32,
    pub auth_timeout: u32,
    /// The NewSessionTicket's ticket, obfuscated_ticket_age addend, max_early_data_size and tls_flags'
    /// resumption-across-names bit (RFC 8446 §4.6.1), and the session ID OpenSSL's convention fills from it.
    pub ticket: Vec<u8>,
    pub ticket_age_add: u32,
    pub ticket_max_early_data: u32,
    pub is_resumable_across_names: bool,
    pub session_id: Vec<u8>,
    /// TLS 1.2: the master secret was derived over the session hash (RFC 7627), and the NewSessionTicket's
    /// lifetime hint in seconds (RFC 5077 §3.3).
    pub extended_master_secret: bool,
    pub ticket_lifetime_hint: u32,
    /// The NewSessionTicket set `ticket_age_add` (a TLS 1.3 ticket's session).
    pub ticket_age_add_valid: bool,
    /// The fields a client's handshake leaves at these values, which a decoded session may hold otherwise
    /// (ssl_session_asn1.rs): the session ID context (empty, as Chrome sets none), the verification result
    /// (X509_V_OK once the certificate verified), a PSK identity, a client certificate's SHA-256 held in place
    /// of the certificate, Channel ID's original handshake hash, the server side, QUIC with its early data
    /// context, and the peer's credential type (TLSEXT_cert_type_x509, RFC 7250 §3's 0).
    pub sid_ctx: Vec<u8>,
    pub verify_result: i64,
    pub psk_identity: Option<Vec<u8>>,
    pub peer_sha256: Option<[u8; 32]>,
    pub original_handshake_hash: Vec<u8>,
    pub is_server: bool,
    pub is_quic: bool,
    pub quic_early_data_context: Vec<u8>,
    pub peer_cert_type: u8,
}

/// SSLSessionType: how a session would be offered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SslSessionType {
    NotResumable,
    /// TLS 1.2 by its session ID (RFC 5246 §7.4.1.2).
    Id,
    /// TLS 1.2 by a ticket in session_ticket (RFC 5077 §3.1).
    Ticket,
    /// TLS 1.3 by a PSK identity (RFC 8446 §4.2.11).
    PreSharedKey,
}

impl SslSession {
    /// ssl_session_get_type for a session the zone hands in, which it marks resumable by handing it.
    pub fn session_type(&self) -> SslSessionType {
        if self.ssl_version >= super::ssl_config::TLS1_3_VERSION {
            if self.ticket.is_empty() {
                SslSessionType::NotResumable
            } else {
                SslSessionType::PreSharedKey
            }
        } else if !self.ticket.is_empty() {
            SslSessionType::Ticket
        } else if !self.session_id.is_empty() {
            SslSessionType::Id
        } else {
            SslSessionType::NotResumable
        }
    }

    /// SSL_SESSION_is_resumable for an established session: one the server can find again, by its session ID
    /// or by a ticket.
    pub fn is_resumable(&self) -> bool {
        !self.session_id.is_empty() || !self.ticket.is_empty()
    }

    /// SSL_SESSION_should_be_single_use: a TLS 1.3 session, whose ticket a client offers on one connection only
    /// (RFC 8446 §C.4 Client Tracking Prevention).
    pub fn should_be_single_use(&self) -> bool {
        self.ssl_version >= super::ssl_config::TLS1_3_VERSION
    }
}

/// ssl_session_rebase_time: `time` moves to `now` and the timeouts shrink by the time elapsed, clamped at zero;
/// a session from the future (the clock went back) is marked expired.
pub fn ssl_session_rebase_time(session: &mut SslSession, now: u64) {
    if session.time > now {
        session.time = now;
        session.timeout = 0;
        session.auth_timeout = 0;
        return;
    }
    let delta = now - session.time;
    session.time = now;
    let shrink = |t: u32| u32::try_from(u64::from(t).saturating_sub(delta)).expect("at most t");
    session.timeout = shrink(session.timeout);
    session.auth_timeout = shrink(session.auth_timeout);
}

/// ssl_session_renew_timeout: rebased to `now`, the session may be offered for `timeout` more seconds, never
/// past its authentication timeout, and never for less than it already could.
pub fn ssl_session_renew_timeout(session: &mut SslSession, now: u64, timeout: u32) {
    ssl_session_rebase_time(session, now);
    if session.timeout > timeout {
        return;
    }
    session.timeout = timeout.min(session.auth_timeout);
}

/// ssl_session_is_time_valid: the session's timeout has not elapsed at `now`, and it is not from the future.
pub fn ssl_session_is_time_valid(session: &SslSession, now: u64) -> bool {
    now >= session.time && u64::from(session.timeout) > now - session.time
}

/// SSL_DEFAULT_SESSION_PSK_DHE_TIMEOUT and SSL_DEFAULT_SESSION_AUTH_TIMEOUT, which Chrome leaves at their
/// defaults: a TLS 1.3 session resumes for two days and authenticates for seven.
pub const SSL_DEFAULT_SESSION_PSK_DHE_TIMEOUT: u32 = 2 * 24 * 60 * 60;
pub const SSL_DEFAULT_SESSION_AUTH_TIMEOUT: u32 = 7 * 24 * 60 * 60;

/// The session_timeout Chrome sets with SSL_CTX_set_timeout (net/socket/ssl_client_socket_impl.cc's
/// SSLContext): a TLS 1.2 session, which mixes in no new key material on resumption, resumes and
/// authenticates for one hour.
pub const CHROME_SESSION_TIMEOUT: u32 = 60 * 60;
