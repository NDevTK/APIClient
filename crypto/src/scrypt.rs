//! scrypt (RFC 7914): the key of a password, for which each guess takes as much memory as the first one did. What is drawn from it on the way is
//! overwritten. Which part of that memory is read depends on the password (§5), so what runs beside it on the same processor may learn of it.

use crate::digest::EvpMd;
use crate::hmac::HmacCtx;
use crate::mem::openssl_cleanse;

/// §6: N, a power of two above 1, r and p. It takes 128 * N * r bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cost {
    pub n: u32,
    pub r: u32,
    pub p: u32,
}

/// Why there is no key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// These are no parameters of scrypt.
    Cost,
    /// The system does not give the memory.
    Memory,
}

/// The 16 words of 64 octets.
const WORDS: usize = 16;
type Block = [u32; WORDS];

/// Where each word of a block stands here: by the diagonals of the square of §3's words, so that one operation is on four of them at once.
const DIAGONALS: [usize; WORDS] = [0, 5, 10, 15, 4, 9, 14, 3, 8, 13, 2, 7, 12, 1, 6, 11];

type Row = [u32; 4];

/// `to` ^= (`a` + `b`) turned by so many bits.
#[inline(always)]
fn turns(to: &mut Row, a: &Row, b: &Row, by: u32) {
    for at in 0..4 {
        to[at] ^= a[at].wrapping_add(b[at]).rotate_left(by);
    }
}

/// §3 The Salsa20/8 Core Function of `x` with `with` before it, both by `DIAGONALS`.
#[inline(always)]
fn salsa(x: &mut Block, with: &[u32]) {
    for (own, other) in x.iter_mut().zip(with) {
        *own ^= other;
    }
    let row = |at: usize| -> Row { x[4 * at..][..4].try_into().expect("four of them") };
    let [mut a, mut b, mut c, mut d] = [row(0), row(1), row(2), row(3)];
    for _ in 0..4 {
        turns(&mut b, &a, &d, 7);
        turns(&mut c, &b, &a, 9);
        turns(&mut d, &c, &b, 13);
        turns(&mut a, &d, &c, 18);
        (b, c, d) = (
            [b[3], b[0], b[1], b[2]],
            [c[2], c[3], c[0], c[1]],
            [d[1], d[2], d[3], d[0]],
        );
        turns(&mut d, &a, &b, 7);
        turns(&mut c, &d, &a, 9);
        turns(&mut b, &c, &d, 13);
        turns(&mut a, &b, &c, 18);
        (b, c, d) = (
            [b[1], b[2], b[3], b[0]],
            [c[2], c[3], c[0], c[1]],
            [d[3], d[0], d[1], d[2]],
        );
    }
    for (own, word) in x.iter_mut().zip([a, b, c, d].as_flattened()) {
        *own = own.wrapping_add(*word);
    }
}

/// §4 The scryptBlockMix Algorithm, of `from` into `to`.
fn mixes(from: &[u32], to: &mut [u32]) {
    let half = to.len() / WORDS / 2;
    let mut x: Block = from[from.len() - WORDS..].try_into().expect("so long");
    for (at, block) in from.as_chunks::<WORDS>().0.iter().enumerate() {
        salsa(&mut x, block);
        let place = at / 2 + if at % 2 == 1 { half } else { 0 };
        to[place * WORDS..][..WORDS].copy_from_slice(&x);
    }
}

/// §5 The scryptROMix Algorithm. `all` has room for N times `x`.
fn mixes_all(x: &mut Vec<u32>, all: &mut [u32], n: usize) {
    let (length, mut next) = (x.len(), vec![0; x.len()]);
    for place in all.chunks_exact_mut(length) {
        place.copy_from_slice(x);
        mixes(x, &mut next);
        std::mem::swap(x, &mut next);
    }
    for _ in 0..n {
        // N is less than 2^32, so the first of the words that Integerify reads says all of it.
        let at = x[length - WORDS] as usize & (n - 1);
        for (own, other) in x.iter_mut().zip(&all[at * length..][..length]) {
            *own ^= other;
        }
        mixes(x, &mut next);
        std::mem::swap(x, &mut next);
    }
    cleanse(&mut next);
}

/// PBKDF2 with HMAC-SHA-256 (RFC 8018 §5.2) and one turn, which is all that scrypt asks of it.
fn pbkdf2(out: &mut [u8], password: &[u8], salt: &[u8]) {
    let md = EvpMd::Sha256;
    let mut hmac = HmacCtx::new(md, password);
    let mut block = [0; 32];
    for (at, chunk) in (1u32..).zip(out.chunks_mut(md.size())) {
        hmac.init();
        hmac.update(salt);
        hmac.update(&at.to_be_bytes());
        hmac.final_into(&mut block);
        chunk.copy_from_slice(&block[..chunk.len()]);
    }
    openssl_cleanse(&mut block);
}

