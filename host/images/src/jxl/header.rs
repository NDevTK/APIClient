//! What stands before an image's frames and before a frame's sections (ISO/IEC 18181-1, Annexes D, E and F).

use super::Fault;
use super::Fault::{Broken, Unbuilt};
use super::bits::{Bits, Choice};
use super::entropy::{Code, Symbols, signed, width_of};
use super::kernels;

/// The side of a block of coefficients.
pub const BLOCK: usize = 8;

/// Channels beside the colours, as many as an image of level 5 has.
const MOST_EXTRA: usize = 4;

/// An image that states larger sides, or an area of more, is none.
const LARGEST_SIDE: u64 = 1 << 30;
const LARGEST_AREA: u64 = 1 << 40;

const SIDE: [Choice; 4] = [(9, 1), (13, 1), (18, 1), (30, 1)];
const SMALL_SIDE: [Choice; 4] = [(6, 1), (8, 65), (10, 321), (12, 1345)];
const SMALL_BLOCKS: [Choice; 4] = [(0, 16), (0, 32), (5, 1), (9, 33)];

/// A width by the height and one of the ratios.
fn wide(height: u64, ratio: u32) -> u64 {
    let (more, less) =
        [(1, 1), (12, 10), (4, 3), (3, 2), (16, 9), (5, 4), (2, 1)][ratio as usize - 1];
    height * more / less
}

/// `SizeHeader`: the width and the height.
fn size(bits: &mut Bits) -> Result<[usize; 2], Fault> {
    let small = bits.flag()?;
    let side = |bits: &mut Bits| match small {
        true => Ok(u64::from(bits.read(5)? + 1) * 8),
        false => bits.one_of(SIDE).map(u64::from),
    };
    let height = side(bits)?;
    let width = match bits.read(3)? {
        0 => side(bits)?,
        ratio => wide(height, ratio),
    };
    if width > LARGEST_SIDE || height > LARGEST_SIDE || width * height > LARGEST_AREA {
        return Err(Broken("an image too large"));
    }
    Ok([width as usize, height as usize])
}

/// `PreviewHeader`.
fn preview(bits: &mut Bits) -> Result<[usize; 2], Fault> {
    let small = bits.flag()?;
    let side = |bits: &mut Bits| match small {
        true => Ok(u64::from(bits.one_of(SMALL_BLOCKS)?) * 8),
        false => bits.one_of(SMALL_SIDE).map(u64::from),
    };
    let height = side(bits)?;
    let width = match bits.read(3)? {
        0 => side(bits)?,
        ratio => wide(height, ratio),
    };
    if width > 4096 || height > 4096 {
        return Err(Broken("a preview too large"));
    }
    Ok([width as usize, height as usize])
}

/// `BitDepth`: how a sample stands for a number.
#[derive(Clone, Copy, Debug)]
pub struct Depth {
    pub bits: u32,
    /// How many of them are the exponent of a number with a point, and none of a whole one.
    pub exponent: u32,
}

impl Depth {
    const DEFAULT: Depth = Depth {
        bits: 8,
        exponent: 0,
    };

