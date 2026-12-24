//! Selectors (selectors-4) as a sheet holds them. A complex selector is a row of simple ones in the order in which it is
//! matched: the compound of its subject first, then a combinator, then the compound to the left of that. Selectors in
//! parentheses are lists of their own, named by number.

use crate::pseudo::{Element, State};
use renderer_base::Text;
use renderer_content::store::Name;

/// The number of a list in its `Selectors`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ListId(pub u32);

/// One simple selector or a combinator, in eight bytes. A number of 32 bits is an index into the row of `Selectors` that the
/// variant names.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Simple {
    /// `*`, where nothing else stands in its compound.
    Universal,
    /// A tag name without upper case letters.
    Tag(Name),
    /// `cased`: one with upper case letters, which HTML §4.16.2 compares in lower case with an HTML element of an HTML document.
    CasedTag(u32),
    /// `spaces`: the namespace of a type selector, or the default one of a compound without.
    Space(u32),
    Id(Name),
    Class(Name),
    /// `cased`: one of a document in quirks mode (selectors-4 §6.6 and §6.7), where both are compared in lower case.
    CasedId(u32),
    CasedClass(u32),
    /// `attributes`.
    Attribute(u32),
    State(State),
    Is(ListId),
    Where(ListId),
    WebkitAny(ListId),
    Not(ListId),
    /// Relative ones, whose left end is an `Anchor`.
    Has(ListId),
    /// `nths`.
    Nth(u32),
    /// `:lang()` of one range.
    Lang(Name),
    Dir(Name),
    /// `:state()`.
    Custom(Name),
    /// `names`: `:active-view-transition-type()`.
    TransitionType(u32),
    Host,
    HostIs(ListId),
    HostContext(ListId),
    /// css-nesting-1 §4 Nesting Selector: `&`, or the one a nested selector implies, with the list of the rule around.
    Nesting(ListId),
    /// `&` in no style rule, which is what `:scope` is.
    NestingRoot,
    /// The element whose `:has()` it is.
    Anchor,
    /// A pseudo-element and its argument: a name, `names`, or a list.
    Element(Element, u32),
    Combinator(Combinator),
    /// `unread`: an item of a forgiving list that is not valid but holds a `&`. It matches nothing.
    Unread(u32),
}

impl Simple {
    /// The list that it holds, `:nth-child()`'s included.
    pub fn list(self, all: &Selectors) -> Option<ListId> {
        match self {
            Simple::Is(list)
            | Simple::Where(list)
            | Simple::WebkitAny(list)
            | Simple::Not(list) => Some(list),
            Simple::Has(list)
            | Simple::HostIs(list)
            | Simple::HostContext(list)
            | Simple::Nesting(list) => Some(list),
            Simple::Nth(at) => all.nths[at as usize].of,
            _ => None,
        }
    }
}

/// selectors-4 §14 Combinators, and what joins a pseudo-element to the compound it originates from.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Combinator {
    Descendant,
    Child,
    NextSibling,
    SubsequentSibling,
    Pseudo,
}

/// selectors-4 §15 Calculating a selector's specificity: A, B and C in ten bits each, of which each stops at its highest.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Debug)]
pub struct Specificity(pub u32);

impl Specificity {
    pub const ID: Specificity = Specificity(1 << 20);
    pub const CLASS: Specificity = Specificity(1 << 10);
    pub const TAG: Specificity = Specificity(1);

    pub fn and(self, other: Specificity) -> Specificity {
        let part = |shift: u32| {
            let sum = (self.0 >> shift & 0x3FF) + (other.0 >> shift & 0x3FF);
            sum.min(0x3FF) << shift
        };
        Specificity(part(20) | part(10) | part(0))
    }
}

/// A complex selector: its simple ones, by their indexes in `parts`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Complex {
    pub start: u32,
    pub end: u32,
    pub specificity: Specificity,
}

/// A list: its selectors, by their indexes in `complexes`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct List {
    pub start: u32,
    pub end: u32,
    /// That of its most specific selector.
    pub specificity: Specificity,
}

/// selectors-4 §6 Attribute selectors.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Attribute {
    pub space: Prefix,
    /// The name as written, and in lower case for an HTML element in an HTML document.
    pub name: Name,
    pub lower: Name,
    pub test: Test,
    pub value: Text,
    /// It has the modifier `i`.
    pub insensitive: bool,
    /// HTML §4.16.2: its values are compared so for an HTML element of an HTML document without one as well.
    pub in_html: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Test {
    Exists,
    Equals,
    /// `~=`
    Word,
    /// `|=`
    Dash,
    /// `^=`
    Prefix,
    /// `$=`
    Suffix,
    /// `*=`
    Substring,
}

/// css-namespaces-3 §3: how a name says its namespace, and which that is.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Prefix {
    /// Nothing before the name: for an attribute none, else the default namespace of the sheet, which stands here.
    Implied(Option<Name>),
    /// `|name`: in no namespace.
    None,
    /// `*|name`: in any.
    Any,
    Named {
        prefix: Name,
        uri: Name,
    },
}

/// selectors-4 §13.3 and §13.4: `:nth-child()` and its like.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Nth {
    pub step: i32,
    pub offset: i32,
    /// It counts from the last.
    pub last: bool,
    /// It counts elements of the same type.
    pub typed: bool,
    pub of: Option<ListId>,
}

impl Nth {
    /// Whether the element at this place, the first being 1, is one of them.
    pub fn holds(self, place: u32) -> bool {
        let from = i64::from(place) - i64::from(self.offset);
        match i64::from(self.step) {
            0 => from == 0,
            step => from % step == 0 && from / step >= 0,
        }
    }
}

/// The namespaces a sheet declared before a selector (css-namespaces-3 §2).
#[derive(Clone, Default, Debug)]
pub struct Namespaces {
    pub default: Option<Name>,
    pub prefixes: Vec<(Name, Name)>,
}

/// The selectors of a sheet, or those a script asked with.
#[derive(Clone, PartialEq, Eq, Default, Debug)]
pub struct Selectors {
    pub parts: Vec<Simple>,
    pub complexes: Vec<Complex>,
    pub lists: Vec<List>,
    pub attributes: Vec<Attribute>,
    /// Names as written, and in lower case.
    pub cased: Vec<[Name; 2]>,
    pub spaces: Vec<Prefix>,
    pub nths: Vec<Nth>,
    pub names: Vec<Box<[Name]>>,
    pub unread: Vec<Text>,
}

impl Selectors {
    pub fn list(&self, list: ListId) -> &List {
        &self.lists[list.0 as usize]
    }

    /// The selectors of a list.
    pub fn of(&self, list: ListId) -> &[Complex] {
        let list = self.list(list);
        &self.complexes[list.start as usize..list.end as usize]
    }

    /// Makes a list of one selector, whose parts stand there already and which has no specificity.
    pub fn put_list(&mut self, parts: std::ops::Range<u32>) -> ListId {
        let start = self.complexes.len() as u32;
        let specificity = Specificity::default();
        self.complexes.push(Complex {
            start: parts.start,
            end: parts.end,
            specificity,
        });
        self.lists.push(List {
            start,
            end: start + 1,
            specificity,
        });
        ListId(self.lists.len() as u32 - 1)
    }

    pub fn parts(&self, complex: Complex) -> &[Simple] {
        &self.parts[complex.start as usize..complex.end as usize]
    }
}
