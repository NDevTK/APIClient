//! BoringSSL's crypto/fipsmodule/aes/aes_nohw.cc.inc: a constant-time bitsliced AES for CPUs without AES instructions, in the form it has
//! for 64-bit words, which every target of this product has. The round keys are kept in the compact representation and expanded at each
//! call, as there. AES-192 is not ported: no caller has a key for it.

use super::{AES_BLOCK_SIZE, AesKey};

/// AES_NOHW_BATCH_SIZE: the blocks that go through the rounds together.
const BATCH_SIZE: usize = 4;

const ROW0_MASK: u64 = 0x000f000f000f000f;
const ROW1_MASK: u64 = 0x00f000f000f000f0;
const ROW2_MASK: u64 = 0x0f000f000f000f00;
const ROW3_MASK: u64 = 0xf000f000f000f000;

/// AES_NOHW_BATCH: four blocks in bitsliced order, word `i` with bit `i` of each byte. A word has a column in each 16 bits, a row in each
/// 4 of these and a block in each bit of those.
type Batch = [u64; 8];

/// AES_NOHW_SCHEDULE: each round key in every block of a batch.
struct Schedule {
    keys: [Batch; 15],
}

fn batch_set(batch: &mut Batch, block: [u64; 2], i: usize) {
    batch[i] = block[0];
    batch[i + 4] = block[1];
}

/// Swaps the bits of `a` under `mask` with those `shift` above them.
fn delta_swap(a: u64, mask: u64, shift: u32) -> u64 {
    let b = (a ^ (a >> shift)) & mask;
    a ^ b ^ (b << shift)
}

/// The bits of a word as nibbles of columns: with the eight bytes a0 to a7, the low halves of a0 to a3 come first.
fn compact_word(a: u64) -> u64 {
    let a = delta_swap(a, 0x00f000f000f000f0, 4);
    let a = delta_swap(a, 0x0000ff000000ff00, 8);
    delta_swap(a, 0x00000000ffff0000, 16)
}

/// The inverse of `compact_word`.
fn uncompact_word(a: u64) -> u64 {
    let a = delta_swap(a, 0x00000000ffff0000, 16);
    let a = delta_swap(a, 0x0000ff000000ff00, 8);
    delta_swap(a, 0x00f000f000f000f0, 4)
}

/// aes_nohw_compact_block: the low nibbles of the block's bytes in the first word and the high ones in the second.
fn compact_block(block: &[u8; AES_BLOCK_SIZE]) -> [u64; 2] {
    let both = u128::from_le_bytes(*block);
    let (a0, a1) = (compact_word(both as u64), compact_word((both >> 64) as u64));
    [
        (a0 & 0x00000000ffffffff) | (a1 << 32),
        (a1 & 0xffffffff00000000) | (a0 >> 32),
    ]
}

/// The inverse of `compact_block`.
fn uncompact_block([a0, a1]: [u64; 2]) -> [u8; AES_BLOCK_SIZE] {
    let b0 = uncompact_word((a0 & 0x00000000ffffffff) | (a1 << 32));
    let b1 = uncompact_word((a1 & 0xffffffff00000000) | (a0 >> 32));
    (u128::from(b0) | u128::from(b1) << 64).to_le_bytes()
}

fn swap_bits(batch: &mut Batch, a: usize, b: usize, mask: u64, shift: u32) {
    let swap = ((batch[a] >> shift) ^ batch[b]) & mask;
    batch[a] ^= swap << shift;
    batch[b] ^= swap;
}

/// aes_nohw_transpose: from blocks to bitsliced order and back.
fn transpose(batch: &mut Batch) {
    for a in [0, 2, 4, 6] {
        swap_bits(batch, a, a + 1, 0x5555555555555555, 1);
    }
    for a in [0, 1, 4, 5] {
        swap_bits(batch, a, a + 2, 0x3333333333333333, 2);
    }
}

/// aes_nohw_to_batch, of at most `BATCH_SIZE` blocks.
fn to_batch(blocks: &[[u8; AES_BLOCK_SIZE]]) -> Batch {
    let mut out = [0; 8];
    for (i, block) in blocks.iter().enumerate() {
        batch_set(&mut out, compact_block(block), i);
    }
    transpose(&mut out);
    out
}

