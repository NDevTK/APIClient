//! A frame's header (AV1 §5.9 "Frame header OBU syntax").

use std::sync::Arc;

use super::bits::Bits;
use super::sequence::{Color, Sequence};

mod filters;
mod grain;
mod motion;
mod quantizer;
mod references;
mod tiles;

pub use filters::{Cdef, DELTAS, Deltas, LoopFilter, Restoration, RestorationKind};
pub use grain::Grain;
pub use motion::{Motion, STILL};
pub use quantizer::{Features, Quantizer, Segmentation};
pub use tiles::Tiles;

/// The frames that a block is made from, by the numbers of §6.10.24 "Ref frames semantics": the frame itself, and those that a header names.
pub const INTRA: i8 = 0;
pub const LAST: i8 = 1;
pub const LAST2: i8 = 2;
pub const LAST3: i8 = 3;
pub const GOLDEN: i8 = 4;
pub const BACKWARD: i8 = 5;
pub const ALTERNATE2: i8 = 6;
pub const ALTERNATE: i8 = 7;
/// How many a header names, and how many are kept for that.
pub const NAMED: usize = 7;
pub const KEPT: usize = 8;

/// What the headers behind a frame's take from its own (§7.20 "Reference frame update process").
#[derive(Clone, Debug)]
pub struct Known {
    /// UpscaledWidth, FrameWidth and FrameHeight.
    pub upscaled_width: usize,
    pub width: usize,
    pub height: usize,
    pub is_key: bool,
    /// FrameIsIntra: no block of it is made from another frame.
    pub is_intra: bool,
    /// showable_frame.
    pub can_be_shown: bool,
    pub id: u32,
    pub order_hint: u32,
    /// OrderHints, by the numbers of the frames that it is made from.
    pub order_hints: [u32; KEPT],
    /// gm_params, by those too.
    pub motions: [Motion; KEPT],
    pub deltas: Deltas,
    pub features: Features,
    pub grain: Option<Grain>,
    pub color: Color,
}

impl Known {
    /// MiCols and MiRows: the frame's sides in units of four samples, of which there is an even number.
    pub fn units(&self) -> [usize; 2] {
        [self.width, self.height].map(|side| side.div_ceil(8) * 2)
    }
}

#[derive(Clone, Debug)]
pub struct Header {
    pub known: Arc<Known>,
    /// refresh_frame_flags.
    pub refreshes: u8,
    pub is_shown: bool,
    /// ref_frame_idx: which of the kept ones the frames are that it is made from.
    pub references: [usize; NAMED],
    /// RefFrameSignBias, by the numbers of those.
    pub is_behind: [bool; KEPT],
    /// Which of the kept ones it goes on from, by primary_ref_frame.
    pub before: Option<usize>,
    /// The frame's size, and the width it is upscaled to from its coded one.
    pub width: usize,
    pub height: usize,
    pub upscaled_width: usize,
    /// SuperresDenom, 8 where the frame is not upscaled.
    pub superres_denominator: usize,
    pub disable_cdf_update: bool,
    /// Whether the frames behind it go on from what its blocks were like: disable_frame_end_update_cdf is 0.
    pub leaves_cdfs: bool,
    pub screen_content_tools: bool,
    /// force_integer_mv and allow_high_precision_mv.
    pub whole_vectors: bool,
    pub fine_vectors: bool,
    pub intrabc: bool,
    /// interpolation_filter, or none where each block says it.
    pub filter: Option<u8>,
    /// is_motion_mode_switchable and allow_warped_motion.
    pub motion_modes: bool,
    pub warps: bool,
    /// use_ref_frame_mvs.
    pub motion_fields: bool,
    /// reference_select.
    pub has_pairs: bool,
    /// SkipModeFrame, where skip_mode_present is 1.
    pub skip_mode: Option<[i8; 2]>,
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
}

/// What a frame header states.
pub enum Stated {
    Frame(Box<Header>),
    /// One of those that are kept is shown.
    Shown(usize),
}

impl Header {
    pub fn units(&self) -> [usize; 2] {
        self.known.units()
    }

    /// get_qindex(1, segment).
    pub fn quantizer_index(&self, segment: usize) -> i32 {
        self.segmentation
            .quantizer_index(segment, self.quantizer.base)
    }
}

const KEY_FRAME: u32 = 0;
const INTRA_ONLY_FRAME: u32 = 2;
const SWITCH_FRAME: u32 = 3;
/// PRIMARY_REF_NONE.
const NOBODY: u32 = 7;

/// The sizes of a frame, and SuperresDenom.
struct Sizes {
    upscaled_width: usize,
    width: usize,
    height: usize,
    superres_denominator: usize,
}

