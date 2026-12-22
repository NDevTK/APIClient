//! BoringSSL's crypto/chacha at 7968531b: ChaCha20 (RFC 8439 §2.4 The ChaCha20 Encryption Algorithm), its
//! portable chacha_core. QUIC's ChaCha20 header protection takes one block per packet, where BoringSSL's vector
//! assembly gains nothing. CRYPTO_hchacha20 is not ported: only XChaCha20-Poly1305 calls it.

#[cfg(test)]
mod chacha_test;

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
        quarter_round(&mut x, 0, 4, 8, 12);
        quarter_round(&mut x, 1, 5, 9, 13);
        quarter_round(&mut x, 2, 6, 10, 14);
        quarter_round(&mut x, 3, 7, 11, 15);
        quarter_round(&mut x, 0, 5, 10, 15);
        quarter_round(&mut x, 1, 6, 11, 12);
        quarter_round(&mut x, 2, 7, 8, 13);
        quarter_round(&mut x, 3, 4, 9, 14);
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

/// CRYPTO_chacha_20: `inout` XORed in place with the ChaCha20 keystream of `key` and `nonce` from block
/// `counter`. The 32-bit block counter wraps to zero without carrying into the nonce, as BoringSSL's does on
/// every platform.
pub fn crypto_chacha_20(inout: &mut [u8], key: &[u8; 32], nonce: &[u8; 12], counter: u32) {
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
    for block in inout.chunks_mut(64) {
        let keystream = chacha_core(&input);
        for (byte, key_byte) in block.iter_mut().zip(keystream) {
            *byte ^= key_byte;
        }
        input[12] = input[12].wrapping_add(1);
    }
}
