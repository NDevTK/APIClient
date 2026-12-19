//! BoringSSL's crypto/fipsmodule/sha: SHA-1, SHA-256, SHA-384 and SHA-512 (FIPS 180-4), and internal.h's
//! choice of the assembly paths each CPU runs, here core::arch intrinsics in asm/.

pub(crate) mod asm;
mod internal;
pub mod sha1;
pub mod sha256;
pub mod sha512;

#[cfg(test)]
mod tests {
    use super::sha1::{ShaCtx, sha1};
    use super::sha256::{Sha256Ctx, sha256};
    use super::sha512::{Sha512Ctx, sha384, sha512};

    fn hex(b: &[u8]) -> String {
        b.iter().map(|b| format!("{b:02x}")).collect()
    }

    /// The four hashes over `parts`, fed one update per part.
    fn digest(md: &str, parts: &[&[u8]]) -> Vec<u8> {
        match md {
            "SHA1" => {
                let mut c = ShaCtx::sha1_init();
                parts.iter().for_each(|p| c.sha1_update(p));
                c.sha1_final().to_vec()
            }
            "SHA256" => {
                let mut c = Sha256Ctx::sha256_init();
                parts.iter().for_each(|p| c.sha256_update(p));
                c.sha256_final().to_vec()
            }
            "SHA384" => {
                let mut c = Sha512Ctx::sha384_init();
                parts.iter().for_each(|p| c.sha512_update(p));
                c.sha384_final().to_vec()
            }
            "SHA512" => {
                let mut c = Sha512Ctx::sha512_init();
                parts.iter().for_each(|p| c.sha512_update(p));
                c.sha512_final().to_vec()
            }
            _ => unreachable!("{md} is not ported"),
        }
    }

    /// crypto/digest/digest_test.cc's SHA-1, SHA-256, SHA-384 and SHA-512 rows (RFC 3174 and NIST's examples),
    /// each fed as TestDigest feeds it: the repeated input whole, then a byte at a time after an empty update,
    /// then from an odd offset; and through the one-shot function.
    #[test]
    fn digest_test_vectors() {
        const ABC56: &str = "abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq";
        const ABC112: &str = "abcdefghbcdefghicdefghijdefghijkefghijklfghijklmghijklmn\
                              hijklmnoijklmnopjklmnopqklmnopqrlmnopqrsmnopqrstnopqrstu";
        for (md, input, repeat, expected) in [
            ("SHA1", "abc", 1, "a9993e364706816aba3e25717850c26c9cd0d89d"),
            ("SHA1", ABC56, 1, "84983e441c3bd26ebaae4aa1f95129e5e54670f1"),
            (
                "SHA1",
                "a",
                1000000,
                "34aa973cd4c4daa4f61eeb2bdbad27316534016f",
            ),
            (
                "SHA1",
                "0123456701234567012345670123456701234567012345670123456701234567",
                10,
                "dea356a2cddd90c7a7ecedc5ebb563934f460452",
            ),
            (
                "SHA256",
                "abc",
                1,
                "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
            ),
            (
                "SHA256",
                ABC56,
                1,
                "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1",
            ),
            (
                "SHA384",
                "abc",
                1,
                "cb00753f45a35e8bb5a03d699ac65007272c32ab0eded1631a8b605a43ff5bed\
                 8086072ba1e7cc2358baeca134c825a7",
            ),
            (
                "SHA384",
                ABC112,
                1,
                "09330c33f71147e83d192fc782cd1b4753111b173b3b05d22fa08086e3b0f712\
                 fcc7c71a557e2db966c3e9fa91746039",
            ),
            (
                "SHA512",
                "abc",
                1,
                "ddaf35a193617abacc417349ae20413112e6fa4e89a97ea20a9eeee64b55d39a\
                 2192992a274fc1a836ba3c23a3feebbd454d4423643ce80e2a9ac94fa54ca49f",
            ),
            (
                "SHA512",
                ABC112,
                1,
                "8e959b75dae313da8cf4f72814fc143f8f7779c6eb9f7fa17299aeadb6889018\
                 501d289e4900f7e4331b99dec4b5433ac7d329eeb6dd26545e96e55b874be909",
            ),
        ] {
            let whole = vec![input.as_bytes(); repeat];
            assert_eq!(hex(&digest(md, &whole)), expected, "{md} {input} x{repeat}");
            let mut bytes: Vec<&[u8]> = vec![b""];
            for _ in 0..repeat {
                bytes.extend(input.as_bytes().chunks(1));
            }
            assert_eq!(hex(&digest(md, &bytes)), expected, "{md} bytewise");
            let mut unaligned = vec![0u8; input.len() + 1];
            unaligned[1..].copy_from_slice(input.as_bytes());
            let shifted = vec![&unaligned[1..]; repeat];
            assert_eq!(hex(&digest(md, &shifted)), expected, "{md} unaligned");
            let one_shot = input.repeat(repeat).into_bytes();
            let one_shot = match md {
                "SHA1" => sha1(&one_shot).to_vec(),
                "SHA256" => sha256(&one_shot).to_vec(),
                "SHA384" => sha384(&one_shot).to_vec(),
                _ => sha512(&one_shot).to_vec(),
            };
            assert_eq!(hex(&one_shot), expected, "{md} one-shot");
        }
    }

