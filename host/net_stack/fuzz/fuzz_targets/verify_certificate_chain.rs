//! BoringSSL pki/verify_certificate_chain.rs over a server's chain: a trust byte, a key purpose byte, a UTCTime,
//! then u16-length-prefixed DER certificates, target first, each parsed as the verifier receives it. The run
//! never panics; the user-constrained policy set, from a user set of {anyPolicy}, is {anyPolicy} or policies
//! some certificate asserts; and a certificate VerifyCertificateIsSelfSigned accepts names itself its issuer.

#![no_main]

use std::collections::BTreeSet;
use std::sync::Arc;

use apiclient_net_stack::pki::cert_errors::{CertErrors, CertPathErrors};
use apiclient_net_stack::pki::certificate_policies::ANY_POLICY_OID;
use apiclient_net_stack::pki::parse_certificate::ParseCertificateOptions;
use apiclient_net_stack::pki::parse_values::parse_utc_time;
use apiclient_net_stack::pki::parsed_certificate::{ParsedCertificate, ParsedCertificateList};
use apiclient_net_stack::pki::simple_path_builder_delegate::{
    DigestPolicy, SimplePathBuilderDelegate,
};
use apiclient_net_stack::pki::trust_store::{CertificateTrust, TrustAnchor};
use apiclient_net_stack::pki::verify_certificate_chain::{
    InitialAnyPolicyInhibit, InitialExplicitPolicy, InitialPolicyMappingInhibit, KeyPurpose,
    verify_certificate_chain, verify_certificate_is_self_signed,
};
use apiclient_net_stack::ssl::bytestring::Cbs;

use libfuzzer_sys::fuzz_target;

const PURPOSES: [KeyPurpose; 10] = [
    KeyPurpose::AnyEku,
    KeyPurpose::ServerAuth,
    KeyPurpose::ClientAuth,
    KeyPurpose::ServerAuthStrict,
    KeyPurpose::ServerAuthStrictLeaf,
    KeyPurpose::ClientAuthStrict,
    KeyPurpose::ClientAuthStrictLeaf,
    KeyPurpose::RcsMlsClientAuth,
    KeyPurpose::C2paTimestamping,
    KeyPurpose::C2paManifest,
];

fuzz_target!(|input: &[u8]| {
    let mut cbs = Cbs::new(input);
    let (Some(trust), Some(purpose), Some(time)) = (cbs.get_u8(), cbs.get_u8(), cbs.get_bytes(13))
    else {
        return;
    };
    let Some(time) = parse_utc_time(time) else {
        return;
    };
    let base = [
        CertificateTrust::for_trust_anchor(),
        CertificateTrust::for_trust_anchor_or_leaf(),
        CertificateTrust::for_trusted_leaf(),
        CertificateTrust::for_distrusted(),
        CertificateTrust::for_unspecified(),
    ][usize::from(trust % 5)];
    let trust = base
        .with_enforce_anchor_expiry(trust & 0x10 != 0)
        .with_enforce_anchor_constraints(trust & 0x20 != 0)
        .with_require_anchor_basic_constraints(trust & 0x40 != 0)
        .with_require_leaf_self_signed(trust & 0x80 != 0);
    let mut chain = ParsedCertificateList::new();
    while let Some(der) = cbs.get_u16_length_prefixed() {
        let mut errors = CertErrors::new();
        if !ParsedCertificate::create_and_add_to_vector(
            Arc::from(der.data()),
            &ParseCertificateOptions::default(),
            &mut chain,
            &mut errors,
        ) {
            return;
        }
    }
    let anchor = TrustAnchor::new(trust);
    let mut delegate = SimplePathBuilderDelegate::new(1024, DigestPolicy::WeakAllowSha1);
    let user_initial_policy_set = BTreeSet::from([ANY_POLICY_OID]);
    let mut user_constrained_policy_set = BTreeSet::new();
    let mut errors = CertPathErrors::new();
    verify_certificate_chain(
        &chain,
        &anchor,
        &mut delegate,
        &time,
        PURPOSES[usize::from(purpose) % PURPOSES.len()],
        InitialExplicitPolicy::False,
        &user_initial_policy_set,
        InitialPolicyMappingInhibit::False,
        InitialAnyPolicyInhibit::False,
        Some(&mut user_constrained_policy_set),
        &mut errors,
    );
    if user_constrained_policy_set != BTreeSet::from([ANY_POLICY_OID]) {
        for policy in &user_constrained_policy_set {
            assert!(
                chain
                    .iter()
                    .any(|c| c.policy_oids().is_some_and(|p| p.contains(policy)))
            );
        }
    }
    for cert in &chain {
        if verify_certificate_is_self_signed(cert, None, None) {
            assert_eq!(cert.normalized_subject(), cert.normalized_issuer());
        }
    }
});
