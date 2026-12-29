//! A question or an answer over the channel: its bytes in parts, each a frame (messages/src/cookies.rs).

use apiclient_messages::cookies::{PART, Part, WHOLE};
use apiclient_messages::{Bytes, Field, Piece, Reader, Wrong, frame};

/// The frames that say `value`.
pub fn frames(value: &impl Field) -> Vec<u8> {
    let mut bytes = Vec::new();
    value.write(&mut bytes);
    let count = bytes.len().div_ceil(PART);
    let of = |(at, part): (usize, &[u8])| {
        frame(&Part::Of {
            bytes: Bytes::new(part).expect("a chunk is no longer"),
            is_last: at + 1 == count,
        })
    };
    bytes.chunks(PART).enumerate().flat_map(of).collect()
}

/// Values from the bytes of the channel as they come.
#[derive(Default)]
pub struct Values {
    reader: Reader<Part>,
    whole: Vec<u8>,
}

impl Values {
    pub fn push(&mut self, bytes: &[u8]) {
        self.reader.push(bytes);
    }

    /// The next one, or none while it is not whole.
    pub fn take<T: Field>(&mut self) -> Result<Option<T>, Wrong> {
        while let Some(Part::Of { bytes, is_last }) = self.reader.take()? {
            self.whole.extend_from_slice(&bytes);
            if self.whole.len() > WHOLE {
                return Err(Wrong::Long {
                    is: self.whole.len() as u64,
                    most: WHOLE,
                });
            }
            if is_last {
                return Piece::whole(&std::mem::take(&mut self.whole)).map(Some);
            }
        }
        Ok(None)
    }
}
