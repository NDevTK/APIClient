//! The aarch64 CRYPTO_is_ARMv8_*_capable predicates of crypto/internal.h. Where BoringSSL's OPENSSL_cpuid_setup
//! asks the OS (cpu_aarch64_linux.cc's AT_HWCAP bits, cpu_aarch64_apple.cc's sysctls, cpu_aarch64_win.cc's
//! IsProcessorFeaturePresent), these ask the standard library's detection of the same OS sources; each is true
//! without asking where the target guarantees the feature. Rust names one feature for the SHA-1 and SHA-256
//! instructions (`sha2`: FEAT_SHA1 and FEAT_SHA256) and one for the SHA-512 and SHA-3 ones (`sha3`), so a CPU
//! with only one of a pair runs the portable code where BoringSSL runs the instructions it has.

/// CRYPTO_is_ARMv8_SHA1_capable.
pub fn crypto_is_armv8_sha1_capable() -> bool {
    cfg!(target_feature = "sha2") || std::arch::is_aarch64_feature_detected!("sha2")
}

/// CRYPTO_is_ARMv8_SHA256_capable.
pub fn crypto_is_armv8_sha256_capable() -> bool {
    cfg!(target_feature = "sha2") || std::arch::is_aarch64_feature_detected!("sha2")
}

/// CRYPTO_is_ARMv8_SHA512_capable.
pub fn crypto_is_armv8_sha512_capable() -> bool {
    cfg!(target_feature = "sha3") || std::arch::is_aarch64_feature_detected!("sha3")
}

/// CRYPTO_is_ARMv8_AES_capable. Rust names one feature for FEAT_AES and FEAT_PMULL.
pub fn crypto_is_armv8_aes_capable() -> bool {
    cfg!(target_feature = "aes") || std::arch::is_aarch64_feature_detected!("aes")
}

/// CRYPTO_is_ARMv8_PMULL_capable.
pub fn crypto_is_armv8_pmull_capable() -> bool {
    crypto_is_armv8_aes_capable()
}
