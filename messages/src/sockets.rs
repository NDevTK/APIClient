//! WebSockets Standard §3.1: what a page does with a socket that it opened by a request (`Destination::Socket`), and what comes of it.
//! A side has no more bytes of messages on their way than `CAPACITY`: each says how many it read of the other's.

use crate::field::choice;
use crate::{Bytes, Str, ToRenderer};

/// Chrome 159's kReceiveDataPipeCapacity, for either way.
pub const CAPACITY: usize = 131_000;

/// RFC 6455 §5.5: a close frame has no more than 125 bytes, two of which are the code.
const REASON: usize = 123;

choice! {
    /// What a page does with a socket. The visit of a person alone does something to one.
    pub enum Says {
        /// The next bytes of a message, and whether they are its last.
        Piece {
            is_text: bool,
            bytes: Bytes<{ ToRenderer::BODY }>,
            last: bool,
        } = 1,
        /// So many more bytes of the server's messages were read.
        Read { bytes: u32, } = 2,
        /// "Start the WebSocket closing handshake", and nothing but `Read` behind it.
        Closes {
            code: Option<u32>,
            reason: Str<REASON>,
        } = 3,
        /// It wants no connection any more, one that is not made yet included. Nothing follows.
        Drops = 4,
    }
}

choice! {
    /// What comes of a socket: `Opened` first, unless the request that opens it has an `Ended`.
    pub enum Hears {
        Opened {
            protocol: Str<{ ToRenderer::HEADER_NAME }>,
            extensions: Str<{ ToRenderer::HEADER_NAME }>,
        } = 1,
        Piece {
            is_text: bool,
            bytes: Bytes<{ ToRenderer::BODY }>,
            last: bool,
        } = 2,
        /// So many more bytes of the page's messages were read.
        Read { bytes: u32, } = 3,
        /// "The WebSocket closing handshake is started" by the server.
        Closing = 4,
        /// The connection ended. Nothing follows.
        Closed {
            is_clean: bool,
            code: u32,
            reason: Str<REASON>,
        } = 5,
        /// The connection was failed for what the server sent. Nothing follows.
        Failed = 6,
    }
}

impl Hears {
    pub fn is_last(&self) -> bool {
        matches!(self, Hears::Closed { .. } | Hears::Failed)
    }
}
