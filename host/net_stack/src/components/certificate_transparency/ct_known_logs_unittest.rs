//! components/certificate_transparency/ct_known_logs_unittest.cc at 159.0.8154.112, with the generated table's
//! own invariants beside it.

use super::ct_known_logs::{get_disqualified_logs, get_known_logs};
use super::data::log_list_inc::DISQUALIFIED_CT_LOG_LIST;
use crate::cert::ct_log_verifier::CtLogVerifier;
use crate::crypto::fipsmodule::sha::sha256::sha256;

/// CTKnownLogsTest.DisallowedLogsAreSortedByLogID.
#[test]
fn disallowed_logs_are_sorted_by_log_id() {
    let disqualified_logs = get_disqualified_logs();
    assert!(disqualified_logs.is_sorted_by(|a, b| a.0 <= b.0));
}

/// Every disqualified log's stated ID is its key's SHA-256, which is how a verifier keys it.
#[test]
fn disqualified_log_ids_are_key_hashes() {
    for log in DISQUALIFIED_CT_LOG_LIST {
        assert_eq!(
            log.log_id,
            sha256(log.log_info.log_key),
            "{}",
            log.log_info.log_name
        );
    }
}

/// Every known log's key makes a CTLogVerifier, as UpdateCtLogList needs to keep it.
#[test]
fn known_log_keys_make_verifiers() {
    for log in get_known_logs() {
        assert!(
            CtLogVerifier::create(log.log_key, log.log_name.into()).is_some(),
            "{}",
            log.log_name
        );
    }
}
