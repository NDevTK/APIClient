//! zlib's adler32.c: the Adler-32 checksum (RFC 1950 §8.2) a zlib stream's trailer carries. Chrome's build adds an
//! SSSE3 or NEON path (adler32_simd.c) that computes the same sums.

/// BASE: the largest prime below 65536.
const BASE: u32 = 65521;

/// NMAX: the most bytes summed before the sums must be reduced, so sum2 fits 32 bits.
const NMAX: usize = 5552;

/// adler32_z: `adler` extended over `buf`. The checksum of no data is 1.
pub fn adler32(adler: u32, buf: &[u8]) -> u32 {
    let mut sum2 = (adler >> 16) & 0xffff;
    let mut adler = adler & 0xffff;
    for block in buf.chunks(NMAX) {
        for &b in block {
            adler += u32::from(b);
            sum2 += adler;
        }
        adler %= BASE;
        sum2 %= BASE;
    }
    adler | (sum2 << 16)
}

#[cfg(test)]
mod tests {
    use super::adler32;

    /// RFC 1950 §9's example, and the boundary where NMAX bytes of 0xff are summed before one reduction.
    #[test]
    fn known_values() {
        assert_eq!(adler32(1, b""), 1);
        assert_eq!(adler32(1, b"Wikipedia"), 0x11e6_0398);
        let ff = vec![0xff; 5552 * 2 + 7];
        // The sums reduced after every byte, the definition the blocked loop must match.
        let (mut a, mut b) = (1u64, 0u64);
        for &x in &ff {
            a = (a + u64::from(x)) % 65521;
            b = (b + a) % 65521;
        }
        assert_eq!(u64::from(adler32(1, &ff)), a | (b << 16));
    }
}