    fn next(bits: &mut Bits) -> Result<Depth, Fault> {
        let is_float = bits.flag()?;
        let depth = match is_float {
            true => Depth {
                bits: bits.one_of([(0, 32), (0, 16), (0, 24), (6, 1)])?,
                exponent: bits.read(4)? + 1,
            },
            false => Depth {
                bits: bits.one_of([(0, 8), (0, 10), (0, 12), (6, 1)])?,
                exponent: 0,
            },
        };
        let fits = match is_float {
            true => {
                (2..=8).contains(&depth.exponent)
                    && (depth.exponent + 3..=depth.exponent + 24).contains(&depth.bits)
            }
            false => depth.bits <= 31,
        };
        match fits {
            true => Ok(depth),
            false => Err(Broken("a depth of samples")),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Alpha {
        is_multiplied: bool,
    },
    /// The colour of a further ink and how much of it covers.
    Spot([f32; 4]),
    Black,
    Other,
}

/// `ExtraChannelInfo`.
#[derive(Clone, Copy, Debug)]
pub struct Extra {
    pub kind: Kind,
    pub depth: Depth,
    /// It has a sample for so many columns and rows, as a power of two.
    pub shift: u32,
}

impl Extra {
    fn next(bits: &mut Bits) -> Result<Extra, Fault> {
        let mut extra = Extra {
            kind: Kind::Alpha {
                is_multiplied: false,
            },
            depth: Depth::DEFAULT,
            shift: 0,
        };
        if bits.flag()? {
            return Ok(extra);
        }
        let kind = bits.number()?;
        extra.depth = Depth::next(bits)?;
        extra.shift = bits.one_of([(0, 0), (0, 3), (0, 4), (3, 1)])?;
        bits.name()?;
        extra.kind = match kind {
            0 => Kind::Alpha {
                is_multiplied: bits.flag()?,
            },
            2 => Kind::Spot(bits.floats()?),
            4 => Kind::Black,
            5 => {
                bits.one_of([(0, 1), (2, 0), (4, 3), (8, 19)])?;
                Kind::Other
            }
            1 | 3 | 6..=16 => Kind::Other,
            _ => return Err(Broken("a kind of channel")),
        };
        if extra.shift > 3 {
            return Err(Broken("a channel too small"));
        }
        Ok(extra)
    }
}

/// `Customxy`.
fn point(bits: &mut Bits) -> Result<[f32; 2], Fault> {
    let part = |bits: &mut Bits| {
        let all = [(19, 0), (19, 524_288), (20, 1_048_576), (21, 2_097_152)];
        Ok::<_, Fault>(signed(bits.one_of(all)?) as f32 / 1e6)
    };
    Ok([part(bits)?, part(bits)?])
}

/// `TransferFunction`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Curve {
    /// Of ITU-R BT.709's camera.
    Camera,
    Linear,
    Srgb,
    Dci,
    /// The power that light is encoded with.
    Gamma(f32),
}

/// `ColourEncoding`.
#[derive(Clone, Copy, Debug)]
pub struct Encoding {
    pub is_grey: bool,
    /// A profile follows, and nothing of the rest is stated.
    pub has_profile: bool,
    pub white: [f32; 2],
    pub primaries: [[f32; 2]; 3],
    /// ITU-T H.273's number of the white and the primaries, where it has one.
    pub gamut: Option<u8>,
    pub curve: Curve,
}

const D65: [f32; 2] = [0.3127, 0.3290];
const OF_SRGB: [[f32; 2]; 3] = [
    [0.639_998_7, 0.330_010_15],
    [0.300_003_8, 0.600_003_36],
    [0.150_002_05, 0.059_997_204],
];

impl Encoding {
    pub fn srgb(is_grey: bool) -> Encoding {
        Encoding {
            is_grey,
            has_profile: false,
            white: D65,
            primaries: OF_SRGB,
            gamut: Some(1),
            curve: Curve::Srgb,
        }
    }

    /// Whether a picture's own colours are made its samples.
    pub fn is_made(&self) -> bool {
        !self.has_profile && (!self.is_grey || self.white == D65)
    }

