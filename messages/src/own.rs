//! What a document asks of the zone itself and of no server, by the storage key or the worker that the zone has of it: the body of a request
//! (`Destination::Own`) that never leaves. Its answer is the `Done` of the same module.

use crate::field::{choice, whole};
use crate::{caches, databases, locks, service_workers};

choice! {
    pub enum Own {
        /// Where the bytes of an entry's body are asked for, the answer is these.
        Caches { does: caches::Does, } = 1,
        Workers { does: service_workers::Does, } = 2,
        Databases { does: databases::Does, } = 3,
        Locks { does: locks::Does, } = 4,
    }
}

whole!(Own);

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
            Own::Workers { .. } | Own::Locks { .. } => self.clone(),
        }
    }
}
