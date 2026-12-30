//! What a block's vectors are likely to be, by those of the blocks around it and of the frames before (AV1 §7.10.2 "Find MV stack process"), and how they are read (§5.11.26
//! "Assign MV syntax" to §5.11.32 "MV component syntax").

use super::blocks::{Block, GLOBAL, NEW, OF_PAIRS, PAIRS, Vector};
use super::cdfs::Component;
use super::header::INTRA;
use super::symbols::Symbols;
use super::tile::{Reading, Tile};

/// MAX_REF_MV_STACK_SIZE and REF_CAT_LEVEL.
const MOST: usize = 8;
const NEARBY: u32 = 640;

/// What is found for a block.
#[derive(Default)]
pub struct Stack {
    /// RefStackMv and WeightStack, of which there are `count`. One frame has two more for what is not found.
    all: [([Vector; 2], u32); MOST + 2],
    pub count: usize,
    /// GlobalMvs.
    pub global: [Vector; 2],
    /// Those by which its modes are read: NewMvContext, RefMvContext, ZeroMvContext and DrlCtxStack.
    pub new_context: usize,
    pub near_context: usize,
    pub zero_context: usize,
    pub drl_contexts: [u8; MOST],
}

impl Stack {
    pub fn vector(&self, at: usize, list: usize) -> Vector {
        self.all[at].0[list]
    }

    fn adds(&mut self, vectors: [Vector; 2], weight: u32) {
        if let Some(own) = self.all[..self.count].iter_mut().find(|of| of.0 == vectors) {
            own.1 += weight;
        } else if self.count < MOST {
            self.all[self.count] = (vectors, weight);
            self.count += 1;
        }
    }
}

/// has_newmv.
fn is_new(mode: u8) -> bool {
    match mode {
        PAIRS.. => OF_PAIRS[usize::from(mode - PAIRS)].contains(&NEW),
        _ => mode == NEW,
    }
}

/// What a scan of the units around a block has found so far.
#[derive(Default)]
struct Found {
    /// FoundMatch, and NewMvCount where it is not 0.
    is_one: bool,
    has_new: bool,
}

