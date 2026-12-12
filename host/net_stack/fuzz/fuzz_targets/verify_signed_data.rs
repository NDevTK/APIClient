//! BoringSSL pki/verify_signed_data.rs over server bytes: an AlgorithmIdentifier, a SubjectPublicKeyInfo and a
//! BIT STRING signature, then the signed data. Every algorithm meets every key type, so no pairing reaches a
//! verifier the key does not fit. A key that parses re-marshals to its SubjectPublicKeyInfo byte for byte, which
//! the verify cache's key relies on. A cached verification answers what an uncached one does, and a repeat is
//! a cache hit.

#![no_main]

use std::collections::HashMap;

use apiclient_net_stack::pki::parser::Parser;
use apiclient_net_stack::pki::signature_algorithm::parse_signature_algorithm;
use apiclient_net_stack::pki::verify_signed_data::{
    SignatureVerifyCache, SignatureVerifyCacheValue, marshal_public_key, parse_public_key,
    verify_signed_data,
};

use libfuzzer_sys::fuzz_target;

#[derive(Default)]
struct Cache {
    map: HashMap<Vec<u8>, SignatureVerifyCacheValue>,
    hits: usize,
}

impl SignatureVerifyCache for Cache {
    fn store(&mut self, key: &[u8], value: SignatureVerifyCacheValue) {
        self.map.insert(key.to_vec(), value);
    }

    fn check(&mut self, key: &[u8]) -> SignatureVerifyCacheValue {
        let value = self.map.get(key).copied();
        self.hits += usize::from(value.is_some());
        value.unwrap_or(SignatureVerifyCacheValue::Unknown)
    }
}

fuzz_target!(|input: &[u8]| {
    let mut parser = Parser::new(input);
    let (Some(algorithm), Some(spki), Some(signature)) = (
        parser.read_raw_tlv(),
        parser.read_raw_tlv(),
        parser.read_bit_string(),
    ) else {
        return;
    };
    let signed_data = parser.remaining_bytes();
    if let Some(key) = parse_public_key(spki) {
        assert_eq!(marshal_public_key(&key), spki);
    }
    let Some(algorithm) = parse_signature_algorithm(algorithm) else {
        return;
    };
    let uncached = verify_signed_data(algorithm, signed_data, &signature, spki, None);
    let mut cache = Cache::default();
    let first = verify_signed_data(algorithm, signed_data, &signature, spki, Some(&mut cache));
    assert_eq!(first, uncached);
    assert_eq!(cache.hits, 0);
    let stored = !cache.map.is_empty();
    let second = verify_signed_data(algorithm, signed_data, &signature, spki, Some(&mut cache));
    assert_eq!(second, uncached);
    assert_eq!(cache.hits, usize::from(stored));
});
