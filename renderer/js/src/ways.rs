//! Where a property was found lately, by its name and the shape and class of the object that was asked: for a site that meets many shapes, for
//! names that a script computes and for what the engine asks itself. A thread's own, so that a path cannot tell whether it stood.

use crate::map::Map;
use crate::object::{Class, Object};
use crate::property::{Got, Key, Place, Property, attributes_of, got, names_of};
use crate::store::{ACCESSOR, DICTIONARY, Name, ShapeId, Store};
use crate::text;
use renderer_base::hash::NumberHasher;
use renderer_heap::{Era, Mem, Ref, Value};
use std::cell::Cell;
use std::hash::{BuildHasher, BuildHasherDefault};

const BITS: u32 = 12;
const COUNT: usize = 1 << BITS;

/// No cell: neither the object nor one above it has the name.
const NOWHERE: u32 = u32::MAX;

#[derive(Clone, Copy)]
pub struct Way {
    name: Name,
    pub shape: ShapeId,
    class: Class,
    is_accessor: bool,
    /// How many of `above` were gone up, to the one that has the property or the last of all.
    pub climbs: u8,
    /// Of an object whose keys lie in a map, the position there.
    pub cell: u32,
    pub above: [(Ref<Object>, ShapeId); CLIMBS],
}

/// The prototypes that are gone up at most.
const CLIMBS: usize = 4;

/// How a value of the name is written: into a cell that is there and may be written, or into a new one, by which the object gets another shape.
#[derive(Clone, Copy)]
pub struct Write {
    name: Name,
    shape: ShapeId,
    class: Class,
    pub cell: u32,
    pub becomes: ShapeId,
}

pub struct Ways(Box<[Option<Way>]>, Box<[Option<Write>]>, Box<[Cell<Own>]>);

/// The cell and the attributes of a name in a shape, or that it has none.
#[derive(Clone, Copy)]
struct Own {
    name: Name,
    shape: ShapeId,
    found: Option<(u32, u8)>,
}

fn place(name: Name, shape: ShapeId) -> usize {
    let mixed = (name.0 ^ shape.0.rotate_left(16)).wrapping_mul(0x9E37_79B9);
    (mixed >> (u32::BITS - BITS)) as usize
}

/// The names of texts that were made at run time and served as keys, each where its handle has it.
pub struct Named(
    Box<[Cell<(Value, Era, Name)>]>,
    BuildHasherDefault<NumberHasher>,
);

impl Named {
    pub fn new() -> Named {
        let none = (Value::HOLE, Era::default(), Name::EMPTY);
        Named(vec![Cell::new(none); COUNT].into(), Default::default())
    }

    /// The name of a text, whose units no one ever changes.
    pub fn of(&self, store: &Store, mem: &Mem, v: Value) -> Name {
        self.known(mem, v).unwrap_or_else(|| {
            let name = text::name(store, mem, v);
            self.place(v).set((v, mem.era(), name));
            name
        })
    }

    /// The key that a text is. The text of an index gets no name by that.
    pub fn key(&self, store: &Store, mem: &Mem, v: Value) -> Key {
        if let Some(name) = self.known(mem, v) {
            return Key::of(store, name);
        }
        match text::index(store, mem, v) {
            Some(index) => Key::Index(index),
            None => Key::of(store, self.of(store, mem, v)),
        }
    }

    fn known(&self, mem: &Mem, v: Value) -> Option<Name> {
        if let Some(name) = v.as_name() {
            return Some(Name(name));
        }
        let (of, era, name) = self.place(v).get();
        (of == v && era == mem.era()).then_some(name)
    }

    fn place(&self, v: Value) -> &Cell<(Value, Era, Name)> {
        &self.0[self.1.hash_one(v) as usize % COUNT]
    }
}

impl Ways {
    pub fn new() -> Ways {
        let none = Own {
            name: Name::EMPTY,
            shape: DICTIONARY,
            found: None,
        };
        Ways(
            vec![None; COUNT].into(),
            vec![None; COUNT].into(),
            vec![Cell::new(none); COUNT].into(),
        )
    }

    /// `Store::find`.
    #[inline]
    pub fn own(&self, store: &Store, shape: ShapeId, name: Name) -> Option<(u32, u8)> {
        let cell = &self.2[place(name, shape)];
        let own = cell.get();
        if (own.name, own.shape) == (name, shape) {
            return own.found;
        }
        let found = store.find(shape, name);
        cell.set(Own { name, shape, found });
        found
    }