    fn next(bits: &mut Bits) -> Result<Encoding, Fault> {
        const NONE: Fault = Broken("a colour encoding");
        let mut of = Encoding::srgb(false);
        if bits.flag()? {
            return Ok(of);
        }
        of.has_profile = bits.flag()?;
        of.is_grey = match bits.number()? {
            0 => false,
            1 => true,
            _ => return Err(NONE),
        };
        if of.has_profile {
            return Ok(of);
        }
        let white = bits.number()?;
        of.white = match white {
            1 => D65,
            2 => point(bits)?,
            10 => [1.0 / 3.0; 2],
            11 => [0.314, 0.351],
            _ => return Err(NONE),
        };
        let primaries = match of.is_grey {
            true => 1,
            false => bits.number()?,
        };
        of.primaries = match primaries {
            1 => OF_SRGB,
            2 => [point(bits)?, point(bits)?, point(bits)?],
            9 => [[0.708, 0.292], [0.170, 0.797], [0.131, 0.046]],
            11 => [[0.680, 0.320], [0.265, 0.690], [0.150, 0.060]],
            _ => return Err(NONE),
        };
        of.gamut = match (white, primaries) {
            (1, 1) => Some(1),
            (1, 9) => Some(9),
            (1, 11) => Some(12),
            (11, 11) => Some(11),
            _ => None,
        };
        of.curve = if bits.flag()? {
            let gamma = bits.read(24)? as f32 * 1e-7;
            if gamma > 1.0 || gamma * 8192.0 < 1.0 {
                return Err(NONE);
            }
            Curve::Gamma(gamma)
        } else {
            match bits.number()? {
                1 => Curve::Camera,
                8 => Curve::Linear,
                13 => Curve::Srgb,
                16 | 18 => return Err(Unbuilt("a picture of a high dynamic range")),
                17 => Curve::Dci,
                _ => return Err(NONE),
            }
        };
        if bits.number()? > 3 {
            return Err(NONE);
        }
        Ok(of)
    }
}

/// `AnimationHeader`.
#[derive(Clone, Copy, Debug)]
pub struct Animation {
    /// So many ticks are so many seconds.
    pub ticks: u32,
    pub seconds: u32,
    /// How often it is played, 0 for without end.
    pub plays: u32,
    has_codes: bool,
}

/// `OpsinInverseMatrix`: from the sensitivities that the colours are kept in to light.
#[derive(Clone, Copy, Debug)]
pub struct Opsin {
    pub inverse: [f32; 9],
    pub biases: [f32; 3],
    /// What a coefficient of one step, and one of more, is taken to be nearer to nothing by.
    pub steps: [f32; 4],
}

/// `ImageMetadata` and what is beside it: what an image is.
#[derive(Clone, Debug)]
pub struct Image {
    pub width: usize,
    pub height: usize,
    /// As in Exif, how the picture is turned.
    pub turned: u32,
    pub preview: Option<[usize; 2]>,
    pub animation: Option<Animation>,
    pub depth: Depth,
    pub extra: Vec<Extra>,
    /// Its colours are kept as XYB, an encoding of what eyes are sensitive to.
    pub is_xyb: bool,
    pub encoding: Encoding,
    /// The light of the brightest white, in candela for a square metre.
    pub brightest: f32,
    pub opsin: Opsin,
    /// The kernels that make a picture twice, four and eight times as large.
    pub kernels: [Vec<f32>; 3],
}

impl Image {
    /// `CodestreamHeaders`, behind the signature.
    pub fn next(bits: &mut Bits) -> Result<Image, Fault> {
        let [width, height] = size(bits)?;
        let mut image = Image {
            width,
            height,
            turned: 1,
            preview: None,
            animation: None,
            depth: Depth::DEFAULT,
            extra: Vec::new(),
            is_xyb: true,
            encoding: Encoding::srgb(false),
            brightest: 255.0,
            opsin: Opsin {
                inverse: kernels::OPSIN,
                biases: [-0.003_793_073_3; 3],
                steps: [
                    1.0 - 0.054_650_073,
                    1.0 - 0.070_054_5,
                    1.0 - 0.049_935_103,
                    0.145,
                ],
            },
            kernels: [
                kernels::TWO.to_vec(),
                kernels::FOUR.to_vec(),
                kernels::EIGHT.to_vec(),
            ],
        };
        if !bits.flag()? {
            image.metadata(bits)?;
        }
        if !bits.flag()? {
            image.transforms(bits)?;
        }
        Ok(image)
    }

    fn metadata(&mut self, bits: &mut Bits) -> Result<(), Fault> {
        let has_more = bits.flag()?;
        if has_more {
            self.turned = bits.read(3)? + 1;
            if bits.flag()? {
                size(bits)?;
            }
            if bits.flag()? {
                self.preview = Some(preview(bits)?);
            }
            if bits.flag()? {
                self.animation = Some(Animation {
                    ticks: bits.one_of([(0, 100), (0, 1000), (10, 1), (30, 1)])?,
                    seconds: bits.one_of([(0, 1), (0, 1001), (8, 1), (10, 1)])?,
                    plays: bits.one_of([(0, 0), (3, 0), (16, 0), (32, 0)])?,
                    has_codes: bits.flag()?,
                });
            }
        }
        self.depth = Depth::next(bits)?;
        // Whether 16 bits are enough for a sample of a channel, which nothing here asks.
        bits.flag()?;
        let extra = bits.one_of([(0, 0), (0, 1), (4, 2), (12, 1)])? as usize;
        for _ in 0..extra {
            self.extra.push(Extra::next(bits)?);
        }
        if extra > MOST_EXTRA {
            return Err(Broken("more channels than an image of level 5 has"));
        }
        self.is_xyb = bits.flag()?;
        self.encoding = Encoding::next(bits)?;
        if has_more && !bits.flag()? {
            let [brightest, darkest] = bits.floats()?;
            let is_part = bits.flag()?;
            let below = bits.float()?;
            let fits = brightest > 0.0 && (0.0..=brightest).contains(&darkest);
            if !fits || below < 0.0 || (is_part && below > 1.0) {
                return Err(Broken("a range of light"));
            }
            self.brightest = brightest;
        }
        bits.extensions()
    }

