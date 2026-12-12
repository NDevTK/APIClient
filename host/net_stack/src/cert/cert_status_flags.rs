//! CertStatus (Chromium net/cert/cert_status_flags.h, cert_status_flags_list.h and cert_status_flags.cc): a
//! certificate's error and non-error status bits, and the net error its most serious error maps to. The bit
//! values are Chromium's; the unlisted bits are ones Chromium retired.

use crate::base::net_errors::*;

pub type CertStatus = u32;

// Bits 0 to 15 are errors.
pub const CERT_STATUS_COMMON_NAME_INVALID: CertStatus = 1 << 0;
pub const CERT_STATUS_DATE_INVALID: CertStatus = 1 << 1;
pub const CERT_STATUS_AUTHORITY_INVALID: CertStatus = 1 << 2;
pub const CERT_STATUS_NO_REVOCATION_MECHANISM: CertStatus = 1 << 4;
pub const CERT_STATUS_UNABLE_TO_CHECK_REVOCATION: CertStatus = 1 << 5;
pub const CERT_STATUS_REVOKED: CertStatus = 1 << 6;
pub const CERT_STATUS_INVALID: CertStatus = 1 << 7;
pub const CERT_STATUS_WEAK_SIGNATURE_ALGORITHM: CertStatus = 1 << 8;
pub const CERT_STATUS_NON_UNIQUE_NAME: CertStatus = 1 << 10;
pub const CERT_STATUS_WEAK_KEY: CertStatus = 1 << 11;
pub const CERT_STATUS_PINNED_KEY_MISSING: CertStatus = 1 << 13;
pub const CERT_STATUS_NAME_CONSTRAINT_VIOLATION: CertStatus = 1 << 14;
pub const CERT_STATUS_VALIDITY_TOO_LONG: CertStatus = 1 << 15;
// Bits 16 to 23 are not errors.
pub const CERT_STATUS_IS_EV: CertStatus = 1 << 16;
pub const CERT_STATUS_REV_CHECKING_ENABLED: CertStatus = 1 << 17;
pub const CERT_STATUS_SHA1_SIGNATURE_PRESENT: CertStatus = 1 << 19;
pub const CERT_STATUS_KNOWN_INTERCEPTION_DETECTED: CertStatus = 1 << 21;
pub const CERT_STATUS_IS_QWAC: CertStatus = 1 << 22;
// Bits 24 to 31 are errors.
pub const CERT_STATUS_CERTIFICATE_TRANSPARENCY_REQUIRED: CertStatus = 1 << 24;
pub const CERT_STATUS_KNOWN_INTERCEPTION_BLOCKED: CertStatus = 1 << 26;
pub const CERT_STATUS_SELF_SIGNED_LOCAL_NETWORK: CertStatus = 1 << 28;

pub const CERT_STATUS_ALL_ERRORS: CertStatus = 0xFF00FFFF;

/// IsCertStatusError: an error bit is set.
pub fn is_cert_status_error(status: CertStatus) -> bool {
    CERT_STATUS_ALL_ERRORS & status != 0
}

