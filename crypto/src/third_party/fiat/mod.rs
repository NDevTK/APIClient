//! Field arithmetic that Fiat Cryptography generates, correct by construction. BoringSSL's curve25519_64.h and p256_64.h are the C output at
//! fiat-crypto 6ccc6638716d4632304baf1adbb5c47c3a12ea6f (its METADATA); each file here is the Rust output of the same command at the same
//! commit (fiat-rust/src), with the C output's value barrier edited in and, of p256_64.rs, without its division steps, which nothing calls.

#[rustfmt::skip]
#[allow(clippy::all, unused_parens, non_camel_case_types)]
pub mod curve25519_64;
#[rustfmt::skip]
#[allow(clippy::all, dead_code, unused_parens, non_camel_case_types)]
pub mod p256_64;
