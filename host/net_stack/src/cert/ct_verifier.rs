//! Chromium net/cert/ct_verifier.h at 155.0.8059.84: the interface that verifies a chain's SCTs.

use super::signed_certificate_timestamp_and_status::SignedCertificateTimestampAndStatusList;
use super::x509_certificate::X509Certificate;
use crate::base::time::Time;

/// CTVerifier.
pub trait CtVerifier {
    /// Verify: replaces `output_scts` with every SCT the certificate embeds, the stapled OCSP response carries
    /// and the TLS extension sent, each with its verification status. An empty response or extension means
    /// none was sent.
    fn verify(
        &self,
        cert: &X509Certificate,
        stapled_ocsp_response: &[u8],
        sct_list_from_tls_extension: &[u8],
        current_time: Time,
        output_scts: &mut SignedCertificateTimestampAndStatusList,
    );
}
