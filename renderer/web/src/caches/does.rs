//! What a script does to its caches, and what who runs the page says came of that: the values of a request whose `Use` is `Kept`.

use crate::request::Reply;

/// A request with the response that is kept for it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Entry {
    /// No other entry has it.
    pub number: u32,
    pub address: String,
    pub headers: Vec<(String, String)>,
    /// Without its body.
    pub head: Reply,
    pub has_body: bool,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Cache {
    pub number: u32,
    pub name: String,
    pub entries: Vec<Entry>,
}

/// What a response is that is to be kept.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Of {
    /// The answer to the request that has this number by who runs the page: see `request::numbered`.
    Reply(u32),
    /// What the entry of this number has.
    Entry(u32),
    /// What a script made.
    Made(Head),
}

/// All of a response but its body.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Head {
    pub kind: crate::request::Filter,
    pub address: String,
    pub redirected: bool,
    pub status: u16,
    pub status_text: String,
    pub headers: Vec<(String, String)>,
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct New {
    pub address: String,
    pub headers: Vec<(String, String)>,
    pub of: Of,
    pub body: Option<Vec<u8>>,
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Does {
    /// It asks what stands in all of them.
    Finds,
    /// §5.5.3 open(), of a name that no cache has.
    Opens(String),
    Deletes(u32),
    /// §5.4.5 put() and §5.4.4 addAll(): all of them, or none.
    Puts(u32, Vec<New>),
    TakesOut(u32, Vec<u32>),
    /// The body of an entry, which is the body of the reply.
    Reads(u32),
}

/// What became of the caches.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Change {
    Opens {
        cache: u32,
        name: String,
    },
    Deletes {
        cache: u32,
    },
    Puts {
        cache: u32,
        gone: Vec<u32>,
        entries: Vec<Entry>,
    },
    TakesOut {
        cache: u32,
        entries: Vec<u32>,
    },
    /// The person took all of them away.
    Ends,
}

/// What came of a `Does`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Done {
    Found(Vec<Cache>),
    Changed(Change),
    /// Nothing of it is kept: the path has it in its own world.
    Apart,
    /// It is more than the site may keep.
    TooMuch,
    /// The status of an opaque reply is 206, by which none is kept.
    IsPart,
}
