//! quiche/quic/test_tools/mock_random.cc at 0b2bc13f: a random source whose bytes and integers are fixed, so a
//! test can predict them. Its gMock expectations have no counterpart, and ChangeValue and ResetBase are not
//! ported until a ported test calls them; the default behaviour is the whole mock.

use crate::quiche::quic::core::crypto::quic_random::QuicRandom;

pub struct MockRandom {
    base: u32,
}

impl Default for MockRandom {
    /// A source whose base is 0xDEADBEEF.
    fn default() -> Self {
        Self { base: 0xDEAD_BEEF }
    }
}

impl QuicRandom for MockRandom {
    /// Every byte is 'r'.
    fn rand_bytes(&self, data: &mut [u8]) {
        data.fill(b'r');
    }

    /// The base.
    fn rand_uint64(&self) -> u64 {
        u64::from(self.base)
    }

    fn insecure_rand_bytes(&self, data: &mut [u8]) {
        self.rand_bytes(data);
    }

    fn insecure_rand_uint64(&self) -> u64 {
        self.rand_uint64()
    }
}