impl Sizes {
    /// The end of superres_params, of a frame that is to be of this size.
    fn of(bits: &mut Bits, of: &Sequence, [width, height]: [usize; 2]) -> Option<Sizes> {
        let denominator = match of.superres && bits.flag()? {
            true => bits.f(3)? as usize + 9,
            false => 8,
        };
        // Chrome's decoder upscales no frame from less than 16 columns, which the text does not say.
        let coded = ((width * 8 + denominator / 2) / denominator).max(width.min(16));
        Some(Sizes {
            upscaled_width: width,
            width: coded,
            height,
            superres_denominator: if coded == width { 8 } else { denominator },
        })
    }

    /// frame_size and render_size.
    fn read(bits: &mut Bits, of: &Sequence, overrides: bool) -> Option<Sizes> {
        let size = match overrides {
            true => [bits.f(of.size_bits[0])? + 1, bits.f(of.size_bits[1])? + 1],
            false => of.max_size,
        };
        let sizes = Sizes::of(bits, of, size.map(|side| side as usize))?;
        if bits.flag()? {
            bits.f(32)?;
        }
        Some(sizes)
    }
}

/// uncompressed_header. `layer` is the temporal and the spatial layer of the frame, and `kept` are the frames that it may be made from. None where it breaks a rule.
pub fn read(
    bits: &mut Bits,
    of: &Sequence,
    layer: [u32; 2],
    kept: &[Option<Arc<Known>>; KEPT],
) -> Option<Stated> {
    let (mut kind, mut is_shown, mut can_be_shown, mut is_resilient) =
        (KEY_FRAME, true, false, true);
    if !of.is_reduced {
        let model = of
            .decoder_model
            .as_ref()
            .filter(|_| !of.equal_picture_interval);
        if bits.flag()? {
            let which = bits.f(3)? as usize;
            return kept[which].is_some().then_some(Stated::Shown(which));
        }
        kind = bits.f(2)?;
        is_shown = bits.flag()?;
        if let (true, Some(model)) = (is_shown, model) {
            bits.f(model.frame_presentation_time_length)?;
        }
        can_be_shown = match is_shown {
            true => kind != KEY_FRAME,
            false => bits.flag()?,
        };
        let is_free = kind == SWITCH_FRAME || kind == KEY_FRAME && is_shown;
        is_resilient = is_free || bits.flag()?;
    }
    let is_intra = matches!(kind, KEY_FRAME | INTRA_ONLY_FRAME);
    let is_whole = kind == SWITCH_FRAME || kind == KEY_FRAME && is_shown;
    // Of a shown key frame nothing of what is kept counts any more.
    let none = [const { None }; KEPT];
    let kept = if kind == KEY_FRAME && is_shown {
        &none
    } else {
        kept
    };
    let disable_cdf_update = bits.flag()?;
    let screen_content_tools = match of.screen_content_tools {
        Some(given) => given,
        None => bits.flag()?,
    };
    let whole_vectors = match (screen_content_tools, of.integer_mv) {
        (true, None) => bits.flag()?,
        (true, Some(given)) => given,
        (false, _) => false,
    };
    let whole_vectors = whole_vectors || is_intra;
    let id = match of.frame_ids {
        Some([_, length]) => bits.f(length)?,
        None => 0,
    };
    let overrides_size = match kind {
        SWITCH_FRAME => true,
        _ => !of.is_reduced && bits.flag()?,
    };
    let order_hint = bits.f(of.order_hint_bits)?;
    let before = match is_intra || is_resilient {
        true => NOBODY,
        false => bits.f(3)?,
    };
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
    let refreshes = if is_whole { 0xff } else { bits.f(8)? as u8 };
    if (!is_intra || refreshes != 0xff) && is_resilient {
        for _ in 0..KEPT {
            // ref_order_hint, for those who lost a frame.
            bits.f(of.order_hint_bits)?;
        }
    }
    let mut references = [0; NAMED];
    let sizes;
    let (mut intrabc, mut fine_vectors, mut filter) = (false, false, None);
    let (mut motion_modes, mut motion_fields) = (false, false);
    if is_intra {
        sizes = Sizes::read(bits, of, overrides_size)?;
        let is_same = sizes.width == sizes.upscaled_width;
        intrabc = screen_content_tools && is_same && bits.flag()?;
    } else {
        let hints = || {
            kept.each_ref()
                .map(|of| of.as_ref().map(|of| of.order_hint))
        };
        let is_short = of.order_hint_bits > 0 && bits.flag()?;
        if is_short {
            let [last, golden] = [bits.f(3)? as usize, bits.f(3)? as usize];
            references = references::named(of, order_hint, &hints(), last, golden)?;
        }
        for reference in &mut references {
            if !is_short {
                *reference = bits.f(3)? as usize;
            }
            if let Some([delta, length]) = of.frame_ids {
                let expected = id.wrapping_sub(bits.f(delta)? + 1) & ((1 << length) - 1);
                let is_it = kept[*reference]
                    .as_ref()
                    .is_some_and(|of| of.id == expected);
                is_it.then_some(())?;
            }
        }
        for reference in &references {
            // They match in depth and in how chroma is halved.
            let own = &kept[*reference].as_ref()?.color;
            let is_like = (own.depth, own.subsampling, own.is_mono)
                == (of.color.depth, of.color.subsampling, of.color.is_mono);
            is_like.then_some(())?;
        }
        sizes = if overrides_size && !is_resilient {
            // frame_size_with_refs.
            let mut found = None;
            for reference in &references {
                if bits.flag()? {
                    found = kept[*reference].as_ref();
                    break;
                }
            }
            match found {
                Some(own) => Sizes::of(bits, of, [own.upscaled_width, own.height])?,
                None => Sizes::read(bits, of, true)?,
            }
        } else {
            Sizes::read(bits, of, overrides_size)?
        };
        fine_vectors = !whole_vectors && bits.flag()?;
        if !bits.flag()? {
            filter = Some(bits.f(2)? as u8);
        }
        motion_modes = bits.flag()?;
        motion_fields = !is_resilient && of.motion_fields && bits.flag()?;
    }
    let Sizes {
        upscaled_width,
        width,
        height,
        superres_denominator,
    } = sizes;
    let mut order_hints = [0; KEPT];
    let mut is_behind = [false; KEPT];
    if !is_intra {
        for (i, reference) in references.iter().enumerate() {
            let hint = kept[*reference].as_ref()?.order_hint;
            order_hints[i + 1] = hint;
            is_behind[i + 1] = of.apart(hint, order_hint) > 0;
        }
    }
    let leaves_cdfs = !of.is_reduced && !disable_cdf_update && !bits.flag()?;
    let before = match before {
        NOBODY => None,
        _ => Some(references[before as usize]),
    };
    let last = before.and_then(|before| kept[before].as_deref());
    let units = [width, height].map(|side| side.div_ceil(8) * 2);
    let tiles = Tiles::read(bits, units, of.is_large)?;
    let quantizer = Quantizer::read(bits, &of.color)?;
    let segmentation = Segmentation::read(bits, last.map(|of| &of.features))?;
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
    let mut deltas = last.map_or(DELTAS, |of| of.deltas);
    let loop_filter = match is_coded_lossless || intrabc {
        true => {
            deltas = DELTAS;
            LoopFilter::default()
        }
        false => LoopFilter::read(bits, of.color.is_mono, &mut deltas)?,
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
    let has_pairs = !is_intra && bits.flag()?;
    let skip_mode = match has_pairs && of.order_hint_bits > 0 {
        true => references::skipped(of, order_hint, &order_hints),
        false => None,
    };
    let skip_mode = match skip_mode {
        Some(_) if !bits.flag()? => None,
        of => of,
    };
    let warps = !is_intra && !is_resilient && of.warps && bits.flag()?;
    let reduced_tx_set = bits.flag()?;
    let motions = match is_intra {
        true => [STILL; KEPT],
        false => motion::read(bits, last.map(|of| &of.motions), fine_vectors)?,
    };
    let mut grain = None;
    if of.film_grain && (is_shown || can_be_shown) && bits.flag()? {
        let seed = bits.f(16)? as u16;
        grain = if kind == INTER_FRAME && !bits.flag()? {
            let from = bits.f(3)? as usize;
            references.contains(&from).then_some(())?;
            let own = kept[from].as_ref()?.grain.clone();
            own.map(|own| Grain { seed, ..own })
        } else {
            Some(Grain::read(bits, seed, &of.color)?)
        };
    }
    let known = Known {
        upscaled_width,
        width,
        height,
        is_key: kind == KEY_FRAME,
        is_intra,
        can_be_shown,
        id,
        order_hint,
        order_hints,
        motions,
        deltas,
        features: segmentation.features,
        grain,
        color: of.color,
    };
    Some(Stated::Frame(Box::new(Header {
        known: Arc::new(known),
        refreshes,
        is_shown,
        references,
        is_behind,
        before,
        width,
        height,
        upscaled_width,
        superres_denominator,
        disable_cdf_update,
        leaves_cdfs,
        screen_content_tools,
        whole_vectors,
        fine_vectors,
        intrabc,
        filter,
        motion_modes,
        warps,
        motion_fields,
        has_pairs,
        skip_mode,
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
    })))
}

const INTER_FRAME: u32 = 1;
