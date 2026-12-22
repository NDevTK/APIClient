//! components/certificate_transparency/chrome_ct_policy_enforcer_unittest.cc at 159.0.8154.112, case for case.
//! The tests' base::Time::Now() is a fixed time after every SCT they make, and UpdatedSCTRequirements' self-signed
//! certificates come from CertBuilder with the validity each case sets.

use std::collections::BTreeMap;
use std::sync::Arc;

use super::chrome_ct_policy_enforcer::{ChromeCtPolicyEnforcer, LogInfo, OperatorHistoryEntry};
use super::ct_known_logs::{LogType, get_disqualified_logs};
use crate::base::time::{Time, TimeDelta};
use crate::cert::ct_policy_enforcer::CtPolicyEnforcer;
use crate::cert::ct_policy_status::CtPolicyCompliance;
use crate::cert::signed_certificate_timestamp::{
    DigitallySigned, HashAlgorithm, Origin, SctList, SignatureAlgorithm, SignedCertificateTimestamp,
};
use crate::cert::time_conversions::generalized_time_to_time;
use crate::cert::x509_certificate::X509Certificate;
use crate::pki::parse_values::GeneralizedTime;
use crate::test::cert_builder::CertBuilder;
use crate::test::ct_test_util::get_der_encoded_x509_cert;

/// kTestLogID.
const TEST_LOG_ID: [u8; 32] = [
    0x68, 0xf6, 0x98, 0xf8, 0x1f, 0x64, 0x82, 0xbe, 0x3a, 0x8c, 0xee, 0xb9, 0x28, 0x1d, 0x4c, 0xfc,
    0x71, 0x51, 0x5d, 0x67, 0x93, 0xd4, 0x44, 0xd1, 0x0a, 0x67, 0xac, 0xbb, 0x4f, 0x4f, 0xfb, 0xc4,
];

/// kModifiedTestLogID: kTestLogID with its last two bytes changed.
const MODIFIED_TEST_LOG_ID: [u8; 32] = [
    0x68, 0xf6, 0x98, 0xf8, 0x1f, 0x64, 0x82, 0xbe, 0x3a, 0x8c, 0xee, 0xb9, 0x28, 0x1d, 0x4c, 0xfc,
    0x71, 0x51, 0x5d, 0x67, 0x93, 0xd4, 0x44, 0xd1, 0x0a, 0x67, 0xac, 0xbb, 0x4f, 0x4f, 0x4f, 0xf4,
];

/// kTestRetiredLogID.
const TEST_RETIRED_LOG_ID: [u8; 32] = [
    0xcd, 0xb5, 0x17, 0x9b, 0x7f, 0xc1, 0xc0, 0x46, 0xfe, 0xea, 0x31, 0x13, 0x6a, 0x3f, 0x8f, 0x00,
    0x2e, 0x61, 0x82, 0xfa, 0xf8, 0x89, 0x6f, 0xec, 0xc8, 0xb2, 0xf5, 0xb5, 0xab, 0x60, 0x49, 0x00,
];

/// kExtensionWithLeafIndex: a Static CT API leaf_index of 42.
const EXTENSION_WITH_LEAF_INDEX: &[u8] = &[0x00, 0x00, 0x05, 0x00, 0x00, 0x00, 0x00, 0x2a];
/// kExtensionWithLeafIndex2: a valid leaf_index in second place.
const EXTENSION_WITH_LEAF_INDEX2: &[u8] = &[
    0x01, 0x00, 0x05, 0x00, 0x00, 0x00, 0x00, 0x63, 0x00, 0x00, 0x05, 0x00, 0x00, 0x00, 0x00, 0x63,
];
/// kExtensionWithoutLeafIndex.
const EXTENSION_WITHOUT_LEAF_INDEX: &[u8] = &[0x05, 0x00, 0x05, 0x00, 0x00, 0x00, 0x00, 0x2a];
/// kExtensionWithMultipleLeafIndexes.
const EXTENSION_WITH_MULTIPLE_LEAF_INDEXES: &[u8] = &[
    0x01, 0x00, 0x05, 0x00, 0x00, 0x00, 0x00, 0x63, 0x00, 0x00, 0x05, 0x00, 0x00, 0x00, 0x00, 0x63,
    0x00, 0x00, 0x05, 0x00, 0x00, 0x00, 0x00, 0x63,
];

