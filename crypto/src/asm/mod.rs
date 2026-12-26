//! The one module of this crate with unsafe code: the instructions that not every CPU has, as core::arch intrinsics, one file for each .pl file
//! of BoringSSL's that they stand for. The unsafe is of two kinds. A load or a store of a register takes a pointer, which each such place has
//! from a reference to as many bytes. And a function with a `target_feature` list may only run where the CPU has what it names: `aes` has it
//! behind a value that only the CPU's own answer makes, and `sha`'s paths ask the CPU at each call, so that no caller outside this module
//! writes unsafe code or could be wrong.

pub mod aes;
#[cfg(target_arch = "x86_64")]
mod aes_gcm_avx2_x86_64;
#[cfg(target_arch = "x86_64")]
mod aesni_x86_64;
#[cfg(target_arch = "aarch64")]
mod aesv8_armv8;
#[cfg(target_arch = "aarch64")]
mod aesv8_gcm_armv8;
#[cfg(target_arch = "aarch64")]
pub mod cpu_aarch64;
#[cfg(target_arch = "x86_64")]
pub mod cpu_intel;
#[cfg(target_arch = "x86_64")]
mod ghash_x86_64;
pub mod sha;
#[cfg(target_arch = "aarch64")]
mod sha1_armv8;
#[cfg(target_arch = "x86_64")]
mod sha1_x86_64;
#[cfg(target_arch = "aarch64")]
mod sha512_armv8;
#[cfg(target_arch = "x86_64")]
mod sha512_x86_64;
