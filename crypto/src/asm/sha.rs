//! crypto/fipsmodule/sha/internal.h: which block function each CPU runs. Every path's `*_capable` predicate
//! checks the instructions its `#[target_feature]` list names, and some add BoringSSL's choice of speed: the
//! AVX paths run on Intel CPUs only, since AMD's SHLD and SHRD are slow.

#[cfg(target_arch = "x86_64")]
use super::cpu_intel::{
    crypto_is_avx_capable, crypto_is_avx2_capable, crypto_is_bmi1_capable, crypto_is_bmi2_capable,
    crypto_is_intel_cpu, crypto_is_ssse3_capable, crypto_is_x86_sha_capable,
};

#[cfg(target_arch = "aarch64")]
use super::{sha1_armv8, sha512_armv8};
#[cfg(target_arch = "x86_64")]
use super::{sha1_x86_64, sha512_x86_64};

/// A block function that a CPU may lack, and whether this one has it.
pub struct Path<W: 'static, const N: usize, const B: usize> {
    #[cfg_attr(not(test), allow(dead_code))]
    pub name: &'static str,
    is_capable: fn() -> bool,
    block_data_order: unsafe fn(&mut [W; N], &[[u8; B]]),
}

impl<W, const N: usize, const B: usize> Path<W, N, B> {
    /// The blocks into the state, or false, with nothing done, where this CPU has not the path's instructions.
    pub fn run(&self, state: &mut [W; N], blocks: &[[u8; B]]) -> bool {
        let is_capable = (self.is_capable)();
        if is_capable {
            // SAFETY: the function asks for the instructions of its `target_feature` list alone, and each entry of the lists below, the only
            // ones that there are, has the predicate for them.
            unsafe { (self.block_data_order)(state, blocks) };
        }
        is_capable
    }
}

/// SHA-1's, in internal.h's order.
#[cfg(target_arch = "x86_64")]
pub static SHA1: [Path<u32, 5, 64>; 4] = [
    Path {
        name: "sha1 hw",
        is_capable: sha1_hw_capable,
        block_data_order: sha1_x86_64::sha1_block_data_order_hw,
    },
    Path {
        name: "sha1 avx2",
        is_capable: sha1_avx2_capable,
        block_data_order: sha1_x86_64::sha1_block_data_order_avx2,
    },
    Path {
        name: "sha1 avx",
        is_capable: sha1_avx_capable,
        block_data_order: sha1_x86_64::sha1_block_data_order_avx,
    },
    Path {
        name: "sha1 ssse3",
        is_capable: sha1_ssse3_capable,
        block_data_order: sha1_x86_64::sha1_block_data_order_ssse3,
    },
];
#[cfg(target_arch = "aarch64")]
pub static SHA1: [Path<u32, 5, 64>; 1] = [Path {
    name: "sha1 hw",
    is_capable: sha1_hw_capable,
    block_data_order: sha1_armv8::sha1_block_data_order_hw,
}];

/// SHA-256's.
#[cfg(target_arch = "x86_64")]
pub static SHA256: [Path<u32, 8, 64>; 3] = [
    Path {
        name: "sha256 hw",
        is_capable: sha256_hw_capable,
        block_data_order: sha512_x86_64::sha256_block_data_order_hw,
    },
    Path {
        name: "sha256 avx",
        is_capable: sha256_avx_capable,
        block_data_order: sha512_x86_64::sha256_block_data_order_avx,
    },
    Path {
        name: "sha256 ssse3",
        is_capable: sha256_ssse3_capable,
        block_data_order: sha512_x86_64::sha256_block_data_order_ssse3,
    },
];
#[cfg(target_arch = "aarch64")]
pub static SHA256: [Path<u32, 8, 64>; 1] = [Path {
    name: "sha256 hw",
    is_capable: sha256_hw_capable,
    block_data_order: sha512_armv8::sha256_block_data_order_hw,
}];

/// SHA-384's and SHA-512's.
#[cfg(target_arch = "x86_64")]
pub static SHA512: [Path<u64, 8, 128>; 1] = [Path {
    name: "sha512 avx",
    is_capable: sha512_avx_capable,
    block_data_order: sha512_x86_64::sha512_block_data_order_avx,
}];
#[cfg(target_arch = "aarch64")]
pub static SHA512: [Path<u64, 8, 128>; 1] = [Path {
    name: "sha512 hw",
    is_capable: sha512_hw_capable,
    block_data_order: sha512_armv8::sha512_block_data_order_hw,
}];

/// sha1_hw_capable on x86_64: the SHA extensions and SSSE3.
#[cfg(target_arch = "x86_64")]
fn sha1_hw_capable() -> bool {
    crypto_is_x86_sha_capable() && crypto_is_ssse3_capable()
}

/// sha1_avx2_capable: AVX2, BMI2 and BMI1.
#[cfg(target_arch = "x86_64")]
fn sha1_avx2_capable() -> bool {
    crypto_is_avx2_capable() && crypto_is_bmi2_capable() && crypto_is_bmi1_capable()
}

/// sha1_avx_capable: AVX on an Intel CPU. Zen added the SHA extensions, so this is moot on newer AMD CPUs.
#[cfg(target_arch = "x86_64")]
fn sha1_avx_capable() -> bool {
    crypto_is_avx_capable() && crypto_is_intel_cpu()
}

/// sha1_ssse3_capable.
#[cfg(target_arch = "x86_64")]
fn sha1_ssse3_capable() -> bool {
    crypto_is_ssse3_capable()
}

/// sha256_hw_capable on x86_64: the SHA extensions and SSSE3, which the original assembly did not check.
#[cfg(target_arch = "x86_64")]
fn sha256_hw_capable() -> bool {
    crypto_is_x86_sha_capable() && crypto_is_ssse3_capable()
}

/// sha256_avx_capable: AVX on an Intel CPU.
#[cfg(target_arch = "x86_64")]
fn sha256_avx_capable() -> bool {
    crypto_is_avx_capable() && crypto_is_intel_cpu()
}

/// sha256_ssse3_capable.
#[cfg(target_arch = "x86_64")]
fn sha256_ssse3_capable() -> bool {
    crypto_is_ssse3_capable()
}

/// sha512_avx_capable: AVX on an Intel CPU. The perlasm's AVX2 path, which would help newer AMD CPUs, is
/// switched off in BoringSSL ($avx = 1).
#[cfg(target_arch = "x86_64")]
fn sha512_avx_capable() -> bool {
    crypto_is_avx_capable() && crypto_is_intel_cpu()
}

/// sha1_hw_capable on aarch64: CRYPTO_is_ARMv8_SHA1_capable.
#[cfg(target_arch = "aarch64")]
fn sha1_hw_capable() -> bool {
    super::cpu_aarch64::crypto_is_armv8_sha1_capable()
}

/// sha256_hw_capable on aarch64: CRYPTO_is_ARMv8_SHA256_capable.
#[cfg(target_arch = "aarch64")]
fn sha256_hw_capable() -> bool {
    super::cpu_aarch64::crypto_is_armv8_sha256_capable()
}

/// sha512_hw_capable on aarch64: CRYPTO_is_ARMv8_SHA512_capable.
#[cfg(target_arch = "aarch64")]
fn sha512_hw_capable() -> bool {
    super::cpu_aarch64::crypto_is_armv8_sha512_capable()
}