/// The tests' base::Time::Now(): December 2025, after every SCT and disqualification below.
fn now() -> Time {
    Time::from_time_t(1_765_000_000)
}

/// base::Time::FromUTCExploded of a date and time.
fn utc(year: u16, month: u8, day: u8, hours: u8, minutes: u8, seconds: u8) -> Time {
    generalized_time_to_time(&GeneralizedTime {
        year,
        month,
        day,
        hours,
        minutes,
        seconds,
    })
    .expect("a valid time")
}

/// An SCT with every field the policy does not read at its default.
fn sct(origin: Origin, log_id: Vec<u8>, timestamp: Time) -> SignedCertificateTimestamp {
    SignedCertificateTimestamp {
        log_id,
        timestamp,
        extensions: Vec::new(),
        signature: DigitallySigned {
            hash_algorithm: HashAlgorithm::None,
            signature_algorithm: SignatureAlgorithm::Anonymous,
            signature_data: Vec::new(),
        },
        origin,
        log_description: String::new(),
    }
}

/// ChromeCTPolicyEnforcerTest's fixture; the log list date is now().
struct Fixture {
    chain: Arc<X509Certificate>,
}

fn set_up() -> Fixture {
    Fixture {
        chain: X509Certificate::create_from_buffer(get_der_encoded_x509_cert().into(), Vec::new())
            .expect("the test certificate parses"),
    }
}

fn make_enforcer(
    disqualified_logs: Vec<(Vec<u8>, Time)>,
    log_info: BTreeMap<Vec<u8>, LogInfo>,
) -> ChromeCtPolicyEnforcer {
    ChromeCtPolicyEnforcer::new(now(), disqualified_logs, log_info, true)
}

fn make_enforcer_with(
    disqualified_logs: Vec<(Vec<u8>, Time)>,
    log_info: BTreeMap<Vec<u8>, LogInfo>,
    enforce_one_rfc6962_ct_policy: bool,
) -> ChromeCtPolicyEnforcer {
    ChromeCtPolicyEnforcer::new(
        now(),
        disqualified_logs,
        log_info,
        enforce_one_rfc6962_ct_policy,
    )
}

/// The built-in disqualified logs, as GetDisqualifiedLogs gives them.
fn built_in_disqualified_logs() -> Vec<(Vec<u8>, Time)> {
    get_disqualified_logs()
        .into_iter()
        .map(|(id, time)| (id.to_vec(), time))
        .collect()
}

/// FillListWithSCTsOfOrigin: `num_scts` SCTs timestamped 15 April 2022, the i-th from desired_log_keys[i] or
/// else from the log whose ID is 32 bytes of i.
fn fill_list_with_scts_of_origin(
    desired_origin: Origin,
    num_scts: usize,
    desired_log_keys: &[Vec<u8>],
    verified_scts: &mut Vec<SignedCertificateTimestamp>,
) {
    for i in 0..num_scts {
        let log_id = desired_log_keys
            .get(i)
            .cloned()
            .unwrap_or_else(|| vec![i as u8; 32]);
        verified_scts.push(sct(desired_origin, log_id, utc(2022, 4, 15, 0, 0, 0)));
    }
}

/// FillListWithSCTsOfOrigin with kTestLogID as the first log.
fn fill_with_test_log(
    desired_origin: Origin,
    num_scts: usize,
    verified_scts: &mut Vec<SignedCertificateTimestamp>,
) {
    fill_list_with_scts_of_origin(
        desired_origin,
        num_scts,
        &[TEST_LOG_ID.to_vec()],
        verified_scts,
    );
}

/// AddDisqualifiedLogSCT: an SCT from a log retired 16 April 2022, timestamped an hour after or before; answers
/// the retired log's entry.
fn add_disqualified_log_sct(
    desired_origin: Origin,
    timestamp_after_disqualification_date: bool,
    verified_scts: &mut Vec<SignedCertificateTimestamp>,
) -> (Vec<u8>, Time) {
    let retirement_time = utc(2022, 4, 16, 0, 0, 0);
    let timestamp = if timestamp_after_disqualification_date {
        retirement_time + TimeDelta::from_seconds(3600)
    } else {
        retirement_time - TimeDelta::from_seconds(3600)
    };
    verified_scts.push(sct(desired_origin, TEST_RETIRED_LOG_ID.to_vec(), timestamp));
    (TEST_RETIRED_LOG_ID.to_vec(), retirement_time)
}

