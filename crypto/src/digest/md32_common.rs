//! md32_common.h: the collector the 32-bit hashes share. It gathers input into whole blocks for the hash's block
//! function, then appends FIPS 180-4 §5.1.1's padding: a 1 bit, zeros, and the message length in bits as a
//! 64-bit integer.

/// The 64-byte block every md32 hash has (SHA_CBLOCK, SHA256_CBLOCK).
pub const MD32_CBLOCK: usize = 64;

/// The traits struct md32_common.h's templates take: the hash's chaining value and its block function. Every
/// hash ported here (SHA-1, SHA-256) has kLengthIsBigEndian set; MD4 and MD5, the little-endian ones, are not
/// ported.
pub trait Md32Traits {
    /// The chaining value `h`, the hash's state between blocks.
    type State: Copy;
    /// HashBlocks: incorporates `blocks` into `state`.
    fn hash_blocks(state: &mut Self::State, blocks: &[[u8; MD32_CBLOCK]]);
}

/// A hash context md32_common.h's templates run over: the chaining value `h`, the bits hashed so far as `nh`
/// and `nl` (high and low words), and the partial block `data` whose first `num` bytes are pending. Bytes of
/// `data` past `num` are zero.
pub struct Md32Ctx<T: Md32Traits> {
    pub h: T::State,
    pub nl: u32,
    pub nh: u32,
    pub data: [u8; MD32_CBLOCK],
    pub num: usize,
}

impl<T: Md32Traits> Clone for Md32Ctx<T> {
    fn clone(&self) -> Self {
        Self {
            h: self.h,
            nl: self.nl,
            nh: self.nh,
            data: self.data,
            num: self.num,
        }
    }
}

impl<T: Md32Traits> Md32Ctx<T> {
    /// A context at chaining value `h` with nothing hashed, as each hash's init leaves it.
    pub const fn new(h: T::State) -> Self {
        Self {
            h,
            nl: 0,
            nh: 0,
            data: [0; MD32_CBLOCK],
            num: 0,
        }
    }
}

/// crypto_md32_update: hashes `input` into `ctx`. The bit count wraps at 2^64, as the C counters do.
pub fn crypto_md32_update<T: Md32Traits>(ctx: &mut Md32Ctx<T>, mut input: &[u8]) {
    if input.is_empty() {
        return;
    }
    let l = ctx.nl.wrapping_add((input.len() as u32) << 3);
    if l < ctx.nl {
        // Handle carries.
        ctx.nh = ctx.nh.wrapping_add(1);
    }
    ctx.nh = ctx.nh.wrapping_add((input.len() >> 29) as u32);
    ctx.nl = l;

    let n = ctx.num;
    if n != 0 {
        if input.len() >= MD32_CBLOCK - n {
            ctx.data[n..].copy_from_slice(&input[..MD32_CBLOCK - n]);
            T::hash_blocks(&mut ctx.h, core::slice::from_ref(&ctx.data));
            input = &input[MD32_CBLOCK - n..];
            ctx.num = 0;
            // Keep `data` zeroed when unused.
            ctx.data = [0; MD32_CBLOCK];
        } else {
            ctx.data[n..n + input.len()].copy_from_slice(input);
            ctx.num += input.len();
            return;
        }
    }

    let (blocks, rest) = input.as_chunks::<MD32_CBLOCK>();
    if !blocks.is_empty() {
        T::hash_blocks(&mut ctx.h, blocks);
    }
    if !rest.is_empty() {
        ctx.num = rest.len();
        ctx.data[..rest.len()].copy_from_slice(rest);
    }
}

/// crypto_md32_final: incorporates the partial block and the trailing length into `ctx.h`, and clears the
/// partial block. Serializing `h` into the digest is the caller's.
pub fn crypto_md32_final<T: Md32Traits>(ctx: &mut Md32Ctx<T>) {
    // `data` always has room for at least one byte. A full block would have been consumed.
    let mut n = ctx.num;
    debug_assert!(
        n < MD32_CBLOCK,
        "update hashes every full block, so {n} pending bytes are fewer than a block"
    );
    ctx.data[n] = 0x80;
    n += 1;

    // Fill the block with zeros if there isn't room for a 64-bit length.
    if n > MD32_CBLOCK - 8 {
        ctx.data[n..].fill(0);
        n = 0;
        T::hash_blocks(&mut ctx.h, core::slice::from_ref(&ctx.data));
    }
    ctx.data[n..MD32_CBLOCK - 8].fill(0);

    // Append a 64-bit length to the block and process it.
    ctx.data[MD32_CBLOCK - 8..MD32_CBLOCK - 4].copy_from_slice(&ctx.nh.to_be_bytes());
    ctx.data[MD32_CBLOCK - 4..].copy_from_slice(&ctx.nl.to_be_bytes());
    T::hash_blocks(&mut ctx.h, core::slice::from_ref(&ctx.data));
    ctx.num = 0;
    ctx.data = [0; MD32_CBLOCK];
}
