//! base/rand_util.cc and crypto/random.cc at 159.0.8154.112: RandBytes, which is the OS's own randomness each time
//! (apiclient-sandbox's platform module) with no generator of the process's before it, and RandUint64, RandDouble,
//! RandGenerator and RandIntInclusive over it.

/// RandBytes, which does not return where the OS gives none.
pub fn rand_bytes(out: &mut [u8]) {
    apiclient_sandbox::platform::fill_random(out);
}

/// What a handshake draws its randomness from, so that a check can give it bytes that it knows.
pub trait CryptoRng {
    fn fill_bytes(&mut self, out: &mut [u8]);

    fn next_u32(&mut self) -> u32 {
        let mut bytes = [0; 4];
        self.fill_bytes(&mut bytes);
        u32::from_le_bytes(bytes)
    }

    fn next_u64(&mut self) -> u64 {
        let mut bytes = [0; 8];
        self.fill_bytes(&mut bytes);
        u64::from_le_bytes(bytes)
    }
}

/// `rand_bytes` as a `CryptoRng`.
#[derive(Clone, Copy, Debug)]
pub struct OsRng;

impl CryptoRng for OsRng {
    fn fill_bytes(&mut self, out: &mut [u8]) {
        rand_bytes(out);
    }
}

/// RandUint64: eight bytes of the OS's entropy.
pub fn rand_uint64() -> u64 {
    let mut bytes = [0u8; 8];
    rand_bytes(&mut bytes);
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

/// RandGenerator: uniform over [0, `range`); a value above the largest multiple of `range` is drawn again, so no
/// result is likelier than another.
pub fn rand_generator(range: u64) -> u64 {
    debug_assert!(range > 0, "RandGenerator over an empty range");
    let max_acceptable_value = (u64::MAX / range) * range - 1;
    loop {
        let value = rand_uint64();
        if value <= max_acceptable_value {
            return value % range;
        }
    }
}

/// RandIntInclusive: uniform over [`min`, `max`].
pub fn rand_int_inclusive(min: i32, max: i32) -> i32 {
    debug_assert!(min <= max, "RandIntInclusive({min}, {max})");
    let range = u64::try_from(i64::from(max) - i64::from(min) + 1).expect("min is at most max");
    let offset = i64::try_from(rand_generator(range)).expect("a range of at most 2^32");
    i32::try_from(i64::from(min) + offset).expect("within [min, max]")
}

#[cfg(test)]
mod tests {
    //! base/rand_util_unittest.cc's cases for what this file has.
    #[test]
    fn rand_int_inclusive() {
        use super::rand_int_inclusive;
        assert_eq!(rand_int_inclusive(0, 0), 0);
        assert_eq!(rand_int_inclusive(i32::MIN, i32::MIN), i32::MIN);
        assert_eq!(rand_int_inclusive(i32::MAX, i32::MAX), i32::MAX);
        for _ in 0..40 {
            rand_int_inclusive(i32::MIN, i32::MAX);
        }
    }

    #[test]
    fn rand_generator_for_random_shuffle() {
        assert_eq!(super::rand_generator(1), 0);
    }

    /// The average over [0, 3/4 of the u64 range) converges to its middle, where a bare modulus' would not.
    #[test]
    fn rand_generator_is_uniform() {
        const TOP_OF_RANGE: u64 = (u64::MAX / 4) * 3;
        let expected_average = (TOP_OF_RANGE / 2) as f64;
        let allowed_variance = expected_average / 50.0;
        let mut cumulative_average = 0.0;
        let mut count = 0;
        while count < 1_000_000 {
            let value = super::rand_generator(TOP_OF_RANGE) as f64;
            cumulative_average =
                (f64::from(count) * cumulative_average + value) / (f64::from(count) + 1.0);
            // Don't quit too quickly for things to start converging, or we may have a false positive.
            if count > 1000 && (expected_average - cumulative_average).abs() < allowed_variance {
                break;
            }
            count += 1;
        }
        assert!(
            count < 1_000_000,
            "expected {expected_average}, average {cumulative_average}"
        );
    }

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
