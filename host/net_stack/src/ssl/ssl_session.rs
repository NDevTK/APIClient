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
    /// How long, in seconds from when the zone stored it, the session may be offered, and may authenticate
    /// the server (timeout, auth_timeout). The time a session was made is a clock read, so the zone stamps it.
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
}

/// SSL_DEFAULT_SESSION_PSK_DHE_TIMEOUT and SSL_DEFAULT_SESSION_AUTH_TIMEOUT, which Chrome leaves at their
/// defaults: a TLS 1.3 session resumes for two days and authenticates for seven.
pub const SSL_DEFAULT_SESSION_PSK_DHE_TIMEOUT: u32 = 2 * 24 * 60 * 60;
pub const SSL_DEFAULT_SESSION_AUTH_TIMEOUT: u32 = 7 * 24 * 60 * 60;

/// The session_timeout Chrome sets with SSL_CTX_set_timeout (net/socket/ssl_client_socket_impl.cc's
/// SSLContext): a TLS 1.2 session, which mixes in no new key material on resumption, resumes and
/// authenticates for one hour.
pub const CHROME_SESSION_TIMEOUT: u32 = 60 * 60;
