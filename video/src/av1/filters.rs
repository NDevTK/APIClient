//! The filters behind a frame's superblocks, each as far behind the last as it reads what that one leaves (AV1 §7.4 "Decode frame wrapup process"): deblocking, CDEF, the
//! upscaling and loop restoration.

use super::blocks::Blocks;
use super::cdef;
use super::deblock;
use super::header::Header;
use super::restoration::{Edges, Stripe};
use super::sequence::Sequence;
use super::superres::Scale;
use crate::frame::BAND;
use crate::{Frame, Plane, Sample};

/// Rows of luma above those of the next superblocks that these still change, and that the stripes of loop restoration lie higher by.
const LATE: usize = 8;

/// How far each filter went in a frame.
#[derive(Default)]
pub struct Filters<S> {
    /// In units of four rows of luma.
    deblocked: usize,
    cdef: usize,
    /// In rows of each plane.
    upscaled: [usize; 3],
    /// Stripes of each plane, and bands of the frame.
    restored: [usize; 3],
    given: usize,
    kept: cdef::Kept<S>,
    edges: [Edges<S>; 3],
    stripe: Stripe<S>,
    /// The planes of a frame that is wider than it was coded, and how each is made.
    wide: [Plane<S>; 3],
    scales: [Option<Scale>; 3],
}

impl<S: Sample> Filters<S> {
    pub fn begins(&mut self, of: &Sequence, header: &Header, frame: &Frame) {
        (self.deblocked, self.cdef, self.given) = (0, 0, 0);
        (self.upscaled, self.restored) = ([0; 3], [0; 3]);
        self.edges.iter_mut().for_each(Edges::begins);
        self.scales = [None; 3];
        if header.superres_denominator == 8 {
            return;
        }
        let half = S::of(1 << (of.color.depth - 1));
        let [across, _] = header.units();
        for plane in 0..3 {
            let [x, y] = of.color.halves(plane);
            let width = header.upscaled_width.div_ceil(1 << x);
            let from = header.width.div_ceil(1 << x);
            self.scales[plane] = Some(Scale::new(from, width, (across * 4) >> x));
            let stride = frame.stride(plane);
            let samples = &mut self.wide[plane].samples;
            samples.clear();
            samples.resize(stride * (frame.height >> y), half);
            self.wide[plane].stride = stride;
        }
    }

    /// Goes on behind the superblocks down to this unit's row, and gives the frame what changes no more.
    pub fn goes_on(
        &mut self,
        blocks: &Blocks,
        of: &Sequence,
        header: &Header,
        planes: &mut [Plane<S>; 3],
        end: usize,
        frame: &Frame,
    ) {
        let is_last = end >= blocks.down;
        let end = end.min(blocks.down);
        let count = if of.color.is_mono { 1 } else { 3 };
        let levels = header.loop_filter.levels;
        for plane in 0..count {
            let has_level = plane == 0 || levels[1 + plane] != 0;
            if levels[..2] == [0; 2] || !has_level {
                continue;
            }
            let [_, y] = of.color.halves(plane);
            for is_across in [false, true] {
                for row in self.deblocked >> y..end >> y {
                    deblock::row(
                        blocks,
                        of,
                        header,
                        &mut planes[plane],
                        plane,
                        is_across,
                        row,
                    );
                }
            }
        }
        self.deblocked = end;
        // The last rows are changed yet by the edge below them.
        let ready = if is_last { end } else { end - LATE / 4 };
        let most = (1 << of.color.depth) - 1;
        for plane in 0..count {
            if header.restoration[plane].is_some() {
                let [x, y] = of.color.halves(plane);
                let sides = [
                    header.upscaled_width.div_ceil(1 << x),
                    header.height.div_ceil(1 << y),
                ];
                let scale = self.scales[plane];
                let ready = if is_last {
                    usize::MAX
                } else {
                    (ready * 4) >> y
                };
                self.edges[plane].goes_on(&planes[plane], sides, y, ready, scale, most);
            }
        }
        if header.cdef.is_some() {
            for row in (self.cdef..ready).step_by(2) {
                cdef::row(blocks, of, header, planes, &mut self.kept, row);
            }
        }
        self.cdef = ready;
        for plane in 0..count {
            let [_, y] = of.color.halves(plane);
            if let Some(scale) = self.scales[plane] {
                let end = (ready * 4) >> y;
                let (from, to) = (&planes[plane], &mut self.wide[plane]);
                for row in self.upscaled[plane]..end {
                    let from = &from.samples[row * from.stride..][..from.stride];
                    scale.row(from, &mut to.samples[row * to.stride..], most);
                }
                self.upscaled[plane] = end;
            }
        }
        let is_wide = self.scales[0].is_some();
        for plane in 0..count {
            if header.restoration[plane].is_none() {
                continue;
            }
            let [x, y] = of.color.halves(plane);
            let sides = [
                header.upscaled_width.div_ceil(1 << x),
                header.height.div_ceil(1 << y),
            ];
            let to = if is_wide {
                &mut self.wide[plane]
            } else {
                &mut planes[plane]
            };
            let all = Stripe::<S>::count(sides[1], y);
            let end = match is_last {
                true => all,
                // The one that ends where the rows do.
                false => (ready * 4 + LATE) / BAND,
            };
            for number in self.restored[plane]..end.min(all) {
                self.stripe.read(to, sides, &self.edges[plane], y, number);
                for column in 0..blocks.restored_across[plane][0] {
                    let place = [plane, column];
                    self.stripe
                        .filter(to, (sides[0], of.color.depth), blocks, header, place, y);
                }
            }
            self.restored[plane] = end;
        }
        let bands = match is_last {
            true => frame.bands(),
            false => ready * 4 / BAND,
        };
        let from = if is_wide { &self.wide } else { &*planes };
        for band in self.given..bands {
            frame.gives(band, from);
        }
        self.given = bands;
    }
}
