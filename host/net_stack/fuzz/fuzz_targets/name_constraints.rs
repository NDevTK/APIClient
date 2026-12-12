//! BoringSSL pki/name_constraints.rs over server bytes. The first byte's low bit marks the extension critical;
//! the next element is the NameConstraints value and what follows it a certificate's names, read as a
//! subjectAltName and as a subject. A parsed extension constrains only forms it names, an unsupported form only
//! when critical, and a refused certificate records exactly one of name constraints' two errors.

#![no_main]

use apiclient_net_stack::pki::cert_errors::{CertErrors, Severity};
use apiclient_net_stack::pki::common_cert_errors::{
    NOT_PERMITTED_BY_NAME_CONSTRAINTS, TOO_MANY_NAME_CONSTRAINT_CHECKS,
};
use apiclient_net_stack::pki::general_names::{
    GENERAL_NAME_DIRECTORY_NAME, GENERAL_NAME_DNS_NAME, GENERAL_NAME_IP_ADDRESS,
    GENERAL_NAME_RFC822_NAME, GeneralNames,
};
use apiclient_net_stack::pki::name_constraints::NameConstraints;
use apiclient_net_stack::pki::parser::Parser;

use libfuzzer_sys::fuzz_target;

fn check(name_constraints: &NameConstraints<'_>, subject: &[u8], san: Option<&GeneralNames<'_>>) {
    let mut errors = CertErrors::new();
    name_constraints.is_permitted_cert(subject, san, &mut errors);
    if errors.contains_any_error_with_severity(Severity::High) {
        let not_permitted = errors.contains_error(&NOT_PERMITTED_BY_NAME_CONSTRAINTS);
        let too_many = errors.contains_error(&TOO_MANY_NAME_CONSTRAINT_CHECKS);
        assert!(not_permitted != too_many, "{}", errors.to_debug_string());
        assert_eq!(errors.to_debug_string().lines().count(), 1);
    }
}

fuzz_target!(|input: &[u8]| {
    let Some((&first, rest)) = input.split_first() else {
        return;
    };
    let is_critical = first & 1 != 0;
    let mut parser = Parser::new(rest);
    let Some(constraint) = parser.read_raw_tlv() else {
        return;
    };
    let names = parser.remaining_bytes();
    let Some(name_constraints) =
        NameConstraints::create(constraint, is_critical, &mut CertErrors::new())
    else {
        return;
    };
    let present = name_constraints.permitted_subtrees().present_name_types
        | name_constraints.excluded_subtrees().present_name_types;
    let constrained = name_constraints.constrained_name_types();
    assert_eq!(constrained & !present, 0);
    let supported = GENERAL_NAME_RFC822_NAME
        | GENERAL_NAME_DNS_NAME
        | GENERAL_NAME_DIRECTORY_NAME
        | GENERAL_NAME_IP_ADDRESS;
    let expected = if is_critical {
        present
    } else {
        present & supported
    };
    assert_eq!(constrained, expected);

    check(&name_constraints, names, None);
    if let Some(san) = GeneralNames::create(names, &mut CertErrors::new()) {
        check(&name_constraints, &[], Some(&san));
        check(&name_constraints, names, Some(&san));
    }
    if let Ok(text) = std::str::from_utf8(names) {
        let _ = name_constraints.is_permitted_dns_name(text);
        let _ = name_constraints.is_permitted_rfc822_name(text, false);
        let _ = name_constraints.is_permitted_rfc822_name(text, true);
    }
    let _ = name_constraints.is_permitted_ip(names);
    let _ = name_constraints.is_permitted_directory_name(names);
});