/// FillOperatorHistoryWithDiverseOperators: the i-th SCT's log run by "Operator i", an RFC 6962 log.
fn fill_operator_history_with_diverse_operators(
    scts: &[SignedCertificateTimestamp],
    log_info: &mut BTreeMap<Vec<u8>, LogInfo>,
) {
    for (i, sct) in scts.iter().enumerate() {
        log_info.insert(
            sct.log_id.clone(),
            LogInfo {
                operator_history: OperatorHistoryEntry {
                    current_operator: format!("Operator {i}"),
                    previous_operators: Vec::new(),
                },
                log_type: LogType::Rfc6962,
            },
        );
    }
}

/// Every SCT's log run by `operator`, an RFC 6962 log.
fn same_operator(
    scts: &[SignedCertificateTimestamp],
    operator: &str,
) -> BTreeMap<Vec<u8>, LogInfo> {
    scts.iter()
        .map(|sct| {
            (
                sct.log_id.clone(),
                LogInfo {
                    operator_history: OperatorHistoryEntry {
                        current_operator: operator.to_owned(),
                        previous_operators: Vec::new(),
                    },
                    log_type: LogType::Rfc6962,
                },
            )
        })
        .collect()
}

fn sct_list(scts: &[SignedCertificateTimestamp]) -> SctList {
    scts.iter().cloned().map(Arc::new).collect()
}

fn check(
    enforcer: &ChromeCtPolicyEnforcer,
    cert: &X509Certificate,
    scts: &[SignedCertificateTimestamp],
) -> CtPolicyCompliance {
    enforcer.check_compliance(cert, &sct_list(scts), now())
}

/// The one SCT from kTestLogID, or from a disqualified log before or after its disqualification, delivered as
/// `origin`, gives `expected` with diverse operators.
fn one_and_disqualified(
    f: &Fixture,
    origin: Origin,
    after: bool,
    expected: CtPolicyCompliance,
    other_origin: Origin,
) {
    let mut scts = Vec::new();
    fill_with_test_log(other_origin, 1, &mut scts);
    let disqualified_log = add_disqualified_log_sct(origin, after, &mut scts);
    let mut log_info = BTreeMap::new();
    fill_operator_history_with_diverse_operators(&scts, &mut log_info);
    let enforcer = make_enforcer(vec![disqualified_log], log_info);
    assert_eq!(
        check(&enforcer, &f.chain, &scts),
        expected,
        "{origin:?} after={after}"
    );
}

/// DoesNotConformToCTPolicyNotEnoughFreshSCTs: the results are the same before and after disqualification,
/// whatever the delivery.
#[test]
fn does_not_conform_to_ct_policy_not_enough_fresh_scts() {
    let f = set_up();
    for after in [false, true] {
        one_and_disqualified(
            &f,
            Origin::FromTlsExtension,
            after,
            CtPolicyCompliance::NotDiverseScts,
            Origin::FromTlsExtension,
        );
        one_and_disqualified(
            &f,
            Origin::Embedded,
            after,
            CtPolicyCompliance::NotEnoughScts,
            Origin::Embedded,
        );
    }
}

/// ConformsToCTPolicyWithMixOfEmbeddedAndNonEmbedded: a TLS SCT and an embedded one from a disqualified log,
/// which counts towards diversity before and after its disqualification.
#[test]
fn conforms_to_ct_policy_with_mix_of_embedded_and_non_embedded() {
    let f = set_up();
    for after in [false, true] {
        one_and_disqualified(
            &f,
            Origin::Embedded,
            after,
            CtPolicyCompliance::CompliesViaScts,
            Origin::FromTlsExtension,
        );
    }
}

#[test]
fn conforms_to_ct_policy_with_non_embedded_scts() {
    let f = set_up();
    let mut scts = Vec::new();
    fill_with_test_log(Origin::FromTlsExtension, 2, &mut scts);
    let mut log_info = BTreeMap::new();
    fill_operator_history_with_diverse_operators(&scts, &mut log_info);
    let enforcer = make_enforcer(built_in_disqualified_logs(), log_info);
    assert_eq!(
        check(&enforcer, &f.chain, &scts),
        CtPolicyCompliance::CompliesViaScts
    );
}

