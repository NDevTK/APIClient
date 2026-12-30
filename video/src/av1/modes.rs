//! What a block says before its coefficients, but for what a block has that is made from others (AV1 §5.11.7 "Intra frame mode info syntax" to §5.11.17 "Block TX size syntax").

use super::blocks::{Block, Restored};
use super::header::{Restoration, RestorationKind};
use super::intra;
use super::palette::Palettes;
use super::size::{Size, TX_4X4};
use super::symbols::Symbols;
use super::tile::{Reading, Tile};

impl Reading<'_> {
    /// intra_frame_mode_info, and the block's palettes.
    pub fn intra_frame_modes(&mut self, block: &mut Block) -> Option<Palettes> {
        let is_before_skip = self.header.segmentation.is_before_skip;
        if is_before_skip {
            self.segment(block);
        }
        self.skip(block);
        if !is_before_skip {
            self.segment(block);
        }
        self.lossless_and_deltas(block);
        let Tile { symbols, cdfs, .. } = &mut *self.tile;
        if self.header.intrabc && symbols.flag(&mut cdfs.intrabc) {
            (block.is_inter, block.is_copied) = (true, true);
            // BILINEAR.
            block.filters = [3; 2];
            self.copied_from(block)?;
            return Some(Palettes::default());
        }
        /// Intra_Mode_Context.
        const CONTEXTS: [usize; 13] = [0, 1, 2, 3, 4, 4, 4, 4, 3, 0, 1, 2, 0];
        let context = |of: Option<&Block>| CONTEXTS[of.map_or(0, |of| usize::from(of.modes[0]))];
        let above = context(self.above(block));
        let left = context(self.left(block));
        let Tile { symbols, cdfs, .. } = &mut *self.tile;
        let mode = symbols.symbol(&mut cdfs.y_mode[above][left]);
        self.intra_modes(block, mode as u8)
    }

    /// read_skip.
    pub fn skip(&mut self, block: &mut Block) {
        let segmentation = &self.header.segmentation;
        if segmentation.is_before_skip && segmentation.skips(block.segment.into()) {
            block.skips = true;
            return;
        }
        let skips = |of: Option<&Block>| usize::from(of.is_some_and(|of| of.skips));
        let context = skips(self.above(block)) + skips(self.left(block));
        let Tile { symbols, cdfs, .. } = &mut *self.tile;
        block.skips = symbols.flag(&mut cdfs.skip[context]);
    }

    /// Lossless, read_cdef, read_delta_qindex and read_delta_lf.
    pub fn lossless_and_deltas(&mut self, block: &mut Block) {
        block.is_lossless = self.header.lossless[usize::from(block.segment)];
        self.cdef(block);
        self.quantizer_and_filter_deltas(block);
        self.tile.reads_deltas = false;
    }

    /// What is behind the mode of luma of a block that is predicted from itself.
    pub fn intra_modes(&mut self, block: &mut Block, mode: u8) -> Option<Palettes> {
        let mut palettes = Palettes::default();
        block.modes[0] = mode;
        let Tile { symbols, cdfs, .. } = &mut *self.tile;
        let mode = usize::from(mode);
        if block.size.is_8x8_or_more() && intra::is_directional(mode as u8) {
            block.angles[0] = symbols.symbol(&mut cdfs.angle_delta[mode - 1]) as i8 - 3;
        }
        if block.has_chroma {
            let subsampled = block.size.subsampled(self.sequence.color.subsampling)?;
            let can_be_from_luma = match block.is_lossless {
                true => subsampled == TX_4X4,
                false => block.size.long() <= 3,
            };
            let uv_mode = match can_be_from_luma {
                true => symbols.symbol(&mut cdfs.uv_mode_or_from_luma[mode]),
                false => symbols.symbol(&mut cdfs.uv_mode[mode]),
            } as u8;
            block.modes[1] = uv_mode;
            if uv_mode == intra::FROM_LUMA {
                // cfl_alpha_signs: of each plane 0 for none, 1 for below zero and 2 for above it.
                let signs = symbols.symbol(&mut cdfs.cfl_signs) + 1;
                let signs = [signs / 3, signs % 3];
                for plane in 0..2 {
                    if signs[plane] > 0 {
                        let context = (signs[plane] - 1) * 3 + signs[1 - plane];
                        let alpha = symbols.symbol(&mut cdfs.cfl_alpha[context]) as i8 + 1;
                        block.alphas[plane] = if signs[plane] == 1 { -alpha } else { alpha };
                    }
                }
            } else if block.size.is_8x8_or_more() && intra::is_directional(uv_mode) {
                let cdf = &mut cdfs.angle_delta[usize::from(uv_mode) - 1];
                block.angles[1] = symbols.symbol(cdf) as i8 - 3;
            }
        }
        if self.header.screen_content_tools && block.size.is_8x8_or_more() && block.size.long() <= 4
        {
            self.palettes(block, &mut palettes);
        }
        let Tile { symbols, cdfs, .. } = &mut *self.tile;
        if self.sequence.filter_intra
            && mode == 0
            && palettes.sizes[0] == 0
            && block.size.long() <= 3
            && symbols.flag(&mut cdfs.filter_intra[block.size.block_number()])
        {
            block.filter = Some(symbols.symbol(&mut cdfs.filter_intra_mode) as u8);
        }
        Some(palettes)
    }

    /// intra_segment_id.
    fn segment(&mut self, block: &mut Block) {
        if self.header.segmentation.is_enabled {
            self.reads_segment(block);
        }
    }

    /// read_segment_id.
    pub fn reads_segment(&mut self, block: &mut Block) {
        let segmentation = &self.header.segmentation;
        let [row, column] = block.at();
        let at = |up: usize, left: usize| {
            let is_there = (up == 0 || block.has_above[0]) && (left == 0 || block.has_left[0]);
            is_there.then(|| usize::from(self.blocks.at(row - up, column - left).segment))
        };
        let (corner, above, left) = (at(1, 1), at(1, 0), at(0, 1));
        let predicted = match (above, left) {
            (None, left) => left.unwrap_or(0),
            (Some(above), None) => above,
            (Some(above), Some(left)) => {
                if corner == Some(above) {
                    above
                } else {
                    left
                }
            }
        };
        if block.skips {
            block.segment = predicted as u8;
            return;
        }
        let context = match corner {
            None => 0,
            Some(_) if corner == above && corner == left => 2,
            Some(_) if corner == above || corner == left || above == left => 1,
            Some(_) => 0,
        };
        let count = segmentation.last + 1;
        let read = self
            .tile
            .symbols
            .symbol(&mut self.tile.cdfs.segment[context]);
        let segment = nearest(read, predicted, count);
        block.segment = if segment < count { segment as u8 } else { 0 };
    }

    /// read_cdef.
    fn cdef(&mut self, block: &Block) {
        let Some(cdef) = &self.header.cdef else {
            return;
        };
        let across = self.blocks.cdef_across;
        let [row, column] = block.at().map(|at| at / 16);
        if block.skips || self.blocks.cdef[row * across + column].is_some() {
            return;
        }
        let which = self.tile.symbols.literal(cdef.bits) as u8;
        let [w, h] = block.size.units().map(|side| side.div_ceil(16));
        let rows = self.blocks.cdef.chunks_mut(across).skip(row).take(h);
        for row in rows {
            row.iter_mut()
                .skip(column)
                .take(w)
                .for_each(|to| *to = Some(which));
        }
    }

    /// read_delta_qindex and read_delta_lf.
    fn quantizer_and_filter_deltas(&mut self, block: &Block) {
        let largest = if self.sequence.is_large { 5 } else { 4 };
        let is_whole = block.size == Size::new(largest, largest);
        if !self.tile.reads_deltas || is_whole && block.skips {
            return;
        }
        let Tile {
            symbols,
            cdfs,
            quantizer,
            delta_lf,
            ..
        } = &mut *self.tile;
        let delta = |symbols: &mut Symbols, cdf: &mut [u16; 4]| {
            let mut size = symbols.symbol(cdf) as i32;
            if size == 3 {
                let bits = symbols.literal(3) + 1;
                size = symbols.literal(bits) as i32 + (1 << bits) + 1;
            }
            if size > 0 && symbols.bit() {
                -size
            } else {
                size
            }
        };
        if let Some(shift) = self.header.delta_q {
            let delta = delta(symbols, &mut cdfs.delta_q);
            if delta != 0 {
                *quantizer = (*quantizer + (delta << shift)).clamp(1, 255);
            }
        }
        if let Some(shift) = self.header.delta_lf {
            let (count, first) = match (self.header.delta_lf_multi, self.sequence.color.is_mono) {
                (false, _) => (1, 0),
                (true, true) => (2, 1),
                (true, false) => (4, 1),
            };
            for i in 0..count {
                let delta = delta(symbols, &mut cdfs.delta_lf[first + i]);
                let to = &mut delta_lf[i];
                *to = (i32::from(*to) + (delta << shift)).clamp(-63, 63) as i8;
            }
        }
    }

    /// read_block_tx_size.
    pub fn transform_sizes(&mut self, block: &mut Block) {
        let largest = block.size.largest_transform();
        let at = block.at();
        if block.is_lossless {
            block.tx = TX_4X4;
        } else if !self.header.tx_mode_select
            || block.size.is_4x4()
            || block.is_inter && block.skips
        {
            block.tx = largest;
        } else if block.is_inter {
            let [w, h] = largest.units();
            let [across, down] = block.size.units();
            for row in (at[0]..at[0] + down).step_by(h) {
                for column in (at[1]..at[1] + across).step_by(w) {
                    self.variable_transform(block, [row, column], largest, 0);
                }
            }
            return;
        } else {
            let [w, h] = largest.units();
            let above = match self.above(block) {
                Some(of) if of.is_inter => of.size.units()[0],
                Some(_) => self.transform_above(block, at[0], at[1]),
                None => 0,
            };
            let left = match self.left(block) {
                Some(of) if of.is_inter => of.size.units()[1],
                Some(_) => self.transform_left(block, at[0], at[1]),
                None => 0,
            };
            let context = usize::from(above >= w) + usize::from(left >= h);
            let Tile { symbols, cdfs, .. } = &mut *self.tile;
            let depth = match largest.long() {
                1 => symbols.symbol(&mut cdfs.tx_8[context]),
                deep => symbols.symbol(&mut cdfs.tx[usize::from(deep) - 2][context]),
            };
            block.tx = (0..depth).fold(largest, |size, _| size.split());
        }
        self.blocks.sets_transform(at, block.size, block.tx);
    }

    /// read_var_tx_size.
    fn variable_transform(
        &mut self,
        block: &mut Block,
        [row, column]: [usize; 2],
        size: Size,
        depth: u32,
    ) {
        if row >= self.blocks.down || column >= self.blocks.across {
            return;
        }
        let mut is_split = false;
        if !size.is_4x4() && depth < 2 {
            let [w, h] = size.units();
            let above = self.transform_above(block, row, column) < w;
            let left = self.transform_left(block, row, column) < h;
            let largest = block.size.long().min(4);
            let context = usize::from(size.long() != largest) * 3
                + usize::from(4 - largest) * 6
                + usize::from(above)
                + usize::from(left);
            let cdf = &mut self.tile.cdfs.txfm_split[context];
            is_split = self.tile.symbols.flag(cdf);
        }
        if !is_split {
            block.tx = size;
            self.blocks.sets_transform([row, column], size, size);
            return;
        }
        let part = size.split();
        let ([w, h], [across, down]) = (part.units(), size.units());
        for y in (0..down).step_by(h) {
            for x in (0..across).step_by(w) {
                self.variable_transform(block, [row + y, column + x], part, depth + 1);
            }
        }
    }

    /// get_above_tx_width, in units of four samples.
    fn transform_above(&self, block: &Block, row: usize, column: usize) -> usize {
        if row == usize::from(block.row) {
            if !block.has_above[0] {
                return 16;
            }
            let of = self.blocks.at(row - 1, column);
            if of.skips && of.is_inter {
                return of.size.units()[0];
            }
        }
        self.blocks.transform_size(row - 1, column).units()[0]
    }

    /// get_left_tx_height.
    fn transform_left(&self, block: &Block, row: usize, column: usize) -> usize {
        if column == usize::from(block.column) {
            if !block.has_left[0] {
                return 16;
            }
            let of = self.blocks.at(row, column - 1);
            if of.skips && of.is_inter {
                return of.size.units()[1];
            }
        }
        self.blocks.transform_size(row, column - 1).units()[1]
    }

    /// The blocks above and beside a block's first unit, where the tile has them.
    pub fn above(&self, block: &Block) -> Option<&Block> {
        let [row, column] = block.at();
        block.has_above[0].then(|| self.blocks.at(row - 1, column))
    }

    pub fn left(&self, block: &Block) -> Option<&Block> {
        let [row, column] = block.at();
        block.has_left[0].then(|| self.blocks.at(row, column - 1))
    }

    /// read_lr, of the superblock at a place.
    pub fn read_restoration(&mut self, row: usize, column: usize, side: usize) {
        for plane in 0..if self.sequence.color.is_mono { 1 } else { 3 } {
            let Some(Restoration { kind, unit }) = self.header.restoration[plane] else {
                continue;
            };
            let [x, y] = self.subsampling(plane);
            let [across, down] = self.blocks.restored_across[plane];
            let first = |at: usize, by: usize, size: usize| (at * by).div_ceil(size);
            // An upscaled frame's units are of its samples as they will be.
            let (by, size) = match self.header.superres_denominator {
                8 => (4 >> x, unit),
                denominator => ((4 >> x) * denominator, unit * 8),
            };
            let rows = first(row, 4 >> y, unit)..first(row + side, 4 >> y, unit).min(down);
            for row in rows {
                for column in first(column, by, size)..first(column + side, by, size).min(across) {
                    self.blocks.restored[plane][row * across + column] = self.restored(plane, kind);
                }
            }
        }
    }

    /// read_lr_unit.
    fn restored(&mut self, plane: usize, kind: RestorationKind) -> Restored {
        let Tile {
            symbols,
            cdfs,
            wiener,
            self_guided,
            ..
        } = &mut *self.tile;
        let of = match kind {
            RestorationKind::Wiener => usize::from(symbols.flag(&mut cdfs.wiener)),
            RestorationKind::SelfGuided => 2 * usize::from(symbols.flag(&mut cdfs.self_guided)),
            RestorationKind::Switchable => symbols.symbol(&mut cdfs.restoration),
        };
        match of {
            0 => Restored::Not,
            1 => {
                /// Wiener_Taps_Min, Wiener_Taps_Max and Wiener_Taps_K.
                const TAPS: [(i32, i32, u32); 3] = [(-5, 10, 1), (-23, 8, 2), (-17, 46, 3)];
                let mut coefficients = [[0; 3]; 2];
                for (to, last) in coefficients.iter_mut().zip(&mut wiener[plane]) {
                    for i in usize::from(plane > 0)..3 {
                        let (least, most, k) = TAPS[i];
                        last[i] = near(symbols, least, most, k, last[i]);
                        to[i] = last[i];
                    }
                }
                Restored::Wiener(coefficients)
            }
            _ => {
                let set = symbols.literal(4) as u8;
                let last = &mut self_guided[plane];
                last[0] = match set {
                    10..14 => 0,
                    _ => near(symbols, -96, 31, 4, last[0]),
                };
                last[1] = match set {
                    14.. => (128 - i32::from(last[0])).clamp(-32, 95) as i8,
                    _ => near(symbols, -32, 95, 4, last[1]),
                };
                Restored::SelfGuided {
                    set,
                    weights: *last,
                }
            }
        }
    }
}

