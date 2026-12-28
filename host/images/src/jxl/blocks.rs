//! "VarDCT" (ISO/IEC 18181-1, Annex I): a picture as blocks of coefficients. Its lowest frequencies are a picture eight times smaller, coded as
//! whole numbers are, and the rest a stream for each group and pass.

use super::Fault;
use super::Fault::Broken;
use super::bits::Bits;
use super::dct::{self, AREA, ORDERS, Scratch, Shape};
use super::entropy::{Code, Symbols, context_map, signed, width_of};
use super::header::{Filter, Frame, ORDER_CONTEXTS, permutation};
use super::modular::{self, Channel, Tree};
use super::plane::{Plane, Strength};
use super::weights::{self, Table};

/// So many blocks share how much of the luma a chroma has.
const TILE: usize = 8;

/// "LfQuantFactors".
pub const LOWEST: [f32; 3] = [1.0 / 4096.0, 1.0 / 512.0, 1.0 / 256.0];

/// "LF channel correlation parameters": how much of Y is in X and in B.
#[derive(Clone, Copy, Debug)]
pub struct Correlation {
    factor: u32,
    base: [f32; 2],
    lowest: [i32; 2],
}

impl Default for Correlation {
    fn default() -> Correlation {
        Correlation {
            factor: 84,
            base: [0.0, 1.0],
            lowest: [0, 0],
        }
    }
}

impl Correlation {
    fn next(bits: &mut Bits) -> Result<Correlation, Fault> {
        if bits.flag()? {
            return Ok(Correlation::default());
        }
        let factor = bits.one_of([(0, 84), (0, 256), (8, 2), (16, 258)])?;
        let base: [f32; 2] = bits.floats()?;
        if base.iter().any(|of| of.abs() > 4.0) {
            return Err(Broken("a correlation of colours"));
        }
        let lowest = [bits.read(8)? as i32 - 128, bits.read(8)? as i32 - 128];
        Ok(Correlation {
            factor,
            base,
            lowest,
        })
    }

    fn of(&self, own: [i32; 2]) -> [f32; 2] {
        [0, 1].map(|i| self.base[i] + own[i] as f32 / self.factor as f32)
    }

    pub fn lowest(&self) -> [f32; 2] {
        self.of(self.lowest)
    }
}

/// "HF block context".
struct Contexts {
    /// What parts the lowest frequencies of X, Y and B, and what the steps.
    lowest: [Vec<i32>; 3],
    steps: Vec<u32>,
    map: Vec<u8>,
    count: usize,
}

const NONZERO_CONTEXTS: usize = 37;
const ZERO_CONTEXTS: usize = 458;
/// What a count and a place come to at most, which only those of a damaged stream do.
const MOST_ZERO_CONTEXTS: usize = 474;

#[rustfmt::skip]
const USUAL_CONTEXTS: [u8; 39] = [
    0, 1, 2, 2, 3, 3, 4, 5, 6, 6, 6, 6, 6,
    7, 8, 9, 9, 10, 11, 12, 13, 14, 14, 14, 14, 14,
    7, 8, 9, 9, 10, 11, 12, 13, 14, 14, 14, 14, 14,
];

impl Contexts {
    fn next(bits: &mut Bits) -> Result<Contexts, Fault> {
        if bits.flag()? {
            return Ok(Contexts {
                lowest: Default::default(),
                steps: Vec::new(),
                map: USUAL_CONTEXTS.to_vec(),
                count: 15,
            });
        }
        let mut lowest = <[Vec<i32>; 3]>::default();
        for of in &mut lowest {
            for _ in 0..bits.read(4)? {
                of.push(signed(bits.one_of([
                    (4, 0),
                    (8, 16),
                    (16, 272),
                    (32, 65_808),
                ])?));
            }
        }
        let mut steps = Vec::new();
        for _ in 0..bits.read(4)? {
            steps.push(bits.one_of([(2, 0), (3, 4), (5, 12), (8, 44)])? + 1);
        }
        let parts = lowest.iter().map(|of| of.len() + 1).product::<usize>() * (steps.len() + 1);
        if parts > 64 {
            return Err(Broken("too many kinds of blocks"));
        }
        let map = context_map(bits, 3 * ORDERS * parts)?;
        let count = usize::from(map.iter().copied().max().unwrap_or(0)) + 1;
        if count > 16 {
            return Err(Broken("too many contexts of blocks"));
        }
        Ok(Contexts {
            lowest,
            steps,
            map,
            count,
        })
    }

