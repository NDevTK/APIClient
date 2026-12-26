//! quiche/http2/test_tools/http2_random.cc at ac027f30: the tests' random generator, a ChaCha20 keystream under
//! a 32-byte key with a zero nonce and a block counter that advances once per draw. A key reproduces its
//! sequence, so a failure seen with one key can be replayed. UniformInRange and Skewed are ported with the first
//! test that draws them.

use crypto::chacha::crypto_chacha_20;

pub struct Http2Random {
    key: [u8; 32],
    counter: u32,
}

impl Http2Random {
    /// A generator under a fresh key from the OS, which `key()` reports so the run can be reproduced.
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        let mut key = [0u8; 32];
        getrandom::fill(&mut key).expect("the OS entropy source answers");
        Self { key, counter: 0 }
    }

    /// A generator under `key`, 64 hex digits, giving the same sequence as every other generator under it.
    pub fn with_key(key: &str) -> Self {
        assert_eq!(key.len(), 64, "a key is 32 bytes in hex: {key}");
        let mut k = [0u8; 32];
        for (i, b) in k.iter_mut().enumerate() {
            *b = u8::from_str_radix(&key[2 * i..2 * i + 2], 16).expect("a key is hex");
        }
        Self { key: k, counter: 0 }
    }

    pub fn key(&self) -> String {
        self.key.iter().map(|b| format!("{b:02x}")).collect()
    }

    pub fn fill_random(&mut self, buffer: &mut [u8]) {
        buffer.fill(0);
        crypto_chacha_20(buffer, &self.key, &[0; 12], self.counter);
        self.counter = self.counter.wrapping_add(1);
    }

    pub fn rand64(&mut self) -> u64 {
        let mut bytes = [0u8; 8];
        self.fill_random(&mut bytes);
        u64::from_ne_bytes(bytes)
    }

    /// A number in [0, n).
    pub fn uniform(&mut self, n: u32) -> u32 {
        (self.rand64() % u64::from(n)) as u32
    }

    /// A number in [lo, hi).
    pub fn uniform_in_range(&mut self, lo: u64, hi: u64) -> u64 {
        lo + self.rand64() % (hi - lo)
    }

    /// A number of logarithmically random scale, below 2^max_log.
    pub fn skewed(&mut self, max_log: u32) -> u32 {
        let base = self.rand32() % (max_log + 1);
        let mask = if base < 32 { 1u32 << base } else { 0 }.wrapping_sub(1);
        self.rand32() & mask
    }

    /// A number in [0, max] that skews low.
    pub fn random_size_skewed_low(&mut self, max: u64) -> u64 {
        (max as f64 * self.rand_double().powi(2)).round() as u64
    }

    /// A number in [0, 1).
    pub fn rand_double(&mut self) -> f64 {
        f64::from_bits((1023u64 << 52) | (self.rand64() & 0xf_ffff_ffff_ffff)) - 1.0
    }

    pub fn rand_float(&mut self) -> f32 {
        self.rand_double() as f32
    }

    /// True with chance 1/n.
    pub fn one_in(&mut self, n: u32) -> bool {
        self.uniform(n) == 0
    }

    pub fn rand8(&mut self) -> u8 {
        self.rand64() as u8
    }

    pub fn rand16(&mut self) -> u16 {
        self.rand64() as u16
    }

    pub fn rand32(&mut self) -> u32 {
        self.rand64() as u32
    }

    /// `length` random bytes.
    pub fn rand_string(&mut self, length: usize) -> Vec<u8> {
        let mut result = vec![0u8; length];
        self.fill_random(&mut result);
        result
    }

    /// `length` characters drawn from `alphabet`.
    pub fn rand_string_with_alphabet(&mut self, length: usize, alphabet: &[u8]) -> Vec<u8> {
        (0..length)
            .map(|_| alphabet[self.uniform(alphabet.len() as u32) as usize])
            .collect()
    }
}
