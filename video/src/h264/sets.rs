//! §7.3.2 Sequence and picture parameter sets, for as much of them as a decoder of frames needs.

use super::bits::Bits;
use super::tables::{SCALE, SCALE_8X8, ZIGZAG, ZIGZAG_8X8};
use crate::{Color, Wrong};

/// Table A-1: the macroblocks of the largest picture of level 6.2.
const MOST: u32 = 139_264;

/// `ScalingList4x4` and `ScalingList8x8`, as rows of columns.
#[derive(Clone, PartialEq, Debug)]
pub struct Scales {
    pub four: [[u8; 16]; 6],
    pub eight: [[u8; 64]; 2],
}

/// §7.4.2.1.1 "Flat_4x4_16" and "Flat_8x8_16".
const FLAT: Scales = Scales {
    four: [[16; 16]; 6],
    eight: [[16; 64]; 2],
};

#[derive(Clone, PartialEq, Debug)]
pub struct Sequence {
    /// `chroma_format_idc` is 1; a picture without colour has 0.
    pub has_color: bool,
    pub scales: Option<Scales>,
    pub frame_bits: u32,
    pub order: Order,
    pub references: u32,
    pub may_skip: bool,
    /// In macroblocks.
    pub width: u32,
    pub height: u32,
    pub infers_eight: bool,
    /// The columns and rows that are not shown, at the left, the right, the top and the bottom.
    pub crop: [u32; 4],
    pub color: Color,
}

/// §8.2.1 "Decoding process for picture order count", by `pic_order_cnt_type`.
#[derive(Clone, PartialEq, Debug)]
pub enum Order {
    Said {
        bits: u32,
    },
    Counted {
        is_same: bool,
        other: i32,
        between: i32,
        cycle: Vec<i32>,
    },
    AsDecoded,
}

/// Table 7-2, the lists that are said, each with what it falls back on.
fn scales(bits: &mut Bits<'_>, count: usize, before: &Scales) -> Scales {
    let mut all = before.clone();
    for i in 0..count {
        let is_said = bits.flag();
        if i < 6 {
            let usual = SCALE[i / 3];
            let back = if i % 3 == 0 {
                before.four[i]
            } else {
                all.four[i - 1]
            };
            all.four[i] = match is_said {
                true => scale(bits, &ZIGZAG).unwrap_or(usual),
                false => back,
            };
        } else {
            // Those of 4:4:4 are behind them and are not read here.
            let back = before.eight[i - 6];
            all.eight[i - 6] = match is_said {
                true => scale(bits, &ZIGZAG_8X8).unwrap_or(SCALE_8X8[i - 6]),
                false => back,
            };
        }
    }
    all
}

/// §7.3.2.1.1.1, or none for the usual one.
fn scale<const N: usize>(bits: &mut Bits<'_>, scan: &[u8; N]) -> Option<[u8; N]> {
    let (mut list, mut last, mut next) = ([0; N], 8i32, 8i32);
    for (i, at) in scan.iter().enumerate() {
        if next != 0 {
            next = last.wrapping_add(bits.signed()) & 0xFF;
            if i == 0 && next == 0 {
                return None;
            }
        }
        last = if next == 0 { last } else { next };
        list[usize::from(*at)] = last as u8;
    }
    Some(list)
}

impl Sequence {
    /// §7.3.2.1.1, with its number.
    pub fn read(bytes: &[u8]) -> Result<(u32, Sequence), Wrong> {
        let mut bits = Bits::new(bytes);
        let bits = &mut bits;
        let profile = bits.read(8) as u8;
        // The constraints and the level, by which nothing is read here.
        bits.read(16);
        let number = bits.unsigned();
        let (mut has_color, mut said) = (true, None);
        if matches!(profile, 100 | 110 | 122 | 244 | 44 | 83 | 86 | 118 | 128) {
            let format = bits.unsigned();
            let depths = [bits.unsigned(), bits.unsigned()];
            let is_lossless = bits.flag();
            if format > 1 || depths != [0, 0] || is_lossless {
                return Err(Wrong::Unknown("samples that are not 4:2:0 in 8 bits"));
            }
            has_color = format == 1;
            if bits.flag() {
                let usual = Scales {
                    four: std::array::from_fn(|i| SCALE[i / 3]),
                    eight: SCALE_8X8,
                };
                said = Some(scales(bits, 8, &usual));
            }
        }
        let frame_bits = bits.unsigned().saturating_add(4);
        let order = match bits.unsigned() {
            0 => Order::Said {
                bits: bits.unsigned().saturating_add(4),
            },
            1 => {
                let is_same = bits.flag();
                let (other, between) = (bits.signed(), bits.signed());
                let count = bits.unsigned();
                if count > 255 {
                    return Err(Wrong::Broken);
                }
                Order::Counted {
                    is_same,
                    other,
                    between,
                    cycle: (0..count).map(|_| bits.signed()).collect(),
                }
            }
            2 => Order::AsDecoded,
            _ => return Err(Wrong::Broken),
        };
        let references = bits.unsigned();
        let may_skip = bits.flag();
        let (width, height) = (
            bits.unsigned().saturating_add(1),
            bits.unsigned().saturating_add(1),
        );
        let is_frames = bits.flag();
        if !is_frames {
            return Err(Wrong::Unknown("pictures of two fields"));
        }
        let infers_eight = bits.flag();
        let mut crop = [0; 4];
        if bits.flag() {
            let unit = if has_color { 2 } else { 1 };
            crop = std::array::from_fn(|_| bits.unsigned().saturating_mul(unit));
        }
        let is_large = u64::from(width) * u64::from(height) > MOST.into();
        let is_sound = frame_bits <= 16
            && !matches!(order, Order::Said { bits } if bits > 16)
            && references <= 16
            && number <= 31;
        if is_large || !is_sound || crop[0].saturating_add(crop[1]) >= 16 * width {
            return Err(Wrong::Broken);
        }
        if crop[2].saturating_add(crop[3]) >= 16 * height {
            return Err(Wrong::Broken);
        }
        let mut new = Sequence {
            has_color,
            scales: said,
            frame_bits,
            order,
            references,
            may_skip,
            width,
            height,
            infers_eight,
            crop,
            color: Color {
                is_full: false,
                primaries: 2,
                transfer: 2,
                matrix: 2,
            },
        };
        if bits.flag() {
            new.usability(bits);
        }
        if bits.is_over() {
            return Err(Wrong::Broken);
        }
        Ok((number, new))
    }

