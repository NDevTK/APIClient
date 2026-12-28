//! What the Web IDL files say of the interfaces a page can see: Web IDL §2.5 Interfaces, as tables. `idl.mjs` writes them.
#![forbid(unsafe_code)]

mod table;

pub use table::{Home, INTERFACES, TYPES};

/// The dictionary that `getContext()` takes for a context of the plane, which its own type does not say.
pub const CANVAS_SETTINGS: TypeId = table::T::CanvasRenderingContext2DSettings as TypeId;

/// Web IDL §2.5 Interfaces, with the members of the mixins it includes.
pub struct Interface {
    pub name: &'static str,
    pub parent: Option<Home>,
    /// Web IDL §2.9 Callback interfaces: one that has constants alone for a page to see.
    pub is_callback: bool,
    /// [LegacyNoInterfaceObject]: a page finds no property of its name.
    pub is_nameless: bool,
    /// Web IDL §3.3.7 [Exposed]: the kinds of global object that have it, as the bits of [`global`].
    pub exposed: u8,
    /// Web IDL §3.3.17 [SecureContext]: a page without a secure context finds no property of its name.
    pub is_secure: bool,
    /// Web IDL §3.3.8 [Global].
    pub is_global: bool,
    pub constructors: &'static [Arguments],
    /// Web IDL §3.4.12 [LegacyFactoryFunction]: another constructor, by a name of its own.
    pub factory: Option<(&'static str, Arguments)>,
    pub constants: &'static [(&'static str, f64)],
    pub special: Special,
    pub members: &'static [Member],
}

pub struct Member {
    pub name: &'static str,
    pub flags: u16,
    pub what: What,
}

/// The kinds of global object.
pub mod global {
    pub const WINDOW: u8 = 1;
    pub const DEDICATED_WORKER: u8 = 2;
    pub const SHARED_WORKER: u8 = 4;
    pub const SERVICE_WORKER: u8 = 8;
}

impl Member {
    /// The kinds of global object that have it, of which `home` has its interface.
    pub fn exposed(&self, home: &Interface) -> u8 {
        home.exposed & !((self.flags >> 8) as u8)
    }
}

/// What a member's extended attributes say (Web IDL §3.3 Extended attributes, and HTML's [CEReactions]).
pub mod flag {
    pub const STATIC: u16 = 1;
    pub const UNFORGEABLE: u16 = 2;
    pub const UNSCOPABLE: u16 = 4;
    pub const LENIENT_THIS: u16 = 8;
    pub const SAME_OBJECT: u16 = 16;
    pub const NEW_OBJECT: u16 = 32;
    pub const SECURE: u16 = 64;
    pub const REACTIONS: u16 = 128;

    /// Of a member that is not in all kinds of global object that its interface is in: the others.
    pub const fn hidden(from: u8) -> u16 {
        (from as u16) << 8
    }
}

