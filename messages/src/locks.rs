//! What the host asks of the process that makes the key of the person's password, one question for each process, and what that answers.

use crate::Bytes;
use crate::cookies::SiteName;
use crate::field::{choice, record};

/// The most bytes of a password.
pub const PASSWORD: usize = 1024;

record! {
    /// How the key of the password is made: scrypt (RFC 7914) with these.
    #[derive(Copy)]
    pub struct Cost {
        pub n: u32,
        pub r: u32,
        pub p: u32,
    }
}

record! {
    pub struct Asks {
        /// UTF-8.
        pub password: Bytes<PASSWORD>,
        pub cost: Cost,
        pub salt: [u32; 8],
        /// By which a wrong one is known. None where this is the first.
        pub check: Option<[u32; 8]>,
        /// Whose keys are wanted. Those of no other come out of the process.
        pub site: SiteName,
    }
}

record! {
    /// The keys by which the entries of one site are sealed beside the system's seal, for each store.
    pub struct Keys {
        pub cookies: [u32; 8],
        pub local_storage: [u32; 8],
        pub site_storage: [u32; 8],
    }
}

choice! {
    pub enum Answers {
        Keys { check: [u32; 8], keys: Keys, } = 1,
        /// It is not the password.
        Wrong = 2,
        /// The machine has not so much memory now.
        Memory = 3,
    }
}
