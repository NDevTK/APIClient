//! Chromium components/certificate_transparency/ct_known_logs.cc at 159.0.8154.112: the log list Chrome builds
//! in, every log that is or was qualified.
//!
//! The list is data/log_list_inc.rs, which engine/ct_known_logs_list.mjs generates from log_list.json at the
//! followed tag, so it is a build constant, as the Chrome Root Store is (docs/net-stack-verify-design.md §4):
//! it changes when the followed Chromium does, by regenerating the table. Chrome also replaces it at run time
//! with lists from the PKI Metadata component, which the product does not fetch: that is a request the browser
//! makes, and the unconfigured egress default sends only the page's own acts. A stale table answers
//! CT_POLICY_BUILD_NOT_TIMELY, as a Chrome without component updates does.

use super::data::log_list_inc::{CT_LOG_LIST, DISQUALIFIED_CT_LOG_LIST, LOG_LIST_TIMESTAMP};
use crate::base::time::Time;

/// PreviousOperatorEntry: an operator that ran a log until `end_time`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PreviousOperatorEntry {
    pub name: &'static str,
    pub end_time: Time,
}

/// LogType: which specification a log implements (network::mojom::CTLogInfo::LogType's values).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogType {
    Unspecified = 0,
    /// RFC 6962.
    Rfc6962 = 1,
    /// The Static CT API (C2SP static-ct-api).
    StaticCtApi = 2,
}

/// CTLogInfo: one log as the list states it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CtLogInfo {
    /// The DER SubjectPublicKeyInfo; the log's ID is its SHA-256.
    pub log_key: &'static [u8],
    /// The log's readable name, not translated.
    pub log_name: &'static str,
    pub log_type: LogType,
    pub current_operator: &'static str,
    /// The earlier operators, in the order they stopped.
    pub previous_operators: &'static [PreviousOperatorEntry],
}

/// DisqualifiedCTLogInfo: a retired log. An SCT embedded in a certificate issued after `disqualification_date`
/// counts towards no uniqueness or freshness requirement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DisqualifiedCtLogInfo {
    /// The SHA-256 of `log_info.log_key`.
    pub log_id: [u8; 32],
    pub log_info: CtLogInfo,
    pub disqualification_date: Time,
}

/// GetLogListTimestamp: when the list was last updated.
pub fn get_log_list_timestamp() -> Time {
    LOG_LIST_TIMESTAMP
}

/// GetKnownLogs: the qualified logs, then the disqualified ones; get_disqualified_logs says which are which.
pub fn get_known_logs() -> Vec<CtLogInfo> {
    CT_LOG_LIST
        .iter()
        .copied()
        .chain(DISQUALIFIED_CT_LOG_LIST.iter().map(|log| log.log_info))
        .collect()
}

/// GetDisqualifiedLogs: each disqualified log's ID and disqualification time, sorted by ID.
pub fn get_disqualified_logs() -> Vec<([u8; 32], Time)> {
    DISQUALIFIED_CT_LOG_LIST
        .iter()
        .map(|log| (log.log_id, log.disqualification_date))
        .collect()
}
