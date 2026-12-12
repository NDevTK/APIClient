//! BoringSSL pki/common_cert_errors.cc: the error ids the core verification and path-building code records,
//! which callers query (BoringSSL's namespace cert_errors). Other modules define their own ids beside their
//! code.

use super::cert_error_id::CertErrorId;

pub static INTERNAL_ERROR: CertErrorId = CertErrorId::new("Internal error");
pub static VALIDITY_FAILED_NOT_AFTER: CertErrorId = CertErrorId::new("Time is after notAfter");
pub static VALIDITY_FAILED_NOT_BEFORE: CertErrorId = CertErrorId::new("Time is before notBefore");
pub static DISTRUSTED_BY_TRUST_STORE: CertErrorId = CertErrorId::new("Distrusted by trust store");
pub static SIGNATURE_ALGORITHM_MISMATCH: CertErrorId =
    CertErrorId::new("Certificate.signatureAlgorithm != TBSCertificate.signature");
pub static CHAIN_IS_EMPTY: CertErrorId = CertErrorId::new("Chain is empty");
pub static UNCONSUMED_CRITICAL_EXTENSION: CertErrorId =
    CertErrorId::new("Unconsumed critical extension");
pub static KEY_CERT_SIGN_BIT_NOT_SET: CertErrorId = CertErrorId::new("keyCertSign bit is not set");
pub static KEY_USAGE_INCORRECT_FOR_RCS_MLS_CLIENT: CertErrorId =
    CertErrorId::new("KeyUsage must have only the digitalSignature bit set for rcsMlsClient auth");
pub static MAX_PATH_LENGTH_VIOLATED: CertErrorId = CertErrorId::new("max_path_length reached");
pub static BASIC_CONSTRAINTS_INDICATES_NOT_CA: CertErrorId =
    CertErrorId::new("Basic Constraints indicates not a CA");
pub static TARGET_CERT_SHOULD_NOT_BE_CA: CertErrorId = CertErrorId::new(
    "Certificate has Basic Constraints indicating it is a CA when it should not be a CA",
);
pub static MISSING_BASIC_CONSTRAINTS: CertErrorId =
    CertErrorId::new("Does not have Basic Constraints");
pub static NOT_PERMITTED_BY_NAME_CONSTRAINTS: CertErrorId =
    CertErrorId::new("Not permitted by name constraints");
pub static TOO_MANY_NAME_CONSTRAINT_CHECKS: CertErrorId =
    CertErrorId::new("Too many name constraints checks");
pub static SUBJECT_DOES_NOT_MATCH_ISSUER: CertErrorId =
    CertErrorId::new("subject does not match issuer");
pub static VERIFY_SIGNED_DATA_FAILED: CertErrorId = CertErrorId::new("VerifySignedData failed");
pub static SIGNATURE_ALGORITHMS_DIFFERENT_ENCODING: CertErrorId = CertErrorId::new(
    "Certificate.signatureAlgorithm is encoded differently than TBSCertificate.signature",
);
pub static EKU_LACKS_SERVER_AUTH: CertErrorId =
    CertErrorId::new("The extended key usage does not include server auth");
pub static EKU_LACKS_SERVER_AUTH_BUT_HAS_ANY_EKU: CertErrorId = CertErrorId::new(
    "The extended key usage does not include server auth but instead includes anyExtendedKeyUsage",
);
pub static EKU_LACKS_CLIENT_AUTH: CertErrorId =
    CertErrorId::new("The extended key usage does not include client auth");
pub static EKU_LACKS_CLIENT_AUTH_BUT_HAS_ANY_EKU: CertErrorId = CertErrorId::new(
    "The extended key usage does not include client auth but instead includes anyExtendedKeyUsage",
);
pub static EKU_LACKS_CLIENT_AUTH_OR_SERVER_AUTH: CertErrorId =
    CertErrorId::new("The extended key usage does not include client auth or server auth");
pub static EKU_HAS_PROHIBITED_OCSP_SIGNING: CertErrorId = CertErrorId::new(
    "The extended key usage includes OCSP signing which is not permitted for this use",
);
pub static EKU_HAS_PROHIBITED_TIME_STAMPING: CertErrorId = CertErrorId::new(
    "The extended key usage includes time stamping which is not permitted for this use",
);
pub static EKU_HAS_PROHIBITED_CODE_SIGNING: CertErrorId = CertErrorId::new(
    "The extended key usage includes code signing which is not permitted for this use",
);
pub static EKU_INCORRECT_FOR_RCS_MLS_CLIENT: CertErrorId =
    CertErrorId::new("The extended key usage does not contain only the rcsMlsClient key purpose.");
pub static EKU_INCORRECT_FOR_C2PA_TIME_STAMPING: CertErrorId = CertErrorId::new(
    "The extended key usage does not contain the time stamping key purpose, or contains prohibited key usages",
);
pub static EKU_INCORRECT_FOR_C2PA_MANIFEST: CertErrorId = CertErrorId::new(
    "The extended key usage must contain at least one of: email protection or document signing, and must not contain prohibited key usages",
);
pub static EKU_NOT_PRESENT: CertErrorId =
    CertErrorId::new("Certificate does not have extended key usage");
pub static CERT_IS_NOT_TRUST_ANCHOR: CertErrorId =
    CertErrorId::new("Certificate is not a trust anchor");
pub static NO_VALID_POLICY: CertErrorId = CertErrorId::new("No valid policy");
pub static POLICY_MAPPING_ANY_POLICY: CertErrorId =
    CertErrorId::new("PolicyMappings must not map anyPolicy");
pub static FAILED_PARSING_SPKI: CertErrorId =
    CertErrorId::new("Couldn't parse SubjectPublicKeyInfo");
pub static UNACCEPTABLE_SIGNATURE_ALGORITHM: CertErrorId =
    CertErrorId::new("Unacceptable signature algorithm");
pub static UNACCEPTABLE_PUBLIC_KEY: CertErrorId = CertErrorId::new("Unacceptable public key");
pub static CERTIFICATE_REVOKED: CertErrorId = CertErrorId::new("Certificate is revoked");
pub static NO_REVOCATION_MECHANISM: CertErrorId =
    CertErrorId::new("Certificate lacks a revocation mechanism");
pub static UNABLE_TO_CHECK_REVOCATION: CertErrorId = CertErrorId::new("Unable to check revocation");
pub static NO_ISSUERS_FOUND: CertErrorId = CertErrorId::new("No matching issuer found");
pub static DEADLINE_EXCEEDED: CertErrorId = CertErrorId::new("Deadline exceeded");
pub static ITERATION_LIMIT_EXCEEDED: CertErrorId = CertErrorId::new("Iteration limit exceeded");
pub static DEPTH_LIMIT_EXCEEDED: CertErrorId = CertErrorId::new("Depth limit exceeded");
pub static MTC_LANDMARK_NOT_RECOGNIZED: CertErrorId = CertErrorId::new("Landmark not recognized");
pub static MTC_UNACCEPTABLE_COSIGNATURE_VERIFICATION_RESULT: CertErrorId =
    CertErrorId::new("Unacceptable cosignature verification result");
