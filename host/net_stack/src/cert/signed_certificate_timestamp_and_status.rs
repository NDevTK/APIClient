//! Chromium net/cert/signed_certificate_timestamp_and_status.h at 159.0.8154.112.

use std::sync::Arc;

use super::sct_status_flags::SctVerifyStatus;
use super::signed_certificate_timestamp::SignedCertificateTimestamp;

/// SignedCertificateTimestampAndStatus: an SCT with what verifying it found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignedCertificateTimestampAndStatus {
    pub sct: Arc<SignedCertificateTimestamp>,
    pub status: SctVerifyStatus,
}

pub type SignedCertificateTimestampAndStatusList = Vec<SignedCertificateTimestampAndStatus>;