/// aes_nohw_from_batch.
fn from_batch(blocks: &mut [[u8; AES_BLOCK_SIZE]], batch: &Batch) {
    let mut copy = *batch;
    transpose(&mut copy);
    for (i, block) in blocks.iter_mut().enumerate() {
        *block = uncompact_block([copy[i], copy[i + 4]]);
    }
}

fn add_round_key(batch: &mut Batch, key: &Batch) {
    for (word, key) in batch.iter_mut().zip(key) {
        *word ^= key;
    }
}

/// aes_nohw_sub_bytes: the S-box as the circuit of Boyar and Peralta, "A depth-16 circuit for the AES S-box",
/// <https://eprint.iacr.org/2011/332.pdf>, whose bits are numbered from the highest.
#[rustfmt::skip]
fn sub_bytes(batch: &mut Batch) {
    // See https://eprint.iacr.org/2009/191.pdf, Appendix C.
    let x0 = batch[7];
    let x1 = batch[6];
    let x2 = batch[5];
    let x3 = batch[4];
    let x4 = batch[3];
    let x5 = batch[2];
    let x6 = batch[1];
    let x7 = batch[0];

    // Figure 2, the top linear transformation.
    let y14 = x3 ^ x5;
    let y13 = x0 ^ x6;
    let y9 = x0 ^ x3;
    let y8 = x0 ^ x5;
    let t0 = x1 ^ x2;
    let y1 = t0 ^ x7;
    let y4 = y1 ^ x3;
    let y12 = y13 ^ y14;
    let y2 = y1 ^ x0;
    let y5 = y1 ^ x6;
    let y3 = y5 ^ y8;
    let t1 = x4 ^ y12;
    let y15 = t1 ^ x5;
    let y20 = t1 ^ x1;
    let y6 = y15 ^ x7;
    let y10 = y15 ^ t0;
    let y11 = y20 ^ y9;
    let y7 = x7 ^ y11;
    let y17 = y10 ^ y11;
    let y19 = y10 ^ y8;
    let y16 = t0 ^ y11;
    let y21 = y13 ^ y16;
    let y18 = x0 ^ y16;

    // Figure 3, the middle non-linear section.
    let t2 = y12 & y15;
    let t3 = y3 & y6;
    let t4 = t3 ^ t2;
    let t5 = y4 & x7;
    let t6 = t5 ^ t2;
    let t7 = y13 & y16;
    let t8 = y5 & y1;
    let t9 = t8 ^ t7;
    let t10 = y2 & y7;
    let t11 = t10 ^ t7;
    let t12 = y9 & y11;
    let t13 = y14 & y17;
    let t14 = t13 ^ t12;
    let t15 = y8 & y10;
    let t16 = t15 ^ t12;
    let t17 = t4 ^ t14;
    let t18 = t6 ^ t16;
    let t19 = t9 ^ t14;
    let t20 = t11 ^ t16;
    let t21 = t17 ^ y20;
    let t22 = t18 ^ y19;
    let t23 = t19 ^ y21;
    let t24 = t20 ^ y18;
    let t25 = t21 ^ t22;
    let t26 = t21 & t23;
    let t27 = t24 ^ t26;
    let t28 = t25 & t27;
    let t29 = t28 ^ t22;
    let t30 = t23 ^ t24;
    let t31 = t22 ^ t26;
    let t32 = t31 & t30;
    let t33 = t32 ^ t24;
    let t34 = t23 ^ t33;
    let t35 = t27 ^ t33;
    let t36 = t24 & t35;
    let t37 = t36 ^ t34;
    let t38 = t27 ^ t36;
    let t39 = t29 & t38;
    let t40 = t25 ^ t39;
    let t41 = t40 ^ t37;
    let t42 = t29 ^ t33;
    let t43 = t29 ^ t40;
    let t44 = t33 ^ t37;
    let t45 = t42 ^ t41;
    let z0 = t44 & y15;
    let z1 = t37 & y6;
    let z2 = t33 & x7;
    let z3 = t43 & y16;
    let z4 = t40 & y1;
    let z5 = t29 & y7;
    let z6 = t42 & y11;
    let z7 = t45 & y17;
    let z8 = t41 & y10;
    let z9 = t44 & y12;
    let z10 = t37 & y3;
    let z11 = t33 & y4;
    let z12 = t43 & y13;
    let z13 = t40 & y5;
    let z14 = t29 & y2;
    let z15 = t42 & y9;
    let z16 = t45 & y14;
    let z17 = t41 & y8;

    // Figure 4, bottom linear transformation.
    let t46 = z15 ^ z16;
    let t47 = z10 ^ z11;
    let t48 = z5 ^ z13;
    let t49 = z9 ^ z10;
    let t50 = z2 ^ z12;
    let t51 = z2 ^ z5;
    let t52 = z7 ^ z8;
    let t53 = z0 ^ z3;
    let t54 = z6 ^ z7;
    let t55 = z16 ^ z17;
    let t56 = z12 ^ t48;
    let t57 = t50 ^ t53;
    let t58 = z4 ^ t46;
    let t59 = z3 ^ t54;
    let t60 = t46 ^ t57;
    let t61 = z14 ^ t57;
    let t62 = t52 ^ t58;
    let t63 = t49 ^ t58;
    let t64 = z4 ^ t59;
    let t65 = t61 ^ t62;
    let t66 = z1 ^ t63;
    let s0 = t59 ^ t63;
    let s6 = t56 ^ !t62;
    let s7 = t48 ^ !t60;
    let t67 = t64 ^ t65;
    let s3 = t53 ^ t66;
    let s4 = t51 ^ t66;
    let s5 = t47 ^ t65;
    let s1 = t64 ^ !s3;
    let s2 = t55 ^ !t67;

    batch[0] = s7;
    batch[1] = s6;
    batch[2] = s5;
    batch[3] = s4;
    batch[4] = s3;
    batch[5] = s2;
    batch[6] = s1;
    batch[7] = s0;

    // aes_nohw_sub_bytes_inv_affine inverts the affine transform portion of the AES
    // S-box, defined in FIPS PUB 197, section 5.1.1, step 2.
}

