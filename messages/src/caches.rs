//! Service Workers §5.4 `Cache` and §5.5 `CacheStorage`: what stands in the caches of a document's storage key, and what a script does to them. That is a
//! request (`Destination::Kept`) whose body is a `Does` and whose answer is a `Done`, or the bytes of an entry's body: it never leaves the zone.

use crate::field::{choice, record};
use crate::{Bytes, Field, List, Piece, Request, Str, ToRenderer, Wrong};

type Address = Str<{ ToRenderer::ADDRESS }>;
type Name = Str<{ 64 * 1024 }>;

/// How many a cache, or one act, may have: no page of ours comes near it.
const ENTRIES: usize = 1 << 20;

record! {
    pub struct Header {
        pub name: Str<{ ToRenderer::HEADER_NAME }>,
        pub value: Bytes<{ ToRenderer::HEADER_VALUE }>,
    }
}

type Headers = List<Header, 4096>;

choice! {
    /// "Type" of a response, as `Filter`, and of one that a script made.
    #[derive(Copy)]
    pub enum Kind {
        Basic = 1,
        Cors = 2,
        Opaque = 3,
        OpaqueRedirect = 4,
        Default = 5,
        Error = 6,
    }
}

record! {
    /// All of a response but its body.
    pub struct Head {
        pub kind: Kind,
        /// The last of its "URL list", or empty.
        pub address: Address,
        pub redirected: bool,
        pub status: u32,
        pub status_text: Bytes<{ ToRenderer::HEADER_NAME }>,
        pub headers: Headers,
    }
}

record! {
    /// A request with the response that is kept for it. It is a GET.
    pub struct Entry {
        /// No other entry of the browser's has it.
        pub number: u32,
        pub address: Address,
        pub headers: Headers,
        pub head: Head,
        /// Whether its response has a body, which may be one of no bytes.
        pub has_body: bool,
    }
}

record! {
    pub struct Cache {
        pub number: u32,
        pub name: Name,
        pub entries: List<Entry, ENTRIES>,
    }
}

choice! {
    /// What a response is that is to be kept.
    pub enum Of {
        /// The answer to this request, as the zone gave it.
        Reply { request: Request, } = 1,
        /// What this entry has.
        Entry { entry: u32, } = 2,
        /// What a script made.
        Made { head: Head, } = 3,
    }
}

record! {
    pub struct New {
        pub address: Address,
        pub headers: Headers,
        pub of: Of,
        pub body: Option<Bytes<{ Request::BODY }>>,
    }
}

choice! {
    /// What a script does.
    pub enum Does {
        /// §5.5.3 open(), of a name that no cache has.
        Opens { name: Name, } = 1,
        Deletes { cache: u32, } = 2,
        /// §5.4.5 put() and §5.4.4 addAll(): all of them, or none. Each takes the place of those for the same address.
        Puts { cache: u32, entries: List<New, ENTRIES>, } = 3,
        TakesOut { cache: u32, entries: List<u32, ENTRIES>, } = 4,
        /// The body of an entry, which is the answer.
        Reads { entry: u32, } = 5,
        /// What stands in all of them.
        Finds = 6,
    }
}

choice! {
    /// What became of the caches.
    pub enum Change {
        Opens { cache: u32, name: Name, } = 1,
        Deletes { cache: u32, } = 2,
        Puts { cache: u32, gone: List<u32, ENTRIES>, entries: List<Entry, ENTRIES>, } = 3,
        TakesOut { cache: u32, entries: List<u32, ENTRIES>, } = 4,
        /// The person took all of them away.
        Ends = 5,
    }
}

choice! {
    /// What came of a `Does`.
    pub enum Done {
        Changed { change: Change, } = 1,
        /// Nothing of it is kept: it is no act of the person's visit, or the cache is there no more. The path has it in its own world.
        Apart = 2,
        /// It is more than the site may keep.
        TooMuch = 3,
        Found { caches: List<Cache, 65536>, } = 4,
        /// §5.4.5 put(), step "If innerResponse's status is 206", of a reply whose status no page is told.
        IsPart = 5,
    }
}

impl Does {
    /// The same with these in the place of the bodies of what is to be kept.
    pub fn with_bodies(&self, of: impl Fn(&[u8]) -> Vec<u8>) -> Does {
        let Does::Puts { cache, entries } = self else {
            return self.clone();
        };
        let entries = entries.iter().map(|new| New {
            body: (new.body.as_ref()).map(|body| Bytes::new(of(body)).expect("a digest is short")),
            address: new.address.clone(),
            headers: new.headers.clone(),
            of: new.of.clone(),
        });
        Does::Puts {
            cache: *cache,
            entries: List::new(entries.collect()).expect("as many as before"),
        }
    }

    /// Whether two renderers do the same, each by its own numbers of the requests whose replies are to be kept.
    pub fn is_like(&self, other: &Does) -> bool {
        let is_like = |(a, b): (&New, &New)| match (&a.of, &b.of) {
            (Of::Reply { .. }, Of::Reply { .. }) => {
                (&a.address, &a.headers, &a.body) == (&b.address, &b.headers, &b.body)
            }
            _ => a == b,
        };
        match (self, other) {
            (
                Does::Puts { cache: a, entries },
                Does::Puts {
                    cache: b,
                    entries: others,
                },
            ) => {
                a == b
                    && entries.len() == others.len()
                    && entries.iter().zip(others.iter()).all(is_like)
            }
            _ => self == other,
        }
    }

    /// The bytes that the body of the request is.
    pub fn bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::new();
        self.write(&mut bytes);
        bytes
    }

    pub fn of(bytes: &[u8]) -> Result<Does, Wrong> {
        Piece::whole(bytes)
    }
}

impl Done {
    /// The bytes that the body of the answer is.
    pub fn bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::new();
        self.write(&mut bytes);
        bytes
    }

    pub fn of(bytes: &[u8]) -> Result<Done, Wrong> {
        Piece::whole(bytes)
    }
}
