//! BoringSSL's crypto/curve25519: X25519 (RFC 7748) and Ed25519 (RFC 8032).

// curve25519.rs is BoringSSL's crypto/curve25519/curve25519.cc, named as there.
#[allow(clippy::module_inception)]
pub mod curve25519;
mod curve25519_tables;
pub mod ed25519;