    /// How many a stream of coefficients has.
    fn all(&self) -> usize {
        self.count * (NONZERO_CONTEXTS + ZERO_CONTEXTS)
    }

    /// Between which of the thresholds a block's lowest frequencies are.
    fn part(&self, of: [i32; 3]) -> u8 {
        let above = |i: usize| self.lowest[i].iter().filter(|than| of[i] > **than).count();
        let part = above(0) * (self.lowest[2].len() + 1) + above(2);
        (part * (self.lowest[1].len() + 1) + above(1)) as u8
    }

    fn of_block(&self, part: u8, step: u32, order: usize, c: usize) -> usize {
        let above = self.steps.iter().filter(|than| step > **than).count();
        let parts = self.lowest.iter().map(|of| of.len() + 1).product::<usize>();
        let of = [1, 0, 2][c] * ORDERS + order;
        usize::from(self.map[(of * (self.steps.len() + 1) + above) * parts + usize::from(part)])
    }

    fn of_count(&self, near: usize, block: usize) -> usize {
        let near = match near {
            0..8 => near,
            8..64 => 4 + near / 2,
            _ => 36,
        };
        near * self.count + block
    }
}

/// What the first section says of all blocks.
pub struct Global {
    /// "Global scale": what a step of one is, one by it.
    scale: u32,
    lowest_scale: u32,
    lowest: [f32; 3],
    contexts: Contexts,
    pub correlation: Correlation,
}

impl Global {
    pub fn next(bits: &mut Bits, lowest: [f32; 3]) -> Result<Global, Fault> {
        Ok(Global {
            scale: bits.one_of([(11, 1), (11, 2049), (12, 4097), (16, 8193)])?,
            lowest_scale: bits.one_of([(0, 16), (5, 1), (8, 1), (16, 1)])?,
            lowest,
            contexts: Contexts::next(bits)?,
            correlation: Correlation::next(bits)?,
        })
    }

    pub fn scale(&self) -> f32 {
        65_536.0 / self.scale as f32
    }

    /// What a step of the lowest frequencies is.
    fn lowest(&self) -> [f32; 3] {
        let scale = 65_536.0 / (self.scale as f32 * self.lowest_scale as f32);
        self.lowest.map(|of| of * scale)
    }
}

/// What the group's sections say of each of its blocks.
#[derive(Clone, Copy, Debug)]
pub struct Block {
    /// The kind of the block it is the first of, or that it is of another.
    pub kind: Option<u8>,
    pub is_there: bool,
    /// Between which thresholds its lowest frequencies are.
    part: u8,
    pub sharpness: u8,
    pub step: u16,
}

/// A frame's blocks.
pub struct Blocks {
    pub width: usize,
    pub all: Vec<Block>,
    /// How much of the luma X and B have, for each tile.
    tiles: Vec<[i8; 2]>,
    /// The lowest frequencies of X, Y and B.
    pub lowest: [Plane; 3],
}

impl Blocks {
    pub fn new(frame: &Frame) -> Blocks {
        let [width, height] = frame.blocks();
        let none = Block {
            kind: None,
            is_there: false,
            part: 0,
            sharpness: 0,
            step: 0,
        };
        Blocks {
            width,
            all: vec![none; width * height],
            tiles: vec![[0; 2]; width.div_ceil(TILE) * height.div_ceil(TILE)],
            lowest: frame
                .shifts
                .map(|[x, y]| Plane::new(width >> x, height >> y)),
        }
    }
}

