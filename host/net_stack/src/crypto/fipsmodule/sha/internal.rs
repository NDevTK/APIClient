//! crypto/fipsmodule/sha/internal.h: which block function each CPU runs. Every path's `*_capable` predicate
//! checks the instructions its `#[target_feature]` list names, and some add BoringSSL's choice of speed: the
//! AVX paths run on Intel CPUs only, since AMD's SHLD and SHRD are slow.

#[cfg(target_arch = "x86_64")]
use crate::crypto::cpu_intel::{
    crypto_is_avx_capable, crypto_is_avx2_capable, crypto_is_bmi1_capable, crypto_is_bmi2_capable,
    crypto_is_intel_cpu, crypto_is_ssse3_capable, crypto_is_x86_sha_capable,
};

/// sha1_hw_capable on x86_64: the SHA extensions and SSSE3.
#[cfg(target_arch = "x86_64")]
pub fn sha1_hw_capable() -> bool {
    crypto_is_x86_sha_capable() && crypto_is_ssse3_capable()
}

/// sha1_avx2_capable: AVX2, BMI2 and BMI1.
#[cfg(target_arch = "x86_64")]
pub fn sha1_avx2_capable() -> bool {
    crypto_is_avx2_capable() && crypto_is_bmi2_capable() && crypto_is_bmi1_capable()
}

/// sha1_avx_capable: AVX on an Intel CPU. Zen added the SHA extensions, so this is moot on newer AMD CPUs.
#[cfg(target_arch = "x86_64")]
pub fn sha1_avx_capable() -> bool {
    crypto_is_avx_capable() && crypto_is_intel_cpu()
}

/// sha1_ssse3_capable.
#[cfg(target_arch = "x86_64")]
pub fn sha1_ssse3_capable() -> bool {
    crypto_is_ssse3_capable()
}

/// sha256_hw_capable on x86_64: the SHA extensions and SSSE3, which the original assembly did not check.
#[cfg(target_arch = "x86_64")]
pub fn sha256_hw_capable() -> bool {
    crypto_is_x86_sha_capable() && crypto_is_ssse3_capable()
}

/// sha256_avx_capable: AVX on an Intel CPU.
#[cfg(target_arch = "x86_64")]
pub fn sha256_avx_capable() -> bool {
    crypto_is_avx_capable() && crypto_is_intel_cpu()
}

/// sha256_ssse3_capable.
#[cfg(target_arch = "x86_64")]
pub fn sha256_ssse3_capable() -> bool {
    crypto_is_ssse3_capable()
}

/// sha512_avx_capable: AVX on an Intel CPU. The perlasm's AVX2 path, which would help newer AMD CPUs, is
/// switched off in BoringSSL ($avx = 1).
#[cfg(target_arch = "x86_64")]
pub fn sha512_avx_capable() -> bool {
    crypto_is_avx_capable() && crypto_is_intel_cpu()
}

/// sha1_hw_capable on aarch64: CRYPTO_is_ARMv8_SHA1_capable.
#[cfg(target_arch = "aarch64")]
pub fn sha1_hw_capable() -> bool {
    crate::crypto::cpu_aarch64::crypto_is_armv8_sha1_capable()
}

/// sha256_hw_capable on aarch64: CRYPTO_is_ARMv8_SHA256_capable.
#[cfg(target_arch = "aarch64")]
pub fn sha256_hw_capable() -> bool {
    crate::crypto::cpu_aarch64::crypto_is_armv8_sha256_capable()
}

/// sha512_hw_capable on aarch64: CRYPTO_is_ARMv8_SHA512_capable.
#[cfg(target_arch = "aarch64")]
pub fn sha512_hw_capable() -> bool {
    crate::crypto::cpu_aarch64::crypto_is_armv8_sha512_capable()
}
