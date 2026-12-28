//! ISO/IEC 18181-1 "Transformations": what is done to the channels of a stream before they are written, and how it is undone.

use super::Fault;
use super::bits::Bits;
use super::modular::{Around, Channel, Predictor};
use super::weighted::{Weighted, Weights};

const WRONG: Fault = Fault::Broken("a transform of channels that are not there");
/// No more channels are made of those of a picture.
const MOST: usize = 1 << 12;

pub enum Transform {
    /// "Reversible colour transform": the first of three channels, and which one it is.
    Colors(usize, u32),
    /// The numbers of one channel are places in a table of colours, of which the first are added to what is predicted.
    Palette {
        begin: usize,
        channels: usize,
        colors: usize,
        deltas: usize,
        predictor: Predictor,
    },
    /// Halves of channels, or those that stand for all of them by their sizes.
    Squeeze(Vec<Half>),
}

/// Channels that are halved: what is the mean of two stays in their place, and the differences go behind them, or behind all.
#[derive(Clone, Copy, Debug)]
pub struct Half {
    is_across: bool,
    in_place: bool,
    begin: usize,
    count: usize,
}

impl Transform {
    pub fn next(bits: &mut Bits) -> Result<Transform, Fault> {
        const CHANNEL: [(u32, u32); 4] = [(3, 0), (6, 8), (10, 72), (13, 1096)];
        Ok(match bits.read(2)? {
            0 => {
                let begin = bits.one_of(CHANNEL)? as usize;
                let kind = bits.one_of([(0, 6), (2, 0), (4, 2), (6, 10)])?;
                if kind >= 42 {
                    return Err(WRONG);
                }
                Transform::Colors(begin, kind)
            }
            1 => Transform::Palette {
                begin: bits.one_of(CHANNEL)? as usize,
                channels: bits.one_of([(0, 1), (0, 3), (0, 4), (13, 1)])? as usize,
                colors: bits.one_of([(8, 0), (10, 256), (12, 1280), (16, 5376)])? as usize,
                deltas: bits.one_of([(0, 0), (8, 1), (10, 257), (16, 1281)])? as usize,
                predictor: Predictor::of(bits.read(4)?)?,
            },
            2 => {
                let count = bits.one_of([(0, 0), (4, 1), (6, 9), (8, 41)])?;
                let half = |_| {
                    Ok(Half {
                        is_across: bits.flag()?,
                        in_place: bits.flag()?,
                        begin: bits.one_of(CHANNEL)? as usize,
                        count: bits.one_of([(0, 1), (0, 2), (0, 3), (4, 4)])? as usize,
                    })
                };
                Transform::Squeeze((0..count).map(half).collect::<Result<_, _>>()?)
            }
            _ => return Err(Fault::Broken("a transform that is none")),
        })
    }

    /// Makes of channels without their numbers those that the transform has, and says how it is undone. `with`: the weights of the stream, and
    /// how many bits a number of the picture has.
    pub fn apply(
        &self,
        channels: &mut Vec<Channel>,
        steps: &mut Vec<Step>,
        with: (Weights, u32),
    ) -> Result<(), Fault> {
        let are_alike = |channels: &[Channel], begin: usize, count: usize| {
            let all = channels.get(begin..begin + count);
            all.is_some_and(|all| all.iter().all(|of| of.is_like(&all[0])))
        };
        match self {
            Transform::Colors(begin, kind) => {
                if !are_alike(channels, *begin, 3) {
                    return Err(WRONG);
                }
                steps.push(Step::Colors(*begin, *kind));
            }
            Transform::Palette {
                begin,
                channels: count,
                colors,
                deltas,
                predictor,
            } => {
                if !are_alike(channels, *begin, *count) {
                    return Err(WRONG);
                }
                channels.drain(begin + 1..begin + count);
                channels.insert(0, Channel::new(colors + deltas, *count, None));
                steps.push(Step::Palette {
                    begin: *begin,
                    channels: *count,
                    deltas: *deltas,
                    predictor: *predictor,
                    weights: with.0,
                    depth: with.1,
                });
            }
            Transform::Squeeze(halves) => {
                let by_size;
                let halves = if halves.is_empty() {
                    by_size = halves_of(channels)?;
                    &by_size
                } else {
                    halves
                };
                for half in halves {
                    half.apply(channels)?;
                    steps.push(Step::Squeeze(*half));
                }
            }
        }
        Ok(())
    }
}

