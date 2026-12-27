//! OPENSSL_cpuid_setup (crypto/cpu_intel.cc) and the x86 CRYPTO_is_*_capable predicates of crypto/internal.h:
//! the CPUID bits the assembly paths dispatch on, adjusted for the OS's XCR0 state and for vendor quirks. The
//! OPENSSL_ia32cap environment override, a testing knob, is not ported.

use core::arch::x86_64::{__cpuid, _xgetbv};
use std::sync::OnceLock;

static OPENSSL_IA32CAP_P: OnceLock<[u32; 4]> = OnceLock::new();

/// OPENSSL_get_ia32cap: the `idx`th word of OPENSSL_ia32cap_P, computed on first use.
///   0: EDX of CPUID leaf 1, with bit 30 set exactly on an Intel CPU;
///   1: ECX of CPUID leaf 1;
///   2: EBX of CPUID leaf 7, with bit 14 set where zmm registers are to be avoided;
///   3: ECX of CPUID leaf 7.
pub fn openssl_get_ia32cap(idx: usize) -> u32 {
    OPENSSL_IA32CAP_P.get_or_init(openssl_cpuid_setup)[idx]
}

/// os_supports_avx512: XCR0 enables the opmask, ZMM_Hi256 and Hi16_ZMM state, and the SSE and AVX state.
/// Darwin's kernel corrupted opmask registers, so AVX-512 is never used there.
fn os_supports_avx512(xcr0: u64) -> bool {
    !cfg!(target_vendor = "apple") && (xcr0 & 0xe6) == 0xe6
}

/// OPENSSL_cpuid_setup without its environment override.
fn openssl_cpuid_setup() -> [u32; 4] {
    // Determine the vendor and maximum input value.
    let leaf0 = __cpuid(0);
    let num_ids = leaf0.eax;
    let (ebx, ecx, edx) = (leaf0.ebx, leaf0.ecx, leaf0.edx);
    let is_intel = ebx == 0x756e6547 /* Genu */ && edx == 0x49656e69 /* ineI */ && ecx == 0x6c65746e /* ntel */;
    let is_amd = ebx == 0x68747541 /* Auth */ && edx == 0x69746e65 /* enti */ && ecx == 0x444d4163 /* cAMD */;

    let mut extended_features = [0u32; 2];
    if num_ids >= 7 {
        let leaf7 = __cpuid(7);
        extended_features = [leaf7.ebx, leaf7.ecx];
    }

    let leaf1 = __cpuid(1);
    let (eax, mut ecx, mut edx) = (leaf1.eax, leaf1.ecx, leaf1.edx);
    let base_family = (eax >> 8) & 15;
    let base_model = (eax >> 4) & 15;
    let mut family = base_family;
    let mut model = base_model;
    if base_family == 15 {
        family += (eax >> 20) & 255;
    }
    if base_family == 6 || base_family == 15 {
        model |= ((eax >> 16) & 15) << 4;
    }

    if is_amd && (family < 0x17 || (family == 0x17 && (0x70..=0x7f).contains(&model))) {
        // Disable RDRAND on AMD families before 0x17 (Zen), which failed after suspend, and on family 0x17
        // models 0x70 to 0x7f.
        ecx &= !(1 << 30);
    }

    // Reserved bit #30 is repurposed to signal an Intel CPU.
    if is_intel {
        edx |= 1 << 30;
    } else {
        edx &= !(1 << 30);
    }

    let mut xcr0 = 0;
    if ecx & (1 << 27) != 0 {
        // SAFETY: XCR0 may be read once CPUID reports OSXSAVE, bit 27 of leaf 1's ECX, which was just checked.
        xcr0 = unsafe { _xgetbv(0) };
    }

    // Intel SDM volume 1 §14.3: YMM registers cannot be used.
    if (xcr0 & 6) != 6 {
        ecx &= !(1 << 28); // AVX
        ecx &= !(1 << 12); // FMA
        ecx &= !(1 << 11); // AMD XOP
        extended_features[0] &= !(1 << 5); // AVX2
        extended_features[1] &= !(1 << 9); // VAES
        extended_features[1] &= !(1 << 10); // VPCLMULQDQ
    }

    // Intel SDM volume 1 §15.2 to §15.4: without XCR0.111xx11x no AVX-512 feature can be used, at any vector
    // length.
    if !os_supports_avx512(xcr0) {
        for bit in [16, 17, 21, 26, 27, 28, 30, 31] {
            extended_features[0] &= !(1 << bit); // AVX512F, DQ, IFMA, PF, ER, CD, BW, VL
        }
        for bit in [1, 6, 11, 12, 14] {
            extended_features[1] &= !(1 << bit); // AVX512VBMI, VBMI2, VNNI, BITALG, VPOPCNTDQ
        }
    }

    // The bit of the removed MPX feature marks CPUs that downclock on zmm registers: Intel's Skylake server,
    // Ice Lake and Tiger Lake models.
    if is_intel && family == 6 && [85, 106, 108, 125, 126, 140, 141].contains(&model) {
        extended_features[0] |= 1 << 14;
    } else {
        extended_features[0] &= !(1 << 14);
    }

    [edx, ecx, extended_features[0], extended_features[1]]
}

/// CRYPTO_is_intel_cpu.
pub fn crypto_is_intel_cpu() -> bool {
    openssl_get_ia32cap(0) & (1 << 30) != 0
}

/// CRYPTO_is_SSSE3_capable.
pub fn crypto_is_ssse3_capable() -> bool {
    cfg!(target_feature = "ssse3") || openssl_get_ia32cap(1) & (1 << 9) != 0
}

/// CRYPTO_is_AVX_capable.
pub fn crypto_is_avx_capable() -> bool {
    cfg!(target_feature = "avx") || openssl_get_ia32cap(1) & (1 << 28) != 0
}

/// CRYPTO_is_BMI1_capable.
pub fn crypto_is_bmi1_capable() -> bool {
    cfg!(target_feature = "bmi1") || openssl_get_ia32cap(2) & (1 << 3) != 0
}

/// CRYPTO_is_AVX2_capable.
pub fn crypto_is_avx2_capable() -> bool {
    cfg!(target_feature = "avx2") || openssl_get_ia32cap(2) & (1 << 5) != 0
}

/// CRYPTO_is_BMI2_capable.
pub fn crypto_is_bmi2_capable() -> bool {
    cfg!(target_feature = "bmi2") || openssl_get_ia32cap(2) & (1 << 8) != 0
}

/// CRYPTO_is_x86_SHA_capable: SHA-1 and SHA-256 are one extension.
pub fn crypto_is_x86_sha_capable() -> bool {
    cfg!(target_feature = "sha") || openssl_get_ia32cap(2) & (1 << 29) != 0
}

/// CRYPTO_is_PCLMUL_capable.
pub fn crypto_is_pclmul_capable() -> bool {
    cfg!(target_feature = "pclmulqdq") || openssl_get_ia32cap(1) & (1 << 1) != 0
}

/// CRYPTO_is_AESNI_capable.
pub fn crypto_is_aesni_capable() -> bool {
    cfg!(target_feature = "aes") || openssl_get_ia32cap(1) & (1 << 25) != 0
}

/// CRYPTO_is_VAES_capable.
pub fn crypto_is_vaes_capable() -> bool {
    cfg!(target_feature = "vaes") || openssl_get_ia32cap(3) & (1 << 9) != 0
}

/// CRYPTO_is_VPCLMULQDQ_capable.
pub fn crypto_is_vpclmulqdq_capable() -> bool {
    cfg!(target_feature = "vpclmulqdq") || openssl_get_ia32cap(3) & (1 << 10) != 0
}
