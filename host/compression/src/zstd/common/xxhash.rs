//! xxHash's XXH64 (common/xxhash.h) as zstd includes it: the 64-bit hash whose low 32 bits are a frame's
//! Content_Checksum (RFC 8878 §3.1.1 Zstandard Frames), computed in pieces as blocks are decoded.

const PRIME64_1: u64 = 0x9E37_79B1_85EB_CA87;
const PRIME64_2: u64 = 0xC2B2_AE3D_27D4_EB4F;
const PRIME64_3: u64 = 0x1656_67B1_9E37_79F9;
const PRIME64_4: u64 = 0x85EB_CA77_C2B2_AE63;
const PRIME64_5: u64 = 0x27D4_EB2F_1656_67C5;

fn round(acc: u64, input: u64) -> u64 {
    acc.wrapping_add(input.wrapping_mul(PRIME64_2))
        .rotate_left(31)
        .wrapping_mul(PRIME64_1)
}

fn merge_round(acc: u64, val: u64) -> u64 {
    (acc ^ round(0, val))
        .wrapping_mul(PRIME64_1)
        .wrapping_add(PRIME64_4)
}

fn read64(p: &[u8]) -> u64 {
    u64::from_le_bytes(p[..8].try_into().expect("eight bytes"))
}

/// XXH64_state_t: four lanes over 32-byte stripes, and the stripe not yet full.
#[derive(Clone)]
pub struct Xxh64State {
    total_len: u64,
    v: [u64; 4],
    mem64: [u8; 32],
    memsize: usize,
}

impl Xxh64State {
    /// XXH64_reset with `seed`.
    pub fn new(seed: u64) -> Self {
        Self {
            total_len: 0,
            v: [
                seed.wrapping_add(PRIME64_1).wrapping_add(PRIME64_2),
                seed.wrapping_add(PRIME64_2),
                seed,
                seed.wrapping_sub(PRIME64_1),
            ],
            mem64: [0; 32],
            memsize: 0,
        }
    }

    fn consume_stripe(&mut self, stripe: &[u8]) {
        for (lane, v) in self.v.iter_mut().enumerate() {
            *v = round(*v, read64(&stripe[lane * 8..]));
        }
    }

    /// XXH64_update.
    pub fn update(&mut self, mut input: &[u8]) {
        self.total_len += input.len() as u64;
        if self.memsize + input.len() < 32 {
            self.mem64[self.memsize..self.memsize + input.len()].copy_from_slice(input);
            self.memsize += input.len();
            return;
        }
        if self.memsize != 0 {
            let fill = 32 - self.memsize;
            self.mem64[self.memsize..].copy_from_slice(&input[..fill]);
            let stripe = self.mem64;
            self.consume_stripe(&stripe);
            input = &input[fill..];
            self.memsize = 0;
        }
        let mut stripes = input.chunks_exact(32);
        for stripe in &mut stripes {
            self.consume_stripe(stripe);
        }
        let rest = stripes.remainder();
        self.mem64[..rest.len()].copy_from_slice(rest);
        self.memsize = rest.len();
    }

    /// XXH64_digest: the hash of everything updated so far; the state is unchanged.
    pub fn digest(&self) -> u64 {
        let [v1, v2, v3, v4] = self.v;
        let mut h = if self.total_len >= 32 {
            let mut h = v1
                .rotate_left(1)
                .wrapping_add(v2.rotate_left(7))
                .wrapping_add(v3.rotate_left(12))
                .wrapping_add(v4.rotate_left(18));
            for v in self.v {
                h = merge_round(h, v);
            }
            h
        } else {
            v3.wrapping_add(PRIME64_5)
        };
        h = h.wrapping_add(self.total_len);
        // XXH64_finalize over the bytes of the stripe not yet consumed.
        let mut p = &self.mem64[..self.memsize];
        while p.len() >= 8 {
            h ^= round(0, read64(p));
            h = h
                .rotate_left(27)
                .wrapping_mul(PRIME64_1)
                .wrapping_add(PRIME64_4);
            p = &p[8..];
        }
        if p.len() >= 4 {
            let k = u64::from(u32::from_le_bytes([p[0], p[1], p[2], p[3]]));
            h ^= k.wrapping_mul(PRIME64_1);
            h = h
                .rotate_left(23)
                .wrapping_mul(PRIME64_2)
                .wrapping_add(PRIME64_3);
            p = &p[4..];
        }
        for &b in p {
            h ^= u64::from(b).wrapping_mul(PRIME64_5);
            h = h.rotate_left(11).wrapping_mul(PRIME64_1);
        }
        // XXH64_avalanche.
        h ^= h >> 33;
        h = h.wrapping_mul(PRIME64_2);
        h ^= h >> 29;
        h = h.wrapping_mul(PRIME64_3);
        h ^ (h >> 32)
    }
}

#[cfg(test)]
mod tests {
    use super::Xxh64State;

    /// The input the values below hash: byte i is (i * 31 + 7) mod 251.
    fn input(len: usize) -> Vec<u8> {
        (0..len).map(|i| ((i * 31 + 7) % 251) as u8).collect()
    }

    /// XXH64 with seed 0, as upstream xxhash.h (zstd 10da6ba6) computes it over `input(len)`; each length takes
    /// a different mix of stripes and tail.
    const KNOWN: [(usize, u64); 8] = [
        (0, 0xef46db3751d8e999),
        (1, 0xa96c7f0ce858bbb7),
        (3, 0x56e6957632a487f9),
        (4, 0xc60d15b1e3ff8f04),
        (8, 0x3da5c7aa269683e0),
        (31, 0x3391303d485e846e),
        (32, 0x40b7aff75d45bbc8),
        (1000, 0x9e3300c1cde3c58d),
    ];

    #[test]
    fn matches_upstream_whole_and_in_pieces() {
        for (len, want) in KNOWN {
            let data = input(len);
            let mut whole = Xxh64State::new(0);
            whole.update(&data);
            assert_eq!(whole.digest(), want, "length {len}");
            for piece in [1, 5, 31, 33] {
                let mut split = Xxh64State::new(0);
                for chunk in data.chunks(piece) {
                    split.update(chunk);
                }
                assert_eq!(split.digest(), want, "length {len} in pieces of {piece}");
            }
        }
    }
}
