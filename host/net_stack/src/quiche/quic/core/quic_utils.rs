//! quiche/quic/core/quic_utils.cc at ac027f30: the connection ID length checks. The rest of QuicUtils lands
//! with the connection (member 6 of docs/net-stack-design.md §4 step 10), its first caller.

use super::quic_connection_id::{
    QUIC_DEFAULT_CONNECTION_ID_LENGTH, QUIC_MAX_CONNECTION_ID_WITH_LENGTH_PREFIX_LENGTH,
    QuicConnectionId,
};
use super::quic_versions::{QuicTransportVersion, version_is_ietf_quic};

/// IsConnectionIdLengthValidForVersion: an IETF version takes up to 20 bytes (RFC 9000 §17.2 Long Header
/// Packets), gQUIC exactly 8, and a version this client does not know any length a byte holds.
pub fn is_connection_id_length_valid_for_version(
    connection_id_length: usize,
    transport_version: QuicTransportVersion,
) -> bool {
    let Ok(connection_id_length8) = u8::try_from(connection_id_length) else {
        return false;
    };
    if transport_version == QuicTransportVersion::QUIC_VERSION_UNSUPPORTED
        || transport_version == QuicTransportVersion::QUIC_VERSION_RESERVED_FOR_NEGOTIATION
    {
        return true;
    }
    if !version_is_ietf_quic(transport_version) {
        return connection_id_length8 == QUIC_DEFAULT_CONNECTION_ID_LENGTH;
    }
    connection_id_length8 <= QUIC_MAX_CONNECTION_ID_WITH_LENGTH_PREFIX_LENGTH
}

/// IsConnectionIdValidForVersion: `connection_id`'s length is valid for `transport_version`.
pub fn is_connection_id_valid_for_version(
    connection_id: &QuicConnectionId,
    transport_version: QuicTransportVersion,
) -> bool {
    is_connection_id_length_valid_for_version(
        usize::from(connection_id.length()),
        transport_version,
    )
}
