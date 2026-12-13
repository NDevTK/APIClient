//! Chromium net/cert/cert_verify_proc_builtin.rs over a server's chain: a flags byte, a verification time in
//! seconds since the Unix epoch (8 bytes, big-endian), then u16-length-prefixed DER certificates: the leaf, the
//! intermediates the server sent, and last the anchor, which is not sent. Flags: bit 0, CT enabled; bit 1, the
//! log list timely; bit 2, the anchor a known root; bit 3, the anchor an additional anchor with enforced
//! constraints rather than a system store one; bit 4, a network time a day before; bit 5,
//! VERIFY_DISABLE_NETWORK_FETCHES; bit 6, VERIFY_SXG_CT_REQUIREMENTS. No stapled OCSP response is sent and no
//! revocation flag is set: both reach revocation_checker.rs's residual.
//!
//! Nothing panics; the verified chain starts at the leaf; the answer is OK exactly when cert_status holds no
//! error, with a hash per verified certificate; and a second verification answers the same.

#![no_main]

use std::rc::Rc;
use std::sync::Arc;

use apiclient_net_stack::base::net_errors::OK;
use apiclient_net_stack::base::time::{Time, TimeDelta};
use apiclient_net_stack::cert::cert_status_flags::is_cert_status_error;
use apiclient_net_stack::cert::cert_verify_proc::{
    CertVerifyProc, InstanceParams, VERIFY_DISABLE_NETWORK_FETCHES, VERIFY_SXG_CT_REQUIREMENTS,
};
use apiclient_net_stack::cert::cert_verify_proc_builtin::CertVerifyProcBuiltin;
use apiclient_net_stack::cert::cert_verify_result::CertVerifyResult;
use apiclient_net_stack::cert::crl_set::CrlSet;
use apiclient_net_stack::cert::ct_policy_enforcer::CtPolicyEnforcer;
use apiclient_net_stack::cert::ct_policy_status::CtPolicyCompliance;
use apiclient_net_stack::cert::ct_verifier::CtVerifier;
use apiclient_net_stack::cert::ev_root_ca_metadata::EvRootCaMetadata;
use apiclient_net_stack::cert::internal::system_trust_store::SystemTrustStore;
use apiclient_net_stack::cert::internal::trust_store_chrome::{
    ChromeRootCertConstraints, MtcAnchorExtraData,
};
use apiclient_net_stack::cert::signed_certificate_timestamp::SctList;
use apiclient_net_stack::cert::signed_certificate_timestamp_and_status::SignedCertificateTimestampAndStatusList;
use apiclient_net_stack::cert::x509_certificate::X509Certificate;
use apiclient_net_stack::cert::x509_util::parse_all_valid_certs;
use apiclient_net_stack::pki::parsed_certificate::ParsedCertificate;
use apiclient_net_stack::pki::path_builder::CertPathBuilderResultPath;
use apiclient_net_stack::pki::trust_store::{MtcAnchor, TrustStore};
use apiclient_net_stack::pki::trust_store_in_memory::TrustStoreInMemory;
use apiclient_net_stack::pki::verify_certificate_chain::MtcCosigner;
use apiclient_net_stack::ssl::bytestring::Cbs;

use libfuzzer_sys::fuzz_target;

struct NoScts;

impl CtVerifier for NoScts {
    fn verify(
        &self,
        _: &X509Certificate,
        _: &[u8],
        _: &[u8],
        _: Time,
        _: &mut SignedCertificateTimestampAndStatusList,
    ) {
    }
}

struct Enforcer {
    enabled: bool,
    timely: bool,
}

impl CtPolicyEnforcer for Enforcer {
    fn check_compliance(&self, _: &X509Certificate, _: &SctList, _: Time) -> CtPolicyCompliance {
        CtPolicyCompliance::NotEnoughScts
    }
    fn get_log_disqualification_time(&self, _: &[u8]) -> Option<Time> {
        None
    }
    fn is_ct_enabled(&self) -> bool {
        self.enabled
    }
    fn is_log_data_timely(&self, _: Time) -> bool {
        self.timely
    }
}

struct Store {
    trust_store: TrustStoreInMemory,
    eutl: TrustStoreInMemory,
    known_root: bool,
}