fn cleanse(words: &mut [u32]) {
    words.fill(0);
    core::hint::black_box(words);
}

/// §6 The scrypt Algorithm.
pub fn scrypt(out: &mut [u8], password: &[u8], salt: &[u8], cost: Cost) -> Result<(), Refused> {
    let Cost { n, r, p } = cost;
    let [n_, r_, p_] = [n, r, p].map(|of| of as usize);
    let is_cost = n.is_power_of_two() && n > 1 && r > 0 && p > 0;
    // Each is far below what the standard allows, and the products stand in 64 bits.
    if !is_cost || u64::from(r) * u64::from(p) >= 1 << 30 || u64::from(r) * u64::from(n) > 1 << 32 {
        return Err(Refused::Cost);
    }
    let length = 32 * r_;
    let mut all: Vec<u32> = Vec::new();
    all.try_reserve_exact(length * n_)
        .map_err(|_| Refused::Memory)?;
    all.resize(length * n_, 0);
    let mut bytes = vec![0; 4 * length * p_];
    pbkdf2(&mut bytes, password, salt);
    for block in bytes.chunks_exact_mut(4 * length) {
        let fours = block.as_chunks::<4>().0.iter();
        let mut words: Vec<u32> = fours.map(|of| u32::from_le_bytes(*of)).collect();
        let by_diagonals = |of: &Block| DIAGONALS.map(|at| of[at]);
        let blocks = words.as_chunks::<WORDS>().0.iter();
        let mut x: Vec<u32> = blocks.flat_map(by_diagonals).collect();
        cleanse(&mut words);
        mixes_all(&mut x, &mut all, n_);
        let own = block.as_chunks_mut::<{ 4 * WORDS }>().0.iter_mut();
        for (own, words) in own.zip(x.as_chunks::<WORDS>().0) {
            for (at, word) in DIAGONALS.into_iter().zip(words) {
                own[4 * at..][..4].copy_from_slice(&word.to_le_bytes());
            }
        }
        cleanse(&mut x);
    }
    pbkdf2(out, password, &bytes);
    openssl_cleanse(&mut bytes);
    cleanse(&mut all);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    /// §11 and §12, whose last one takes a gigabyte and is left out.
    #[test]
    fn test_vectors() {
        let mut out = [0; 64];
        pbkdf2(&mut out, b"passwd", b"salt");
        assert_eq!(
            hex(&out),
            "55ac046e56e3089fec1691c22544b605f94185216dde0465e68b9d57c20dacbc49ca9cccf179b645991664b39d77ef317c71b845b1e30bd509112041d3a19783"
        );
        let cases = [
            (
                ("", "", [16, 1, 1]),
                "77d6576238657b203b19ca42c18a0497f16b4844e3074ae8dfdffa3fede21442fcd0069ded0948f8326a753a0fc81f17e8d3e0fb2e0d3628cf35e20c38d18906",
            ),
            (
                ("password", "NaCl", [1024, 8, 16]),
                "fdbabe1c9d3472007856e7190d01e9fe7c6ad7cbc8237830e77376634b3731622eaf30d92e22a3886ff109279d9830dac727afb94a83ee6d8360cbdfa2cc0640",
            ),
            (
                ("pleaseletmein", "SodiumChloride", [16384, 8, 1]),
                "7023bdcb3afd7348461c06cd81fd38ebfda8fbba904f8e3ea9b543f6545da1f2d5432955613f0fcf62d49705242a9af9e61e85dc0d651e40dfcf017b45575887",
            ),
        ];
        for ((password, salt, [n, r, p]), wanted) in cases {
            let done = scrypt(
                &mut out,
                password.as_bytes(),
                salt.as_bytes(),
                Cost { n, r, p },
            );
            assert_eq!((done, &hex(&out)[..]), (Ok(()), wanted));
        }
    }

    /// What one guess costs here: `cargo test --release -p crypto -- --ignored --nocapture the_cost`.
    #[test]
    #[ignore = "it measures and holds nothing"]
    fn the_cost() {
        for n in [15, 16, 17, 18] {
            let (cost, began) = (
                Cost {
                    n: 1 << n,
                    r: 8,
                    p: 1,
                },
                std::time::Instant::now(),
            );
            assert_eq!(scrypt(&mut [0; 32], b"a", b"b", cost), Ok(()));
            println!("2^{n}: {:?}", began.elapsed());
        }
    }

    #[test]
    fn what_is_no_cost_is_refused() {
        for (n, r, p) in [
            (0, 8, 1),
            (1, 8, 1),
            (3, 8, 1),
            (16, 0, 1),
            (16, 8, 0),
            (1 << 31, 1 << 20, 1),
            (2, 1 << 20, 1 << 20),
        ] {
            assert_eq!(
                scrypt(&mut [0; 32], b"", b"", Cost { n, r, p }),
                Err(Refused::Cost)
            );
        }
    }
}
