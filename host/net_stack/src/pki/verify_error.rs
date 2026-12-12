//! VerifyError (BoringSSL include/openssl/pki/verify_error.h and pki/verify_error.cc): one status code for a
//! chain's validation, the index of the certificate it was first seen at, and a diagnostic string that callers
//! must not parse.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatusCode {
    /// No errors; the chain is valid.
    PathVerified,
    CertificateInvalidSignature,
    /// The key's type or size is not supported.
    CertificateUnsupportedKey,
    CertificateUnsupportedSignatureAlgorithm,
    CertificateRevoked,
    /// Revocation checking was required and the certificate names no mechanism.
    CertificateNoRevocationMechanism,
    /// Revocation checking was required and no mechanism could answer.
    CertificateUnableToCheckRevocation,
    /// The time is after notAfter.
    CertificateExpired,
    /// The time is before notBefore.
    CertificateNotYetValid,
    CertificateNoMatchingEku,
    /// Structurally invalid, or invalid for a reason not above.
    CertificateInvalid,
    /// No path from the leaf to a trust anchor.
    PathNotFound,
    PathIterationCountExceeded,
    PathDeadlineExceeded,
    PathDepthLimitReached,
    /// Several high-severity errors, so no single one is reported.
    PathMultipleErrors,
    /// Something is wrong with the path that is not specific to one certificate.
    VerificationFailure,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerifyError {
    offset: isize,
    code: StatusCode,
    diagnostic: String,
}

impl Default for VerifyError {
    fn default() -> Self {
        Self {
            offset: -1,
            code: StatusCode::VerificationFailure,
            diagnostic: String::new(),
        }
    }
}

impl VerifyError {
    pub fn new(code: StatusCode, offset: isize, diagnostic: String) -> Self {
        Self {
            offset,
            code,
            diagnostic,
        }
    }

    pub fn code(&self) -> StatusCode {
        self.code
    }

    /// Index: the certificate the error was first seen at, the leaf being 0; -1 when it is not specific to one.
    pub fn index(&self) -> isize {
        self.offset
    }

    /// DiagnosticString: for debugging only; its text is not stable for a given code.
    pub fn diagnostic_string(&self) -> &str {
        &self.diagnostic
    }
}
