//! The store of an instance: what a content names (docs/renderer-design.md §1). Names, compiled code and shapes are
//! written once, found by what they are, and read by every world and thread without a lock.
//!
//! A number the store gives out depends on what other worlds stored first. It may therefore decide no order and no
//! result that a path can see: equality of numbers is equality of contents, and nothing else about a number is asked.

use crate::code::Code;
use renderer_base::Shelf;
use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};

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
    LENGTH = "length",
    NAME = "name",
    PROTOTYPE = "prototype",
    CONSTRUCTOR = "constructor",
    MESSAGE = "message",
    PRINT = "print",
    UNKNOWN = "unknown",
    UNDEFINED = "undefined",
    NULL = "null",
    TRUE = "true",
    FALSE = "false",
    OBJECT = "object",
    FUNCTION = "function",
    NUMBER = "number",
    STRING = "string",
    BOOLEAN = "boolean",
    PROTO = "__proto__",
    // The binding `this` has in a function, under a text no identifier has.
    THIS = " this",
    TYPE_ERROR = "TypeError",
    REFERENCE_ERROR = "ReferenceError",
    ERROR = "Error",
}

/// The number of a shape: the keys of an object in the order they were added, and so the cell each lies in. The prototype is
/// the object's own: a shape is a content, and a handle is none.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ShapeId(pub u32);

/// ECMAScript §6.1.7.1 Property Attributes of a data property.
pub const WRITABLE: u8 = 1;
pub const ENUMERABLE: u8 = 2;
pub const CONFIGURABLE: u8 = 4;
pub const PLAIN: u8 = WRITABLE | ENUMERABLE | CONFIGURABLE;

/// One key added to the shape before, or the start of a chain.
pub struct Shape {
    pub before: Option<ShapeId>,
    pub name: Name,
    pub attributes: u8,
    /// Cells an object of this shape uses; the last key's is the last one.
    pub cells: u32,
    /// The keys by name, made when one is first asked for in a long chain.
    index: OnceLock<HashMap<Name, (u32, u8)>>,
}

/// Keys up to which a chain is walked.
const WALK: u32 = 8;

#[derive(Default)]
struct Indexes {
    names: HashMap<Box<str>, Name>,
    roots: HashMap<u32, ShapeId>,
    shapes: HashMap<(ShapeId, Name, u8), ShapeId>,
    shape_count: u32,
    codes: u32,
    sites: u32,
}

pub struct Store {
    names: Shelf<Box<str>>,
    shapes: Shelf<Shape>,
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
            shapes: Shelf::new(),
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

    pub fn name(&self, text: &str) -> Name {
        let mut indexes = self.indexes();
        if let Some(&name) = indexes.names.get(text) {
            return name;
        }
        let name = Name(u32::try_from(indexes.names.len()).expect("2^32 names"));
        self.names.put(name.0, text.into());
        indexes.names.insert(text.into(), name);
        name
    }

    pub fn text(&self, name: Name) -> &str {
        self.names.get(name.0)
    }

    pub fn shape(&self, id: ShapeId) -> &Shape {
        self.shapes.get(id.0)
    }

    /// The shape of an object with no key, whose first `inside` cells are its class's own.
    pub fn root(&self, inside: u32) -> ShapeId {
        let mut indexes = self.indexes();
        if let Some(&id) = indexes.roots.get(&inside) {
            return id;
        }
        let id = self.add(
            &mut indexes,
            Shape {
                before: None,
                name: Name::EMPTY,
                attributes: 0,
                cells: inside,
                index: OnceLock::new(),
            },
        );
        indexes.roots.insert(inside, id);
        id
    }

    /// The shape `before` with the key `name` added.
    pub fn grown(&self, before: ShapeId, name: Name, attributes: u8) -> ShapeId {
        let mut indexes = self.indexes();
        if let Some(&id) = indexes.shapes.get(&(before, name, attributes)) {
            return id;
        }
        let from = self.shape(before);
        let id = self.add(
            &mut indexes,
            Shape {
                before: Some(before),
                name,
                attributes,
                cells: from.cells + 1,
                index: OnceLock::new(),
            },
        );
        indexes.shapes.insert((before, name, attributes), id);
        id
    }

    fn add(&self, indexes: &mut Indexes, shape: Shape) -> ShapeId {
        let id = ShapeId(indexes.shape_count);
        indexes.shape_count = id.0.checked_add(1).expect("2^32 shapes");
        self.shapes.put(id.0, shape);
        id
    }

    /// The keys of a shape, the last added first, each with its cell and attributes.
    pub fn keys(&self, id: ShapeId) -> impl Iterator<Item = (Name, u32, u8)> {
        let mut at = self.shape(id);
        std::iter::from_fn(move || {
            let before = at.before?;
            let key = (at.name, at.cells - 1, at.attributes);
            at = self.shape(before);
            Some(key)
        })
    }

    /// The cell and the attributes of the key `name`, if the shape has it.
    pub fn find(&self, id: ShapeId, name: Name) -> Option<(u32, u8)> {
        let shape = self.shape(id);
        if shape.cells <= WALK {
            return self
                .keys(id)
                .find(|key| key.0 == name)
                .map(|key| (key.1, key.2));
        }
        let index = shape.index.get_or_init(|| {
            self.keys(id)
                .map(|(name, cell, attributes)| (name, (cell, attributes)))
                .collect()
        });
        index.get(&name).copied()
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
