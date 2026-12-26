//! RFC 6386 "VP8 Data Format and Decoding Guide", a key frame alone, as libwebp's vp8_dec.c, tree_dec.c and frame_dec.c decode it. The
//! picture is whole or there is none.

use std::ops::Range;
use std::sync::Arc;
use std::task::Poll;

use super::bools::Bools;
use super::filter::{self, Strength};
use super::predict::{self, SIDE};
use super::tables::{AC, DC, SUBBLOCK_MODES, TOKEN_UPDATES, TOKENS};
use super::transform;

type Tokens = [[[[u8; 11]; 3]; 8]; 4];

/// §13.3 "Token Probabilities": the band of each coefficient, and one more that is looked at behind the last.
const BANDS: [usize; 17] = [0, 1, 2, 3, 6, 4, 5, 6, 6, 6, 6, 6, 6, 6, 6, 7, 0];
const ZIGZAG: [usize; 16] = [0, 1, 4, 8, 5, 2, 3, 6, 9, 12, 13, 10, 7, 11, 14, 15];
/// §13.2 "Coding of Individual Coefficient Values": the chances of the bits of the last four categories.
const CATEGORIES: [&[u8]; 4] = [
    &[173, 148, 140],
    &[176, 155, 140, 135],
    &[180, 157, 141, 134, 130],
    &[254, 254, 243, 230, 196, 177, 153, 140, 133, 130, 129],
];

/// §9.3 "Segment-Based Adjustments".
#[derive(Default)]
struct Segments {
    is_used: bool,
    /// The chances of the tree by which each macroblock says its own, where it does.
    map: Option<[u8; 3]>,
    are_absolute: bool,
    quantizers: [i32; 4],
    strengths: [i32; 4],
}

/// §9.6 "Dequantization Indices": the factors of the first and the other coefficients, of the three kinds of blocks.
#[derive(Clone, Copy, Default)]
struct Factors {
    luma: [i32; 2],
    means: [i32; 2],
    chroma: [i32; 2],
}

/// What a macroblock leaves for the ones below it and to its right: which of its last blocks have coefficients, four of luma, two of
/// each chroma, and that of the means.
#[derive(Clone, Copy, Default)]
struct Around {
    luma: [bool; 4],
    chroma: [[bool; 2]; 2],
    means: bool,
}

/// The unfiltered last row of a macroblock.
#[derive(Clone, Copy)]
struct Below {
    luma: [u8; 16],
    chroma: [[u8; 8]; 2],
}

/// The samples: luma, 16 to a macroblock, and the two of chroma, eight to one.
pub struct Planes {
    pub across: usize,
    pub luma: Vec<u8>,
    pub chroma: [Vec<u8>; 2],
}

pub struct Lossy {
    /// How many macroblocks it is wide and high.
    size: [usize; 2],
    modes: Bools,
    parts: Vec<Bools>,
    segments: Segments,
    factors: [Factors; 4],
    /// Of each segment, for macroblocks with one mode and for those with one for each block.
    strengths: [[Option<Strength>; 2]; 4],
    /// Whether the samples are filtered, and by the simple filter.
    filter: Option<bool>,
    tokens: Box<Tokens>,
    skips: Option<u8>,
    /// The modes of the blocks above, four to a macroblock.
    above: Vec<u8>,
    around: Vec<Around>,
    below: Vec<Below>,
    filters: Vec<Option<Strength>>,
    pub planes: Planes,
    /// The next row that is decoded, and the next that is filtered.
    row: usize,
    filtered: usize,
    is_damaged: bool,
}

/// One macroblock's modes: §8.1 to §8.4.
struct Modes {
    segment: usize,
    is_skipped: bool,
    /// That of the whole, or of each block.
    whole: Option<u8>,
    blocks: [u8; 16],
    chroma: u8,
}

fn factor(table: &[i32; 128], at: i32, most: i32) -> i32 {
    table[at.clamp(0, most) as usize]
}

