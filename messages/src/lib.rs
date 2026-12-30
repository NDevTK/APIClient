//! What the host and a sandboxed process say to each other, a renderer (docs/renderer-design.md §12), the font process (fonts.rs) or that
//! of a page's films (films.rs):
//! typed messages over one stream of bytes each way.
//! Neither side waits for an answer. The host does not trust what it reads here: a frame is a value of its type or it is `Wrong`.
#![forbid(unsafe_code)]

pub mod caches;
pub mod cookies;
pub mod custom_data;
pub mod databases;
mod field;
pub mod films;
pub mod fonts;
mod frame;
mod kinds;
pub mod locks;
pub mod own;
pub mod password;
pub mod picture;
pub mod ports;
pub mod records;
mod requests;
pub mod routes;
pub mod sealed;
pub mod service_workers;
pub mod sockets;
pub mod sounds;
pub mod standing;
pub mod streams;
pub mod timing;
pub mod visit;
pub mod visited;
pub mod windows;

pub use field::{Bytes, Field, List, Piece, Str, Wrong};
pub use frame::{LARGEST, Reader, frame};
pub use kinds::{Document, On, Paths, ToHost, ToRenderer, VisitIs, Waits};
pub use requests::{
    AddressSpace, Cache, Client, Credentials, Destination, End, Filter, FrameOf, Mode, Policy,
    Redirect, Request, Way,
};
