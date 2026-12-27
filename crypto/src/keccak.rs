//! BoringSSL's crypto/fipsmodule/keccak (keccak.cc.inc): the Keccak-p[1600, 24] sponge (FIPS 202 §3 Keccak-p
//! Permutations) and the SHA3-256, SHA3-512, SHAKE128 and SHAKE256 functions ML-KEM and ML-DSA build on (FIPS 202
//! §6 SHA-3 Function Specifications). The cSHAKE and TurboSHAKE configurations are not ported: nothing the stack
//! runs calls them. BoringSSL's two- and four-way parallel squeezes are its own speedups of the same outputs.

/// boringssl_keccak_config_t: the function a sponge computes, which fixes its rate, padding and output length.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeccakConfig {
    Sha3_256,
    Sha3_384,
    Sha3_512,
    Shake128,
    Shake256,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum KeccakPhase {
    Absorb,
    Squeeze,
}

/// BORINGSSL_keccak_st: the 5×5 lanes in row-major order, little-endian within a lane as FIPS 202 §B.1 orders the
/// bytes, and the absorb or squeeze position within the current block.
#[derive(Clone)]
pub struct KeccakSt {
    state: [u64; 25],
    config: KeccakConfig,
    phase: KeccakPhase,
    required_out_len: usize,
    rate_bytes: usize,
    absorb_offset: usize,
    squeeze_offset: usize,
}

/// The ι step's round constants, from the LFSR of the Keccak reference §1.2.
const ROUND_CONSTANTS: [u64; 24] = [
    0x0000000000000001,
    0x0000000000008082,
    0x800000000000808a,
    0x8000000080008000,
    0x000000000000808b,
    0x0000000080000001,
    0x8000000080008081,
    0x8000000000008009,
    0x000000000000008a,
    0x0000000000000088,
    0x0000000080008009,
    0x000000008000000a,
    0x000000008000808b,
    0x800000000000008b,
    0x8000000000008089,
    0x8000000000008003,
    0x8000000000008002,
    0x8000000000000080,
    0x000000000000800a,
    0x800000008000000a,
    0x8000000080008081,
    0x8000000000008080,
    0x0000000080000001,
    0x8000000080008008,
];

/// The ρ and π steps as one in-place trail: each (lane, rotation) receives the previous lane rotated. The trail
/// visits 24 of the 25 lanes; (0, 0) maps to itself with rotation zero.
const PI_RHO_TRAIL: [(usize, u32); 24] = [
    (10, 1),
    (7, 3),
    (11, 6),
    (17, 10),
    (18, 15),
    (3, 21),
    (5, 28),
    (16, 36),
    (8, 45),
    (21, 55),
    (24, 2),
    (4, 14),
    (15, 27),
    (23, 41),
    (19, 56),
    (13, 8),
    (12, 25),
    (2, 43),
    (20, 62),
    (14, 18),
    (22, 39),
    (9, 61),
    (6, 20),
    (1, 44),
];

/// keccak_f: Keccak-p[1600, 24] (FIPS 202 §3.3), its θ, ρ, π, χ and ι steps per round.
#[inline(always)]
fn keccak_f(state: &mut [u64; 25]) {
    for round_constant in ROUND_CONSTANTS {
        // θ step
        let mut c = [0u64; 5];
        for (x, c) in c.iter_mut().enumerate() {
            *c = state[x] ^ state[x + 5] ^ state[x + 10] ^ state[x + 15] ^ state[x + 20];
        }
        for x in 0..5 {
            let d = c[(x + 4) % 5] ^ c[(x + 1) % 5].rotate_left(1);
            for y in 0..5 {
                state[y * 5 + x] ^= d;
            }
        }

        // ρ and π steps
        let mut prev_value = state[1];
        for (index, rotation) in PI_RHO_TRAIL {
            let value = prev_value.rotate_left(rotation);
            prev_value = state[index];
            state[index] = value;
        }

        // χ step
        for row in state.chunks_exact_mut(5) {
            let (x0, x1) = (row[0], row[1]);
            row[0] ^= !x1 & row[2];
            row[1] ^= !row[2] & row[3];
            row[2] ^= !row[3] & row[4];
            row[3] ^= !row[4] & x0;
            row[4] ^= !x0 & x1;
        }

        // ι step
        state[0] ^= round_constant;
    }
}

/// XORs `byte` into byte `offset` of the state, in FIPS 202's lane order.
fn xor_byte(state: &mut [u64; 25], offset: usize, byte: u8) {
    state[offset / 8] ^= u64::from(byte) << (8 * (offset % 8));
}

