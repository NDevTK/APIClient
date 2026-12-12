//! BoringSSL pki/extended_key_usage.rs over server bytes, as an extKeyUsage extension's value. A parsed value
//! lists at least one purpose, and re-encoding the purposes as a sequence of OIDs gives back the
//! input byte for byte, since DER has one encoding and nothing may follow the SEQUENCE.

#![no_main]

use apiclient_net_stack::pki::extended_key_usage::parse_eku_extension;
use apiclient_net_stack::ssl::bytestring::{CBS_ASN1_OBJECT, CBS_ASN1_SEQUENCE, Cbb};

use libfuzzer_sys::fuzz_target;

fuzz_target!(|input: &[u8]| {
    let Some(eku_oids) = parse_eku_extension(input) else {
        return;
    };
    assert!(!eku_oids.is_empty());
    let mut cbb = Cbb::new();
    cbb.add_asn1(CBS_ASN1_SEQUENCE, |seq| {
        for oid in &eku_oids {
            seq.add_asn1(CBS_ASN1_OBJECT, |o| o.add_bytes(oid)).unwrap();
        }
    })
    .unwrap();
    assert_eq!(cbb.into_bytes(), input);
});