impl SystemTrustStore for Store {
    fn get_trust_store(&mut self) -> &mut dyn TrustStore {
        &mut self.trust_store
    }
    fn is_known_root(&self, _: &ParsedCertificate) -> bool {
        self.known_root
    }
    fn is_known_mtc_anchor(&self, _: &MtcAnchor) -> bool {
        false
    }
    fn is_locally_trusted_root(&self, _: &ParsedCertificate) -> bool {
        false
    }
    fn chrome_root_store_version(&self) -> i64 {
        1
    }
    fn signer_set_timestamp(&self) -> Option<Time> {
        None
    }
    fn mtc_metadata_update_time(&self) -> Option<Time> {
        None
    }
    fn get_chrome_root_constraints(
        &self,
        _: &CertPathBuilderResultPath,
    ) -> Vec<ChromeRootCertConstraints> {
        // A DNS subtree the leaf may or may not be in.
        vec![ChromeRootCertConstraints {
            permitted_dns_names: vec!["example.com".to_string()],
            ..Default::default()
        }]
    }
    fn get_mtc_anchor_data(&self, _: &[u8]) -> Option<&MtcAnchorExtraData> {
        None
    }
    fn get_mtc_mirror_key(&self, _: &[u8]) -> Option<MtcCosigner> {
        None
    }
    fn is_mtc_cosigner_policy_satisfied(
        &self,
        _: &ParsedCertificate,
        _: Time,
        _: &MtcAnchor,
        _: &[Vec<u8>],
    ) -> bool {
        false
    }
    fn get_crs_root_id_for_cert(&self, _: &CertPathBuilderResultPath) -> Option<i32> {
        None
    }
    fn eutl_trust_store(&mut self) -> &mut dyn TrustStore {
        &mut self.eutl
    }
}

fn verify(
    flags: u8,
    now: Time,
    leaf: &Arc<[u8]>,
    sent: &[Arc<[u8]>],
    anchor: &[Arc<[u8]>],
) -> Option<(i32, CertVerifyResult)> {
    let anchors = parse_all_valid_certs(anchor);
    let mut trust_store = TrustStoreInMemory::new();
    let mut instance_params = InstanceParams::default();
    if flags & 8 != 0 {
        instance_params.additional_trust_anchors_with_enforced_constraints = anchors;
    } else {
        for a in anchors {
            trust_store.add_trust_anchor(a);
        }
    }
    let verify_proc = CertVerifyProcBuiltin::new(
        CrlSet::empty_crl_set_for_testing(),
        Box::new(NoScts),
        Rc::new(Enforcer {
            enabled: flags & 1 != 0,
            timely: flags & 2 != 0,
        }),
        Box::new(Store {
            trust_store,
            eutl: TrustStoreInMemory::new(),
            known_root: flags & 4 != 0,
        }),
        &instance_params,
        EvRootCaMetadata::default(),
    );
    // A leaf X509Certificate refuses never reaches the verifier.
    let cert = X509Certificate::create_from_buffer(leaf.clone(), sent.to_vec())?;
    let mut result = CertVerifyResult {
        verified_cert: Some(cert.clone()),
        ..Default::default()
    };
    let verify_flags = if flags & 32 != 0 {
        VERIFY_DISABLE_NETWORK_FETCHES
    } else {
        0
    } | if flags & 64 != 0 {
        VERIFY_SXG_CT_REQUIREMENTS
    } else {
        0
    };
    let network_time = (flags & 16 != 0).then(|| now - TimeDelta::from_days(1));
    let error = verify_proc.verify_internal(
        &cert,
        "www.example.com",
        b"",
        b"",
        verify_flags,
        now,
        network_time,
        &mut result,
    );
    Some((error, result))
}

fuzz_target!(|data: &[u8]| {
    let mut cbs = Cbs::new(data);
    let (Some(flags), Some(hi), Some(lo)) = (cbs.get_u8(), cbs.get_u32(), cbs.get_u32()) else {
        return;
    };
    // Within GeneralizedTime's years, as the zone's clock is.
    let seconds = ((u64::from(hi) << 32 | u64::from(lo)) % 253_402_300_800) as i64;
    let now = Time::from_time_t(seconds);
    let mut certs: Vec<Arc<[u8]>> = Vec::new();
    while let Some(mut der) = cbs.get_u16_length_prefixed() {
        certs.push(der.get_bytes(der.len()).unwrap_or_default().into());
    }
    let Some((leaf, rest)) = certs.split_first() else {
        return;
    };
    let (sent, anchor) = rest.split_at(rest.len().saturating_sub(1));
    let Some((error, result)) = verify(flags, now, leaf, sent, anchor) else {
        return;
    };
    let verified = result
        .verified_cert
        .as_ref()
        .expect("Verify sets the verified chain");
    assert_eq!(verified.cert_buffer(), leaf);
    assert_eq!(error == OK, !is_cert_status_error(result.cert_status));
    if error == OK {
        assert_eq!(
            result.public_key_hashes.len(),
            verified.intermediate_buffers().len() + 1
        );
    }
    let (again_error, again) =
        verify(flags, now, leaf, sent, anchor).expect("the leaf parsed above");
    assert_eq!(
        (again_error, again.cert_status),
        (error, result.cert_status)
    );
    assert_eq!(again.public_key_hashes, result.public_key_hashes);
});
