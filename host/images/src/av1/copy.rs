//! Intra block copy: a block that is a copy of one before it in its tile. Its motion vector is predicted as §7.10.2 "Find MV stack
//! process" has it for a block whose reference is the frame itself, so only such blocks are its candidates.

use super::size::Size;
use super::symbols::Symbols;
use super::tile::{Block, Decoding, Tile};

/// RefStackMv and WeightStack.
#[derive(Default)]
struct Stack(Vec<([i16; 2], usize)>);

const MOST: usize = 8;

impl Stack {
    fn add(&mut self, mv: [i16; 2], weight: usize) {
        if let Some(there) = self.0.iter_mut().find(|of| of.0 == mv) {
            there.1 += weight;
        } else if self.0.len() < MOST {
            self.0.push((mv, weight));
        }
    }
}

impl Decoding<'_> {
    /// find_mv_stack and assign_mv. None is a vector that leads to samples which are not there yet.
    pub fn copied_from(&mut self, block: &mut Block) -> Option<()> {
        let mut stack = Stack::default();
        let [across, down] = block.size.units();
        self.scan_row(block, -1, &mut stack);
        self.scan_column(block, -1, &mut stack);
        if across.max(down) <= 16 {
            self.scan_point(block, across as isize, &mut stack);
        }
        let nearest = stack.0.len();
        self.scan_point(block, -1, &mut stack);
        self.scan_row(block, -3, &mut stack);
        self.scan_column(block, -3, &mut stack);
        if down > 1 {
            self.scan_row(block, -5, &mut stack);
        }
        if across > 1 {
            self.scan_column(block, -5, &mut stack);
        }
        let (near, far) = stack.0.split_at_mut(nearest);
        near.sort_by_key(|of| std::cmp::Reverse(of.1));
        far.sort_by_key(|of| std::cmp::Reverse(of.1));
        // The context and clamping process of §7.10.2.14, whose bounds are eighths of a sample.
        let clamp = |to: usize, side: usize, frame: usize, mv: i16| {
            let border = 128 + side as i32 * 32;
            let least = -(to as i32 * 32) - border;
            let most = (frame as i32 - side as i32 - to as i32) * 32 + border;
            i32::from(mv).clamp(least, most) as i16
        };
        let predicted = stack.0.iter().take(2).map(|([row, column], _)| {
            [
                clamp(block.row, down, self.picture.down, *row),
                clamp(block.column, across, self.picture.across, *column),
            ]
        });
        let largest = if self.sequence.is_large { 32 } else { 16 };
        let [mut row, mut column] = match predicted.into_iter().find(|mv| *mv != [0, 0]) {
            Some(mv) => mv.map(i32::from),
            None if block.row < self.tile.rows.start + largest => {
                [0, -(largest as i32 * 32) - 256 * 8]
            }
            None => [-(largest as i32 * 32), 0],
        };
        // read_mv, of whole samples.
        let Tile { symbols, cdfs, .. } = &mut *self.tile;
        let joint = symbols.symbol(&mut cdfs.mv_joint);
        if joint >= 2 {
            row += component(symbols, &mut cdfs.mv[0]);
        }
        if joint & 1 == 1 {
            column += component(symbols, &mut cdfs.mv[1]);
        }
        block.mv = [i16::try_from(row).ok()?, i16::try_from(column).ok()?];
        self.is_there(block).then_some(())
    }

    /// The scan row process of §7.10.2.2.
    fn scan_row(&self, block: &Block, by: isize, stack: &mut Stack) {
        let across = block.size.units()[0];
        let end = across.min(self.picture.across - block.column).min(16);
        let (mut row, mut column) = (block.row as isize + by, block.column);
        let mut least = if across >= 16 { 4 } else { 1 };
        if by < -1 {
            row += block.row as isize & 1;
            column += 1 - (block.column & 1);
            least = least.max(2);
        }
        let mut i = 0;
        while i < end {
            let Some(size) = self.candidate(row, (column + i) as isize) else {
                break;
            };
            let length = across.min(size.units()[0]).max(least);
            self.takes(row, (column + i) as isize, length * 2, stack);
            i += length;
        }
    }

    /// The scan col process of §7.10.2.3.
    fn scan_column(&self, block: &Block, by: isize, stack: &mut Stack) {
        let down = block.size.units()[1];
        let end = down.min(self.picture.down - block.row).min(16);
        let (mut row, mut column) = (block.row, block.column as isize + by);
        let mut least = if down >= 16 { 4 } else { 1 };
        if by < -1 {
            column += block.column as isize & 1;
            row += 1 - (block.row & 1);
            least = least.max(2);
        }
        let mut i = 0;
        while i < end {
            let Some(size) = self.candidate((row + i) as isize, column) else {
                break;
            };
            let length = down.min(size.units()[1]).max(least);
            self.takes((row + i) as isize, column, length * 2, stack);
            i += length;
        }
    }

    /// The scan point process of §7.10.2.4, of the row above.
    fn scan_point(&self, block: &Block, by: isize, stack: &mut Stack) {
        let (row, column) = (block.row as isize - 1, block.column as isize + by);
        if self.candidate(row, column).is_some() {
            self.takes(row, column, 4, stack);
        }
    }

    /// The size of the block at a place inside the tile.
    fn candidate(&self, row: isize, column: isize) -> Option<Size> {
        let (row, column) = (usize::try_from(row).ok()?, usize::try_from(column).ok()?);
        let is_inside = self.tile.is_inside(row, column);
        is_inside.then(|| self.picture.unit(row, column).size)
    }

    /// The add reference motion vector process of §7.10.2.7, of a candidate.
    fn takes(&self, row: isize, column: isize, weight: usize, stack: &mut Stack) {
        let unit = self.picture.unit(row as usize, column as usize);
        if unit.is_decoded && unit.is_copied {
            stack.add(unit.mv, weight);
        }
    }

    /// is_mv_valid.
    fn is_there(&self, block: &Block) -> bool {
        let [row, column] = block.mv.map(i32::from);
        if row.abs().max(column.abs()) >= 1 << 14 {
            return false;
        }
        let [w, h] = block.size.samples().map(|side| side as i32);
        let to_units = |units: usize| units as i32 * 4;
        let (top, left) = (
            to_units(block.row) + (row >> 3),
            to_units(block.column) + (column >> 3),
        );
        let (bottom, right) = (top + h, left + w);
        let by = self.subsampling(1);
        let before = |side: i32, i: usize| {
            if block.has_chroma && side < 8 && by[i] == 1 {
                4
            } else {
                0
            }
        };
        let (rows, columns) = (&self.tile.rows, &self.tile.columns);
        if top - before(h, 1) < to_units(rows.start)
            || left - before(w, 0) < to_units(columns.start)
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
        let (here_row, here_column) = (to_units(block.row) >> log, to_units(block.column) >> 6);
        let (from_row, from_column) = ((bottom - 1) >> log, (right - 1) >> 6);
        let in_row = ((columns.len() as i32 - 1) >> 4) + 1;
        from_row * in_row + from_column < here_row * in_row + here_column - 4
            && from_row <= here_row
            && from_column < here_column - 4 + (5 + more) * (here_row - from_row)
    }

    /// The prediction of §7.11.3 "Inter prediction process", of a block that is copied by whole samples of luma. Chroma that has
    /// half as many is a mean where the vector is odd, and that of several small blocks is the last one's.
    pub fn copy(&mut self, block: &Block) {
        let [w, h] = block.size.samples();
        for plane in 0..if block.has_chroma { 3 } else { 1 } {
            let [x, y] = self.subsampling(plane);
            let sides = [(w >> x).max(4), (h >> y).max(4)];
            let at = [(block.column >> x) * 4, (block.row >> y) * 4];
            self.copy_part(plane, at, sides, block.mv);
        }
    }

    fn copy_part(&mut self, plane: usize, [x, y]: [usize; 2], [w, h]: [usize; 2], mv: [i16; 2]) {
        let by = self.subsampling(plane);
        let of = &mut self.picture.planes[plane];
        let stride = of.stride;
        // In halves of the plane's samples.
        let [down, across] =
            [(mv[0], by[1]), (mv[1], by[0])].map(|(mv, by)| isize::from(mv >> 2) >> by);
        let from = (y as isize + (down >> 1)) * stride as isize + x as isize + (across >> 1);
        let from = usize::try_from(from).expect("a vector that is_mv_valid let through");
        let next = usize::from(across & 1 == 1);
        let below = if down & 1 == 1 { stride } else { 0 };
        let mut made = [0u16; 128];
        for row in 0..h {
            let from = from + row * stride;
            for (i, to) in made[..w].iter_mut().enumerate() {
                let at = |i: usize| u32::from(of.samples[from + i]);
                *to =
                    ((at(i) + at(i + next) + at(i + below) + at(i + next + below) + 2) >> 2) as u16;
            }
            of.samples[y * stride + x + row * stride..][..w].copy_from_slice(&made[..w]);
        }
    }
}

/// read_mv_component, of whole samples.
fn component(symbols: &mut Symbols, of: &mut super::cdfs::Component) -> i32 {
    let is_below = symbols.flag(&mut of.sign);
    let class = symbols.symbol(&mut of.class);
    let size = match class {
        0 => i32::from(symbols.flag(&mut of.class0_bit)),
        _ => {
            let bits = of.bits[..class].iter_mut().enumerate();
            let more: i32 = bits.map(|(i, cdf)| i32::from(symbols.flag(cdf)) << i).sum();
            (2 << (class - 1)) + more
        }
    };
    let size = (size + 1) * 8;
    if is_below { -size } else { size }
}