/// A part of a grid: where it is, and how large.
#[derive(Clone, Copy, Debug)]
pub struct Part {
    pub x: usize,
    pub y: usize,
    pub width: usize,
    pub height: usize,
}

impl Part {
    /// One of the parts with a side of `side` that something of a size has.
    pub fn of(which: usize, side: usize, [width, height]: [usize; 2]) -> Part {
        let across = width.div_ceil(side);
        let (x, y) = (which % across * side, which / across * side);
        Part {
            x,
            y,
            width: side.min(width - x),
            height: side.min(height - y),
        }
    }
}

/// "LF coefficients" of a group.
pub fn read_lowest(
    bits: &mut Bits,
    frame: &Frame,
    global: &Global,
    tree: Option<&Tree>,
    group: usize,
    to: &mut Blocks,
) -> Result<(), Fault> {
    let finer = 1.0 / (1 << bits.read(2)?) as f32;
    let part = Part::of(group, 1 << frame.group, frame.blocks());
    // Y is the first.
    let channel = |c: usize| {
        let [x, y] = frame.shifts[c];
        Channel::new(part.width >> x, part.height >> y, Some([0; 2]))
    };
    let mut channels = vec![channel(1), channel(0), channel(2)];
    modular::whole(bits, tree, 1 + group, &mut channels, 8)?;
    let [y, x, b] = &channels[..] else {
        unreachable!("a stream ends with the channels it began with")
    };
    let steps = global.lowest().map(|of| of * finer);
    if !frame.is_subsampled() {
        let more = global.correlation.lowest();
        for row in 0..part.height {
            let to = to
                .lowest
                .each_mut()
                .map(|of| &mut of.row_mut(part.y + row)[part.x..]);
            let [to_x, to_y, to_b] = to;
            for (i, ((x, y), b)) in x
                .row(row)
                .iter()
                .zip(y.row(row))
                .zip(b.row(row))
                .enumerate()
            {
                let luma = *y as f32 * steps[1];
                to_y[i] = luma;
                to_x[i] = luma * more[0] + *x as f32 * steps[0];
                to_b[i] = luma * more[1] + *b as f32 * steps[2];
            }
        }
    } else {
        for (c, of) in [x, y, b].into_iter().enumerate() {
            let [across, down] = frame.shifts[c];
            for row in 0..of.height {
                let to = &mut to.lowest[c].row_mut((part.y >> down) + row)[part.x >> across..];
                for (to, of) in to.iter_mut().zip(of.row(row)) {
                    *to = *of as f32 * steps[c];
                }
            }
        }
    }
    if global.contexts.lowest.iter().all(Vec::is_empty) {
        return Ok(());
    }
    for row in 0..part.height {
        for i in 0..part.width {
            let mut own = [0; 3];
            for (c, of) in [x, y, b].into_iter().enumerate() {
                let [across, down] = frame.shifts[c];
                own[c] = of.row(row >> down)[i >> across];
            }
            to.all[(part.y + row) * to.width + part.x + i].part = global.contexts.part(own);
        }
    }
    Ok(())
}

