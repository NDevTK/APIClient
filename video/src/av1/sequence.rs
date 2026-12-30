//! The sequence header (AV1 §5.5 "Sequence header OBU syntax").

use super::bits::Bits;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sequence {
    /// reduced_still_picture_header.
    pub is_reduced: bool,
    pub decoder_model: Option<DecoderModel>,
    pub equal_picture_interval: bool,
    /// Each operating point's operating_point_idc, and whether a decoder model is there for it.
    pub operating_points: Vec<(u32, bool)>,
    pub size_bits: [u32; 2],
    pub max_size: [u32; 2],
    /// delta_frame_id_length and the whole length of a frame's id.
    pub frame_ids: Option<[u32; 2]>,
    /// use_128x128_superblock.
    pub is_large: bool,
    pub filter_intra: bool,
    pub intra_edge_filter: bool,
    /// enable_interintra_compound, enable_masked_compound, enable_warped_motion, enable_dual_filter, enable_jnt_comp and enable_ref_frame_mvs.
    pub mixes_intra: bool,
    pub masks: bool,
    pub warps: bool,
    pub dual_filter: bool,
    pub distance_weights: bool,
    pub motion_fields: bool,
    /// Given for all frames, or None where each says it.
    pub screen_content_tools: Option<bool>,
    pub integer_mv: Option<bool>,
    /// OrderHintBits, 0 where no frame says its place among the others.
    pub order_hint_bits: u32,
    pub superres: bool,
    pub cdef: bool,
    pub restoration: bool,
    pub color: Color,
    pub film_grain: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DecoderModel {
    buffer_delay_length: u32,
    pub buffer_removal_time_length: u32,
    pub frame_presentation_time_length: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Color {
    /// 8, 10 or 12.
    pub depth: u8,
    pub is_mono: bool,
    /// ITU-T H.273's primaries, transfer function and matrix, 2 for each where none is stated.
    pub cicp: [u8; 3],
    pub is_full_range: bool,
    /// Whether the chroma planes' sides are halved.
    pub subsampling: [u8; 2],
    /// chroma_sample_position.
    pub position: u8,
    pub separate_uv_delta_q: bool,
}

const UNSPECIFIED: u8 = 2;

impl Sequence {
    /// get_relative_dist: how far a frame is behind another by their order hints, or before it where that is less than 0.
    pub fn apart(&self, a: u32, b: u32) -> i32 {
        let Some(last) = self.order_hint_bits.checked_sub(1) else {
            return 0;
        };
        let (apart, sign) = (a as i32 - b as i32, 1 << last);
        (apart & (sign - 1)) - (apart & sign)
    }

    pub fn read(bits: &mut Bits) -> Option<Sequence> {
        let mut of = Sequence::default();
        let profile = bits.f(3)?;
        let _still_picture = bits.flag()?;
        of.is_reduced = bits.flag()?;
        match of.is_reduced {
            true => {
                let _level = bits.f(5)?;
                of.operating_points.push((0, false));
            }
            false => of.operating_points(bits)?,
        }
        of.size_bits = [bits.f(4)? + 1, bits.f(4)? + 1];
        of.max_size = [bits.f(of.size_bits[0])? + 1, bits.f(of.size_bits[1])? + 1];
        if !of.is_reduced && bits.flag()? {
            let delta = bits.f(4)? + 2;
            of.frame_ids = Some([delta, delta + bits.f(3)? + 1]);
        }
        of.is_large = bits.flag()?;
        of.filter_intra = bits.flag()?;
        of.intra_edge_filter = bits.flag()?;
        if !of.is_reduced {
            of.inter_tools(bits)?;
        }
        of.superres = bits.flag()?;
        of.cdef = bits.flag()?;
        of.restoration = bits.flag()?;
        of.color = Color::read(bits, profile)?;
        of.film_grain = bits.flag()?;
        Some(of)
    }

    /// Whether what is shown has more than one spatial layer.
    pub fn is_layered(&self) -> bool {
        self.operating_points[0].0 >> 9 != 0
    }

    fn operating_points(&mut self, bits: &mut Bits) -> Option<()> {
        if bits.flag()? {
            // timing_info
            bits.f(32)?;
            bits.f(32)?;
            self.equal_picture_interval = bits.flag()?;
            if self.equal_picture_interval {
                bits.uvlc()?;
            }
            if bits.flag()? {
                let buffer_delay_length = bits.f(5)? + 1;
                bits.f(32)?;
                self.decoder_model = Some(DecoderModel {
                    buffer_delay_length,
                    buffer_removal_time_length: bits.f(5)? + 1,
                    frame_presentation_time_length: bits.f(5)? + 1,
                });
            }
        }
        let has_display_delay = bits.flag()?;
        for _ in 0..=bits.f(5)? {
            let idc = bits.f(12)?;
            if bits.f(5)? > 7 {
                let _tier = bits.flag()?;
            }
            let is_modelled = self.decoder_model.is_some() && bits.flag()?;
            if let (true, Some(model)) = (is_modelled, &self.decoder_model) {
                bits.f(model.buffer_delay_length)?;
                bits.f(model.buffer_delay_length)?;
                bits.flag()?;
            }
            if has_display_delay && bits.flag()? {
                bits.f(4)?;
            }
            self.operating_points.push((idc, is_modelled));
        }
        Some(())
    }

    fn inter_tools(&mut self, bits: &mut Bits) -> Option<()> {
        self.mixes_intra = bits.flag()?;
        self.masks = bits.flag()?;
        self.warps = bits.flag()?;
        self.dual_filter = bits.flag()?;
        let has_order_hint = bits.flag()?;
        if has_order_hint {
            self.distance_weights = bits.flag()?;
            self.motion_fields = bits.flag()?;
        }
        self.screen_content_tools = match bits.flag()? {
            true => None,
            false => Some(bits.flag()?),
        };
        if self.screen_content_tools != Some(false) && !bits.flag()? {
            self.integer_mv = Some(bits.flag()?);
        }
        if has_order_hint {
            self.order_hint_bits = bits.f(3)? + 1;
        }
        Some(())
    }
}

impl Color {
    /// How often the sides of a plane are halved.
    pub fn halves(&self, plane: usize) -> [u8; 2] {
        if plane > 0 { self.subsampling } else { [0; 2] }
    }

    fn read(bits: &mut Bits, profile: u32) -> Option<Color> {
        let is_high = bits.flag()?;
        let depth = match (profile, is_high) {
            (3.., _) => return None,
            (2, true) => 10 + 2 * bits.f(1)? as u8,
            (_, true) => 10,
            (_, false) => 8,
        };
        let is_mono = profile != 1 && bits.flag()?;
        let mut cicp = [UNSPECIFIED; 3];
        if bits.flag()? {
            for code in &mut cicp {
                *code = bits.f(8)? as u8;
            }
        }
        let mut of = Color {
            depth,
            is_mono,
            cicp,
            subsampling: [1, 1],
            ..Color::default()
        };
        if is_mono {
            of.is_full_range = bits.flag()?;
            return Some(of);
        }
        if cicp == [1, 13, 0] {
            // sRGB's own red, green and blue.
            of.is_full_range = true;
            of.subsampling = [0, 0];
        } else {
            of.is_full_range = bits.flag()?;
            of.subsampling = match (profile, depth) {
                (0, _) => [1, 1],
                (1, _) => [0, 0],
                (_, 12) => match bits.flag()? {
                    true => [1, bits.f(1)? as u8],
                    false => [0, 0],
                },
                _ => [1, 0],
            };
            if of.subsampling == [1, 1] {
                of.position = bits.f(2)? as u8;
            }
        }
        of.separate_uv_delta_q = bits.flag()?;
        Some(of)
    }
}
