//! Indexed Database API 3.0: what a page does to the databases of its storage key. That is a request (`Destination::Databases`) whose body is a `Does` and
//! whose answer is a `Done`: it never leaves the zone, which has the databases and says who may do something to one. A page has the whole of one that it
//! opened, and says what each transaction leaves changed. The words of a key and of a value are the renderers' own.

use crate::field::{choice, record};
use crate::{Bytes, Field, List, Piece, Request, Wrong};

/// The units of a text, two bytes each, the lower first.
pub type Units = Bytes<{ 1 << 20 }>;
type Key = Bytes<{ Request::BODY }>;

/// How many a store, or one commit, may have: no page of ours comes near it.
const ENTRIES: usize = 1 << 24;
const STORES: usize = 1 << 16;
/// How many databases a storage key may have.
pub const DATABASES: usize = 1 << 16;

choice! {
    /// §2.5 Key path.
    pub enum Path {
        None = 1,
        One { units: Units, } = 2,
        Many { all: List<Units, STORES>, } = 3,
    }
}

record! {
    pub struct Index {
        pub number: u32,
        pub name: Units,
        pub path: Path,
        pub is_unique: bool,
        pub is_multi: bool,
    }
}

record! {
    /// An object store without its records.
    pub struct Head {
        pub name: Units,
        pub path: Path,
        /// Whether it has a key generator.
        pub counts: bool,
        pub indexes: List<Index, STORES>,
    }
}

record! {
    /// The number of an index, and the key by which that has the record.
    pub struct Beside {
        pub index: u32,
        pub key: Key,
    }
}

record! {
    pub struct Entry {
        /// The same bytes for the same key.
        pub key: Key,
        pub beside: List<Beside, ENTRIES>,
        pub value: Bytes<{ Request::BODY }>,
    }
}

record! {
    /// What became of an object store: first all records go, or those of `gone`, and then `entries` are there in the place of those with their keys.
    pub struct Store {
        /// No other of the database ever had it.
        pub number: u32,
        /// Of one that is new, or is another than it was.
        pub head: Option<Head>,
        /// The bits of the "current number" of its key generator.
        pub next: u64,
        pub is_cleared: bool,
        pub gone: List<Key, ENTRIES>,
        pub entries: List<Entry, ENTRIES>,
    }
}

record! {
    /// What a transaction leaves changed, or all that a database has, beside one that has nothing.
    pub struct Commit {
        /// 0 for a database that is deleted.
        pub version: u64,
        /// The last number that a store or an index was given.
        pub last: u32,
        /// The stores that were deleted.
        pub gone: List<u32, STORES>,
        pub stores: List<Store, STORES>,
    }
}

choice! {
    /// What a page does.
    pub enum Does {
        /// §4.3 databases().
        Lists = 1,
        /// §2.8.2 Connection queues: the first request of the page for this database waits for its turn among those of all. `reads`: the page does not have it.
        Comes { name: Units, reads: bool, } = 2,
        /// The connections of other pages are to hear of a new version, which is 0 for none.
        Tells { name: Units, turn: u32, old: u64, new: u64, } = 3,
        /// The request waits until those are closed.
        Waits { name: Units, turn: u32, } = 4,
        /// The request is done. `holds`: whether a connection of the page is open.
        Leaves { name: Units, turn: u32, holds: bool, } = 5,
        /// The last connection of the page is closed.
        Closes { name: Units, } = 6,
        /// Its connections heard of what `Change::Tells` said.
        Heard { name: Units, turn: u32, holds: bool, } = 7,
        /// §2.7.2 Transaction scheduling: the page's transaction of this number waits until it may begin on these stores.
        Locks { name: Units, number: u32, stores: List<u32, STORES>, writes: bool, } = 8,
        /// What that one changed is to be kept, or what the request at its turn did, for which `number` is 0. It is over with it.
        Commits { name: Units, number: u32, commit: Commit, } = 9,
        /// That one is over, and changed nothing.
        Unlocks { name: Units, number: u32, } = 10,
    }
}

record! {
    pub struct Listed {
        pub name: Units,
        pub version: u64,
    }
}

record! {
    /// A database as the files of its storage key have it.
    pub struct Named {
        pub name: Units,
        /// That of its file.
        pub number: u32,
        pub version: u64,
    }
}

record! {
    pub struct Names {
        pub all: List<Named, DATABASES>,
    }
}

choice! {
    /// What came of a `Does`.
    pub enum Done {
        Did = 1,
        /// Nobody keeps it: the path has it in its own world.
        Apart = 2,
        /// The turn of this number has come, or it is 0, where nobody else hears of what is done. `found`: what the database has, where that was asked.
        Turn { turn: u32, found: Option<Commit>, } = 3,
        /// Whether no other page has a connection open.
        Told { is_alone: bool, } = 4,
        Lists { all: List<Listed, DATABASES>, } = 5,
        /// It is more than the site may keep.
        TooMuch = 6,
    }
}

choice! {
    /// What another page did, or the person.
    pub enum Change {
        Commits { name: Units, commit: Commit, } = 1,
        /// See `Does::Tells`.
        Tells { name: Units, turn: u32, old: u64, new: u64, } = 2,
        /// All of them are gone, and every connection is closed.
        Ends = 3,
    }
}

impl Commit {
    /// The same with a digest in the place of what the stores have: all that is needed of one to tell it from another.
    fn summed(&self, sum: impl FnOnce(&[u8]) -> Vec<u8>) -> Commit {
        let mut bytes = Vec::new();
        self.write(&mut bytes);
        let of = Store {
            number: 0,
            head: None,
            next: 0,
            is_cleared: false,
            gone: List::new(vec![Bytes::new(sum(&bytes)).expect("a digest")]).expect("one"),
            entries: List::new(Vec::new()).expect("none"),
        };
        Commit {
            version: self.version,
            last: self.last,
            gone: List::new(Vec::new()).expect("none"),
            stores: List::new(vec![of]).expect("one"),
        }
    }
}

impl Does {
    /// The same with `Commit::summed`.
    pub fn summed(&self, sum: impl FnOnce(&[u8]) -> Vec<u8>) -> Does {
        match self {
            Does::Commits {
                name,
                number,
                commit,
            } => Does::Commits {
                name: name.clone(),
                number: *number,
                commit: commit.summed(sum),
            },
            does => does.clone(),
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
