//! §9.3 CABAC parsing process for slice data: the decoding engine and the contexts.

use super::tables::{CONTEXTS, NEXT_LPS, RANGE_LPS};

/// What a context stands at: twice the state, and one more where the likely value is 1.
type Context = u8;

/// Table 9-45 for both values: what a context stands at behind a likely value and behind an unlikely one.
const NEXT: [[u8; 2]; 128] = {
    let mut all = [[0; 2]; 128];
    let mut at = 0;
    while at < 128 {
        let (state, likely) = (at / 2, at % 2);
        let more = if state < 62 { state + 1 } else { state };
        let other = if state == 0 { 1 - likely } else { likely };
        all[at] = [(2 * more + likely) as u8, 2 * NEXT_LPS[state] + other as u8];
        at += 1;
    }
    all
};

pub struct Arithmetic<'a> {
    bytes: &'a [u8],
    next: usize,
    /// `codIOffset` with so many bits behind it that were read ahead.
    offset: u64,
    ahead: u32,
    range: u32,
    contexts: [Context; 460],
}

impl<'a> Arithmetic<'a> {
    /// §9.3.1 Initialization process, for a slice of this kind (0 for I, or `cabac_init_idc` and one more) and quantizer.
    pub fn new(bytes: &'a [u8], kind: usize, quantizer: i32) -> Arithmetic<'a> {
        let contexts = CONTEXTS[kind].map(|[m, n]| {
            let (m, n) = (i32::from(m), i32::from(n));
            let state = (((m * quantizer.clamp(0, 51)) >> 4) + n).clamp(1, 126);
            match state {
                0..=63 => 2 * (63 - state) as u8,
                _ => 2 * (state - 64) as u8 + 1,
            }
        });
        let mut new = Arithmetic {
            bytes,
            next: 0,
            offset: 0,
            ahead: 0,
            range: 0,
            contexts,
        };
        new.begins(0);
        new
    }

    /// §9.3.1.2 Initialization process for the arithmetic decoding engine, at a byte.
    pub fn begins(&mut self, at: usize) {
        self.next = at;
        self.range = 510;
        self.offset = 0;
        self.ahead = 0;
        // Nine bits belong to the offset.
        for _ in 0..4 {
            self.offset = self.offset << 8 | u64::from(self.byte());
        }
        self.ahead = 32 - 9;
    }

    /// The first whole byte behind the bits that the offset had, where the samples of an I_PCM macroblock begin.
    pub fn at(&self) -> usize {
        (8 * self.next - self.ahead as usize).div_ceil(8)
    }

    #[inline]
    fn byte(&mut self) -> u8 {
        let byte = self.bytes.get(self.next).copied().unwrap_or(0);
        self.next += 1;
        byte
    }

    /// It has read far more than there is.
    pub fn is_over(&self) -> bool {
        self.next > self.bytes.len() + 16
    }

    #[inline(always)]
    fn fills(&mut self) {
        if self.ahead < 16 {
            let four = self.bytes.get(self.next..self.next + 4);
            let four = match four {
                Some(four) => u32::from_be_bytes(four.try_into().expect("four bytes")),
                None => (0..4).fold(0, |all, i| {
                    let byte = self.bytes.get(self.next + i).copied().unwrap_or(0);
                    all << 8 | u32::from(byte)
                }),
            };
            self.next += 4;
            self.offset = self.offset << 32 | u64::from(four);
            self.ahead += 32;
        }
    }

    /// §9.3.3.2.1 Arithmetic decoding process for a binary decision, by the context of this number.
    #[inline(always)]
    pub fn bit(&mut self, context: usize) -> bool {
        self.fills();
        let kept = &mut self.contexts[context];
        let state = usize::from(*kept & 127);
        let unlikely = u32::from(RANGE_LPS[state / 2][(self.range >> 6 & 3) as usize]);
        let range = self.range - unlikely;
        let scaled = u64::from(range) << self.ahead;
        let is_unlikely = self.offset >= scaled;
        *kept = NEXT[state][usize::from(is_unlikely)];
        let range = if is_unlikely {
            self.offset -= scaled;
            unlikely
        } else {
            range
        };
        // §9.3.3.2.2 Renormalization process: 256 at least.
        let shift = range.leading_zeros() - 23;
        self.range = range << shift;
        self.ahead -= shift;
        (state % 2 == 1) != is_unlikely
    }

    /// §9.3.3.2.3 Bypass decoding process.
    #[inline(always)]
    pub fn even(&mut self) -> bool {
        self.fills();
        self.ahead -= 1;
        let scaled = u64::from(self.range) << self.ahead;
        let is_one = self.offset >= scaled;
        if is_one {
            self.offset -= scaled;
        }
        is_one
    }

    /// §9.3.3.2.4 Decoding process for binary decisions before termination.
    pub fn ends(&mut self) -> bool {
        self.fills();
        self.range -= 2;
        let scaled = u64::from(self.range) << self.ahead;
        if self.offset >= scaled {
            return true;
        }
        let shift = self.range.leading_zeros() - 23;
        self.range <<= shift;
        self.ahead -= shift;
        false
    }

    /// So many whole bytes behind the end that was said, and the engine begins anew behind them.
    pub fn passes(&mut self, count: usize) -> Option<&'a [u8]> {
        let at = self.at();
        let bytes = self.bytes.get(at..at + count);
        self.begins(at + count);
        bytes
    }

    /// `mvd_l0` or `mvd_l1` of an axis whose contexts begin there, by the sum of those beside it: a UEG3 binarization with a sign, whose first nine
    /// bits have contexts.
    pub fn difference(&mut self, base: usize, sum: u32) -> i32 {
        let near = usize::from(sum > 2) + usize::from(sum > 32);
        if !self.bit(base + near) {
            return 0;
        }
        let (mut all, mut context) = (1, 3);
        while all < 9 && self.bit(base + context) {
            context = (context + 1).min(6);
            all += 1;
        }
        if all == 9 {
            all += self.long(3);
        }
        if self.even() { -all } else { all }
    }

    /// Table 9-37, `sub_mb_type` of P.
    pub fn part_of_p(&mut self) -> u32 {
        if self.bit(21) {
            0
        } else if !self.bit(22) {
            1
        } else {
            3 - u32::from(self.bit(23))
        }
    }

    /// The same of B.
    pub fn part_of_b(&mut self) -> u32 {
        if !self.bit(36) {
            return 0;
        }
        if !self.bit(37) {
            return 1 + u32::from(self.bit(39));
        }
        let mut kind = 3;
        if self.bit(38) {
            if self.bit(39) {
                return 11 + u32::from(self.bit(39));
            }
            kind = 7;
        }
        kind += 2 * u32::from(self.bit(39));
        kind + u32::from(self.bit(39))
    }
}
