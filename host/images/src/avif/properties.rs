//! What an item or a track says of its picture: the properties of ISO/IEC 23008-12 §6.5 and of "AV1 Image File Format" §2.2.

use std::ops::Range;

use super::boxes::Box;
use crate::av1::Color;

/// The AV1CodecConfigurationRecord of "AV1 Codec ISO Media File Format Binding" §2.3.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Configuration {
    pub depth: u8,
    pub is_mono: bool,
    pub subsampling: [u8; 2],
}

/// ITU-T H.273's code points of an `nclx` colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Nclx {
    pub primaries: u16,
    pub transfer: u16,
    pub matrix: u16,
    pub is_full_range: bool,
}

impl Nclx {
    /// What a stream itself states.
    pub fn of(color: &Color) -> Nclx {
        let [primaries, transfer, matrix] = color.cicp.map(u16::from);
        Nclx {
            primaries,
            transfer,
            matrix,
            is_full_range: color.is_full_range,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Properties {
    pub configuration: Option<Configuration>,
    pub size: Option<[u32; 2]>,
    /// The bits of each channel, by `pixi`.
    pub depth: Option<u8>,
    pub nclx: Option<Nclx>,
    /// The ICC profile's place in the file.
    pub profile: Option<Range<usize>>,
    /// `irot`: quarter turns against the clock, and `imir`: which axis it is mirrored at.
    pub turns: u8,
    pub mirror: Option<u8>,
    /// `clap`: the size of what is shown, and how far its middle is from the picture's, as numerators and denominators.
    pub clean: Option<[u32; 8]>,
    pub is_alpha: bool,
    /// Whether a property that has to be understood is none of these.
    pub is_strange: bool,
}

/// The two names of alpha.
const ALPHA: [&[u8]; 2] = [
    b"urn:mpeg:mpegB:cicp:systems:auxiliary:alpha",
    b"urn:mpeg:hevc:2015:auxid:1",
];

impl Properties {
    /// Takes a property. None is one that is not as its kind is.
    pub fn add(&mut self, property: &Box, is_essential: bool) -> Option<()> {
        let mut of = property.of;
        match &property.name {
            b"av1C" => {
                let head = of.take(4)?;
                // The version, and what is reserved or says to be there and is not.
                let is_bare = head[3] >> 4 == 1 || head[3] == 0;
                if head[0] != 0x81 || !is_bare {
                    return None;
                }
                let bit = |at: u8| head[2] >> at & 1;
                self.configuration = Some(Configuration {
                    depth: match (bit(6), bit(5)) {
                        (0, _) => 8,
                        (_, 0) => 10,
                        _ => 12,
                    },
                    is_mono: bit(4) == 1,
                    subsampling: [bit(3), bit(2)],
                });
            }
            b"ispe" => {
                of.version().filter(|(version, _)| *version == 0)?;
                self.size = Some([of.u32()?, of.u32()?]);
            }
            b"pixi" => {
                of.version().filter(|(version, _)| *version == 0)?;
                let count = of.u8()?;
                let depths = of.take(count.into())?;
                let first = *depths.first()?;
                if depths.iter().any(|depth| *depth != first) {
                    return None;
                }
                self.depth = Some(first);
            }
            b"colr" => match of.take(4)? {
                b"nclx" => {
                    let [primaries, transfer, matrix] = [of.u16()?, of.u16()?, of.u16()?];
                    let is_full_range = of.u8().filter(|range| range & 0x7f == 0)? != 0;
                    self.nclx = Some(Nclx {
                        primaries,
                        transfer,
                        matrix,
                        is_full_range,
                    });
                }
                b"rICC" | b"prof" => self.profile = Some(of.place()),
                _ => (),
            },
            b"irot" if is_essential => self.turns = of.u8().filter(|turns| *turns < 4)?,
            b"imir" if is_essential => self.mirror = Some(of.u8().filter(|axis| *axis < 2)?),
            b"clap" if is_essential => {
                let mut clean = [0; 8];
                for number in &mut clean {
                    *number = of.u32()?;
                }
                self.clean = Some(clean);
            }
            b"irot" | b"imir" | b"clap" => return None,
            b"auxC" | b"auxi" => {
                of.version()?;
                let name = of.rest().split(|byte| *byte == 0).next()?;
                self.is_alpha = ALPHA.contains(&name);
            }
            // A layer or an operating point of a picture that is in none.
            b"a1op" | b"lsel" | b"a1lx" | b"pasp" | b"clli" | b"mdcv" | b"amve" => (),
            _ => self.is_strange |= is_essential,
        }
        Some(())
    }

    /// The part of a picture that `clap` says to be shown, where it begins at the corner: Chrome shows all of one with another.
    pub fn shown(&self, size: [u32; 2]) -> Option<[u32; 2]> {
        let [w, w_by, h, h_by, x, x_by, y, y_by] = self.clean?.map(i64::from);
        let signed = |of: i64| i64::from(of as u32 as i32);
        let side = |size: u32, of: i64, by: i64, middle: i64, middle_by: i64| {
            if of <= 0 || by == 0 || middle_by == 0 || of % by != 0 {
                return None;
            }
            // Twice the middle: the picture's and what it is off by.
            let first = i128::from(size) * i128::from(middle_by) + 2 * i128::from(signed(middle))
                - i128::from(of / by) * i128::from(middle_by);
            (first == 0 && of / by <= size.into()).then_some((of / by) as u32)
        };
        Some([
            side(size[0], w, w_by, x, x_by)?,
            side(size[1], h, h_by, y, y_by)?,
        ])
    }

    /// The orientation that turning and then mirroring is, by the numbers of Exif's.
    pub fn orientation(&self) -> Option<u16> {
        match (self.turns, self.mirror) {
            (0, None) => None,
            (0, Some(0)) | (2, Some(1)) => Some(4),
            (0, Some(_)) | (2, Some(_)) => Some(2),
            (1, None) => Some(8),
            (1, Some(0)) | (3, Some(1)) => Some(5),
            (_, Some(_)) => Some(7),
            (2, None) => Some(3),
            (_, None) => Some(6),
        }
    }
}