/// MapCertStatusToNetError: the net error of the most serious error in `cert_status`, in Chromium's order. A
/// status with no listed error bit is Chromium's NOTREACHED, which is fatal there; the verifier sets only
/// listed bits, so it is an invariant here too.
pub fn map_cert_status_to_net_error(cert_status: CertStatus) -> NetError {
    // Unrecoverable errors.
    if cert_status & CERT_STATUS_INVALID != 0 {
        return ERR_CERT_INVALID;
    }
    if cert_status & CERT_STATUS_PINNED_KEY_MISSING != 0 {
        return ERR_SSL_PINNED_KEY_NOT_IN_CERT_CHAIN;
    }
    // Potentially recoverable errors.
    if cert_status & CERT_STATUS_KNOWN_INTERCEPTION_BLOCKED != 0 {
        return ERR_CERT_KNOWN_INTERCEPTION_BLOCKED;
    }
    if cert_status & CERT_STATUS_REVOKED != 0 {
        return ERR_CERT_REVOKED;
    }
    if cert_status & CERT_STATUS_AUTHORITY_INVALID != 0
        && cert_status & CERT_STATUS_SELF_SIGNED_LOCAL_NETWORK == 0
    {
        return ERR_CERT_AUTHORITY_INVALID;
    }
    if cert_status & CERT_STATUS_COMMON_NAME_INVALID != 0 {
        return ERR_CERT_COMMON_NAME_INVALID;
    }
    if cert_status & CERT_STATUS_SELF_SIGNED_LOCAL_NETWORK != 0 {
        return ERR_CERT_SELF_SIGNED_LOCAL_NETWORK;
    }
    if cert_status & CERT_STATUS_CERTIFICATE_TRANSPARENCY_REQUIRED != 0 {
        return ERR_CERTIFICATE_TRANSPARENCY_REQUIRED;
    }
    if cert_status & CERT_STATUS_NAME_CONSTRAINT_VIOLATION != 0 {
        return ERR_CERT_NAME_CONSTRAINT_VIOLATION;
    }
    if cert_status & CERT_STATUS_WEAK_SIGNATURE_ALGORITHM != 0 {
        return ERR_CERT_WEAK_SIGNATURE_ALGORITHM;
    }
    if cert_status & CERT_STATUS_WEAK_KEY != 0 {
        return ERR_CERT_WEAK_KEY;
    }
    if cert_status & CERT_STATUS_DATE_INVALID != 0 {
        return ERR_CERT_DATE_INVALID;
    }
    if cert_status & CERT_STATUS_VALIDITY_TOO_LONG != 0 {
        return ERR_CERT_VALIDITY_TOO_LONG;
    }
    if cert_status & CERT_STATUS_NON_UNIQUE_NAME != 0 {
        return ERR_CERT_NON_UNIQUE_NAME;
    }
    if cert_status & CERT_STATUS_UNABLE_TO_CHECK_REVOCATION != 0 {
        return ERR_CERT_UNABLE_TO_CHECK_REVOCATION;
    }
    if cert_status & CERT_STATUS_NO_REVOCATION_MECHANISM != 0 {
        return ERR_CERT_NO_REVOCATION_MECHANISM;
    }
    panic!("cert_status {cert_status:#x} holds no error the verifier sets")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each row in Chromium's order: its bit alone maps to its error, and with every later row's bit too, so
    /// each row outranks those after it.
    const ROWS: &[(CertStatus, NetError)] = &[
        (CERT_STATUS_INVALID, ERR_CERT_INVALID),
        (
            CERT_STATUS_PINNED_KEY_MISSING,
            ERR_SSL_PINNED_KEY_NOT_IN_CERT_CHAIN,
        ),
        (
            CERT_STATUS_KNOWN_INTERCEPTION_BLOCKED,
            ERR_CERT_KNOWN_INTERCEPTION_BLOCKED,
        ),
        (CERT_STATUS_REVOKED, ERR_CERT_REVOKED),
        (CERT_STATUS_AUTHORITY_INVALID, ERR_CERT_AUTHORITY_INVALID),
        (
            CERT_STATUS_COMMON_NAME_INVALID,
            ERR_CERT_COMMON_NAME_INVALID,
        ),
        (
            CERT_STATUS_SELF_SIGNED_LOCAL_NETWORK,
            ERR_CERT_SELF_SIGNED_LOCAL_NETWORK,
        ),
        (
            CERT_STATUS_CERTIFICATE_TRANSPARENCY_REQUIRED,
            ERR_CERTIFICATE_TRANSPARENCY_REQUIRED,
        ),
        (
            CERT_STATUS_NAME_CONSTRAINT_VIOLATION,
            ERR_CERT_NAME_CONSTRAINT_VIOLATION,
        ),
        (
            CERT_STATUS_WEAK_SIGNATURE_ALGORITHM,
            ERR_CERT_WEAK_SIGNATURE_ALGORITHM,
        ),
        (CERT_STATUS_WEAK_KEY, ERR_CERT_WEAK_KEY),
        (CERT_STATUS_DATE_INVALID, ERR_CERT_DATE_INVALID),
        (CERT_STATUS_VALIDITY_TOO_LONG, ERR_CERT_VALIDITY_TOO_LONG),
        (CERT_STATUS_NON_UNIQUE_NAME, ERR_CERT_NON_UNIQUE_NAME),
        (
            CERT_STATUS_UNABLE_TO_CHECK_REVOCATION,
            ERR_CERT_UNABLE_TO_CHECK_REVOCATION,
        ),
        (
            CERT_STATUS_NO_REVOCATION_MECHANISM,
            ERR_CERT_NO_REVOCATION_MECHANISM,
        ),
    ];

    #[test]
    fn each_row_and_its_rank() {
        for (i, &(bit, error)) in ROWS.iter().enumerate() {
            assert!(is_cert_status_error(bit), "{bit:#x} is an error");
            assert_eq!(map_cert_status_to_net_error(bit), error, "{bit:#x} alone");
            let with_later = ROWS[i..].iter().fold(0, |status, &(b, _)| status | b);
            // A self-signed local-network certificate's authority error yields to the later rows' own.
            if bit == CERT_STATUS_AUTHORITY_INVALID {
                continue;
            }
            assert_eq!(
                map_cert_status_to_net_error(with_later),
                error,
                "{bit:#x} with later rows"
            );
        }
    }

    /// AUTHORITY_INVALID on a self-signed local-network certificate gives way to COMMON_NAME_INVALID, then to
    /// SELF_SIGNED_LOCAL_NETWORK; without that bit it outranks both.
    #[test]
    fn self_signed_local_network() {
        let local = CERT_STATUS_AUTHORITY_INVALID | CERT_STATUS_SELF_SIGNED_LOCAL_NETWORK;
        assert_eq!(
            map_cert_status_to_net_error(local),
            ERR_CERT_SELF_SIGNED_LOCAL_NETWORK
        );
        assert_eq!(
            map_cert_status_to_net_error(local | CERT_STATUS_COMMON_NAME_INVALID),
            ERR_CERT_COMMON_NAME_INVALID
        );
        assert_eq!(
            map_cert_status_to_net_error(
                CERT_STATUS_AUTHORITY_INVALID | CERT_STATUS_COMMON_NAME_INVALID
            ),
            ERR_CERT_AUTHORITY_INVALID
        );
    }

    /// The non-error bits are not errors, and the mask is Chromium's.
    #[test]
    fn non_error_bits() {
        for bit in [
            CERT_STATUS_IS_EV,
            CERT_STATUS_REV_CHECKING_ENABLED,
            CERT_STATUS_SHA1_SIGNATURE_PRESENT,
            CERT_STATUS_KNOWN_INTERCEPTION_DETECTED,
            CERT_STATUS_IS_QWAC,
        ] {
            assert!(!is_cert_status_error(bit), "{bit:#x}");
        }
        assert!(!is_cert_status_error(0));
    }

    #[test]
    #[should_panic(expected = "holds no error the verifier sets")]
    fn no_error_is_not_mapped() {
        map_cert_status_to_net_error(CERT_STATUS_IS_EV);
    }
}
