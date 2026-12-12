//! BoringSSL pki/signature_algorithm.rs over server bytes, as an AlgorithmIdentifier. A recognised algorithm's
//! identifier parses, and re-encoding its OID and parameters gives back the input byte for byte, since nothing
//! may follow either. A HashAlgorithm names only SHA-1 or SHA-2.

#![no_main]

use apiclient_net_stack::pki::signature_algorithm::{
    get_tls_server_endpoint_digest_algorithm, parse_algorithm_identifier, parse_hash_algorithm,
    parse_signature_algorithm,
};
use apiclient_net_stack::ssl::bytestring::{CBS_ASN1_OBJECT, CBS_ASN1_SEQUENCE, Cbb};

use libfuzzer_sys::fuzz_target;

fuzz_target!(|input: &[u8]| {
    if let Some((oid, parameters)) = parse_algorithm_identifier(input) {
        let mut cbb = Cbb::new();
        cbb.add_asn1(CBS_ASN1_SEQUENCE, |seq| {
            seq.add_asn1(CBS_ASN1_OBJECT, |o| o.add_bytes(oid)).unwrap();
            seq.add_bytes(parameters);
        })
        .unwrap();
        assert_eq!(cbb.into_bytes(), input);
    }
    if let Some(alg) = parse_signature_algorithm(input) {
        assert!(parse_algorithm_identifier(input).is_some());
        let _ = get_tls_server_endpoint_digest_algorithm(alg);
    }
    let _ = parse_hash_algorithm(input);
});
