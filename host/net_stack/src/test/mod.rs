//! Chromium //net/test: tools the tests share.

pub mod cert_builder;
pub mod cert_test_util;
pub mod ct_test_util;
pub mod rsa_private;
pub mod task_environment;
pub mod tls12_server;

use crypto::ec::EcPrivateKeyP256;
use crypto::ecdsa::ecdsa_sig_to_bytes;

/// ECDSA_sign with a nonce from the OS.
pub fn ecdsa_sign(key: &EcPrivateKeyP256, digest: &[u8]) -> Vec<u8> {
    let random = |out: &mut [u8]| getrandom::fill(out).expect("the OS entropy source answers");
    ecdsa_sig_to_bytes(&crypto::ecdsa::ecdsa_sign(key, digest, random))
}
