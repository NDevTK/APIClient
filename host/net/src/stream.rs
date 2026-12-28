//! The body of a reply that is wanted as it comes: what the zone is told of it behind the reply's head, as the data pipe of
//! Chromium's network.mojom.URLLoaderClient and its OnComplete say it, with the bytes in the messages and their room counted on both
//! sides.

use crate::SendError;
use crate::protocol::{Malformed, Reader, Writer};

/// The bytes that may have been told and not taken (services/network/public/cpp/loading_params.cc's
/// kDefaultDataPipeAllocationSize): the process reads the connection no further before some are.
pub const CAPACITY: usize = 512 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FromStream {
    /// The next bytes, decoded through the body's content codings.
    Bytes(Vec<u8>),
    /// All of it was told, which was so long before its codings, or what ended it. Nothing follows.
    Ended(Result<u64, SendError>),
}

const BYTES: u8 = 0;
const WHOLE: u8 = 1;
const BROKEN: u8 = 2;

impl FromStream {
    pub(crate) fn write(&self, w: &mut Writer) {
        match self {
            Self::Bytes(bytes) => {
                w.u8(BYTES);
                w.bytes(bytes);
            }
            Self::Ended(Ok(length)) => {
                w.u8(WHOLE);
                w.u64(*length);
            }
            Self::Ended(Err(error)) => {
                w.u8(BROKEN);
                w.error(error);
            }
        }
    }

    pub(crate) fn read(r: &mut Reader<'_>) -> Result<Self, Malformed> {
        Ok(match r.u8()? {
            BYTES => Self::Bytes(r.bytes()?),
            WHOLE => Self::Ended(Ok(r.u64()?)),
            BROKEN => Self::Ended(Err(r.error()?)),
            k => return Err(Malformed(format!("a body's message kind {k}"))),
        })
    }
}
