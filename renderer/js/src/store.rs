//! The store of an instance as the JavaScript engine needs it: the names and code of renderer-content, and the shapes of
//! objects, which are contents too.

use crate::builtins::Tables;
use crate::codes::Classes;
use crate::pattern::Patterns;
use crate::wasm::Modules;
use renderer_base::{Numbered, Shelf};
use renderer_content::store as content;
use std::ops::Deref;
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};

pub use renderer_content::store::Name;

/// The number of a shape: the keys of an object in the order they were added, and so the cell each lies in. The prototype is
/// the object's own: a shape is a content, and a handle is none.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ShapeId(pub u32);

/// That of an object whose keys lie in a map of its own: no shape of the store, so no site remembers it.
pub const DICTIONARY: ShapeId = ShapeId(u32::MAX - 1);

/// ECMAScript §6.1.7.1 Property Attributes.
pub const WRITABLE: u8 = 1;
pub const ENUMERABLE: u8 = 2;
pub const CONFIGURABLE: u8 = 4;
/// The value is an `Accessor`: the property has [[Get]] and [[Set]].
pub const ACCESSOR: u8 = 8;
pub const PLAIN: u8 = WRITABLE | ENUMERABLE | CONFIGURABLE;
/// Those of most built-in methods.
pub const HIDDEN: u8 = WRITABLE | CONFIGURABLE;

/// One key added to the shape before, or the start of a chain.
pub struct Shape {
    pub before: Option<ShapeId>,
    pub name: Name,
    pub attributes: u8,
    /// Whether a key of it but `__proto__` is an accessor or not writable, so that an assignment to an object that inherits
    /// from one of this shape may not simply add its key.
    pub special: bool,
    /// Cells an object of this shape uses; the last key's is the last one.
    pub cells: u32,
    /// Keys in the chain.
    pub keys: u32,
    /// The keys by name, made when one is first asked for where the shape has an index.
    index: OnceLock<Numbered<Name, (u32, u8)>>,
}

/// The first shapes of every store: that of an object with no key whose class keeps so many cells for itself.
const ROOTS: u32 = 16;

impl ShapeId {
    #[inline(always)]
    pub const fn root(own: u32) -> ShapeId {
        assert!(
            own < ROOTS,
            "a class with more cells of its own than a root shape says"
        );
        ShapeId(own)
    }
}

impl Default for Store {
    fn default() -> Store {
        Store::new()
    }
}

/// Keys up to which a chain is walked to its beginning.
const WALK: u32 = 8;
/// Keys past which only each shape of so many more has an index, and the others walk to it: an object that is given thousands of names one
/// by one would otherwise leave behind an index for each, as long as it was then.
const SPARSE: u32 = 128;
const APART: u32 = 32;

impl Shape {
    fn has_index(&self) -> bool {
        self.keys > WALK && (self.keys <= SPARSE || self.keys.is_multiple_of(APART))
    }
}

#[derive(Default)]
struct Indexes {
    shapes: Numbered<(ShapeId, Name, u8), ShapeId>,
    count: u32,
}

pub struct Store {
    /// What the compiler reads and writes.
    pub content: content::Store,
    shapes: Shelf<Shape>,
    pub(crate) patterns: Patterns,
    pub(crate) classes: Classes,
    pub wasm: Modules,
    indexes: Mutex<Indexes>,
    /// The names of the built-in functions, by the function's number.
    natives: OnceLock<Box<[Name]>>,
    /// What a realm is made of.
    pub tables: Tables,
}

impl Deref for Store {
    type Target = content::Store;

    fn deref(&self) -> &content::Store {
        &self.content
    }
}

impl Store {
    pub fn new() -> Store {
        Store::with(Tables::new())
    }

    pub fn with(tables: Tables) -> Store {
        let zz: Vec<String> = (0..tables.zz_len()).map(|at| tables.native(at as u32).name.to_string()).collect();
        renderer_base::zz::names(&zz.join("\n"));
        let store = Store {
            content: content::Store::new(),
            shapes: Shelf::default(),
            patterns: Patterns::default(),
            classes: Classes::default(),
            wasm: Modules::default(),
            indexes: Mutex::default(),
            natives: OnceLock::new(),
            tables,
        };
        let mut indexes = store.indexes();
        for cells in 0..ROOTS {
            let root = Shape {
                before: None,
                name: Name::EMPTY,
                attributes: 0,
                special: false,
                cells,
                keys: 0,
                index: OnceLock::new(),
            };
            store.add(&mut indexes, root);
        }
        drop(indexes);
        store
    }

    fn indexes(&self) -> MutexGuard<'_, Indexes> {
        self.indexes.lock().unwrap_or_else(PoisonError::into_inner)
    }

    #[inline]
    pub fn shape(&self, id: ShapeId) -> &Shape {
        self.shapes.get(id.0)
    }

    /// The names of the built-in functions.
    pub fn natives(&self) -> &[Name] {
        self.natives
            .get_or_init(|| self.tables.names(&self.content).into())
    }

    /// The shape `before` with the key `name` added, which it does not have.
    pub fn grown(&self, before: ShapeId, name: Name, attributes: u8) -> ShapeId {
        let mut indexes = self.indexes();
        if let Some(&id) = indexes.shapes.get(&(before, name, attributes)) {
            return id;
        }
        let from = self.shape(before);
        let restricts = attributes & ACCESSOR != 0 || attributes & WRITABLE == 0;
        let id = self.add(
            &mut indexes,
            Shape {
                before: Some(before),
                name,
                attributes,
                special: from.special || restricts && name != Name::PROTO,
                cells: from.cells + 1,
                keys: from.keys + 1,
                index: OnceLock::new(),
            },
        );
        indexes.shapes.insert((before, name, attributes), id);
        id
    }

    /// The shape `before` with a key added, if an object was given that key before.
    pub fn grown_before(&self, before: ShapeId, name: Name, attributes: u8) -> Option<ShapeId> {
        let indexes = self.indexes();
        indexes.shapes.get(&(before, name, attributes)).copied()
    }

    fn add(&self, indexes: &mut Indexes, shape: Shape) -> ShapeId {
        let id = ShapeId(indexes.count);
        assert!(id.0 < DICTIONARY.0, "2^32 shapes");
        indexes.count = id.0 + 1;
        self.shapes.put(id.0, shape);
        id
    }

    /// The shape `id` with the attributes of each key as `change` says: its keys lie in the same cells.
    pub fn changed(&self, id: ShapeId, change: impl Fn(Name, u8) -> u8) -> ShapeId {
        let mut keys: Vec<_> = self.keys(id).collect();
        keys.reverse();
        let same = keys.iter().take_while(|key| change(key.0, key.2) == key.2);
        let same = same.count();
        let mut at = id;
        for _ in same..keys.len() {
            at = self.shape(at).before.expect("as many as there are keys");
        }
        for &(name, cell, attributes) in &keys[same..] {
            at = self.grown(at, name, change(name, attributes));
            debug_assert_eq!(self.shape(at).cells - 1, cell, "a key keeps its cell");
        }
        at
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
        let mut at = id;
        let mut shape = self.shape(at);
        while !shape.has_index() {
            let before = shape.before?;
            if shape.name == name {
                return Some((shape.cells - 1, shape.attributes));
            }
            at = before;
            shape = self.shape(at);
        }
        let index = shape.index.get_or_init(|| {
            self.keys(at)
                .map(|(name, cell, attributes)| (name, (cell, attributes)))
                .collect()
        });
        index.get(&name).copied()
    }
}
