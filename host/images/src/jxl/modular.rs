//! ISO/IEC 18181-1 "Modular": channels of whole numbers, each predicted from those around it by what a tree of questions about them says, behind
//! transforms that are undone once all are there.

use super::Fault;
use super::bits::Bits;
use super::entropy::{Code, Symbols, signed};
use super::transforms::{Step, Transform};
use super::weighted::{Weighted, Weights};

const TREE: Fault = Fault::Broken("a tree of predictions");

/// Whole numbers of a part of a picture.
#[derive(Clone, Debug, Default)]
pub struct Channel {
    pub width: usize,
    pub height: usize,
    /// How many times it is halved in each direction, or none for a palette and the like, which are no part of the picture.
    pub shift: Option<[u32; 2]>,
    /// The rows, one behind the other, once they are made.
    pub data: Vec<i32>,
}

impl Channel {
    pub fn new(width: usize, height: usize, shift: Option<[u32; 2]>) -> Channel {
        Channel {
            width,
            height,
            shift,
            data: Vec::new(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.width == 0 || self.height == 0
    }

    pub fn is_like(&self, other: &Channel) -> bool {
        (self.width, self.height, self.shift) == (other.width, other.height, other.shift)
    }

    pub fn make(&mut self) {
        self.data.resize(self.width * self.height, 0);
    }

    pub fn row(&self, y: usize) -> &[i32] {
        &self.data[y * self.width..][..self.width]
    }
}

#[derive(Clone, Copy, Debug)]
enum Node {
    /// Above the value the first of two nodes, one behind the other, and else the second.
    Question {
        property: u8,
        value: i32,
        next: u32,
    },
    Leaf(Leaf),
}

#[derive(Clone, Copy, Debug)]
struct Leaf {
    predictor: Predictor,
    offset: i32,
    multiplier: u32,
    context: u32,
}

/// "Predictors", by their numbers.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Predictor {
    Zero,
    West,
    North,
    WestAndNorth,
    Select,
    Gradient,
    Weighted,
    NorthEast,
    NorthWest,
    WestWest,
    WestAndNorthWest,
    NorthAndNorthWest,
    NorthAndNorthEast,
    All,
}

impl Predictor {
    pub fn of(number: u32) -> Result<Predictor, Fault> {
        use Predictor::*;
        const ALL_OF: [Predictor; 14] = [
            Zero,
            West,
            North,
            WestAndNorth,
            Select,
            Gradient,
            Weighted,
            NorthEast,
            NorthWest,
            WestWest,
            WestAndNorthWest,
            NorthAndNorthWest,
            NorthAndNorthEast,
            All,
        ];
        ALL_OF
            .get(number as usize)
            .copied()
            .ok_or(Fault::Broken("a predictor that is none"))
    }
}

/// The numbers around one that is to be predicted.
#[derive(Clone, Copy, Default)]
pub struct Around {
    pub w: i32,
    pub n: i32,
    pub nw: i32,
    pub ne: i32,
    pub nn: i32,
    pub ww: i32,
    pub nee: i32,
}

impl Around {
    /// Those of the place `x` in a row, of the two above it, which are empty where there are none.
    #[inline]
    pub fn at(row: &[i32], above: &[i32], further: &[i32], x: usize) -> Around {
        let is_first = above.is_empty();
        let w = match x {
            0 if is_first => 0,
            0 => above[0],
            _ => row[x - 1],
        };
        let n = if is_first { w } else { above[x] };
        let ne = above.get(x + 1).copied().unwrap_or(n);
        Around {
            w,
            n,
            nw: if x > 0 && !is_first { above[x - 1] } else { w },
            ne,
            nn: further.get(x).copied().unwrap_or(n),
            ww: if x > 1 { row[x - 2] } else { w },
            nee: above.get(x + 2).copied().unwrap_or(ne),
        }
    }

    pub fn gradient(&self) -> i64 {
        let [w, n, nw] = [self.w, self.n, self.nw].map(i64::from);
        (w + n - nw).clamp(w.min(n), w.max(n))
    }