impl Reading<'_> {
    /// find_mv_stack, of a block whose frames are known.
    pub fn stack(&self, block: &Block) -> Stack {
        let mut stack = Stack::default();
        let is_pair = block.is_pair();
        for list in 0..1 + usize::from(is_pair) {
            stack.global[list] = self.global_vector(block, block.references[list]);
        }
        let [across, down] = block.size.units();
        let mut of = Found::default();
        let takes = |of: &mut Found| std::mem::take(&mut of.is_one);
        self.scan_row(block, -1, &mut stack, &mut of);
        let mut has_above = takes(&mut of);
        self.scan_column(block, -1, &mut stack, &mut of);
        let mut has_left = takes(&mut of);
        if across.max(down) <= 16 {
            self.scan_point(block, across as isize, &mut stack, &mut of);
        }
        has_above |= takes(&mut of);
        let close = usize::from(has_above) + usize::from(has_left);
        let nearest = stack.count;
        let has_new = of.has_new;
        stack.all[..nearest]
            .iter_mut()
            .for_each(|of| of.1 += NEARBY);
        if self.field.is_some() {
            self.scan_field(block, &mut stack);
        }
        self.scan_point(block, -1, &mut stack, &mut of);
        has_above |= takes(&mut of);
        self.scan_row(block, -3, &mut stack, &mut of);
        has_above |= takes(&mut of);
        self.scan_column(block, -3, &mut stack, &mut of);
        has_left |= takes(&mut of);
        if down > 1 {
            self.scan_row(block, -5, &mut stack, &mut of);
        }
        has_above |= takes(&mut of);
        if across > 1 {
            self.scan_column(block, -5, &mut stack, &mut of);
        }
        has_left |= takes(&mut of);
        let total = usize::from(has_above) + usize::from(has_left);
        let (near, far) = stack.all[..stack.count].split_at_mut(nearest);
        near.sort_by_key(|of| std::cmp::Reverse(of.1));
        far.sort_by_key(|of| std::cmp::Reverse(of.1));
        if stack.count < 2 {
            self.scan_more(block, &mut stack);
        }
        // §7.10.2.14 "Context and clamping process".
        for at in 0..stack.count {
            let next = stack.all[..stack.count].get(at + 1);
            stack.drl_contexts[at] = match next.map(|of| (stack.all[at].1, of.1)) {
                None => 0,
                Some((own, next)) if own >= NEARBY => u8::from(next < NEARBY),
                Some(_) => 2,
            };
        }
        for of in &mut stack.all[..stack.count] {
            for vector in &mut of.0[..1 + usize::from(is_pair)] {
                *vector = self.clamped(block, *vector);
            }
        }
        let less = usize::from(has_new);
        (stack.new_context, stack.near_context) = match close {
            0 => (total.min(1), total),
            1 => (3 - less, 2 + total),
            _ => (5 - less, 5),
        };
        stack
    }

    /// clamp_mv_row and clamp_mv_col, whose bounds are eighths of a sample.
    fn clamped(&self, block: &Block, vector: Vector) -> Vector {
        let [across, down] = block.size.units();
        let (sides, frame) = ([down, across], [self.blocks.down, self.blocks.across]);
        let at = block.at();
        std::array::from_fn(|i| {
            let [at, side, frame] = [at[i], sides[i], frame[i]].map(|of| of as i32 * 32);
            let border = 128 + side;
            i32::from(vector[i]).clamp(-at - border, frame - side - at + border) as i16
        })
    }

    /// §7.10.2.1 "Setup global mv process".
    pub fn global_vector(&self, block: &Block, reference: i8) -> Vector {
        if reference <= INTRA {
            return [0; 2];
        }
        let of = &self.header.known.motions[reference as usize];
        let vector = if of.is_warp() {
            let [w, h] = block.size.samples().map(|side| side as i64);
            let [y, x] = block.at().map(|at| at as i64 * 4);
            let (x, y) = (x + w / 2 - 1, y + h / 2 - 1);
            let by = of.by.map(i64::from);
            let along = (by[2] - (1 << 16)) * x + by[3] * y + by[0];
            let down = by[4] * x + (by[5] - (1 << 16)) * y + by[1];
            [down, along].map(|of| {
                let part = |by: u32| ((of.abs() + (1 << (by - 1))) >> by) * of.signum();
                match self.header.fine_vectors {
                    true => part(13) as i16,
                    false => (part(14) * 2) as i16,
                }
            })
        } else {
            [of.by[0] >> 13, of.by[1] >> 13].map(|of| of as i16)
        };
        self.lowered(vector)
    }

    /// §7.10.2.10 "Lower precision process".
    fn lowered(&self, vector: Vector) -> Vector {
        if self.header.fine_vectors {
            return vector;
        }
        vector.map(|of| match self.header.whole_vectors {
            true => {
                let whole = ((of.unsigned_abs() + 3) >> 3 << 3) as i16;
                if of > 0 { whole } else { -whole }
            }
            false => of - (of & 1) * of.signum(),
        })
    }

    /// The scan row process of §7.10.2.2.
    fn scan_row(&self, block: &Block, by: isize, stack: &mut Stack, found: &mut Found) {
        let [first, start] = block.at();
        let across = block.size.units()[0];
        let end = across.min(self.blocks.across - start).min(16);
        let (mut row, mut column) = (first as isize + by, start);
        let mut least = if across >= 16 { 4 } else { 1 };
        if by < -1 {
            row += first as isize & 1;
            column += 1 - (start & 1);
            least = least.max(2);
        }
        let mut i = 0;
        while i < end {
            let Some(of) = self.candidate(row, (column + i) as isize) else {
                break;
            };
            let length = across.min(of.size.units()[0]).max(least);
            self.takes(block, of, length as u32 * 2, stack, found);
            i += length;
        }
    }

    /// The scan col process of §7.10.2.3.
    fn scan_column(&self, block: &Block, by: isize, stack: &mut Stack, found: &mut Found) {
        let [start, first] = block.at();
        let down = block.size.units()[1];
        let end = down.min(self.blocks.down - start).min(16);
        let (mut row, mut column) = (start, first as isize + by);
        let mut least = if down >= 16 { 4 } else { 1 };
        if by < -1 {
            column += first as isize & 1;
            row += 1 - (start & 1);
            least = least.max(2);
        }
        let mut i = 0;
        while i < end {
            let Some(of) = self.candidate((row + i) as isize, column) else {
                break;
            };
            let length = down.min(of.size.units()[1]).max(least);
            self.takes(block, of, length as u32 * 2, stack, found);
            i += length;
        }
    }

    /// The scan point process of §7.10.2.4, of the row above.
    fn scan_point(&self, block: &Block, by: isize, stack: &mut Stack, found: &mut Found) {
        let [row, column] = block.at().map(|at| at as isize);
        if let Some(of) = self.candidate(row - 1, column + by) {
            self.takes(block, of, 4, stack, found);
        }
    }

    /// The block at a place inside the tile, where one was read.
    pub fn candidate(&self, row: isize, column: isize) -> Option<&Block> {
        let (row, column) = (usize::try_from(row).ok()?, usize::try_from(column).ok()?);
        let is_inside = self.tile.is_inside(row, column);
        is_inside.then(|| self.blocks.get(row, column)).flatten()
    }

    /// The add reference motion vector process of §7.10.2.7, of a candidate.
    fn takes(&self, block: &Block, of: &Block, weight: u32, stack: &mut Stack, found: &mut Found) {
        if !of.is_inter {
            return;
        }
        let goes = |i: usize| self.header.known.motions[block.references[i] as usize].is_warp();
        if block.is_pair() {
            if of.references != block.references {
                return;
            }
            let vectors = std::array::from_fn(|i| match of.is_global() && goes(i) {
                true => stack.global[i],
                false => self.lowered(of.vectors[i]),
            });
            stack.adds(vectors, weight);
            (found.is_one, found.has_new) = (true, found.has_new | is_new(of.modes[0]));
            return;
        }
        for list in 0..2 {
            if of.references[list] != block.references[0] {
                continue;
            }
            // Of a small block that goes as the frame does the vector is not this one's.
            let is_global = of.is_global() && of.size.short() > 0 && goes(0);
            let vector = match is_global {
                true => stack.global[0],
                false => self.lowered(of.vectors[list]),
            };
            stack.adds([vector, [0; 2]], weight);
            (found.is_one, found.has_new) = (true, found.has_new | is_new(of.modes[0]));
        }
    }

    /// The temporal scan process of §7.10.2.5.
    fn scan_field(&self, block: &Block, stack: &mut Stack) {
        let [across, down] = block.size.units();
        let step = |side: usize| if side >= 16 { 4 } else { 2 };
        for y in (0..down.min(16)).step_by(step(down)) {
            for x in (0..across.min(16)).step_by(step(across)) {
                self.sample(block, [y as isize, x as isize], stack);
            }
        }
        if (2..16).contains(&across) && (2..16).contains(&down) {
            let [w, h] = [across as isize, down as isize];
            let [row, column] = block.at().map(|at| (at & 15) as isize);
            for [y, x] in [[h, -2], [h, w], [h - 2, w]] {
                // check_sb_border.
                if (0..16).contains(&(row + y)) && (0..16).contains(&(column + x)) {
                    self.sample(block, [y, x], stack);
                }
            }
        }
    }

    /// The temporal sample process of §7.10.2.6.
    fn sample(&self, block: &Block, [y, x]: [isize; 2], stack: &mut Stack) {
        let [row, column] = block.at().map(|at| at as isize);
        let (row, column) = (((row + y) | 1) as usize, ((column + x) | 1) as usize);
        if !self.tile.is_inside(row, column) {
            return;
        }
        let is_first = [y, x] == [0; 2];
        if is_first {
            stack.zero_context = 1;
        }
        let field = self.field.expect("only a frame with one asks");
        let known = &self.header.known;
        let mut vectors = [[0; 2]; 2];
        let lists = 1 + usize::from(block.is_pair());
        for (list, vector) in vectors[..lists].iter_mut().enumerate() {
            let hint = known.order_hints[block.references[list] as usize];
            let apart = self.sequence.apart(known.order_hint, hint);
            let Some(of) = field.at(row, column, apart) else {
                return;
            };
            *vector = self.lowered(of);
        }
        if is_first {
            let is_far = |list: usize| {
                let both = vectors[list].iter().zip(stack.global[list]);
                both.into_iter()
                    .any(|(a, b)| (i32::from(*a) - i32::from(b)).abs() >= 16)
            };
            stack.zero_context = usize::from((0..lists).any(is_far));
        }
        stack.adds(vectors, 2);
    }

    /// The extra search process of §7.10.2.12.
    fn scan_more(&self, block: &Block, stack: &mut Stack) {
        let [row, column] = block.at();
        let [across, down] = block.size.units();
        let count = across
            .min(16)
            .min(self.blocks.across - column)
            .min(down.min(16).min(self.blocks.down - row));
        let is_pair = block.is_pair();
        // RefIdMvs and RefDiffMvs, of each list.
        let mut same: [Vec<Vector>; 2] = Default::default();
        let mut others: [Vec<Vector>; 2] = Default::default();
        let is_behind = |name: i8| self.header.is_behind[name as usize];
        for pass in 0..2 {
            let mut i = 0;
            while i < count && stack.count < 2 {
                let [row, column] = [row as isize, column as isize];
                let place = match pass {
                    0 => [row - 1, column + i as isize],
                    _ => [row + i as isize, column - 1],
                };
                let Some(of) = self.candidate(place[0], place[1]) else {
                    break;
                };
                // §7.10.2.13 "Add extra MV candidate process".
                for (name, vector) in of.references.into_iter().zip(of.vectors) {
                    if name <= INTRA {
                        continue;
                    }
                    let turned = |own: i8| match is_behind(name) == is_behind(own) {
                        true => vector,
                        false => vector.map(|of| -of),
                    };
                    if !is_pair {
                        let vector = [turned(block.references[0]), [0; 2]];
                        if !stack.all[..stack.count].iter().any(|of| of.0 == vector) {
                            stack.all[stack.count] = (vector, 2);
                            stack.count += 1;
                        }
                        continue;
                    }
                    for list in 0..2 {
                        let own = block.references[list];
                        if name == own && same[list].len() < 2 {
                            same[list].push(vector);
                        } else if others[list].len() < 2 {
                            others[list].push(turned(own));
                        }
                    }
                }
                i += of.size.units()[pass];
            }
        }
        if !is_pair {
            for of in &mut stack.all[stack.count..2.max(stack.count)] {
                of.0[0] = stack.global[0];
            }
            return;
        }
        let mut found = [[[0; 2]; 2]; 2];
        for list in 0..2 {
            let all = same[list].iter().chain(&others[list]).copied();
            let mut all = all.chain([stack.global[list]; 2]);
            for of in &mut found {
                of[list] = all.next().expect("there are two behind them");
            }
        }
        if stack.count == 1 {
            let is_there = found[0] == stack.all[0].0;
            stack.all[1] = (found[usize::from(is_there)], 2);
        } else {
            (stack.all[0], stack.all[1]) = ((found[0], 2), (found[1], 2));
        }
        stack.count = 2;
    }

    /// assign_mv of a block that is made from others. `place` is RefMvIdx.
    pub fn vectors(&mut self, block: &mut Block, stack: &Stack, place: usize) -> Option<()> {
        for list in 0..1 + usize::from(block.is_pair()) {
            // get_mode.
            let mode = match block.modes[0] {
                of @ PAIRS.. => OF_PAIRS[usize::from(of - PAIRS)][list],
                of => of,
            };
            let mut vector = match mode {
                GLOBAL => stack.global[list],
                super::blocks::NEAREST => stack.vector(0, list),
                NEW if stack.count <= 1 => stack.vector(0, list),
                _ => stack.vector(place, list),
            };
            if mode == NEW {
                vector = self.reads_vector(vector, 0)?;
            }
            block.vectors[list] = is_valid(vector).then_some(vector)?;
        }
        Some(())
    }

    /// read_mv. `which` is MvCtx: 1 for one into the frame itself.
    fn reads_vector(&mut self, from: Vector, which: usize) -> Option<Vector> {
        let Tile { symbols, cdfs, .. } = &mut *self.tile;
        let cdfs = &mut cdfs.vectors[which];
        let joint = symbols.symbol(&mut cdfs.joint);
        let (is_whole, is_fine) = (self.header.whole_vectors, self.header.fine_vectors);
        let mut vector = from.map(i32::from);
        for (i, is_there) in [joint >= 2, joint & 1 == 1].into_iter().enumerate() {
            if is_there {
                vector[i] += component(symbols, &mut cdfs.components[i], is_whole, is_fine);
            }
        }
        let [row, column] = vector.map(|of| i16::try_from(of).ok());
        Some([row?, column?])
    }

    /// use_intrabc: find_mv_stack and assign_mv of a block that is a copy of one before it in its tile, and none where its vector leads to samples that are not there yet.
    pub fn copied_from(&mut self, block: &mut Block) -> Option<()> {
        let stack = self.stack(block);
        // Of those that are not found there are more, which are 0 as those of the frame itself are.
        let found = [stack.vector(0, 0), stack.vector(1, 0)];
        let large = if self.sequence.is_large { 32 } else { 16 };
        let from = match found.into_iter().find(|of| *of != [0; 2]) {
            Some(of) => of,
            None if usize::from(block.row) < self.tile.rows.start + large => {
                [0, -(large as i16 * 32) - 256 * 8]
            }
            None => [-(large as i16 * 32), 0],
        };
        block.vectors[0] = self.reads_vector(from, 1)?;
        (is_valid(block.vectors[0]) && self.is_there(block)).then_some(())
    }

    /// The end of is_mv_valid, of a vector into the frame itself.
    fn is_there(&self, block: &Block) -> bool {
        let [row, column] = block.vectors[0].map(i32::from);
        if (row | column) & 7 != 0 {
            return false;
        }
        let [w, h] = block.size.samples().map(|side| side as i32);
        let to_units = |units: usize| units as i32 * 4;
        let [top, left] = block.at().map(to_units);
        let (from_top, from_left) = (top + (row >> 3), left + (column >> 3));
        let (bottom, right) = (from_top + h, from_left + w);
        let by = self.subsampling(1);
        let before = |side: i32, i: usize| {
            if block.has_chroma && side < 8 && by[i] == 1 {
                4
            } else {
                0
            }
        };
        let (rows, columns) = (&self.tile.rows, &self.tile.columns);
        if from_top - before(h, 1) < to_units(rows.start)
            || from_left - before(w, 0) < to_units(columns.start)
            || bottom > to_units(rows.end)
            || right > to_units(columns.end)
        {
            return false;
        }
        let (log, more) = if self.sequence.is_large {
            (7, 1)
        } else {
            (6, 0)
        };
        let (here_row, here_column) = (top >> log, left >> 6);
        let (from_row, from_column) = ((bottom - 1) >> log, (right - 1) >> 6);
        let in_row = ((columns.len() as i32 - 1) >> 4) + 1;
        from_row * in_row + from_column < here_row * in_row + here_column - 4
            && from_row <= here_row
            && from_column < here_column - 4 + (5 + more) * (here_row - from_row)
    }
}