impl Lossy {
    /// Reads the frame's header: §9. None where it is damaged. `container` has looked at its first ten bytes.
    pub fn new(bytes: &Arc<[u8]>, of: Range<usize>, size: [u32; 2]) -> Option<Lossy> {
        let head = bytes.get(of.start..of.start + 3)?;
        let first = u32::from_le_bytes([head[0], head[1], head[2], 0]) >> 5;
        let modes = of.start + 10..(of.start + 10).checked_add(first as usize)?;
        if modes.end > of.end {
            return None;
        }
        let behind = modes.end..of.end;
        let mut modes = Bools::new(bytes.clone(), modes);
        // The colour space, and that no sample needs to be clamped, which none goes by.
        modes.number(2);
        let segments = Segments::read(&mut modes);
        if modes.is_over {
            return None;
        }
        let is_simple = modes.read(128);
        let (level, sharpness) = (modes.number(6), modes.number(3));
        // §9.6 "Loop Filter Delta Adjustments": of a key frame's macroblocks, and more of those with a mode for each block.
        let mut deltas = [0; 8];
        let has_deltas = modes.read(128);
        if has_deltas && modes.read(128) {
            for delta in &mut deltas {
                *delta = modes.maybe(6).unwrap_or(*delta);
            }
        }
        let deltas = if has_deltas {
            [deltas[0], deltas[4]]
        } else {
            [0; 2]
        };
        if modes.is_over {
            return None;
        }
        let parts = parts(bytes, behind, 1 << modes.number(2))?;
        let factors = segments.factors(&mut modes);
        // Whether the chances stay for the next frame.
        modes.read(128);
        let mut tokens = Box::new(TOKENS);
        for (tokens, chances) in tokens
            .iter_mut()
            .flatten()
            .flatten()
            .flatten()
            .zip(TOKEN_UPDATES.as_flattened().as_flattened().as_flattened())
        {
            if modes.read(*chances) {
                *tokens = modes.number(8) as u8;
            }
        }
        let skips = modes.read(128).then(|| modes.number(8) as u8);
        let size = size.map(|side| (side as usize).div_ceil(16));
        let [across, down] = size;
        let strengths = [0, 1, 2, 3].map(|segment| {
            let own = segments.strengths[segment];
            let level = match segments.is_used {
                _ if level == 0 => None,
                true if segments.are_absolute => Some(own),
                true => Some(own + level),
                false => Some(level),
            };
            [0, deltas[1]].map(|more| Strength::of(level? + deltas[0] + more, sharpness))
        });
        let below = Below {
            luma: [0; 16],
            chroma: [[0; 8]; 2],
        };
        let count = across * down;
        Some(Lossy {
            size,
            modes,
            parts,
            segments,
            factors,
            strengths,
            filter: (level > 0).then_some(is_simple),
            tokens,
            skips,
            above: vec![predict::DC; 4 * across],
            around: vec![Around::default(); across],
            below: vec![below; across],
            filters: Vec::with_capacity(count),
            planes: Planes {
                across: 16 * across,
                luma: vec![0; 256 * count],
                chroma: [vec![0; 64 * count], vec![0; 64 * count]],
            },
            row: 0,
            filtered: 0,
            is_damaged: false,
        })
    }

    /// Decodes the rows and then filters them, one after the other. A row of macroblocks that is damaged is the first of those that are not
    /// there.
    pub fn step(&mut self, work: &mut usize) -> Poll<()> {
        let [across, down] = self.size;
        while !self.is_damaged && self.row < down {
            if *work == 0 {
                return Poll::Pending;
            }
            *work = work.saturating_sub(across * 384);
            self.is_damaged = self.decode_row().is_none();
            if self.is_damaged {
                break;
            }
            self.row += 1;
        }
        while self.filtered < self.row {
            if *work == 0 {
                return Poll::Pending;
            }
            *work = work.saturating_sub(across * 384);
            for column in 0..across {
                let at = [column, self.filtered];
                if let Some(strength) = &self.filters[self.filtered * across + column] {
                    filter::macroblock(&mut self.planes, at, strength, self.filter == Some(true));
                }
            }
            self.filtered += 1;
        }
        Poll::Ready(())
    }

    /// How many rows of a picture of so many libwebp has written by then, where the alpha channel has the first `alpha`: a row of
    /// macroblocks waits for the filter of the next one, and its last for the chroma below.
    pub fn shown(&self, all: usize, alpha: usize) -> usize {
        let waits = match self.filter {
            None => 0,
            Some(true) => 2,
            Some(false) => 8,
        };
        if self.row == self.size[1] && alpha >= all {
            return all;
        }
        let ends = (1..=self.row.min(self.size[1] - 1)).map(|row| 16 * row - waits);
        ends.take_while(|end| *end <= alpha)
            .last()
            .map_or(0, |end| end - 1)
    }

