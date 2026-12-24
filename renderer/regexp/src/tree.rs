//! What the parser reads a pattern as. A node names the next of its list and the first of the list it holds, so a list grows
//! at its end, and a group closes, in one step however long it is.

use crate::flags::Flags;
use renderer_unicode::Property;

/// A node's place in the tree.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) struct Link(u32);

impl Link {
    pub const NONE: Link = Link(u32::MAX);
}

/// A list of nodes that is still growing.
#[derive(Clone, Copy, Debug)]
pub(crate) struct List {
    pub first: Link,
    pub last: Link,
}

impl List {
    pub const EMPTY: List = List {
        first: Link::NONE,
        last: Link::NONE,
    };
}

/// The capturing groups `after + 1` to `to`: those a node holds.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Captures {
    pub after: u32,
    pub to: u32,
}

/// The sets of §22.2.1 CharacterClassEscape that have a letter of their own.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) enum Shorthand {
    Digit,
    Space,
    Word,
}

/// How §22.2.1 ClassSetExpression takes a class's members together.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Operation {
    Union,
    Intersection,
    Subtraction,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Kind {
    /// §22.2.1 Alternative, of a disjunction or of a `\q{…}`.
    Alternative {
        terms: Link,
    },
    /// A code point, a unit where the pattern is read in units. Also a member of a class, and of a `\q{…}`'s string.
    Character(u32),
    Any,
    LineStart,
    LineEnd,
    WordBoundary {
        inverted: bool,
    },
    Group {
        number: Option<u32>,
        alternatives: Link,
    },
    Look {
        behind: bool,
        inverted: bool,
        alternatives: Link,
        captures: Captures,
    },
    /// `max` is `u32::MAX` for no end; no text is that long, so neither is a `min` of it reached.
    Repeat {
        of: Link,
        min: u32,
        max: u32,
        greedy: bool,
        captures: Captures,
    },
    BackReference(u32),
    /// `\k<name>`, by the name's place among the pattern's references.
    NamedReference(u32),
    Class {
        inverted: bool,
        operation: Operation,
        members: Link,
    },
    Range(u32, u32),
    Shorthand {
        set: Shorthand,
        inverted: bool,
    },
    Property {
        property: Property,
        inverted: bool,
    },
    Strings {
        alternatives: Link,
    },
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Node {
    pub kind: Kind,
    /// `i`, `m` and `s` as they stand at the node: the pattern's own, changed by the groups around it.
    pub modifiers: Flags,
    pub next: Link,
}

#[derive(Default, Debug)]
pub(crate) struct Tree {
    nodes: Vec<Node>,
}

impl Tree {
    fn make(&mut self, kind: Kind, modifiers: Flags) -> Link {
        let at = u32::try_from(self.nodes.len())
            .ok()
            .filter(|&at| at != Link::NONE.0);
        self.nodes.push(Node {
            kind,
            modifiers,
            next: Link::NONE,
        });
        Link(at.expect("a pattern of 2^32 nodes, longer than any text"))
    }

    pub fn push(&mut self, list: &mut List, kind: Kind, modifiers: Flags) {
        let node = self.make(kind, modifiers);
        if list.last == Link::NONE {
            list.first = node;
        } else {
            self.nodes[list.last.0 as usize].next = node;
        }
        list.last = node;
    }

    /// Puts the node at `at` under a new one in its place, whose kind `make` gives from where the old one now is.
    pub fn wrap(&mut self, at: Link, make: impl FnOnce(Link) -> Kind) {
        let Node {
            kind, modifiers, ..
        } = *self.at(at);
        let inner = self.make(kind, modifiers);
        self.nodes[at.0 as usize].kind = make(inner);
    }

    pub fn at(&self, link: Link) -> &Node {
        &self.nodes[link.0 as usize]
    }
}