    /// §E.1.1 VUI parameters, up to those of the colours: when a picture is shown is the container's word.
    fn usability(&mut self, bits: &mut Bits<'_>) {
        /// "Extended_SAR".
        const EXTENDED: u32 = 255;
        if bits.flag() && bits.read(8) == EXTENDED {
            bits.read(32);
        }
        if bits.flag() {
            bits.flag();
        }
        if bits.flag() {
            bits.read(3);
            self.color.is_full = bits.flag();
            if bits.flag() {
                self.color.primaries = bits.read(8) as u8;
                self.color.transfer = bits.read(8) as u8;
                self.color.matrix = bits.read(8) as u8;
            }
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Set {
    pub sequence: u32,
    pub is_arithmetic: bool,
    pub has_order: bool,
    /// `num_ref_idx_l0_default_active_minus1` and that of the other list, with one more.
    pub active: [u32; 2],
    pub is_weighted: bool,
    pub weighs_two: u32,
    pub quantizer: i32,
    /// `chroma_qp_index_offset` and `second_chroma_qp_index_offset`.
    pub color: [i32; 2],
    pub has_deblocking: bool,
    pub is_constrained: bool,
    pub has_redundant: bool,
    pub has_eight: bool,
    /// By which a block is made larger again: for each list the factors of each of the 52 quantizers.
    pub four: Box<[[[i32; 16]; 52]; 6]>,
    pub eight: Box<[[[i32; 64]; 52]; 2]>,
}

impl Set {
    /// §7.3.2.2, with its number, which reads the sequence that it names.
    pub fn read<'s>(
        bytes: &[u8],
        sequences: impl Fn(u32) -> Option<&'s Sequence>,
    ) -> Result<(u32, Set), Wrong> {
        let mut bits = Bits::new(bytes);
        let bits = &mut bits;
        let (number, sequence) = (bits.unsigned(), bits.unsigned());
        let is_arithmetic = bits.flag();
        let has_order = bits.flag();
        if bits.unsigned() != 0 {
            return Err(Wrong::Unknown("groups of slices"));
        }
        let active = [bits.unsigned(), bits.unsigned()].map(|of| of.saturating_add(1));
        let is_weighted = bits.flag();
        let weighs_two = bits.read(2);
        let quantizer = 26 + bits.signed();
        bits.signed();
        let color = bits.signed();
        let has_deblocking = bits.flag();
        let is_constrained = bits.flag();
        let has_redundant = bits.flag();
        let (mut has_eight, mut second) = (false, color);
        let of = sequences(sequence).ok_or(Wrong::Broken)?;
        let mut all = of.scales.clone().unwrap_or(FLAT);
        if bits.has_more() {
            has_eight = bits.flag();
            if bits.flag() {
                let usual = of.scales.clone().unwrap_or(Scales {
                    four: std::array::from_fn(|i| SCALE[i / 3]),
                    eight: SCALE_8X8,
                });
                all = scales(bits, if has_eight { 8 } else { 6 }, &usual);
            }
            second = bits.signed();
        }
        let is_sound = number <= 255
            && active.iter().all(|of| *of <= 32)
            && (0..=51).contains(&quantizer)
            && [color, second].iter().all(|of| (-12..=12).contains(of))
            && weighs_two <= 2;
        if !is_sound || bits.is_over() {
            return Err(Wrong::Broken);
        }
        let (four, eight) = super::transform::factors(&all);
        let new = Set {
            sequence,
            is_arithmetic,
            has_order,
            active,
            is_weighted,
            weighs_two,
            quantizer,
            color: [color, second],
            has_deblocking,
            is_constrained,
            has_redundant,
            has_eight,
            four,
            eight,
        };
        Ok((number, new))
    }
}