    fn decode_row(&mut self) -> Option<()> {
        let across = self.size[0];
        // The modes of a row are whole before its coefficients, of which one that ends too soon says so first.
        let mut left = [predict::DC; 4];
        let modes: Vec<Modes> = (0..across)
            .map(|column| self.modes(column, &mut left))
            .collect();
        if self.modes.is_over {
            return None;
        }
        let mut left = Around::default();
        let mut work = predict::Work::begins(self.row);
        for (column, modes) in modes.iter().enumerate() {
            let mut blocks = [[0i32; 16]; 24];
            let factors = self.factors[modes.segment];
            let part = self.row & (self.parts.len() - 1);
            let part = &mut self.parts[part];
            let above = &mut self.around[column];
            let has_some = if modes.is_skipped {
                for around in [&mut *above, &mut left] {
                    let means = around.means && modes.whole.is_none();
                    *around = Around {
                        means,
                        ..Around::default()
                    };
                }
                false
            } else {
                let around = [above, &mut left];
                coefficients(
                    part,
                    &self.tokens,
                    &factors,
                    modes.whole.is_some(),
                    around,
                    &mut blocks,
                )
            };
            if part.is_over {
                return None;
            }
            let mut strength = self.strengths[modes.segment][usize::from(modes.whole.is_none())];
            if let Some(strength) = &mut strength {
                strength.is_inside = modes.whole.is_none() || has_some;
            }
            self.filters.push(strength);
            self.predict(column, modes, &blocks, &mut work);
        }
        Some(())
    }

    /// §8.1 "Mode Specification" and what stands before it.
    fn modes(&mut self, column: usize, left: &mut [u8; 4]) -> Modes {
        let from = &mut self.modes;
        let segment = self
            .segments
            .map
            .map_or(0, |[first, low, high]| match from.read(first) {
                false => usize::from(from.read(low)),
                true => 2 + usize::from(from.read(high)),
            });
        let is_skipped = self.skips.is_some_and(|chance| from.read(chance));
        let above: &mut [u8; 4] = self.above[4 * column..]
            .first_chunk_mut()
            .expect("four to each");
        let mut blocks = [0; 16];
        let whole = from.read(145).then(|| match from.read(156) {
            true if from.read(128) => predict::TRUE_MOTION,
            true => predict::LEFT,
            false if from.read(163) => predict::ABOVE,
            false => predict::DC,
        });
        if let Some(mode) = whole {
            (*above, *left) = ([mode; 4], [mode; 4]);
        } else {
            for (y, left) in left.iter_mut().enumerate() {
                for (x, above) in above.iter_mut().enumerate() {
                    let chances = &SUBBLOCK_MODES[usize::from(*above)][usize::from(*left)];
                    *left = subblock_mode(from, chances);
                    *above = *left;
                    blocks[4 * y + x] = *left;
                }
            }
        }
        let chroma = match () {
            () if !from.read(142) => predict::DC,
            () if !from.read(114) => predict::ABOVE,
            () if from.read(183) => predict::TRUE_MOTION,
            () => predict::LEFT,
        };
        Modes {
            segment,
            is_skipped,
            whole,
            blocks,
            chroma,
        }
    }

