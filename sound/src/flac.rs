//! RFC 9639 Free Lossless Audio Codec: a frame, which needs no other.

use crate::bits::Bits;
use crate::{Sound, Wrong};

pub struct Flac {
    /// §8.2 Streaminfo: what a frame has that does not say so itself.
    rate: u32,
    depth: u32,
}

/// §9.1.3 Channels Bits: how two of them stand for the left one and the right one.
#[derive(Clone, Copy, PartialEq)]
enum Pairs {
    Apart,
    LeftSide,
    SideRight,
    MidSide,
}

struct Header {
    /// Samples of each channel.
    size: usize,
    rate: u32,
    channels: usize,
    pairs: Pairs,
    depth: u32,
}

/// Up to 33 bits, of which the first is the sign.
fn signed(bits: &mut Bits<'_>, count: u32) -> i64 {
    let high = count.min(20);
    let all = u64::from(bits.take(high)) << (count - high) | u64::from(bits.take(count - high));
    ((all << (64 - count)) as i64) >> (64 - count)
}

/// Zeros up to a one.
fn unary(bits: &mut Bits<'_>) -> Result<u32, Wrong> {
    let mut count = 0;
    loop {
        let next = bits.peek(24);
        if next != 0 {
            let zeros = next.leading_zeros() - 8;
            bits.skip(zeros + 1);
            return Ok(count + zeros);
        }
        bits.skip(24);
        count += 24;
        if bits.is_over() {
            return Err(Wrong::Broken);
        }
    }
}

impl Flac {
    /// `info`: the content of the streaminfo metadata block.
    pub fn new(info: &[u8]) -> Result<Flac, Wrong> {
        let field = info.get(10..14).ok_or(Wrong::Broken)?;
        let mut bits = Bits::new(field);
        let rate = bits.take(20);
        bits.skip(3);
        let depth = bits.take(5) + 1;
        Ok(Flac { rate, depth })
    }

    /// §9.1 Frame Header
    fn header(&self, bits: &mut Bits<'_>) -> Result<Header, Wrong> {
        if bits.take(15) != 0x7FFC {
            return Err(Wrong::Broken);
        }
        bits.skip(1);
        let [size, rate, channels] = [(); 3].map(|()| bits.take(4));
        let depth = match bits.take(3) {
            0 => self.depth,
            3 => return Err(Wrong::Broken),
            of => [8, 12, 0, 16, 20, 24, 32][of as usize - 1],
        };
        bits.skip(1);
        // §9.1.5 Coded Number: the container says where the frame is.
        let more = (bits.take(8) as u8).leading_ones();
        bits.skip(8 * more.saturating_sub(1));
        let size = match size {
            1 => 192,
            2..=5 => 144 << size,
            6 => bits.take(8) + 1,
            7 => bits.take(16) + 1,
            8.. => 1 << size,
            _ => return Err(Wrong::Broken),
        };
        let rate = match rate {
            0 => self.rate,
            12 => bits.take(8) * 1000,
            13 => bits.take(16),
            14 => bits.take(16) * 10,
            15 => return Err(Wrong::Broken),
            of => [
                88200, 176_400, 192_000, 8000, 16000, 22050, 24000, 32000, 44100, 48000, 96000,
            ][of as usize - 1],
        };
        let (channels, pairs) = match channels {
            8 => (2, Pairs::LeftSide),
            9 => (2, Pairs::SideRight),
            10 => (2, Pairs::MidSide),
            of @ 0..8 => (of as usize + 1, Pairs::Apart),
            _ => return Err(Wrong::Broken),
        };
        // §9.1.8 Frame Header CRC: who found the frame has looked at it.
        bits.skip(8);
        Ok(Header {
            size: size as usize,
            rate,
            channels,
            pairs,
            depth,
        })
    }

    pub fn decode(&self, frame: &[u8]) -> Result<Sound, Wrong> {
        let bits = &mut Bits::new(frame);
        let header = self.header(bits)?;
        let mut all = Vec::with_capacity(header.channels);
        for channel in 0..header.channels {
            let is_side = match header.pairs {
                Pairs::Apart => false,
                Pairs::SideRight => channel == 0,
                Pairs::LeftSide | Pairs::MidSide => channel == 1,
            };
            let depth = header.depth + u32::from(is_side);
            // One of nothing but a value has few bytes for many samples, which are no more than a header can say.
            all.push(subframe(bits, header.size, depth)?);
            if bits.is_over() {
                return Err(Wrong::Broken);
            }
        }
        // §4.2 Interchannel Decorrelation
        if let (false, [one, other]) = (header.pairs == Pairs::Apart, &mut all[..]) {
            for (one, other) in one.iter_mut().zip(other) {
                let (a, b) = (*one, *other);
                (*one, *other) = match header.pairs {
                    Pairs::LeftSide => (a, a.wrapping_sub(b)),
                    Pairs::SideRight => (a.wrapping_add(b), b),
                    _ => {
                        let mid = a << 1 | b & 1;
                        (mid.wrapping_add(b) >> 1, mid.wrapping_sub(b) >> 1)
                    }
                };
            }
        }
        let whole = 1.0 / (1u64 << (header.depth - 1)) as f64;
        // A prediction of a stranger's may go beyond the samples that there can be.
        let one = |of: &i64| (*of as f64 * whole).clamp(-1.0, 1.0) as f32;
        let float = |of: Vec<i64>| of.iter().map(one).collect();
        let mut channels: Vec<Vec<f32>> = all.into_iter().map(float).collect();
        // Those of others have one in the middle, and the one behind last.
        match channels.len() {
            4 => channels.insert(2, vec![0.0; header.size]),
            7 => channels[4..].rotate_left(1),
            _ => {}
        }
        Ok(Sound {
            rate: header.rate,
            channels,
        })
    }
}

