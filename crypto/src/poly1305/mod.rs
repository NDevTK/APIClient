//! BoringSSL's crypto/poly1305 at 7968531b: Poly1305 (RFC 8439 §2.5 The Poly1305 Algorithm). A number is three limbs of 44, 44 and 42 bits,
//! as poly1305_vec.cc has it for what it does not vectorize, and four blocks at a time are added up with AVX2 where the CPU has it. A message
//! comes in whole blocks but for its end: the AEAD, which alone calls this, fills each of its parts up to one.

#[cfg(test)]
mod poly1305_test;

#[cfg(target_arch = "x86_64")]
use crate::asm::chacha::Avx2;

pub const POLY1305_KEY_SIZE: usize = 32;
pub const POLY1305_TAG_SIZE: usize = 16;
pub(crate) const BLOCK_SIZE: usize = 16;

pub(crate) const MASK44: u64 = (1 << 44) - 1;
pub(crate) const MASK42: u64 = (1 << 42) - 1;

/// A number modulo 2^130 - 5: its limbs from the low one, which may pass their widths by a few bits.
pub(crate) type Limbs = [u64; 3];

/// 16 bytes as limbs, with `high` for bit 128.
#[inline(always)]
fn limbs(bytes: &[u8; BLOCK_SIZE], high: u64) -> Limbs {
    let t = u128::from_le_bytes(*bytes);
    [
        t as u64 & MASK44,
        (t >> 44) as u64 & MASK44,
        (t >> 88) as u64 | high << 40,
    ]
}

/// `h` times `r`, and carried.
#[inline(always)]
pub(crate) fn mul(h: Limbs, r: Limbs) -> Limbs {
    let wide = |a: u64, b: u64| u128::from(a) * u128::from(b);
    // 2^132 is 20.
    let (s1, s2) = (r[1] * 20, r[2] * 20);
    let d0 = wide(h[0], r[0]) + wide(h[1], s2) + wide(h[2], s1);
    let d1 = wide(h[0], r[1]) + wide(h[1], r[0]) + wide(h[2], s2) + (d0 >> 44);
    let d2 = wide(h[0], r[2]) + wide(h[1], r[1]) + wide(h[2], r[0]) + (d1 >> 44);
    let h0 = (d0 as u64 & MASK44) + (d2 >> 42) as u64 * 5;
    [
        h0 & MASK44,
        (d1 as u64 & MASK44) + (h0 >> 44),
        d2 as u64 & MASK42,
    ]
}

/// poly1305_state.
pub struct Poly1305 {
    h: Limbs,
    r: Limbs,
    pad: u128,
    #[cfg(target_arch = "x86_64")]
    avx2: Option<Avx2>,
}

impl Drop for Poly1305 {
    fn drop(&mut self) {
        (self.h, self.r, self.pad) = ([0; 3], [0; 3], 0);
        core::hint::black_box(self);
    }
}

impl Poly1305 {
    /// CRYPTO_poly1305_init.
    pub fn new(key: &[u8; POLY1305_KEY_SIZE]) -> Poly1305 {
        let poly = Poly1305::portable(key);
        #[cfg(target_arch = "x86_64")]
        let poly = Poly1305 {
            avx2: Avx2::detect(),
            ..poly
        };
        poly
    }

    /// The same without the CPU's vectors.
    fn portable(key: &[u8; POLY1305_KEY_SIZE]) -> Poly1305 {
        const CLAMP: u128 = 0x0ffffffc_0ffffffc_0ffffffc_0fffffff;
        let [r, pad] = [0, 1].map(|half| u128::from_le_bytes(key.as_chunks().0[half]));
        Poly1305 {
            h: [0; 3],
            r: limbs(&(r & CLAMP).to_le_bytes(), 0),
            pad,
            #[cfg(target_arch = "x86_64")]
            avx2: None,
        }
    }

    #[inline(always)]
    fn block(&mut self, bytes: &[u8; BLOCK_SIZE], high: u64) {
        for (h, m) in self.h.iter_mut().zip(limbs(bytes, high)) {
            *h += m;
        }
        self.h = mul(self.h, self.r);
    }

    /// CRYPTO_poly1305_update of whole blocks.
    pub fn blocks(&mut self, blocks: &[[u8; BLOCK_SIZE]]) {
        #[cfg(target_arch = "x86_64")]
        // Below this many, the powers of the key cost more than they save.
        let blocks = match self.avx2 {
            Some(avx2) if blocks.len() >= 16 => {
                let (vectors, rest) = blocks.as_chunks::<4>();
                self.h = avx2.poly1305_blocks(self.h, self.r, vectors);
                rest
            }
            _ => blocks,
        };
        for block in blocks {
            self.block(block, 1);
        }
    }

    /// CRYPTO_poly1305_update of bytes with zeros behind them up to a whole block.
    pub fn padded(&mut self, bytes: &[u8]) {
        let (blocks, rest) = bytes.as_chunks();
        self.blocks(blocks);
        if !rest.is_empty() {
            let mut last = [0; BLOCK_SIZE];
            last[..rest.len()].copy_from_slice(rest);
            self.block(&last, 1);
        }
    }

    /// CRYPTO_poly1305_update of the end, which is less than a block, and CRYPTO_poly1305_finish.
    pub fn finish(mut self, rest: &[u8]) -> [u8; POLY1305_TAG_SIZE] {
        if !rest.is_empty() {
            let mut last = [0; BLOCK_SIZE];
            last[..rest.len()].copy_from_slice(rest);
            last[rest.len()] = 1;
            self.block(&last, 0);
        }
        // Twice around, and each limb is within its width.
        let [mut h0, mut h1, mut h2] = self.h;
        for _ in 0..2 {
            h1 += h0 >> 44;
            h2 += h1 >> 44;
            h0 = (h0 & MASK44) + (h2 >> 42) * 5;
            h1 &= MASK44;
            h2 &= MASK42;
        }
        h1 += h0 >> 44;
        h0 &= MASK44;

        // h + 5 - 2^130, which is the number where it is not negative.
        let g0 = h0 + 5;
        let g1 = h1 + (g0 >> 44);
        let g2 = (h2 + (g1 >> 44)).wrapping_sub(1 << 42);
        let is_less = core::hint::black_box((g2 >> 63).wrapping_neg());
        let select = |h: u64, g: u64| u128::from((h & is_less) | (g & !is_less));
        let h = select(h0, g0 & MASK44)
            .wrapping_add(select(h1, g1 & MASK44) << 44)
            .wrapping_add(select(h2, g2 & MASK42) << 88);
        h.wrapping_add(self.pad).to_le_bytes()
    }
}