    /// §12 "Intraframe Prediction", with what is left of each block added.
    fn predict(
        &mut self,
        column: usize,
        modes: &Modes,
        blocks: &[[i32; 16]; 24],
        work: &mut predict::Work,
    ) {
        let across = self.size[0];
        let above = (self.row > 0).then(|| {
            let own = &self.below[column];
            // Above and to the right of the last there is the last sample again.
            let next = self
                .below
                .get(column + 1)
                .map_or([own.luma[15]; 4], |next| {
                    *next.luma.first_chunk().expect("sixteen are there")
                });
            (own.luma, next, own.chroma)
        });
        work.moves(column, above);
        let has = [column > 0, self.row > 0];
        match modes.whole {
            Some(mode) => {
                predict::whole(work, predict::LUMA, 16, mode, has);
                for (at, block) in blocks[..16].iter().enumerate() {
                    let at = predict::LUMA + at / 4 * 4 * SIDE + at % 4 * 4;
                    transform::add(block, &mut work.samples[at..]);
                }
            }
            None => {
                work.spreads_corner();
                for (at, mode) in modes.blocks.iter().enumerate() {
                    let block = &blocks[at];
                    let at = predict::LUMA + at / 4 * 4 * SIDE + at % 4 * 4;
                    predict::block(work, at, *mode);
                    transform::add(block, &mut work.samples[at..]);
                }
            }
        }
        for (plane, from) in predict::CHROMA.into_iter().enumerate() {
            predict::whole(work, from, 8, modes.chroma, has);
            for (at, block) in blocks[16 + 4 * plane..][..4].iter().enumerate() {
                let at = from + at / 2 * 4 * SIDE + at % 2 * 4;
                transform::add(block, &mut work.samples[at..]);
            }
        }
        let below = &mut self.below[column];
        let Planes { luma, chroma, .. } = &mut self.planes;
        let copy = |to: &mut [u8], side: usize, from: usize, last: &mut [u8]| {
            let to = to[(self.row * across * side + column) * side..].chunks_mut(across * side);
            for (y, to) in to.take(side).enumerate() {
                let from = &work.samples[from + y * SIDE..][..side];
                to[..side].copy_from_slice(from);
                last.copy_from_slice(from);
            }
        };
        copy(luma, 16, predict::LUMA, &mut below.luma);
        for plane in [0, 1] {
            copy(
                &mut chroma[plane],
                8,
                predict::CHROMA[plane],
                &mut below.chroma[plane],
            );
        }
    }
}

/// §9.5 "Token Partition and Partition Data Offsets".
fn parts(bytes: &Arc<[u8]>, of: Range<usize>, count: usize) -> Option<Vec<Bools>> {
    let sizes = of.start..of.start + 3 * (count - 1);
    let mut from = sizes.end;
    if from >= of.end {
        return None;
    }
    let (sizes, _) = bytes[sizes].as_chunks::<3>();
    let sizes = sizes
        .iter()
        .map(|[a, b, c]| u32::from_le_bytes([*a, *b, *c, 0]) as usize);
    let parts = sizes.chain([usize::MAX]).map(|size| {
        let to = from.saturating_add(size).min(of.end);
        let part = std::mem::replace(&mut from, to)..to;
        (part.start, Bools::new(bytes.clone(), part))
    });
    let parts: Vec<_> = parts.collect();
    let last = parts.last().expect("one at least").0;
    (last < of.end).then(|| parts.into_iter().map(|(_, part)| part).collect())
}

impl Segments {
    fn read(from: &mut Bools) -> Segments {
        let mut of = Segments {
            are_absolute: true,
            ..Segments::default()
        };
        of.is_used = from.read(128);
        if !of.is_used {
            return of;
        }
        let has_map = from.read(128);
        if from.read(128) {
            of.are_absolute = from.read(128);
            of.quantizers = [(); 4].map(|()| from.maybe(7).unwrap_or(0));
            of.strengths = [(); 4].map(|()| from.maybe(6).unwrap_or(0));
        }
        of.map = has_map.then(|| {
            [(); 3].map(|()| match from.read(128) {
                true => from.number(8) as u8,
                false => 255,
            })
        });
        of
    }

    fn factors(&self, from: &mut Bools) -> [Factors; 4] {
        let base = from.number(7);
        let [luma, means, more_means, chroma, more_chroma] =
            [(); 5].map(|()| from.maybe(4).unwrap_or(0));
        self.quantizers.map(|own| {
            let at = match self.is_used {
                true if self.are_absolute => own,
                true => own + base,
                false => base,
            };
            Factors {
                luma: [factor(&DC, at + luma, 127), factor(&AC, at, 127)],
                means: [
                    factor(&DC, at + means, 127) * 2,
                    (factor(&AC, at + more_means, 127) * 155 / 100).max(8),
                ],
                chroma: [
                    factor(&DC, at + chroma, 117),
                    factor(&AC, at + more_chroma, 127),
                ],
            }
        })
    }
}

