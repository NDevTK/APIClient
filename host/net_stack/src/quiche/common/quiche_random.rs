//! quiche/common/quiche_random.cc at 0b2bc13f: the random source QUIC draws from. Secure randomness (connection
//! IDs, stateless reset tokens) comes from the OS, as BoringSSL's RAND_bytes does; insecure randomness (GREASE,
//! the transport parameters' shuffle, padding choices) comes from xoshiro256++ 1.0, whose per-thread state is
//! seeded from the OS.

use std::cell::Cell;

pub trait QuicheRandom {
    /// Fills `data` with cryptographically secure random bytes.
    fn rand_bytes(&self, data: &mut [u8]);
    /// A cryptographically secure random integer.
    fn rand_uint64(&self) -> u64;
    /// Fills `data` with random bytes that need not be secure.
    fn insecure_rand_bytes(&self, data: &mut [u8]);
    /// A random integer that need not be secure.
    fn insecure_rand_uint64(&self) -> u64;
}

/// The OS's entropy; a source that cannot answer is fatal, as it is for BoringSSL's RAND_bytes.
fn os_rand_bytes(data: &mut [u8]) {
    getrandom::fill(data).expect("the OS entropy source answers");
}

fn os_rand_u64() -> u64 {
    let mut b = [0u8; 8];
    os_rand_bytes(&mut b);
    u64::from_ne_bytes(b)
}

thread_local! {
    static XOSHIRO256_STATE: Cell<[u64; 4]> =
        Cell::new([os_rand_u64(), os_rand_u64(), os_rand_u64(), os_rand_u64()]);
}

/// xoshiro256++ 1.0 (prng.di.unimi.it/xoshiro256plusplus.c, public domain): the next output from state `s`,
/// which it advances.
pub(crate) fn xoshiro256_plus_plus_from(s: &mut [u64; 4]) -> u64 {
    let result = s[0].wrapping_add(s[3]).rotate_left(23).wrapping_add(s[0]);
    let t = s[1] << 17;
    s[2] ^= s[0];
    s[3] ^= s[1];
    s[1] ^= s[2];
    s[0] ^= s[3];
    s[2] ^= t;
    s[3] = s[3].rotate_left(45);
    result
}

/// The next output of this thread's generator.
fn xoshiro256_plus_plus() -> u64 {
    XOSHIRO256_STATE.with(|cell| {
        let mut s = cell.get();
        let result = xoshiro256_plus_plus_from(&mut s);
        cell.set(s);
        result
    })
}

struct DefaultQuicheRandom;

impl QuicheRandom for DefaultQuicheRandom {
    fn rand_bytes(&self, data: &mut [u8]) {
        os_rand_bytes(data);
    }

    fn rand_uint64(&self) -> u64 {
        os_rand_u64()
    }

    fn insecure_rand_bytes(&self, data: &mut [u8]) {
        for chunk in data.chunks_mut(8) {
            let random_bytes64 = xoshiro256_plus_plus().to_ne_bytes();
            chunk.copy_from_slice(&random_bytes64[..chunk.len()]);
        }
    }

    fn insecure_rand_uint64(&self) -> u64 {
        xoshiro256_plus_plus()
    }
}

/// The process's random source.
pub fn get_instance() -> &'static dyn QuicheRandom {
    static RANDOM: DefaultQuicheRandom = DefaultQuicheRandom;
    &RANDOM
}
