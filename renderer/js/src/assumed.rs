//! What a path did with an unknown as if it were its example, unasked. Another text may do something else there, and no world
//! shows it: what is said of such a path says so too, and that nothing leads from it to another answer is no proof.

use crate::unknown::{self, Path};
use renderer_heap::{Mem, Ref, Value};

macro_rules! assumed {
    ($($name:ident = $words:literal,)*) => {
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        pub enum Assumed { $($name,)* }

        const WORDS: &[&str] = &[$($words,)*];
    };
}

assumed! {
    Conversion = "a built-in function converts an unknown",
    Object = "an unknown as an object",
    Property = "a built-in function reads a property of an unknown",
    Write = "a write to a property of an unknown, or under an unknown key",
    Delete = "`delete` of an unknown property",
    In = "`in` with an unknown",
    InstanceOf = "`instanceof` with an unknown",
    ForIn = "a `for`-`in` over an unknown",
    Copied = "the properties of an unknown are copied",
    Iterated = "the iteration of an unknown",
    Prototype = "an object made with an unknown above it",
    Defined = "a property defined by an unknown",
    IsArray = "whether an unknown is an array",
    Length = "an array of an unknown length",
    MapKey = "an unknown as a key of a map or a set",
    Compared = "an object compared with an unknown",
    Member = "a member of a literal whose key is unknown",
    Called = "what a function does that is unknown",
    Given = "that a function given to one of the page under the name `fetch` is the browser's",
    This = "a function whose `this` is unknown",
    Pattern = "a regular expression whose pattern is unknown",
    Json = "the members of an unknown JSON text",
    Looked = "a built-in function looks at an unknown",
    Evaluated = "a text from outside is evaluated",
    Policy = "a Content Security Policy refuses an address that holds an unknown",
    Imported = "a module whose specifier or options are unknown",
}

const _: () = assert!(WORDS.len() <= 64, "a path keeps a bit for each");

impl Assumed {
    pub fn words(self) -> &'static str {
        WORDS[self as usize]
    }

    /// The path did it.
    pub fn mark(self, mem: &mut Mem, path: Ref<Path>) {
        mem.edit(path).assumed |= 1 << self as u32;
    }

    /// The value where the path knows it, or else its example, which is then what the path assumed, or without one what may stand in its place.
    /// `None` where nothing says of what sort it is.
    pub fn of(self, mem: &mut Mem, path: Ref<Path>, v: Value) -> Option<Value> {
        if let Some(known) = unknown::known(mem, v) {
            return Some(known);
        }
        let example = unknown::example(mem, v).or_else(|| unknown::stand_in(mem, v))?;
        self.mark(mem, path);
        Some(example)
    }
}

/// The words for each of those that a path did.
pub fn words(assumed: u64) -> impl Iterator<Item = &'static str> {
    let all = WORDS.iter().enumerate();
    all.filter_map(move |(i, words)| (assumed >> i & 1 != 0).then_some(*words))
}
