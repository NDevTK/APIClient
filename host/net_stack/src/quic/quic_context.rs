//! Chromium net/quic/quic_context.h at 159.0.8154.112: the QUIC versions the stack offers.
//!
//! Not ported: QuicParams and QuicContext, the session-wide QUIC configuration, which land with QuicSessionPool.

use crate::quiche::quic::core::quic_versions::{ParsedQuicVersion, ParsedQuicVersionVector};

/// DefaultSupportedQuicVersions: RFCv1 alone. The order would not matter to Chrome, which follows the order an
/// Alt-Svc gives.
pub fn default_supported_quic_versions() -> ParsedQuicVersionVector {
    vec![ParsedQuicVersion::rfc_v1()]
}
