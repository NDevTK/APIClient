//! §6.2 the uncompressed header of a frame.

use super::bits::Bits;
use crate::{Color, Wrong};

/// SWITCHABLE of `interpolation_filter`: each block says its own.
pub const SWITCHABLE: u8 = 4;

/// Segments of a picture, and what the frame says of the blocks of each: SEG_LVL_ALT_Q, SEG_LVL_ALT_L, SEG_LVL_REF_FRAME and SEG_LVL_SKIP.
pub const SEGMENTS: usize = 8;
pub const QUANTIZER: usize = 0;
pub const LEVEL: usize = 1;
pub const REFERENCE: usize = 2;
pub const SKIP: usize = 3;

/// What stays from frame to frame until one says otherwise.
#[derive(Clone, Debug)]
pub struct Kept {
    /// `loop_filter_ref_deltas` and `loop_filter_mode_deltas`.
    pub references: [i32; 4],
    pub modes: [i32; 2],
    /// `FeatureData`, of those that are enabled, and `segmentation_abs_or_delta_update`.
    pub features: [[Option<i32>; 4]; SEGMENTS],
    pub is_absolute: bool,
}

/// §7.2 setup_past_independence.
impl Default for Kept {
    fn default() -> Kept {
        Kept {
            references: [1, 0, -1, -1],
            modes: [0; 2],
            features: [[None; 4]; SEGMENTS],
            is_absolute: false,
        }
    }
}

/// `segmentation_params`, of a frame that has segments.
#[derive(Clone, Debug, Default)]
pub struct Segments {
    /// The probabilities of `segment_id`, where the frame says which segment each block is of.
    pub map: Option<[u8; 7]>,
    /// Those of `seg_id_predicted`, where it says that by the frame before.
    pub predicted: Option<[u8; 3]>,
}

#[derive(Clone, Debug)]
pub struct Header {
    pub is_key: bool,
    pub is_shown: bool,
    /// FrameIsIntra.
    pub is_intra: bool,
    pub is_resilient: bool,
    /// `reset_frame_context`.
    pub resets: u32,
    /// `refresh_frame_flags`.
    pub refreshes: u8,
    /// Of LAST_FRAME, GOLDEN_FRAME and ALTREF_FRAME `ref_frame_idx`, and `ref_frame_sign_bias` with that of INTRA_FRAME before them.
    pub references: [usize; 3],
    pub biases: [bool; 4],
    pub size: [usize; 2],
    /// Of a key frame, and of one that is intra only.
    pub color: Option<Color>,
    /// `allow_high_precision_mv`.
    pub is_precise: bool,
    /// `interpolation_filter`.
    pub filter: u8,
    /// `refresh_frame_context` and `frame_parallel_decoding_mode`.
    pub keeps: bool,
    pub is_parallel: bool,
    /// `frame_context_idx`.
    pub context: usize,
    /// `loop_filter_level` and `loop_filter_sharpness`, and whether the level is another by what a block is.
    pub level: i32,
    pub sharpness: i32,
    pub has_deltas: bool,
    /// `base_q_idx`, `delta_q_y_dc`, `delta_q_uv_dc` and `delta_q_uv_ac`.
    pub quantizer: i32,
    pub deltas: [i32; 3],
    pub is_lossless: bool,
    pub segments: Option<Segments>,
    /// `tile_cols_log2` and `tile_rows_log2`.
    pub tiles: [usize; 2],
    /// `header_size_in_bytes`.
    pub compressed: usize,
}

/// What a frame is by its first bits.
pub enum First<'a> {
    /// One of those that are held is shown again.
    Shown(usize),
    Frame(Box<Header>, &'a [u8]),
}

/// §6.2.2 Color config syntax, of profile 0.
fn color(bits: &mut Bits<'_>) -> Result<Color, Wrong> {
    // The numbers of ITU-T H.273 for those of `color_space`.
    let (primaries, transfer, matrix) = match bits.number(3)? {
        1 => (6, 6, 5),
        2 => (1, 1, 1),
        3 => (6, 6, 6),
        4 => (7, 7, 7),
        5 => (9, 14, 9),
        7 => return Err(Wrong::Broken),
        _ => (2, 2, 2),
    };
    Ok(Color {
        is_full: bits.is()?,
        primaries,
        transfer,
        matrix,
    })
}