    #[inline]
    pub fn predicted(&self, by: Predictor, weighted: i64) -> i64 {
        let [w, n, nw, ne] = [self.w, self.n, self.nw, self.ne].map(i64::from);
        match by {
            Predictor::Zero => 0,
            Predictor::West => w,
            Predictor::North => n,
            Predictor::WestAndNorth => (w + n) / 2,
            Predictor::Select => {
                let p = w + n - nw;
                if (p - w).abs() < (p - n).abs() { w } else { n }
            }
            Predictor::Gradient => self.gradient(),
            Predictor::Weighted => weighted,
            Predictor::NorthEast => ne,
            Predictor::NorthWest => nw,
            Predictor::WestWest => self.ww.into(),
            Predictor::WestAndNorthWest => (w + nw) / 2,
            Predictor::NorthAndNorthWest => (n + nw) / 2,
            Predictor::NorthAndNorthEast => (n + ne) / 2,
            Predictor::All => {
                let [nn, ww, nee] = [self.nn, self.ww, self.nee].map(i64::from);
                (6 * n - 2 * nn + 7 * w + ww + nee + 3 * ne + 8) / 16
            }
        }
    }
}

/// How many properties there are of a number without those of other channels, of each of which there are four more.
const OWN: usize = 16;
const OF_OTHERS: usize = 4;

/// "MA tree": which predictor and which distribution a number has.
pub struct Tree {
    nodes: Vec<Node>,
    code: Code,
}

impl Tree {
    /// `most`: how many nodes it may have.
    pub fn next(bits: &mut Bits, most: usize) -> Result<Tree, Fault> {
        let own = Code::next(bits, 6)?;
        let mut symbols = Symbols::new(&own, bits, 0)?;
        let mut nodes: Vec<Node> = Vec::new();
        let (mut left, mut leaves, mut properties) = (1usize, 0, 0);
        while left > 0 {
            if nodes.len() > most {
                return Err(Fault::Broken("a tree of more nodes than Chrome reads"));
            }
            left -= 1;
            let mut read = |context| symbols.read(&own, bits, context);
            nodes.push(match read(1) {
                0 => {
                    let predictor = Predictor::of(read(2))?;
                    let offset = signed(read(3));
                    let shift = read(4);
                    let multiplier = (u64::from(read(5)) + 1).checked_shl(shift.min(64));
                    let multiplier = multiplier.filter(|_| shift < 31);
                    let multiplier = multiplier.and_then(|of| u32::try_from(of).ok());
                    leaves += 1;
                    Node::Leaf(Leaf {
                        predictor,
                        offset,
                        multiplier: multiplier.ok_or(TREE)?,
                        context: leaves - 1,
                    })
                }
                property => {
                    let property = u8::try_from(property - 1).map_err(|_| TREE)?;
                    properties = properties.max(usize::from(property) + 1);
                    left += 2;
                    Node::Question {
                        property,
                        value: signed(read(0)),
                        next: (nodes.len() + left - 1) as u32,
                    }
                }
            });
            symbols.check(bits)?;
        }
        symbols.end(&own, bits)?;
        is_right(&nodes, properties)?;
        let code = Code::next(bits, nodes.len().div_ceil(2))?;
        Ok(Tree { nodes, code })
    }