/// aes_nohw_sub_bytes_inv_affine: the inverse of the S-box's affine step with that step's constant put in front.
fn sub_bytes_inv_affine(batch: &mut Batch) {
    let a = *batch;
    for (i, word) in batch.iter_mut().enumerate() {
        *word = a[(i + 2) % 8] ^ a[(i + 5) % 8] ^ a[(i + 7) % 8];
    }
    batch[0] = !batch[0];
    batch[2] = !batch[2];
}

/// aes_nohw_inv_sub_bytes: the inverse S-box is the S-box between two inverses of its affine step.
fn inv_sub_bytes(batch: &mut Batch) {
    sub_bytes_inv_affine(batch);
    sub_bytes(batch);
    sub_bytes_inv_affine(batch);
}

/// aes_nohw_rotate_cols_right of one row.
fn rotate_cols_right(row: u64, columns: u32) -> u64 {
    row.rotate_right(16 * columns)
}

fn shift_rows(batch: &mut Batch) {
    for word in batch {
        *word = (*word & ROW0_MASK)
            | rotate_cols_right(*word & ROW1_MASK, 1)
            | rotate_cols_right(*word & ROW2_MASK, 2)
            | rotate_cols_right(*word & ROW3_MASK, 3);
    }
}

fn inv_shift_rows(batch: &mut Batch) {
    for word in batch {
        *word = (*word & ROW0_MASK)
            | rotate_cols_right(*word & ROW1_MASK, 3)
            | rotate_cols_right(*word & ROW2_MASK, 2)
            | rotate_cols_right(*word & ROW3_MASK, 1);
    }
}

/// Each row in the place of the one before it.
fn rotate_rows_down(v: u64) -> u64 {
    ((v >> 4) & 0x0fff0fff0fff0fff) | ((v << 12) & 0xf000f000f000f000)
}

fn rotate_rows_twice(v: u64) -> u64 {
    ((v >> 8) & 0x00ff00ff00ff00ff) | ((v << 8) & 0xff00ff00ff00ff00)
}

/// aes_nohw_mix_columns: b_i = 02 (a_i + a_(i+1)) + a_(i+1) + a_(i+2) + a_(i+3) over the rows i, where a multiplication by 02 moves each bit
/// up and adds the highest to bits 0, 1, 3 and 4.
fn mix_columns(batch: &mut Batch) {
    let r = batch.map(rotate_rows_down);
    let a_r: Batch = std::array::from_fn(|i| batch[i] ^ r[i]);
    for i in 0..8 {
        let doubled = a_r[(i + 7) % 8] ^ if matches!(i, 1 | 3 | 4) { a_r[7] } else { 0 };
        batch[i] = doubled ^ r[i] ^ rotate_rows_twice(a_r[i]);
    }
}

