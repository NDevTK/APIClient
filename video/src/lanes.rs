//! Eight samples at once, without instructions of any machine.

/// All bits of one that is so, and none of another: what is chosen by it needs no branch, so that eight places are worked on at once.
#[inline(always)]
pub fn mask(is: bool) -> i16 {
    -i16::from(is)
}

/// Eight rows of eight samples, each as one number from the lowest byte on, by their columns.
#[inline(always)]
pub fn turned(mut rows: [u64; 8]) -> [u64; 8] {
    #[inline(always)]
    fn swaps<const BITS: u32>(rows: &mut [u64; 8], mask: u64, pairs: [[usize; 2]; 4]) {
        for [one, other] in pairs {
            let both = (rows[one] >> BITS ^ rows[other]) & mask;
            rows[other] ^= both;
            rows[one] ^= both << BITS;
        }
    }
    swaps::<32>(
        &mut rows,
        0x0000_0000_FFFF_FFFF,
        [[0, 4], [1, 5], [2, 6], [3, 7]],
    );
    swaps::<16>(
        &mut rows,
        0x0000_FFFF_0000_FFFF,
        [[0, 2], [1, 3], [4, 6], [5, 7]],
    );
    swaps::<8>(
        &mut rows,
        0x00FF_00FF_00FF_00FF,
        [[0, 1], [2, 3], [4, 5], [6, 7]],
    );
    rows
}
