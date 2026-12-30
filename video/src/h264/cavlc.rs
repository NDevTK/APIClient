//! §9.2 CAVLC parsing process for transform coefficient levels.

use super::bits::Bits;
use super::tables::{COEFF_TOKEN, RUN_BEFORE, TOTAL_ZEROS, TOTAL_ZEROS_DC};
use crate::Wrong;

/// What a code stands for, and how many bits it has: none for one that is no code.
type Found = [u8; 2];

/// Codes by how many zeros they begin with and the three bits behind the first 1.
type ByZeros = [[Found; 8]; 16];

/// Table 9-5: a coefficient token is four times the number of coefficients and the number of trailing ones.
const TOKENS: [ByZeros; 3] = {
    let mut all = [[[[0; 2]; 8]; 16]; 3];
    let mut class = 0;
    while class < 3 {
        let mut i = 0;
        while i < 17 * 4 {
            let [code, long] = COEFF_TOKEN[class][i / 4][i % 4];
            if long > 0 {
                let whole = (code as u16) << (16 - long);
                let zeros = whole.leading_zeros();
                let behind = long as u32 - zeros - 1;
                assert!(behind <= 3, "no more bits than three behind the first 1");
                let first = ((whole as u32) << (zeros + 1) >> 13 & 7) as usize;
                let mut j = 0;
                while j < 1 << (3 - behind) {
                    all[class][zeros as usize][first + j] = [i as u8, long];
                    j += 1;
                }
            }
            i += 1;
        }
        class += 1;
    }
    all
};

/// Those of the fourth class, by six bits, and those of the DC of chroma, by eight.
const SIX: [Found; 64] = spread(
    COEFF_TOKEN[3].as_flattened().first_chunk::<68>().unwrap(),
    6,
);
const TOKENS_DC: [Found; 256] = spread(
    COEFF_TOKEN[4].as_flattened().first_chunk::<68>().unwrap(),
    8,
);

const fn spread<const N: usize, const M: usize>(of: &[[u8; 2]; M], bits: u32) -> [Found; N] {
    let mut all = [[0; 2]; N];
    let mut i = 0;
    while i < M {
        let [code, long] = of[i];
        if long > 0 {
            let first = (code as usize) << (bits - long as u32);
            let mut j = 0;
            while j < 1 << (bits - long as u32) {
                all[first + j] = [i as u8, long];
                j += 1;
            }
        }
        i += 1;
    }
    all
}

/// Tables 9-7 and 9-8, by the next nine bits.
const ZEROS: [[Found; 512]; 15] = {
    let mut all = [[[0; 2]; 512]; 15];
    let mut i = 0;
    while i < 15 {
        all[i] = spread(&TOTAL_ZEROS[i], 9);
        i += 1;
    }
    all
};
const ZEROS_DC: [[Found; 8]; 3] = [
    spread(&TOTAL_ZEROS_DC[0], 3),
    spread(&TOTAL_ZEROS_DC[1], 3),
    spread(&TOTAL_ZEROS_DC[2], 3),
];

/// Table 9-10 for up to six zeros that are left, by the next three bits.
const RUNS: [[Found; 8]; 6] = {
    let mut all = [[[0; 2]; 8]; 6];
    let mut i = 0;
    while i < 6 {
        all[i] = spread(&RUN_BEFORE[i], 3);
        i += 1;
    }
    all
};

/// The class of Table 9-5 for a block whose neighbours have so many coefficients as the mean, or for the DC of chroma.
pub enum Near {
    Of(u8),
    ChromaDc,
}