/// EnforcementDisabledByBinaryAge: 71 days after the log list, no certificate complies.
#[test]
fn enforcement_disabled_by_binary_age() {
    let f = set_up();
    let mut scts = Vec::new();
    fill_with_test_log(Origin::FromTlsExtension, 2, &mut scts);
    let mut log_info = BTreeMap::new();
    fill_operator_history_with_diverse_operators(&scts, &mut log_info);
    let enforcer = make_enforcer(built_in_disqualified_logs(), log_info);
    assert_eq!(
        check(&enforcer, &f.chain, &scts),
        CtPolicyCompliance::CompliesViaScts
    );
    assert_eq!(
        enforcer.check_compliance(&f.chain, &sct_list(&scts), now() + TimeDelta::from_days(71)),
        CtPolicyCompliance::BuildNotTimely
    );
}

/// ConformsToCTPolicyWithEmbeddedSCTs: the chain is valid for 10 years, over 180 days, so needs 3 SCTs.
#[test]
fn conforms_to_ct_policy_with_embedded_scts() {
    let f = set_up();
    let mut scts = Vec::new();
    fill_with_test_log(Origin::Embedded, 3, &mut scts);
    let mut log_info = BTreeMap::new();
    fill_operator_history_with_diverse_operators(&scts, &mut log_info);
    let enforcer = make_enforcer(built_in_disqualified_logs(), log_info);
    assert_eq!(
        check(&enforcer, &f.chain, &scts),
        CtPolicyCompliance::CompliesViaScts
    );
}

/// One log's SCT delivered by `first`, another's by `second`.
fn pooled(first: Origin, second: Origin) -> CtPolicyCompliance {
    let f = set_up();
    let mut scts = Vec::new();
    fill_list_with_scts_of_origin(first, 1, &[TEST_LOG_ID.to_vec()], &mut scts);
    fill_list_with_scts_of_origin(second, 1, &[vec![1; 32]], &mut scts);
    let mut log_info = BTreeMap::new();
    fill_operator_history_with_diverse_operators(&scts, &mut log_info);
    let enforcer = make_enforcer(built_in_disqualified_logs(), log_info);
    check(&enforcer, &f.chain, &scts)
}

#[test]
fn conforms_to_ct_policy_with_pooled_non_embedded_scts() {
    assert_eq!(
        pooled(Origin::FromOcspResponse, Origin::FromTlsExtension),
        CtPolicyCompliance::CompliesViaScts
    );
}

#[test]
fn conforms_to_ct_policy_with_pooled_embedded_scts() {
    assert_eq!(
        pooled(Origin::Embedded, Origin::FromOcspResponse),
        CtPolicyCompliance::CompliesViaScts
    );
}

#[test]
fn does_not_conform_to_ct_policy_not_enough_scts() {
    let f = set_up();
    let mut scts = Vec::new();
    fill_with_test_log(Origin::Embedded, 2, &mut scts);
    let mut log_info = BTreeMap::new();
    fill_operator_history_with_diverse_operators(&scts, &mut log_info);
    let enforcer = make_enforcer(built_in_disqualified_logs(), log_info);
    assert_eq!(
        check(&enforcer, &f.chain, &scts),
        CtPolicyCompliance::NotEnoughScts
    );
}

#[test]
fn conforms_with_disqualified_log_before_disqualification_date() {
    let f = set_up();
    let mut scts = Vec::new();
    fill_list_with_scts_of_origin(Origin::Embedded, 1, &[TEST_LOG_ID.to_vec()], &mut scts);
    fill_list_with_scts_of_origin(Origin::Embedded, 1, &[], &mut scts);
    let disqualified_log = add_disqualified_log_sct(Origin::Embedded, false, &mut scts);
    let mut log_info = BTreeMap::new();
    fill_operator_history_with_diverse_operators(&scts, &mut log_info);
    let enforcer = make_enforcer(vec![disqualified_log], log_info);
    assert_eq!(
        check(&enforcer, &f.chain, &scts),
        CtPolicyCompliance::CompliesViaScts
    );
}

#[test]
fn does_not_conform_with_disqualified_log_after_disqualification_date() {
    let f = set_up();
    let mut scts = Vec::new();
    // The required number less one of valid SCTs.
    fill_with_test_log(Origin::Embedded, 2, &mut scts);
    let disqualified_log = add_disqualified_log_sct(Origin::Embedded, true, &mut scts);
    let mut log_info = BTreeMap::new();
    fill_operator_history_with_diverse_operators(&scts, &mut log_info);
    let enforcer = make_enforcer(vec![disqualified_log], log_info);
    assert_eq!(
        check(&enforcer, &f.chain, &scts),
        CtPolicyCompliance::NotEnoughScts
    );
}

