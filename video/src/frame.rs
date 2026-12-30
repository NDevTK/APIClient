//! A decoded picture, and what others take from it while it is still made: its rows come from the top down, in bands, and who wants one waits for it. So pictures are made
//! beside each other, each as far behind those that it takes samples from as its motion reaches down.

use crate::{Color, Plane, Taken};
use std::sync::OnceLock;

/// Rows of luma that are given to others at once.
pub const BAND: usize = 64;

/// Some rows of a picture that change no more.
struct Band([Box<[u8]>; 3]);

pub struct Frame {
    /// In samples of luma. The two planes of chroma have half as many columns and rows.
    pub width: usize,
    pub height: usize,
    /// The columns and rows that are not shown, at the left, the right, the top and the bottom.
    pub crop: [u32; 4],
    pub color: Color,
    /// From the top down, each once it is there, or none where the picture is broken before its end.
    bands: Box<[OnceLock<Option<Band>>]>,
    _taken: Option<Taken>,
}

impl Frame {
    /// How much of the budget one of this size has.
    pub fn weight([width, height]: [usize; 2]) -> usize {
        width * height / 2 * 3
    }

    /// One of which nothing is there yet, with even sides.
    pub fn new([width, height]: [usize; 2], taken: Option<Taken>) -> Frame {
        Frame {
            width,
            height,
            crop: [0; 4],
            color: Color {
                is_full: false,
                primaries: 2,
                transfer: 2,
                matrix: 2,
            },
            bands: (0..height.div_ceil(BAND))
                .map(|_| OnceLock::new())
                .collect(),
            _taken: taken,
        }
    }

    /// One with these samples: luma, and the two of chroma.
    pub fn of(size: [usize; 2], planes: &[Plane; 3]) -> Frame {
        let frame = Frame::new(size, None);
        for at in 0..frame.bands.len() {
            frame.gives(at, planes);
        }
        frame
    }

    pub(crate) fn bands(&self) -> usize {
        self.bands.len()
    }

    /// Its next band is as these have it, whose rows are as long as its own.
    pub(crate) fn gives(&self, at: usize, planes: &[Plane; 3]) {
        let samples = |plane: usize| {
            let (of, part) = (&planes[plane], if plane == 0 { 1 } else { 2 });
            assert_eq!(of.stride, self.stride(plane), "rows of the picture's width");
            let (rows, all) = (BAND / part, self.height / part);
            let end = ((at + 1) * rows).min(all);
            of.samples[at * rows * of.stride..end * of.stride].into()
        };
        let band = Band([0, 1, 2].map(samples));
        let is_new = self.bands[at].set(Some(band)).is_ok();
        assert!(is_new, "each band is given once");
    }

    /// Nothing more comes of it: those that wait for the rest hear so.
    pub(crate) fn breaks(&self) {
        for band in &self.bands {
            _ = band.set(None);
        }
    }

    /// Waits until the rows of luma down to this one are there. Whether they come.
    pub(crate) fn has(&self, row: usize) -> bool {
        self.bands[row / BAND].wait().is_some()
    }

    /// Whether all of it is there, or nothing more will come.
    pub fn is_over(&self) -> bool {
        self.bands.last().is_none_or(|of| of.get().is_some())
    }

    /// Waits until that is so. Whether the picture is whole.
    pub fn is_whole(&self) -> bool {
        self.bands.iter().all(|of| of.wait().is_some())
    }

    /// The rows of a plane from the band of this one on, which is there, and which of them it is.
    #[inline]
    pub(crate) fn rows(&self, plane: usize, row: usize) -> (&[u8], usize) {
        let rows = if plane == 0 { BAND } else { BAND / 2 };
        let band = self.bands[row / rows].get().and_then(Option::as_ref);
        let band = band.expect("who takes a row has waited for it");
        (&band.0[plane], row % rows)
    }

    /// A row of a plane of a picture that is whole.
    #[inline]
    pub fn row(&self, plane: usize, row: usize) -> &[u8] {
        let stride = self.stride(plane);
        let (rows, at) = self.rows(plane, row);
        &rows[at * stride..][..stride]
    }

    #[inline]
    pub(crate) fn stride(&self, plane: usize) -> usize {
        self.width >> usize::from(plane > 0)
    }
}
