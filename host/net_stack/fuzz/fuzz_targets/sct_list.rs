//! net/cert's Certificate Transparency parsers over server bytes: ct_serialization's SCT list, SCT and
//! DigitallySigned decoders, ct_objects_extractor's readers of the SCT list in a certificate and in a stapled
//! OCSP response, MultiLogCTVerifier over all of them, and ChromeCTPolicyEnforcer's reading of the verified SCTs'
//! extensions. The whole input is decoded as each encoding; then it is read as four u16-length-prefixed parts, a
//! certificate, its issuer, a stapled OCSP response and the TLS extension's SCT list, which the verifier checks
//! against Chrome's built-in logs and the policy judges.
//!
//! Nothing panics; an SCT that decodes encodes back to the bytes it was read from unless its timestamp clamped at
//! base::Time::Max; an SCT the verifier passes is from a known log and dated within the grace period; a chain
//! with no verified SCT does not comply.

#![no_main]

use std::sync::{Arc, LazyLock};

use apiclient_net_stack::base::time::TimeDelta;
use apiclient_net_stack::cert::ct_log_verifier::CtLogVerifier;
use apiclient_net_stack::cert::ct_objects_extractor::{
    extract_embedded_sct_list, extract_sct_list_from_ocsp_response, get_precert_signed_entry,
};
use apiclient_net_stack::cert::ct_policy_enforcer::CtPolicyEnforcer;
use apiclient_net_stack::cert::ct_policy_status::CtPolicyCompliance;
use apiclient_net_stack::cert::ct_serialization::{
    decode_digitally_signed, decode_sct_list, decode_signed_certificate_timestamp,
    encode_signed_certificate_timestamp,
};
use apiclient_net_stack::cert::ct_verifier::CtVerifier;
use apiclient_net_stack::cert::multi_log_ct_verifier::MultiLogCtVerifier;
use apiclient_net_stack::cert::sct_status_flags::SctVerifyStatus;
use apiclient_net_stack::cert::signed_certificate_timestamp::Origin;
use apiclient_net_stack::cert::x509_certificate::X509Certificate;
use apiclient_net_stack::components::certificate_transparency::chrome_ct_policy_enforcer::ChromeCtPolicyEnforcer;
use apiclient_net_stack::components::certificate_transparency::ct_known_logs::get_log_list_timestamp;
use apiclient_net_stack::services::cert_verifier::cert_verifier_service_factory::{
    get_static_ct_log_list, update_ct_log_list,
};
use apiclient_net_stack::ssl::bytestring::Cbs;

use libfuzzer_sys::fuzz_target;

/// Chrome's built-in logs and the policy over them, as of the list's own date, so the policy is in force.
static CT: LazyLock<(Vec<Arc<CtLogVerifier>>, ChromeCtPolicyEnforcer)> =
    LazyLock::new(|| update_ct_log_list(&get_static_ct_log_list(), get_log_list_timestamp()));

/// An SCT decoded from the front of `item` encodes back to the bytes it consumed.
fn check_sct(item: &[u8]) {
    let mut cbs = Cbs::new(item);
    let Some(sct) = decode_signed_certificate_timestamp(&mut cbs, Origin::FromTlsExtension) else {
        return;
    };
    let consumed = &item[..item.len() - cbs.len()];
    if !sct.timestamp.is_max() {
        assert_eq!(
            encode_signed_certificate_timestamp(&sct).as_deref(),
            Some(consumed)
        );
    }
}

fuzz_target!(|input: &[u8]| {
    if let Some(items) = decode_sct_list(input) {
        assert!(!items.is_empty());
        items.into_iter().for_each(check_sct);
    }
    check_sct(input);
    let _ = decode_digitally_signed(&mut Cbs::new(input));
    let _ = extract_embedded_sct_list(input);

    let mut reader = Cbs::new(input);
    let (Some(cert), Some(issuer), Some(ocsp), Some(tls)) = (
        reader.get_u16_length_prefixed(),
        reader.get_u16_length_prefixed(),
        reader.get_u16_length_prefixed(),
        reader.get_u16_length_prefixed(),
    ) else {
        return;
    };
    let _ = get_precert_signed_entry(cert.data(), issuer.data());
    let _ = extract_sct_list_from_ocsp_response(issuer.data(), cert.data(), ocsp.data());
    let Some(x509) =
        X509Certificate::create_from_buffer(Arc::from(cert.data()), vec![Arc::from(issuer.data())])
    else {
        return;
    };
    let (logs, policy_enforcer) = &*CT;
    let current_time = get_log_list_timestamp();
    let verifier = MultiLogCtVerifier::new(logs);
    let mut scts = Vec::new();
    verifier.verify(&x509, ocsp.data(), tls.data(), current_time, &mut scts);
    let verified_scts: Vec<_> = scts
        .iter()
        .filter(|sct| sct.status == SctVerifyStatus::Ok)
        .map(|sct| sct.sct.clone())
        .collect();
    for sct in &verified_scts {
        assert!(logs.iter().any(|log| log.key_id() == sct.log_id));
        assert!(sct.timestamp <= current_time + TimeDelta::from_seconds(60));
    }
    let compliance = policy_enforcer.check_compliance(&x509, &verified_scts, current_time);
    if verified_scts.is_empty() {
        assert_eq!(compliance, CtPolicyCompliance::NotEnoughScts);
    }
});