    /// The part of it that is asked in a channel of a stream, of which the first two properties say the numbers.
    fn of(&self, stream: usize, channel: usize) -> Vec<Node> {
        let known = [channel as i32, stream as i32];
        let past = |mut at: usize| loop {
            match self.nodes[at] {
                Node::Question {
                    property: property @ (0 | 1),
                    value,
                    next,
                } => at = next as usize + usize::from(known[usize::from(property)] <= value),
                _ => return at,
            }
        };
        let mut all = vec![self.nodes[past(0)]];
        let mut at = 0;
        while at < all.len() {
            let behind = all.len() as u32;
            if let Node::Question { next, .. } = &mut all[at] {
                let of = *next as usize;
                *next = behind;
                all.push(self.nodes[past(of)]);
                all.push(self.nodes[past(of + 1)]);
            }
            at += 1;
        }
        all
    }
}

/// Whether each question of the tree may have both answers, behind those before it, and none is too deep.
fn is_right(nodes: &[Node], properties: usize) -> Result<(), Fault> {
    const DEEPEST: usize = 2048;
    let mut ranges = vec![(i32::MIN, i32::MAX); properties];
    // The nodes that are open, each with how many of its two sides were seen and what its property was before.
    let mut open: Vec<(usize, u8, (i32, i32))> = vec![(0, 0, (0, 0))];
    while let Some((at, seen, was)) = open.pop() {
        let Node::Question {
            property,
            value,
            next,
        } = nodes[at]
        else {
            continue;
        };
        let range = &mut ranges[usize::from(property)];
        let was = if seen == 0 { *range } else { was };
        let (low, high) = was;
        if low > value || high <= value || open.len() > DEEPEST {
            return Err(TREE);
        }
        *range = match seen {
            0 => (value + 1, high),
            1 => (low, value),
            _ => was,
        };
        if seen < 2 {
            open.push((at, seen + 1, was));
            open.push((next as usize + usize::from(seen), 0, was));
        }
    }
    Ok(())
}

/// "Modular sub-bitstream": what stands before the numbers of a stream.
pub struct Header {
    is_global: bool,
    weights: Weights,
    transforms: Vec<Transform>,
}

impl Header {
    pub fn next(bits: &mut Bits) -> Result<Header, Fault> {
        let is_global = bits.flag()?;
        let weights = Weights::next(bits)?;
        let count = bits.one_of([(0, 0), (0, 1), (4, 2), (8, 18)])?;
        let transforms = (0..count).map(|_| Transform::next(bits));
        Ok(Header {
            is_global,
            weights,
            transforms: transforms.collect::<Result<_, _>>()?,
        })
    }

    /// Makes of the channels of the picture those that the stream has, and answers what undoes that.
    pub fn apply(&self, channels: &mut Vec<Channel>, depth: u32) -> Result<Vec<Step>, Fault> {
        let mut steps = Vec::new();
        for transform in &self.transforms {
            transform.apply(channels, &mut steps, (self.weights, depth))?;
        }
        Ok(steps)
    }
}

/// Reads the numbers of channels, whose sizes are those of the stream. `most`: how many nodes a tree of its own may have.
pub fn read(
    bits: &mut Bits,
    header: &Header,
    global: Option<&Tree>,
    stream: usize,
    channels: &mut [Channel],
) -> Result<(), Fault> {
    let own;
    let tree = if header.is_global {
        global.ok_or(Fault::Broken("a tree that is not there"))?
    } else {
        let count: usize = channels.iter().map(|of| of.width * of.height).sum();
        own = Tree::next(bits, (1024 + count).min(1 << 20))?;
        &own
    };
    let widest = channels.iter().map(|of| of.width).max().unwrap_or(0);
    let mut symbols = Symbols::new(&tree.code, bits, widest)?;
    for i in 0..channels.len() {
        if channels[i].is_empty() {
            continue;
        }
        let nodes = tree.of(stream, i);
        let (before, rest) = channels.split_at_mut(i);
        let channel = &mut rest[0];
        channel.make();
        let asks = Asks {
            code: &tree.code,
            nodes: &nodes,
            ids: [i as i32, stream as i32],
        };
        asks.channel(bits, &mut symbols, &header.weights, before, channel)?;
    }
    symbols.end(&tree.code, bits)
}

struct Asks<'a> {
    code: &'a Code,
    nodes: &'a [Node],
    ids: [i32; 2],
}