/// §11.2 "Luma Modes": the tree of a block's mode.
fn subblock_mode(from: &mut Bools, chances: &[u8; 9]) -> u8 {
    match () {
        () if !from.read(chances[0]) => predict::DC,
        () if !from.read(chances[1]) => predict::TRUE_MOTION,
        () if !from.read(chances[2]) => predict::ABOVE,
        () if !from.read(chances[3]) => match () {
            () if !from.read(chances[4]) => predict::LEFT,
            () if !from.read(chances[5]) => predict::DOWN_RIGHT,
            () => predict::VERTICAL_RIGHT,
        },
        () if !from.read(chances[6]) => predict::DOWN_LEFT,
        () if !from.read(chances[7]) => predict::VERTICAL_LEFT,
        () if !from.read(chances[8]) => predict::HORIZONTAL_DOWN,
        () => predict::HORIZONTAL_UP,
    }
}

/// A value of more than one: §13.2.
fn large(from: &mut Bools, chances: &[u8; 11]) -> i32 {
    if !from.read(chances[3]) {
        return match from.read(chances[4]) {
            false => 2,
            true => 3 + i32::from(from.read(chances[5])),
        };
    }
    if !from.read(chances[6]) {
        return match from.read(chances[7]) {
            false => 5 + i32::from(from.read(159)),
            true => 7 + 2 * i32::from(from.read(165)) + i32::from(from.read(145)),
        };
    }
    let high = usize::from(from.read(chances[8]));
    let category = 2 * high + usize::from(from.read(chances[9 + high]));
    let of = CATEGORIES[category].iter();
    let more = of.fold(0, |all, chance| 2 * all + i32::from(from.read(*chance)));
    more + 3 + (8 << category)
}

/// §13 "DCT Coefficient Decoding": those of a block from the place `first` on, times their factors. Whether there is one.
fn block(
    from: &mut Bools,
    tokens: &[[[u8; 11]; 3]; 8],
    around: usize,
    factors: [i32; 2],
    first: usize,
    to: &mut [i32; 16],
) -> bool {
    let mut at = first;
    let mut chances = &tokens[BANDS[at]][around];
    while at < 16 {
        if !from.read(chances[0]) {
            return at > first;
        }
        while !from.read(chances[1]) {
            at += 1;
            if at == 16 {
                return true;
            }
            chances = &tokens[BANDS[at]][0];
        }
        let next = &tokens[BANDS[at + 1]];
        let value = if from.read(chances[2]) {
            let value = large(from, chances);
            chances = &next[2];
            value
        } else {
            chances = &next[1];
            1
        };
        let value = if from.read(128) { -value } else { value };
        // As libwebp has it, in sixteen bits.
        to[ZIGZAG[at]] = (value * factors[usize::from(at > 0)]) as i16 as i32;
        at += 1;
    }
    true
}

/// Those of a macroblock, luma before chroma. Whether there is any.
fn coefficients(
    from: &mut Bools,
    tokens: &Tokens,
    factors: &Factors,
    is_whole: bool,
    [above, left]: [&mut Around; 2],
    to: &mut [[i32; 16]; 24],
) -> bool {
    let mut has_some = false;
    let mut first = 0;
    if is_whole {
        // §14.2 "Inverse Transforms": the first coefficients of the sixteen blocks are a block of their own.
        let mut means = [0; 16];
        let around = usize::from(above.means) + usize::from(left.means);
        let is = block(from, &tokens[1], around, factors.means, 0, &mut means);
        (above.means, left.means) = (is, is);
        for (to, mean) in to.iter_mut().zip(transform::means(&means)) {
            to[0] = mean;
            has_some |= mean != 0;
        }
        first = 1;
    }
    let kind = if is_whole { 0 } else { 3 };
    for y in 0..4 {
        for x in 0..4 {
            let around = usize::from(above.luma[x]) + usize::from(left.luma[y]);
            let to = &mut to[4 * y + x];
            let is = block(from, &tokens[kind], around, factors.luma, first, to);
            (above.luma[x], left.luma[y]) = (is, is);
            has_some |= is;
        }
    }
    for plane in 0..2 {
        for y in 0..2 {
            for x in 0..2 {
                let (above, left) = (&mut above.chroma[plane][x], &mut left.chroma[plane][y]);
                let around = usize::from(*above) + usize::from(*left);
                let to = &mut to[16 + 4 * plane + 2 * y + x];
                let is = block(from, &tokens[2], around, factors.chroma, 0, to);
                (*above, *left) = (is, is);
                has_some |= is;
            }
        }
    }
    has_some
}
