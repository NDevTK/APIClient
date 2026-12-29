//! Web Locks API: what a page asks about the locks of its storage key (`own::Own`), and what the zone, which has the "lock request queues" of all pages,
//! says of them.

use crate::databases::Units;
use crate::field::{choice, record, whole};
use crate::{List, Str};

/// How many the pages of a key may have together: the zone holds no more.
const LOCKS: usize = 1 << 20;

choice! {
    /// §2.6.1 Lock Requests: how a request comes to its lock.
    pub enum How {
        /// Behind those that wait.
        Waits = 1,
        /// At once or not at all: "ifAvailable".
        IfFree = 2,
        /// From whoever has it, for an exclusive one.
        Steals = 3,
    }
}

choice! {
    pub enum Does {
        /// The request of this number, of which the page had none before, is answered as it has its lock.
        Asks { number: u32, name: Units, is_exclusive: bool, how: How, } = 1,
        /// The lock is free, or the request wants none any more.
        Ends { number: u32, } = 2,
        /// §3.2.2 query().
        Lists = 3,
    }
}

record! {
    /// §3.2.2 LockInfo.
    pub struct Info {
        pub name: Units,
        pub is_exclusive: bool,
        pub client: Str<64>,
    }
}

choice! {
    /// What came of a `Does`.
    pub enum Done {
        Did = 1,
        /// The request has its lock.
        Has = 2,
        /// It has none, and waits for none.
        Not = 3,
        /// Nobody else hears of the locks of the path.
        Apart = 4,
        Lists { held: List<Info, LOCKS>, waiting: List<Info, LOCKS>, } = 5,
    }
}

record! {
    /// Another page took the lock of the request of this number: "steal".
    pub struct Broken {
        pub number: u32,
    }
}

whole!(Done);
