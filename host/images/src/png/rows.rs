//! A row of the image data back to its samples (PNG §9 Filtering), and its samples to RGBA8 as Skia writes them out: grey spread to
//! the three channels, and 16 bits cut to the high 8.

use super::chunks::{Ihdr, Kind};

/// PNG §9.2 Filter types for filter method 0. `prev` is the row above, of zeros for a pass's first; `distance` the bytes from a
/// byte to the one on its left it is predicted from. False for a type that is none.
pub fn unfilter(filter: u8, distance: usize, prev: &[u8], row: &mut [u8]) -> bool {
    match distance {
        1 => unfilter_by::<1>(filter, prev, row),
        2 => unfilter_by::<2>(filter, prev, row),
        3 => unfilter_by::<3>(filter, prev, row),
        4 => unfilter_by::<4>(filter, prev, row),
        6 => unfilter_by::<6>(filter, prev, row),
        8 => unfilter_by::<8>(filter, prev, row),
        n => unreachable!("{n} bytes a pixel, which no colour type has"),
    }
}

fn unfilter_by<const D: usize>(filter: u8, prev: &[u8], row: &mut [u8]) -> bool {
    debug_assert_eq!(prev.len(), row.len(), "a row and the one above it");
    let mut left = [0; D];
    match filter {
        0 => (),
        1 => {
            for p in row.as_chunks_mut::<D>().0 {
                for (p, a) in p.iter_mut().zip(left) {
                    *p = p.wrapping_add(a);
                }
                left = *p;
            }
        }
        2 => {
            for (p, b) in row.iter_mut().zip(prev) {
                *p = p.wrapping_add(*b);
            }
        }
        3 => {
            for (p, up) in row
                .as_chunks_mut::<D>()
                .0
                .iter_mut()
                .zip(prev.as_chunks::<D>().0)
            {
                for i in 0..D {
                    let half = (u16::from(left[i]) + u16::from(up[i])) / 2;
                    p[i] = p[i].wrapping_add(half as u8);
                }
                left = *p;
            }
        }
        4 => {
            let mut corner = [0; D];
            for (p, up) in row
                .as_chunks_mut::<D>()
                .0
                .iter_mut()
                .zip(prev.as_chunks::<D>().0)
            {
                for i in 0..D {
                    p[i] = p[i].wrapping_add(paeth(left[i], up[i], corner[i]));
                }
                left = *p;
                corner = *up;
            }
        }
        _ => return false,
    }
    true
}

/// PNG §9.4 Filter type 4: Paeth's PaethPredictor, without a branch: `c` is nearest to `a + b - c` unless that lies outside the two,
/// and past the larger the smaller is, and the other way round.
fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let (a, b, c) = (i16::from(a), i16::from(b), i16::from(c));
    let turn = 3 * c - (a + b);
    let (low, high) = (a.min(b), a.max(b));
    let near = if high <= turn { low } else { c };
    (if turn <= low { high } else { near }) as u8
}

/// One image's samples to RGBA8. A `clear` colour is transparent.
pub enum Expander {
    Grey {
        depth: u8,
        clear: Option<u8>,
    },
    Grey16 {
        clear: Option<[u8; 2]>,
    },
    GreyAlpha,
    GreyAlpha16,
    Rgb {
        clear: Option<[u8; 3]>,
    },
    Rgb16 {
        clear: Option<[u8; 6]>,
    },
    Rgba,
    Rgba16,
    Indexed {
        depth: u8,
        colors: Box<[[u8; 4]; 256]>,
    },
}

fn alpha_unless(clear: bool) -> u8 {
    if clear { 0 } else { 255 }
}

