//! What a pattern compiles to: instructions the matcher runs and the string domain reads.

use crate::flags::Flags;
use crate::set::Set;
use renderer_base::Text;
use renderer_unicode::Case;

/// An instruction. Going on means the next one, unless it says where. `back` reads the text backwards, inside a look behind.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Instruction {
    /// Reads the character: a code point, or a unit where the pattern is read in units.
    Character {
        character: u32,
        back: bool,
    },
    /// Reads a character of the set.
    Set {
        set: u32,
        back: bool,
    },
    /// Reads `min` to `max` characters of the set, as many as it can or, lazily, as few. `max` is `u32::MAX` for no end.
    Run {
        set: u32,
        min: u32,
        max: u32,
        greedy: bool,
        back: bool,
    },
    /// The text begins here, or with `lines` a line.
    Start {
        lines: bool,
    },
    End {
        lines: bool,
    },
    /// One side of here is a character of the set and the other is not, or with `inverted` both are or neither.
    Boundary {
        set: u32,
        inverted: bool,
    },
    Jump {
        to: u32,
    },
    /// Goes on, and where that fails goes on at `later`.
    Split {
        later: u32,
    },
    /// Writes the place in the text to a register.
    Mark {
        register: u32,
    },
    /// The group has matched from where the register says to here.
    Capture {
        group: u32,
        from: u32,
        back: bool,
    },
    /// The groups `after + 1` to `to` have matched nothing.
    Clear {
        after: u32,
        to: u32,
    },
    /// Writes 0 to a register.
    Zero {
        register: u32,
    },
    /// At the head of a loop: goes on into its body, which has been run as often as the register says, or at `exit`.
    Loop {
        count: u32,
        min: u32,
        max: u32,
        greedy: bool,
        exit: u32,
    },
    /// At the head of a loop without a count.
    Repeat {
        greedy: bool,
        exit: u32,
    },
    /// At the end of a loop's body, `head` being its head. Where the body has been run `min` times already it fails if it read
    /// nothing since the mark. A loop whose `count` is a register counts, no further than `most`.
    Next {
        count: Option<u32>,
        min: u32,
        most: u32,
        mark: u32,
        head: u32,
    },
    /// Runs what follows to its `Held` and goes on at `after` from here again, where that is reached, or with `inverted` where
    /// it is not. The groups inside are `groups_after + 1` to `groups_to`. A look behind has a place in [`Program::behinds`].
    Look {
        inverted: bool,
        after: u32,
        groups_after: u32,
        groups_to: u32,
        behind: Option<u32>,
    },
    Held,
    /// Reads what one of the list's groups has matched. At most one has; where none has, it reads nothing.
    Reference {
        list: u32,
        case: Option<Case>,
        back: bool,
    },
    /// The pattern has matched.
    Match,
}

/// A compiled pattern: written once, found by the pattern and its flags, and never changed.
#[derive(Debug, PartialEq, Eq)]
pub struct Program {
    pub flags: Flags,
    /// The capturing groups, the whole match not among them.
    pub groups: u32,
    /// Those that may take no part in a match, by number.
    pub optional: Box<[u32]>,
    /// The named groups in the pattern's order, each with its number from 1 on. Groups of one name stand in different
    /// alternatives.
    pub names: Box<[(Text, u32)]>,
    pub code: Box<[Instruction]>,
    pub sets: Box<[Set]>,
    /// Where the pattern of each look behind stands once more, to be read forwards: for the string domain, which follows a text
    /// from its beginning. It ends with `Held`, and a look behind inside it has nothing between itself and its `after`. The
    /// one inside another has the later place.
    pub behinds: Box<[u32]>,
    /// The groups each reference may mean.
    pub lists: Box<[Box<[u32]>]>,
    /// The registers of a match, those of `behinds` aside: a start and an end for the match and each group, then the loops' and the open groups' own.
    pub registers: u32,
    /// The set every match's first character is of; `None` where one may read nothing.
    pub first: Option<u32>,
    /// A match begins at the text's beginning or nowhere.
    pub anchored: bool,
}
