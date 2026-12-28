//! Fetch §2.2.4 Bodies, whose stream is read as it comes: what comes of a request behind the head of its answer, where the page wants that
//! before the whole of it ([`Wants`]).

use crate::field::choice;
use crate::{Bytes, ToRenderer};

choice! {
    /// How a page wants the answer to a request.
    pub enum Wants {
        Whole = 1,
        /// As it comes: the head once it is there.
        Pieces = 2,
        /// The same, where the head waits for as much of the body as tells its type where its headers do not: XMLHttpRequest, and
        /// `host/src/solving/streams.rs`.
        Sniffed = 3,
    }
}

choice! {
    /// `Head` first, unless there is none. `Ends` is the last, and says all that there is of a request that failed before its answer.
    pub enum Comes {
        /// The head is told: the `Answered` and `AnswerHeader`s before this one.
        Head = 1,
        /// The next bytes. The visit's are told no further ahead of `ToHost::Taken` than `host/net/src/stream.rs` has room.
        Bytes { bytes: Bytes<{ ToRenderer::BODY }>, } = 2,
        /// `length`: how long the body was before its codings, 0 where nobody may know.
        Ends { how: Ends, length: u64, } = 3,
    }
}

choice! {
    pub enum Ends {
        /// Behind the last byte of the body.
        Whole = 1,
        /// The connection was not made, or was lost.
        Failed = 2,
        /// Fetch has a network error for it by a rule of its own, as the CORS check is.
        Refused = 3,
    }
}
