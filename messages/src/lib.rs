//! What the host and a renderer say to each other (docs/renderer-design.md §12): typed messages over one stream of bytes each way.
//! Neither side waits for an answer. The host does not trust what it reads here: a frame is a value of its type or it is `Wrong`.
#![forbid(unsafe_code)]

mod field;
mod frame;
mod kinds;
pub mod records;
mod requests;
pub mod visit;

pub use field::{Bytes, Field, List, Piece, Str, Wrong};
pub use frame::{LARGEST, Reader, frame};
pub use kinds::{Document, Finding, Sink, Source, Step, ToHost, ToRenderer, Waits};
pub use requests::{Cache, Credentials, Destination, End, Filter, Mode, Redirect, Request, Way};
