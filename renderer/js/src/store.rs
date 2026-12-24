//! The store of an instance as the JavaScript engine needs it: the names and code of renderer-content, and the shapes of
//! objects, which are contents too.

use crate::pattern::Patterns;
use renderer_base::Shelf;
use renderer_content::store as content;
use std::collections::HashMap;
use std::ops::Deref;
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};

pub use renderer_content::store::Name;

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
    roots: HashMap<u32, ShapeId>,
    shapes: HashMap<(ShapeId, Name, u8), ShapeId>,
    count: u32,
}

#[derive(Default)]
pub struct Store {
    /// What the compiler reads and writes.
    pub content: content::Store,
    shapes: Shelf<Shape>,
    pub(crate) patterns: Patterns,
    indexes: Mutex<Indexes>,
}

impl Deref for Store {
    type Target = content::Store;

    fn deref(&self) -> &content::Store {
        &self.content
    }
}

impl Store {
    pub fn new() -> Store {
        Store::default()
    }

    fn indexes(&self) -> MutexGuard<'_, Indexes> {
        self.indexes.lock().unwrap_or_else(PoisonError::into_inner)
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
        let id = ShapeId(indexes.count);
        indexes.count = id.0.checked_add(1).expect("2^32 shapes");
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
}