/// §6.2.3 Frame size syntax, and that of `render_size`.
fn size(bits: &mut Bits<'_>) -> Result<[usize; 2], Wrong> {
    let mut one = || Ok(bits.number(16)? as usize + 1);
    Ok([one()?, one()?])
}

/// §6.2.4 Render size syntax: what it says has no use for who shows the picture by the size that the file says.
fn render(bits: &mut Bits<'_>) -> Result<(), Wrong> {
    if bits.is()? {
        size(bits)?;
    }
    Ok(())
}

fn sync(bits: &mut Bits<'_>) -> Result<(), Wrong> {
    match bits.number(24)? {
        0x49_8342 => Ok(()),
        _ => Err(Wrong::Broken),
    }
}

impl Header {
    /// §6.2 Uncompressed header syntax. `sizes`: those of the frames that are held.
    pub fn read<'a>(
        bytes: &'a [u8],
        kept: &mut Kept,
        sizes: &[Option<[usize; 2]>; 8],
    ) -> Result<First<'a>, Wrong> {
        let bits = &mut Bits::new(bytes);
        if bits.number(2)? != 2 {
            return Err(Wrong::Broken);
        }
        if bits.number(2)? != 0 {
            return Err(Wrong::Unknown("VP9 of other profiles than 0"));
        }
        if bits.is()? {
            return Ok(First::Shown(bits.number(3)? as usize));
        }
        let is_key = !bits.is()?;
        let is_shown = bits.is()?;
        let is_resilient = bits.is()?;
        let mut new = Header {
            is_key,
            is_shown,
            is_intra: is_key,
            is_resilient,
            resets: 0,
            refreshes: 0xFF,
            references: [0; 3],
            biases: [false; 4],
            size: [0; 2],
            color: None,
            is_precise: false,
            filter: 0,
            keeps: false,
            is_parallel: true,
            context: 0,
            level: 0,
            sharpness: 0,
            has_deltas: false,
            quantizer: 0,
            deltas: [0; 3],
            is_lossless: false,
            segments: None,
            tiles: [0; 2],
            compressed: 0,
        };
        if is_key {
            sync(bits)?;
            new.color = Some(color(bits)?);
            new.size = size(bits)?;
            render(bits)?;
        } else {
            new.is_intra = !is_shown && bits.is()?;
            new.resets = if is_resilient { 0 } else { bits.number(2)? };
            if new.is_intra {
                sync(bits)?;
                new.color = Some(Color {
                    is_full: false,
                    primaries: 6,
                    transfer: 6,
                    matrix: 5,
                });
                new.refreshes = bits.number(8)? as u8;
                new.size = size(bits)?;
                render(bits)?;
            } else {
                new.refreshes = bits.number(8)? as u8;
                new.inter(bits, sizes)?;
            }
        }
        if !is_resilient {
            new.keeps = bits.is()?;
            new.is_parallel = bits.is()?;
        }
        new.context = bits.number(2)? as usize;
        if new.is_intra || is_resilient {
            *kept = Kept::default();
        }
        new.filters(bits, kept)?;
        new.quantizers(bits)?;
        new.segments = segments(bits, kept)?;
        new.tiles(bits)?;
        new.compressed = bits.number(16)? as usize;
        if new.compressed == 0 {
            return Err(Wrong::Broken);
        }
        Ok(First::Frame(Box::new(new), bits.rest()))
    }

    /// What an inter frame says of those that it is made from.
    fn inter(&mut self, bits: &mut Bits<'_>, sizes: &[Option<[usize; 2]>; 8]) -> Result<(), Wrong> {
        for i in 0..3 {
            self.references[i] = bits.number(3)? as usize;
            // §7.2: setup_past_independence sets them back.
            self.biases[i + 1] = bits.is()? && !self.is_resilient;
        }
        // §6.2.5 Frame size with refs syntax.
        let mut found = None;
        for of in self.references {
            if bits.is()? {
                found = Some(sizes[of].ok_or(Wrong::Broken)?);
                break;
            }
        }
        self.size = match found {
            Some(size) => size,
            None => size(bits)?,
        };
        render(bits)?;
        self.is_precise = bits.is()?;
        // §6.2.7 Interpolation filter syntax.
        self.filter = match bits.is()? {
            true => SWITCHABLE,
            false => [1, 0, 2, 3][bits.number(2)? as usize],
        };
        Ok(())
    }

    /// §6.2.8 Loop filter params syntax.
    fn filters(&mut self, bits: &mut Bits<'_>, kept: &mut Kept) -> Result<(), Wrong> {
        self.level = bits.number(6)? as i32;
        self.sharpness = bits.number(3)? as i32;
        self.has_deltas = bits.is()?;
        if self.has_deltas && bits.is()? {
            for of in kept.references.iter_mut().chain(&mut kept.modes) {
                if bits.is()? {
                    *of = bits.signed(6)?;
                }
            }
        }
        Ok(())
    }

    /// §6.2.9 Quantization params syntax.
    fn quantizers(&mut self, bits: &mut Bits<'_>) -> Result<(), Wrong> {
        self.quantizer = bits.number(8)? as i32;
        for of in &mut self.deltas {
            *of = if bits.is()? { bits.signed(4)? } else { 0 };
        }
        self.is_lossless = self.quantizer == 0 && self.deltas == [0; 3];
        Ok(())
    }

    /// §6.2.13 Tile info syntax.
    fn tiles(&mut self, bits: &mut Bits<'_>) -> Result<(), Wrong> {
        let wide = self.size[0].div_ceil(64);
        let [columns, rows] = &mut self.tiles;
        while 64 << *columns < wide {
            *columns += 1;
        }
        while wide >> (*columns + 1) >= 4 && bits.is()? {
            *columns += 1;
        }
        *rows = bits.number(1)? as usize;
        if *rows == 1 {
            *rows += bits.number(1)? as usize;
        }
        Ok(())
    }

    /// §6.3.18 Setup compound reference mode syntax: CompFixedRef and CompVarRef, or none where all references lie on one side.
    pub fn compound(&self) -> Option<(u8, [u8; 2])> {
        let [_, last, golden, other] = self.biases;
        match (last == golden, last == other) {
            (true, true) => None,
            (true, false) => Some((3, [1, 2])),
            (false, true) => Some((2, [1, 3])),
            (false, false) => Some((1, [2, 3])),
        }
    }

    /// MiCols and MiRows: how many blocks of 8x8 it has.
    pub fn eights(&self) -> [usize; 2] {
        self.size.map(|of| of.div_ceil(8))
    }
}

