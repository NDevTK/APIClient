//! The parts of the messages about requests: what a page asks, Fetch §2.2.5 Requests, and what it is given of the answer, Fetch
//! §2.2.6 Responses.

use crate::field::{choice, record};
use crate::{Field, Piece, Wrong};

/// The number that a renderer gives a request, from 1 on, each greater than all before it.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
pub struct Request(pub u32);

impl Request {
    /// The most bytes that the names and values of its headers have together, and the most of its body. A renderer that has more
    /// to send says so as a gap: the zone holds a request whole before it judges it.
    pub const HEADERS: usize = 512 * 1024;
    pub const BODY: usize = 64 * 1024 * 1024;
}

impl Field for Request {
    const MOST: usize = u32::MOST;

    fn write(&self, to: &mut Vec<u8>) {
        self.0.write(to);
    }

    fn read(from: &mut Piece<'_>) -> Result<Request, Wrong> {
        u32::read(from).map(Request)
    }
}

record! {
    /// How the path came to be that asks. It is the renderer's own word and permits nothing: egress may refuse a request for it.
    pub struct Way {
        /// The texts it found do not give all of its answers.
        pub forced: bool,
        /// A source holds another text than on the visit.
        pub pinned: bool,
    }
}

choice! {
    /// "Mode". A navigation is no request of a page.
    pub enum Mode {
        SameOrigin = 1,
        NoCors = 2,
        Cors = 3,
    }
}

choice! {
    /// "Credentials mode".
    pub enum Credentials {
        Omit = 1,
        SameOrigin = 2,
        Include = 3,
    }
}

choice! {
    /// "Cache mode".
    pub enum Cache {
        Default = 1,
        NoStore = 2,
        Reload = 3,
        NoCache = 4,
        ForceCache = 5,
        OnlyIfCached = 6,
    }
}

choice! {
    /// "Redirect mode".
    pub enum Redirect {
        Follow = 1,
        Error = 2,
        Manual = 3,
    }
}

choice! {
    /// "Destination", of those that the renderer has.
    pub enum Destination {
        Script = 1,
        Image = 2,
        /// The empty one, of `fetch()`.
        None = 3,
        Style = 4,
        /// Of a module script that is JSON, or a text.
        Json = 5,
                Text = 6,
        Font = 7,
        /// Of a text track.
        Track = 8,
    }
}

impl Destination {
    /// As Fetch spells it.
    pub fn name(&self) -> &'static str {
        match self {
            Destination::None => "",
            Destination::Script => "script",
            Destination::Image => "image",
            Destination::Style => "style",
            Destination::Json => "json",
            Destination::Text => "text",
            Destination::Font => "font",
            Destination::Track => "track",
        }
    }
}

choice! {
    /// "Type" of a response: what of it the zone sends, and what a script may see of that.
    pub enum Filter {
        Basic = 1,
        Cors = 2,
        /// The body is there for the element that asked and for no script.
        Opaque = 3,
        OpaqueRedirect = 4,
    }
}

choice! {
    /// How the answer to a request ended.
    pub enum End {
        /// All of the body was sent.
        Whole = 1,
        /// A network error, whatever came before it.
        Failed = 2,
        /// The request did not leave the machine, and what a server would have said is not known.
        Unsent = 3,
    }
}
