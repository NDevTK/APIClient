//! MockSignatureVerifyCache (BoringSSL pki/mock_signature_verify_cache.cc): a map, counting hits, misses and
//! stores, for the tests that check what verification caches.

use std::collections::HashMap;

use super::verify_signed_data::{SignatureVerifyCache, SignatureVerifyCacheValue};

#[derive(Default)]
pub struct MockSignatureVerifyCache {
    cache: HashMap<Vec<u8>, SignatureVerifyCacheValue>,
    hits: usize,
    misses: usize,
    stores: usize,
}

impl SignatureVerifyCache for MockSignatureVerifyCache {
    fn store(&mut self, key: &[u8], value: SignatureVerifyCacheValue) {
        self.cache.insert(key.to_vec(), value);
        self.stores += 1;
    }

    fn check(&mut self, key: &[u8]) -> SignatureVerifyCacheValue {
        match self.cache.get(key) {
            Some(&value) => {
                self.hits += 1;
                value
            }
            None => {
                self.misses += 1;
                SignatureVerifyCacheValue::Unknown
            }
        }
    }
}

impl MockSignatureVerifyCache {
    /// CacheHits, CacheMisses and CacheStores.
    pub fn counts(&self) -> (usize, usize, usize) {
        (self.hits, self.misses, self.stores)
    }
}
