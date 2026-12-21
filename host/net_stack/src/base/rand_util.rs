//! base/rand_util.cc at 155.0.8059.84: RandUint64 from the OS's entropy source, and RandDouble over it.

/// RandUint64: eight bytes of the OS's entropy.
pub fn rand_uint64() -> u64 {
    let mut bytes = [0u8; 8];
    getrandom::fill(&mut bytes).expect("the OS entropy source answers");
    u64::from_ne_bytes(bytes)
}

/// BitsToOpenEndedUnitInterval: the low 53 bits of `bits`, a double's mantissa with its implied bit, scaled into
/// [0, 1).
pub fn bits_to_open_ended_unit_interval(bits: u64) -> f64 {
    const BITS: u32 = f64::MANTISSA_DIGITS;
    (bits & ((1u64 << BITS) - 1)) as f64 / (1u64 << BITS) as f64
}

/// RandDouble: uniform over [0, 1).
pub fn rand_double() -> f64 {
    bits_to_open_ended_unit_interval(rand_uint64())
}

#[cfg(test)]
mod tests {
    //! base/rand_util_unittest.cc's cases for what this file has.
    #[test]
    fn rand_double() {
        let number = super::rand_double();
        assert!(number < 1.0);
        assert!(number >= 0.0);
    }

    #[test]
    fn bits_to_open_ended_unit_interval() {
        let all_zeros = super::bits_to_open_ended_unit_interval(0x0);
        assert_eq!(0.0, all_zeros);
        let smallest_nonzero = super::bits_to_open_ended_unit_interval(0x1);
        assert!(0.0 < smallest_nonzero);
        for i in 0x2u64..0x10 {
            let number = super::bits_to_open_ended_unit_interval(i);
            assert_eq!(i as f64 * smallest_nonzero, number);
        }
        let all_ones = super::bits_to_open_ended_unit_interval(u64::MAX);
        assert!(1.0 > all_ones);
    }
}
