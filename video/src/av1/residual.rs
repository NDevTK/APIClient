//! What is added to a block's prediction, as it is read (AV1 §5.11.34 "Residual syntax" to §5.11.39 "Coefficients syntax").

use std::cmp::Ordering;

use super::blocks::{Block, Transform, level as kept};
use super::quantizers::{AC, DC};
use super::scan;
use super::size::{Size, TX_4X4};
use super::tile::{Context, Reading, Tile};
use super::transform::{DCT_DCT, IDTX, V_DCT};

/// How the coefficients of a transform type are near each other: TX_CLASS_2D, TX_CLASS_HORIZ and TX_CLASS_VERT.
const BOTH_WAYS: usize = 0;
const ACROSS: usize = 1;
const DOWN: usize = 2;

/// get_tx_class.
fn class(of: u8) -> usize {
    match of {
        ..V_DCT => BOTH_WAYS,
        of if of & 1 == 0 => DOWN,
        _ => ACROSS,
    }
}

/// Rows and columns of zeros behind the levels, which a context reads as the levels of what is outside the block.
const PADDING: usize = 4;
type Levels = [u8; (32 + PADDING) * (32 + PADDING)];

/// Quantizer_Matrix, of which there is a level's and a kind of plane's 32 by 32, which is symmetric and stands as its lower
/// triangle, and its 16 by 32. Every other one is taken from these two, or from the second one turned (§9.5.2).
static MATRICES: &[u8] = include_bytes!("quantizer_matrices.bin");
const TRIANGLE: usize = 32 * 33 / 2;
const MATRIX: usize = TRIANGLE + 16 * 32;

/// The weight of a coefficient in the matrix of a transform.
fn weight(level: u8, plane: usize, size: Size, row: usize, column: usize) -> u32 {
    let of = &MATRICES[(usize::from(level) * 2 + plane.min(1)) * MATRIX..][..MATRIX];
    let [mut w, mut h] = size.samples().map(|side| side.min(32));
    let (mut row, mut column) = (row, column);
    let is_square = w == h;
    if w > h {
        (w, h, row, column) = (h, w, column, row);
    }
    let of_every = |i: usize, step: usize| i * step + (step / 2).saturating_sub(1);
    let row = of_every(row, 32 / h);
    u32::from(if is_square {
        let column = of_every(column, 32 / w);
        let (low, high) = (row.min(column), row.max(column));
        of[high * (high + 1) / 2 + low]
    } else {
        of[TRIANGLE + row * 16 + of_every(column, 16 / w)]
    })
}