    /// How the object is written, if that is known. Whether it takes a new key is asked of it.
    #[inline]
    pub fn find_write(&self, object: &Object, name: Name) -> Option<Write> {
        let write = self.1[place(name, object.shape())]?;
        let is_it = write.name == name && write.shape == object.shape();
        (is_it && write.class == object.class()).then_some(write)
    }

    /// Notes that a value of the name was written into this cell of an object, which had the shape `shape` before.
    pub fn note_write(&mut self, object: &Object, (name, shape): (Name, ShapeId), cell: u32) {
        let class = object.class();
        if !class.is_exotic() {
            self.1[place(name, shape)] = Some(Write {
                name,
                shape,
                class,
                cell,
                becomes: object.shape(),
            });
        }
    }

    /// The way that `find` went last for the name from an object of this shape, where it leads to a value and shapes alone say so, of the
    /// object, its prototype and that one's.
    pub fn to_value(&self, shape: ShapeId, name: Name) -> Option<Way> {
        let way = self.0[place(name, shape)]?;
        debug_assert_eq!((way.name, way.shape), (name, shape), "it was gone");
        let above = &way.above[..usize::from(way.climbs)];
        let mut shapes = std::iter::once(shape).chain(above.iter().map(|above| above.1));
        let is_said = above.len() <= 2 && shapes.all(|shape| shape != DICTIONARY);
        (way.cell != NOWHERE && !way.is_accessor && is_said).then_some(way)
    }

    /// What `Interpreter::get` gives for the name, if that is known.
    #[inline]
    pub fn find(&self, store: &Store, mem: &Mem, from: Ref<Object>, name: Name) -> Option<Got> {
        let mut object = mem.get(from);
        let way = self.0[place(name, object.shape())].as_ref()?;
        if way.name != name || way.shape != object.shape() || way.class != object.class() {
            return None;
        }
        let mut at = from;
        let mut gone = way.above[..usize::from(way.climbs)].iter();
        loop {
            let next = gone.next();
            let is_here = next.is_none() && way.cell != NOWHERE;
            if object.shape() == DICTIONARY {
                // No shape says what this one has: it is asked.
                let map = names_of(mem, at);
                if mem.get(map).has_unknown_key() {
                    return None;
                }
                if is_here {
                    let entry = Map::entry(mem, map, way.cell)?;
                    if entry.key != Value::name(name.0) {
                        return None;
                    }
                    let property = Property {
                        value: entry.value,
                        attributes: attributes_of(entry.beside),
                        place: Place::Entry(map, way.cell),
                    };
                    return Some(got(mem, property));
                }
                if Map::find(store, mem, map, Value::name(name.0)).is_some() {
                    return None;
                }
            } else if is_here {
                let value = Some(object.at(mem, way.cell)).filter(|v| *v != Value::HOLE)?;
                if !way.is_accessor {
                    return Some(Got::Value(value));
                }
                let property = Property {
                    value,
                    attributes: ACCESSOR,
                    place: Place::Cell(way.cell),
                };
                return Some(got(mem, property));
            }
            let Some((above, shape)) = next else {
                return object.prototype.is_none().then_some(Got::Absent);
            };
            if object.prototype != *above {
                return None;
            }
            (at, object) = (*above, mem.get(*above));
            if object.shape() != *shape {
                return None;
            }
        }
    }

    /// Notes that so many climbs from the object lead to one that has the name in this cell, an accessor or a value, or to the last of all, and
    /// none before has it. Nothing where a class answers for names itself.
    pub fn note(
        &mut self,
        mem: &Mem,
        (from, name): (Ref<Object>, Name),
        climbs: usize,
        found: Option<(u32, bool)>,
    ) {
        let mut above = [(Ref::NONE, DICTIONARY); CLIMBS];
        if climbs > above.len() {
            return;
        }
        let says = |object: &Object| {
            let class = object.class();
            let answers = matches!(class, Class::Proxy | Class::TypedArray | Class::Namespace);
            !class.is_exotic() && !answers
        };
        let object = mem.get(from);
        let mut at = object;
        for entry in &mut above[..climbs] {
            if !says(at) {
                return;
            }
            let next = at.prototype;
            at = mem.get(next);
            *entry = (next, at.shape());
        }
        if !says(at) {
            return;
        }
        let (cell, is_accessor) = found.unwrap_or((NOWHERE, false));
        debug_assert!(
            found.is_some() || at.prototype.is_none(),
            "what nobody has was sought up to the last object"
        );
        self.0[place(name, object.shape())] = Some(Way {
            name,
            shape: object.shape(),
            class: object.class(),
            is_accessor,
            climbs: climbs as u8,
            cell,
            above,
        });
    }
}