/// aes_nohw_inv_mix_columns: the inverse matrix is that of MixColumns times [05 00 04 00], as bsaes-x86_64.pl has it from Jussi Kivilinna.
fn inv_mix_columns(batch: &mut Batch) {
    let a = *batch;
    // 05 a_i + 04 a_(i+2) = 04 (a_i + a_(i+2)) + a_i.
    let s: Batch = std::array::from_fn(|i| a[i] ^ rotate_rows_twice(a[i]));
    *batch = [
        a[0] ^ s[6],
        a[1] ^ s[6] ^ s[7],
        a[2] ^ s[0] ^ s[7],
        a[3] ^ s[1] ^ s[6],
        a[4] ^ s[2] ^ s[6] ^ s[7],
        a[5] ^ s[3] ^ s[7],
        a[6] ^ s[4],
        a[7] ^ s[5],
    ];
    mix_columns(batch);
}

fn encrypt_batch(key: &Schedule, rounds: usize, batch: &mut Batch) {
    add_round_key(batch, &key.keys[0]);
    for round_key in &key.keys[1..rounds] {
        sub_bytes(batch);
        shift_rows(batch);
        mix_columns(batch);
        add_round_key(batch, round_key);
    }
    sub_bytes(batch);
    shift_rows(batch);
    add_round_key(batch, &key.keys[rounds]);
}

fn decrypt_batch(key: &Schedule, rounds: usize, batch: &mut Batch) {
    add_round_key(batch, &key.keys[rounds]);
    inv_shift_rows(batch);
    inv_sub_bytes(batch);
    for round_key in key.keys[1..rounds].iter().rev() {
        add_round_key(batch, round_key);
        inv_mix_columns(batch);
        inv_shift_rows(batch);
        inv_sub_bytes(batch);
    }
    add_round_key(batch, &key.keys[0]);
}

// Key schedule.

/// The two halves of a round key in the compact representation, as `rd_key` has them.
fn store(block: [u64; 2]) -> [u8; AES_BLOCK_SIZE] {
    (u128::from(block[0]) | u128::from(block[1]) << 64).to_le_bytes()
}

fn load(round_key: &[u8; AES_BLOCK_SIZE]) -> [u64; 2] {
    let both = u128::from_le_bytes(*round_key);
    [both as u64, (both >> 64) as u64]
}

/// aes_nohw_expand_round_keys.
fn expand_round_keys(key: &AesKey) -> Schedule {
    let mut out = Schedule { keys: [[0; 8]; 15] };
    for (batch, round_key) in out.keys.iter_mut().zip(&key.rd_key[..=key.rounds]) {
        for i in 0..BATCH_SIZE {
            batch_set(batch, load(round_key), i);
        }
        transpose(batch);
    }
    out
}

const RCON: [u8; 10] = [0x01, 0x02, 0x04, 0x08, 0x10, 0x20, 0x40, 0x80, 0x1b, 0x36];

/// aes_nohw_rcon_slice: the nibble of a round constant that word `i` of a compact block has.
fn rcon_slice(rcon: u8, i: usize) -> u64 {
    u64::from((rcon >> (i * BATCH_SIZE)) & 0xf)
}

/// aes_nohw_sub_block: SubBytes of one compact block.
fn sub_block(block: [u64; 2]) -> [u64; 2] {
    let mut batch = [0; 8];
    batch_set(&mut batch, block, 0);
    transpose(&mut batch);
    sub_bytes(&mut batch);
    transpose(&mut batch);
    [batch[0], batch[4]]
}

/// Each column with those before it added.
fn propagate(v: u64) -> u64 {
    v ^ (v << 16) ^ (v << 32) ^ (v << 48)
}

/// aes_nohw_setup_key_128.
pub fn setup_key_128(key: &[u8; 16]) -> AesKey {
    let mut out = AesKey::empty(10);
    let mut block = compact_block(key);
    out.rd_key[0] = store(block);
    for i in 1..=10 {
        let sub = sub_block(block);
        for (j, word) in block.iter_mut().enumerate() {
            // The round constant and the word that went through the S-box, turned by a byte, go into the first word.
            *word ^= rcon_slice(RCON[i - 1], j) ^ (rotate_rows_down(sub[j]) >> 48);
            *word = propagate(*word);
        }
        out.rd_key[i] = store(block);
    }
    out
}

