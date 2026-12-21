//! BoringSSL pki/crl.rs over a server's CRL and certificates: a flags byte, then u16-length-prefixed DER, the
//! CRL first, then the target certificate and the chain above it. Flags: bit 0, a one-week maximum age; bit 1,
//! the target's first CRL distribution point rather than a synthesized empty one. The whole input is also
//! parsed as a CRL entry list and as an issuingDistributionPoint value.
//!
//! Nothing panics; a CertificateList that parses re-encodes to the CRL byte for byte; a v1 CRL's entry list
//! answers as a v2 one's does unless it is Unknown; and a Good or Revoked verdict is the target's status in a
//! TBSCertList that parses.

#![no_main]

use std::sync::Arc;

use apiclient_net_stack::pki::cert_errors::CertErrors;
use apiclient_net_stack::pki::crl::{
    CrlRevocationStatus, CrlVersion, check_crl, get_crl_status_for_cert,
    parse_crl_certificate_list, parse_crl_tbs_cert_list, parse_issuing_distribution_point,
};
use apiclient_net_stack::pki::parse_certificate::{
    CRL_DISTRIBUTION_POINTS_OID, ParseCertificateOptions, parse_crl_distribution_points,
};
use apiclient_net_stack::pki::parsed_certificate::{ParsedCertificate, ParsedCertificateList};
use apiclient_net_stack::pki::simple_path_builder_delegate::{
    DigestPolicy, SimplePathBuilderDelegate,
};
use apiclient_net_stack::ssl::bytestring::{CBS_ASN1_BITSTRING, CBS_ASN1_SEQUENCE, Cbb, Cbs};

use libfuzzer_sys::fuzz_target;

/// Mar 9 00:00:00 2017 GMT, crl_unittest's verification time.
const VERIFY_TIME: i64 = 1489017600;

fn check_entry_list(input: &[u8]) {
    let serial = input.get(..input.len().min(4)).unwrap_or_default();
    let v1 = get_crl_status_for_cert(serial, CrlVersion::V1, Some(input));
    let v2 = get_crl_status_for_cert(serial, CrlVersion::V2, Some(input));
    if v1 != CrlRevocationStatus::Unknown {
        assert_eq!(v1, v2);
    }
}

fuzz_target!(|input: &[u8]| {
    check_entry_list(input);
    let _ = parse_issuing_distribution_point(input);

    let mut reader = Cbs::new(input);
    let Some(flags) = reader.get_u8() else {
        return;
    };
    let Some(crl) = reader.get_u16_length_prefixed() else {
        return;
    };
    let crl = crl.data();
    if let Some((tbs, algorithm, signature)) = parse_crl_certificate_list(crl) {
        let mut cbb = Cbb::new();
        cbb.add_asn1(CBS_ASN1_SEQUENCE, |list| {
            list.add_bytes(tbs);
            list.add_bytes(algorithm);
            list.add_asn1(CBS_ASN1_BITSTRING, |bits| {
                bits.add_u8(signature.unused_bits());
                bits.add_bytes(signature.bytes());
            })
        })
        .unwrap();
        assert_eq!(cbb.into_bytes(), crl);
    }

    let mut chain = ParsedCertificateList::new();
    while let Some(der) = reader.get_u16_length_prefixed() {
        let Some(cert) = ParsedCertificate::create(
            Arc::from(der.data()),
            &ParseCertificateOptions::default(),
            &mut CertErrors::new(),
        ) else {
            return;
        };
        chain.push(cert);
    }
    let Some(target) = chain.first().cloned() else {
        return;
    };
    let distribution_points = target
        .get_extension(CRL_DISTRIBUTION_POINTS_OID)
        .filter(|_| flags & 2 != 0)
        .and_then(|extension| parse_crl_distribution_points(extension.value));
    let cert_dp = distribution_points
        .and_then(|points| points.into_iter().next())
        .unwrap_or_default();
    let max_age = (flags & 1 != 0).then_some(7 * 24 * 60 * 60);
    let status = check_crl(
        crl,
        &chain,
        0,
        &cert_dp,
        VERIFY_TIME,
        max_age,
        &mut SimplePathBuilderDelegate::new(1024, DigestPolicy::WeakAllowSha1),
    );
    if status != CrlRevocationStatus::Unknown {
        let (tbs, _, _) = parse_crl_certificate_list(crl).expect("a verdict parsed the CRL");
        let tbs = parse_crl_tbs_cert_list(tbs).expect("a verdict parsed the TBSCertList");
        let listed = get_crl_status_for_cert(
            target.tbs().serial_number,
            tbs.version,
            tbs.revoked_certificates_tlv,
        );
        assert_eq!(status, listed);
    }
});
