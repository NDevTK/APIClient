//! Workers that outlive the page that began them (docs/renderer-design.md §12): each has a renderer of its own, which the zone begins, and by which
//! documents of several others are served. HTML §10.2.6.4 Shared workers and the SharedWorker interface.

use crate::field::{choice, record};
use crate::ports::Goes;
use crate::visit::{LONGEST, Policy};
use crate::{Bytes, Credentials, List, Str};

type Text = Str<LONGEST>;

record! {
    /// What the constructor of a SharedWorker was given, and what the renderer of the worker opens with.
    pub struct Stands {
        /// Of the origin of the document that makes it, or a `data:` one. With the name, the storage key and `is_without_same_site` it is what one is
        /// found by; what else differs refuses who connects.
        pub address: Text,
        pub name: Text,
        pub is_module: bool,
        pub credentials: Credentials,
        /// `sameSiteCookies` is `none`.
        pub is_without_same_site: bool,
        pub extended_lifetime: bool,
        /// Where no server has the script, the policies of the document that makes it, which are the worker's then.
        pub policies: List<Policy, 1024>,
        /// What a `blob:` address stands for, which its maker's renderer alone knows.
        pub script: Option<Script>,
    }
}

record! {
    pub struct Script {
        pub kind: Str<1024>,
        pub bytes: Bytes<LONGEST>,
    }
}

record! {
    /// A document connects to such a worker, which begins where none is there.
    pub struct Connects {
        pub worker: Stands,
        /// The port that the worker is to have.
        pub port: Goes,
    }
}

choice! {
    /// What the renderer of a worker says of it.
    pub enum Does {
        /// Its script did not come, or was none: whoever is connected hears so, and it is no more.
        Fails = 1,
        /// The script ended by an exception, of which they hear too, and where it is none of `thrown` as of one that failed. The worker goes on.
        Throws { thrown: Option<Thrown>, } = 2,
        /// It closed itself.
        Closes = 3,
    }
}

record! {
    /// What an ErrorEvent has of an exception, but the value.
    pub struct Thrown {
        /// Each cut where it is longer.
        pub message: Str<4096>,
        pub address: Str<4096>,
        pub line: u32,
        pub column: u32,
    }
}
