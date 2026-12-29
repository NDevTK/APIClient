//! BoringSSL's crypto/ library at 7968531b, the parts that TLS, certificates and the Web Cryptography API compute with: one module per component,
//! named after its directory or file there. Whatever a function computes over a long input has a form that takes it in pieces, with a state
//! between two of them that is plain bytes: who computes can stop behind any block, keep the state with everything else it keeps, and go on
//! later, on another machine as well, since each path of `asm` gives the same bytes as the portable one.

pub mod aes;
#[allow(unsafe_code)]
mod asm;
pub mod bn;
pub mod bytestring;
pub mod chacha;
pub mod cipher;
pub mod curve25519;
pub mod digest;
pub mod ec;
pub mod ecdsa;
pub mod file_test;
pub mod hkdf;
pub mod hmac;
pub mod internal;
pub mod keccak;
pub mod mem;
pub mod mldsa;
pub mod mlkem;
pub mod poly1305;
pub mod rsa;
pub mod scrypt;
pub mod sha;
pub mod third_party;
#[cfg(test)]
mod vectors;

#[cfg(target_arch = "aarch64")]
pub use asm::cpu_aarch64;
#[cfg(target_arch = "x86_64")]
pub use asm::cpu_intel;
