//! The EXIF fields Chrome reads from an image: Skia's rust/exif/exif_parse.rs and its FFI.rs, which Chromium takes unless
//! kForceSkExifCppParsing. The data is a TIFF stream: the root IFD's entries, and those of the one Exif IFD its first pointer
//! names. A field is its tag's first entry of the type and the count it is read as.
//!
//! Named residual. Not covered: the Apple MakerNote's HDR headroom (tag 0x927c), read for an HDR gain map. Next diff builds: the
//! field, with the gain map that reads it. Absence shows as: an Apple HDR photo drawn at its base image's brightness.

/// FFI.rs's MAX_EXIF_SIZE.
const MAX_SIZE: usize = 4 * 1024 * 1024;

const SHORT: u16 = 3;
const LONG: u16 = 4;
const RATIONAL: u16 = 5;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Exif {
    /// Orientation, 1 to 8.
    pub orientation: Option<u16>,
    /// ResolutionUnit: 2 is inch, 3 centimetre.
    pub resolution_unit: Option<u16>,
    /// 0 for a zero denominator.
    pub x_resolution: Option<f32>,
    pub y_resolution: Option<f32>,
    pub pixel_x_dimension: Option<u32>,
    pub pixel_y_dimension: Option<u32>,
}

impl Exif {
    /// Blink's ExtractDensityCorrectedSize, the size an image of `width` by `height` samples is to be shown at: the pixel dimensions,
    /// where the resolution in inches gives the same at 72 to an inch.
    pub fn density_corrected(&self, width: u32, height: u32) -> Option<(u32, u32)> {
        /* gfx::SizeF's sides and gfx::Size's. */
        let side = |v: f32| if v > 8.0 * f32::EPSILON { v } else { 0.0 };
        let whole = |v: u32| i32::try_from(v).ok().filter(|v| *v > 0);
        let fits = |samples: u32, resolution: Option<f32>, dimension: i32| {
            let resolution = side(resolution.unwrap_or_default());
            let shown = side(samples.wrapping_mul(72) as f32 / resolution).round();
            resolution != 0.0 && shown as i32 == dimension
        };
        let (x, y) = (
            whole(self.pixel_x_dimension?)?,
            whole(self.pixel_y_dimension?)?,
        );
        let agree = self.resolution_unit == Some(2)
            && fits(width, self.x_resolution, x)
            && fits(height, self.y_resolution, y);
        agree.then_some((x as u32, y as u32))
    }
}

struct Tiff<'a> {
    data: &'a [u8],
    big: bool,
}

impl Tiff<'_> {
    fn bytes<const N: usize>(&self, at: u64) -> Option<[u8; N]> {
        let at = usize::try_from(at).ok()?;
        self.data.get(at..at.checked_add(N)?)?.try_into().ok()
    }

    fn u16(&self, at: u64) -> Option<u16> {
        let b = self.bytes(at)?;
        Some(if self.big {
            u16::from_be_bytes(b)
        } else {
            u16::from_le_bytes(b)
        })
    }

    fn u32(&self, at: u64) -> Option<u32> {
        let b = self.bytes(at)?;
        Some(if self.big {
            u32::from_be_bytes(b)
        } else {
            u32::from_le_bytes(b)
        })
    }

    fn rational(&self, at: u64) -> Option<f32> {
        let (num, den) = (self.u32(at)?, self.u32(at + 4)?);
        Some(if den != 0 {
            num as f32 / den as f32
        } else {
            0.0
        })
    }

    /// The entries of the IFD at `at`, until one is not within the data.
    fn ifd(&self, at: u64, root: bool, exif: &mut Exif) {
        let mut followed = false;
        for i in 0..self.u16(at).unwrap_or(0) {
            let e = at + 2 + u64::from(i) * 12;
            let (Some(tag), Some(kind), Some(count), Some(value)) = (
                self.u16(e),
                self.u16(e + 2),
                self.u32(e + 4),
                self.u32(e + 8),
            ) else {
                return;
            };
            if count != 1 {
                continue;
            }
            let short = || (kind == SHORT).then(|| self.u16(e + 8)).flatten();
            let rational = || {
                (kind == RATIONAL)
                    .then(|| self.rational(value.into()))
                    .flatten()
            };
            let dimension = || short().map(u32::from).or((kind == LONG).then_some(value));
            match tag {
                0x0112 => {
                    exif.orientation = exif
                        .orientation
                        .or_else(|| short().filter(|v| (1..=8).contains(v)))
                }
                0x011a => exif.x_resolution = exif.x_resolution.or_else(rational),
                0x011b => exif.y_resolution = exif.y_resolution.or_else(rational),
                0x0128 => exif.resolution_unit = exif.resolution_unit.or_else(short),
                0xa002 => exif.pixel_x_dimension = exif.pixel_x_dimension.or_else(dimension),
                0xa003 => exif.pixel_y_dimension = exif.pixel_y_dimension.or_else(dimension),
                0x8769 if root && !followed && kind == LONG => {
                    followed = true;
                    self.ifd(value.into(), false, exif);
                }
                _ => (),
            }
        }
    }
}

/// The fields of `data`; none where it is empty, over MAX_SIZE, or no TIFF stream.
pub fn parse(data: &[u8]) -> Exif {
    let mut exif = Exif::default();
    let big = match data.get(..2) {
        Some(b"MM") => true,
        Some(b"II") => false,
        _ => return exif,
    };
    let tiff = Tiff { data, big };
    if data.len() <= MAX_SIZE
        && tiff.u16(2) == Some(42)
        && let Some(at) = tiff.u32(4)
    {
        tiff.ifd(at.into(), true, &mut exif);
    }
    exif
}