impl Reading<'_> {
    /// residual.
    pub fn residual(&mut self, block: &Block) -> Option<()> {
        let [across, down] = block.size.units();
        let [first_row, first_column] = block.at();
        // Blocks beyond 64 by 64 samples go by parts of as many, luma and chroma of each together.
        let part = Size::new(block.size.w.min(4), block.size.h.min(4));
        let planes = if block.has_chroma { 3 } else { 1 };
        for row in (first_row..first_row + down).step_by(16) {
            for column in (first_column..first_column + across).step_by(16) {
                for plane in 0..planes {
                    let [x, y] = self.subsampling(plane);
                    let at = [column >> x, row >> y];
                    let [w, h] =
                        [1 << part.w >> x, 1 << part.h >> y].map(|side: usize| side.max(1));
                    if block.is_inter && !block.is_lossless && plane == 0 {
                        self.transform_tree(block, at, part)?;
                        continue;
                    }
                    let tx = transform_size(block, plane, self.sequence.color.subsampling);
                    let [step_x, step_y] = tx.units();
                    for y in (at[1]..at[1] + h).step_by(step_y) {
                        for x in (at[0]..at[0] + w).step_by(step_x) {
                            self.transform_block(block, plane, tx, [x, y])?;
                        }
                    }
                }
            }
        }
        Some(())
    }

    /// transform_tree, of luma at a column and a row of units.
    fn transform_tree(
        &mut self,
        block: &Block,
        [column, row]: [usize; 2],
        size: Size,
    ) -> Option<()> {
        if column >= self.blocks.across || row >= self.blocks.down {
            return Some(());
        }
        let tx = self.blocks.transform_size(row, column);
        if size.w <= tx.w && size.h <= tx.h {
            return self.transform_block(block, 0, size, [column, row]);
        }
        let part = size.split();
        let ([w, h], [across, down]) = (part.units(), size.units());
        for y in (0..down).step_by(h) {
            for x in (0..across).step_by(w) {
                self.transform_tree(block, [column + x, row + y], part)?;
            }
        }
        Some(())
    }

    /// transform_block, at a column and a row of units of the plane.
    fn transform_block(
        &mut self,
        block: &Block,
        plane: usize,
        size: Size,
        at: [usize; 2],
    ) -> Option<()> {
        let by = self.subsampling(plane);
        if at[0] >= self.blocks.across >> by[0] || at[1] >= self.blocks.down >> by[1] {
            return Some(());
        }
        let first = self.blocks.levels.len();
        if let Some(kind) = self.coefficients(block, plane, size, at) {
            let count = self.blocks.levels.len() - first;
            self.blocks.transforms.push(Transform {
                at: at.map(|of| of as u16),
                plane: plane as u8,
                kind,
                size,
                count: count as u16,
            });
        }
        Some(())
    }

    /// transform_type, of luma at a column and a row of units.
    fn transform_type(&mut self, block: &Block, tx: Size) -> u8 {
        let set = set(block.is_inter, self.header.reduced_tx_set, tx);
        if set == 0 || self.header.quantizer_index(block.segment.into()) == 0 {
            return DCT_DCT;
        }
        let Tile { symbols, cdfs, .. } = &mut *self.tile;
        let short = usize::from(tx.short());
        if block.is_inter {
            return match set {
                1 => {
                    let which = symbols.symbol(&mut cdfs.inter_tx_1[short]);
                    [IDTX, 10, 11, 12, 13, 14, 15, 0, 1, 2, 4, 5, 3, 6, 7, 8][which]
                }
                2 => {
                    let which = symbols.symbol(&mut cdfs.inter_tx_2);
                    [IDTX, 10, 11, 0, 1, 2, 4, 5, 3, 6, 7, 8][which]
                }
                _ => [IDTX, DCT_DCT][usize::from(symbols.flag(&mut cdfs.inter_tx_3[short]))],
            };
        }
        /// Filter_Intra_Mode_To_Intra_Dir.
        const DIRECTIONS: [usize; 5] = [0, 1, 2, 6, 0];
        let mode = match block.filter {
            Some(filter) => DIRECTIONS[usize::from(filter)],
            None => usize::from(block.modes[0]),
        };
        match set {
            1 => [IDTX, 0, 10, 11, 3, 1, 2][symbols.symbol(&mut cdfs.intra_tx_1[short][mode])],
            _ => [IDTX, 0, 3, 1, 2][symbols.symbol(&mut cdfs.intra_tx_2[short][mode])],
        }
    }

    /// compute_tx_type, of a chroma block.
    fn chroma_transform_type(&self, block: &Block, tx: Size, [column, row]: [usize; 2]) -> u8 {
        if block.is_lossless || tx.long() > 3 {
            return DCT_DCT;
        }
        let [x, y] = self.subsampling(1);
        let of = match block.is_inter {
            true => {
                let [first_row, first_column] = block.at();
                let (row, column) = ((row << y).max(first_row), (column << x).max(first_column));
                self.tile.tx_types[row & 31][column & 31]
            }
            // Mode_To_Txfm.
            false => [0, 1, 2, 0, 3, 1, 2, 2, 1, 3, 1, 2, 3, 0][usize::from(block.modes[1])],
        };
        let is_in_set = match (
            block.is_inter,
            set(block.is_inter, self.header.reduced_tx_set, tx),
        ) {
            (_, 0) => false,
            (true, 1) => true,
            (true, 2) => of < 12,
            (true, _) => of == IDTX,
            (false, 1) => of < 4 || (IDTX..12).contains(&of),
            (false, _) => of < 4 || of == IDTX,
        };
        if is_in_set { of } else { DCT_DCT }
    }

    /// coeffs: reads a transform block's coefficients, and gives its transform's type where there are any.
    fn coefficients(
        &mut self,
        block: &Block,
        plane: usize,
        tx: Size,
        at: [usize; 2],
    ) -> Option<u8> {
        let by = self.subsampling(plane);
        let units = tx.units();
        let size_context = usize::from(tx.short() + tx.long() + 1) / 2;
        // What is around the block as far as the frame goes.
        let column = at[0] - (self.tile.columns.start >> by[0]);
        let row = at[1] & 31 >> by[1];
        let there = [
            units[0].min((self.blocks.across >> by[0]) - at[0]),
            units[1].min((self.blocks.down >> by[1]) - at[1]),
        ];
        let above = &self.tile.above[plane][column..][..there[0]];
        let beside = &self.tile.beside[plane][row..][..there[1]];
        let context = match plane {
            0 => {
                let most = |of: &[Context]| of.iter().map(|c| c.level).max().unwrap_or(0);
                let (top, left) = (most(above), most(beside));
                let (low, high) = (top.min(left), top.max(left));
                match () {
                    _ if block.size == tx => 0,
                    _ if high == 0 => 1,
                    _ if low == 0 => 2 + usize::from(high > 3),
                    _ if high <= 3 => 4,
                    _ if low <= 3 => 5,
                    _ => 6,
                }
            }
            _ => {
                let any = |of: &[Context]| of.iter().any(|c| c.level | c.dc != 0);
                let side = |of: u8, by: usize| usize::from(of).saturating_sub(by);
                let whole = side(block.size.w, by[0]) + side(block.size.h, by[1]);
                let is_part = whole > usize::from(tx.w + tx.h);
                7 + usize::from(any(above)) + usize::from(any(beside)) + 3 * usize::from(is_part)
            }
        };
        let signs: i32 = above
            .iter()
            .chain(beside)
            .map(|c| [0, -1, 1][usize::from(c.dc)])
            .sum();
        let Tile { symbols, cdfs, .. } = &mut *self.tile;
        let is_zero = symbols.flag(&mut cdfs.levels.all_zero[size_context][context]);
        let of = match (is_zero, plane) {
            (true, _) => DCT_DCT,
            (false, 0) => self.transform_type(block, tx),
            (false, _) => self.chroma_transform_type(block, tx, at),
        };
        if plane == 0 && block.is_inter {
            for row in 0..units[1] {
                let types = &mut self.tile.tx_types[(at[1] + row) & 31];
                types[at[0] & 31..][..units[0]].fill(of);
            }
        }
        let mut leaves = Context::default();
        if !is_zero {
            let dc_context = match signs {
                0 => 0,
                ..0 => 1,
                _ => 2,
            };
            leaves = self.levels(block, plane, tx, of, size_context, dc_context);
        }
        self.tile.above[plane][column..][..units[0]].fill(leaves);
        self.tile.beside[plane][row..][..units[1]].fill(leaves);
        (!is_zero).then_some(of)
    }

    /// The part of coeffs behind the transform's type.
    fn levels(
        &mut self,
        block: &Block,
        plane: usize,
        tx: Size,
        of: u8,
        size_context: usize,
        dc_context: usize,
    ) -> Context {
        let kind = usize::from(plane > 0);
        let class = class(of);
        // Of a side of 64 there are the first 32.
        let coded = Size::new(tx.w.min(3), tx.h.min(3));
        let [w, h] = coded.samples();
        let Tile {
            symbols,
            cdfs,
            quantizer,
            ..
        } = &mut *self.tile;
        let cdfs = &mut cdfs.levels;
        let one_way = usize::from(class != BOTH_WAYS);
        let point = 1 + match coded.w + coded.h {
            0 => symbols.symbol(&mut cdfs.eob_pt_16[kind][one_way]),
            1 => symbols.symbol(&mut cdfs.eob_pt_32[kind][one_way]),
            2 => symbols.symbol(&mut cdfs.eob_pt_64[kind][one_way]),
            3 => symbols.symbol(&mut cdfs.eob_pt_128[kind][one_way]),
            4 => symbols.symbol(&mut cdfs.eob_pt_256[kind][one_way]),
            5 => symbols.symbol(&mut cdfs.eob_pt_512[kind]),
            _ => symbols.symbol(&mut cdfs.eob_pt_1024[kind]),
        };
        let count = match point {
            1 | 2 => point,
            _ => {
                let bits = point as u32 - 2;
                let half = symbols.flag(&mut cdfs.eob_extra[size_context][kind][point - 3]);
                let rest = symbols.literal(bits - 1) as usize;
                (1 << bits) + 1 + (usize::from(half) << (bits - 1)) + rest
            }
        };
        let diagonals = scan::by_diagonals(coded);
        let place = |i: usize| match class {
            BOTH_WAYS => {
                let at = usize::from(diagonals[i]);
                (at / w, at % w)
            }
            DOWN => (i / w, i % w),
            _ => (i % h, i / h),
        };
        let stride = w + PADDING;
        let mut levels: Levels = [0; (32 + PADDING) * (32 + PADDING)];
        let levels = &mut levels[..stride * (h + PADDING)];
        // Sig_Ref_Diff_Offset and Mag_Ref_Offset_With_Tx_Class.
        let (near, nearest) = match class {
            BOTH_WAYS => (
                [1, stride, stride + 1, 2, 2 * stride],
                [1, stride, stride + 1],
            ),
            ACROSS => ([1, stride, 2, 3, 4], [1, stride, 2]),
            _ => (
                [1, stride, 2 * stride, 3 * stride, 4 * stride],
                [1, stride, 2 * stride],
            ),
        };
        for i in (0..count).rev() {
            let (row, column) = place(i);
            let at = row * stride + column;
            let mut level = if i == count - 1 {
                let context = match i {
                    0 => 0,
                    _ if i <= w * h / 8 => 1,
                    _ if i <= w * h / 4 => 2,
                    _ => 3,
                };
                symbols.symbol(&mut cdfs.base_eob[size_context][kind][context]) + 1
            } else {
                let sum: u8 = near.iter().map(|by| levels[at + by].min(3)).sum();
                let context = usize::from(sum.div_ceil(2).min(4));
                let context = match class {
                    BOTH_WAYS if at == 0 => 0,
                    BOTH_WAYS => context + offset(tx, row, column),
                    ACROSS => context + 26 + 5 * column.min(2),
                    _ => context + 26 + 5 * row.min(2),
                };
                symbols.symbol(&mut cdfs.base[size_context][kind][context])
            };
            if level > 2 {
                let sum: u8 = nearest.iter().map(|by| levels[at + by]).sum();
                let context = usize::from(sum.div_ceil(2).min(6));
                let is_near = match class {
                    BOTH_WAYS => row < 2 && column < 2,
                    ACROSS => column == 0,
                    _ => row == 0,
                };
                let context = context
                    + match is_near {
                        _ if at == 0 => 0,
                        true => 7,
                        false => 14,
                    };
                let cdf = &mut cdfs.br[size_context.min(3)][kind][context];
                for _ in 0..4 {
                    let more = symbols.symbol(cdf);
                    level += more;
                    if more < 3 {
                        break;
                    }
                }
            }
            levels[at] = level as u8;
        }
        let depth = self.sequence.color.depth;
        let index = match self.header.delta_q {
            Some(_) => *quantizer,
            None => self.header.quantizer.base,
        };
        let index = self
            .header
            .segmentation
            .quantizer_index(block.segment.into(), index);
        let deltas = self.header.quantizer.deltas[plane];
        let depths = usize::from(depth - 8) / 2;
        let quantizers = [(&DC, deltas[0]), (&AC, deltas[1])]
            .map(|(table, delta)| u32::from(table[depths][(index + delta).clamp(0, 255) as usize]));
        let matrix = self.header.quantizer.matrices.map(|levels| levels[plane]);
        let matrix = matrix.filter(|level| *level < 15 && of < IDTX && !block.is_lossless);
        let shift = u32::from(tx.w + tx.h > 4) + u32::from(tx.w + tx.h > 6);
        let most = (1i32 << (7 + depth)) - 1;
        let mut leaves = Context::default();
        let mut sum = 0u32;
        for i in 0..count {
            let (row, column) = place(i);
            let mut level = u32::from(levels[row * stride + column]);
            if level == 0 {
                continue;
            }
            let is_below = match i {
                0 => symbols.flag(&mut cdfs.dc_sign[kind][dc_context]),
                _ => symbols.bit(),
            };
            if level > 14 {
                level = level.wrapping_add(golomb(symbols)) & 0xf_ffff;
            }
            let is_first = row == 0 && column == 0;
            if is_first {
                leaves.dc = if is_below { 1 } else { 2 };
            }
            sum = sum.saturating_add(level);
            let mut quantizer = quantizers[usize::from(!is_first)];
            if let Some(level) = matrix {
                quantizer = (quantizer * weight(level, plane, tx, row, column) + 16) >> 5;
            }
            let value = ((u64::from(level) * u64::from(quantizer)) & 0xff_ffff) as i32 >> shift;
            let value = if is_below {
                (-value).max(!most)
            } else {
                value.min(most)
            };
            self.blocks.levels.push(kept(row * w + column, value));
        }
        leaves.level = sum.min(63) as u8;
        leaves
    }
}