#[test]
fn does_not_conform_with_issuance_date_after_disqualification_date() {
    let f = set_up();
    let mut scts = Vec::new();
    let disqualified_log = add_disqualified_log_sct(Origin::Embedded, true, &mut scts);
    fill_with_test_log(Origin::Embedded, 2, &mut scts);
    // Every SCT after the disqualification.
    let first_timestamp = scts[0].timestamp;
    for sct in &mut scts[1..] {
        sct.timestamp = first_timestamp;
    }
    let mut log_info = BTreeMap::new();
    fill_operator_history_with_diverse_operators(&scts, &mut log_info);
    let enforcer = make_enforcer(vec![disqualified_log], log_info);
    assert_eq!(
        check(&enforcer, &f.chain, &scts),
        CtPolicyCompliance::NotEnoughScts
    );
}

/// IsLogDisqualifiedTimestamp: one log disqualified in the past and one in the future.
#[test]
fn is_log_disqualified_timestamp() {
    let past_disqualification = now() - TimeDelta::from_seconds(3600);
    let future_disqualification = now() + TimeDelta::from_seconds(3600);
    let disqualified_logs = vec![
        (MODIFIED_TEST_LOG_ID.to_vec(), future_disqualification),
        (TEST_LOG_ID.to_vec(), past_disqualification),
    ];
    let enforcer = make_enforcer(disqualified_logs, BTreeMap::new());
    assert_eq!(
        enforcer.is_log_disqualified(&TEST_LOG_ID, now()),
        (true, Some(past_disqualification))
    );
    assert_eq!(
        enforcer.get_log_disqualification_time(&TEST_LOG_ID),
        Some(past_disqualification)
    );
    assert_eq!(
        enforcer.is_log_disqualified(&MODIFIED_TEST_LOG_ID, now()),
        (false, Some(future_disqualification))
    );
    assert_eq!(
        enforcer.get_log_disqualification_time(&MODIFIED_TEST_LOG_ID),
        Some(future_disqualification)
    );
}

/// IsLogDisqualifiedReturnsFalseOnUnknownLog.
#[test]
fn is_log_disqualified_returns_false_on_unknown_log() {
    let enforcer = make_enforcer(
        vec![(
            MODIFIED_TEST_LOG_ID.to_vec(),
            now() - TimeDelta::from_days(1),
        )],
        BTreeMap::new(),
    );
    assert!(!enforcer.is_log_disqualified(&TEST_LOG_ID, now()).0);
    assert_eq!(enforcer.get_log_disqualification_time(&TEST_LOG_ID), None);
}

/// Five embedded SCTs whose logs are all disqualified at `retirement_time`.
fn all_logs_retired_at(retirement_time: Time) -> CtPolicyCompliance {
    let f = set_up();
    let mut scts = Vec::new();
    fill_with_test_log(Origin::Embedded, 5, &mut scts);
    let mut log_info = BTreeMap::new();
    fill_operator_history_with_diverse_operators(&scts, &mut log_info);
    // As fill_with_test_log makes the log IDs.
    let mut disqualified_logs = vec![(TEST_LOG_ID.to_vec(), retirement_time)];
    disqualified_logs.extend((1..5u8).map(|i| (vec![i; 32], retirement_time)));
    disqualified_logs.sort();
    let enforcer = make_enforcer(disqualified_logs, log_info);
    check(&enforcer, &f.chain, &scts)
}

/// ConformsWithCTPolicyFutureRetirementDateLogs.
#[test]
fn conforms_with_ct_policy_future_retirement_date_logs() {
    assert_eq!(
        all_logs_retired_at(now() + TimeDelta::from_seconds(3600)),
        CtPolicyCompliance::CompliesViaScts
    );
}

/// DoesNotConformWithCTPolicyPastRetirementDateLogs.
#[test]
fn does_not_conform_with_ct_policy_past_retirement_date_logs() {
    assert_eq!(
        all_logs_retired_at(now() - TimeDelta::from_seconds(3600)),
        CtPolicyCompliance::NotEnoughScts
    );
}

