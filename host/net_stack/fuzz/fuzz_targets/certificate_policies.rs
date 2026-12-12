//! BoringSSL pki/certificate_policies.rs over server bytes, as each of the four extensions it parses. Every
//! parse that succeeds re-encodes to the input byte for byte, since DER has one encoding and nothing may follow
//! the value. The OID view is the sorted, duplicate-free list of the full view's policies, and refusing unknown
//! qualifiers only ever refuses more.

#![no_main]

use apiclient_net_stack::pki::cert_errors::CertErrors;
use apiclient_net_stack::pki::certificate_policies::{
    ANY_POLICY_OID, CPS_POINTER_ID, USER_NOTICE_ID, parse_certificate_policies_extension,
    parse_certificate_policies_extension_oids, parse_inhibit_any_policy, parse_policy_constraints,
    parse_policy_mappings,
};
use apiclient_net_stack::ssl::bytestring::{
    CBS_ASN1_CONTEXT_SPECIFIC, CBS_ASN1_INTEGER, CBS_ASN1_OBJECT, CBS_ASN1_SEQUENCE, Cbb,
};

use libfuzzer_sys::fuzz_target;

/// A SkipCerts value as DER's minimal INTEGER contents.
fn skip_certs(cbb: &mut Cbb, v: u8) {
    if v >= 0x80 {
        cbb.add_u8(0);
    }
    cbb.add_u8(v);
}

fn check_policies(input: &[u8]) {
    let lenient = parse_certificate_policies_extension_oids(input, false, &mut CertErrors::new());
    let strict = parse_certificate_policies_extension_oids(input, true, &mut CertErrors::new());
    if let Some(strict) = &strict {
        assert_eq!(Some(strict), lenient.as_ref());
    }
    let full = parse_certificate_policies_extension(input, &mut CertErrors::new());
    assert_eq!(full.is_some(), lenient.is_some());
    let (Some(full), Some(lenient)) = (full, lenient) else {
        return;
    };
    assert!(lenient.windows(2).all(|pair| pair[0] < pair[1]));
    let mut sorted: Vec<&[u8]> = full.iter().map(|p| p.policy_oid).collect();
    sorted.sort_unstable();
    assert_eq!(sorted, lenient);

    let mut cbb = Cbb::new();
    cbb.add_asn1(CBS_ASN1_SEQUENCE, |policies| {
        for policy in &full {
            policies
                .add_asn1(CBS_ASN1_SEQUENCE, |information| {
                    information
                        .add_asn1(CBS_ASN1_OBJECT, |o| o.add_bytes(policy.policy_oid))
                        .unwrap();
                    if policy.policy_qualifiers.is_empty() {
                        return;
                    }
                    information
                        .add_asn1(CBS_ASN1_SEQUENCE, |qualifiers| {
                            for q in &policy.policy_qualifiers {
                                if policy.policy_oid == ANY_POLICY_OID {
                                    assert!(
                                        q.qualifier_oid == CPS_POINTER_ID
                                            || q.qualifier_oid == USER_NOTICE_ID
                                    );
                                }
                                qualifiers
                                    .add_asn1(CBS_ASN1_SEQUENCE, |info| {
                                        info.add_asn1(CBS_ASN1_OBJECT, |o| {
                                            o.add_bytes(q.qualifier_oid)
                                        })
                                        .unwrap();
                                        info.add_bytes(q.qualifier);
                                    })
                                    .unwrap();
                            }
                        })
                        .unwrap();
                })
                .unwrap();
        }
    })
    .unwrap();
    assert_eq!(cbb.into_bytes(), input);
}

fuzz_target!(|input: &[u8]| {
    check_policies(input);

    if let Some(constraints) = parse_policy_constraints(input) {
        assert!(
            constraints.require_explicit_policy.is_some()
                || constraints.inhibit_policy_mapping.is_some()
        );
        let mut cbb = Cbb::new();
        cbb.add_asn1(CBS_ASN1_SEQUENCE, |seq| {
            if let Some(v) = constraints.require_explicit_policy {
                seq.add_asn1(CBS_ASN1_CONTEXT_SPECIFIC, |c| skip_certs(c, v))
                    .unwrap();
            }
            if let Some(v) = constraints.inhibit_policy_mapping {
                seq.add_asn1(CBS_ASN1_CONTEXT_SPECIFIC | 1, |c| skip_certs(c, v))
                    .unwrap();
            }
        })
        .unwrap();
        assert_eq!(cbb.into_bytes(), input);
    }

    if let Some(num_certs) = parse_inhibit_any_policy(input) {
        let mut cbb = Cbb::new();
        cbb.add_asn1(CBS_ASN1_INTEGER, |c| skip_certs(c, num_certs))
            .unwrap();
        assert_eq!(cbb.into_bytes(), input);
    }

    if let Some(mappings) = parse_policy_mappings(input) {
        assert!(!mappings.is_empty());
        let mut cbb = Cbb::new();
        cbb.add_asn1(CBS_ASN1_SEQUENCE, |seq| {
            for m in &mappings {
                seq.add_asn1(CBS_ASN1_SEQUENCE, |pair| {
                    pair.add_asn1(CBS_ASN1_OBJECT, |o| o.add_bytes(m.issuer_domain_policy))
                        .unwrap();
                    pair.add_asn1(CBS_ASN1_OBJECT, |o| o.add_bytes(m.subject_domain_policy))
                        .unwrap();
                })
                .unwrap();
            }
        })
        .unwrap();
        assert_eq!(cbb.into_bytes(), input);
    }
});