/// "HF metadata" of a group: of which kinds its blocks are, and their steps. `stream`: that of the first group.
pub fn read_kinds(
    bits: &mut Bits,
    frame: &Frame,
    tree: Option<&Tree>,
    group: usize,
    stream: usize,
    to: &mut Blocks,
) -> Result<(), Fault> {
    let part = Part::of(group, 1 << frame.group, frame.blocks());
    let area = part.width * part.height;
    let count = bits.read(width_of(area as u32))? as usize + 1;
    let tiles = [part.width.div_ceil(TILE), part.height.div_ceil(TILE)];
    let tile = Channel::new(tiles[0], tiles[1], Some([3; 2]));
    let mut channels = vec![
        tile.clone(),
        tile,
        Channel::new(count, 2, Some([0; 2])),
        Channel::new(part.width, part.height, Some([0; 2])),
    ];
    modular::whole(bits, tree, stream + group, &mut channels, 8)?;
    let row = to.width.div_ceil(TILE);
    for y in 0..tiles[1] {
        for x in 0..tiles[0] {
            let own = |c: usize| channels[c].row(y)[x].clamp(-128, 127) as i8;
            to.tiles[(part.y / TILE + y) * row + part.x / TILE + x] = [own(0), own(1)];
        }
    }
    let mut next = 0;
    let width = to.width;
    for y in 0..part.height {
        for x in 0..part.width {
            let at = (part.y + y) * width + part.x + x;
            let sharpness = channels[3].row(y)[x];
            if !(0..8).contains(&sharpness) {
                return Err(Broken("a sharpness"));
            }
            to.all[at].sharpness = sharpness as u8;
            if to.all[at].is_there {
                continue;
            }
            if next == count {
                return Err(Broken("fewer blocks than there are"));
            }
            let kind = channels[2].row(0)[next];
            let step = 1 + channels[2].row(1)[next].clamp(0, 255) as u16;
            next += 1;
            let shape = Shape::of(kind)?;
            if shape.blocks() > 1 && frame.is_subsampled() {
                return Err(Broken("a large block of few samples"));
            }
            // It may not go over a square of 32 blocks, or the group's edge.
            let ends = [x + shape.across, y + shape.down];
            let fits = |end: usize, at: usize, of: usize| end <= of.min((at / 32 + 1) * 32);
            if !fits(ends[0], x, part.width) || !fits(ends[1], y, part.height) {
                return Err(Broken("a block over an edge"));
            }
            for (i, at) in (0..shape.down)
                .flat_map(|y| (0..shape.across).map(move |x| at + y * width + x))
                .enumerate()
            {
                let of = &mut to.all[at];
                if of.is_there {
                    return Err(Broken("a block over another"));
                }
                (of.is_there, of.step) = (true, step);
                of.kind = (i == 0).then_some(kind as u8);
            }
        }
    }
    Ok(())
}

/// "Pass": the orders and the code of a pass's coefficients.
struct Pass {
    /// For each kind of order, those of X, Y and B, where they are not the natural one.
    orders: Vec<Option<Vec<u32>>>,
    code: Code,
}

/// What the section for all groups' coefficients says.
pub struct Coefficients {
    tables: [Option<Table>; weights::TABLES],
    /// How many sets of contexts a pass has, of which a group states its own.
    sets: usize,
    passes: Vec<Pass>,
}

impl Coefficients {
    /// `stream`: that of the first table which is a picture.
    pub fn next(
        bits: &mut Bits,
        frame: &Frame,
        global: &Global,
        tree: Option<&Tree>,
        stream: usize,
    ) -> Result<Coefficients, Fault> {
        let tables = weights::read(bits, tree, stream)?;
        let [across, down] = frame.groups();
        let sets = bits.read(width_of((across * down) as u32))? as usize + 1;
        let mut passes = Vec::new();
        for _ in 0..frame.passes() {
            let used = bits.one_of([(0, 0x5f), (0, 0x13), (0, 0), (ORDERS as u32, 0)])?;
            let orders = orders(bits, used)?;
            let count = sets * global.contexts.all();
            let mut code = Code::next(bits, count)?;
            code.widen(count + MOST_ZERO_CONTEXTS - ZERO_CONTEXTS);
            passes.push(Pass { orders, code });
        }
        Ok(Coefficients {
            tables,
            sets,
            passes,
        })
    }

    fn table(&self, which: usize) -> &Table {
        self.tables[which]
            .as_ref()
            .unwrap_or_else(|| weights::usual(which))
    }
}