/// UpdatedSCTRequirements: the number of embedded SCTs a validity period needs.
#[test]
fn updated_sct_requirements() {
    let time_2015_3_25 = utc(2015, 3, 25, 11, 25, 0);
    let time_2015_9_20 = utc(2015, 9, 20, 11, 25, 0);
    let time_2015_9_21 = utc(2015, 9, 21, 11, 25, 0);
    let time_2015_9_21_plus_1s = utc(2015, 9, 21, 11, 25, 1);
    let time_2016_3_25 = utc(2016, 3, 25, 11, 25, 0);
    let test_data = [
        // Valid for -12 months, nonsensical: 2 SCTs.
        (time_2016_3_25, time_2015_3_25, 2),
        // 179 days: 2.
        (time_2015_3_25, time_2015_9_20, 2),
        // Exactly 180 days: 2.
        (time_2015_3_25, time_2015_9_21, 2),
        // Barely over 180 days: 3.
        (time_2015_3_25, time_2015_9_21_plus_1s, 3),
        // Over 180 days: 3.
        (time_2015_3_25, time_2016_3_25, 3),
    ];
    for (i, (validity_start, validity_end, scts_required)) in test_data.into_iter().enumerate() {
        let builder = CertBuilder::new(None);
        builder.set_validity(validity_start, validity_end);
        let cert = builder.get_x509_certificate();
        let mut log_info = BTreeMap::new();
        for j in 0..=scts_required {
            let mut scts = Vec::new();
            fill_list_with_scts_of_origin(Origin::Embedded, j, &[], &mut scts);
            // Each log a different operator, so the SCTs are diverse.
            fill_operator_history_with_diverse_operators(&scts, &mut log_info);
            let enforcer = make_enforcer(built_in_disqualified_logs(), log_info.clone());
            let expected = if j == scts_required {
                CtPolicyCompliance::CompliesViaScts
            } else if j == 1 {
                // A single SCT trips the diversity check.
                CtPolicyCompliance::NotDiverseScts
            } else {
                CtPolicyCompliance::NotEnoughScts
            };
            assert_eq!(
                check(&enforcer, &cert, &scts),
                expected,
                "case {i}: {} days, {scts_required} required, j={j}",
                (validity_end - validity_start).in_days()
            );
        }
    }
}

#[test]
fn does_not_conform_to_ct_policy_all_logs_same_operator() {
    let f = set_up();
    let mut scts = Vec::new();
    fill_list_with_scts_of_origin(Origin::FromTlsExtension, 2, &[], &mut scts);
    let enforcer = make_enforcer(
        built_in_disqualified_logs(),
        same_operator(&scts, "Operator"),
    );
    assert_eq!(
        check(&enforcer, &f.chain, &scts),
        CtPolicyCompliance::NotDiverseScts
    );
}

#[test]
fn conforms_to_ct_policy_different_operators() {
    let f = set_up();
    let mut scts = Vec::new();
    fill_list_with_scts_of_origin(Origin::FromTlsExtension, 2, &[], &mut scts);
    let mut log_info = BTreeMap::new();
    fill_operator_history_with_diverse_operators(&scts, &mut log_info);
    let enforcer = make_enforcer(built_in_disqualified_logs(), log_info);
    assert_eq!(
        check(&enforcer, &f.chain, &scts),
        CtPolicyCompliance::CompliesViaScts
    );
}

/// The second SCT's log gains `previous`, each an operator and its end time relative to the SCT.
fn with_previous_operators(
    log_info: &mut BTreeMap<Vec<u8>, LogInfo>,
    sct: &SignedCertificateTimestamp,
    previous: &[(&str, i64)],
) {
    log_info
        .get_mut(&sct.log_id)
        .expect("the SCT's log")
        .operator_history
        .previous_operators
        .extend(previous.iter().map(|&(name, seconds)| {
            (
                name.to_owned(),
                sct.timestamp + TimeDelta::from_seconds(seconds),
            )
        }));
}

/// ConformsToPolicyDueToOperatorSwitch: one log was another operator's until after its SCT.
#[test]
fn conforms_to_policy_due_to_operator_switch() {
    let f = set_up();
    let mut scts = Vec::new();
    fill_list_with_scts_of_origin(Origin::FromTlsExtension, 2, &[], &mut scts);
    let mut log_info = same_operator(&scts, "Same Operator");
    with_previous_operators(&mut log_info, &scts[1], &[("Different Operator", 1)]);
    let enforcer = make_enforcer(built_in_disqualified_logs(), log_info);
    assert_eq!(
        check(&enforcer, &f.chain, &scts),
        CtPolicyCompliance::CompliesViaScts
    );
}

