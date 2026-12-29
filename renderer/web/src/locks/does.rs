//! What a page asks of who runs it about the locks of its storage key, and what that says: the values of a request whose `Use` is `Locks`, and what the
//! requests of other pages do to its own.

/// The name of a lock.
pub type Units = Vec<u16>;

/// §2.6.1 Lock Requests: how a request comes to its lock.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u32)]
pub enum How {
    /// Behind those that wait.
    Waits,
    /// At once or not at all: "ifAvailable".
    IfFree,
    /// From whoever has it.
    Steals,
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Does {
    /// The request of this number, of which the page had none before, is answered as it has its lock.
    Asks {
        number: u32,
        name: Units,
        is_exclusive: bool,
        how: How,
    },
    /// The lock is free, or the request wants none any more.
    Ends(u32),
    /// §3.2.2 query().
    Lists,
}

/// §3.2.2 LockInfo.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Info {
    pub name: Units,
    pub is_exclusive: bool,
    pub client: String,
}

/// What came of a `Does`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Done {
    Did,
    /// The request has its lock.
    Has,
    /// It has none, and waits for none.
    Not,
    /// Nobody else hears of the locks of the path.
    Apart,
    /// Those that have a lock, and those that wait.
    Lists([Vec<Info>; 2]),
}

/// Another page took the lock of the request of this number: "steal".
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Broken(pub u32);