/// "HF coefficient orders".
fn orders(bits: &mut Bits, used: u32) -> Result<Vec<Option<Vec<u32>>>, Fault> {
    let mut all = vec![None; 3 * ORDERS];
    if used == 0 {
        return Ok(all);
    }
    let code = Code::next(bits, ORDER_CONTEXTS)?;
    let mut symbols = Symbols::new(&code, bits, 0)?;
    for order in (0..ORDERS).filter(|i| used >> i & 1 == 1) {
        let (long, short) = dct::sides(order);
        let natural = dct::natural(order);
        for of in &mut all[3 * order..][..3] {
            let own = permutation(bits, &code, &mut symbols, natural.len(), long * short)?;
            *of = Some(own.iter().map(|i| natural[*i as usize]).collect());
        }
    }
    symbols.end(&code, bits)?;
    Ok(all)
}

/// How many coefficients that are none a block may have before one more, and which context that makes.
#[rustfmt::skip]
const BY_PLACE: [u8; 64] = [
    0, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 15, 16, 16, 17, 17, 18, 18, 19, 19, 20, 20, 21, 21, 22, 22,
    23, 23, 23, 23, 24, 24, 24, 24, 25, 25, 25, 25, 26, 26, 26, 26, 27, 27, 27, 27, 28, 28, 28, 28, 29, 29, 29, 29, 30, 30, 30, 30,
];
#[rustfmt::skip]
const BY_LEFT: [u16; 64] = [
    0, 0, 62, 124, 124, 186, 186, 186, 186, 246, 246, 246, 246, 304, 304, 304, 304, 304, 304, 304, 304, 360, 360, 360, 360, 360, 360, 360,
    360, 360, 360, 360, 360, 412, 412, 412, 412, 412, 412, 412, 412, 412, 412, 412, 412, 412, 412, 412, 412, 412, 412, 412, 412, 412, 412,
    412, 412, 412, 412, 412, 412, 412, 412, 412,
];

/// A group's coefficients, block behind block, for X, Y and B.
pub struct Group {
    all: [Vec<i32>; 3],
    /// Whether a block has any, by its place among those of the group.
    has: Vec<[bool; 3]>,
}

impl Group {
    pub fn new(frame: &Frame, group: usize) -> Group {
        let part = Part::of(group, 1 << (frame.group - 3), frame.blocks());
        let count = part.width * part.height;
        Group {
            all: [0; 3].map(|_| vec![0; count * AREA]),
            has: vec![[false; 3]; count],
        }
    }