/// "Squeeze": the halves of channels that name none.
fn halves_of(channels: &[Channel]) -> Result<Vec<Half>, Fault> {
    const LEAST: usize = 8;
    let begin = channels.iter().take_while(|of| of.shift.is_none()).count();
    let first = channels.get(begin).ok_or(WRONG)?;
    let (mut width, mut height) = (first.width, first.height);
    let count = channels.len() - begin;
    let mut all = Vec::new();
    let is_size = |of: &Channel| (of.width, of.height) == (width, height);
    if count > 2 && is_size(&channels[begin + 1]) {
        // The channels of colour go first.
        let half = |is_across| Half {
            is_across,
            in_place: false,
            begin: begin + 1,
            count: 2,
        };
        all.extend((width > 1).then(|| half(true)));
        all.extend((height > 1).then(|| half(false)));
    }
    let half = |is_across| Half {
        is_across,
        in_place: true,
        begin,
        count,
    };
    if width <= height && height > LEAST {
        all.push(half(false));
        height = height.div_ceil(2);
    }
    while width > LEAST || height > LEAST {
        if width > LEAST {
            all.push(half(true));
            width = width.div_ceil(2);
        }
        if height > LEAST {
            all.push(half(false));
            height = height.div_ceil(2);
        }
    }
    Ok(all)
}

impl Half {
    /// Where the differences of the first of its channels go, of so many.
    fn behind(&self, all: usize) -> usize {
        if self.in_place {
            self.begin + self.count
        } else {
            all
        }
    }

    fn apply(&self, channels: &mut Vec<Channel>) -> Result<(), Fault> {
        let own = channels
            .get(self.begin..self.begin + self.count)
            .ok_or(WRONG)?;
        let is_none = own[0].shift.is_none();
        if own[self.count - 1].shift.is_none() != is_none
            || is_none && !self.in_place
            || own.iter().any(Channel::is_empty)
        {
            return Err(WRONG);
        }
        let behind = self.behind(channels.len());
        for i in 0..self.count {
            let of = &mut channels[self.begin + i];
            if let Some(shift) = &mut of.shift {
                shift[usize::from(!self.is_across)] += 1;
                if shift[0].max(shift[1]) > 31 {
                    return Err(WRONG);
                }
            }
            let mut other = Channel::new(of.width, of.height, of.shift);
            let (side, less) = if self.is_across {
                (&mut of.width, &mut other.width)
            } else {
                (&mut of.height, &mut other.height)
            };
            *less = *side / 2;
            *side -= *less;
            channels.insert(behind + i, other);
        }
        if channels.len() > MOST {
            return Err(Fault::Broken("more channels than there are"));
        }
        Ok(())
    }
}

/// How a transform is undone once the channels have their numbers.
pub enum Step {
    Colors(usize, u32),
    Palette {
        begin: usize,
        channels: usize,
        deltas: usize,
        predictor: Predictor,
        weights: Weights,
        depth: u32,
    },
    Squeeze(Half),
}

impl Step {
    pub fn undo(&self, channels: &mut Vec<Channel>) {
        match self {
            Step::Colors(begin, kind) => colors(&mut channels[*begin..begin + 3], *kind),
            Step::Squeeze(half) => {
                let behind = half.behind(channels.len() - half.count);
                let others: Vec<Channel> = channels.drain(behind..behind + half.count).collect();
                for (of, other) in channels[half.begin..].iter_mut().zip(others) {
                    *of = if half.is_across {
                        across(of, &other)
                    } else {
                        down(of, &other)
                    };
                }
            }
            Step::Palette {
                begin,
                channels: count,
                deltas,
                predictor,
                weights,
                depth,
            } => {
                let table = channels.remove(0);
                let places = std::mem::take(&mut channels[*begin]);
                let of = |c| {
                    let table = Table {
                        own: if table.is_empty() { &[] } else { table.row(c) },
                        c,
                        depth: (*depth).min(24),
                    };
                    table.channel(&places, (*deltas, *predictor), *weights)
                };
                let made: Vec<Channel> = (0..*count).map(of).collect();
                channels.splice(*begin..begin + 1, made);
            }
        }
    }
}