/// §6.2.11 Segmentation params syntax.
fn segments(bits: &mut Bits<'_>, kept: &mut Kept) -> Result<Option<Segments>, Wrong> {
    if !bits.is()? {
        return Ok(None);
    }
    let mut new = Segments::default();
    // §6.2.12 Probability syntax.
    let one = |bits: &mut Bits<'_>| {
        Ok(match bits.is()? {
            true => bits.number(8)? as u8,
            false => 255,
        })
    };
    if bits.is()? {
        let mut map = [0; 7];
        for of in &mut map {
            *of = one(bits)?;
        }
        new.map = Some(map);
        if bits.is()? {
            let mut all = [0; 3];
            for of in &mut all {
                *of = one(bits)?;
            }
            new.predicted = Some(all);
        }
    }
    if bits.is()? {
        kept.is_absolute = bits.is()?;
        for features in &mut kept.features {
            for (of, (wide, is_signed)) in
                (features.iter_mut()).zip([(8, true), (6, true), (2, false), (0, false)])
            {
                *of = match (bits.is()?, is_signed) {
                    (false, _) => None,
                    (true, true) => Some(bits.signed(wide)?),
                    (true, false) => Some(bits.number(wide)? as i32),
                };
            }
        }
    }
    Ok(Some(new))
}
