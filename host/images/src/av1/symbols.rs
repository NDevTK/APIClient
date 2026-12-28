//! The symbol decoder (AV1 §8.2 "Parsing process for symbol decoder").
//!
//! SymbolValue is held with the bits that follow it: the window's upper 16 bits are the value, and those that were not read
//! are ones, which is what a missing bit counts as.

use std::ops::Range;
use std::sync::Arc;

pub struct Symbols {
    bytes: Arc<[u8]>,
    /// The bytes of the tile that are not in the window.
    rest: Range<usize>,
    window: u64,
    range: u32,
    /// How many bits of the window beyond the value were read, or below zero how many of the value's were not.
    count: i32,
    /// Whether what is read changes what the next symbols are taken for: disable_cdf_update is 0.
    adapts: bool,
}

impl Symbols {
    /// init_symbol, over a tile's bytes.
    pub fn new(bytes: Arc<[u8]>, tile: Range<usize>, adapts: bool) -> Symbols {
        let mut symbols = Symbols {
            bytes,
            rest: tile,
            window: (1 << 63) - 1,
            range: 1 << 15,
            count: -15,
            adapts,
        };
        symbols.fill();
        symbols
    }

    fn fill(&mut self) {
        let mut shift = 40 - self.count;
        while shift >= 0 {
            let Some(at) = self.rest.next() else {
                // Every further bit is a one that is there already.
                self.count = i32::MAX / 2;
                return;
            };
            self.window ^= u64::from(self.bytes[at]) << shift;
            shift -= 8;
        }
        self.count = 40 - shift;
    }

    /// Takes the part from `from` to `to` of the range.
    #[inline]
    fn takes(&mut self, from: u32, to: u32) {
        self.window -= u64::from(from) << 48;
        let range = to - from;
        let bits = range.leading_zeros() - 16;
        self.range = range << bits;
        self.window = self.window << bits | ((1 << bits) - 1);
        self.count -= bits as i32;
        if self.count < 0 {
            self.fill();
        }
    }

    /// read_symbol of a symbol with N values, whose frequencies are `cdf` as defaults.rs has them.
    #[inline]
    pub fn symbol<const N: usize>(&mut self, cdf: &mut [u16; N]) -> usize {
        let value = (self.window >> 48) as u32;
        let part = self.range >> 8;
        let (mut from, mut to, mut symbol) = (self.range, 0, N);
        for (i, up_to) in cdf[..N - 1].iter().enumerate() {
            to = from;
            let rest = (1 << 15) - u32::from(*up_to);
            from = ((part * (rest >> 6)) >> 1) + 4 * (N - 1 - i) as u32;
            if value >= from {
                symbol = i;
                break;
            }
        }
        if symbol == N {
            (from, to, symbol) = (0, from, N - 1);
        }
        self.takes(from, to);
        if self.adapts {
            adapt(cdf, symbol);
        }
        symbol
    }

    /// A symbol of two values.
    #[inline]
    pub fn flag(&mut self, cdf: &mut [u16; 2]) -> bool {
        self.symbol(cdf) == 1
    }

    /// One of two values, whose frequency is computed and not learned.
    pub fn flag_of(&mut self, up_to: u16) -> bool {
        let adapts = std::mem::replace(&mut self.adapts, false);
        let flag = self.flag(&mut [up_to, 0]);
        self.adapts = adapts;
        flag
    }

    /// read_bool.
    #[inline]
    pub fn bit(&mut self) -> bool {
        let half = ((self.range >> 8) << 7) + 4;
        let is_set = ((self.window >> 48) as u32) < half;
        match is_set {
            true => self.takes(0, half),
            false => self.takes(half, self.range),
        }
        is_set
    }

    /// L(n).
    pub fn literal(&mut self, n: u32) -> u32 {
        (0..n).fold(0, |value, _| value << 1 | u32::from(self.bit()))
    }

    /// NS(n).
    pub fn ns(&mut self, n: u32) -> u32 {
        let w = n.ilog2() + 1;
        let m = (1 << w) - n;
        let v = self.literal(w - 1);
        match v < m {
            true => v,
            false => (v << 1) - m + self.literal(1),
        }
    }
}

/// How a read symbol changes its frequencies, the last of which counts how often one was read.
#[inline]
fn adapt<const N: usize>(cdf: &mut [u16; N], symbol: usize) {
    let count = cdf[N - 1];
    let rate = 3 + u32::from(count > 15) + u32::from(count > 31) + N.ilog2().min(2);
    for (i, up_to) in cdf[..N - 1].iter_mut().enumerate() {
        match i < symbol {
            true => *up_to -= *up_to >> rate,
            false => *up_to += ((1 << 15) - *up_to) >> rate,
        }
    }
    cdf[N - 1] = (count + 1).min(32);
}
