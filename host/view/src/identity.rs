//! What tells one record of a page from another: its kind and the first 128 bits of SHA-256 over the kind's fields, written
//! `<kind> <32 lowercase hex>`. The zone computes it of what a renderer said (host/src/solving/rows.rs). It names a fact (an address,
//! a sink and its source), never a build.

use std::fmt;

#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub enum Kind {
    /// A request.
    Endpoint,
    /// A sink and the sources that reach it, proven by firing.
    Finding,
}

impl Kind {
    fn token(self) -> &'static str {
        match self {
            Kind::Endpoint => "endpoint",
            Kind::Finding => "finding",
        }
    }
}

/// One record's identity.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct Identity {
    pub kind: Kind,
    pub digest: u128,
}

impl fmt::Display for Identity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {:032x}", self.kind.token(), self.digest)
    }
}