impl Asks<'_> {
    fn channel(
        &self,
        bits: &mut Bits,
        symbols: &mut Symbols,
        weights: &Weights,
        before: &[Channel],
        channel: &mut Channel,
    ) -> Result<(), Fault> {
        let (width, code) = (channel.width, self.code);
        let is_weighted = |node: &Node| match node {
            Node::Question { property, .. } => *property == 15,
            Node::Leaf(leaf) => leaf.predictor == Predictor::Weighted,
        };
        let mut weighted = self.nodes.iter().any(is_weighted);
        let mut weighted = std::mem::take(&mut weighted).then(|| Weighted::new(*weights, width));
        let asked = self.nodes.iter().filter_map(|node| match node {
            Node::Question { property, .. } => Some(usize::from(*property) + 1),
            Node::Leaf(_) => None,
        });
        let others = asked.max().unwrap_or(0).saturating_sub(OWN);
        let others = others.div_ceil(OF_OTHERS).min(before.len());
        // Those before it that are like it, the nearest first.
        let others: Vec<&Channel> = before
            .iter()
            .rev()
            .filter(|of| of.is_like(channel))
            .take(others)
            .collect();
        let mut of = [0i32; 256];
        [of[0], of[1]] = self.ids;
        for y in 0..channel.height {
            let (above, rest) = channel.data.split_at_mut(y * width);
            let row = &mut rest[..width];
            let further = &above[y.saturating_sub(2) * width..][..if y > 1 { width } else { 0 }];
            let above = &above[y.saturating_sub(1) * width..];
            if let ([Node::Leaf(leaf)], None) = (self.nodes, &weighted) {
                // Nothing is asked.
                let own = code.of(leaf.context as usize);
                for x in 0..width {
                    let around = Around::at(row, above, further, x);
                    let value = symbols.read_signed(code, bits, own);
                    row[x] = leaf.value(value, around.predicted(leaf.predictor, 0));
                }
                symbols.check(bits)?;
                continue;
            }
            of[2] = y as i32;
            of[9] = 0;
            for x in 0..width {
                let around = Around::at(row, above, further, x);
                let Around { w, n, nw, ne, .. } = around;
                of[3] = x as i32;
                of[4] = n.wrapping_abs();
                of[5] = w.wrapping_abs();
                (of[6], of[7]) = (n, w);
                of[8] = w.wrapping_sub(of[9]);
                of[9] = w.wrapping_add(n).wrapping_sub(nw);
                of[10] = w.wrapping_sub(nw);
                of[11] = nw.wrapping_sub(n);
                of[12] = n.wrapping_sub(ne);
                of[13] = n.wrapping_sub(around.nn);
                of[14] = w.wrapping_sub(around.ww);
                let predicted = weighted.as_mut().map(|by| by.predict(x, &around));
                let (predicted, error) = predicted.unwrap_or_default();
                of[15] = error;
                for (other, of) in others.iter().zip(of[OWN..].as_chunks_mut::<OF_OTHERS>().0) {
                    let v = other.row(y)[x];
                    let above = if y > 0 { other.row(y - 1) } else { &[] };
                    let guess = match (x, y) {
                        (0, 0) => 0,
                        (0, _) => above[0].into(),
                        (_, 0) => other.row(y)[x - 1].into(),
                        _ => {
                            let around = Around {
                                w: other.row(y)[x - 1],
                                n: above[x],
                                nw: above[x - 1],
                                ..Around::default()
                            };
                            around.gradient()
                        }
                    };
                    let off = (i64::from(v) - guess) as i32;
                    *of = [v.wrapping_abs(), v, off.wrapping_abs(), off];
                }
                let mut at = 0;
                let leaf = loop {
                    match self.nodes[at] {
                        Node::Question {
                            property,
                            value,
                            next,
                        } => at = next as usize + usize::from(of[usize::from(property)] <= value),
                        Node::Leaf(leaf) => break leaf,
                    }
                };
                let own = code.of(leaf.context as usize);
                let value = symbols.read_signed(code, bits, own);
                row[x] = leaf.value(value, around.predicted(leaf.predictor, predicted));
                if let Some(by) = &mut weighted {
                    by.learn(x, row[x]);
                }
            }
            if let Some(by) = &mut weighted {
                by.ends_row();
            }
            symbols.check(bits)?;
        }
        Ok(())
    }
}

impl Leaf {
    #[inline]
    fn value(&self, read: i32, predicted: i64) -> i32 {
        (predicted + i64::from(self.offset) + i64::from(self.multiplier) * i64::from(read)) as i32
    }
}

/// A whole stream, which has nothing where the channels have nothing. `depth`: how many bits a number of the picture has.
pub fn whole(
    bits: &mut Bits,
    global: Option<&Tree>,
    stream: usize,
    channels: &mut Vec<Channel>,
    depth: u32,
) -> Result<(), Fault> {
    if channels.iter().all(Channel::is_empty) {
        return Ok(());
    }
    let header = Header::next(bits)?;
    let steps = header.apply(channels, depth)?;
    read(bits, &header, global, stream, channels)?;
    for step in steps.iter().rev() {
        step.undo(channels);
    }
    Ok(())
}
