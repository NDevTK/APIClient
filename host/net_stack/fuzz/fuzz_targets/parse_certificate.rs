//! BoringSSL pki/parse_certificate.rs and pki/general_names.rs over server bytes. The input is read as a
//! Certificate, its TBSCertificate under both serial-number options and its extensions through each extension
//! parser; and, whole, as each extension's value and as a GeneralNames in both iPAddress forms. A Certificate
//! or TBSCertificate parse succeeds exactly when it records no error, every value it returns lies inside the
//! input, and a refused parse leaves its errors printable.

#![no_main]

use apiclient_net_stack::pki::cert_errors::{CertErrors, Severity};
use apiclient_net_stack::pki::general_names::{
    GENERAL_NAME_ALL_TYPES, GeneralNames, ParseGeneralNameIpAddressType, parse_general_name,
};
use apiclient_net_stack::pki::parse_certificate::{
    AUTHORITY_INFO_ACCESS_OID, AUTHORITY_KEY_IDENTIFIER_OID, BASIC_CONSTRAINTS_OID,
    CRL_DISTRIBUTION_POINTS_OID, KEY_USAGE_OID, ParseCertificateOptions, SUBJECT_ALT_NAME_OID,
    SUBJECT_KEY_IDENTIFIER_OID, parse_authority_info_access_uris, parse_authority_key_identifier,
    parse_basic_constraints, parse_certificate, parse_crl_distribution_points, parse_extensions,
    parse_key_usage, parse_subject_key_identifier, parse_tbs_certificate, parse_validity,
};

use libfuzzer_sys::fuzz_target;

fn inside(outer: &[u8], inner: &[u8]) {
    let (o, i) = (outer.as_ptr() as usize, inner.as_ptr() as usize);
    assert!(
        i >= o && i + inner.len() <= o + outer.len(),
        "a parsed value borrows its input"
    );
}

fn general_names(input: &[u8]) {
    let mut errors = CertErrors::new();
    if let Some(names) = GeneralNames::create(input, &mut errors) {
        assert_ne!(names.present_name_types, 0);
        assert_eq!(names.present_name_types & !GENERAL_NAME_ALL_TYPES, 0);
        assert!(
            names
                .ip_addresses
                .iter()
                .all(|a| a.len() == 4 || a.len() == 16)
        );
        assert!(names.dns_names.iter().all(|n| n.is_ascii()));
    } else {
        assert!(errors.contains_any_error_with_severity(Severity::High));
    }
    let mut ranges = GeneralNames::default();
    if parse_general_name(
        input,
        ParseGeneralNameIpAddressType::IpAddressAndNetmask,
        &mut ranges,
        &mut CertErrors::new(),
    ) {
        for (addr, mask) in &ranges.ip_address_ranges {
            assert_eq!(addr.len(), mask.len());
            inside(input, addr);
        }
    }
}

/// Each extension parser over `value`, the extnValue of the extension `oid` names, or every parser for None.
fn extension(oid: Option<&[u8]>, value: &[u8]) {
    let is = |o: &[u8]| oid.is_none_or(|oid| oid == o);
    if is(BASIC_CONSTRAINTS_OID)
        && let Some(bc) = parse_basic_constraints(value)
    {
        assert!(bc.has_path_len || bc.path_len == 0);
    }
    if is(KEY_USAGE_OID)
        && let Some(ku) = parse_key_usage(value)
    {
        assert!(ku.bytes().iter().any(|&b| b != 0));
    }
    if is(AUTHORITY_INFO_ACCESS_OID)
        && let Some((ca_issuers, ocsp)) = parse_authority_info_access_uris(value)
    {
        assert!(ca_issuers.iter().chain(&ocsp).all(|u| u.is_ascii()));
    }
    if is(CRL_DISTRIBUTION_POINTS_OID)
        && let Some(dps) = parse_crl_distribution_points(value)
    {
        assert!(!dps.is_empty());
        assert!(dps.iter().all(|dp| dp.distribution_point_fullname.is_some()
            || dp.distribution_point_name_relative_to_crl_issuer.is_some()
            || dp.crl_issuer.is_some()));
    }
    if is(AUTHORITY_KEY_IDENTIFIER_OID)
        && let Some(aki) = parse_authority_key_identifier(value)
    {
        assert_eq!(
            aki.authority_cert_issuer.is_some(),
            aki.authority_cert_serial_number.is_some()
        );
    }
    if is(SUBJECT_KEY_IDENTIFIER_OID)
        && let Some(ski) = parse_subject_key_identifier(value)
    {
        inside(value, ski);
    }
    if is(SUBJECT_ALT_NAME_OID) {
        general_names(value);
    }
}

fn tbs_certificate(tbs: &[u8]) {
    let mut strict_errors = CertErrors::new();
    let strict =
        parse_tbs_certificate(tbs, &ParseCertificateOptions::default(), &mut strict_errors);
    let mut lax_errors = CertErrors::new();
    let lax = parse_tbs_certificate(
        tbs,
        &ParseCertificateOptions {
            allow_invalid_serial_numbers: true,
        },
        &mut lax_errors,
    );
    let _ = strict_errors.to_debug_string();
    if let Some(strict) = strict {
        assert!(!strict_errors.contains_any_error_with_severity(Severity::High));
        assert_eq!(
            lax,
            Some(strict),
            "a strictly valid TBSCertificate is valid under the lax option"
        );
    }
    let Some(parsed) = lax else {
        return;
    };
    assert!(!lax_errors.contains_any_error_with_severity(Severity::High));
    for field in [
        parsed.serial_number,
        parsed.issuer_tlv,
        parsed.subject_tlv,
        parsed.spki_tlv,
        parsed.validity_tlv,
    ] {
        inside(tbs, field);
    }
    assert_eq!(
        parse_validity(parsed.validity_tlv),
        Some((parsed.validity_not_before, parsed.validity_not_after))
    );
    if let Some(extensions_tlv) = parsed.extensions_tlv
        && let Some(extensions) = parse_extensions(extensions_tlv)
    {
        for (oid, ext) in &extensions {
            assert_eq!(*oid, ext.oid);
            inside(extensions_tlv, ext.value);
            extension(Some(ext.oid), ext.value);
        }
    }
}

fuzz_target!(|input: &[u8]| {
    let mut errors = CertErrors::new();
    match parse_certificate(input, &mut errors) {
        Some(cert) => {
            assert!(!errors.contains_any_error_with_severity(Severity::High));
            inside(input, cert.tbs_certificate_tlv);
            inside(input, cert.signature_algorithm_tlv);
            tbs_certificate(cert.tbs_certificate_tlv);
        }
        None => {
            assert!(errors.contains_any_error_with_severity(Severity::High));
            assert!(errors.to_debug_string().starts_with("ERROR: "));
        }
    }
    tbs_certificate(input);
    let _ = parse_validity(input);
    extension(None, input);
});