/// §9.2 Subframes: the samples of a channel, of so many bits.
fn subframe(bits: &mut Bits<'_>, size: usize, depth: u32) -> Result<Vec<i64>, Wrong> {
    if bits.flag() {
        return Err(Wrong::Broken);
    }
    let kind = bits.take(6);
    // §9.2.2 Wasted Bits per Sample
    let wasted = if bits.flag() { unary(bits)? + 1 } else { 0 };
    let depth = depth.checked_sub(wasted).filter(|of| *of > 0);
    let depth = depth.ok_or(Wrong::Broken)?;
    let mut all = match kind {
        0 => vec![signed(bits, depth); size],
        1 => (0..size).map(|_| signed(bits, depth)).collect(),
        8..=12 => {
            const FIXED: [&[i64]; 5] = [&[], &[1], &[2, -1], &[3, -3, 1], &[4, -6, 4, -1]];
            let own = FIXED[kind as usize - 8];
            let mut all = first(bits, own.len(), size, depth)?;
            residual(bits, &mut all, own.len())?;
            predicts(&mut all, own, 0);
            all
        }
        32.. => {
            let order = kind as usize - 31;
            let mut all = first(bits, order, size, depth)?;
            let precision = bits.take(4) + 1;
            let shift = u32::try_from(signed(bits, 5)).map_err(|_| Wrong::Broken)?;
            if precision == 16 {
                return Err(Wrong::Broken);
            }
            let own: Vec<i64> = (0..order).map(|_| signed(bits, precision)).collect();
            residual(bits, &mut all, order)?;
            predicts(&mut all, &own, shift);
            all
        }
        _ => return Err(Wrong::Broken),
    };
    if wasted > 0 {
        all.iter_mut().for_each(|of| *of <<= wasted);
    }
    Ok(all)
}

/// The samples of a subframe, of which the first are there, and the others are 0 yet.
fn first(bits: &mut Bits<'_>, order: usize, size: usize, depth: u32) -> Result<Vec<i64>, Wrong> {
    if order > size {
        return Err(Wrong::Broken);
    }
    let mut all = vec![0; size];
    for to in &mut all[..order] {
        *to = signed(bits, depth);
    }
    Ok(all)
}

/// §9.2.7 Coded Residual, behind the first samples.
fn residual(bits: &mut Bits<'_>, all: &mut [i64], order: usize) -> Result<(), Wrong> {
    let wide = match bits.take(2) {
        0 => 4,
        1 => 5,
        _ => return Err(Wrong::Broken),
    };
    let parts = 1 << bits.take(4);
    let each = all.len() / parts;
    if !all.len().is_multiple_of(parts) || each < order {
        return Err(Wrong::Broken);
    }
    let mut from = order;
    for part in 1..=parts {
        let own = &mut all[from..part * each];
        from = part * each;
        let parameter = bits.take(wide);
        if parameter == (1 << wide) - 1 {
            // §9.2.7.1 Escaped Partition
            let depth = bits.take(5);
            if depth > 0 {
                own.iter_mut().for_each(|to| *to = signed(bits, depth));
            }
        } else {
            for to in own {
                let high = u64::from(unary(bits)?) << parameter;
                let low = parameter.min(16);
                let more = bits.take(parameter - low) << low | bits.take(low);
                let folded = (high | u64::from(more)) as i64;
                *to = folded >> 1 ^ -(folded & 1);
            }
        }
        if bits.is_over() {
            return Err(Wrong::Broken);
        }
    }
    Ok(())
}

/// §9.2.6 Linear Predictor Subframe: adds to each sample what those before it say.
fn predicts(all: &mut [i64], coefficients: &[i64], shift: u32) {
    let order = coefficients.len();
    if order == 0 {
        return;
    }
    let turned: Vec<i64> = coefficients.iter().rev().copied().collect();
    for at in order..all.len() {
        let before = &all[at - order..at];
        let products = before.iter().zip(&turned);
        let sum = products.fold(0i64, |sum, (of, by)| sum.wrapping_add(of.wrapping_mul(*by)));
        // No sample has more than 33 bits, whatever a stranger's bytes say.
        all[at] = all[at].wrapping_add(sum >> shift) << 30 >> 30;
    }
}