/// neg_deinterleave: a number that is small where the value is near `to`.
fn nearest(read: usize, to: usize, count: usize) -> usize {
    let around = |read: usize| match read & 1 {
        1 => to + read.div_ceil(2),
        _ => to - read / 2,
    };
    if to == 0 {
        read
    } else if to >= count - 1 {
        (count - 1).wrapping_sub(read)
    } else if 2 * to < count {
        if read <= 2 * to { around(read) } else { read }
    } else if read <= 2 * (count - to - 1) {
        around(read)
    } else {
        (count - 1).wrapping_sub(read)
    }
}

/// decode_signed_subexp_with_ref_bool: a value from `least` to `most`, by how far it is from the `last` one.
fn near(symbols: &mut Symbols, least: i32, most: i32, k: u32, last: i8) -> i8 {
    let count = (most + 1 - least) as u32;
    let last = (i32::from(last) - least) as u32;
    // decode_subexp_bool.
    let (mut i, mut from) = (0, 0);
    let value = loop {
        let bits = if i > 0 { k + i - 1 } else { k };
        let part = 1 << bits;
        if count <= from + 3 * part {
            break from + symbols.ns(count - from);
        }
        if !symbols.bit() {
            break from + symbols.literal(bits);
        }
        i += 1;
        from += part;
    };
    // inverse_recenter.
    let around = |to: u32| match value {
        v if v > 2 * to => v,
        v if v & 1 == 1 => to - v.div_ceil(2),
        v => to + v / 2,
    };
    let value = match last * 2 <= count {
        true => around(last),
        false => count - 1 - around(count - 1 - last),
    };
    (value as i32 + least) as i8
}