/// §7.3.5.3.2 "Residual block CAVLC syntax" of a block of `MOST` coefficients: gives each with its place in the scan, and says how many there are.
#[inline]
pub fn block<const MOST: usize>(
    bits: &mut Bits<'_>,
    near: Near,
    mut gives: impl FnMut(usize, i32),
) -> Result<u8, Wrong> {
    let class = match near {
        Near::Of(0 | 1) => 0,
        Near::Of(2 | 3) => 1,
        Near::Of(4..=7) => 2,
        Near::Of(_) => 3,
        Near::ChromaDc => 4,
    };
    let next = bits.peek(16);
    let [token, long] = match class {
        3 => SIX[(next >> 10) as usize],
        4 => TOKENS_DC[(next >> 8) as usize],
        class => {
            let zeros = (next | 1).leading_zeros() - 16;
            let first = next << (zeros + 1) >> 13 & 7;
            TOKENS[class][zeros as usize][first as usize]
        }
    };
    if long == 0 {
        return Err(Wrong::Broken);
    }
    bits.skip(long.into());
    let (count, ones) = (usize::from(token / 4), usize::from(token % 4));
    if count == 0 {
        return Ok(0);
    }
    if count > MOST {
        return Err(Wrong::Broken);
    }
    let mut levels = [0i32; 16];
    for level in levels.iter_mut().take(ones) {
        *level = 1 - 2 * bits.read(1) as i32;
    }
    // §9.2.2.1 Parsing process for level_prefix, and the level.
    let mut suffix = u32::from(count > 10 && ones < 3);
    for (i, level) in levels.iter_mut().enumerate().take(count).skip(ones) {
        let zeros = bits.peek(32).leading_zeros();
        if zeros > 25 {
            return Err(Wrong::Broken);
        }
        bits.skip(zeros + 1);
        let mut code = (zeros.min(15) << suffix) as i32;
        let long = match zeros {
            14 if suffix == 0 => 4,
            15.. => zeros - 3,
            _ => suffix,
        };
        code += bits.read(long) as i32;
        if zeros >= 15 && suffix == 0 {
            code += 15;
        }
        if zeros >= 16 {
            code += (1 << (zeros - 3)) - 4096;
        }
        if i == ones && ones < 3 {
            code += 2;
        }
        *level = match code % 2 {
            0 => (code + 2) >> 1,
            _ => (-code - 1) >> 1,
        };
        suffix = suffix.max(1);
        if suffix < 6 && level.abs() > 3 << (suffix - 1) {
            suffix += 1;
        }
    }
    let mut left = 0;
    if count < MOST {
        let [zeros, long] = match MOST {
            4 => ZEROS_DC[count - 1][bits.peek(3) as usize],
            _ => ZEROS[count - 1][bits.peek(9) as usize],
        };
        if long == 0 {
            return Err(Wrong::Broken);
        }
        bits.skip(long.into());
        left = usize::from(zeros);
    }
    let mut at = left + count;
    if at > MOST {
        return Err(Wrong::Broken);
    }
    for (i, level) in levels.iter().enumerate().take(count) {
        at -= 1;
        gives(at, *level);
        if left > 0 && i + 1 < count {
            let next = bits.peek(11);
            let (run, long) = match (left, next >> 8) {
                (1..=6, next) => {
                    let [run, long] = RUNS[left - 1][next as usize];
                    (usize::from(run), u32::from(long))
                }
                (_, 0) => {
                    let zeros = next.leading_zeros() - 21;
                    (zeros as usize + 4, zeros + 1)
                }
                (_, next) => (7 - next as usize, 3),
            };
            if run > left {
                return Err(Wrong::Broken);
            }
            bits.skip(long);
            (at, left) = (at - run, left - run);
        }
    }
    Ok(count as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Bits of the examples, from the highest on.
    fn bits(of: &str) -> Vec<u8> {
        let bits: Vec<u8> = of
            .bytes()
            .filter(|of| *of != b' ')
            .map(|of| of - b'0')
            .collect();
        let byte = |of: &[u8]| (0..8).fold(0, |all, i| all << 1 | of.get(i).copied().unwrap_or(0));
        bits.chunks(8).map(byte).collect()
    }

    fn read(of: &str) -> Vec<i32> {
        let bytes = bits(of);
        let mut all = vec![0; 16];
        let gives = |at: usize, level| all[at] = level;
        block::<16>(&mut Bits::new(&bytes), Near::Of(0), gives).expect("a block");
        all
    }

    #[test]
    fn a_block_is_what_its_codes_say() {
        // Five coefficients, three of them trailing ones; their signs; the levels 1 and 3; three zeros, and where they are.
        let one = read("0000100 011 1 0010 111 10 1 1 011");
        assert_eq!(one[..8], [0, 3, 0, 1, -1, -1, 0, 1]);
    }
}