/// aes_nohw_setup_key_256: each iteration makes two round keys.
pub fn setup_key_256(key: &[u8; 32]) -> AesKey {
    let mut out = AesKey::empty(14);
    let [first, second] = key.as_chunks::<16>().0 else {
        unreachable!("two halves of 16 bytes");
    };
    let (mut block1, mut block2) = (compact_block(first), compact_block(second));
    out.rd_key[0] = store(block1);
    out.rd_key[1] = store(block2);
    for i in (2..=14).step_by(2) {
        let sub = sub_block(block2);
        for (j, word) in block1.iter_mut().enumerate() {
            *word ^= rcon_slice(RCON[i / 2 - 1], j) ^ (rotate_rows_down(sub[j]) >> 48);
            *word = propagate(*word);
        }
        out.rd_key[i] = store(block1);
        if i == 14 {
            break;
        }
        let sub = sub_block(block1);
        for (word, sub) in block2.iter_mut().zip(sub) {
            *word = propagate(*word ^ (sub >> 48));
        }
        out.rd_key[i + 1] = store(block2);
    }
    out
}

// External API.

/// aes_nohw_encrypt.
pub fn encrypt(key: &AesKey, block: &mut [u8; AES_BLOCK_SIZE]) {
    let mut batch = to_batch(std::slice::from_ref(block));
    encrypt_batch(&expand_round_keys(key), key.rounds, &mut batch);
    from_batch(std::slice::from_mut(block), &batch);
}

/// aes_nohw_ctr32_encrypt_blocks: whole blocks in place, XORed with the encryptions of `ivec`, whose last four bytes count them, big
/// endian and without a carry.
pub fn ctr32_encrypt_blocks(
    key: &AesKey,
    ivec: &[u8; AES_BLOCK_SIZE],
    blocks: &mut [[u8; AES_BLOCK_SIZE]],
) {
    let schedule = expand_round_keys(key);
    let mut ctr = u32::from_be_bytes(ivec[12..].try_into().expect("four bytes"));
    for blocks in blocks.chunks_mut(BATCH_SIZE) {
        let mut ivs = [*ivec; BATCH_SIZE];
        for iv in &mut ivs {
            iv[12..].copy_from_slice(&ctr.to_be_bytes());
            ctr = ctr.wrapping_add(1);
        }
        let ivs = &mut ivs[..blocks.len()];
        let mut batch = to_batch(ivs);
        encrypt_batch(&schedule, key.rounds, &mut batch);
        from_batch(ivs, &batch);
        for (block, mask) in blocks.iter_mut().zip(ivs) {
            super::xor16(block, mask);
        }
    }
}

/// aes_nohw_cbc_encrypt, encrypting: a block waits for the one before it.
pub fn cbc_encrypt(key: &AesKey, ivec: &[u8; AES_BLOCK_SIZE], blocks: &mut [[u8; AES_BLOCK_SIZE]]) {
    let schedule = expand_round_keys(key);
    let mut iv = *ivec;
    for block in blocks {
        super::xor16(block, &iv);
        let mut batch = to_batch(std::slice::from_ref(block));
        encrypt_batch(&schedule, key.rounds, &mut batch);
        from_batch(std::slice::from_mut(block), &batch);
        iv = *block;
    }
}

/// aes_nohw_cbc_encrypt, decrypting.
pub fn cbc_decrypt(key: &AesKey, ivec: &[u8; AES_BLOCK_SIZE], blocks: &mut [[u8; AES_BLOCK_SIZE]]) {
    let schedule = expand_round_keys(key);
    let mut iv = *ivec;
    for blocks in blocks.chunks_mut(BATCH_SIZE) {
        let mut batch = to_batch(blocks);
        decrypt_batch(&schedule, key.rounds, &mut batch);
        let mut copy = [[0; AES_BLOCK_SIZE]; BATCH_SIZE];
        from_batch(&mut copy[..blocks.len()], &batch);
        for (block, plain) in blocks.iter_mut().zip(&copy) {
            let sealed = *block;
            *block = *plain;
            super::xor16(block, &iv);
            iv = sealed;
        }
    }
}