impl Expander {
    /// None for an indexed image with no palette. In an image of 8 bits or fewer a tRNS chunk's colour is that of its samples' low
    /// bytes, and in one of 16 a chunk longer than a colour is no pixel's, as the png crate compares them.
    pub fn new(
        ihdr: &Ihdr,
        palette: Option<&[u8]>,
        transparency: Option<&[u8]>,
    ) -> Option<Expander> {
        let wide = ihdr.depth == 16;
        Some(match ihdr.kind {
            Kind::Grey if wide => Expander::Grey16 {
                clear: transparency.and_then(|t| t.try_into().ok()),
            },
            Kind::Grey => Expander::Grey {
                depth: ihdr.depth,
                clear: transparency.map(|t| t[1]),
            },
            Kind::GreyAlpha if wide => Expander::GreyAlpha16,
            Kind::GreyAlpha => Expander::GreyAlpha,
            Kind::Rgb if wide => Expander::Rgb16 {
                clear: transparency.and_then(|t| t.try_into().ok()),
            },
            Kind::Rgb => Expander::Rgb {
                clear: transparency.map(|t| [t[1], t[3], t[5]]),
            },
            Kind::Rgba if wide => Expander::Rgba16,
            Kind::Rgba => Expander::Rgba,
            Kind::Indexed => {
                let palette = palette?.as_chunks::<3>().0;
                // SkPngCodecBase's createColorTable gives an index past the palette its last colour.
                let colors = std::array::from_fn(|i| {
                    let i = i.min(palette.len() - 1);
                    let [r, g, b] = palette[i];
                    let alpha = transparency.and_then(|t| t.get(i)).copied();
                    [r, g, b, alpha.unwrap_or(255)]
                });
                Expander::Indexed {
                    depth: ihdr.depth,
                    colors: Box::new(colors),
                }
            }
        })
    }

    /// The samples of `row` into `out`, four bytes a pixel.
    pub fn expand(&self, row: &[u8], out: &mut [u8]) {
        let out = out.as_chunks_mut::<4>().0;
        match self {
            Expander::Grey { depth, clear } => {
                let scale = 255 / ((1u16 << depth) - 1) as u8;
                samples(*depth, row, out, |v| {
                    let g = v * scale;
                    [g, g, g, alpha_unless(*clear == Some(v))]
                });
            }
            Expander::Grey16 { clear } => {
                pixels(row, out, |p: [u8; 2]| {
                    [p[0], p[0], p[0], alpha_unless(*clear == Some(p))]
                });
            }
            Expander::GreyAlpha => pixels(row, out, |[g, a]| [g, g, g, a]),
            Expander::GreyAlpha16 => pixels(row, out, |[g, _, a, _]| [g, g, g, a]),
            Expander::Rgb { clear } => {
                pixels(row, out, |p: [u8; 3]| {
                    [p[0], p[1], p[2], alpha_unless(*clear == Some(p))]
                });
            }
            Expander::Rgb16 { clear } => {
                pixels(row, out, |p: [u8; 6]| {
                    [p[0], p[2], p[4], alpha_unless(*clear == Some(p))]
                });
            }
            Expander::Rgba => out.as_flattened_mut().copy_from_slice(row),
            Expander::Rgba16 => pixels(row, out, |[r, _, g, _, b, _, a, _]| [r, g, b, a]),
            Expander::Indexed { depth, colors } => {
                samples(*depth, row, out, |v| colors[v as usize])
            }
        }
    }
}

fn pixels<const N: usize>(row: &[u8], out: &mut [[u8; 4]], to: impl Fn([u8; N]) -> [u8; 4]) {
    for (o, p) in out.iter_mut().zip(row.as_chunks::<N>().0) {
        *o = to(*p);
    }
}

/// PNG §7.2 Scanlines: samples under 8 bits are packed with the leftmost in the high bits.
fn samples(depth: u8, row: &[u8], out: &mut [[u8; 4]], to: impl Fn(u8) -> [u8; 4]) {
    if depth == 8 {
        for (o, v) in out.iter_mut().zip(row) {
            *o = to(*v);
        }
        return;
    }
    let mask = (1u8 << depth) - 1;
    for (o, byte) in out.chunks_mut(8 / depth as usize).zip(row) {
        for (i, o) in o.iter_mut().enumerate() {
            *o = to(byte >> (8 - depth as usize * (i + 1)) & mask);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::paeth;

    /// The predictor as PNG §9.4 states it.
    #[test]
    fn paeth_as_stated() {
        for a in 0..=255u8 {
            for b in 0..=255u8 {
                for c in (0..=255u8).step_by(3) {
                    let p = i32::from(a) + i32::from(b) - i32::from(c);
                    let far = |v: u8| (p - i32::from(v)).abs();
                    let stated = if far(a) <= far(b) && far(a) <= far(c) {
                        a
                    } else if far(b) <= far(c) {
                        b
                    } else {
                        c
                    };
                    assert_eq!(paeth(a, b, c), stated, "of {a}, {b} and {c}");
                }
            }
        }
    }
}
