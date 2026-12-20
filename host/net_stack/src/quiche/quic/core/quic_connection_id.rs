//! quiche/quic/core/quic_connection_id.cc at 0b2bc13f: a connection ID of 0 to 255 bytes (RFC 9000 §5.1
//! Connection ID), kept inline up to 23 bytes as quiche keeps it, and on the heap beyond.

use std::cmp::Ordering;
use std::fmt;
use std::hash::{BuildHasher, Hash, Hasher, RandomState};
use std::sync::OnceLock;

/// Whether a header carries a connection ID.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u8)]
#[allow(non_camel_case_types)]
pub enum QuicConnectionIdIncluded {
    CONNECTION_ID_PRESENT = 1,
    CONNECTION_ID_ABSENT = 2,
}

/// The longest connection ID a length-prefixed field may carry (RFC 9000 §17.2 Long Header Packets).
pub const QUIC_MAX_CONNECTION_ID_WITH_LENGTH_PREFIX_LENGTH: u8 = 20;
/// The longest connection ID gQUIC's 4-bit length encoding carries.
pub const QUIC_MAX_CONNECTION_ID_4_BIT_LENGTH: u8 = 18;
/// The length of the connection IDs this endpoint chooses.
pub const QUIC_DEFAULT_CONNECTION_ID_LENGTH: u8 = 8;
/// The shortest Destination Connection ID a client's first Initial may carry (RFC 9000 §7.2 Negotiating
/// Connection IDs).
pub const QUIC_MINIMUM_INITIAL_CONNECTION_ID_LENGTH: u8 = 8;

/// How many bytes are kept inline; quiche's union holds 23 beside the length byte.
const SHORT_LENGTH: usize = 23;

#[derive(Clone)]
pub struct QuicConnectionId {
    length: u8,
    /// The bytes while `length` is at most SHORT_LENGTH. Bytes past `length` are what an earlier, longer value
    /// left, as in quiche, so shortening and lengthening again restores them.
    data_short: [u8; SHORT_LENGTH],
    /// The bytes while `length` is past SHORT_LENGTH; empty otherwise.
    data_long: Vec<u8>,
}

impl Default for QuicConnectionId {
    /// The empty connection ID.
    fn default() -> Self {
        Self {
            length: 0,
            data_short: [0; SHORT_LENGTH],
            data_long: Vec::new(),
        }
    }
}

impl QuicConnectionId {
    /// A connection ID holding `data`, which is at most 255 bytes.
    pub fn new(data: &[u8]) -> Self {
        let length = u8::try_from(data.len()).expect("a connection ID is at most 255 bytes");
        let mut id = Self::default();
        id.set_length(length);
        id.mutable_data().copy_from_slice(data);
        id
    }

    pub fn length(&self) -> u8 {
        self.length
    }

    /// Changes the length, keeping the first min(old, new) bytes. A byte the change exposes is zero when the
    /// value moves to the heap and the earlier inline byte otherwise; callers write every byte they expose.
    pub fn set_length(&mut self, length: u8) {
        let new_len = usize::from(length);
        let old_len = usize::from(self.length);
        if new_len > SHORT_LENGTH {
            if old_len <= SHORT_LENGTH {
                self.data_long = self.data_short[..old_len].to_vec();
            }
            self.data_long.resize(new_len, 0);
        } else if old_len > SHORT_LENGTH {
            self.data_short[..new_len].copy_from_slice(&self.data_long[..new_len]);
            self.data_long = Vec::new();
        }
        self.length = length;
    }

    pub fn data(&self) -> &[u8] {
        if usize::from(self.length) <= SHORT_LENGTH {
            &self.data_short[..usize::from(self.length)]
        } else {
            &self.data_long
        }
    }

    pub fn mutable_data(&mut self) -> &mut [u8] {
        if usize::from(self.length) <= SHORT_LENGTH {
            &mut self.data_short[..usize::from(self.length)]
        } else {
            &mut self.data_long
        }
    }

    pub fn is_empty(&self) -> bool {
        self.length == 0
    }

    /// A hash keyed per process, so a peer cannot choose connection IDs that collide in this endpoint's tables.
    /// quiche keys SipHash-2-4 with RAND_bytes; std's RandomState is SipHash keyed from the OS, and like
    /// quiche's it hashes the length with the bytes, so all-zero IDs of different lengths differ.
    pub fn hash(&self) -> u64 {
        static HASHER: OnceLock<RandomState> = OnceLock::new();
        HASHER.get_or_init(RandomState::new).hash_one(self.data())
    }

    /// The bytes in lowercase hex; "0" for the empty connection ID.
    pub fn to_string_hex(&self) -> String {
        if self.is_empty() {
            return "0".into();
        }
        self.data().iter().map(|b| format!("{b:02x}")).collect()
    }

    pub fn to_string_view(&self) -> &[u8] {
        self.data()
    }
}

/// The empty connection ID.
pub fn empty_quic_connection_id() -> QuicConnectionId {
    QuicConnectionId::default()
}

impl fmt::Display for QuicConnectionId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_string_hex())
    }
}

impl fmt::Debug for QuicConnectionId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_string_hex())
    }
}

impl PartialEq for QuicConnectionId {
    fn eq(&self, other: &Self) -> bool {
        self.data() == other.data()
    }
}

impl Eq for QuicConnectionId {}

impl Hash for QuicConnectionId {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.data().hash(state);
    }
}

/// quiche's operator<: a shorter ID orders first, and IDs of one length order by their bytes.
impl Ord for QuicConnectionId {
    fn cmp(&self, other: &Self) -> Ordering {
        self.length
            .cmp(&other.length)
            .then_with(|| self.data().cmp(other.data()))
    }
}

impl PartialOrd for QuicConnectionId {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
