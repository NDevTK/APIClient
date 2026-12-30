//! What a block of a frame says that is made from others (AV1 §5.11.18 "Inter frame mode info syntax" to §5.11.30 "Get mode function").

use super::blocks::{Block, GLOBAL, Mix, Moves, NEAR, NEAREST, NEW, NOBODY, OF_PAIRS, PAIRS};
use super::header::{ALTERNATE, ALTERNATE2, BACKWARD, GOLDEN, INTRA, KEPT, LAST, LAST2, LAST3};
use super::palette::Palettes;
use super::tile::{Reading, Tile};
use super::warp;

/// The frames that the blocks above and beside one are made from: AboveRefFrame and LeftRefFrame, or none where the tile has no such block.
struct Around {
    above: Option<[i8; 2]>,
    left: Option<[i8; 2]>,
    /// count_refs, by the names of the frames.
    counts: [u8; KEPT],
}

fn is_intra(of: [i8; 2]) -> bool {
    of[0] <= INTRA
}

fn is_single(of: [i8; 2]) -> bool {
    of[1] <= INTRA
}

/// check_backward.
fn is_backward(name: i8) -> bool {
    name >= BACKWARD
}

impl Around {
    fn of(above: Option<&Block>, left: Option<&Block>) -> Around {
        let [above, left] = [above, left].map(|of| of.map(|of| of.references));
        let mut counts = [0; KEPT];
        for name in [above, left].into_iter().flatten().flatten() {
            if name >= INTRA {
                counts[name as usize] += 1;
            }
        }
        Around {
            above,
            left,
            counts,
        }
    }

    /// ref_count_ctx: which of two kinds of frames is there more often.
    fn more(&self, one: &[i8], other: &[i8]) -> usize {
        let count = |of: &[i8]| -> u8 { of.iter().map(|name| self.counts[*name as usize]).sum() };
        match count(one).cmp(&count(other)) {
            std::cmp::Ordering::Less => 0,
            std::cmp::Ordering::Equal => 1,
            std::cmp::Ordering::Greater => 2,
        }
    }

    fn is_inter_context(&self) -> usize {
        match (self.above.map(is_intra), self.left.map(is_intra)) {
            (Some(true), Some(true)) => 3,
            (Some(above), Some(left)) => usize::from(above || left),
            (Some(one), None) | (None, Some(one)) => 2 * usize::from(one),
            (None, None) => 0,
        }
    }

    /// That of comp_mode.
    fn pair_context(&self) -> usize {
        let one = |of: [i8; 2]| usize::from(is_backward(of[0]));
        match (self.above, self.left) {
            (Some(above), Some(left)) => match (is_single(above), is_single(left)) {
                (true, true) => one(above) ^ one(left),
                (true, false) => 2 + usize::from(is_backward(above[0]) || is_intra(above)),
                (false, true) => 2 + usize::from(is_backward(left[0]) || is_intra(left)),
                (false, false) => 4,
            },
            (Some(of), None) | (None, Some(of)) => match is_single(of) {
                true => one(of),
                false => 3,
            },
            (None, None) => 1,
        }
    }

    /// That of comp_ref_type.
    fn pair_kind_context(&self) -> usize {
        let is_same = |a: i8, b: i8| is_backward(a) == is_backward(b);
        let is_pair = |of: Option<[i8; 2]>| of.is_some_and(|of| !is_intra(of) && !is_single(of));
        let is_one_way =
            |of: Option<[i8; 2]>| is_pair(of) && of.is_some_and(|[a, b]| is_same(a, b));
        let pairs = [is_pair(self.above), is_pair(self.left)];
        let one_way = [is_one_way(self.above), is_one_way(self.left)];
        match (self.above, self.left) {
            (Some(above), Some(left)) if !is_intra(above) && !is_intra(left) => {
                let same = usize::from(is_same(above[0], left[0]));
                match (pairs, one_way) {
                    ([false, false], _) => 1 + 2 * same,
                    ([false, true], [_, is]) | ([true, false], [is, _]) => match is {
                        true => 3 + same,
                        false => 1,
                    },
                    (_, [false, false]) => 0,
                    (_, [true, true]) => {
                        3 + usize::from((above[0] == BACKWARD) == (left[0] == BACKWARD))
                    }
                    _ => 2,
                }
            }
            (Some(_), Some(_)) => match pairs {
                [true, _] => 1 + 2 * usize::from(one_way[0]),
                [_, true] => 1 + 2 * usize::from(one_way[1]),
                _ => 2,
            },
            _ if pairs[0] => 4 * usize::from(one_way[0]),
            _ if pairs[1] => 4 * usize::from(one_way[1]),
            _ => 2,
        }
    }
}

