//! The fuzz targets' fixed-seed generator: every run draws the same client random, GREASE, extension
//! permutation and key shares, so seed inputs can carry server messages computed for them.

use apiclient_net_stack::base::rand_util::CryptoRng;

/// SplitMix64 from a fixed seed.
pub struct FixedRng(pub u64);

/// The seed both TLS 1.2 targets and their seed inputs use.
pub const SEED: u64 = 0x7431_3220_6675_7a7a;

impl CryptoRng for FixedRng {
    fn fill_bytes(&mut self, out: &mut [u8]) {
        for chunk in out.chunks_mut(8) {
            self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mut z = self.0;
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            let bytes = (z ^ (z >> 31)).to_le_bytes();
            chunk.copy_from_slice(&bytes[..chunk.len()]);
        }
    }
}
