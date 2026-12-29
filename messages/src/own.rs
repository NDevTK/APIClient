//! What a document asks of the zone itself and of no server, by the storage key or the worker that the zone has of it: the body of a request
//! (`Destination::Own`) that never leaves. Its answer is the `Done` of the same module.

use crate::field::{choice, record, whole};
use crate::{caches, databases, locks, service_workers};

choice! {
    pub enum Own {
        /// Where the bytes of an entry's body are asked for, the answer is these.
        Caches { does: caches::Does, } = 1,
        Workers { does: service_workers::Does, } = 2,
        Databases { does: databases::Does, } = 3,
        Locks { does: locks::Does, } = 4,
        /// Storage §8 API, estimate(): the answer is a `Weighs`.
        Weighs = 5,
    }
}

record! {
    /// How many bytes the files of the storage key have of each kind.
    pub struct Weighs {
        pub caches: u64,
        pub databases: u64,
        pub workers: u64,
        /// How much more a page is told that it may keep: `ROOM`, or less on a small disk.
        pub room: u64,
    }
}

/// Chrome 159 tells no page how large the disk is: it says 10 GiB, and of a smaller disk its size in whole GiB, rounded up (measured on disks of 900,
/// 3,500 and 9,500 MB, 11 GiB and 252 GB).
pub const ROOM: u64 = 10 << 30;

impl Weighs {
    pub const NOTHING: Weighs = Weighs {
        caches: 0,
        databases: 0,
        workers: 0,
        room: ROOM,
    };
}

whole!(Own Weighs);

impl Own {
    /// The same with the digest of each body that is to be kept in the place of that.
    pub fn summed(&self, sum: impl Fn(&[u8]) -> Vec<u8>) -> Own {
        match self {
            Own::Caches { does } => Own::Caches {
                does: does.with_bodies(sum),
            },
            Own::Databases { does } => Own::Databases {
                does: does.summed(sum),
            },
            Own::Workers { .. } | Own::Locks { .. } | Own::Weighs => self.clone(),
        }
    }
}
