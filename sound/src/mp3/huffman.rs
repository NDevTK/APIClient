//! §2.4.3.4.4 The lines of a granule: pairs by one of thirty books, then fours of which none is more than one, and nothing behind these.

use super::Lines;
use super::side::Granule;
use super::tables::{BOOK, BOOKS, FOURS, FOURS_FLAT, MORE, POWERS};
use crate::bits::Bits;

/// x to the power of 4/3. What the table has not lies between two of its powers of a value eight times or twice that small, to the second order.
fn power(x: u32) -> f32 {
    if x < 129 {
        return POWERS[x as usize];
    }
    let (x, by) = if x < 1024 { (x << 3, 16.0) } else { (x, 256.0) };
    let is_up = (2 * x) & 64;
    let near = (x & !63) + is_up;
    let rest = ((x & 63) as f32 - is_up as f32) / near as f32;
    let way = 1.0 + rest * (4.0 / 3.0 + rest * (2.0 / 9.0));
    POWERS[(near >> 6) as usize] * way * by
}

/// Goes through the bands, a pair of lines after the other.
struct Bands<'a> {
    bands: std::iter::Zip<std::slice::Iter<'a, u8>, std::slice::Iter<'a, f32>>,
    /// How many pairs the band has yet.
    pairs: u8,
    scale: f32,
}

impl Bands<'_> {
    /// Whether another band begins with the next pair, or none where there is no pair any more.
    fn next(&mut self) -> Option<bool> {
        let is_new = self.pairs == 0;
        if is_new {
            let (size, scale) = self.bands.next()?;
            (self.pairs, self.scale) = (size / 2, *scale);
        }
        self.pairs -= 1;
        Some(is_new)
    }
}

/// Reads them up to this bit.
pub fn lines(bits: &mut Bits<'_>, own: &Granule, scales: &[f32], ends: usize, to: &mut Lines) {
    let mut bands = Bands {
        bands: own.bands.iter().zip(scales),
        pairs: 0,
        scale: 0.0,
    };
    // Of the region: how many bands it has yet, and its book.
    let (mut region, mut left) = (0, own.regions[0]);
    let (all, _) = to.as_chunks_mut::<2>();
    let mut all = all.iter_mut();
    for pair in all.by_ref().take(own.pairs) {
        let is_new = bands.next().expect("the bands have all lines");
        while is_new && left == 0 && region < 2 {
            region += 1;
            left = own.regions.get(region).copied().unwrap_or(usize::MAX);
        }
        left -= usize::from(is_new);
        if bits.at() > ends {
            return;
        }
        let book = usize::from(own.books[region]);
        let begins = usize::from(BOOK[book]);
        let mut width = 5;
        let mut leaf = i32::from(BOOKS[begins + bits.peek(width) as usize]);
        while leaf < 0 {
            bits.skip(width);
            width = (leaf & 7) as u32;
            let at = begins as i32 + bits.peek(width) as i32 - (leaf >> 3);
            leaf = i32::from(BOOKS[at as usize]);
        }
        bits.skip((leaf >> 8) as u32);
        for (to, value) in pair.iter_mut().zip([leaf & 15, leaf >> 4 & 15]) {
            let mut value = value as u32;
            if value == 0 {
                continue;
            }
            if value == 15 {
                value += bits.take(u32::from(MORE[book]));
            }
            let is_below = bits.flag();
            let size = power(value) * bands.scale;
            *to = if is_below { -size } else { size };
        }
    }
    while let Some((one, two)) = all.next().zip(all.next()) {
        let mut leaf = match own.is_flat {
            true => FOURS_FLAT[bits.peek(4) as usize],
            false => FOURS[bits.peek(4) as usize],
        };
        if leaf & 8 == 0 {
            let width = u32::from(leaf & 3);
            let behind = bits.peek(4 + width) & ((1 << width) - 1);
            leaf = FOURS[usize::from(leaf >> 3) + behind as usize];
        }
        bits.skip(u32::from(leaf & 7));
        if bits.at() > ends {
            return;
        }
        for (at, pair) in [one, two].into_iter().enumerate() {
            if bands.next().is_none() {
                return;
            }
            for (side, to) in pair.iter_mut().enumerate() {
                if leaf & 128 >> (2 * at + side) != 0 {
                    *to = if bits.flag() {
                        -bands.scale
                    } else {
                        bands.scale
                    };
                }
            }
        }
    }
}
