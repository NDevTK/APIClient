//! The components' samples to an image's pixels: libjpeg-turbo's jdsample.c, with its fancy upsampling, and jdcolor.c.

use super::frame::Frame;
use super::markers::{Read, Stop};

/// What a file's components stand for, as jdapimin.c's default_decompress_parms tells it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Space {
    Grey,
    Rgb,
    Ycc,
    Cmyk,
    Ycck,
}

/// How a component's rows become the image's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Way {
    Whole,
    /// A sample stands for so many across and down.
    Each(usize, usize),
    /// Interpolated between the samples' centres where there is one for two.
    Across,
    Down,
    Both,
}

pub struct Pixels {
    space: Space,
    ways: Vec<Way>,
    /// A row of each component, as wide as the image or a little wider.
    rows: Vec<Vec<u8>>,
    /// Weighted sums of two rows, each end's one again beside it.
    sums: Vec<u16>,
}

fn space(f: &Frame) -> Read<Space> {
    let m = &f.markers;
    let ids: Vec<u8> = m
        .frame
        .iter()
        .flat_map(|f| &f.components)
        .map(|c| c.id)
        .collect();
    match ids[..] {
        [_] => Ok(Space::Grey),
        [r, g, b] => Ok(match m.adobe {
            _ if m.jfif => Space::Ycc,
            Some(0) => Space::Rgb,
            Some(_) => Space::Ycc,
            None if f.lossless || [r, g, b] == *b"RGB" => Space::Rgb,
            None => Space::Ycc,
        }),
        [_, _, _, _] => Ok(match m.adobe {
            None | Some(0) => Space::Cmyk,
            Some(_) => Space::Ycck,
        }),
        _ => Err(Stop::Failed("components of no colour space")),
    }
}

impl Pixels {
    /// What can be told of it at the header; `begin` says whether it is decoded.
    pub fn new(f: &Frame) -> Read<Pixels> {
        Ok(Pixels {
            space: space(f)?,
            ways: Vec::new(),
            rows: Vec::new(),
            sums: Vec::new(),
        })
    }

    pub fn space(&self) -> Space {
        self.space
    }

    /// jinit_upsampler and jinit_color_deconverter.
    pub fn begin(&mut self, f: &Frame) -> Read<()> {
        if f.lossless && !matches!(self.space, Space::Rgb | Space::Cmyk) {
            return Err(Stop::Failed("a lossless image of another colour space"));
        }
        for p in &f.planes {
            let (across, down) = (f.max_h / p.h, f.max_v / p.v);
            let twice = (across * p.h == f.max_h, down * p.v == f.max_v);
            let fancy = !f.lossless;
            self.ways.push(match (across, down) {
                _ if twice != (true, true) => {
                    return Err(Stop::Failed("a sampling factor of a part"));
                }
                (1, 1) => Way::Whole,
                (2, 1) if fancy && p.width > 2 => Way::Across,
                (1, 2) if fancy => Way::Down,
                (2, 2) if fancy && p.width > 2 => Way::Both,
                each => Way::Each(each.0, each.1),
            });
            self.rows.push(vec![0; p.stride.max(p.width) * across]);
        }
        self.sums = vec![0; f.planes.iter().map(|p| p.width).max().unwrap_or(0) + 2];
        Ok(())
    }

    /// Whether a row is made of the rows beside its own too.
    pub fn context(&self) -> bool {
        self.ways.iter().any(|w| matches!(w, Way::Down | Way::Both))
    }

