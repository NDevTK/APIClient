//! Chromium net/cert/sct_status_flags.h at 159.0.8154.112.

/// SCTVerifyStatus: what verifying one SCT found. SCT_STATUS_NONE, which only keeps a default from reading as
/// a status, has no value here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SctVerifyStatus {
    /// SCT_STATUS_LOG_UNKNOWN: from an unknown log, so its signature cannot be checked.
    LogUnknown = 1,
    /// SCT_STATUS_OK: from a known log, with a valid signature.
    Ok = 3,
    /// SCT_STATUS_INVALID_SIGNATURE.
    InvalidSignature = 4,
    /// SCT_STATUS_INVALID_TIMESTAMP: from a known log, timestamped in the future.
    InvalidTimestamp = 5,
}
