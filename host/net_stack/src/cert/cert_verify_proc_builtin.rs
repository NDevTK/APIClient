//! CertVerifyProcBuiltin (Chromium net/cert/cert_verify_proc_builtin.cc at 155.0.8059.84): the errors its
//! delegate adds to a path, and MapPathBuilderErrorsToCertStatus, the cert_status bits a path's errors give.

use super::cert_status_flags::*;
use crate::pki::cert_error_id::CertErrorId;
use crate::pki::cert_errors::CertPathErrors;
use crate::pki::common_cert_errors as cert_errors;

/// kCtRequirementsNotMet.
pub static CT_REQUIREMENTS_NOT_MET: CertErrorId =
    CertErrorId::new("Path does not meet CT requirements");
/// kChromeRootConstraintsFailed.
pub static CHROME_ROOT_CONSTRAINTS_FAILED: CertErrorId =
    CertErrorId::new("Path does not satisfy CRS constraints");
/// kCertValidityTooLong.
pub static CERT_VALIDITY_TOO_LONG: CertErrorId = CertErrorId::new("Cert validity too long");

/// MapPathBuilderErrorsToCertStatus: sets the bits of `cert_status` for the errors of one path. A path with a
/// high-severity error none of the rows names gets CERT_STATUS_INVALID, since cert_status's error bits are what
/// says verification failed.
pub fn map_path_builder_errors_to_cert_status(
    errors: &CertPathErrors,
    cert_status: &mut CertStatus,
) {
    if !errors.contains_high_severity_errors() {
        return;
    }
    let rows: [(&[&'static CertErrorId], CertStatus); 9] = [
        (&[&cert_errors::CERTIFICATE_REVOKED], CERT_STATUS_REVOKED),
        (
            &[&cert_errors::NO_REVOCATION_MECHANISM],
            CERT_STATUS_NO_REVOCATION_MECHANISM,
        ),
        (
            &[&cert_errors::UNABLE_TO_CHECK_REVOCATION],
            CERT_STATUS_UNABLE_TO_CHECK_REVOCATION,
        ),
        (
            &[&cert_errors::UNACCEPTABLE_PUBLIC_KEY],
            CERT_STATUS_WEAK_KEY,
        ),
        (
            &[
                &cert_errors::VALIDITY_FAILED_NOT_AFTER,
                &cert_errors::VALIDITY_FAILED_NOT_BEFORE,
            ],
            CERT_STATUS_DATE_INVALID,
        ),
        (&[&CERT_VALIDITY_TOO_LONG], CERT_STATUS_VALIDITY_TOO_LONG),
        (
            &[
                &cert_errors::DISTRUSTED_BY_TRUST_STORE,
                &cert_errors::VERIFY_SIGNED_DATA_FAILED,
                &cert_errors::NO_ISSUERS_FOUND,
                &cert_errors::SUBJECT_DOES_NOT_MATCH_ISSUER,
                &cert_errors::DEADLINE_EXCEEDED,
                &cert_errors::ITERATION_LIMIT_EXCEEDED,
                &CHROME_ROOT_CONSTRAINTS_FAILED,
            ],
            CERT_STATUS_AUTHORITY_INVALID,
        ),
        // Chromium maps both MTC errors to AUTHORITY_INVALID until it adds their own statuses.
        (
            &[
                &cert_errors::MTC_LANDMARK_NOT_RECOGNIZED,
                &cert_errors::MTC_UNACCEPTABLE_COSIGNATURE_VERIFICATION_RESULT,
            ],
            CERT_STATUS_AUTHORITY_INVALID,
        ),
        (
            &[&CT_REQUIREMENTS_NOT_MET],
            CERT_STATUS_CERTIFICATE_TRANSPARENCY_REQUIRED,
        ),
    ];
    for (ids, bit) in rows {
        if ids.iter().any(|id| errors.contains_error(id)) {
            *cert_status |= bit;
        }
    }
    if !is_cert_status_error(*cert_status) {
        *cert_status |= CERT_STATUS_INVALID;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn status_for(ids: &[&'static CertErrorId]) -> CertStatus {
        let mut errors = CertPathErrors::new();
        for id in ids {
            errors.get_errors_for_cert(0).add_error(id);
        }
        let mut cert_status = 0;
        map_path_builder_errors_to_cert_status(&errors, &mut cert_status);
        cert_status
    }

    /// Each error the mapping names gives its bit, and only it.
    #[test]
    fn each_row() {
        let rows: &[(&'static CertErrorId, CertStatus)] = &[
            (&cert_errors::CERTIFICATE_REVOKED, CERT_STATUS_REVOKED),
            (
                &cert_errors::NO_REVOCATION_MECHANISM,
                CERT_STATUS_NO_REVOCATION_MECHANISM,
            ),
            (
                &cert_errors::UNABLE_TO_CHECK_REVOCATION,
                CERT_STATUS_UNABLE_TO_CHECK_REVOCATION,
            ),
            (&cert_errors::UNACCEPTABLE_PUBLIC_KEY, CERT_STATUS_WEAK_KEY),
            (
                &cert_errors::VALIDITY_FAILED_NOT_AFTER,
                CERT_STATUS_DATE_INVALID,
            ),
            (
                &cert_errors::VALIDITY_FAILED_NOT_BEFORE,
                CERT_STATUS_DATE_INVALID,
            ),
            (&CERT_VALIDITY_TOO_LONG, CERT_STATUS_VALIDITY_TOO_LONG),
            (
                &cert_errors::DISTRUSTED_BY_TRUST_STORE,
                CERT_STATUS_AUTHORITY_INVALID,
            ),
            (
                &cert_errors::VERIFY_SIGNED_DATA_FAILED,
                CERT_STATUS_AUTHORITY_INVALID,
            ),
            (
                &cert_errors::NO_ISSUERS_FOUND,
                CERT_STATUS_AUTHORITY_INVALID,
            ),
            (
                &cert_errors::SUBJECT_DOES_NOT_MATCH_ISSUER,
                CERT_STATUS_AUTHORITY_INVALID,
            ),
            (
                &cert_errors::DEADLINE_EXCEEDED,
                CERT_STATUS_AUTHORITY_INVALID,
            ),
            (
                &cert_errors::ITERATION_LIMIT_EXCEEDED,
                CERT_STATUS_AUTHORITY_INVALID,
            ),
            (
                &CHROME_ROOT_CONSTRAINTS_FAILED,
                CERT_STATUS_AUTHORITY_INVALID,
            ),
            (
                &cert_errors::MTC_LANDMARK_NOT_RECOGNIZED,
                CERT_STATUS_AUTHORITY_INVALID,
            ),
            (
                &cert_errors::MTC_UNACCEPTABLE_COSIGNATURE_VERIFICATION_RESULT,
                CERT_STATUS_AUTHORITY_INVALID,
            ),
            (
                &CT_REQUIREMENTS_NOT_MET,
                CERT_STATUS_CERTIFICATE_TRANSPARENCY_REQUIRED,
            ),
        ];
        for &(id, bit) in rows {
            assert_eq!(status_for(&[id]), bit, "{}", id.to_debug_string());
        }
    }

    /// Several errors set several bits; an error the mapping does not name gives INVALID, but only when no
    /// named one set an error bit.
    #[test]
    fn combinations_and_the_general_error() {
        assert_eq!(
            status_for(&[
                &cert_errors::CERTIFICATE_REVOKED,
                &cert_errors::VALIDITY_FAILED_NOT_AFTER
            ]),
            CERT_STATUS_REVOKED | CERT_STATUS_DATE_INVALID
        );
        assert_eq!(
            status_for(&[&cert_errors::INTERNAL_ERROR]),
            CERT_STATUS_INVALID
        );
        assert_eq!(
            status_for(&[&cert_errors::INTERNAL_ERROR, &cert_errors::NO_ISSUERS_FOUND]),
            CERT_STATUS_AUTHORITY_INVALID
        );
    }

    /// A path with only warnings sets nothing, and bits already set are kept.
    #[test]
    fn warnings_and_existing_bits() {
        let mut errors = CertPathErrors::new();
        errors
            .get_errors_for_cert(0)
            .add_warning(&cert_errors::CERTIFICATE_REVOKED);
        let mut cert_status = CERT_STATUS_IS_EV;
        map_path_builder_errors_to_cert_status(&errors, &mut cert_status);
        assert_eq!(cert_status, CERT_STATUS_IS_EV);
        errors
            .get_other_errors()
            .add_error(&cert_errors::NO_ISSUERS_FOUND);
        map_path_builder_errors_to_cert_status(&errors, &mut cert_status);
        assert_eq!(
            cert_status,
            CERT_STATUS_IS_EV | CERT_STATUS_AUTHORITY_INVALID
        );
    }
}
