//! What a page asks of who runs it about the databases of its storage key, and what that says: the values of a request whose `Use` is `Databases`, and
//! what other renderers do.
//!
//! Who runs the page has the databases, and says whose turn it is (`Does::Comes`) and which transaction may begin (`Does::Locks`). A page that opened one
//! has all of it in its heap and works on that: what a transaction changed goes out as it is committed (`Commit`), to the other pages too.

/// A name, or a text of a key path.
pub type Units = Vec<u16>;

/// §2.5 Key path.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Path {
    None,
    One(Units),
    Many(Vec<Units>),
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Index {
    pub number: u32,
    pub name: Units,
    pub path: Path,
    pub is_unique: bool,
    pub is_multi: bool,
}

/// An object store without its records.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Head {
    pub name: Units,
    pub path: Path,
    /// Whether it has a key generator.
    pub counts: bool,
    pub indexes: Vec<Index>,
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Entry {
    /// As `key::bytes` has it: the same bytes for the same key.
    pub key: Vec<u8>,
    /// The numbers of the indexes that have it, each with its key there.
    pub beside: Vec<(u32, Vec<u8>)>,
    /// As `kept::bytes` has it.
    pub value: Vec<u8>,
}

/// What became of an object store: first all records go, or those of `gone`, and then `entries` are there in the place of those with their keys.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Store {
    /// No other of the database ever had it.
    pub number: u32,
    /// Of one that is new, or is another than it was.
    pub head: Option<Head>,
    /// The bits of the "current number" of its key generator.
    pub next: u64,
    pub is_cleared: bool,
    pub gone: Vec<Vec<u8>>,
    pub entries: Vec<Entry>,
}

/// What a transaction leaves changed, or all that a database has, beside one that has nothing.
#[derive(Clone, PartialEq, Eq, Hash, Debug, Default)]
pub struct Commit {
    /// 0 for a database that is deleted.
    pub version: u64,
    /// The last number that a store or an index was given.
    pub last: u32,
    /// The stores that were deleted.
    pub gone: Vec<u32>,
    pub stores: Vec<Store>,
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Does {
    /// §4.3 databases().
    Lists,
    /// §2.8.2 Connection queues: the first request here for this database waits for its turn among those of all pages. `reads`: it is not known here what the
    /// database has.
    Comes { name: Units, reads: bool },
    /// The connections of other pages are to hear of a new version, which is 0 for none.
    Tells {
        name: Units,
        turn: u32,
        versions: [u64; 2],
    },
    /// The request waits until those are closed.
    Waits { name: Units, turn: u32 },
    /// The request is done. `holds`: whether a connection of this page is open.
    Leaves { name: Units, turn: u32, holds: bool },
    /// The last connection of this page is closed.
    Closes { name: Units },
    /// The connections here heard of what `Change::Tells` said.
    Heard { name: Units, turn: u32, holds: bool },
    /// §2.7.2 Transaction scheduling: the transaction of this number waits until it may begin on these stores.
    Locks {
        name: Units,
        number: u32,
        stores: Vec<u32>,
        writes: bool,
    },
    /// What that one changed is to be kept, or what the request at its turn did, for which `number` is 0. It is over with it.
    Commits {
        name: Units,
        number: u32,
        commit: Commit,
    },
    /// That one is over, and changed nothing.
    Unlocks { name: Units, number: u32 },
}

/// What came of a `Does`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Done {
    Did,
    /// Nobody keeps it: the path has it in its own world.
    Apart,
    /// The turn of this number has come. `found`: what the database has, where that was asked. With 0 for a number nobody else hears of what is done.
    Turn {
        turn: u32,
        found: Option<Commit>,
    },
    /// Whether no other page has a connection open.
    Told {
        is_alone: bool,
    },
    /// The names and the versions of all.
    Lists(Vec<(Units, u64)>),
    /// It is more than the site may keep.
    TooMuch,
}

/// What another page did, or the person.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Change {
    Commits {
        name: Units,
        commit: Commit,
    },
    /// See `Does::Tells`.
    Tells {
        name: Units,
        turn: u32,
        versions: [u64; 2],
    },
    /// All of them are gone, and every connection is closed.
    Ends,
}
