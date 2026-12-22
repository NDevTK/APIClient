//! Chromium net/ssl/ssl_connection_status_flags.h at 159.0.8154.112: SSLInfo's connection_status, the cipher
//! suite in the low 16 bits and the protocol version in bits 20 to 22.

pub const SSL_CONNECTION_CIPHERSUITE_MASK: i32 = 0xffff;
pub const SSL_CONNECTION_VERSION_SHIFT: i32 = 20;
pub const SSL_CONNECTION_VERSION_MASK: i32 = 7;

/// SSLVersion: the protocol version as connection_status records it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(i32)]
pub enum SslVersion {
    Unknown = 0,
    Ssl2 = 1,
    Ssl3 = 2,
    Tls1 = 3,
    Tls1_1 = 4,
    Tls1_2 = 5,
    Tls1_3 = 6,
    Quic = 7,
}

impl SslVersion {
    fn from_bits(bits: i32) -> Self {
        match bits {
            1 => Self::Ssl2,
            2 => Self::Ssl3,
            3 => Self::Tls1,
            4 => Self::Tls1_1,
            5 => Self::Tls1_2,
            6 => Self::Tls1_3,
            7 => Self::Quic,
            _ => Self::Unknown,
        }
    }
}

/// SSLConnectionStatusToCipherSuite.
pub fn ssl_connection_status_to_cipher_suite(connection_status: i32) -> u16 {
    (connection_status & SSL_CONNECTION_CIPHERSUITE_MASK) as u16
}

/// SSLConnectionStatusToVersion.
pub fn ssl_connection_status_to_version(connection_status: i32) -> SslVersion {
    SslVersion::from_bits(
        (connection_status >> SSL_CONNECTION_VERSION_SHIFT) & SSL_CONNECTION_VERSION_MASK,
    )
}

/// SSLConnectionStatusSetCipherSuite.
pub fn ssl_connection_status_set_cipher_suite(cipher_suite: u16, connection_status: &mut i32) {
    *connection_status &= !SSL_CONNECTION_CIPHERSUITE_MASK;
    *connection_status |= i32::from(cipher_suite);
}

/// SSLConnectionStatusSetVersion. `version` is a known version.
pub fn ssl_connection_status_set_version(version: SslVersion, connection_status: &mut i32) {
    debug_assert!(version != SslVersion::Unknown, "a connection has a version");
    *connection_status &= !(SSL_CONNECTION_VERSION_MASK << SSL_CONNECTION_VERSION_SHIFT);
    *connection_status |=
        (version as i32 & SSL_CONNECTION_VERSION_MASK) << SSL_CONNECTION_VERSION_SHIFT;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The suite and the version occupy their own bits: setting one keeps the other.
    #[test]
    fn set_and_read_back() {
        let mut status = 0;
        ssl_connection_status_set_cipher_suite(0xc02f, &mut status);
        ssl_connection_status_set_version(SslVersion::Tls1_2, &mut status);
        assert_eq!(ssl_connection_status_to_cipher_suite(status), 0xc02f);
        assert_eq!(ssl_connection_status_to_version(status), SslVersion::Tls1_2);
        ssl_connection_status_set_cipher_suite(0x1301, &mut status);
        ssl_connection_status_set_version(SslVersion::Tls1_3, &mut status);
        assert_eq!(ssl_connection_status_to_cipher_suite(status), 0x1301);
        assert_eq!(ssl_connection_status_to_version(status), SslVersion::Tls1_3);
        assert!(status > 0, "the sign bit stays clear");
        assert_eq!(ssl_connection_status_to_version(0), SslVersion::Unknown);
    }
}
