//! What a tile has learned of its symbols' frequencies (AV1 §8.3 "Parsing process for CDF encoded syntax elements").

use super::defaults::*;

/// Frequencies, of which the last number counts the symbols that were read by them.
trait Learned: Sized {
    /// Those of all of these begin to count again, as load_cdfs has it.
    fn forget(of: &mut [Self]);
}

impl Learned for u16 {
    fn forget(of: &mut [u16]) {
        if let Some(count) = of.last_mut() {
            *count = 0;
        }
    }
}

impl<T: Learned, const N: usize> Learned for [T; N] {
    fn forget(of: &mut [[T; N]]) {
        of.iter_mut().for_each(|of| T::forget(of));
    }
}

macro_rules! learned {
    ($(#[$about:meta])* pub struct $name:ident { $($(#[$more:meta])* pub $field:ident: $type:ty,)* }) => {
        $(#[$about])*
        #[derive(Clone)]
        pub struct $name { $($(#[$more])* pub $field: $type,)* }

        impl Learned for $name {
            fn forget(of: &mut [$name]) {
                for of in of {
                    $(Learned::forget(std::slice::from_mut(&mut of.$field));)*
                }
            }
        }
    };
}

learned! {
    /// Those of a motion vector's component: a row or a column.
    pub struct Component {
        pub sign: [u16; 2],
        pub class: [u16; 11],
        pub class0_bit: [u16; 2],
        pub class0_quarters: [[u16; 4]; 2],
        pub class0_eighth: [u16; 2],
        pub bits: [[u16; 2]; 10],
        pub quarters: [u16; 4],
        pub eighth: [u16; 2],
    }
}

learned! {
    /// Those of the vectors into other frames, or into the frame itself.
    pub struct Vectors {
        pub joint: [u16; 4],
        /// Of the rows and of the columns.
        pub components: [Component; 2],
    }
}

learned! {
    /// Those of the coefficients, which begin by the frame's quantizer.
    pub struct Levels {
        pub all_zero: [[[u16; 2]; 13]; 5],
        pub eob_pt_16: [[[u16; 5]; 2]; 2],
        pub eob_pt_32: [[[u16; 6]; 2]; 2],
        pub eob_pt_64: [[[u16; 7]; 2]; 2],
        pub eob_pt_128: [[[u16; 8]; 2]; 2],
        pub eob_pt_256: [[[u16; 9]; 2]; 2],
        pub eob_pt_512: [[u16; 10]; 2],
        pub eob_pt_1024: [[u16; 11]; 2],
        pub eob_extra: [[[[u16; 2]; 9]; 2]; 5],
        pub dc_sign: [[[u16; 2]; 3]; 2],
        pub base_eob: [[[[u16; 3]; 4]; 2]; 5],
        pub base: [[[[u16; 4]; 42]; 2]; 5],
        pub br: [[[[u16; 4]; 21]; 2]; 5],
    }
}

learned! {
    /// Those of a plane's palette of 2 to 8 colours.
    pub struct ColorIndices {
        pub two: [[u16; 2]; 5],
        pub three: [[u16; 3]; 5],
        pub four: [[u16; 4]; 5],
        pub five: [[u16; 5]; 5],
        pub six: [[u16; 6]; 5],
        pub seven: [[u16; 7]; 5],
        pub eight: [[u16; 8]; 5],
    }
}

learned! {
    pub struct Cdfs {
        pub y_mode: [[[u16; 13]; 5]; 5],
        pub uv_mode: [[u16; 13]; 13],
        pub uv_mode_or_from_luma: [[u16; 14]; 13],
        pub angle_delta: [[u16; 7]; 8],
        pub intrabc: [u16; 2],
        pub partition_8: [[u16; 4]; 4],
        /// Of blocks with sides of 16, 32 and 64.
        pub partition: [[[u16; 10]; 4]; 3],
        pub partition_128: [[u16; 8]; 4],
        pub tx_8: [[u16; 2]; 3],
        /// Of the deeper ones: 16, 32 and 64.
        pub tx: [[[u16; 3]; 3]; 3],
        pub txfm_split: [[u16; 2]; 21],
        pub filter_intra: [[u16; 2]; 22],
        pub filter_intra_mode: [u16; 5],
        pub segment: [[u16; 8]; 3],
        pub skip: [[u16; 2]; 3],
        /// By MvCtx.
        pub vectors: [Vectors; 2],
        pub palette_y: [[[u16; 2]; 3]; 7],
        pub palette_uv: [[u16; 2]; 2],
        pub palette_sizes: [[[u16; 7]; 7]; 2],
        pub color_indices: [ColorIndices; 2],
        pub delta_q: [u16; 4],
        /// One for all, and one for each of the four levels.
        pub delta_lf: [[u16; 4]; 5],
        pub intra_tx_1: [[[u16; 7]; 13]; 2],
        pub intra_tx_2: [[[u16; 5]; 13]; 3],
        pub inter_tx_1: [[u16; 16]; 2],
        pub inter_tx_2: [u16; 12],
        pub inter_tx_3: [[u16; 2]; 4],
        pub cfl_signs: [u16; 8],
        pub cfl_alpha: [[u16; 16]; 6],
        pub wiener: [u16; 2],
        pub self_guided: [u16; 2],
        pub restoration: [u16; 3],
        pub levels: Levels,
        /// Those of the blocks of a frame that others are made for.
        pub inter: Inter,
    }
}

learned! {
    pub struct Inter {
        pub y_mode: [[u16; 13]; 4],
        pub segment_predicted: [[u16; 2]; 3],
        pub filter: [[u16; 3]; 16],
        pub moves: [[u16; 3]; 22],
        pub obmc: [[u16; 2]; 22],
        pub new_mv: [[u16; 2]; 6],
        pub zero_mv: [[u16; 2]; 2],
        pub ref_mv: [[u16; 2]; 6],
        pub pair_mode: [[u16; 8]; 8],
        pub drl: [[u16; 2]; 3],
        pub is_inter: [[u16; 2]; 4],
        pub is_pair: [[u16; 2]; 5],
        pub skip_mode: [[u16; 2]; 3],
        pub pair_forward: [[[u16; 2]; 3]; 3],
        pub pair_backward: [[[u16; 2]; 2]; 3],
        pub single: [[[u16; 2]; 6]; 3],
        pub pair_kind: [[u16; 2]; 5],
        pub pair_one_way: [[[u16; 2]; 3]; 3],
        pub compound_type: [[u16; 2]; 22],
        pub with_intra: [[u16; 2]; 3],
        pub intra_mode: [[u16; 4]; 3],
        pub wedge: [[u16; 16]; 22],
        pub intra_wedge: [[u16; 2]; 22],
        pub is_masked: [[u16; 2]; 6],
        pub is_even: [[u16; 2]; 6],
    }
}

impl Cdfs {
    /// init_non_coeff_cdfs and init_coeff_cdfs.
    pub fn new(base_quantizer: i32) -> Box<Cdfs> {
        let q = match base_quantizer {
            ..=20 => 0,
            21..=60 => 1,
            61..=120 => 2,
            _ => 3,
        };
        let component = |i: usize| Component {
            sign: MV_SIGN,
            class: MV_CLASS[i],
            class0_bit: MV_CLASS0_BIT,
            class0_quarters: MV_CLASS0_FR[i],
            class0_eighth: MV_CLASS0_HP,
            bits: MV_BIT,
            quarters: MV_FR[i],
            eighth: MV_HP,
        };
        let vectors = Vectors {
            joint: MV_JOINT,
            components: [component(0), component(1)],
        };
        Box::new(Cdfs {
            y_mode: INTRA_FRAME_Y_MODE,
            uv_mode: UV_MODE_CFL_NOT_ALLOWED,
            uv_mode_or_from_luma: UV_MODE_CFL_ALLOWED,
            angle_delta: ANGLE_DELTA,
            intrabc: INTRABC,
            partition_8: PARTITION_W8,
            partition: [PARTITION_W16, PARTITION_W32, PARTITION_W64],
            partition_128: PARTITION_W128,
            tx_8: TX_8X8,
            tx: [TX_16X16, TX_32X32, TX_64X64],
            txfm_split: TXFM_SPLIT,
            filter_intra: FILTER_INTRA,
            filter_intra_mode: FILTER_INTRA_MODE,
            segment: SEGMENT_ID,
            skip: SKIP,
            vectors: [vectors.clone(), vectors],
            palette_y: PALETTE_Y_MODE,
            palette_uv: PALETTE_UV_MODE,
            palette_sizes: [PALETTE_Y_SIZE, PALETTE_UV_SIZE],
            color_indices: [
                ColorIndices {
                    two: PALETTE_SIZE_2_Y_COLOR,
                    three: PALETTE_SIZE_3_Y_COLOR,
                    four: PALETTE_SIZE_4_Y_COLOR,
                    five: PALETTE_SIZE_5_Y_COLOR,
                    six: PALETTE_SIZE_6_Y_COLOR,
                    seven: PALETTE_SIZE_7_Y_COLOR,
                    eight: PALETTE_SIZE_8_Y_COLOR,
                },
                ColorIndices {
                    two: PALETTE_SIZE_2_UV_COLOR,
                    three: PALETTE_SIZE_3_UV_COLOR,
                    four: PALETTE_SIZE_4_UV_COLOR,
                    five: PALETTE_SIZE_5_UV_COLOR,
                    six: PALETTE_SIZE_6_UV_COLOR,
                    seven: PALETTE_SIZE_7_UV_COLOR,
                    eight: PALETTE_SIZE_8_UV_COLOR,
                },
            ],
            delta_q: DELTA_Q,
            delta_lf: [DELTA_LF; 5],
            intra_tx_1: INTRA_TX_TYPE_SET1,
            intra_tx_2: INTRA_TX_TYPE_SET2,
            inter_tx_1: INTER_TX_TYPE_SET1,
            inter_tx_2: INTER_TX_TYPE_SET2,
            inter_tx_3: INTER_TX_TYPE_SET3,
            cfl_signs: CFL_SIGN,
            cfl_alpha: CFL_ALPHA,
            wiener: USE_WIENER,
            self_guided: USE_SGRPROJ,
            restoration: RESTORATION_TYPE,
            levels: Levels {
                all_zero: TXB_SKIP[q],
                eob_pt_16: EOB_PT_16[q],
                eob_pt_32: EOB_PT_32[q],
                eob_pt_64: EOB_PT_64[q],
                eob_pt_128: EOB_PT_128[q],
                eob_pt_256: EOB_PT_256[q],
                eob_pt_512: EOB_PT_512[q],
                eob_pt_1024: EOB_PT_1024[q],
                eob_extra: EOB_EXTRA[q],
                dc_sign: DC_SIGN[q],
                base_eob: COEFF_BASE_EOB[q],
                base: COEFF_BASE[q],
                br: COEFF_BR[q],
            },
            inter: Inter {
                y_mode: Y_MODE,
                segment_predicted: SEGMENT_ID_PREDICTED,
                filter: INTERP_FILTER,
                moves: MOTION_MODE,
                obmc: USE_OBMC,
                new_mv: NEW_MV,
                zero_mv: ZERO_MV,
                ref_mv: REF_MV,
                pair_mode: COMPOUND_MODE,
                drl: DRL_MODE,
                is_inter: IS_INTER,
                is_pair: COMP_MODE,
                skip_mode: SKIP_MODE,
                pair_forward: COMP_REF,
                pair_backward: COMP_BWD_REF,
                single: SINGLE_REF,
                pair_kind: COMP_REF_TYPE,
                pair_one_way: UNI_COMP_REF,
                compound_type: COMPOUND_TYPE,
                with_intra: INTER_INTRA,
                intra_mode: INTER_INTRA_MODE,
                wedge: WEDGE_INDEX,
                intra_wedge: WEDGE_INTER_INTRA,
                is_masked: COMP_GROUP_IDX,
                is_even: COMPOUND_IDX,
            },
        })
    }

    /// Those of a frame that goes on from these.
    pub fn forgets(&mut self) {
        Learned::forget(std::slice::from_mut(self));
    }
}