impl KeccakSt {
    /// BORINGSSL_keccak_init: an empty sponge for `config`. A SHA-3 configuration squeezes its fixed output in
    /// one call.
    pub fn new(config: KeccakConfig) -> Self {
        let (capacity_bytes, required_out_len) = match config {
            KeccakConfig::Sha3_256 => (512 / 8, 32),
            KeccakConfig::Sha3_384 => (768 / 8, 48),
            KeccakConfig::Sha3_512 => (1024 / 8, 64),
            KeccakConfig::Shake128 => (256 / 8, 0),
            KeccakConfig::Shake256 => (512 / 8, 0),
        };
        let rate_bytes = 200 - capacity_bytes;
        debug_assert_eq!(rate_bytes % 8, 0);
        Self {
            state: [0; 25],
            config,
            phase: KeccakPhase::Absorb,
            required_out_len,
            rate_bytes,
            absorb_offset: 0,
            squeeze_offset: 0,
        }
    }

    /// The bytes per block, which the rejection samplers of ML-KEM and ML-DSA read a block at a time.
    pub fn rate_bytes(&self) -> usize {
        self.rate_bytes
    }

    /// BORINGSSL_keccak_absorb: absorbs `input`, which may follow earlier input in any split.
    pub fn absorb(&mut self, mut input: &[u8]) {
        assert!(
            self.phase == KeccakPhase::Absorb,
            "BORINGSSL_keccak_absorb after a squeeze"
        );
        let rate_bytes = self.rate_bytes;

        // Absorb partial block.
        if self.absorb_offset != 0 {
            debug_assert!(self.absorb_offset < rate_bytes);
            let first_block_len = rate_bytes - self.absorb_offset;
            for (i, &byte) in input.iter().take(first_block_len).enumerate() {
                xor_byte(&mut self.state, self.absorb_offset + i, byte);
            }
            // This input didn't fill the block.
            if first_block_len > input.len() {
                self.absorb_offset += input.len();
                return;
            }
            keccak_f(&mut self.state);
            input = &input[first_block_len..];
        }

        // Absorb full blocks.
        while input.len() >= rate_bytes {
            let (block, rest) = input.split_at(rate_bytes);
            for (lane, word) in self.state.iter_mut().zip(block.chunks_exact(8)) {
                *lane ^= u64::from_le_bytes(word.try_into().expect("an 8-byte lane"));
            }
            keccak_f(&mut self.state);
            input = rest;
        }

        // Absorb partial block.
        for (i, &byte) in input.iter().enumerate() {
            xor_byte(&mut self.state, i, byte);
        }
        self.absorb_offset = input.len();
    }

    /// keccak_finalize: the configuration's domain-separation bits and pad10*1 (FIPS 202 §5.1, §6.1, §6.2).
    fn finalize(&mut self) {
        let terminator = match self.config {
            KeccakConfig::Sha3_256 | KeccakConfig::Sha3_384 | KeccakConfig::Sha3_512 => 0x06,
            KeccakConfig::Shake128 | KeccakConfig::Shake256 => 0x1f,
        };
        xor_byte(&mut self.state, self.absorb_offset, terminator);
        xor_byte(&mut self.state, self.rate_bytes - 1, 0x80);
        keccak_f(&mut self.state);
    }

    /// BORINGSSL_keccak_squeeze: the next `out.len()` bytes of output. A SHA-3 configuration's one call takes
    /// exactly its digest length.
    pub fn squeeze(&mut self, out: &mut [u8]) {
        assert!(
            self.required_out_len == 0
                || (self.phase != KeccakPhase::Squeeze && out.len() == self.required_out_len),
            "a SHA-3 digest is squeezed once, at its length {}",
            self.required_out_len
        );
        if self.phase == KeccakPhase::Absorb {
            self.finalize();
            self.phase = KeccakPhase::Squeeze;
        }
        let mut out = out;
        while !out.is_empty() {
            if self.squeeze_offset == self.rate_bytes {
                keccak_f(&mut self.state);
                self.squeeze_offset = 0;
            }
            let todo = out.len().min(self.rate_bytes - self.squeeze_offset);
            let (chunk, rest) = out.split_at_mut(todo);
            for (i, b) in chunk.iter_mut().enumerate() {
                let offset = self.squeeze_offset + i;
                *b = (self.state[offset / 8] >> (8 * (offset % 8))) as u8;
            }
            out = rest;
            self.squeeze_offset += todo;
        }
    }

    /// Whether the sponge has not yet squeezed into a new block: the rejection samplers' entry condition.
    pub fn at_squeeze_block_start(&self) -> bool {
        self.squeeze_offset == 0
    }
}