/// get_tx_size.
pub fn transform_size(block: &Block, plane: usize, [x, y]: [u8; 2]) -> Size {
    if block.is_lossless {
        return TX_4X4;
    }
    if plane == 0 {
        return block.tx;
    }
    let side = |of: u8, by: u8| of.saturating_sub(by).min(3);
    Size::new(side(block.size.w, x), side(block.size.h, y))
}

/// Coeff_Base_Ctx_Offset, by whether the transform is square, tall or wide.
fn offset(tx: Size, row: usize, column: usize) -> usize {
    match tx.w.cmp(&tx.h) {
        Ordering::Less if row < 2 => 11,
        Ordering::Greater if column < 2 => 16,
        _ => SQUARE[row.min(4)][column.min(4)],
    }
}

const SQUARE: [[usize; 5]; 5] = [
    [0, 1, 6, 6, 21],
    [1, 6, 6, 21, 21],
    [6, 6, 21, 21, 21],
    [6, 21, 21, 21, 21],
    [21; 5],
];

/// get_tx_set, 0 for the DCT alone.
fn set(is_copied: bool, is_reduced: bool, tx: Size) -> usize {
    match (is_copied, tx.short(), tx.long()) {
        (_, _, 4) | (false, _, 3) => 0,
        (true, _, 3) => 3,
        (true, _, _) if is_reduced => 3,
        (false, _, _) if is_reduced => 2,
        (_, 2, _) => 2,
        _ => 1,
    }
}

/// What the golomb bits of coeffs add to a level of 15.
fn golomb(symbols: &mut super::symbols::Symbols) -> u32 {
    let mut length = 0;
    // No stream has more than 20, and Chrome's decoder goes on up to here for one that does.
    while !symbols.bit() && length < 32 {
        length += 1;
    }
    let all = (0..length).fold(1_u32, |all, _| all << 1 | u32::from(symbols.bit()));
    all.wrapping_sub(1)
}