/// "Reversible colour transform".
fn colors(of: &mut [Channel], kind: u32) {
    let (order, how) = (kind as usize / 7, kind % 7);
    let [a, b, c] = of else {
        unreachable!("three channels")
    };
    let all = a.data.iter_mut().zip(&mut b.data).zip(&mut c.data);
    for ((a, b), c) in all {
        let (x, y, z) = (*a, *b, *c);
        [*a, *b, *c] = match how {
            0 => break,
            6 => {
                let t = x.wrapping_sub(z >> 1);
                let green = z.wrapping_add(t);
                let blue = t.wrapping_sub(y >> 1);
                [blue.wrapping_add(y), green, blue]
            }
            _ => {
                let z = if how & 1 == 1 { z.wrapping_add(x) } else { z };
                let y = match how >> 1 {
                    0 => y,
                    1 => y.wrapping_add(x),
                    _ => y.wrapping_add(x.wrapping_add(z) >> 1),
                };
                [x, y, z]
            }
        };
    }
    let mut own = [a, b, c].map(std::mem::take);
    let turn = [
        order % 3,
        (order + 1 + order / 3) % 3,
        (order + 2 - order / 3) % 3,
    ];
    for (own, to) in own.iter_mut().zip(turn) {
        of[to] = std::mem::take(own);
    }
}

/// "Tendency": how much of a difference what stands around says already.
#[inline]
fn tendency(before: i64, here: i64, next: i64) -> i64 {
    let (left, right) = (2 * (before - here), 2 * (here - next));
    let mut off = 0;
    if before >= here && here >= next {
        off = (4 * before - 3 * next - here + 6) / 12;
        if off - (off & 1) > left {
            off = left + 1;
        }
        if off + (off & 1) > right {
            off = right;
        }
    } else if before <= here && here <= next {
        off = (4 * before - 3 * next - here - 6) / 12;
        if off + (off & 1) < left {
            off = left - 1;
        }
        if off - (off & 1) < right {
            off = right;
        }
    }
    off
}

/// Two numbers by their mean and their difference, of what stands before them and the mean behind them.
#[inline]
fn two(mean: i32, off: i32, next: i32, before: i32) -> [i32; 2] {
    let mean = i64::from(mean);
    let off = i64::from(off) + tendency(before.into(), mean, next.into());
    let first = mean + off / 2;
    [first as i32, (first - off) as i32]
}

fn across(means: &Channel, offs: &Channel) -> Channel {
    let shift = means.shift.map(|[across, down]| [across - 1, down]);
    let mut made = Channel::new(means.width + offs.width, means.height, shift);
    made.make();
    for y in 0..made.height {
        let (mean, off) = (means.row(y), offs.row(y));
        let row = &mut made.data[y * made.width..][..made.width];
        let mut before = mean[0];
        let (pairs, last) = row.as_chunks_mut::<2>();
        for (x, pair) in pairs.iter_mut().enumerate() {
            let next = mean.get(x + 1).copied().unwrap_or(mean[x]);
            *pair = two(mean[x], off[x], next, before);
            before = pair[1];
        }
        if let [last] = last {
            *last = mean[mean.len() - 1];
        }
    }
    made
}

fn down(means: &Channel, offs: &Channel) -> Channel {
    let shift = means.shift.map(|[across, down]| [across, down - 1]);
    let width = means.width;
    let mut made = Channel::new(width, means.height + offs.height, shift);
    made.make();
    for y in 0..offs.height {
        let (mean, off) = (means.row(y), offs.row(y));
        let next = if y + 1 < means.height {
            means.row(y + 1)
        } else {
            mean
        };
        let (above, rest) = made.data.split_at_mut(2 * y * width);
        let before = if y == 0 {
            mean
        } else {
            &above[(2 * y - 1) * width..]
        };
        let (first, second) = rest[..2 * width].split_at_mut(width);
        for x in 0..width {
            [first[x], second[x]] = two(mean[x], off[x], next[x], before[x]);
        }
    }
    if means.height > offs.height {
        let last = made.data.len() - width;
        made.data[last..].copy_from_slice(means.row(means.height - 1));
    }
    made
}

