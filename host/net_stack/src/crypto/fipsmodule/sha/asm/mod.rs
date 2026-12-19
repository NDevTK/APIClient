//! The block functions of crypto/fipsmodule/sha/asm's perlasm, one module per .pl file.

#[cfg(target_arch = "aarch64")]
pub mod sha1_armv8;
#[cfg(target_arch = "x86_64")]
pub mod sha1_x86_64;
#[cfg(target_arch = "aarch64")]
pub mod sha512_armv8;
#[cfg(target_arch = "x86_64")]
pub mod sha512_x86_64;
