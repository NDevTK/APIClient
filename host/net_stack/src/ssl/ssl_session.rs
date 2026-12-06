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
    /// TLS 1.3's resumption_master_secret (RFC 8446 §7.1), from which each ticket's PSK is derived.
    pub secret: Vec<u8>,
}