/// BORINGSSL_keccak: `out.len()` bytes of `config` over `input`, which for SHA-3 is the digest length.
pub fn boringssl_keccak(out: &mut [u8], input: &[u8], config: KeccakConfig) {
    let mut ctx = KeccakSt::new(config);
    assert!(ctx.required_out_len == 0 || out.len() == ctx.required_out_len);
    ctx.absorb(input);
    ctx.squeeze(out);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(s: &str) -> Vec<u8> {
        (0..s.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
            .collect()
    }

    fn keccak(input: &[u8], config: KeccakConfig, len: usize) -> Vec<u8> {
        let mut out = vec![0; len];
        boringssl_keccak(&mut out, input, config);
        out
    }

    /// keccak_tests.txt's first two vectors, the empty input and 0x33, with the leading 32 bytes of each XOF's
    /// output; testing/net_stack_vectors.sh runs the whole file (KeccakTestVectors).
    #[test]
    fn keccak_test_vectors() {
        for (input, sha3_256, sha3_384, sha3_512, shake128, shake256) in [
            (
                "",
                "a7ffc6f8bf1ed76651c14756a061d662f580ff4de43b49fa82d80a4b80f8434a",
                "0c63a75b845e4f7d01107d852e4c2485c51a50aaaa94fc61995e71bbee983a2ac3713831264adb47fb6bd1e058d5f004",
                "a69f73cca23a9ac5c8b567dc185a756e97c982164fe25859e0d1dcc1475c80a615b2123af1f5f94c11e3e9402c3ac558f500199d95b6d3e301758586281dcd26",
                "7f9c2ba4e88f827d616045507605853ed73b8093f6efbc88eb1a6eacfa66ef26",
                "46b9dd2b0ba88d13233b3feb743eeb243fcd52ea62b81b82b50c27646ed5762f",
            ),
            (
                "33",
                "1bf0b26eb2090599dd68cbb42c86a674cb07ab7adc103ad3ccdf521bb79056b9",
                "5f9714f2c47c4ee6af02e96db42b64a3750f5ec5f3541d1a1a6fd20d3632395c55439e208557e782f22a9714885b6e0c",
                "73fb266a903f956a9034d52c2d2793c37fddc32077898f5d871173da1d646fb80bbc21a0522390b75d3bcc88bd78960bdb73be323ad5fc5b3a16089992957d3a",
                "0a7fddc22e37eaf05b744459f6129fd1c97cb501aaf497ecb6d5d9b1cfadcbf5",
                "08946cd494a2c00b0e9321af0c225309e9d1b9d14ce8eeb4ed5182031c3f29b0",
            ),
        ] {
            let input = hex(input);
            assert_eq!(keccak(&input, KeccakConfig::Sha3_256, 32), hex(sha3_256));
            assert_eq!(keccak(&input, KeccakConfig::Sha3_384, 48), hex(sha3_384));
            assert_eq!(keccak(&input, KeccakConfig::Sha3_512, 64), hex(sha3_512));
            assert_eq!(keccak(&input, KeccakConfig::Shake128, 32), hex(shake128));
            assert_eq!(keccak(&input, KeccakConfig::Shake256, 32), hex(shake256));
        }
    }

    /// MultiPass: absorbing in three pieces and squeezing in three pieces give the one-shot output, across block
    /// boundaries of both XOFs. The one-shot output is the oracle the vector file checks.
    #[test]
    fn multi_pass() {
        let input: Vec<u8> = (0..500u32).map(|i| (i * 7 + 3) as u8).collect();
        for config in [KeccakConfig::Shake128, KeccakConfig::Shake256] {
            let expected = keccak(&input, config, 512);
            for j in (0..input.len()).step_by(13) {
                for i in (0..j).step_by(11) {
                    let mut ctx = KeccakSt::new(config);
                    ctx.absorb(&input[..i]);
                    ctx.absorb(&input[i..j]);
                    ctx.absorb(&input[j..]);
                    let mut out = vec![0; 512];
                    ctx.squeeze(&mut out);
                    assert_eq!(out, expected, "absorbed at {i} and {j}");
                }
            }
            for j in (0..512).step_by(13) {
                for i in (0..j).step_by(11) {
                    let mut ctx = KeccakSt::new(config);
                    ctx.absorb(&input);
                    let mut out = vec![0; 512];
                    let (a, rest) = out.split_at_mut(i);
                    let (b, c) = rest.split_at_mut(j - i);
                    ctx.squeeze(a);
                    ctx.squeeze(b);
                    ctx.squeeze(c);
                    assert_eq!(out, expected, "squeezed at {i} and {j}");
                }
            }
        }
    }

    /// A SHA-3 digest is squeezed once at its length; absorbing after a squeeze is refused.
    #[test]
    #[should_panic(expected = "squeezed once")]
    fn sha3_squeezes_once() {
        let mut ctx = KeccakSt::new(KeccakConfig::Sha3_256);
        let mut out = [0; 32];
        ctx.squeeze(&mut out);
        ctx.squeeze(&mut out);
    }
}
