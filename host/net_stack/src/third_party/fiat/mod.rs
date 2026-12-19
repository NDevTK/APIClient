//! third_party/fiat: field arithmetic Fiat Cryptography generates, correct by construction. BoringSSL's
//! curve25519_64.h is the C output at fiat-crypto 6ccc6638716d4632304baf1adbb5c47c3a12ea6f (its METADATA);
//! curve25519_64.rs is the Rust output of the same command at the same commit (fiat-rust/src), with the C
//! output's value barrier edited in.

#[rustfmt::skip]
#[allow(clippy::all, unused_parens, non_camel_case_types)]
pub mod curve25519_64;