/// DoesNotConformToPolicyDueToOperatorSwitch: one log was the other's operator's until after its SCT.
#[test]
fn does_not_conform_to_policy_due_to_operator_switch() {
    let f = set_up();
    let mut scts = Vec::new();
    fill_list_with_scts_of_origin(Origin::FromTlsExtension, 2, &[], &mut scts);
    let mut log_info = BTreeMap::new();
    fill_operator_history_with_diverse_operators(&scts, &mut log_info);
    with_previous_operators(&mut log_info, &scts[1], &[("Operator 0", 1)]);
    let enforcer = make_enforcer(built_in_disqualified_logs(), log_info);
    assert_eq!(
        check(&enforcer, &f.chain, &scts),
        CtPolicyCompliance::NotDiverseScts
    );
}

/// MultipleOperatorSwitches: the switch before the SCT is ignored, the one after decides.
#[test]
fn multiple_operator_switches() {
    let f = set_up();
    let mut scts = Vec::new();
    fill_list_with_scts_of_origin(Origin::FromTlsExtension, 2, &[], &mut scts);
    let mut log_info = BTreeMap::new();
    fill_operator_history_with_diverse_operators(&scts, &mut log_info);
    with_previous_operators(
        &mut log_info,
        &scts[1],
        &[("Different Operator", -1), ("Operator 0", 1)],
    );
    let enforcer = make_enforcer(built_in_disqualified_logs(), log_info);
    assert_eq!(
        check(&enforcer, &f.chain, &scts),
        CtPolicyCompliance::NotDiverseScts
    );
}

/// MultipleOperatorSwitchesBeforeSCTTimestamp: every switch predates the SCT, so the current operator counts.
#[test]
fn multiple_operator_switches_before_sct_timestamp() {
    let f = set_up();
    let mut scts = Vec::new();
    fill_list_with_scts_of_origin(Origin::FromTlsExtension, 2, &[], &mut scts);
    let mut log_info = same_operator(&scts, "Same Operator");
    with_previous_operators(
        &mut log_info,
        &scts[1],
        &[
            ("Different Operator", -2),
            ("Yet Another Different Operator", -1),
        ],
    );
    let enforcer = make_enforcer(built_in_disqualified_logs(), log_info);
    assert_eq!(
        check(&enforcer, &f.chain, &scts),
        CtPolicyCompliance::NotDiverseScts
    );
}

/// DoesNotConformToCTPolicyNoRFC6962Log, over a certificate that needs 3 SCTs. An unspecified log type counts as
/// RFC 6962.
#[test]
fn does_not_conform_to_ct_policy_no_rfc6962_log() {
    let f = set_up();
    use CtPolicyCompliance::{CompliesViaScts, NotDiverseScts, NotEnoughScts};
    let test_cases = [
        (LogType::StaticCtApi, false, 2, NotEnoughScts),
        (LogType::StaticCtApi, false, 3, CompliesViaScts),
        (LogType::StaticCtApi, true, 2, NotDiverseScts),
        (LogType::StaticCtApi, true, 3, NotDiverseScts),
        (LogType::Unspecified, false, 2, NotEnoughScts),
        (LogType::Unspecified, false, 3, CompliesViaScts),
        (LogType::Unspecified, true, 2, NotEnoughScts),
        (LogType::Unspecified, true, 3, CompliesViaScts),
    ];
    for (log_type, enforce_one_rfc6962_ct_policy, sct_count, result) in test_cases {
        let mut scts = Vec::new();
        fill_with_test_log(Origin::Embedded, sct_count, &mut scts);
        let mut log_info = BTreeMap::new();
        fill_operator_history_with_diverse_operators(&scts, &mut log_info);
        // Every log of this case's type, and a valid leaf index on every SCT.
        for sct in &mut scts {
            log_info.get_mut(&sct.log_id).expect("filled").log_type = log_type;
            sct.extensions = EXTENSION_WITH_LEAF_INDEX.to_vec();
        }
        let enforcer = make_enforcer_with(
            built_in_disqualified_logs(),
            log_info,
            enforce_one_rfc6962_ct_policy,
        );
        assert_eq!(
            check(&enforcer, &f.chain, &scts),
            result,
            "{log_type:?} enforce_one_rfc6962={enforce_one_rfc6962_ct_policy} scts={sct_count}"
        );
    }
}

