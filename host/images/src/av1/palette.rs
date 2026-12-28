//! Palettes: blocks of a few colours (AV1 §5.11.46 "Palette mode info syntax" to §5.11.50 "Palette color context function").

use super::intra;
use super::size::Size;
use super::symbols::Symbols;
use super::tile::{Block, Decoding, Tile};

/// A block's palettes of luma and of the first chroma plane, which its neighbours' begin with, and of the second one.
#[derive(Clone, Copy, Debug, Default)]
pub struct Palettes {
    /// PaletteSizeY and PaletteSizeUV.
    pub sizes: [usize; 2],
    pub colors: [[u16; 8]; 3],
}

impl Decoding<'_> {
    /// palette_mode_info.
    pub fn palettes(&mut self, block: &mut Block) {
        let context = usize::from(block.size.w + block.size.h - 2);
        let column = block.column - self.tile.columns.start;
        let row = block.row & 31;
        if block.modes[0] == intra::DC {
            let has = |is_there: bool, of: &Palettes| usize::from(is_there && of.sizes[0] > 0);
            let above = has(block.has_above[0], &self.tile.palettes_above[column]);
            let left = has(block.has_left[0], &self.tile.palettes_beside[row]);
            let Tile { symbols, cdfs, .. } = &mut *self.tile;
            if symbols.flag(&mut cdfs.palette_y[context][above + left]) {
                let size = symbols.symbol(&mut cdfs.palette_sizes[0][context]) + 2;
                block.palettes.sizes[0] = size;
                block.palettes.colors[0] = self.colors(block, 0, size);
            }
        }
        if block.has_chroma && block.modes[1] == intra::DC {
            let has_luma = usize::from(block.palettes.sizes[0] > 0);
            let Tile { symbols, cdfs, .. } = &mut *self.tile;
            if symbols.flag(&mut cdfs.palette_uv[has_luma]) {
                let size = symbols.symbol(&mut cdfs.palette_sizes[1][context]) + 2;
                block.palettes.sizes[1] = size;
                block.palettes.colors[1] = self.colors(block, 1, size);
                block.palettes.colors[2] = self.last_colors(size);
            }
        }
    }

    /// The colours of luma or of the first chroma plane, which rise.
    fn colors(&mut self, block: &Block, plane: usize, size: usize) -> [u16; 8] {
        // get_palette_cache.
        let mut cache: Vec<u16> = Vec::with_capacity(16);
        let above = &self.tile.palettes_above[block.column - self.tile.columns.start];
        let left = &self.tile.palettes_beside[block.row & 31];
        for (is_there, of) in [
            (block.has_above[0] && !block.row.is_multiple_of(16), above),
            (block.has_left[0], left),
        ] {
            if is_there {
                cache.extend(&of.colors[plane][..of.sizes[plane]]);
            }
        }
        cache.sort_unstable();
        cache.dedup();
        let symbols = &mut self.tile.symbols;
        let depth = u32::from(self.sequence.color.depth);
        let most = (1u32 << depth) - 1;
        let mut colors = [0; 8];
        let mut count = 0;
        for color in cache {
            if count == size {
                break;
            }
            if symbols.bit() {
                colors[count] = color;
                count += 1;
            }
        }
        if count < size {
            let mut last = symbols.literal(depth);
            colors[count] = last as u16;
            count += 1;
            // Two colours of luma are never the same.
            let least = u32::from(plane == 0);
            let mut bits = 0;
            if count < size {
                bits = depth - 3 + symbols.literal(2);
            }
            while count < size {
                last = (last + symbols.literal(bits) + least).min(most);
                colors[count] = last as u16;
                count += 1;
                let rest = (1 << depth) - last - least;
                bits = bits.min(ceil_log2(rest));
            }
        }
        colors[..size].sort_unstable();
        colors
    }

    /// The colours of the second chroma plane.
    fn last_colors(&mut self, size: usize) -> [u16; 8] {
        let symbols = &mut self.tile.symbols;
        let depth = u32::from(self.sequence.color.depth);
        let mut colors = [0; 8];
        if !symbols.bit() {
            for color in &mut colors[..size] {
                *color = symbols.literal(depth) as u16;
            }
            return colors;
        }
        let bits = depth - 4 + symbols.literal(2);
        let count = 1 << depth;
        let mut last = symbols.literal(depth) as i32;
        colors[0] = last as u16;
        for color in &mut colors[1..size] {
            let delta = symbols.literal(bits) as i32;
            let is_below = delta != 0 && symbols.bit();
            last += if is_below { -delta } else { delta };
            last += if last < 0 { count } else { 0 };
            last -= if last >= count { count } else { 0 };
            last = last.clamp(0, count - 1);
            *color = last as u16;
        }
        colors
    }

    /// Leaves the block's palettes for the next ones beside and below it.
    pub fn keeps_palettes(&mut self, block: &Block) {
        let [across, down] = block.size.units();
        let column = block.column - self.tile.columns.start;
        self.tile.palettes_above[column..column + across].fill(block.palettes);
        let row = block.row & 31;
        self.tile.palettes_beside[row..row + down].fill(block.palettes);
    }

    /// palette_tokens.
    pub fn color_indices(&mut self, block: &Block) {
        let frame = [self.picture.across, self.picture.down];
        let shown = [frame[0] - block.column, frame[1] - block.row].map(|units| units * 4);
        for kind in 0..2 {
            let size = block.palettes.sizes[kind];
            if size == 0 {
                continue;
            }
            let by = self.subsampling(kind);
            let whole = block.size.samples();
            // A side of chroma that would have two samples has two of the block before as well.
            let side =
                |of: usize, i: usize| (of >> by[i]) + if whole[i] >> by[i] < 4 { 2 } else { 0 };
            let sides: [usize; 2] = std::array::from_fn(|i| side(whole[i], i));
            let there: [usize; 2] = std::array::from_fn(|i| side(whole[i].min(shown[i]), i));
            let Tile {
                symbols,
                cdfs,
                color_maps,
                ..
            } = &mut *self.tile;
            let map = &mut color_maps[kind];
            map[0] = symbols.ns(size as u32) as u8;
            for i in 1..there[0] + there[1] - 1 {
                let last = i.min(there[0] - 1);
                for x in (i.saturating_sub(there[1] - 1)..=last).rev() {
                    let y = i - x;
                    let (order, context) = neighbours(map, x, y);
                    let cdfs = &mut cdfs.color_indices[kind];
                    let which = color_index(symbols, cdfs, size, context);
                    map[y * 64 + x] = order[which];
                }
            }
            for row in map.chunks_mut(64).take(there[1]) {
                let last = row[there[0] - 1];
                row[there[0]..sides[0]].fill(last);
            }
            let last = (there[1] - 1) * 64;
            for y in there[1]..sides[1] {
                map.copy_within(last..last + sides[0], y * 64);
            }
        }
    }

    /// §7.11.4 "Palette prediction process".
    pub fn predict_from_palette(
        &mut self,
        block: &Block,
        plane: usize,
        [x, y]: [usize; 2],
        [inside_x, inside_y]: [usize; 2],
        size: Size,
    ) {
        let map = &self.tile.color_maps[plane.min(1)];
        let colors = &block.palettes.colors[plane];
        let of = &mut self.picture.planes[plane];
        let [w, h] = size.samples();
        for i in 0..h {
            let to = &mut of.samples[(y + i) * of.stride + x..][..w];
            let from = &map[(inside_y + i) * 64 + inside_x..][..w];
            for (to, which) in to.iter_mut().zip(from) {
                *to = colors[usize::from(*which)];
            }
        }
    }
}

