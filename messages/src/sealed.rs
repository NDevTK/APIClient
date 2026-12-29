//! What stands in a file of the profile that is sealed: a row of blocks, each with a key of its own. The keys stand in front, each sealed by the key that
//! the system keeps, so that a site whose block is to be behind a password as well has that one key sealed once more, and no block is written anew.
//! A version that has not the way to one of them keeps its bytes as they are.

use crate::cookies::{COOKIE, FILE, Partition, SITES, SiteName};
use crate::field::{choice, record};
use crate::{Bytes, List, Str};

record! {
    /// As many blocks as entries, each of its own entry. Of an entry, as of a block, the first 12 bytes are the nonce and the last 16 the tag.
    pub struct File {
        /// `Entry`, sealed.
        pub entries: List<Bytes<8192>, SITES>,
        pub blocks: List<Bytes<FILE>, SITES>,
    }
}

record! {
    pub struct Entry {
        /// Whose block it is: a site, or a storage key. None: of all that have none of their own.
        pub site: Option<SiteName>,
        /// How the key is locked beside the system's seal: `OPEN`, or in a way that this version has not.
        pub lock: u32,
        pub key: Bytes<4096>,
    }
}

record! {
    /// What a store of the profile that has a directory for each storage key keeps there.
    pub struct Shelves {
        pub all: List<Shelf, { 1 << 20 }>,
    }
}

record! {
    pub struct Shelf {
        /// The storage key, and the key to all that is in the directory.
        pub entry: Entry,
        /// The name of the directory.
        pub number: u32,
        /// In seconds since 1970.
        pub used: u64,
        pub bytes: u64,
    }
}

/// The key stands there as it is.
pub const OPEN: u32 = 0;
/// The key is sealed by one that is made of the person's password (password.rs) as well: AES Key Wrap (RFC 3394).
pub const PASSWORD: u32 = 1;

/// The most cookies of a block.
pub const COOKIES: usize = 1 << 16;

record! {
    /// What is in a block of cookies.
    pub struct Cookies {
        /// The session that wrote it, which those without an expiry are of.
        pub session: u64,
        pub all: List<Saved, COOKIES>,
    }
}

choice! {
    /// One that is bound to a key of the machine (Device Bound Session Credentials) is to be another kind of these.
    pub enum Saved {
        /// The fields of RFC 6265bis-22 §5.7, times in seconds since 1970. `created`: that time, and the order among those of the same.
        Cookie {
            partition: Option<Partition>,
            name: Bytes<COOKIE>,
            value: Bytes<COOKIE>,
            expiry: Option<u64>,
            domain: Str<1024>,
            is_address: bool,
            path: Bytes<{ 2 << 20 }>,
            created: [u64; 2],
            is_host_only: bool,
            is_secure: bool,
            is_http_only: bool,
            same_site: SameSite,
            priority: Priority,
            used: u64,
        } = 1,
    }
}

choice! {
    #[derive(Copy)]
    pub enum SameSite {
        Default = 1,
        None = 2,
        Strict = 3,
        Lax = 4,
    }
}

choice! {
    #[derive(Copy)]
    pub enum Priority {
        Low = 1,
        Medium = 2,
        High = 3,
    }
}
