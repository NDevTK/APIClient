//! zlib's inftrees.c and inftrees.h: the decoding tables inflate builds from a block's code lengths.
//!
//! A table entry (`Code`) is a root entry or a sub-table entry. `op` says what it is: 0 a literal, 16 + extra
//! bits a length or distance base, 32 + 64 the end of the block, 64 an invalid code, and otherwise (op < 16) a
//! link to a sub-table of 2^op entries at `val` from the table's start. `bits` is the code bits this entry uses.

/// MAXBITS: the longest code.
const MAXBITS: usize = 15;

/// ENOUGH_LENS and ENOUGH_DISTS: the most entries a literal/length table with a 10-bit root and a distance
/// table with a 9-bit root can take (zlib's examples/enough.c), so `codes` never runs out.
pub const ENOUGH_LENS: usize = 1332;
pub const ENOUGH_DISTS: usize = 592;
pub const ENOUGH: usize = ENOUGH_LENS + ENOUGH_DISTS;

/// code.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Code {
    pub op: u8,
    pub bits: u8,
    pub val: u16,
}

/// codetype: which alphabet a table decodes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CodeType {
    /// The code length code.
    Codes,
    Lens,
    Dists,
}

/// Length codes 257..285: base and extra bits (16 + extra; 64 or more marks an invalid code).
const LBASE: [u16; 31] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258, 0, 0,
];
const LEXT: [u16; 31] = [
    16, 16, 16, 16, 16, 16, 16, 16, 17, 17, 17, 17, 18, 18, 18, 18, 19, 19, 19, 19, 20, 20, 20, 20,
    21, 21, 21, 21, 16, 68, 193,
];
/// Distance codes 0..29: base and extra bits.
const DBASE: [u16; 32] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577, 0, 0,
];
const DEXT: [u16; 32] = [
    16, 16, 16, 16, 17, 17, 18, 18, 19, 19, 20, 20, 21, 21, 22, 22, 23, 23, 24, 24, 25, 25, 26, 26,
    27, 27, 28, 28, 29, 29, 64, 64,
];

/// inflate_table: builds the canonical Huffman decoding table of `lens` (each 0..=MAXBITS, 0 for an unused
/// symbol) at `table[*next..]`, a root of `*bits` index bits (lowered to the longest code, raised to the
/// shortest) and its sub-tables. On success `*next` moves past the table, `*bits` is the root's bits, and the
/// answer is 0. -1 for an over-subscribed or incomplete set (an incomplete one is allowed where a single code of
/// one bit is all a literal/length or distance alphabet has), and 1 when the table would exceed ENOUGH_LENS or
/// ENOUGH_DISTS. `work` holds at least `lens.len()` entries.
pub fn inflate_table(
    code_type: CodeType,
    lens: &[u16],
    table: &mut [Code],
    next: &mut usize,
    bits: &mut u32,
    work: &mut [u16],
) -> i32 {
    let mut count = [0u16; MAXBITS + 1];
    let mut offs = [0u16; MAXBITS + 1];
    for &l in lens {
        count[usize::from(l)] += 1;
    }

    // The bounds on code lengths, and the root table's size within them.
    let mut root = *bits as usize;
    let mut max = MAXBITS;
    while max >= 1 && count[max] == 0 {
        max -= 1;
    }
    root = root.min(max);
    if max == 0 {
        // No symbols at all: a table of two invalid codes, so decoding reports the error.
        let here = Code {
            op: 64,
            bits: 1,
            val: 0,
        };
        table[*next] = here;
        table[*next + 1] = here;
        *next += 2;
        *bits = 1;
        return 0;
    }
    let mut min = 1;
    while min < max && count[min] == 0 {
        min += 1;
    }
    root = root.max(min);

    // Over-subscribed or incomplete sets.
    let mut left: i32 = 1;
    for &c in &count[1..] {
        left <<= 1;
        left -= i32::from(c);
        if left < 0 {
            return -1;
        }
    }
    if left > 0 && (code_type == CodeType::Codes || max != 1) {
        return -1;
    }

    // The symbols sorted by length, by symbol within a length.
    for len in 1..MAXBITS {
        offs[len + 1] = offs[len] + count[len];
    }
    for (sym, &l) in lens.iter().enumerate() {
        if l != 0 {
            let o = &mut offs[usize::from(l)];
            work[usize::from(*o)] = sym as u16;
            *o += 1;
        }
    }

    let (base, extra, matched): (&[u16], &[u16], u32) = match code_type {
        CodeType::Codes => (&[], &[], 20),
        CodeType::Lens => (&LBASE, &LEXT, 257),
        CodeType::Dists => (&DBASE, &DEXT, 0),
    };

    // Fill the root table, then sub-tables for codes longer than root.
    let mut huff: u32 = 0;
    let mut sym = 0;
    let mut len = min;
    let start = *next;
    let mut next_table = start;
    let mut curr = root;
    let mut drop = 0;
    let mut low = u32::MAX;
    let mut used = 1usize << root;
    let mask = (used - 1) as u32;
    let too_many = |used: usize| {
        (code_type == CodeType::Lens && used > ENOUGH_LENS)
            || (code_type == CodeType::Dists && used > ENOUGH_DISTS)
    };
    if too_many(used) {
        return 1;
    }
    loop {
        let w = u32::from(work[sym]);
        let here = if w + 1 < matched {
            Code {
                op: 0,
                bits: (len - drop) as u8,
                val: work[sym],
            }
        } else if w >= matched {
            Code {
                op: extra[(w - matched) as usize] as u8,
                bits: (len - drop) as u8,
                val: base[(w - matched) as usize],
            }
        } else {
            // The end of block.
            Code {
                op: 32 + 64,
                bits: (len - drop) as u8,
                val: 0,
            }
        };

        // Replicate the entry for every index whose low bits are this code.
        let incr = 1usize << (len - drop);
        let mut fill = 1usize << curr;
        let table_size = fill;
        loop {
            fill -= incr;
            table[next_table + (huff >> drop) as usize + fill] = here;
            if fill == 0 {
                break;
            }
        }

        // The next code, incremented backwards (deflate stores codes bit-reversed).
        let mut incr = 1u32 << (len - 1);
        while huff & incr != 0 {
            incr >>= 1;
        }
        if incr != 0 {
            huff &= incr - 1;
            huff += incr;
        } else {
            huff = 0;
        }

        sym += 1;
        count[len] -= 1;
        if count[len] == 0 {
            if len == max {
                break;
            }
            len = usize::from(lens[usize::from(work[sym])]);
        }

        // A new sub-table when the code outgrows the root and its low root bits change.
        if len > root && (huff & mask) != low {
            if drop == 0 {
                drop = root;
            }
            next_table += table_size;
            curr = len - drop;
            let mut left = 1i32 << curr;
            while curr + drop < max {
                left -= i32::from(count[curr + drop]);
                if left <= 0 {
                    break;
                }
                curr += 1;
                left <<= 1;
            }
            used += 1 << curr;
            if too_many(used) {
                return 1;
            }
            low = huff & mask;
            table[start + low as usize] = Code {
                op: curr as u8,
                bits: root as u8,
                val: (next_table - start) as u16,
            };
        }
    }

    // An incomplete code has at most one entry left, its code one bit long.
    if huff != 0 {
        table[next_table + huff as usize] = Code {
            op: 64,
            bits: (len - drop) as u8,
            val: 0,
        };
    }
    *next = start + used;
    *bits = root as u32;
    0
}