fn ceil_log2(of: u32) -> u32 {
    match of {
        0..2 => 0,
        _ => (of - 1).ilog2() + 1,
    }
}

/// get_palette_color_context: the colours in the order in which the neighbours of a sample make them likely, and the context.
fn neighbours(map: &[u8], x: usize, y: usize) -> ([u8; 8], usize) {
    let at = y * 64 + x;
    let mut found: [(u8, u8); 3] = [(0, 0); 3];
    let mut count = 0;
    let mut finds = |color: u8, score: u8| match found[..count].iter_mut().find(|f| f.0 == color) {
        Some(found) => found.1 += score,
        None => {
            found[count] = (color, score);
            count += 1;
        }
    };
    if x > 0 {
        finds(map[at - 1], 2);
    }
    if x > 0 && y > 0 {
        finds(map[at - 65], 1);
    }
    if y > 0 {
        finds(map[at - 64], 2);
    }
    let found = &mut found[..count];
    // The highest score first, and of the same scores the lower colour.
    found.sort_unstable_by_key(|(color, score)| (8 - score, *color));
    let mut order = [0; 8];
    let mut rest = (0..8).filter(|color| found.iter().all(|f| f.0 != *color));
    for (i, to) in order.iter_mut().enumerate() {
        *to = match found.get(i) {
            Some(found) => found.0,
            None => rest.next().unwrap_or(0),
        };
    }
    let hash: u8 = found.iter().zip([1, 2, 2]).map(|(f, by)| f.1 * by).sum();
    // Palette_Color_Context.
    let context = match hash {
        2 => 0,
        5 => 4,
        6 => 3,
        7 => 2,
        _ => {
            debug_assert_eq!(hash, 8);
            1
        }
    };
    (order, context)
}

fn color_index(
    symbols: &mut Symbols,
    cdfs: &mut super::cdfs::ColorIndices,
    size: usize,
    context: usize,
) -> usize {
    match size {
        2 => symbols.symbol(&mut cdfs.0[context]),
        3 => symbols.symbol(&mut cdfs.1[context]),
        4 => symbols.symbol(&mut cdfs.2[context]),
        5 => symbols.symbol(&mut cdfs.3[context]),
        6 => symbols.symbol(&mut cdfs.4[context]),
        7 => symbols.symbol(&mut cdfs.5[context]),
        _ => symbols.symbol(&mut cdfs.6[context]),
    }
}
