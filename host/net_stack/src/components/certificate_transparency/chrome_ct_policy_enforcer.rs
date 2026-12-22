//! Chromium components/certificate_transparency/chrome_ct_policy_enforcer.cc at 159.0.8154.112: the CT policy
//! Chrome enforces ("Certificate Transparency in Chrome", the on-or-after 15 April 2022 policy), over the log
//! list's disqualifications, operators and log types.
//!
//! Named residual. Not covered: the CERT_CT_COMPLIANCE_CHECKED NetLog event, as the stack has no NetLog. Next
//! diff: the NetLog, with the verifier's own. Absence shows as a net-export log of this stack lacking each
//! compliance verdict and the log list date it was reached with.

use std::collections::BTreeMap;

use super::ct_known_logs::LogType;
use crate::base::time::{Time, TimeDelta};
use crate::cert::ct_policy_enforcer::CtPolicyEnforcer;
use crate::cert::ct_policy_status::CtPolicyCompliance;
use crate::cert::signed_certificate_timestamp::{Origin, SctList, SignedCertificateTimestamp};
use crate::cert::x509_certificate::X509Certificate;
use crate::ssl::bytestring::Cbs;

/// kExtensionTypeLeafIndex: a Static CT API log's leaf_index SCT extension (C2SP static-ct-api, "SCT
/// Extension").
const EXTENSION_TYPE_LEAF_INDEX: u8 = 0;

/// OperatorHistoryEntry: who runs a log now, and who ran it until when.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OperatorHistoryEntry {
    pub current_operator: String,
    /// Each earlier operator and when it stopped, in the order they stopped.
    pub previous_operators: Vec<(String, Time)>,
}

/// LogInfo: what the policy reads of a log.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogInfo {
    pub operator_history: OperatorHistoryEntry,
    pub log_type: LogType,
}

/// Each disqualified log's ID, the SHA-256 of its key, and when it was disqualified, sorted by ID.
pub type DisqualifiedLogs = Vec<(Vec<u8>, Time)>;

/// Every known log's LogInfo, by ID.
pub type LogInfoMap = BTreeMap<Vec<u8>, LogInfo>;

/// IsValidLeafIndexExtension: a leaf_index is five bytes, and any value is valid.
fn is_valid_leaf_index_extension(extension_data: &mut Cbs<'_>) -> bool {
    extension_data.get_bytes(5).is_some()
}

/// HasValidLeafIndex: whether `sct`'s extensions, wherever in them, hold exactly one leaf_index, and it is
/// valid. Extensions that do not parse hold none.
fn has_valid_leaf_index(sct: &SignedCertificateTimestamp) -> bool {
    let mut extension_cbs = Cbs::new(&sct.extensions);
    let mut found = None;
    while !extension_cbs.is_empty() {
        let (Some(extension_type), Some(mut extension_data)) = (
            extension_cbs.get_u8(),
            extension_cbs.get_u16_length_prefixed(),
        ) else {
            return false;
        };
        if extension_type == EXTENSION_TYPE_LEAF_INDEX {
            if found.is_some() {
                return false;
            }
            found = Some(is_valid_leaf_index_extension(&mut extension_data));
        }
    }
    found == Some(true)
}

/// ChromeCTPolicyEnforcer: Chrome's policy, for use only where the log list is kept up to date.
#[derive(Debug)]
pub struct ChromeCtPolicyEnforcer {
    disqualified_logs: DisqualifiedLogs,
    log_info: LogInfoMap,
    /// When the two lists above were generated.
    log_list_date: Time,
    /// Whether one SCT must come from an RFC 6962 log (kEnforceOneRfc6962CtPolicy).
    enforce_one_rfc6962_ct_policy: bool,
}

impl ChromeCtPolicyEnforcer {
    /// ChromeCTPolicyEnforcer: `disqualified_logs` must be sorted by log ID.
    pub fn new(
        log_list_date: Time,
        disqualified_logs: DisqualifiedLogs,
        log_info: LogInfoMap,
        enforce_one_rfc6962_ct_policy: bool,
    ) -> Self {
        debug_assert!(
            disqualified_logs.is_sorted_by(|a, b| a.0 <= b.0),
            "the disqualified logs are sorted by log ID"
        );
        Self {
            disqualified_logs,
            log_info,
            log_list_date,
            enforce_one_rfc6962_ct_policy,
        }
    }

    /// IsLogDisqualified: the log's disqualification time, if it has one, and whether `current_time` is past it.
    pub(super) fn is_log_disqualified(
        &self,
        log_id: &[u8],
        current_time: Time,
    ) -> (bool, Option<Time>) {
        let disqualification_date = self.get_log_disqualification_time(log_id);
        (
            disqualification_date.is_some_and(|date| current_time >= date),
            disqualification_date,
        )
    }

    /// GetOperatorForLog: who ran the log at `timestamp`.
    fn get_operator_for_log(&self, log_id: &[u8], timestamp: Time) -> &str {
        let log_history = &self.log_info(log_id).operator_history;
        log_history
            .previous_operators
            .iter()
            .find(|(_, end_time)| timestamp < *end_time)
            .map_or(&log_history.current_operator, |(name, _)| name)
    }

    /// GetLogType.
    fn get_log_type(&self, log_id: &[u8]) -> LogType {
        self.log_info(log_id).log_type
    }

    /// A verified SCT's log, which the log list names, since only a known log's SCT verifies.
    fn log_info(&self, log_id: &[u8]) -> &LogInfo {
        self.log_info
            .get(log_id)
            .expect("a verified SCT's log is in the log list the enforcer was given")
    }

