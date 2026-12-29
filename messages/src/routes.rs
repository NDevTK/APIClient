//! Service Workers §4.5 InstallEvent: the static routes that a worker states, by which a request goes past it or comes of a cache.

use crate::field::{choice, record};
use crate::requests::Mode;
use crate::timing::Source as Kind;
use crate::{List, Str, ToRenderer};

/// How many a worker may have: Chrome 159 refuses one more, where the standard counts conditions.
pub const MOST: usize = 255;

/// How many conditions the condition of one may be made of.
const CONDITIONS: usize = 1 << 20;

record! {
    /// A pattern without a regular expression of its own, by the pattern strings of its parts: `url::pattern::COMPONENTS`.
    pub struct Pattern {
        pub protocol: Component,
        pub username: Component,
        pub password: Component,
        pub hostname: Component,
        pub port: Component,
        pub pathname: Component,
        pub search: Component,
        pub hash: Component,
        pub ignores_case: bool,
    }
}

pub type Component = Str<{ ToRenderer::ADDRESS }>;

record! {
    /// What a request is to be, of a RouterCondition with neither `or` nor `not`: all that is said.
    pub struct Is {
        pub pattern: Option<Pattern>,
        pub method: Option<Str<256>>,
        pub mode: Option<Mode>,
        /// The word of `Request.destination`.
        pub destination: Option<Str<32>>,
        /// Whether the worker runs.
        pub runs: Option<bool>,
    }
}

choice! {
    /// A RouterCondition in parts, each behind those that it is made of.
    pub enum Condition {
        Is { is: Box<Is>, } = 1,
        /// One of so many before it.
        Or { count: u32, } = 2,
        /// Not the one before it.
        Not = 3,
    }
}

choice! {
    /// RouterSource.
    pub enum Source {
        Is { kind: Kind, } = 1,
        /// The cache of this name.
        Cache { name: Str<{ 64 * 1024 }>, } = 2,
    }
}

record! {
    pub struct Route {
        pub condition: List<Condition, CONDITIONS>,
        pub source: Source,
    }
}
