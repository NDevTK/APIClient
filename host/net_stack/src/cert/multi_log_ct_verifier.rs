//! Chromium net/cert/multi_log_ct_verifier.cc at 155.0.8059.84: the CTVerifier over the known logs, which finds
//! a certificate's SCTs where a server delivers them (RFC 6962 §3.3) and checks each against its log.
//!
//! Named residual. Not covered: the NetLog events (SIGNED_CERTIFICATE_TIMESTAMPS_RECEIVED and _CHECKED) and the
//! SCT-origin histogram, as the stack has no NetLog. Next diff: the NetLog, with the verifier's own. Absence
//! shows as a net-export log of this stack lacking the SCTs a server sent.

use std::collections::BTreeMap;
use std::sync::Arc;

use super::ct_log_verifier::CtLogVerifier;
use super::ct_objects_extractor::{
    extract_embedded_sct_list, extract_sct_list_from_ocsp_response, get_precert_signed_entry,
    get_x509_signed_entry,
};
use super::ct_serialization::{decode_sct_list, decode_signed_certificate_timestamp};
use super::ct_verifier::CtVerifier;
use super::sct_status_flags::SctVerifyStatus;
use super::signed_certificate_timestamp::{Origin, SignedCertificateTimestamp, SignedEntryData};
use super::signed_certificate_timestamp_and_status::{
    SignedCertificateTimestampAndStatus, SignedCertificateTimestampAndStatusList,
};
use super::x509_certificate::X509Certificate;
use crate::base::features;
use crate::base::time::{Time, TimeDelta};
use crate::ssl::bytestring::Cbs;

/// kFutureTimestampGracePeriod: an SCT dated this far ahead of the verification time is allowed for clock skew.
const FUTURE_TIMESTAMP_GRACE_PERIOD: TimeDelta = TimeDelta::from_seconds(60);

/// MultiLogCTVerifier.
pub struct MultiLogCtVerifier {
    /// The logs by ID, the SHA-256 of each log's key (RFC 6962 §3.2); of two with one ID the later is kept.
    logs: BTreeMap<Vec<u8>, Arc<CtLogVerifier>>,
}

impl MultiLogCtVerifier {
    /// MultiLogCTVerifier(log_verifiers), as CreateLogsMap keys them.
    pub fn new(log_verifiers: &[Arc<CtLogVerifier>]) -> Self {
        Self {
            logs: log_verifiers
                .iter()
                .map(|log| (log.key_id().to_vec(), log.clone()))
                .collect(),
        }
    }

    /// VerifySCTs: each SCT of `encoded_sct_list`, received from `origin`, checked over `expected_entry`. A list
    /// that does not decode, and an SCT that does not, adds nothing.
    fn verify_scts(
        &self,
        encoded_sct_list: &[u8],
        expected_entry: &SignedEntryData,
        origin: Origin,
        current_time: Time,
        output_scts: &mut SignedCertificateTimestampAndStatusList,
    ) {
        if self.logs.is_empty() {
            return;
        }
        let Some(sct_list) = decode_sct_list(encoded_sct_list) else {
            return;
        };
        for encoded_sct in sct_list {
            if let Some(decoded_sct) =
                decode_signed_certificate_timestamp(&mut Cbs::new(encoded_sct), origin)
            {
                self.verify_single_sct(decoded_sct, expected_entry, current_time, output_scts);
            }
        }
    }

    /// VerifySingleSCT: `sct`'s status, untrusted until its log is known, its signature checks and it is not
    /// dated past the grace period.
    fn verify_single_sct(
        &self,
        mut sct: SignedCertificateTimestamp,
        expected_entry: &SignedEntryData,
        current_time: Time,
        output_scts: &mut SignedCertificateTimestampAndStatusList,
    ) {
        let status = match self.logs.get(&sct.log_id) {
            None => SctVerifyStatus::LogUnknown,
            Some(log) => {
                sct.log_description = log.description().to_owned();
                if !log.verify(expected_entry, &sct) {
                    SctVerifyStatus::InvalidSignature
                } else if sct.timestamp > current_time + FUTURE_TIMESTAMP_GRACE_PERIOD {
                    SctVerifyStatus::InvalidTimestamp
                } else {
                    SctVerifyStatus::Ok
                }
            }
        };
        output_scts.push(SignedCertificateTimestampAndStatus {
            sct: Arc::new(sct),
            status,
        });
    }
}

impl CtVerifier for MultiLogCtVerifier {
    /// Verify: the embedded SCTs over the precertificate entry, which needs the issuer, the first
    /// intermediate; then the stapled OCSP response's (read only without kCertificateTransparencyIgnoreOcspScts)
    /// and the TLS extension's over the certificate's own entry.
    fn verify(
        &self,
        cert: &X509Certificate,
        stapled_ocsp_response: &[u8],
        sct_list_from_tls_extension: &[u8],
        current_time: Time,
        output_scts: &mut SignedCertificateTimestampAndStatusList,
    ) {
        output_scts.clear();
        let issuer = cert.intermediate_buffers().first();

        if let Some(issuer) = issuer
            && let Some(embedded_scts) = extract_embedded_sct_list(cert.cert_buffer())
            && let Some(precert_entry) = get_precert_signed_entry(cert.cert_buffer(), issuer)
        {
            self.verify_scts(
                &embedded_scts,
                &precert_entry,
                Origin::Embedded,
                current_time,
                output_scts,
            );
        }

        // A response without a list for this certificate adds nothing, as the empty list C++ keeps would not.
        let sct_list_from_ocsp = match issuer {
            Some(issuer)
                if !stapled_ocsp_response.is_empty()
                    && !features::CERTIFICATE_TRANSPARENCY_IGNORE_OCSP_SCTS =>
            {
                extract_sct_list_from_ocsp_response(
                    issuer,
                    cert.serial_number(),
                    stapled_ocsp_response,
                )
            }
            _ => None,
        };

        let x509_entry = get_x509_signed_entry(cert.cert_buffer());
        if let Some(sct_list_from_ocsp) = sct_list_from_ocsp {
            self.verify_scts(
                &sct_list_from_ocsp,
                &x509_entry,
                Origin::FromOcspResponse,
                current_time,
                output_scts,
            );
        }
        self.verify_scts(
            sct_list_from_tls_extension,
            &x509_entry,
            Origin::FromTlsExtension,
            current_time,
            output_scts,
        );
    }
}
