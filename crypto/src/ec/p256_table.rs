//! BoringSSL's crypto/fipsmodule/ec/p256_table.h at 7968531b: P-256's base point times the sums of 1, 2^64, 2^128 and 2^192 that the bits of
//! an index from 1 to 15 name, and those times 2^32, each as x and y in Montgomery form.

use super::{Affine, BaseComb};

#[rustfmt::skip]
pub static G_PRE_COMP: BaseComb<4> = [
    [
        Affine {
            x: [0x79e7_30d4_18a9_143c, 0x75ba_95fc_5fed_b601, 0x79fb_732b_7762_2510, 0x1890_5f76_a537_55c6],
            y: [0xddf2_5357_ce95_560a, 0x8b4a_b8e4_ba19_e45c, 0xd2e8_8688_dd21_f325, 0x8571_ff18_2588_5d85],
        },
        Affine {
            x: [0x4f92_2fc5_16a0_d2bb, 0x0d5c_c16c_1a62_3499, 0x9241_cf3a_57c6_2c8b, 0x2f5e_6961_fd1b_667f],
            y: [0x5c15_c70b_f5a0_1797, 0x3d20_b44d_6095_6192, 0x0491_1b37_071f_db52, 0xf648_f916_8d6f_0f7b],
        },
        Affine {
            x: [0x9e56_6847_e137_bbbc, 0xe434_469e_8a6a_0bec, 0xb1c4_2761_79d7_3463, 0x5abe_0285_133d_0015],
            y: [0x92aa_837c_c04c_7dab, 0x573d_9f4c_4326_0c07, 0x0c93_1562_78e6_cc37, 0x94bb_725b_6b6f_7383],
        },
        Affine {
            x: [0x62a8_c244_bfe2_0925, 0x91c1_9ac3_8fdc_e867, 0x5a96_a5d5_dd38_7063, 0x61d5_87d4_21d3_24f6],
            y: [0xe876_73a2_a371_73ea, 0x2384_8008_5377_8b65, 0x10f8_441e_05ba_b43e, 0xfa11_fe12_4621_efbe],
        },
        Affine {
            x: [0x1c89_1f2b_2cb1_9ffd, 0x01ba_8d5b_b192_3c23, 0xb6d0_3d67_8ac5_ca8e, 0x586e_b04c_1f13_bedc],
            y: [0x0c35_c6e5_27e8_ed09, 0x1e81_a33c_1819_ede2, 0x278f_d6c0_56c6_52fa, 0x19d5_ac08_7086_4f11],
        },
        Affine {
            x: [0x6257_7734_d2b5_33d5, 0x673b_8af6_a1bd_ddc0, 0x577e_7c9a_a79e_c293, 0xbb6d_e651_c3b2_66b1],
            y: [0xe7e9_303a_b652_59b3, 0xd6a0_afd3_d03a_7480, 0xc5ac_83d1_9b3c_fc27, 0x60b4_619a_5d18_b99b],
        },
        Affine {
            x: [0xbd6a_38e1_1ae5_aa1c, 0xb8b7_652b_49e7_3658, 0x0b13_0014_ee5f_87ed, 0x9d0f_27b2_aeeb_ffcd],
            y: [0xca92_4631_7a73_0a55, 0x9c95_5b2f_ddbb_c83a, 0x07c1_dfe0_ac01_9a71, 0x244a_566d_356e_c48d],
        },
        Affine {
            x: [0x56f8_410e_f4f8_b16a, 0x9724_1afe_c47b_266a, 0x0a40_6b8e_6d9c_87c1, 0x803f_3e02_cd42_ab1b],
            y: [0x7f03_09a8_04db_ec69, 0xa83b_85f7_3bba_d05f, 0xc609_7273_ad8e_197f, 0xc097_440e_5067_adc1],
        },
        Affine {
            x: [0x846a_56f2_c379_ab34, 0xa8ee_068b_841d_f8d1, 0x2031_4459_176c_68ef, 0xf1af_32d5_915f_1f30],
            y: [0x99c3_7531_5d75_bd50, 0x837c_ffba_f72f_67bc, 0x0613_a418_48d7_723f, 0x23d0_f130_e2d4_1c8b],
        },
        Affine {
            x: [0xed93_e225_d5be_5a2b, 0x6fe7_9983_5934_f3c6, 0x4314_0926_2262_6ffc, 0x50bb_b4d9_7990_216a],
            y: [0x3781_91c6_e57e_c63e, 0x6542_2c40_181d_cdb2, 0x41a8_099b_0236_e0f6, 0x2b10_0118_01fe_49c3],
        },
        Affine {
            x: [0xfc68_b5c5_9b39_1593, 0xc385_f5a2_5982_70fc, 0x7144_f3aa_d19a_dcbb, 0xdd55_8999_83fb_ae0c],
            y: [0x93b8_8b8e_74b8_2ff4, 0xd2e0_3c40_71e7_34c9, 0x9a7a_9eaf_43c0_322a, 0xe6e4_c551_149d_6041],
        },
        Affine {
            x: [0x5fe1_4bfe_80ec_21fe, 0xf6ce_116a_c255_be82, 0x98bc_5a07_2f4a_5d67, 0xfad2_7148_db7e_63af],
            y: [0x90c0_b6ac_29ab_05b3, 0x37a9_a83c_4e25_1ae6, 0x0a7d_c875_c2aa_de7d, 0x7738_7de3_9f0e_1a84],
        },
        Affine {
            x: [0x1e9e_cc49_a56c_0dd7, 0xa5cf_fcd8_4608_6c74, 0x8f7a_1408_f505_aece, 0xb37b_85c0_bef0_c47e],
            y: [0x3596_b6e4_cc0e_6a8f, 0xfd6d_4bbf_6b38_8f23, 0xaba4_53fa_c39c_ef4e, 0x9c13_5ac8_f9f6_28d5],
        },
        Affine {
            x: [0x0a1c_7294_95c8_f8be, 0x2961_c480_3bf3_62bf, 0x9e41_8403_df63_d4ac, 0xc109_f9cb_91ec_e900],
            y: [0xc2d0_95d0_5894_5705, 0xb908_3d96_ddeb_85c0, 0x8469_2b8d_7a40_449b, 0x9bc3_344f_2eee_1ee1],
        },
        Affine {
            x: [0x0d5a_e356_4291_3074, 0x5549_1b27_48a5_42b1, 0x469c_a665_b310_732a, 0x2959_1d52_5f1a_4cc1],
            y: [0xe76f_5b6b_b84f_983f, 0xbe7e_ef41_9f5f_84e1, 0x1200_d496_80ba_a189, 0x6376_551f_18ef_332c],
        },
    ],
    [
        Affine {
            x: [0x2028_8602_4147_519a, 0xd098_1eac_26b3_72f0, 0xa9d4_a7ca_a785_ebc8, 0xd953_c50d_dbdf_58e9],
            y: [0x9d63_61cc_fd59_0f8f, 0x72e9_626b_44e6_c917, 0x7fd9_6110_22eb_64cf, 0x863e_bb7e_9eb2_88f3],
        },
        Affine {
            x: [0x4fe7_ee31_b0e6_3d34, 0xf460_0572_a9e5_4fab, 0xc049_3334_d5e7_b5a4, 0x8589_fb92_06d5_4831],
            y: [0xaa70_f5cc_6583_553a, 0x0879_094a_e256_49e5, 0xcc90_4507_1004_4652, 0xebb0_696d_0254_1c4f],
        },
        Affine {
            x: [0xabba_a0c0_3b89_da99, 0xa6f2_d79e_b828_4022, 0x2784_7862_b81c_05e8, 0x337a_4b59_05e5_4d63],
            y: [0x3c67_500d_21f7_794a, 0x2070_05b7_7d6d_7f61, 0x0a5a_3781_04cf_d6e8, 0x0d65_e0d5_f4c2_fbd6],
        },
        Affine {
            x: [0xd433_e50f_6d35_49cf, 0x6f33_696f_facd_665e, 0x695b_fdac_ce11_fcb4, 0x810e_e252_af7c_9860],
            y: [0x6545_0fe1_7159_bb2c, 0xf7df_bebe_758b_357b, 0x2b05_7e74_d69f_ea72, 0xd485_717a_9273_1745],
        },
        Affine {
            x: [0xce1f_69bb_e83f_7669, 0x09f8_ae82_7287_7d6b, 0x9548_ae54_3244_278d, 0x2077_55de_e3c2_c19c],
            y: [0x87bd_61d9_6fef_1945, 0x1881_3cef_b12d_28c3, 0x9fbc_d1d6_72df_64aa, 0x48dc_5ee5_7154_b00d],
        },
        Affine {
            x: [0xef0f_469e_f49a_3154, 0x3e85_a595_6e2b_2e9a, 0x45aa_ec1e_aa92_4a9c, 0xaa12_dfc8_a09e_4719],
            y: [0x26f2_7227_4df6_9f1d, 0xe0e4_c82c_a2ff_5e73, 0xb9d8_ce73_b7a9_dd44, 0x6c03_6e73_e48c_a901],
        },
        Affine {
            x: [0xe1e4_21e1_a471_53f0, 0xb86c_3b79_9204_18c9, 0x93bd_ce87_705d_7672, 0xf25a_e793_cab7_9a77],
            y: [0x1f31_94a3_6d86_9d0c, 0x9d55_c882_4986_c264, 0x49fb_5ea3_096e_945e, 0x39b8_e653_13db_0a3e],
        },
        Affine {
            x: [0xe341_7bc0_35d0_b34a, 0x440b_386b_8327_c0a7, 0x8fb7_262d_ac03_62d1, 0x2c41_114c_e0cd_f943],
            y: [0x2ba5_cef1_ad95_a0b1, 0xc09b_37a8_67d5_4362, 0x26d6_cdd2_01e4_86c9, 0x2047_7abf_42ff_9297],
        },
        Affine {
            x: [0x0f12_1b41_bc0a_67d2, 0x62d4_760a_444d_248a, 0x0e04_4f1d_659b_4737, 0x08fd_e365_250b_b4a8],
            y: [0xacee_c3da_848b_f287, 0xc2a6_2182_d336_9d6e, 0x3582_dfdc_9244_9482, 0x2f7e_2fd2_565d_6cd7],
        },
        Affine {
            x: [0x0a01_22b5_178a_876b, 0x51ff_96ff_0851_04b4, 0x050b_31ab_14f2_9f76, 0x84ab_b28b_5f87_d4e6],
            y: [0xd5ed_439f_8270_790a, 0x2d6c_b59d_85e3_f46b, 0x75f5_5c1b_6c1e_2212, 0xe543_6f67_1765_5640],
        },
        Affine {
            x: [0xc296_5ecc_9aeb_596d, 0x01ea_03e7_023c_92b4, 0x4704_b4b6_2e01_3961, 0x0ca8_fd3f_905e_a367],
            y: [0x9252_3a42_551b_2b61, 0x1eb7_a89c_390f_cd06, 0xe7f1_d2be_0392_a63e, 0x96dc_a264_4ddb_0c33],
        },
        Affine {
            x: [0x231c_210e_1533_9848, 0xe87a_28e8_7077_8c8d, 0x9d1d_e661_6956_e170, 0x4ac3_c938_2bb0_9c0b],
            y: [0x19be_0551_6998_987d, 0x8b23_76c4_ae09_f4d6, 0x1de0_b765_1a3f_933d, 0x380d_94c7_e397_05f4],
        },
        Affine {
            x: [0x3685_954b_8c31_c31d, 0x6853_3d00_5bf2_1a0c, 0x0bd7_626e_75c7_9ec9, 0xca17_7547_42c6_9d54],
            y: [0xcc6e_daff_f6d2_dbb2, 0xfd0d_8cbd_174a_9d18, 0x875e_8793_aa45_78e8, 0xa976_a713_9cab_2ce6],
        },
        Affine {
            x: [0xce37_ab11_b43e_a1db, 0x0a7f_f1a9_5259_d292, 0x851b_0221_8f84_f186, 0xa722_2bea_defa_ad13],
            y: [0xa2ac_78ec_2b0a_9144, 0x5a02_4051_f2fa_59c5, 0x91d1_eca5_6147_ce38, 0xbe94_d523_bc2a_c690],
        },
        Affine {
            x: [0x2d8d_aefd_79ec_1a0f, 0x3bbc_d6fd_ceb3_9c97, 0xf557_5ffc_58f6_1a95, 0xdbd9_86c4_adf7_b420],
            y: [0x81aa_8814_15f3_9eb7, 0x6ee2_fcf5_b98d_976c, 0x5465_475d_cf2f_717d, 0x8e24_d3c4_6860_bbd0],
        },
    ],
];