    /// The image's row `y`, whose samples and those beside them were made, as opaque RGBA.
    pub fn row(&mut self, f: &Frame, y: usize, to: &mut [u8]) {
        for (i, p) in f.planes.iter().enumerate() {
            let near = y * p.v / f.max_v;
            let own = p.row(near, f.unit);
            /* The sample's centre is above this row's in every other one. */
            let beside = || {
                let below = y % 2 == 1;
                let at = if below {
                    (near + 1).min(p.height - 1)
                } else {
                    near.saturating_sub(1)
                };
                p.row(at, f.unit)
            };
            let row = &mut self.rows[i];
            match self.ways[i] {
                Way::Whole => (),
                Way::Each(across, _) => {
                    for (to, s) in row.chunks_exact_mut(across).zip(own) {
                        to.fill(*s);
                    }
                }
                Way::Across => {
                    let sums = &mut self.sums[..p.width + 2];
                    for (to, s) in sums[1..].iter_mut().zip(&own[..p.width]) {
                        *to = u16::from(*s);
                    }
                    between::<2>(sums, [1, 2], row);
                }
                Way::Down => {
                    let round = 1 + (y % 2) as u16;
                    for ((to, a), b) in row.iter_mut().zip(own).zip(beside()) {
                        *to = ((u16::from(*a) * 3 + u16::from(*b) + round) >> 2) as u8;
                    }
                }
                Way::Both => {
                    let sums = &mut self.sums[..p.width + 2];
                    let both = own[..p.width].iter().zip(beside());
                    for (to, (a, b)) in sums[1..].iter_mut().zip(both) {
                        *to = u16::from(*a) * 3 + u16::from(*b);
                    }
                    between::<4>(sums, [8, 7], row);
                }
            }
        }
        let of = |i: usize| match self.ways[i] {
            Way::Whole => f.planes[i].row(y * f.planes[i].v / f.max_v, f.unit),
            _ => &self.rows[i][..],
        };
        let to = to.as_chunks_mut::<4>().0;
        match self.space {
            Space::Grey => to
                .iter_mut()
                .zip(of(0))
                .for_each(|(to, g)| *to = [*g, *g, *g, 255]),
            Space::Rgb => {
                for (((to, r), g), b) in to.iter_mut().zip(of(0)).zip(of(1)).zip(of(2)) {
                    *to = [*r, *g, *b, 255];
                }
            }
            Space::Ycc => {
                for (((to, y), cb), cr) in to.iter_mut().zip(of(0)).zip(of(1)).zip(of(2)) {
                    let [r, g, b] = from_ycc(*y, *cb, *cr);
                    *to = [r, g, b, 255];
                }
            }
            Space::Cmyk | Space::Ycck => {
                let turned = self.space == Space::Ycck;
                let four = to.iter_mut().zip(of(0)).zip(of(1)).zip(of(2)).zip(of(3));
                for ((((to, c), m), y), k) in four {
                    let cmy = if turned {
                        from_ycc(*c, *m, *y).map(|v| 255 - v)
                    } else {
                        [*c, *m, *y]
                    };
                    /* Blink's SetPixel<JCS_CMYK>: the samples are inverted. */
                    let [r, g, b] = cmy.map(|v| (u16::from(v) * u16::from(*k) / 255) as u8);
                    *to = [r, g, b, 255];
                }
            }
        }
    }
}

/// Two samples for each of `sums[1..]` but its last: three parts of it and one of the one before or after, over 2^`BITS`.
fn between<const BITS: u32>(sums: &mut [u16], round: [u16; 2], to: &mut [u8]) {
    let last = sums.len() - 1;
    sums[0] = sums[1];
    sums[last] = sums[last - 1];
    for (to, s) in to
        .as_chunks_mut::<2>()
        .0
        .iter_mut()
        .zip(sums.array_windows::<3>())
    {
        let own = s[1] * 3;
        *to = [
            (own + s[0] + round[0]) >> BITS,
            (own + s[2] + round[1]) >> BITS,
        ]
        .map(|v| v as u8);
    }
}

/// ITU-T T.871 §7's conversion, rounded as libjpeg's tables are.
#[inline(always)]
fn from_ycc(y: u8, cb: u8, cr: u8) -> [u8; 3] {
    const fn fix(v: f64) -> i32 {
        (v * 65536.0 + 0.5) as i32
    }
    const HALF: i32 = 1 << 15;
    let (y, cb, cr) = (i32::from(y), i32::from(cb) - 128, i32::from(cr) - 128);
    let part = |v: i32| (y + ((v + HALF) >> 16)).clamp(0, 255) as u8;
    [
        part(const { fix(1.402) } * cr),
        part(-const { fix(0.34414) } * cb - const { fix(0.71414) } * cr),
        part(const { fix(1.772) } * cb),
    ]
}