/// The part of is_mv_valid that holds of all.
fn is_valid(vector: Vector) -> bool {
    vector.iter().all(|of| of.unsigned_abs() < 1 << 14)
}

/// read_mv_component.
fn component(symbols: &mut Symbols, of: &mut Component, is_whole: bool, is_fine: bool) -> i32 {
    let is_below = symbols.flag(&mut of.sign);
    let class = symbols.symbol(&mut of.class);
    let (whole, first, quarters, eighth) = match class {
        0 => {
            let one = symbols.flag(&mut of.class0_bit);
            let quarters = &mut of.class0_quarters[usize::from(one)];
            (i32::from(one), 0, quarters, &mut of.class0_eighth)
        }
        _ => {
            let bits = of.bits[..class].iter_mut().enumerate();
            let more = bits.map(|(i, cdf)| i32::from(symbols.flag(cdf)) << i).sum();
            (more, 2 << (class + 2), &mut of.quarters, &mut of.eighth)
        }
    };
    let quarters = match is_whole {
        true => 3,
        false => symbols.symbol(quarters) as i32,
    };
    let eighth = !is_fine || symbols.flag(eighth);
    let size = first + (whole << 3 | quarters << 1 | i32::from(eighth)) + 1;
    if is_below { -size } else { size }
}
