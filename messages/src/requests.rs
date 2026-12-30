//! The parts of the messages about requests: what a page asks, Fetch §2.2.5 Requests, and what it is given of the answer, Fetch
//! §2.2.6 Responses.

use crate::field::{choice, record};
use crate::windows::Navigable;
use crate::{Field, Piece, Str, Wrong};

/// The number that a renderer gives a request, from 1 on, each the next one.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
pub struct Request(pub u32);

impl Request {
    /// The most bytes that the names and values of its headers have together, and the most of its body. A renderer that has more
    /// to send says so as a gap: the zone holds a request whole before it judges it.
    pub const HEADERS: usize = 512 * 1024;
    pub const BODY: usize = 64 * 1024 * 1024;
    /// The most `AskGuard`s of one, and the most words that these have together: each redirect costs the zone a look at each. A request with
    /// more does not leave, since one that is left out would permit.
    pub const GUARDS: u32 = 64;
    pub const SOURCES: usize = 4096;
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

choice! {
    /// Local Network Access §2.1 "IP address space", which a script names for a request: Fetch's `targetAddressSpace`.
    #[derive(Copy)]
    pub enum AddressSpace {
        Loopback = 1,
        Local = 2,
        Public = 3,
    }
}

record! {
    /// How the path came to be that asks. It is the renderer's own word and permits nothing.
    pub struct Way {
        /// The texts it found do not give all of its answers.
        pub forced: bool,
        /// A source holds another text than on the visit.
        pub pinned: bool,
    }
}

choice! {
    /// "Mode".
    pub enum Mode {
        SameOrigin = 1,
        NoCors = 2,
        Cors = 3,
        /// Of a frame that goes to an address, and of no other request.
        Navigate = 4,
        WebSocket = 5,
    }
}

record! {
    /// HTML §7.4.2.2 "navigate" of a frame: what its container and the navigation say of the document that comes.
    pub struct FrameOf {
        /// The window that gets the document.
        pub window: Navigable,
        /// §7.3.1 "target name", which `window.name` begins with.
        pub name: Str<{ 4 * 1024 }>,
        /// §7.1.5 Sandboxing: what its `sandbox` attribute forbids the document, and what stands around it in this renderer, as the number of
        /// `csp::sandbox::Flags`.
        pub sandbox: u32,
        /// The `allow` attribute, whether there is one `allowfullscreen`, and the "declared origin", or nothing for one that is no one else's:
        /// Permissions Policy §9.5.
        pub allow: Str<{ 8 * 1024 }>,
        pub allows_full_screen: bool,
        pub declared: Str<1024>,
        /// The history entry that it has takes the place of the one that was.
        pub replaces: bool,
        /// The number of the `visit::Input::FrameGoes` that it asks for this by, or 0. The zone has the address of that, and what else is said here of
        /// the request is nothing.
        pub goes: u32,
    }
}

choice! {
    /// Which client of the document asks. A worker whose address holds its script has no document of its own to the zone: it is one with less
    /// authority than the document that made it, so the renderer's word for it permits nothing.
    pub enum Client {
        /// The document, or the worker that is one to the zone.
        Itself = 1,
        /// A worker of a `blob:` address, which has the document's origin and no referrer.
        Blob = 2,
        /// One of a `data:` address, or a worker that such a one made, whose origin is no one else's.
        Data = 3,
        /// The document of a frame at a `blob:` address, which has the origin of the one around it and no referrer.
        Frame = 4,
    }
}

choice! {
    /// "Referrer policy".
    pub enum Policy {
        /// None is stated, and the client's own holds.
        Unstated = 1,
        NoReferrer = 2,
        NoReferrerWhenDowngrade = 3,
        SameOrigin = 4,
        Origin = 5,
        StrictOrigin = 6,
        OriginWhenCrossOrigin = 7,
        StrictOriginWhenCrossOrigin = 8,
        UnsafeUrl = 9,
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
        /// Of the document of an iframe. With the address `about:srcdoc` the body is its text, of a document that no other origin has.
        Frame = 9,
        /// Of a sound and of a video, whose renderer reads what the file says of itself.
        Audio = 10,
        Video = 11,
        /// Of a WebSocket, whose request is a GET with the header `Sec-WebSocket-Protocol` or none. Its answer is `Ended` where there is
        /// no connection, and else what `ToRenderer::Socket` says.
        Socket = 12,
        /// The empty one, of an EventSource, whose request has the header `Last-Event-ID` or none. Its answer is `Ended` where it did not
        /// leave or was cancelled, and else what `ToRenderer::Stream` says.
        Events = 13,
        /// Of the script that a dedicated worker begins with, which has the mode "same-origin". Where one comes, the worker is a document
        /// to the zone, as a frame's is: `ToRenderer::FrameIs`.
        Worker = 14,
        /// The same of a shared one.
        SharedWorker = 17,
        /// Of a report of what a Content Security Policy forbids, whose answer nobody hears.
        Report = 15,
        /// Of no resource: what a page asks of the zone itself, an `own::Own`.
        Own = 16,
        /// The same as `Image`, of a source set: Fetch §2.2.5 "initiator" is "imageset", by which Mixed Content §4.1 tells the two apart.
        ImageSet = 20,
        /// Of the script of a service worker and of the modules that it imports. The zone has them, and asks no server where it does.
        ServiceWorker = 19,
        /// Of the document of a window that a script opened on a path of a solver, whose renderer has the window: `requests::FrameOf` names it. On a visit
        /// the zone has the window, and no request asks for it.
        Document = 21,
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
        /// Of a frame's document: it is in another renderer, and a `FrameLoaded` says when it is loaded.
        Elsewhere = 4,
    }
}
