//! §7.3.5.3.3 Residual block CABAC syntax.

use super::cabac::Arithmetic;
use super::tables::{LAST_8X8, SIGNIFICANT_8X8};

/// `ctxBlockCat`, Table 9-42: the DC and the AC of Intra_16x16, a block of luma, the DC and the AC of chroma, and a block of 8x8.
pub const DC: usize = 0;
pub const AC: usize = 1;
pub const FOUR: usize = 2;
pub const CHROMA_DC: usize = 3;
pub const CHROMA_AC: usize = 4;
pub const EIGHT: usize = 5;

/// Tables 9-34 and 9-40 of a frame: where the contexts of each category begin for `coded_block_flag`, `significant_coeff_flag`,
/// `last_significant_coeff_flag` and `coeff_abs_level_minus1`.
pub const CODED: [usize; 5] = [85, 89, 93, 97, 101];
const SIGNIFICANT: [usize; 6] = [105, 120, 134, 149, 152, 402];
const LAST: [usize; 6] = [166, 181, 195, 210, 213, 417];
const LEVEL: [usize; 6] = [227, 237, 247, 257, 266, 426];

impl Arithmetic<'_> {
    /// The levels of a block of `MOST` coefficients that has some, each with its place in the scan: how many there are.
    #[inline]
    pub fn block<const CAT: usize, const MOST: usize>(
        &mut self,
        mut gives: impl FnMut(usize, i32),
    ) -> usize {
        let mut places = [0u8; 64];
        let (mut count, mut at) = (0, 0);
        // §9.3.3.1.3 by the place, which the last coefficient alone has no flags of.
        loop {
            if at == MOST - 1 {
                places[count] = at as u8;
                count += 1;
                break;
            }
            let (one, other) = match CAT {
                CHROMA_DC => (at.min(2), at.min(2)),
                EIGHT => (SIGNIFICANT_8X8[at].into(), LAST_8X8[at].into()),
                _ => (at, at),
            };
            if self.bit(SIGNIFICANT[CAT] + one) {
                places[count & 63] = at as u8;
                count += 1;
                if self.bit(LAST[CAT] + other) {
                    break;
                }
            }
            at += 1;
        }
        // How many of them were 1, and how many more than that.
        let (mut ones, mut larger) = (0, 0);
        let base = LEVEL[CAT];
        for place in places[..count.min(64)].iter().rev() {
            let context = if larger > 0 { 0 } else { (1 + ones).min(4) };
            let mut level = 1;
            if self.bit(base + context) {
                let most = if CAT == CHROMA_DC { 3 } else { 4 };
                let context = base + 5 + larger.min(most);
                level = 2;
                while level < 15 && self.bit(context) {
                    level += 1;
                }
                if level == 15 {
                    level += self.long(0);
                }
                larger += 1;
            } else {
                ones += 1;
            }
            let level = if self.even() { -level } else { level };
            gives(usize::from(*place), level);
        }
        count
    }

    /// §9.3.2.3 the suffix of a UEGk binarization: an Exp-Golomb code of this order.
    pub fn long(&mut self, mut order: u32) -> i32 {
        let mut all = 0;
        while order < 24 && self.even() {
            all += 1 << order;
            order += 1;
        }
        for i in (0..order).rev() {
            all += i32::from(self.even()) << i;
        }
        all
    }
}