/// Wedge_Bits, whether it is not 0: a block of this size can be parted by a wedge.
pub fn has_wedges(number: usize) -> bool {
    matches!(number, 3..=9 | 18 | 19)
}

impl Reading<'_> {
    /// inter_frame_mode_info, and the palettes of a block that is predicted from itself all the same.
    pub fn inter_frame_modes(&mut self, block: &mut Block) -> Option<Palettes> {
        self.inter_segment(block, true);
        self.skip_mode(block);
        if block.is_skip_mode {
            block.skips = true;
        } else {
            self.skip(block);
        }
        if !self.header.segmentation.is_before_skip {
            self.inter_segment(block, false);
        }
        self.lossless_and_deltas(block);
        let around = Around::of(self.above(block), self.left(block));
        block.is_inter = self.is_inter(block, &around);
        if block.is_inter {
            self.inter_block_modes(block, &around)?;
            return Some(Palettes::default());
        }
        let Tile { symbols, cdfs, .. } = &mut *self.tile;
        // Size_Group.
        let group = usize::from(block.size.short().min(3));
        let mode = symbols.symbol(&mut cdfs.inter.y_mode[group]);
        self.intra_modes(block, mode as u8)
    }

    /// inter_segment_id.
    fn inter_segment(&mut self, block: &mut Block, is_before_skip: bool) {
        let segmentation = &self.header.segmentation;
        if !segmentation.is_enabled {
            return;
        }
        if !segmentation.has_map {
            block.segment = self.segment_before(block);
            return;
        }
        if is_before_skip && !segmentation.is_before_skip {
            return;
        }
        let [row, column] = block.at();
        let [across, down] = block.size.units();
        let (row, column) = (row & 31, column - self.tile.columns.start);
        let is_skipped = !is_before_skip && block.skips;
        let mut is_predicted = false;
        if !is_skipped && segmentation.is_predicted {
            let context = usize::from(self.tile.predicted_beside[row])
                + usize::from(self.tile.predicted_above[column]);
            let Tile { symbols, cdfs, .. } = &mut *self.tile;
            is_predicted = symbols.flag(&mut cdfs.inter.segment_predicted[context]);
        }
        match is_predicted {
            true => block.segment = self.segment_before(block),
            false => self.reads_segment(block),
        }
        if is_skipped || self.header.segmentation.is_predicted {
            self.tile.predicted_above[column..column + across].fill(is_predicted);
            self.tile.predicted_beside[row..row + down].fill(is_predicted);
        }
    }

    /// get_segment_id.
    fn segment_before(&self, block: &Block) -> u8 {
        let Some(segments) = self.segments else {
            return 0;
        };
        let [row, column] = block.at();
        let [across, down] = block.size.units();
        let across = across.min(self.blocks.across - column);
        let rows = segments.chunks_exact(self.blocks.across).skip(row);
        let all = rows.take(down).flat_map(|row| &row[column..][..across]);
        all.fold(7, |least, of| least.min(*of))
    }

    /// read_skip_mode.
    fn skip_mode(&mut self, block: &mut Block) {
        let segmentation = &self.header.segmentation;
        let segment = usize::from(block.segment);
        if self.header.skip_mode.is_none()
            || block.size.short() < 1
            || segmentation.skips(segment)
            || segmentation.reference(segment).is_some()
            || segmentation.is_global(segment)
        {
            return;
        }
        let is_one = |of: Option<&Block>| usize::from(of.is_some_and(|of| of.is_skip_mode));
        let context = is_one(self.above(block)) + is_one(self.left(block));
        let Tile { symbols, cdfs, .. } = &mut *self.tile;
        block.is_skip_mode = symbols.flag(&mut cdfs.inter.skip_mode[context]);
    }

    /// read_is_inter.
    fn is_inter(&mut self, block: &Block, around: &Around) -> bool {
        let segmentation = &self.header.segmentation;
        let segment = usize::from(block.segment);
        if block.is_skip_mode {
            return true;
        }
        if let Some(name) = segmentation.reference(segment) {
            return name != INTRA;
        }
        if segmentation.is_global(segment) {
            return true;
        }
        let Tile { symbols, cdfs, .. } = &mut *self.tile;
        symbols.flag(&mut cdfs.inter.is_inter[around.is_inter_context()])
    }

    /// inter_block_mode_info.
    fn inter_block_modes(&mut self, block: &mut Block, around: &Around) -> Option<()> {
        block.references = self.references(block, around);
        let is_pair = block.is_pair();
        let stack = self.stack(block);
        let segmentation = &self.header.segmentation;
        let segment = usize::from(block.segment);
        let is_fixed = segmentation.skips(segment) || segmentation.is_global(segment);
        let Tile { symbols, cdfs, .. } = &mut *self.tile;
        let cdfs = &mut cdfs.inter;
        let mode = if block.is_skip_mode {
            PAIRS
        } else if is_fixed {
            GLOBAL
        } else if is_pair {
            /// Compound_Mode_Ctx_Map.
            const CONTEXTS: [[usize; 5]; 3] = [[0, 1, 1, 1, 1], [1, 2, 3, 4, 4], [4, 4, 5, 6, 7]];
            let context = CONTEXTS[stack.near_context >> 1][stack.new_context.min(4)];
            PAIRS + symbols.symbol(&mut cdfs.pair_mode[context]) as u8
        } else if !symbols.flag(&mut cdfs.new_mv[stack.new_context]) {
            NEW
        } else if !symbols.flag(&mut cdfs.zero_mv[stack.zero_context]) {
            GLOBAL
        } else if !symbols.flag(&mut cdfs.ref_mv[stack.near_context]) {
            NEAREST
        } else {
            NEAR
        };
        block.modes[0] = mode;
        let has = |what: u8| match mode {
            PAIRS.. => OF_PAIRS[usize::from(mode - PAIRS)].contains(&what),
            _ => mode == what,
        };
        // RefMvIdx.
        let (mut place, mut tries) = (0, 0..0);
        if has(NEAR) {
            (place, tries) = (1, 1..3);
        } else if mode == NEW || mode == PAIRS + 7 {
            tries = 0..2;
        }
        for i in tries {
            if stack.count > i + 1 {
                let context = usize::from(stack.drl_contexts[i]);
                if !symbols.flag(&mut cdfs.drl[context]) {
                    place = i;
                    break;
                }
                place = i + 1;
            }
        }
        self.vectors(block, &stack, place)?;
        self.with_intra(block);
        self.moves(block);
        self.mix(block, around);
        self.filters(block);
        Some(())
    }

    /// read_ref_frames.
    fn references(&mut self, block: &Block, around: &Around) -> [i8; 2] {
        let segmentation = &self.header.segmentation;
        let segment = usize::from(block.segment);
        if let (true, Some(names)) = (block.is_skip_mode, self.header.skip_mode) {
            return names;
        }
        if let Some(name) = segmentation.reference(segment) {
            return [name, NOBODY];
        }
        if segmentation.skips(segment) || segmentation.is_global(segment) {
            return [LAST, NOBODY];
        }
        let Tile { symbols, cdfs, .. } = &mut *self.tile;
        let cdfs = &mut cdfs.inter;
        // The frames that two of the symbols are about, which are the same for one and for two.
        let first = around.more(&[LAST, LAST2], &[LAST3, GOLDEN]);
        let of_first = around.more(&[LAST], &[LAST2]);
        let of_second = around.more(&[LAST3], &[GOLDEN]);
        let last = around.more(&[BACKWARD, ALTERNATE2], &[ALTERNATE]);
        let of_last = around.more(&[BACKWARD], &[ALTERNATE2]);
        let way = around.more(
            &[LAST, LAST2, LAST3, GOLDEN],
            &[BACKWARD, ALTERNATE2, ALTERNATE],
        );
        let can_be_pair = self.header.has_pairs && block.size.short() >= 1;
        if can_be_pair && symbols.flag(&mut cdfs.is_pair[around.pair_context()]) {
            let is_two_ways = symbols.flag(&mut cdfs.pair_kind[around.pair_kind_context()]);
            if !is_two_ways {
                if symbols.flag(&mut cdfs.pair_one_way[way][0]) {
                    return [BACKWARD, ALTERNATE];
                }
                let second = around.more(&[LAST2], &[LAST3, GOLDEN]);
                if !symbols.flag(&mut cdfs.pair_one_way[second][1]) {
                    return [LAST, LAST2];
                }
                return match symbols.flag(&mut cdfs.pair_one_way[of_second][2]) {
                    true => [LAST, GOLDEN],
                    false => [LAST, LAST3],
                };
            }
            let of = &mut cdfs.pair_forward;
            let forward = match symbols.flag(&mut of[first][0]) {
                false if symbols.flag(&mut of[of_first][1]) => LAST2,
                false => LAST,
                true if symbols.flag(&mut of[of_second][2]) => GOLDEN,
                true => LAST3,
            };
            let of = &mut cdfs.pair_backward;
            let backward = match symbols.flag(&mut of[last][0]) {
                true => ALTERNATE,
                false if symbols.flag(&mut of[of_last][1]) => ALTERNATE2,
                false => BACKWARD,
            };
            return [forward, backward];
        }
        let of = &mut cdfs.single;
        let name = if symbols.flag(&mut of[way][0]) {
            match symbols.flag(&mut of[last][1]) {
                true => ALTERNATE,
                false if symbols.flag(&mut of[of_last][5]) => ALTERNATE2,
                false => BACKWARD,
            }
        } else {
            match symbols.flag(&mut of[first][2]) {
                true if symbols.flag(&mut of[of_second][4]) => GOLDEN,
                true => LAST3,
                false if symbols.flag(&mut of[of_first][3]) => LAST2,
                false => LAST,
            }
        };
        [name, NOBODY]
    }

    /// read_interintra_mode.
    fn with_intra(&mut self, block: &mut Block) {
        let number = block.size.block_number();
        if block.is_skip_mode
            || !self.sequence.mixes_intra
            || block.is_pair()
            || !(3..=9).contains(&number)
        {
            return;
        }
        let Tile { symbols, cdfs, .. } = &mut *self.tile;
        let cdfs = &mut cdfs.inter;
        let context = usize::from(block.size.short().min(3)) - 1;
        if !symbols.flag(&mut cdfs.with_intra[context]) {
            return;
        }
        let mode = symbols.symbol(&mut cdfs.intra_mode[context]) as u8;
        block.references[1] = INTRA;
        let wedge = symbols
            .flag(&mut cdfs.intra_wedge[number])
            .then(|| symbols.symbol(&mut cdfs.wedge[number]) as u8);
        block.mix = Mix::Intra { mode, wedge };
    }

    /// is_scaled: whether a frame is of another size than this one.
    fn is_scaled(&self, name: i8) -> bool {
        self.scaled[name as usize]
    }

    /// read_motion_mode.
    fn moves(&mut self, block: &mut Block) {
        let header = self.header;
        let is_warped = header.known.motions[block.references[0] as usize].is_warp();
        if block.is_skip_mode
            || !header.motion_modes
            || block.size.short() < 1
            || !header.whole_vectors && block.is_global() && is_warped
            || block.references[1] != NOBODY
            || !self.has_others_beside(block)
        {
            return;
        }
        let samples = self.warp_samples(block);
        let can_not = header.whole_vectors
            || samples.is_empty()
            || !header.warps
            || self.is_scaled(block.references[0]);
        let number = block.size.block_number();
        let Tile { symbols, cdfs, .. } = &mut *self.tile;
        let cdfs = &mut cdfs.inter;
        let which = match can_not {
            true => usize::from(symbols.flag(&mut cdfs.obmc[number])),
            false => symbols.symbol(&mut cdfs.moves[number]),
        };
        block.moves = match which {
            0 => Moves::Simple,
            1 => Moves::Overlapped,
            _ => Moves::Warped(warp::local(block, &samples).map(|of| {
                self.blocks.warps.push(of);
                self.blocks.warps.len() as u32 - 1
            })),
        };
    }

    /// read_compound_type.
    fn mix(&mut self, block: &mut Block, around: &Around) {
        block.is_even = true;
        if block.is_skip_mode || !block.is_pair() {
            return;
        }
        // Those of comp_group_idx and compound_idx: what the blocks of pairs around it say, or that of one frame it is the last one.
        let beside = [
            (around.above, self.above(block)),
            (around.left, self.left(block)),
        ];
        let sum = |own: fn(&Block) -> bool, alternate: usize| -> usize {
            let one = |(names, of): (Option<[i8; 2]>, Option<&Block>)| match (names, of) {
                (Some(names), Some(of)) if !is_single(names) => usize::from(own(of)),
                (Some([ALTERNATE, _]), _) => alternate,
                _ => 0,
            };
            beside.into_iter().map(one).sum()
        };
        let masked_context = sum(|of| of.is_masked, 3).min(5);
        let known = &self.header.known;
        let [forward, backward] = block.references.map(|name| {
            let hint = known.order_hints[name as usize];
            self.sequence.apart(hint, known.order_hint).abs()
        });
        let even_context = sum(|of| of.is_even, 1) + if forward == backward { 3 } else { 0 };
        let Tile { symbols, cdfs, .. } = &mut *self.tile;
        let cdfs = &mut cdfs.inter;
        if self.sequence.masks {
            block.is_masked = symbols.flag(&mut cdfs.is_masked[masked_context]);
        }
        if !block.is_masked {
            if self.sequence.distance_weights {
                block.is_even = symbols.flag(&mut cdfs.is_even[even_context]);
                if !block.is_even {
                    block.mix = Mix::Distance;
                }
            }
            return;
        }
        let number = block.size.block_number();
        let is_wedge = has_wedges(number) && !symbols.flag(&mut cdfs.compound_type[number]);
        block.mix = match is_wedge {
            true => Mix::Wedge {
                which: symbols.symbol(&mut cdfs.wedge[number]) as u8,
                is_turned: symbols.bit(),
            },
            false => Mix::Difference {
                is_turned: symbols.bit(),
            },
        };
    }

    /// The end of inter_block_mode_info: interp_filter.
    fn filters(&mut self, block: &mut Block) {
        if let Some(filter) = self.header.filter {
            block.filters = [filter; 2];
            return;
        }
        // needs_interp_filter.
        let is_step = |list: usize| {
            let name = block.references[list];
            name > INTRA && self.header.known.motions[name as usize].kind == 1
        };
        let needs_one = match block.moves {
            _ if block.is_skip_mode => false,
            Moves::Warped(_) => false,
            _ if block.size.short() >= 1 && block.is_global() => {
                is_step(0) || block.is_pair() && is_step(1)
            }
            _ => true,
        };
        if !needs_one {
            return;
        }
        let name = block.references[0];
        for way in 0..1 + usize::from(self.sequence.dual_filter) {
            let own = |of: Option<&Block>| {
                of.filter(|of| of.references.contains(&name))
                    .map(|of| usize::from(of.filters[way]))
            };
            let kind = match (own(self.left(block)), own(self.above(block))) {
                (Some(left), Some(above)) if left == above => left,
                (Some(one), None) | (None, Some(one)) => one,
                _ => 3,
            };
            let context = (way * 2 + usize::from(block.is_pair())) * 4 + kind;
            let Tile { symbols, cdfs, .. } = &mut *self.tile;
            block.filters[way] = symbols.symbol(&mut cdfs.inter.filter[context]) as u8;
        }
        if !self.sequence.dual_filter {
            block.filters[1] = block.filters[0];
        }
    }
}
