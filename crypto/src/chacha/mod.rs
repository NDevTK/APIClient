//! BoringSSL's crypto/chacha at 7968531b: ChaCha20 (RFC 8439 §2.4 The ChaCha20 Encryption Algorithm), by the CPU's vectors and by the
//! portable chacha_core without them. CRYPTO_hchacha20 is not ported: only XChaCha20-Poly1305 calls it.

#[cfg(test)]
mod chacha_test;

#[cfg(target_arch = "x86_64")]
use crate::asm::chacha::Avx2;
use crate::asm::chacha::By4;
use crate::mem::openssl_cleanse;

pub const CHACHA_BLOCK_SIZE: usize = 64;

/// Two of the twenty rounds (RFC 8439 §2.3 The ChaCha20 Block Function): the quarter rounds over the columns and those over the diagonals. They
/// are written out so that each implementation keeps its words in registers.
#[inline(always)]
pub(crate) fn round_pair(mut quarter_round: impl FnMut(usize, usize, usize, usize)) {
    quarter_round(0, 4, 8, 12);
    quarter_round(1, 5, 9, 13);
    quarter_round(2, 6, 10, 14);
    quarter_round(3, 7, 11, 15);
    quarter_round(0, 5, 10, 15);
    quarter_round(1, 6, 11, 12);
    quarter_round(2, 7, 8, 13);
    quarter_round(3, 4, 9, 14);
}

/// sigma: "expand 32-byte k", the ChaCha constants.
const SIGMA: [u8; 16] = *b"expand 32-byte k";

/// QUARTERROUND: one ChaCha quarter round on words a, b, c and d of `x` (RFC 8439 §2.1 The ChaCha Quarter
/// Round).
fn quarter_round(x: &mut [u32; 16], a: usize, b: usize, c: usize, d: usize) {
    x[a] = x[a].wrapping_add(x[b]);
    x[d] = (x[d] ^ x[a]).rotate_left(16);
    x[c] = x[c].wrapping_add(x[d]);
    x[b] = (x[b] ^ x[c]).rotate_left(12);
    x[a] = x[a].wrapping_add(x[b]);
    x[d] = (x[d] ^ x[a]).rotate_left(8);
    x[c] = x[c].wrapping_add(x[d]);
    x[b] = (x[b] ^ x[c]).rotate_left(7);
}

/// chacha_core: 20 rounds of ChaCha on `input`, added to it, as 64 bytes (RFC 8439 §2.3 The ChaCha20 Block
/// Function).
fn chacha_core(input: &[u32; 16]) -> [u8; 64] {
    let mut x = *input;
    for _ in 0..10 {
        round_pair(|a, b, c, d| quarter_round(&mut x, a, b, c, d));
    }
    let mut output = [0u8; 64];
    for (i, word) in x.iter().enumerate() {
        output[4 * i..4 * i + 4].copy_from_slice(&word.wrapping_add(input[i]).to_le_bytes());
    }
    output
}

fn load_u32_le(bytes: &[u8]) -> u32 {
    u32::from_le_bytes(bytes[..4].try_into().expect("four bytes"))
}

/// ChaCha20_ctr32's choice among its implementations, by the CPU and not by the length.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Impl {
    /// ChaCha20_ctr32_nohw.
    Nohw,
    /// ChaCha20_ctr32_ssse3_4x and ChaCha20_ctr32_neon.
    By4(By4),
    /// ChaCha20_ctr32_avx2.
    #[cfg(target_arch = "x86_64")]
    Avx2(Avx2),
}

impl Impl {
    fn choose() -> Impl {
        #[cfg(target_arch = "x86_64")]
        if let Some(avx2) = Avx2::detect() {
            return Impl::Avx2(avx2);
        }
        By4::detect().map_or(Impl::Nohw, Impl::By4)
    }

    /// Those that this CPU can run.
    #[cfg(test)]
    fn all() -> Vec<Impl> {
        let mut all = vec![Impl::Nohw];
        all.extend(By4::detect().map(Impl::By4));
        #[cfg(target_arch = "x86_64")]
        all.extend(Avx2::detect().map(Impl::Avx2));
        all
    }
}

/// So many blocks at a time by `blocks`, and what is left of `inout` where that is more than `least` bytes, by a copy of whole blocks. Gives
/// what it leaves.
fn in_groups<'a, const LANES: usize>(
    input: &mut [u32; 16],
    inout: &'a mut [u8],
    least: usize,
    blocks: impl Fn(&[u32; 16], &mut [[u8; CHACHA_BLOCK_SIZE]; LANES]),
) -> &'a mut [u8] {
    let (whole, rest) = inout.as_chunks_mut::<CHACHA_BLOCK_SIZE>();
    let count = whole.len() / LANES * LANES;
    for group in whole.as_chunks_mut::<LANES>().0 {
        blocks(input, group);
        input[12] = input[12].wrapping_add(LANES as u32);
    }
    let left = (whole.len() - count) * CHACHA_BLOCK_SIZE + rest.len();
    let at = inout.len() - left;
    let left = &mut inout[at..];
    if left.len() <= least {
        return left;
    }
    let mut copy = [[0; CHACHA_BLOCK_SIZE]; LANES];
    copy.as_flattened_mut()[..left.len()].copy_from_slice(left);
    blocks(input, &mut copy);
    left.copy_from_slice(&copy.as_flattened()[..left.len()]);
    openssl_cleanse(copy.as_flattened_mut());
    &mut []
}

/// ChaCha20_ctr32.
fn chacha20_ctr32(by: Impl, input: &mut [u32; 16], inout: &mut [u8]) {
    let (by_4, inout) = match by {
        Impl::Nohw => {
            in_groups::<1>(input, inout, 0, |input, [block]| {
                for (byte, key_byte) in block.iter_mut().zip(chacha_core(input)) {
                    *byte ^= key_byte;
                }
            });
            return;
        }
        Impl::By4(by_4) => (by_4, inout),
        #[cfg(target_arch = "x86_64")]
        Impl::Avx2(avx2) => {
            let least = 4 * CHACHA_BLOCK_SIZE;
            let by_8 = |input: &_, blocks: &mut _| avx2.xor_blocks(input, blocks);
            (avx2.by_4(), in_groups::<8>(input, inout, least, by_8))
        }
    };
    in_groups::<4>(input, inout, 0, |input, blocks| {
        by_4.xor_blocks(input, blocks);
    });
}

/// CRYPTO_chacha_20: `inout` XORed in place with the ChaCha20 keystream of `key` and `nonce` from block
/// `counter`. The 32-bit block counter wraps to zero without carrying into the nonce, as BoringSSL's does on
/// every platform.
pub fn crypto_chacha_20(inout: &mut [u8], key: &[u8; 32], nonce: &[u8; 12], counter: u32) {
    chacha_20_by(Impl::choose(), inout, key, nonce, counter);
}

fn chacha_20_by(by: Impl, inout: &mut [u8], key: &[u8; 32], nonce: &[u8; 12], counter: u32) {
    let mut input = [0u32; 16];
    for (i, word) in input[..4].iter_mut().enumerate() {
        *word = load_u32_le(&SIGMA[4 * i..]);
    }
    for (i, word) in input[4..12].iter_mut().enumerate() {
        *word = load_u32_le(&key[4 * i..]);
    }
    input[12] = counter;
    for (i, word) in input[13..].iter_mut().enumerate() {
        *word = load_u32_le(&nonce[4 * i..]);
    }
    chacha20_ctr32(by, &mut input, inout);
    input.fill(0);
    core::hint::black_box(&mut input);
}
