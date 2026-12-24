//! The store of an instance: what a content names (docs/renderer-design.md section 1). Names and compiled code are written
//! once, found by what they are, and read by every world and thread without a lock.
//!
//! A number the store gives out depends on what other worlds stored first. It may therefore decide no order and no
//! result that a path can see: equality of numbers is equality of contents, and nothing else about a number is asked.

use crate::code::Code;
use renderer_base::{Shelf, Text};
use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

/// The number of a name.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Name(pub u32);

macro_rules! known {
    ($($id:ident = $text:literal,)*) => {
        /// Names the engine itself asks for, numbered by their order here.
        #[allow(non_camel_case_types, clippy::upper_case_acronyms)]
        enum Known { $($id,)* }
        impl Name { $(pub const $id: Name = Name(Known::$id as u32);)* }
        const KNOWN: &[&str] = &[$($text,)*];
    };
}
known! {
    EMPTY = "",
    // ECMAScript §12.7.2 Keywords and Reserved Words: those reserved everywhere, then those in strict code.
    BREAK = "break",
    CASE = "case",
    CATCH = "catch",
    CLASS = "class",
    CONST = "const",
    CONTINUE = "continue",
    DEBUGGER = "debugger",
    DEFAULT = "default",
    DELETE = "delete",
    DO = "do",
    ELSE = "else",
    ENUM = "enum",
    EXPORT = "export",
    EXTENDS = "extends",
    FINALLY = "finally",
    FOR = "for",
    IF = "if",
    IMPORT = "import",
    IN = "in",
    INSTANCEOF = "instanceof",
    NEW = "new",
    RETURN = "return",
    SUPER = "super",
    SWITCH = "switch",
    THROW = "throw",
    TRY = "try",
    TYPEOF = "typeof",
    VAR = "var",
    VOID = "void",
    WHILE = "while",
    WITH = "with",
    NULL = "null",
    TRUE = "true",
    FALSE = "false",
    FUNCTION = "function",
    THIS_WORD = "this",
    IMPLEMENTS = "implements",
    INTERFACE = "interface",
    LET = "let",
    PACKAGE = "package",
    PRIVATE = "private",
    PROTECTED = "protected",
    PUBLIC = "public",
    STATIC = "static",
    YIELD = "yield",
    AWAIT = "await",
    ASYNC = "async",
    OF = "of",
    GET = "get",
    SET = "set",
    TARGET = "target",
    META = "meta",
    EVAL = "eval",
    ARGUMENTS = "arguments",
    AS = "as",
    FROM = "from",
    USING = "using",
    USE_STRICT = "use strict",
    // The binding of a default export that has no name.
    STAR_DEFAULT = "*default*",
    LENGTH = "length",
    NAME = "name",
    PROTOTYPE = "prototype",
    CONSTRUCTOR = "constructor",
    MESSAGE = "message",
    PRINT = "print",
    UNKNOWN = "unknown",
    CHAR_CODE_AT = "charCodeAt",
    SLICE = "slice",
    UNDEFINED = "undefined",
    OBJECT = "object",
    NUMBER = "number",
    STRING = "string",
    BOOLEAN = "boolean",
    PROTO = "__proto__",
    // What a function has beside its declarations, under texts no identifier has.
    THIS = " this",
    NEW_TARGET = " new.target",
    CALLEE = " function",
    HOME = " home",
    TYPE_ERROR = "TypeError",
    REFERENCE_ERROR = "ReferenceError",
    ERROR = "Error",
}

#[derive(Default)]
struct Indexes {
    names: HashMap<Text, Name>,
    codes: u32,
    sites: u32,
}

pub struct Store {
    names: Shelf<Text>,
    codes: Shelf<Code>,
    indexes: Mutex<Indexes>,
}

impl Default for Store {
    fn default() -> Store {
        Store::new()
    }
}

impl Store {
    pub fn new() -> Store {
        let store = Store {
            names: Shelf::new(),
            codes: Shelf::new(),
            indexes: Mutex::default(),
        };
        for (i, text) in KNOWN.iter().enumerate() {
            assert_eq!(
                store.name(text),
                Name(i as u32),
                "two known names have one text"
            );
        }
        store
    }

    fn indexes(&self) -> MutexGuard<'_, Indexes> {
        self.indexes.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The name of a text the engine itself writes.
    pub fn name(&self, text: &str) -> Name {
        self.intern(Text::from(text))
    }

    pub fn intern(&self, text: Text) -> Name {
        let mut indexes = self.indexes();
        if let Some(&name) = indexes.names.get(&text) {
            return name;
        }
        let name = Name(u32::try_from(indexes.names.len()).expect("2^32 names"));
        self.names.put(name.0, text.clone());
        indexes.names.insert(text, name);
        name
    }

    pub fn text(&self, name: Name) -> &Text {
        self.names.get(name.0)
    }

    /// Numbers `count` property sites, which a thread's caches are indexed by.
    pub fn sites(&self, count: u32) -> u32 {
        let mut indexes = self.indexes();
        let first = indexes.sites;
        indexes.sites = first.checked_add(count).expect("2^32 property sites");
        first
    }

    pub fn site_count(&self) -> usize {
        self.indexes().sites as usize
    }

    /// Reserves `count` numbers for the functions of one source.
    pub fn code_numbers(&self, count: u32) -> u32 {
        let mut indexes = self.indexes();
        let first = indexes.codes;
        indexes.codes = first.checked_add(count).expect("2^32 functions");
        first
    }

    pub fn put_code(&self, id: u32, code: Code) {
        self.codes.put(id, code);
    }

    #[inline]
    pub fn code(&self, id: u32) -> &Code {
        self.codes.get(id)
    }
}
