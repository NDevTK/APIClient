//! BoringSSL's crypto/ library at b780f192, the primitives ssl/ and pki/ compute with: one module per
//! component, named after its directory there.

pub mod chacha;
#[cfg(target_arch = "aarch64")]
pub mod cpu_aarch64;
#[cfg(target_arch = "x86_64")]
pub mod cpu_intel;
pub mod curve25519;
pub mod fipsmodule;
pub mod internal;
pub mod mem;
pub mod rsa;