    /// The padding boundaries: messages of every length around one and two blocks, fed whole and split at
    /// every offset, agree with each other (the CAVP vectors in vectors.rs fix their values).
    #[test]
    fn split_updates_agree() {
        let msg: Vec<u8> = (0..300u32).map(|i| (i * 131 + 7) as u8).collect();
        for md in ["SHA1", "SHA256", "SHA384", "SHA512"] {
            for len in (0..=260).filter(|l| l % 64 < 3 || l % 64 > 52) {
                let whole = digest(md, &[&msg[..len]]);
                for cut in 0..=len {
                    let (a, b) = msg[..len].split_at(cut);
                    assert_eq!(digest(md, &[a, b]), whole, "{md} len {len} cut {cut}");
                }
            }
        }
    }

    /// SHA1_Transform runs the block function alone: on the initial state it is the compression of one block,
    /// with no padding, which FIPS 180-4's SHA-1 of a message one block long then pads with a second block.
    #[test]
    fn sha1_transform_is_one_compression() {
        let block = [0x61u8; 64];
        let mut t = ShaCtx::sha1_init();
        t.sha1_transform(&block);
        let mut u = ShaCtx::sha1_init();
        u.sha1_update(&block);
        assert_eq!(t.h, u.h, "a full block is compressed at once by update");
        assert_eq!((t.nl, t.nh, t.num), (0, 0, 0), "transform counts no length");
    }

    /// Bytes from a fixed xorshift, so a failure reproduces.
    fn pseudorandom(n: usize, seed: u64) -> Vec<u8> {
        let mut x = seed | 1;
        (0..n)
            .map(|_| {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                x as u8
            })
            .collect()
    }

    /// sha_test.cc's ABI tests run each path on 1, 2, 4 and 8 blocks (1 to 4 for SHA-512); here each path the
    /// CPU has must also leave the state the portable block function leaves, from a state not the initial
    /// one, on those counts and on odd ones.
    fn agrees<W: Copy + PartialEq + core::fmt::Debug, const N: usize, const B: usize>(
        paths: &[Entry<W, N, B>],
        nohw: fn(&mut [W; N], &[[u8; B]]),
        state: [W; N],
    ) -> usize {
        let mut ran = 0;
        for &(name, _, path) in paths.iter().filter(|p| p.1) {
            for (n, seed) in [(1, 1), (2, 2), (3, 3), (4, 4), (8, 5), (17, 6)] {
                let data = pseudorandom(n * B, seed);
                let blocks = data.as_chunks::<B>().0;
                let (mut want, mut got) = (state, state);
                nohw(&mut want, blocks);
                // SAFETY: the path's capability predicate, checked by the filter, holds on this CPU.
                unsafe { path(&mut got, blocks) };
                assert_eq!(got, want, "{name} on {n} blocks");
            }
            ran += 1;
        }
        ran
    }

