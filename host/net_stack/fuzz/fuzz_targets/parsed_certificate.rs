//! BoringSSL pki/parsed_certificate.rs over server bytes, as a whole certificate under both serial-number
//! options. A certificate the default options accept is accepted with invalid serial numbers allowed, and a
//! refusal records a high-severity error. An accepted certificate:
//! - keeps the input as its DER;
//! - has each parsed extension exactly when its extension is present;
//! - has its normalized names unchanged by normalizing again;
//! - prints a CertPathErrors header for itself.

#![no_main]

use std::sync::Arc;

use apiclient_net_stack::pki::cert_error_id::CertErrorId;
use apiclient_net_stack::pki::cert_errors::{CertErrors, CertPathErrors, Severity};
use apiclient_net_stack::pki::certificate_policies::{INHIBIT_ANY_POLICY_OID, POLICY_MAPPINGS_OID};
use apiclient_net_stack::pki::parse_certificate::{
    AUTHORITY_INFO_ACCESS_OID, AUTHORITY_KEY_IDENTIFIER_OID, BASIC_CONSTRAINTS_OID,
    CERTIFICATE_POLICIES_OID, EXT_KEY_USAGE_OID, KEY_USAGE_OID, NAME_CONSTRAINTS_OID,
    POLICY_CONSTRAINTS_OID, ParseCertificateOptions, SUBJECT_ALT_NAME_OID,
    SUBJECT_KEY_IDENTIFIER_OID,
};
use apiclient_net_stack::pki::parsed_certificate::{ParsedCertificate, ParsedCertificateList};
use apiclient_net_stack::pki::verify_name_match::normalize_name;

use libfuzzer_sys::fuzz_target;

static FUZZ: CertErrorId = CertErrorId::new("fuzz");

fn check(cert: &ParsedCertificate, input: &[u8]) {
    assert_eq!(cert.der_cert(), input);
    let present = |oid: &[u8]| cert.get_extension(oid).is_some();
    assert_eq!(
        present(BASIC_CONSTRAINTS_OID),
        cert.basic_constraints().is_some()
    );
    assert_eq!(present(KEY_USAGE_OID), cert.key_usage().is_some());
    assert_eq!(
        present(EXT_KEY_USAGE_OID),
        cert.extended_key_usage().is_some()
    );
    assert_eq!(
        present(SUBJECT_ALT_NAME_OID),
        cert.subject_alt_names().is_some()
    );
    assert_eq!(
        present(SUBJECT_ALT_NAME_OID),
        cert.subject_alt_names_extension().is_some()
    );
    assert_eq!(
        present(NAME_CONSTRAINTS_OID),
        cert.name_constraints().is_some()
    );
    assert_eq!(
        present(AUTHORITY_INFO_ACCESS_OID),
        cert.authority_info_access_extension().is_some()
    );
    assert_eq!(
        present(CERTIFICATE_POLICIES_OID),
        cert.policy_oids().is_some()
    );
    assert_eq!(
        present(POLICY_CONSTRAINTS_OID),
        cert.policy_constraints().is_some()
    );
    assert_eq!(
        present(POLICY_MAPPINGS_OID),
        cert.policy_mappings().is_some()
    );
    assert_eq!(
        present(INHIBIT_ANY_POLICY_OID),
        cert.inhibit_any_policy().is_some()
    );
    assert_eq!(
        present(SUBJECT_KEY_IDENTIFIER_OID),
        cert.subject_key_identifier().is_some()
    );
    assert_eq!(
        present(AUTHORITY_KEY_IDENTIFIER_OID),
        cert.authority_key_identifier().is_some()
    );
    for normalized in [cert.normalized_subject(), cert.normalized_issuer()] {
        let again = normalize_name(normalized, &mut CertErrors::new());
        assert_eq!(again.as_deref(), Some(normalized));
    }
}

fuzz_target!(|input: &[u8]| {
    let cert_data: Arc<[u8]> = Arc::from(input);
    let mut errors = CertErrors::new();
    let strict = ParsedCertificate::create(
        cert_data.clone(),
        &ParseCertificateOptions::default(),
        &mut errors,
    );
    if strict.is_none() {
        assert!(errors.contains_any_error_with_severity(Severity::High));
    }
    let lenient_options = ParseCertificateOptions {
        allow_invalid_serial_numbers: true,
    };
    let lenient = ParsedCertificate::create(cert_data, &lenient_options, &mut CertErrors::new());
    assert!(strict.is_none() || lenient.is_some());
    let Some(cert) = lenient else {
        return;
    };
    check(&cert, input);
    let certs: ParsedCertificateList = vec![cert];
    let mut path_errors = CertPathErrors::new();
    path_errors.get_errors_for_cert(0).add_error(&FUZZ);
    let debug = path_errors.to_debug_string(&certs);
    assert!(debug.starts_with("----- Certificate i=0"), "{debug}");
    assert_eq!(
        path_errors.find_single_high_severity_error(),
        Some((&FUZZ, Some(0)))
    );
});
