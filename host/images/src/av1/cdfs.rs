//! What a tile has learned of its symbols' frequencies (AV1 §8.3 "Parsing process for CDF encoded syntax elements").

use super::defaults::*;

/// Those of a motion vector's component: a row or a column.
#[derive(Clone)]
pub struct Component {
    pub sign: [u16; 2],
    pub class: [u16; 11],
    pub class0_bit: [u16; 2],
    pub bits: [[u16; 2]; 10],
}

/// Those of the coefficients, which begin by the frame's quantizer.
#[derive(Clone)]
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

/// Those of a plane's palette of 2 to 8 colours.
#[derive(Clone)]
pub struct ColorIndices(
    pub [[u16; 2]; 5],
    pub [[u16; 3]; 5],
    pub [[u16; 4]; 5],
    pub [[u16; 5]; 5],
    pub [[u16; 6]; 5],
    pub [[u16; 7]; 5],
    pub [[u16; 8]; 5],
);

#[derive(Clone)]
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
    pub mv_joint: [u16; 4],
    pub mv: [Component; 2],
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
            bits: MV_BIT,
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
            mv_joint: MV_JOINT,
            mv: [component(0), component(1)],
            palette_y: PALETTE_Y_MODE,
            palette_uv: PALETTE_UV_MODE,
            palette_sizes: [PALETTE_Y_SIZE, PALETTE_UV_SIZE],
            color_indices: [
                ColorIndices(
                    PALETTE_SIZE_2_Y_COLOR,
                    PALETTE_SIZE_3_Y_COLOR,
                    PALETTE_SIZE_4_Y_COLOR,
                    PALETTE_SIZE_5_Y_COLOR,
                    PALETTE_SIZE_6_Y_COLOR,
                    PALETTE_SIZE_7_Y_COLOR,
                    PALETTE_SIZE_8_Y_COLOR,
                ),
                ColorIndices(
                    PALETTE_SIZE_2_UV_COLOR,
                    PALETTE_SIZE_3_UV_COLOR,
                    PALETTE_SIZE_4_UV_COLOR,
                    PALETTE_SIZE_5_UV_COLOR,
                    PALETTE_SIZE_6_UV_COLOR,
                    PALETTE_SIZE_7_UV_COLOR,
                    PALETTE_SIZE_8_UV_COLOR,
                ),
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
        })
    }
}
