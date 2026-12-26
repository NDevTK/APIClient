//! BoringSSL's crypto/fipsmodule/ec/builtin_curves.h at 7968531b: the curves of NIST SP 800-186 §3.2.1 that the client takes, in Montgomery
//! form, and which of them has a field and a table of its own, as p256.cc.inc has them.

use super::p256_table::G_PRE_COMP;
use super::{Affine, BaseComb, Curve};
use crate::bn::montgomery_small::Mont;
use crate::third_party::fiat::p256_64::{fiat_p256_mul, fiat_p256_square};

/// NID_X9_62_prime256v1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct P256;

impl Curve<4> for P256 {
    const FIELD: Mont<4> = Mont::new([
        0xffff_ffff_ffff_ffff,
        0x0000_0000_ffff_ffff,
        0x0000_0000_0000_0000,
        0xffff_ffff_0000_0001,
    ]);
    const ORDER: Mont<4> = Mont::new([
        0xf3b9_cac2_fc63_2551,
        0xbce6_faad_a717_9e84,
        0xffff_ffff_ffff_ffff,
        0xffff_ffff_0000_0000,
    ]);
    const BITS: usize = 256;
    const B: [u64; 4] = [
        0xd89c_df62_29c4_bddf,
        0xacf0_05cd_7884_3090,
        0xe5a2_20ab_f721_2ed6,
        0xdc30_061d_0487_4834,
    ];
    const G: Affine<4> = Affine {
        x: [
            0x79e7_30d4_18a9_143c,
            0x75ba_95fc_5fed_b601,
            0x79fb_732b_7762_2510,
            0x1890_5f76_a537_55c6,
        ],
        y: [
            0xddf2_5357_ce95_560a,
            0x8b4a_b8e4_ba19_e45c,
            0xd2e8_8688_dd21_f325,
            0x8571_ff18_2588_5d85,
        ],
    };

    fn mul(a: &[u64; 4], b: &[u64; 4]) -> [u64; 4] {
        let mut out = [0; 4];
        fiat_p256_mul(&mut out, a, b);
        out
    }

    fn sqr(a: &[u64; 4]) -> [u64; 4] {
        let mut out = [0; 4];
        fiat_p256_square(&mut out, a);
        out
    }

    fn base_comb() -> Option<&'static BaseComb<4>> {
        Some(&G_PRE_COMP)
    }
}

/// NID_secp384r1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct P384;

impl Curve<6> for P384 {
    const FIELD: Mont<6> = Mont::new([
        0x0000_0000_ffff_ffff,
        0xffff_ffff_0000_0000,
        0xffff_ffff_ffff_fffe,
        0xffff_ffff_ffff_ffff,
        0xffff_ffff_ffff_ffff,
        0xffff_ffff_ffff_ffff,
    ]);
    const ORDER: Mont<6> = Mont::new([
        0xecec_196a_ccc5_2973,
        0x581a_0db2_48b0_a77a,
        0xc763_4d81_f437_2ddf,
        0xffff_ffff_ffff_ffff,
        0xffff_ffff_ffff_ffff,
        0xffff_ffff_ffff_ffff,
    ]);
    const BITS: usize = 384;
    const B: [u64; 6] = [
        0x0811_8871_9d41_2dcc,
        0xf729_add8_7a4c_32ec,
        0x77f2_209b_1920_022e,
        0xe337_4bee_9493_8ae2,
        0xb62b_21f4_1f02_2094,
        0xcd08_114b_604f_bff9,
    ];
    const G: Affine<6> = Affine {
        x: [
            0x3dd0_7566_49c0_b528,
            0x20e3_78e2_a0d6_ce38,
            0x879c_3afc_541b_4d6e,
            0x6454_8684_59a3_0eff,
            0x812f_f723_614e_de2b,
            0x4d3a_adc2_299e_1513,
        ],
        y: [
            0x2304_3dad_4b03_a4fe,
            0xa1bf_a8bf_7bb4_a9ac,
            0x8bad_e756_2e83_b050,
            0xc6c3_5219_68f4_ffd9,
            0xdd80_0226_3969_a840,
            0x2b78_abc2_5a15_c5e9,
        ],
    };
}

/// NID_secp521r1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct P521;

impl Curve<9> for P521 {
    const FIELD: Mont<9> = Mont::new([
        0xffff_ffff_ffff_ffff,
        0xffff_ffff_ffff_ffff,
        0xffff_ffff_ffff_ffff,
        0xffff_ffff_ffff_ffff,
        0xffff_ffff_ffff_ffff,
        0xffff_ffff_ffff_ffff,
        0xffff_ffff_ffff_ffff,
        0xffff_ffff_ffff_ffff,
        0x0000_0000_0000_01ff,
    ]);
    const ORDER: Mont<9> = Mont::new([
        0xbb6f_b71e_9138_6409,
        0x3bb5_c9b8_899c_47ae,
        0x7fcc_0148_f709_a5d0,
        0x5186_8783_bf2f_966b,
        0xffff_ffff_ffff_fffa,
        0xffff_ffff_ffff_ffff,
        0xffff_ffff_ffff_ffff,
        0xffff_ffff_ffff_ffff,
        0x0000_0000_0000_01ff,
    ]);
    const BITS: usize = 521;
    const B: [u64; 9] = [
        0x8014_654f_ae58_6387,
        0x78f7_a28f_ea35_a81f,
        0x839a_b9ef_c41e_961a,
        0xbd8b_2960_5e9d_d8df,
        0xf0ab_0c9c_a8f6_3f49,
        0xf9dc_5a44_c8c7_7884,
        0x7751_6d39_2dcc_d98a,
        0x0fc9_4d10_d05b_42a0,
        0x0000_0000_0000_004d,
    ];
    const G: Affine<9> = Affine {
        x: [
            0xb331_a163_81ad_c101,
            0x4dfc_bf3f_18e1_72de,
            0x6f19_a459_e0c2_b521,
            0x947f_0ee0_93d1_7fd4,
            0xdd50_a5af_3bf7_f3ac,
            0x90fc_1457_b035_a69e,
            0x214e_3240_9c82_9fda,
            0xe6cf_1f65_b311_cada,
            0x0000_0000_0000_0074,
        ],
        y: [
            0x2846_0e4a_5a9e_268e,
            0x2044_5f4a_3b4f_e8b3,
            0xb09a_9e38_4351_3961,
            0x2062_a85c_809f_d683,
            0x164b_f739_4caf_7a13,
            0x340b_d7de_8b93_9f33,
            0xeccc_7aa2_24ab_cda2,
            0x022e_452f_da16_3e8d,
            0x0000_0000_0000_01e0,
        ],
    };
}
