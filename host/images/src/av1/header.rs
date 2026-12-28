//! A frame's header (AV1 §5.9 "Frame header OBU syntax").
//!
//! Residual. Not covered: a frame that is predicted from others. The next diff builds: inter prediction, with the frames that are
//! kept for it. Absence shows as: an animated picture that stops at its first frame, and a layered one that has no picture.

use super::bits::Bits;
use super::sequence::Sequence;

mod filters;
mod grain;
mod quantizer;
mod tiles;

pub use filters::{Cdef, LoopFilter, Restoration, RestorationKind};
pub use grain::Grain;
pub use quantizer::{Quantizer, Segmentation};
pub use tiles::Tiles;

#[derive(Clone, Debug)]
pub struct Header {
    /// The frame's size, and the width it is upscaled to from its coded one.
    pub width: usize,
    pub height: usize,
    pub upscaled_width: usize,
    /// SuperresDenom, 8 where the frame is not upscaled.
    pub superres_denominator: usize,
    pub disable_cdf_update: bool,
    pub screen_content_tools: bool,
    pub intrabc: bool,
    pub tiles: Tiles,
    pub quantizer: Quantizer,
    pub segmentation: Segmentation,
    /// delta_q_res and delta_lf_res where they are present, and delta_lf_multi.
    pub delta_q: Option<u32>,
    pub delta_lf: Option<u32>,
    pub delta_lf_multi: bool,
    /// LosslessArray, by segment.
    pub lossless: [bool; 8],
    pub loop_filter: LoopFilter,
    pub cdef: Option<Cdef>,
    /// Each plane's, where it has one.
    pub restoration: [Option<Restoration>; 3],
    pub tx_mode_select: bool,
    pub reduced_tx_set: bool,
    pub grain: Option<Grain>,
}

/// What a frame header states.
pub enum Stated {
    Frame(Box<Header>),
    /// A frame that is not there on its own: one that is predicted from others, one that is kept to be shown later, or one that was
    /// kept.
    Other,
}

impl Header {
    /// MiCols and MiRows: the frame's sides in units of four samples, of which there is an even number.
    pub fn units(&self) -> [usize; 2] {
        [self.width, self.height].map(|side| side.div_ceil(8) * 2)
    }

    /// get_qindex(1, segment).
    pub fn quantizer_index(&self, segment: usize) -> i32 {
        self.segmentation
            .quantizer_index(segment, self.quantizer.base)
    }
}

const KEY_FRAME: u32 = 0;

/// uncompressed_header. `layer` is the temporal and the spatial layer of the frame.
pub fn read(bits: &mut Bits, of: &Sequence, layer: [u32; 2]) -> Result<Stated, ()> {
    stated(bits, of, layer).ok_or(())
}

fn stated(bits: &mut Bits, of: &Sequence, layer: [u32; 2]) -> Option<Stated> {
    if !of.is_reduced {
        let model = of
            .decoder_model
            .as_ref()
            .filter(|_| !of.equal_picture_interval);
        let is_existing = bits.flag()?;
        if is_existing || bits.f(2)? != KEY_FRAME || !bits.flag()? {
            return Some(Stated::Other);
        }
        if let Some(model) = model {
            bits.f(model.frame_presentation_time_length)?;
        }
    }
    let disable_cdf_update = bits.flag()?;
    let screen_content_tools = match of.screen_content_tools {
        Some(given) => given,
        None => bits.flag()?,
    };
    if screen_content_tools && of.integer_mv.is_none() {
        // force_integer_mv, which a frame of intra blocks has anyway.
        bits.flag()?;
    }
    if let Some([_, length]) = of.frame_ids {
        bits.f(length)?;
    }
    let overrides_size = !of.is_reduced && bits.flag()?;
    bits.f(of.order_hint_bits)?;
    if let Some(model) = &of.decoder_model
        && bits.flag()?
    {
        for (idc, is_modelled) in &of.operating_points {
            let holds = idc >> layer[0] & 1 == 1 && idc >> (layer[1] + 8) & 1 == 1;
            if *is_modelled && (*idc == 0 || holds) {
                bits.f(model.buffer_removal_time_length)?;
            }
        }
    }
    let [upscaled_width, height] = match overrides_size {
        true => [bits.f(of.size_bits[0])? + 1, bits.f(of.size_bits[1])? + 1],
        false => of.max_size,
    }
    .map(|side| side as usize);
    let superres_denominator = match of.superres && bits.flag()? {
        true => bits.f(3)? as usize + 9,
        false => 8,
    };
    let width = (upscaled_width * 8 + superres_denominator / 2) / superres_denominator;
    if bits.flag()? {
        // render_size
        bits.f(32)?;
    }
    let intrabc = screen_content_tools && width == upscaled_width && bits.flag()?;
    if !of.is_reduced && !disable_cdf_update {
        let _disable_frame_end_update_cdf = bits.flag()?;
    }
    let units = [width, height].map(|side| side.div_ceil(8) * 2);
    let tiles = Tiles::read(bits, units, of.is_large)?;
    let quantizer = Quantizer::read(bits, &of.color)?;
    let segmentation = Segmentation::read(bits)?;
    let delta_q = match quantizer.base > 0 && bits.flag()? {
        true => Some(bits.f(2)?),
        false => None,
    };
    let (mut delta_lf, mut delta_lf_multi) = (None, false);
    if delta_q.is_some() && !intrabc && bits.flag()? {
        delta_lf = Some(bits.f(2)?);
        delta_lf_multi = bits.flag()?;
    }
    let lossless = std::array::from_fn(|segment| {
        segmentation.quantizer_index(segment, quantizer.base) == 0 && quantizer.has_no_deltas()
    });
    let is_coded_lossless = lossless == [true; 8];
    let loop_filter = match is_coded_lossless || intrabc {
        true => LoopFilter::default(),
        false => LoopFilter::read(bits, of.color.is_mono)?,
    };
    let cdef = match is_coded_lossless || intrabc || !of.cdef {
        true => None,
        false => Some(Cdef::read(bits, of.color.is_mono)?),
    };
    let is_all_lossless = is_coded_lossless && width == upscaled_width;
    let restoration = match is_all_lossless || intrabc || !of.restoration {
        true => [None; 3],
        false => Restoration::read(bits, of)?,
    };
    let tx_mode_select = !is_coded_lossless && bits.flag()?;
    let reduced_tx_set = bits.flag()?;
    let grain = match of.film_grain && bits.flag()? {
        true => Some(Grain::read(bits, &of.color)?),
        false => None,
    };
    Some(Stated::Frame(Box::new(Header {
        width,
        height,
        upscaled_width,
        superres_denominator,
        disable_cdf_update,
        screen_content_tools,
        intrabc,
        tiles,
        quantizer,
        segmentation,
        delta_q,
        delta_lf,
        delta_lf_multi,
        lossless,
        loop_filter,
        cdef,
        restoration,
        tx_mode_select,
        reduced_tx_set,
        grain,
    })))
}