/// StaticCTAPILeafIndex's SctInfo list: each SCT's log type and extensions.
type SctInfos = &'static [(LogType, &'static [u8])];

/// StaticCTAPILeafIndex: a Static CT API log's SCT counts only with exactly one valid leaf index; the result is
/// the same with and without the one-RFC-6962-log policy.
#[test]
fn static_ct_api_leaf_index() {
    let f = set_up();
    use CtPolicyCompliance::{CompliesViaScts, NotDiverseScts, NotEnoughScts};
    use LogType::{Rfc6962, StaticCtApi};
    let test_cases: [(&str, SctInfos, CtPolicyCompliance); 8] = [
        (
            "Need at least 3 SCTs for longer lived certs",
            &[(Rfc6962, b""), (StaticCtApi, EXTENSION_WITH_LEAF_INDEX)],
            NotEnoughScts,
        ),
        (
            "Leaf indexes for non-static-CT-API logs should be ignored",
            &[
                (Rfc6962, b""),
                (Rfc6962, EXTENSION_WITH_LEAF_INDEX),
                (Rfc6962, EXTENSION_WITHOUT_LEAF_INDEX),
            ],
            CompliesViaScts,
        ),
        (
            "Static-CT-API logs without leaf indexes should be ignored",
            &[(Rfc6962, b""), (StaticCtApi, b""), (StaticCtApi, b"")],
            NotDiverseScts,
        ),
        (
            "Static-CT-API logs without valid extensions should be ignored",
            &[
                (Rfc6962, b""),
                (StaticCtApi, b"invalidextensionstring"),
                (StaticCtApi, b"anotherone"),
            ],
            NotDiverseScts,
        ),
        (
            "Static-CT-API logs with valid extensions without leaf indexes should be ignored",
            &[
                (Rfc6962, b""),
                (StaticCtApi, EXTENSION_WITH_LEAF_INDEX),
                (StaticCtApi, EXTENSION_WITHOUT_LEAF_INDEX),
            ],
            NotEnoughScts,
        ),
        (
            "Static-CT-API logs with valid extensions with multiple leaf indexes should be ignored",
            &[
                (Rfc6962, b""),
                (StaticCtApi, EXTENSION_WITH_LEAF_INDEX),
                (StaticCtApi, EXTENSION_WITH_MULTIPLE_LEAF_INDEXES),
            ],
            NotEnoughScts,
        ),
        (
            "Valid case with valid leaf index extension",
            &[
                (Rfc6962, b""),
                (StaticCtApi, EXTENSION_WITH_LEAF_INDEX),
                (StaticCtApi, EXTENSION_WITH_LEAF_INDEX),
            ],
            CompliesViaScts,
        ),
        (
            "Valid case with valid leaf index extension where the leaf index is not the first extension",
            &[
                (Rfc6962, b""),
                (StaticCtApi, EXTENSION_WITH_LEAF_INDEX2),
                (StaticCtApi, EXTENSION_WITH_LEAF_INDEX2),
            ],
            CompliesViaScts,
        ),
    ];
    for (name, sct_infos, result) in test_cases {
        let mut scts = Vec::new();
        fill_with_test_log(Origin::Embedded, sct_infos.len(), &mut scts);
        for (sct, (_, extensions)) in scts.iter_mut().zip(sct_infos) {
            sct.extensions = extensions.to_vec();
        }
        let mut log_info = BTreeMap::new();
        fill_operator_history_with_diverse_operators(&scts, &mut log_info);
        for (sct, (log_type, _)) in scts.iter().zip(sct_infos) {
            log_info.get_mut(&sct.log_id).expect("filled").log_type = *log_type;
        }
        for enforce_one_rfc6962_ct_policy in [false, true] {
            let enforcer = make_enforcer_with(
                built_in_disqualified_logs(),
                log_info.clone(),
                enforce_one_rfc6962_ct_policy,
            );
            assert_eq!(
                check(&enforcer, &f.chain, &scts),
                result,
                "{name}, enforce_one_rfc6962={enforce_one_rfc6962_ct_policy}"
            );
        }
    }
}