    /// CheckCTPolicyCompliance: the on-or-after 15 April 2022 policy.
    fn check_ct_policy_compliance(
        &self,
        cert: &X509Certificate,
        verified_scts: &SctList,
        current_time: Time,
    ) -> CtPolicyCompliance {
        // A certificate outside the parsable range is refused.
        if cert.valid_start().is_null()
            || cert.valid_expiry().is_null()
            || cert.valid_start().is_max()
            || cert.valid_expiry().is_max()
        {
            return CtPolicyCompliance::NotEnoughScts;
        }

        // The issuance date is the earliest SCT from a log not disqualified now, whatever its origin: a TLS or
        // OCSP SCT covers the issued certificate, which exists only after its precertificate was logged.
        let issuance_date = verified_scts
            .iter()
            .filter(|sct| !self.is_log_disqualified(&sct.log_id, current_time).0)
            .map(|sct| sct.timestamp)
            .fold(Time::MAX, Time::min);

        let mut has_valid_embedded_sct = false;
        let mut has_valid_nonembedded_sct = false;
        let mut has_diverse_log_operators = false;
        let mut has_rfc6962_log = false;
        let mut embedded_log_ids: Vec<&[u8]> = Vec::new();
        let mut first_seen_operator = "";
        for sct in verified_scts {
            let (is_disqualified, disqualification_date) =
                self.is_log_disqualified(&sct.log_id, current_time);
            // A TLS or OCSP SCT counts only from a log qualified at the time of check.
            if is_disqualified && sct.origin != Origin::Embedded {
                continue;
            }
            let log_type = self.get_log_type(&sct.log_id);
            if log_type == LogType::StaticCtApi && !has_valid_leaf_index(sct) {
                continue;
            }

            if sct.origin != Origin::Embedded {
                has_valid_nonembedded_sct = true;
            } else {
                has_valid_embedded_sct |= !is_disqualified;
                // A disqualified log's SCT counts towards the quorum only if both the certificate and the SCT
                // predate the disqualification.
                if !is_disqualified
                    || disqualification_date
                        .is_some_and(|date| issuance_date < date && sct.timestamp < date)
                {
                    embedded_log_ids.push(&sct.log_id);
                }
            }

            if !has_diverse_log_operators {
                let sct_operator = self.get_operator_for_log(&sct.log_id, sct.timestamp);
                if first_seen_operator.is_empty() {
                    first_seen_operator = sct_operator;
                } else {
                    has_diverse_log_operators |= first_seen_operator != sct_operator;
                }
            }

            if self.enforce_one_rfc6962_ct_policy {
                has_rfc6962_log |= matches!(log_type, LogType::Rfc6962 | LogType::Unspecified);
            }
        }

        // Option 1: a TLS or OCSP SCT from a log qualified now, and SCTs from two operators by any method. The
        // issuance date does not matter, as such SCTs can be replaced at any time.
        if has_valid_nonembedded_sct
            && has_diverse_log_operators
            && (!self.enforce_one_rfc6962_ct_policy || has_rfc6962_log)
        {
            return CtPolicyCompliance::CompliesViaScts;
        }

        // Option 2: an embedded SCT from a log qualified now ...
        if !has_valid_embedded_sct {
            // Signal the error most easily fixed.
            return if has_valid_nonembedded_sct {
                CtPolicyCompliance::NotDiverseScts
            } else {
                CtPolicyCompliance::NotEnoughScts
            };
        }
        // ... and SCTs from two operators ...
        if !has_diverse_log_operators {
            return CtPolicyCompliance::NotDiverseScts;
        }
        // ... one of them from an RFC 6962 log ...
        if self.enforce_one_rfc6962_ct_policy && !has_rfc6962_log {
            return CtPolicyCompliance::NotDiverseScts;
        }
        // ... and embedded SCTs from as many distinct once-or-currently qualified logs as Table 1 of the policy
        // asks: three for a lifetime over 180 days, else two.
        let lifetime = cert.valid_expiry() - cert.valid_start();
        let num_required_embedded_scts = if lifetime > TimeDelta::from_days(180) {
            3
        } else {
            2
        };
        embedded_log_ids.sort_unstable();
        embedded_log_ids.dedup();
        if embedded_log_ids.len() >= num_required_embedded_scts {
            return CtPolicyCompliance::CompliesViaScts;
        }

        if has_valid_nonembedded_sct {
            CtPolicyCompliance::NotDiverseScts
        } else {
            CtPolicyCompliance::NotEnoughScts
        }
    }
}

impl CtPolicyEnforcer for ChromeCtPolicyEnforcer {
    /// CheckCompliance: no certificate complies while the log data is not timely, since a log may have been
    /// pulled since.
    fn check_compliance(
        &self,
        cert: &X509Certificate,
        verified_scts: &SctList,
        current_time: Time,
    ) -> CtPolicyCompliance {
        if !self.is_log_data_timely(current_time) {
            return CtPolicyCompliance::BuildNotTimely;
        }
        self.check_ct_policy_compliance(cert, verified_scts, current_time)
    }

    /// GetLogDisqualificationTime: `log_id` is a SHA-256.
    fn get_log_disqualification_time(&self, log_id: &[u8]) -> Option<Time> {
        assert_eq!(log_id.len(), 32, "a log ID is a SHA-256");
        self.disqualified_logs
            .binary_search_by(|(id, _)| id.as_slice().cmp(log_id))
            .ok()
            .map(|i| self.disqualified_logs[i].1)
    }

    fn is_ct_enabled(&self) -> bool {
        true
    }

    /// IsLogDataTimely: built-in information is timely for ten weeks.
    fn is_log_data_timely(&self, current_time: Time) -> bool {
        (current_time - self.log_list_date).in_days() < 70
    }
}