pub enum What {
    /// What it is written with, of the type it has.
    Attribute(Arguments, Set, Option<Reflect>),
    /// The overloads of one operation.
    Operation(&'static [Signature]),
}

/// What writing an attribute does.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Set {
    Yes,
    Never,
    /// [PutForwards]: it writes this attribute of the object that is the value.
    Forwards(&'static str),
    /// [Replaceable]: it defines a property on the object.
    Replaces,
    /// [LegacyLenientSetter].
    Nothing,
}

pub struct Signature {
    pub takes: Arguments,
    pub gives: TypeId,
}

pub type Arguments = &'static [Argument];
pub type Argument = (TypeId, Given);

/// The place of a type in [`TYPES`].
pub type TypeId = u16;

/// Those of `any` and of DOMString.
pub const ANY: TypeId = table::T::Any as TypeId;
pub const GET_ALL_OPTIONS: TypeId = table::T::IDBGetAllOptions as TypeId;
pub const TEXT: TypeId = table::T::DOMString as TypeId;
/// That of `(DOMString or Blob)`, which what a ClipboardItem waits for is.
pub const TEXT_OR_BLOB: TypeId = table::T::DOMStringOrBlob as TypeId;
/// The same as a DOMString, or null.
pub const TEXT_OR_NULL: TypeId = table::T::DOMStringOrNull as TypeId;

/// That of `sequence<DOMString>`, which `define` of custom elements makes of what the page's getters give.
pub const TEXTS: TypeId = table::T::SequenceOfDOMString as TypeId;
/// That of `double?`.
pub const DOUBLE_OR_NULL: TypeId = table::T::DoubleOrNull as TypeId;

/// Web Cryptography API §15 JsonWebKey dictionary, of a key that was sealed.
pub const JSON_WEB_KEY: TypeId = table::T::JsonWebKey as TypeId;

/// The dictionary that an algorithm of Streams makes of an object.
pub const UNDERLYING_SOURCE: TypeId = table::T::UnderlyingSource as TypeId;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Given {
    Required,
    Optional,
    Default(Literal),
    /// Any number of them.
    Rest,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Literal {
    Null,
    Boolean(bool),
    Number(f64),
    Text(&'static str),
    /// `{}` or `[]`.
    Empty,
}

/// Web IDL §2.13 Types. A typedef is what it stands for.
#[derive(Clone, Copy)]
pub enum Type {
    Any,
    Undefined,
    Boolean,
    /// Its bits, whether it has a sign, and what happens to a number outside it.
    Integer(u8, bool, Integers),
    /// Whether it is a `float`, and whether it may be infinite or not a number.
    Double(bool, bool),
    BigInt,
    Text(TextKind),
    Symbol,
    Object,
    Is(Home),
    /// WindowProxy.
    Window,
    /// An interface the table does not have: no value is one.
    Unbuilt(&'static str),
    CallbackInterface(&'static str),
    Callback,
    /// A callback for which any object is taken, and every other value is null: [LegacyTreatNonObjectAsNull].
    Handler,
    /// Its name and its words.
    Enumeration(&'static str, &'static [&'static str]),
    Fields(&'static Dictionary),
    Nullable(TypeId),
    Sequence(TypeId),
    AsyncSequence(TypeId),
    Frozen(TypeId),
    Observable(TypeId),
    Record(TypeId, TypeId),
    Promise(TypeId),
    Union(&'static [TypeId]),
    Buffer(&'static str),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Integers {
    Wrapped,
    Enforced,
    Clamped,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TextKind {
    Plain,
    NullIsEmpty,
    Scalar,
    Bytes,
}

/// Web IDL §2.7 Dictionaries, its members in the order in which they are read.
pub struct Dictionary {
    pub name: &'static str,
    pub parent: Option<&'static Dictionary>,
    pub members: &'static [(&'static str, TypeId, Given)],
}

/// Web IDL §2.5.6 Special operations and what is iterated.
#[derive(Clone, Copy)]
pub struct Special {
    pub indexed_getter: bool,
    pub indexed_setter: bool,
    pub named_getter: bool,
    pub named_setter: bool,
    pub named_deleter: bool,
    /// [LegacyOverrideBuiltIns] and [LegacyUnenumerableNamedProperties].
    pub overrides: bool,
    pub names_hidden: bool,
    /// The attribute that is its text, or none by name.
    pub stringifier: Option<&'static str>,
    pub iterable: Option<&'static [TypeId]>,
    /// Web IDL §2.5.12 Setlike declarations: it iterates over single values.
    pub is_set: bool,
}

impl Special {
    pub const NONE: Special = Special {
        indexed_getter: false,
        indexed_setter: false,
        named_getter: false,
        named_setter: false,
        named_deleter: false,
        overrides: false,
        names_hidden: false,
        stringifier: None,
        iterable: None,
        is_set: false,
    };
}

/// HTML §2.6.1 Reflecting content attributes in IDL attributes.
#[derive(Clone, Copy)]
pub struct Reflect {
    pub content: &'static str,
    pub how: How,
    /// Whether reading reflects too: [ReflectSetter] is for one that reads its own way.
    pub reads: bool,
}

#[derive(Clone, Copy)]
pub enum How {
    Text,
    MaybeText,
    Url,
    Boolean,
    Long {
        only_natural: bool,
        default: i32,
    },
    Unsigned {
        positive: Positive,
        clamped: bool,
        least: u32,
        most: u32,
        default: u32,
    },
    Double {
        only_positive: bool,
        default: f64,
    },
    /// Limited to only known values, and whether it is null where the state has no keyword.
    Known(&'static Known, bool),
    Tokens,
    Element,
    Elements,
}

/// Whether an attribute is limited to positive numbers, and takes its default in the place of a zero.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Positive {
    No,
    Only,
    Fallback,
}

/// HTML §2.3.3 Keywords and enumerated attributes: the keywords, and the ones of the states of an attribute that is missing, of
/// one with another value, and of an empty one.
#[derive(Clone, Copy, Debug)]
pub struct Known {
    pub words: &'static [&'static str],
    pub missing: Option<&'static str>,
    pub invalid: Option<&'static str>,
    pub empty: Option<&'static str>,
}

impl Home {
    /// Every interface, a parent before what has it.
    pub fn all() -> impl Iterator<Item = Home> {
        table::HOMES.iter().copied()
    }

    /// The interface of this number.
    pub fn number(number: usize) -> Home {
        table::HOMES[number]
    }

    pub fn interface(self) -> &'static Interface {
        &INTERFACES[self as usize]
    }

    /// Whether what is of this interface is of `other` too.
    pub fn is(self, other: Home) -> bool {
        let mut at = Some(self);
        while let Some(home) = at {
            if home == other {
                return true;
            }
            at = home.interface().parent;
        }
        false
    }
}

/// The tables are what the Web IDL files say, and nobody has written in them by hand.
#[cfg(test)]
mod tests {
    use std::process::Command;

    #[test]
    fn the_table_is_what_the_files_say() {
        let script = concat!(env!("CARGO_MANIFEST_DIR"), "/idl.mjs");
        let ran = Command::new("node").args([script, "--check"]).output();
        let ran = ran.expect("node runs");
        let said = String::from_utf8_lossy(&ran.stdout) + String::from_utf8_lossy(&ran.stderr);
        assert!(ran.status.success(), "{said}");
    }
}
