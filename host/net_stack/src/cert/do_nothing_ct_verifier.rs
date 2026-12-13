//! Chromium net/cert/do_nothing_ct_verifier.cc at 155.0.8059.84: a CT verifier that finds no SCTs.

use super::ct_verifier::CtVerifier;
use super::signed_certificate_timestamp_and_status::SignedCertificateTimestampAndStatusList;
use super::x509_certificate::X509Certificate;
use crate::base::time::Time;

/// DoNothingCTVerifier: every certificate has no SCTs, whatever was embedded or sent.
pub struct DoNothingCtVerifier;

impl CtVerifier for DoNothingCtVerifier {
    fn verify(
        &self,
        _cert: &X509Certificate,
        _stapled_ocsp_response: &[u8],
        _sct_list_from_tls_extension: &[u8],
        _current_time: Time,
        output_scts: &mut SignedCertificateTimestampAndStatusList,
    ) {
        output_scts.clear();
    }
}