    /// A block function a CPU may lack.
    type Path<W, const N: usize, const B: usize> = unsafe fn(&mut [W; N], &[[u8; B]]);
    /// A path's name, whether this CPU has it, and its block function.
    type Entry<W, const N: usize, const B: usize> = (&'static str, bool, Path<W, N, B>);

    #[test]
    fn hardware_paths_agree_with_nohw() {
        #[cfg(target_arch = "aarch64")]
        use super::asm::{sha1_armv8 as sha1_asm, sha512_armv8 as sha2_asm};
        #[cfg(target_arch = "x86_64")]
        use super::asm::{sha1_x86_64 as sha1_asm, sha512_x86_64 as sha2_asm};
        #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
        use super::internal::*;
        use super::sha1::sha1_block_data_order_nohw;
        use super::sha256::sha256_block_data_order_nohw;
        use super::sha512::sha512_block_data_order_nohw;

        #[cfg(target_arch = "x86_64")]
        let sha1_paths: &[Entry<u32, 5, 64>] = &[
            (
                "sha1 hw",
                sha1_hw_capable(),
                sha1_asm::sha1_block_data_order_hw,
            ),
            (
                "sha1 avx2",
                sha1_avx2_capable(),
                sha1_asm::sha1_block_data_order_avx2,
            ),
            (
                "sha1 avx",
                sha1_avx_capable(),
                sha1_asm::sha1_block_data_order_avx,
            ),
            (
                "sha1 ssse3",
                sha1_ssse3_capable(),
                sha1_asm::sha1_block_data_order_ssse3,
            ),
        ];
        #[cfg(target_arch = "x86_64")]
        let sha256_paths: &[Entry<u32, 8, 64>] = &[
            (
                "sha256 hw",
                sha256_hw_capable(),
                sha2_asm::sha256_block_data_order_hw,
            ),
            (
                "sha256 avx",
                sha256_avx_capable(),
                sha2_asm::sha256_block_data_order_avx,
            ),
            (
                "sha256 ssse3",
                sha256_ssse3_capable(),
                sha2_asm::sha256_block_data_order_ssse3,
            ),
        ];
        #[cfg(target_arch = "x86_64")]
        let sha512_paths: &[Entry<u64, 8, 128>] = &[(
            "sha512 avx",
            sha512_avx_capable(),
            sha2_asm::sha512_block_data_order_avx,
        )];
        #[cfg(target_arch = "aarch64")]
        let sha1_paths: &[Entry<u32, 5, 64>] = &[(
            "sha1 hw",
            sha1_hw_capable(),
            sha1_asm::sha1_block_data_order_hw,
        )];
        #[cfg(target_arch = "aarch64")]
        let sha256_paths: &[Entry<u32, 8, 64>] = &[(
            "sha256 hw",
            sha256_hw_capable(),
            sha2_asm::sha256_block_data_order_hw,
        )];
        #[cfg(target_arch = "aarch64")]
        let sha512_paths: &[Entry<u64, 8, 128>] = &[(
            "sha512 hw",
            sha512_hw_capable(),
            sha2_asm::sha512_block_data_order_hw,
        )];

        let s1: [u32; 5] = core::array::from_fn(|i| 0x9e3779b9u32.wrapping_mul(i as u32 + 1));
        let s256: [u32; 8] = core::array::from_fn(|i| 0x7f4a7c15u32.wrapping_mul(i as u32 + 3));
        let s512: [u64; 8] =
            core::array::from_fn(|i| 0x9e3779b97f4a7c15u64.wrapping_mul(i as u64 + 5));
        let ran = agrees(sha1_paths, sha1_block_data_order_nohw, s1)
            + agrees(sha256_paths, sha256_block_data_order_nohw, s256)
            + agrees(sha512_paths, sha512_block_data_order_nohw, s512);
        println!("{ran} hardware paths agree with the portable block functions");
    }
}
