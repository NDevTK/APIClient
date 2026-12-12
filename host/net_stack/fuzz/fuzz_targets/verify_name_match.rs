//! BoringSSL pki/verify_name_match.rs over server bytes: the input split at its first byte into two
//! RDNSequences, compared exactly and as subtrees and each normalized. Matching is symmetric, an exact match
//! is a subtree match, a Name that normalizes matches itself, and normalizing is idempotent.

#![no_main]

use apiclient_net_stack::pki::cert_errors::CertErrors;
use apiclient_net_stack::pki::verify_name_match::{
    find_email_addresses_in_name, normalize_name, verify_name_in_subtree, verify_name_match,
};

use libfuzzer_sys::fuzz_target;

fn one(name: &[u8]) {
    let _ = find_email_addresses_in_name(name);
    if let Some(normalized) = normalize_name(name, &mut CertErrors::new()) {
        assert!(verify_name_match(name, name));
        assert!(verify_name_match(&normalized, &normalized));
        assert_eq!(
            normalize_name(&normalized, &mut CertErrors::new()).as_deref(),
            Some(normalized.as_slice())
        );
    }
}

fuzz_target!(|input: &[u8]| {
    let Some((&split, rest)) = input.split_first() else {
        return;
    };
    let (a, b) = rest.split_at(usize::from(split).min(rest.len()));
    one(a);
    one(b);
    let exact = verify_name_match(a, b);
    assert_eq!(exact, verify_name_match(b, a));
    if exact {
        assert!(verify_name_in_subtree(a, b) && verify_name_in_subtree(b, a));
    }
});
