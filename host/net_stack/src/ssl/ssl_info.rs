//! Chromium net/ssl/ssl_info.h at 159.0.8154.112: what a TLS connection established, as GetSSLInfo reports it
//! to the HTTP layer.
//!
//! Fields of Chrome's SSLInfo this port leaves out, each a capability not built here: pkp_bypassed and
//! is_fatal_cert_error (the socket's residual names the TransportSecurityState they read), client_cert_sent
//! (SslConfig's send_client_cert residual: no certificate is ever chosen), and encrypted_client_hello
//! (client_hello.rs's residual: no ECHConfigList is offered, so none is accepted). The early-data and
//! server-padding fields are absent because Chrome 155 enables neither feature by default.

use std::sync::Arc;

use crate::cert::cert_status_flags::CertStatus;
use crate::cert::ct_policy_status::CtPolicyCompliance;
use crate::cert::signed_certificate_timestamp_and_status::SignedCertificateTimestampAndStatusList;
use crate::cert::x509_certificate::X509Certificate;

/// HandshakeType.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandshakeType {
    Unknown,
    /// The handshake resumed a previous session.
    Resume,
    /// The handshake negotiated a new session.
    Full,
}

#[derive(Clone, Debug)]
pub struct SslInfo {
    /// The verified chain, which may differ from what the server sent.
    pub cert: Option<Arc<X509Certificate>>,
    /// The chain the server sent.
    pub unverified_cert: Option<Arc<X509Certificate>>,
    pub cert_status: CertStatus,
    /// The key exchange group's TLS id (SSL_get_curve_id), 0 when unknown.
    pub key_exchange_group: u16,
    /// The SignatureScheme the server signed with, 0 when none (a resumption or static RSA).
    pub peer_signature_algorithm: u16,
    /// ssl_connection_status_flags.rs: the cipher suite and the version.
    pub connection_status: i32,
    pub is_issued_by_known_root: bool,
    pub handshake_type: HandshakeType,
    /// SHA-256 of each SubjectPublicKeyInfo of the verified chain, leaf first.
    pub public_key_hashes: Vec<[u8; 32]>,
    pub signed_certificate_timestamps: SignedCertificateTimestampAndStatusList,
    pub ct_policy_compliance: CtPolicyCompliance,
    /// The root's Chrome Root Store id, or a special value.
    pub crs_root_id: Option<i32>,
}

impl Default for SslInfo {
    fn default() -> Self {
        Self {
            cert: None,
            unverified_cert: None,
            cert_status: 0,
            key_exchange_group: 0,
            peer_signature_algorithm: 0,
            connection_status: 0,
            is_issued_by_known_root: false,
            handshake_type: HandshakeType::Unknown,
            public_key_hashes: Vec::new(),
            signed_certificate_timestamps: Vec::new(),
            ct_policy_compliance: CtPolicyCompliance::ComplianceDetailsNotAvailable,
            crs_root_id: None,
        }
    }
}

impl SslInfo {
    /// is_valid: a certificate was recorded.
    pub fn is_valid(&self) -> bool {
        self.cert.is_some()
    }
}
