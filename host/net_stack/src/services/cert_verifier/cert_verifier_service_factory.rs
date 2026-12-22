//! Chromium services/cert_verifier/cert_verifier_service_factory.cc at 159.0.8154.112, its CT half: the log
//! list Chrome hands the certificate verifier (network::mojom::CTLogInfo) turned into the logs MultiLogCTVerifier
//! checks SCTs against and the ChromeCTPolicyEnforcer over them. The built-in list it is handed at startup is
//! chrome/browser/net/system_network_context_manager.cc's GetStaticCtLogListMojo, ported beside it because this
//! host has no process boundary between the two and no other list (ct_known_logs.rs says why).

use std::sync::Arc;

use crate::base::features;
use crate::base::time::Time;
use crate::cert::ct_log_verifier::CtLogVerifier;
use crate::components::certificate_transparency::chrome_ct_policy_enforcer::{
    ChromeCtPolicyEnforcer, DisqualifiedLogs, LogInfo, LogInfoMap, OperatorHistoryEntry,
};
use crate::components::certificate_transparency::ct_known_logs::{
    LogType, get_disqualified_logs, get_known_logs,
};
use crate::crypto::fipsmodule::sha::sha256::sha256;

/// network::mojom::CTLogInfo: one log as the browser hands it to the verifier, without the merge delay, which the
/// verifier does not read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CtLogInfo {
    /// The log ID SCTs carry, the SHA-256 of `public_key`.
    pub id: Vec<u8>,
    /// The DER SubjectPublicKeyInfo.
    pub public_key: Vec<u8>,
    /// The readable name, not translated.
    pub name: String,
    /// When the log was disqualified, for a log that is no longer qualified.
    pub disqualified_at: Option<Time>,
    pub current_operator: String,
    /// Each earlier operator and when it stopped.
    pub previous_operators: Vec<(String, Time)>,
    pub log_type: LogType,
}

/// GetStaticCtLogListMojo: the built-in list, each log marked with its disqualification time if it has one.
pub fn get_static_ct_log_list() -> Vec<CtLogInfo> {
    let disqualified_logs = get_disqualified_logs();
    get_known_logs()
        .into_iter()
        .map(|ct_log| {
            let id = sha256(ct_log.log_key).to_vec();
            let disqualified_at = disqualified_logs
                .binary_search_by(|(log_id, _)| log_id.as_slice().cmp(&id))
                .ok()
                .map(|i| disqualified_logs[i].1);
            CtLogInfo {
                id,
                public_key: ct_log.log_key.to_vec(),
                name: ct_log.log_name.to_owned(),
                disqualified_at,
                current_operator: ct_log.current_operator.to_owned(),
                previous_operators: ct_log
                    .previous_operators
                    .iter()
                    .map(|op| (op.name.to_owned(), op.end_time))
                    .collect(),
                log_type: ct_log.log_type,
            }
        })
        .collect()
}

/// ComputeCTLogInfo: the disqualified logs by ID, sorted, with their disqualification times, and every log's
/// operator history and type, by ID, the SHA-256 of its key.
fn compute_ct_log_info(log_list: &[CtLogInfo]) -> (DisqualifiedLogs, LogInfoMap) {
    let mut disqualified_logs = Vec::new();
    let mut log_info = LogInfoMap::new();
    for log in log_list {
        let log_id = sha256(&log.public_key).to_vec();
        if let Some(disqualified_at) = log.disqualified_at {
            disqualified_logs.push((log_id.clone(), disqualified_at));
        }
        log_info.insert(
            log_id,
            LogInfo {
                operator_history: OperatorHistoryEntry {
                    current_operator: log.current_operator.clone(),
                    previous_operators: log.previous_operators.clone(),
                },
                log_type: log.log_type,
            },
        );
    }
    disqualified_logs.sort();
    (disqualified_logs, log_info)
}

/// UpdateCtLogList: a verifier for each log whose key makes one (another is skipped, as Chrome skips it), and
/// the policy enforcer over the whole list, generated at `update_time`.
pub fn update_ct_log_list(
    log_list: &[CtLogInfo],
    update_time: Time,
) -> (Vec<Arc<CtLogVerifier>>, ChromeCtPolicyEnforcer) {
    let ct_logs = log_list
        .iter()
        .filter_map(|log| CtLogVerifier::create(&log.public_key, log.name.clone()))
        .collect();
    let (disqualified_logs, log_info) = compute_ct_log_info(log_list);
    let ct_policy_enforcer = ChromeCtPolicyEnforcer::new(
        update_time,
        disqualified_logs,
        log_info,
        features::ENFORCE_ONE_RFC6962_CT_POLICY,
    );
    (ct_logs, ct_policy_enforcer)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cert::ct_policy_enforcer::CtPolicyEnforcer;
    use crate::components::certificate_transparency::ct_known_logs::get_log_list_timestamp;

    /// The built-in list becomes a verifier for every log and an enforcer that knows the retired ones, timely
    /// for 70 days from the list's date.
    #[test]
    fn static_list_makes_every_log_and_its_disqualifications() {
        let log_list = get_static_ct_log_list();
        assert_eq!(log_list.len(), get_known_logs().len());
        let (ct_logs, enforcer) = update_ct_log_list(&log_list, get_log_list_timestamp());
        assert_eq!(ct_logs.len(), log_list.len());
        for log in &log_list {
            assert_eq!(log.id, sha256(&log.public_key));
            assert_eq!(
                enforcer.get_log_disqualification_time(&log.id),
                log.disqualified_at
            );
        }
        let disqualified: Vec<_> = log_list.iter().filter_map(|l| l.disqualified_at).collect();
        assert_eq!(disqualified.len(), get_disqualified_logs().len());
        let list_date = get_log_list_timestamp();
        assert!(
            enforcer.is_log_data_timely(list_date + crate::base::time::TimeDelta::from_days(69))
        );
        assert!(
            !enforcer.is_log_data_timely(list_date + crate::base::time::TimeDelta::from_days(70))
        );
    }
}