    /// "HF coefficients": adds what a pass has.
    pub fn read(
        &mut self,
        bits: &mut Bits,
        frame: &Frame,
        (global, of): (&Global, &Coefficients),
        blocks: &Blocks,
        (group, pass): (usize, usize),
    ) -> Result<(), Fault> {
        let part = Part::of(group, 1 << (frame.group - 3), frame.blocks());
        let set = bits.read(width_of(of.sets as u32))? as usize;
        if set >= of.sets {
            return Err(Broken("a set of contexts that is none"));
        }
        let contexts = &global.contexts;
        let first = set * contexts.all();
        let shift = frame.pass_shift(pass);
        let Pass { orders, code } = &of.passes[pass];
        let mut symbols = Symbols::new(code, bits, 0)?;
        // How many coefficients the blocks above have, by the columns of the channel.
        let mut above = [[0u8; 32]; 3];
        let mut next = 0;
        for y in 0..part.height {
            for x in 0..part.width {
                let block = &blocks.all[(part.y + y) * blocks.width + part.x + x];
                let Some(kind) = block.kind else {
                    continue;
                };
                let shape = Shape::of(kind.into())?;
                let (count, at) = (shape.blocks(), next);
                next += count;
                let log = count.ilog2();
                for c in [1, 0, 2] {
                    let [across, down] = frame.shifts[c];
                    let (own_x, own_y) = (x >> across, y >> down);
                    if own_x << across != x || own_y << down != y {
                        continue;
                    }
                    let above = &mut above[c];
                    let near = match (own_x, own_y) {
                        (0, 0) => 32,
                        (0, _) => above[0].into(),
                        (_, 0) => above[own_x - 1].into(),
                        _ => {
                            (usize::from(above[own_x]) + usize::from(above[own_x - 1])).div_ceil(2)
                        }
                    };
                    let own = contexts.of_block(block.part, block.step.into(), shape.order, c);
                    let mut left =
                        symbols.read(code, bits, first + contexts.of_count(near, own)) as usize;
                    if left > count * (AREA - 1) {
                        return Err(Broken("more coefficients than a block has"));
                    }
                    above[own_x..own_x + shape.across].fill(left.div_ceil(count) as u8);
                    if left == 0 {
                        continue;
                    }
                    self.has[at][c] = true;
                    let all = &mut self.all[c][at * AREA..][..count * AREA];
                    let order = match &orders[3 * shape.order + c] {
                        Some(own) => own,
                        None => dct::natural(shape.order),
                    };
                    let zeros = first + contexts.count * NONZERO_CONTEXTS + ZERO_CONTEXTS * own;
                    let mut before = usize::from(left <= count * AREA / 16);
                    for (k, place) in order.iter().enumerate().skip(count) {
                        let by_left = usize::from(BY_LEFT[left.div_ceil(count) & 63]);
                        let context =
                            zeros + by_left + 2 * usize::from(BY_PLACE[k >> log]) + before;
                        let value = symbols.read(code, bits, context);
                        before = usize::from(value != 0);
                        if value == 0 {
                            continue;
                        }
                        let of = &mut all[*place as usize];
                        *of = of.wrapping_add(signed(value) << shift);
                        left -= 1;
                        if left == 0 {
                            break;
                        }
                    }
                    if left != 0 {
                        return Err(Broken("fewer coefficients than were said"));
                    }
                }
                symbols.check(bits)?;
            }
        }
        symbols.end(code, bits)
    }

    /// Makes the group's samples. `steps`: the image's "quant biases".
    pub fn samples(
        &self,
        frame: &Frame,
        (global, of): (&Global, &Coefficients),
        steps: &[f32; 4],
        blocks: &Blocks,
        group: usize,
        (scratch, planes): (&mut Scratch, &mut [Plane; 3]),
    ) -> Result<(), Fault> {
        let part = Part::of(group, 1 << (frame.group - 3), frame.blocks());
        let times = frame
            .steps
            .map(|of| weights::power(1.0 / 1.25, of as f32 - 2.0));
        let times = [times[0], 1.0, times[1]];
        let tiles = blocks.width.div_ceil(TILE);
        let mut made: [Vec<f32>; 3] = Default::default();
        let mut low = Vec::new();
        let mut next = 0;
        for y in 0..part.height {
            for x in 0..part.width {
                let (column, row) = (part.x + x, part.y + y);
                let block = &blocks.all[row * blocks.width + column];
                let Some(kind) = block.kind else {
                    continue;
                };
                let shape = Shape::of(kind.into())?;
                let (count, at) = (shape.blocks(), next);
                next += count;
                let len = count * AREA;
                let [more_x, more_b] =
                    blocks.tiles[row / TILE * tiles + column / TILE].map(i32::from);
                let more = global.correlation.of([more_x, more_b]);
                let more = [more[0], 0.0, more[1]];
                let table = of.table(shape.table);
                let step = global.scale() / f32::from(block.step);
                for c in [1, 0, 2] {
                    let [across, down] = frame.shifts[c];
                    let (own_x, own_y) = (column >> across, row >> down);
                    if own_x << across != column || own_y << down != row {
                        continue;
                    }
                    let mut to = std::mem::take(&mut made[c]);
                    to.clear();
                    to.resize(len, 0.0);
                    if self.has[at][c] {
                        let step = step * times[c];
                        let all = self.all[c][at * AREA..].iter().zip(&table[c * len..]);
                        for (to, (value, weight)) in to.iter_mut().zip(all) {
                            let of = *value as f32;
                            // Those of one step were nearer to nothing than those of more.
                            let near = if value.unsigned_abs() < 2 {
                                of * steps[c]
                            } else {
                                of - steps[3] / of
                            };
                            *to = near * (weight * step);
                        }
                    }
                    if c != 1 && self.has[at][1] && more[c] != 0.0 {
                        for (to, luma) in to.iter_mut().zip(&made[1]) {
                            *to += more[c] * luma;
                        }
                    }
                    made[c] = to;
                }
                for c in 0..3 {
                    let [across, down] = frame.shifts[c];
                    let (own_x, own_y) = (column >> across, row >> down);
                    if own_x << across != column || own_y << down != row {
                        continue;
                    }
                    low.clear();
                    for y in 0..shape.down {
                        low.extend_from_slice(
                            &blocks.lowest[c].row(own_y + y)[own_x..][..shape.across],
                        );
                    }
                    scratch.samples(&shape, &mut made[c], &mut low);
                    for (y, of) in made[c].chunks(shape.across * 8).enumerate() {
                        planes[c].row_mut(own_y * 8 + y)[own_x * 8..][..of.len()]
                            .copy_from_slice(of);
                    }
                }
            }
        }
        Ok(())
    }
}