/// "Delta palette": what is added for the places below 0, each and its negative.
#[rustfmt::skip]
static DELTAS: [[i16; 3]; 72] = [
    [0, 0, 0], [4, 4, 4], [11, 0, 0], [0, 0, -13], [0, -12, 0], [-10, -10, -10], [-18, -18, -18], [-27, -27, -27], [-18, -18, 0],
    [0, 0, -32], [-32, 0, 0], [-37, -37, -37], [0, -32, -32], [24, 24, 45], [50, 50, 50], [-45, -24, -24], [-24, -45, -45], [0, -24, -24],
    [-34, -34, 0], [-24, 0, -24], [-45, -45, -24], [64, 64, 64], [-32, 0, -32], [0, -32, 0], [-32, 0, 32], [-24, -45, -24], [45, 24, 45],
    [24, -24, -45], [-45, -24, 24], [80, 80, 80], [64, 0, 0], [0, 0, -64], [0, -64, -64], [-24, -24, 45], [96, 96, 96], [64, 64, 0],
    [45, -24, -24], [34, -34, 0], [112, 112, 112], [24, -45, -45], [45, 45, -24], [0, -32, 32], [24, -24, 45], [0, 96, 96], [45, -24, 24],
    [24, -45, -24], [-24, -45, 24], [0, -64, 0], [96, 0, 0], [128, 128, 128], [64, 0, 64], [144, 144, 144], [96, 96, 0], [-36, -36, 36],
    [45, -24, -45], [45, -45, -24], [0, 0, -96], [0, 128, 128], [0, 96, 0], [45, 24, -45], [-128, 0, 0], [24, -45, 24], [-45, 24, -45],
    [64, 0, -64], [64, -64, -64], [96, 0, 96], [45, -45, 24], [24, 45, -45], [64, 64, -64], [128, 128, 0], [0, 0, -128], [-24, 45, -45],
];

/// The colours of one channel, `c`: its own, and behind and before them those that every table has.
struct Table<'a> {
    own: &'a [i32],
    c: usize,
    depth: u32,
}

impl Table<'_> {
    fn color(&self, place: i32) -> i32 {
        const STEP: usize = 4;
        const FINER: usize = 5;
        if let Some(of) = usize::try_from(place).ok().and_then(|of| self.own.get(of)) {
            return *of;
        }
        if self.c > 2 {
            return 0;
        }
        let part = |of: usize| ((of as u64 * ((1u64 << self.depth) - 1)) / 4) as i32;
        let Some(behind) = place
            .checked_sub(self.own.len() as i32)
            .filter(|_| place >= 0)
        else {
            let place = (-(i64::from(place) + 1)) as usize % (2 * DELTAS.len() - 1);
            let off = i32::from(DELTAS[place.div_ceil(2)][self.c]);
            let off = off << self.depth.saturating_sub(8);
            return if place % 2 == 0 { -off } else { off };
        };
        let behind = behind as usize;
        let cube = STEP.pow(3);
        if behind < cube {
            return part(behind / STEP.pow(self.c as u32) % STEP)
                + (1 << self.depth.saturating_sub(3));
        }
        part((behind - cube) / FINER.pow(self.c as u32) % FINER)
    }

    fn channel(
        &self,
        places: &Channel,
        (deltas, by): (usize, Predictor),
        weights: Weights,
    ) -> Channel {
        let mut made = Channel::new(places.width, places.height, places.shift);
        if by == Predictor::Zero {
            made.data = places
                .data
                .iter()
                .map(|of| self.color((*of).max(0)))
                .collect();
            return made;
        }
        made.make();
        let width = made.width;
        let mut weighted = (by == Predictor::Weighted).then(|| Weighted::new(weights, width));
        for y in 0..made.height {
            let (above, rest) = made.data.split_at_mut(y * width);
            let further = &above[y.saturating_sub(2) * width..][..if y > 1 { width } else { 0 }];
            let above = &above[y.saturating_sub(1) * width..];
            let row = &mut rest[..width];
            for (x, place) in places.row(y).iter().enumerate() {
                let color = self.color(*place);
                let around = Around::at(row, above, further, x);
                let predicted = weighted.as_mut().map_or(0, |by| by.predict(x, &around).0);
                row[x] = match i64::from(*place) < deltas as i64 {
                    true => (around.predicted(by, predicted) + i64::from(color)) as i32,
                    false => color,
                };
                if let Some(by) = &mut weighted {
                    by.learn(x, row[x]);
                }
            }
            if let Some(by) = &mut weighted {
                by.ends_row();
            }
        }
        made
    }
}
