//! Chromium net/cert/ct_policy_enforcer.h and .cc at 159.0.8154.112: the interface that applies a CT policy, and
//! DefaultCTPolicyEnforcer.

use super::ct_policy_status::CtPolicyCompliance;
use super::signed_certificate_timestamp::SctList;
use super::x509_certificate::X509Certificate;
use crate::base::time::Time;

/// CTPolicyEnforcer.
pub trait CtPolicyEnforcer {
    /// CheckCompliance: whether `cert`, with `verified_scts` (well formed, from known logs, and applying to
    /// it), complies.
    fn check_compliance(
        &self,
        cert: &X509Certificate,
        verified_scts: &SctList,
        current_time: Time,
    ) -> CtPolicyCompliance;

    /// GetLogDisqualificationTime: when the log whose SPKI hashes to `log_id` was disqualified, if it was.
    fn get_log_disqualification_time(&self, log_id: &[u8]) -> Option<Time>;

    /// IsCtEnabled.
    fn is_ct_enabled(&self) -> bool;

    /// IsLogDataTimely: whether the log list is fresh enough at `current_time`.
    fn is_log_data_timely(&self, current_time: Time) -> bool;
}

/// DefaultCTPolicyEnforcer: CT disabled, every certificate CT_POLICY_BUILD_NOT_TIMELY.
pub struct DefaultCtPolicyEnforcer;

impl CtPolicyEnforcer for DefaultCtPolicyEnforcer {
    fn check_compliance(
        &self,
        _cert: &X509Certificate,
        _verified_scts: &SctList,
        _current_time: Time,
    ) -> CtPolicyCompliance {
        CtPolicyCompliance::BuildNotTimely
    }

    fn get_log_disqualification_time(&self, _log_id: &[u8]) -> Option<Time> {
        None
    }

    fn is_ct_enabled(&self) -> bool {
        false
    }

    fn is_log_data_timely(&self, _current_time: Time) -> bool {
        false
    }
}