/// What one by a strength is where nothing is smoothed.
pub const SMOOTHEST: f32 = -1.171_572_9;

impl Blocks {
    /// "Edge-preserving filter": how much each block is smoothed.
    pub fn strength(&self, global: &Global, filter: &Filter) -> Strength {
        let scale = 1.0 / global.scale();
        let of = |block: &Block| {
            let step = filter.of_step / (scale * f32::from(block.step) * SMOOTHEST);
            1.0 / (step * filter.sharpness[usize::from(block.sharpness)]).min(-1e-4)
        };
        Strength::Blocks(self.width, self.all.iter().map(of).collect())
    }

    /// "Adaptive LF smoothing": the lowest frequencies are made alike where they differ by less than their steps.
    fn smoothed(of: [&Plane; 3], steps: [f32; 3]) -> [Plane; 3] {
        const SIDE: f32 = 0.203_451_4;
        const CORNER: f32 = 0.033_482_92;
        const OWN: f32 = 1.0 - 4.0 * (SIDE + CORNER);
        let mut to = of.map(Plane::clone);
        let (width, height) = (of[0].width, of[0].height);
        if width <= 2 || height <= 2 {
            return to;
        }
        for y in 1..height - 1 {
            let rows = of.map(|of| [of.row(y - 1), of.row(y), of.row(y + 1)]);
            for x in 1..width - 1 {
                let mut off = 0.5f32;
                let made = [0, 1, 2].map(|c| {
                    let [above, row, below] = rows[c];
                    let corner = above[x - 1] + above[x + 1] + below[x - 1] + below[x + 1];
                    let side = row[x - 1] + row[x + 1] + above[x] + below[x];
                    let made = corner * CORNER + side * SIDE + row[x] * OWN;
                    off = off.max(((row[x] - made) / steps[c]).abs());
                    made
                });
                let part = (3.0 - 4.0 * off).max(0.0);
                for c in 0..3 {
                    let own = rows[c][1][x];
                    to[c].row_mut(y)[x] = (made[c] - own) * part + own;
                }
            }
        }
        to
    }

    /// `is_apart`: the colours have not the same number of samples, so each is by itself.
    pub fn smooth(&mut self, global: &Global, is_apart: bool) {
        let steps = global.lowest();
        self.lowest = match is_apart {
            false => Blocks::smoothed(self.lowest.each_ref(), steps),
            true => [0, 1, 2].map(|c| {
                let [one, ..] = Blocks::smoothed([&self.lowest[c]; 3], [steps[c]; 3]);
                one
            }),
        };
    }
}

impl Correlation {
    /// Where no tile says more.
    pub fn usual(&self) -> [f32; 2] {
        self.of([0, 0])
    }
}
