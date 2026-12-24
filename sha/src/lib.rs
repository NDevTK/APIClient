//! The secure hash functions of FIPS 180-4, over whole blocks, with a state between two of them that is plain bytes: who hashes a
//! long message can stop behind any block, keep the state with everything else it keeps, and go on later.

pub mod sha1;
pub mod sha256;
pub mod sha512;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hash {
    Sha1,
    Sha256,
    Sha384,
    Sha512,
}

/// The state between two blocks: the words of the chaining value, each big-endian, then zeros.
pub type State = [u8; 64];

impl Hash {
    /// The bytes of a digest.
    pub const fn size(self) -> usize {
        match self {
            Hash::Sha1 => 20,
            Hash::Sha256 => 32,
            Hash::Sha384 => 48,
            Hash::Sha512 => 64,
        }
    }

    /// The bytes of a block.
    pub const fn block(self) -> usize {
        match self {
            Hash::Sha1 | Hash::Sha256 => 64,
            Hash::Sha384 | Hash::Sha512 => 128,
        }
    }

    /// The state ahead of the first block.
    pub fn start(self) -> State {
        match self {
            Hash::Sha1 => narrow(&sha1::SHA1_INITIAL),
            Hash::Sha256 => narrow(&sha256::SHA256_INITIAL),
            Hash::Sha384 => wide(&sha512::SHA384_INITIAL),
            Hash::Sha512 => wide(&sha512::SHA512_INITIAL),
        }
    }

    /// `state` behind these blocks, which are whole.
    pub fn blocks(self, state: &State, blocks: &[u8]) -> State {
        debug_assert!(
            blocks.len().is_multiple_of(self.block()),
            "{} bytes are not whole blocks of {}",
            blocks.len(),
            self.block()
        );
        match self {
            Hash::Sha1 => {
                let mut words = narrow_of::<5>(state);
                sha1::sha1_block_data_order_nohw(&mut words, blocks.as_chunks().0);
                narrow(&words)
            }
            Hash::Sha256 => {
                let mut words = narrow_of::<8>(state);
                sha256::sha256_block_data_order_nohw(&mut words, blocks.as_chunks().0);
                narrow(&words)
            }
            Hash::Sha384 | Hash::Sha512 => {
                let mut words = wide_of(state);
                sha512::sha512_block_data_order_nohw(&mut words, blocks.as_chunks().0);
                wide(&words)
            }
        }
    }

    /// The state behind a message of `length` bytes whose bytes behind its last whole block are `rest`: FIPS 180-4 §5.1 Padding the
    /// Message. The digest is its first `size` bytes.
    pub fn end(self, state: &State, rest: &[u8], length: u64) -> State {
        let block = self.block();
        debug_assert!(
            rest.len() as u64 == length % block as u64,
            "{} bytes are not what {length} leave behind blocks of {block}",
            rest.len()
        );
        // The bits' count is the last eighth of a block.
        let count = block / 8;
        let mut last = [0; 256];
        last[..rest.len()].copy_from_slice(rest);
        last[rest.len()] = 0x80;
        let has_room = rest.len() + 1 + count <= block;
        let end = if has_room { block } else { 2 * block };
        let bits = (u128::from(length) * 8).to_be_bytes();
        last[end - count..end].copy_from_slice(&bits[16 - count..]);
        self.blocks(state, &last[..end])
    }

    /// The digest of the whole message.
    pub fn digest(self, message: &[u8]) -> Vec<u8> {
        let (whole, rest) = message.split_at(message.len() - message.len() % self.block());
        let state = self.blocks(&self.start(), whole);
        self.end(&state, rest, message.len() as u64)[..self.size()].to_vec()
    }
}

fn narrow(words: &[u32]) -> State {
    let mut state = [0; 64];
    for (to, word) in state.as_chunks_mut().0.iter_mut().zip(words) {
        *to = word.to_be_bytes();
    }
    state
}

fn narrow_of<const N: usize>(state: &State) -> [u32; N] {
    std::array::from_fn(|i| u32::from_be_bytes(state.as_chunks().0[i]))
}

fn wide(words: &[u64; 8]) -> State {
    let mut state = [0; 64];
    for (to, word) in state.as_chunks_mut().0.iter_mut().zip(words) {
        *to = word.to_be_bytes();
    }
    state
}

fn wide_of(state: &State) -> [u64; 8] {
    std::array::from_fn(|i| u64::from_be_bytes(state.as_chunks().0[i]))
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Hash; 4] = [Hash::Sha1, Hash::Sha256, Hash::Sha384, Hash::Sha512];

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    /// The examples that NIST publishes with FIPS 180-4.
    #[test]
    fn the_digests_are_those_of_the_standard() {
        assert_eq!(
            ALL.map(|hash| hex(&hash.digest(b"abc"))),
            [
                "a9993e364706816aba3e25717850c26c9cd0d89d",
                "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
                "cb00753f45a35e8bb5a03d699ac65007272c32ab0eded1631a8b605a43ff5bed\
                 8086072ba1e7cc2358baeca134c825a7",
                "ddaf35a193617abacc417349ae20413112e6fa4e89a97ea20a9eeee64b55d39a\
                 2192992a274fc1a836ba3c23a3feebbd454d4423643ce80e2a9ac94fa54ca49f",
            ]
        );
        // One of 56 bytes, whose padding needs a second block.
        let two = b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq";
        assert_eq!(
            hex(&Hash::Sha256.digest(two)),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
        assert_eq!(
            hex(&Hash::Sha1.digest(&vec![b'a'; 1_000_000])),
            "34aa973cd4c4daa4f61eeb2bdbad27316534016f"
        );
    }

    /// A hash that stops behind every block says what one says that does not.
    #[test]
    fn a_hash_goes_on_from_its_state() {
        let message: Vec<u8> = (0..700u32).map(|i| (i * 131 + 7) as u8).collect();
        for hash in ALL {
            for length in 0..message.len() {
                let (whole, rest) = message[..length].split_at(length - length % hash.block());
                let state = whole
                    .chunks(hash.block())
                    .fold(hash.start(), |state, block| hash.blocks(&state, block));
                let end = hash.end(&state, rest, length as u64);
                assert_eq!(end[..hash.size()], hash.digest(&message[..length])[..]);
            }
        }
    }
}