    /// `CustomTransformData`.
    fn transforms(&mut self, bits: &mut Bits) -> Result<(), Fault> {
        if self.is_xyb && !bits.flag()? {
            self.opsin = Opsin {
                inverse: bits.floats()?,
                biases: bits.floats()?,
                steps: bits.floats()?,
            };
        }
        let stated = bits.read(3)?;
        for (i, kernel) in self.kernels.iter_mut().enumerate() {
            if stated >> i & 1 == 1 {
                for part in kernel {
                    *part = bits.float()?;
                }
            }
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode {
    Replace,
    Add,
    Blend,
    AddByAlpha,
    Multiply,
}

/// `BlendingInfo`: what a channel of a frame does with a kept frame's.
#[derive(Clone, Copy, Debug)]
pub struct Blend {
    pub mode: Mode,
    pub alpha: usize,
    pub clamps: bool,
    pub source: usize,
}

impl Blend {
    const DEFAULT: Blend = Blend {
        mode: Mode::Replace,
        alpha: 0,
        clamps: false,
        source: 0,
    };

    fn next(bits: &mut Bits, extra: usize, is_whole: bool) -> Result<Blend, Fault> {
        let mut blend = Blend::DEFAULT;
        blend.mode = match bits.one_of([(0, 0), (0, 1), (0, 2), (2, 3)])? {
            0 => Mode::Replace,
            1 => Mode::Add,
            2 => Mode::Blend,
            3 => Mode::AddByAlpha,
            4 => Mode::Multiply,
            _ => return Err(Broken("a mode of blending")),
        };
        let by_alpha = extra > 0 && matches!(blend.mode, Mode::Blend | Mode::AddByAlpha);
        if by_alpha {
            blend.alpha = bits.one_of([(0, 0), (0, 1), (0, 2), (3, 3)])? as usize;
        }
        if by_alpha || blend.mode == Mode::Multiply {
            blend.clamps = bits.flag()?;
        }
        if !(is_whole && blend.mode == Mode::Replace) {
            blend.source = bits.read(2)? as usize;
        }
        Ok(blend)
    }
}

/// `RestorationFilter`.
#[derive(Clone, Copy, Debug)]
pub struct Filter {
    /// What a sample's neighbours at its sides and its corners weigh, for X, Y and B.
    pub blur: Option<[[f32; 2]; 3]>,
    pub rounds: u32,
    pub sharpness: [f32; 8],
    pub scales: [f32; 3],
    pub of_step: f32,
    pub first: f32,
    pub last: f32,
    pub at_edges: f32,
    pub modular: f32,
}

impl Filter {
    const DEFAULT: Filter = Filter {
        blur: Some([[0.115_169_525, 0.061_248_592]; 3]),
        rounds: 2,
        sharpness: [
            0.0,
            1.0 / 7.0,
            2.0 / 7.0,
            3.0 / 7.0,
            4.0 / 7.0,
            5.0 / 7.0,
            6.0 / 7.0,
            1.0,
        ],
        scales: [40.0, 5.0, 3.5],
        of_step: 0.46,
        first: 0.9,
        last: 6.5,
        at_edges: 2.0 / 3.0,
        modular: 1.0,
    };

    fn next(bits: &mut Bits, is_modular: bool) -> Result<Filter, Fault> {
        let mut of = Filter::DEFAULT;
        if bits.flag()? {
            return Ok(of);
        }
        if !bits.flag()? {
            of.blur = None;
        } else if bits.flag()? {
            of.blur = Some([bits.floats()?, bits.floats()?, bits.floats()?]);
        }
        let is_none = |[a, b]: &[f32; 2]| (1.0 + (a + b) * 4.0).abs() < 1e-6;
        if of.blur.is_some_and(|all| all.iter().any(is_none)) {
            return Err(Broken("a blur of nothing"));
        }
        of.rounds = bits.read(2)?;
        if of.rounds > 0 {
            if !is_modular && bits.flag()? {
                of.sharpness = bits.floats()?;
            }
            if bits.flag()? {
                of.scales = bits.floats()?;
                bits.floats::<2>()?;
            }
            if bits.flag()? {
                if !is_modular {
                    of.of_step = bits.float()?;
                }
                [of.first, of.last, of.at_edges] = bits.floats()?;
            }
            if is_modular {
                of.modular = bits.float()?;
                if of.modular <= 0.0 {
                    return Err(Broken("a filter of no strength"));
                }
            }
        }
        bits.extensions()?;
        Ok(of)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FrameKind {
    Regular,
    /// The lowest frequencies of another.
    Low,
    /// Nothing but what others refer to.
    Reference,
    /// Regular, and passed over by who shows an animation as it comes.
    Passing,
}

/// `Passes`: what of the coefficients comes in which order.
#[derive(Clone, Debug)]
struct Passes {
    count: usize,
    shifts: Vec<u32>,
    /// From the pass with this number on, there is all of a picture so many times smaller, as a power of two.
    smaller: Vec<(usize, u32)>,
}

impl Passes {
    fn next(bits: &mut Bits) -> Result<Passes, Fault> {
        let count = bits.one_of([(0, 1), (0, 2), (0, 3), (3, 4)])? as usize;
        let mut passes = Passes {
            count,
            shifts: Vec::new(),
            smaller: Vec::new(),
        };
        if count == 1 {
            return Ok(passes);
        }
        let smaller = bits.one_of([(0, 0), (0, 1), (0, 2), (1, 3)])? as usize;
        for _ in 1..count {
            passes.shifts.push(bits.read(2)?);
        }
        let mut sizes = Vec::new();
        for _ in 0..smaller {
            sizes.push(bits.read(2)?);
        }
        for size in sizes {
            let last = bits.one_of([(0, 0), (0, 1), (0, 2), (3, 0)])? as usize;
            passes.smaller.push((last, size));
        }
        let falls = |two: &[(usize, u32)]| two[0].0 < two[1].0 && two[0].1 > two[1].1;
        let is_ordered = passes.smaller.windows(2).all(falls);
        if smaller >= count || !is_ordered || passes.smaller.iter().any(|(last, _)| *last >= count)
        {
            return Err(Broken("an order of passes"));
        }
        Ok(passes)
    }
}

/// `FrameHeader`.
#[derive(Clone, Debug)]
pub struct Frame {
    pub kind: FrameKind,
    pub is_modular: bool,
    pub has_noise: bool,
    pub has_patches: bool,
    pub has_splines: bool,
    /// Its lowest frequencies are a frame before it.
    pub has_low: bool,
    pub smooths_low: bool,
    pub is_ycbcr: bool,
    /// How many powers of two fewer samples a colour has in a row and in a column than the one that has the most.
    pub shifts: [[u32; 2]; 3],
    /// The most of them.
    pub deepest: [u32; 2],
    /// How many times larger than its samples the frame is.
    pub times: u32,
    /// The same for each further channel, its own shift included.
    pub extra_times: Vec<u32>,
    /// A group has so many columns and rows, as a power of two.
    pub group: u32,
    pub steps: [u32; 2],
    passes: Passes,
    /// How many times it was made eight times smaller, 0 for a frame that is no lowest frequencies.
    pub low: u32,
    /// Where it lies in the image, and how large it is there.
    pub place: [i64; 2],
    pub size: [usize; 2],
    pub is_whole: bool,
    pub blend: Blend,
    pub extra_blend: Vec<Blend>,
    pub ticks: u32,
    pub is_last: bool,
    pub kept_as: usize,
    /// It is kept in the colours that its samples are in.
    pub is_kept_early: bool,
    pub filter: Filter,
}

/// So many times fewer samples, rounded up.
fn fewer(size: usize, times: u32) -> usize {
    size.div_ceil(times as usize)
}

impl Frame {
    pub fn next(bits: &mut Bits, image: &Image, of: [usize; 2]) -> Result<Frame, Fault> {
        let extra = image.extra.len();
        let mut frame = Frame {
            kind: FrameKind::Regular,
            is_modular: false,
            has_noise: false,
            has_patches: false,
            has_splines: false,
            has_low: false,
            smooths_low: true,
            is_ycbcr: false,
            shifts: [[0; 2]; 3],
            deepest: [0; 2],
            times: 1,
            extra_times: vec![1; extra],
            group: 8,
            steps: [3, 2],
            passes: Passes {
                count: 1,
                shifts: Vec::new(),
                smaller: Vec::new(),
            },
            low: 0,
            place: [0; 2],
            size: of,
            is_whole: true,
            blend: Blend::DEFAULT,
            extra_blend: vec![Blend::DEFAULT; extra],
            ticks: 0,
            is_last: true,
            kept_as: 0,
            is_kept_early: false,
            filter: Filter::DEFAULT,
        };
        if !bits.flag()? {
            frame.stated(bits, image, of)?;
        }
        for (times, extra) in frame.extra_times.iter_mut().zip(&image.extra) {
            *times <<= extra.shift;
        }
        if frame.is_modular || !image.is_xyb {
            frame.steps = [2, 2];
        }
        frame.check()?;
        Ok(frame)
    }

    fn stated(&mut self, bits: &mut Bits, image: &Image, of: [usize; 2]) -> Result<(), Fault> {
        const LARGER: [Choice; 4] = [(0, 1), (0, 2), (0, 4), (0, 8)];
        self.kind = match bits.read(2)? {
            0 => FrameKind::Regular,
            1 => FrameKind::Low,
            2 => FrameKind::Reference,
            _ => FrameKind::Passing,
        };
        self.is_modular = bits.flag()?;
        let flags = bits.long()?;
        let has = |flag: u64| flags & flag != 0;
        self.has_noise = has(1);
        self.has_patches = has(2);
        self.has_splines = has(0x10);
        self.has_low = has(0x20);
        self.smooths_low = !has(0x80);
        self.is_ycbcr = !image.is_xyb && bits.flag()?;
        if !self.has_low {
            if self.is_ycbcr {
                self.subsampled([bits.read(2)?, bits.read(2)?, bits.read(2)?]);
            }
            self.times = bits.one_of(LARGER)?;
            for times in &mut self.extra_times {
                *times = bits.one_of(LARGER)?;
            }
        }
        if self.is_modular {
            self.group = 7 + bits.read(2)?;
        } else if image.is_xyb {
            self.steps = [bits.read(3)?, bits.read(3)?];
        }
        if self.kind != FrameKind::Reference {
            self.passes = Passes::next(bits)?;
        }
        let is_low = self.kind == FrameKind::Low;
        if is_low {
            self.low = bits.read(2)? + 1;
        } else if bits.flag()? {
            self.cropped(bits, of)?;
        }
        let is_shown = matches!(self.kind, FrameKind::Regular | FrameKind::Passing);
        if is_shown {
            self.blend = Blend::next(bits, image.extra.len(), self.is_whole)?;
            for blend in &mut self.extra_blend {
                *blend = Blend::next(bits, image.extra.len(), self.is_whole)?;
            }
            if let Some(animation) = &image.animation {
                self.ticks = bits.one_of([(0, 0), (0, 1), (8, 0), (32, 0)])?;
                if animation.has_codes {
                    bits.read(32)?;
                }
            }
        }
        self.is_last = match is_shown {
            true => bits.flag()?,
            false => false,
        };
        if !is_low && !self.is_last {
            self.kept_as = bits.read(2)? as usize;
        }
        let replaces = self.blend.mode == Mode::Replace && self.is_whole;
        self.is_kept_early = match self.kind {
            FrameKind::Low => true,
            FrameKind::Reference => bits.flag()?,
            _ => self.is_kept() && replaces && bits.flag()?,
        };
        bits.name()?;
        self.filter = Filter::next(bits, self.is_modular)?;
        bits.extensions()
    }

    fn cropped(&mut self, bits: &mut Bits, of: [usize; 2]) -> Result<(), Fault> {
        const PLACE: [Choice; 4] = [(8, 0), (11, 256), (14, 2304), (30, 18_688)];
        if self.kind != FrameKind::Reference {
            self.place = [
                signed(bits.one_of(PLACE)?).into(),
                signed(bits.one_of(PLACE)?).into(),
            ];
        }
        let size = [bits.one_of(PLACE)? as usize, bits.one_of(PLACE)? as usize];
        let covers =
            |i: usize| self.place[i] <= 0 && self.place[i] + size[i] as i64 >= of[i] as i64;
        self.is_whole = covers(0) && covers(1);
        // A side of nothing is the image's.
        self.size = [0, 1].map(|i| if size[i] == 0 { of[i] } else { size[i] });
        Ok(())
    }

    /// Of Cb, Y and Cr one of the ways a JPEG has fewer samples.
    fn subsampled(&mut self, ways: [u32; 3]) {
        const SHIFTS: [[u32; 2]; 4] = [[0, 0], [1, 1], [1, 0], [0, 1]];
        let own = ways.map(|way| SHIFTS[way as usize]);
        self.deepest = [0, 1].map(|side| own.iter().map(|of| of[side]).max().unwrap_or(0));
        self.shifts = own.map(|of| [0, 1].map(|side| self.deepest[side] - of[side]));
    }

    fn check(&self) -> Result<(), Fault> {
        let extra = self.extra_times.len();
        if self
            .extra_times
            .iter()
            .any(|&times| times < self.times || times > 8)
        {
            return Err(Broken("a channel larger than the colours"));
        }
        let differs = self.extra_times.iter().any(|times| *times != self.times);
        if self.has_patches && self.times != 1 && differs {
            return Err(Broken("patches of channels of different sizes"));
        }
        let has_no_alpha = |of: &Blend| {
            extra > 0 && matches!(of.mode, Mode::Blend | Mode::AddByAlpha) && of.alpha >= extra
        };
        if has_no_alpha(&self.blend) || self.extra_blend.iter().any(has_no_alpha) {
            return Err(Broken("an alpha channel that is none"));
        }
        if self.has_low && self.low >= 4 {
            return Err(Broken("a frame's lowest frequencies four times over"));
        }
        if !self.is_kept_early && !self.is_whole && self.kind == FrameKind::Reference {
            return Err(Broken("a part of a frame to refer to"));
        }
        Ok(())
    }

    /// Whether a later frame may refer to it.
    pub fn is_kept(&self) -> bool {
        !self.is_last && self.kind != FrameKind::Low && (self.ticks == 0 || self.kept_as != 0)
    }

    pub fn is_shown(&self) -> bool {
        (self.is_last || self.ticks > 0)
            && matches!(self.kind, FrameKind::Regular | FrameKind::Passing)
    }

    /// Whether it is shown for less than an image of level 5 may.
    pub fn is_too_quick(&self, image: &Image) -> bool {
        let is_quick = |of: &Animation| {
            u128::from(self.ticks) * u128::from(of.seconds) * 120 < of.ticks.into()
        };
        self.ticks > 0 && image.animation.as_ref().is_some_and(is_quick)
    }

    /// Whether a chroma has fewer samples than the luma.
    pub fn is_subsampled(&self) -> bool {
        self.shifts != [[0; 2]; 3]
    }

    pub fn passes(&self) -> usize {
        self.passes.count
    }

    /// By how many bits the coefficients of a pass are shifted.
    pub fn pass_shift(&self, pass: usize) -> u32 {
        self.passes.shifts.get(pass).copied().unwrap_or(0)
    }

    /// The shifts of the channels that a pass has, as the first and the last of them.
    pub fn shifts_of(&self, pass: usize) -> (u32, u32) {
        let (mut from, mut to) = (3, 3);
        for i in 0..=pass {
            to = from;
            if let Some((_, size)) = self.passes.smaller.iter().find(|(last, _)| *last == i) {
                from = *size;
            }
            if i + 1 == self.passes.count {
                from = 0;
            }
        }
        // A range of nothing for a pass that has none.
        if from < to { (from, to - 1) } else { (1, 0) }
    }

    /// The size its colours are in once they are made larger.
    pub fn full(&self) -> [usize; 2] {
        self.size.map(|side| fewer(side, 1 << (3 * self.low)))
    }

    /// How many samples a colour has in a row and in a column.
    pub fn samples(&self) -> [usize; 2] {
        self.full().map(|side| fewer(side, self.times))
    }

    pub fn blocks(&self) -> [usize; 2] {
        let samples = self.samples();
        [0, 1].map(|i| samples[i].div_ceil(BLOCK << self.deepest[i]) << self.deepest[i])
    }

    /// The size with all of its blocks.
    pub fn padded(&self) -> [usize; 2] {
        match self.is_modular {
            true => self.samples(),
            false => self.blocks().map(|count| count * BLOCK),
        }
    }

    pub fn groups(&self) -> [usize; 2] {
        self.samples().map(|side| side.div_ceil(1 << self.group))
    }

    pub fn low_groups(&self) -> [usize; 2] {
        self.blocks().map(|side| side.div_ceil(1 << self.group))
    }

    /// `TOC`: where each of its sections lies behind it, and how long it is. The sections are those of `sections`.
    pub fn sections(&self, bits: &mut Bits) -> Result<Vec<(usize, usize)>, Fault> {
        const LENGTHS: [Choice; 4] = [(10, 0), (14, 1024), (22, 17_408), (30, 4_211_712)];
        let count = |of: [usize; 2]| of[0] * of[1];
        let groups = count(self.groups());
        let sections = match groups == 1 && self.passes() == 1 {
            true => 1,
            false => 2 + count(self.low_groups()) + groups * self.passes(),
        };
        let order = match bits.flag()? {
            false => None,
            true => {
                let code = Code::next(bits, ORDER_CONTEXTS)?;
                let mut symbols = Symbols::new(&code, bits, 0)?;
                let order = permutation(bits, &code, &mut symbols, sections, 0)?;
                // Chrome does not ask how this stream ends.
                symbols.check(bits)?;
                Some(order)
            }
        };
        bits.ends_byte()?;
        let mut all = Vec::new();
        let mut at = 0;
        for _ in 0..sections {
            let len = bits.one_of(LENGTHS)? as usize;
            all.push((at, len));
            at += len;
        }
        bits.ends_byte()?;
        Ok(match order {
            None => all,
            Some(order) => order.iter().map(|&i| all[i as usize]).collect(),
        })
    }
}

pub const ORDER_CONTEXTS: usize = 8;

/// A permutation of so many numbers, the first of which stay in their places: a Lehmer code.
pub fn permutation(
    bits: &mut Bits,
    code: &Code,
    symbols: &mut Symbols,
    count: usize,
    stay: usize,
) -> Result<Vec<u32>, Fault> {
    let context = |of: u32| (width_of(of + 1) as usize).min(ORDER_CONTEXTS - 1);
    let stated = symbols.read(code, bits, context(count as u32)) as usize;
    if stated > count - stay {
        return Err(Broken("a permutation of more than there is"));
    }
    // For each of the places in order, how many of the numbers that are left are before its own.
    let mut before = Vec::new();
    let mut last = 0;
    for i in stay..stay + stated {
        last = symbols.read(code, bits, context(last));
        bits.check()?;
        if last as usize >= count - i {
            return Err(Broken("a permutation with a number that is none"));
        }
        before.push(last);
    }
    // A tree of how many are left below each of its nodes.
    let leaves = (count - stay).next_power_of_two();
    let mut left: Vec<u32> = (0..leaves as u32)
        .map(|i| (i + 1) & (i + 1).wrapping_neg())
        .collect();
    let mut all: Vec<u32> = (0..count as u32).collect();
    for (i, of) in all[stay..].iter_mut().enumerate() {
        let mut rank = before.get(i).copied().unwrap_or(0) + 1;
        let (mut step, mut at) = (leaves, 0);
        while step > 0 {
            if at + step <= leaves {
                let here = &mut left[at + step - 1];
                match *here < rank {
                    true => {
                        rank -= *here;
                        at += step;
                    }
                    false => *here -= 1,
                }
            }
            step /= 2;
        }
        *of = (stay + at) as u32;
    }
    Ok(all)
}
