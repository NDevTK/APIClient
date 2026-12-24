//! The records of JavaScript values.

use crate::store::ShapeId;
use renderer_heap::{List, Mem, Ref, Value, record};

record! {
    /// ECMAScript §10.1 Ordinary Object Internal Methods and Internal Slots: every object of script. The shape says which
    /// cell holds which property, and the first cells hold what the class keeps for itself. A cell past the row is in the
    /// `More` that the last cell then names.
    pub struct Object = 1 {
        class: u8,
        more: u8,
        shape: u32,
        /// [[Prototype]]; none stands for null.
        pub prototype: Ref<Object>,
        cells: [Value],
    }
}

record! {
    /// The cells of an object that has more than its row holds, from the last of the row on.
    pub struct More = 2 {
        gap: u16,
        gap2: u32,
        cells: List,
    }
}

record! {
    /// ECMAScript §9.1.1.1 Declarative Environment Records: the bindings of one scope that a function inside it uses.
    pub struct Environment = 3 {
        gap: u16,
        gap2: u32,
        pub outer: Ref<Environment>,
        pub cells: [Value],
    }
}

record! {
    /// ECMAScript §9.3 Realms.
    pub struct Realm = 4 {
        gap: u16,
        gap2: u32,
        pub global: Ref<Object>,
        pub object_prototype: Ref<Object>,
        pub function_prototype: Ref<Object>,
        pub array_prototype: Ref<Object>,
        pub string_prototype: Ref<Object>,
        pub error_prototype: Ref<Object>,
        pub type_error_prototype: Ref<Object>,
        pub reference_error_prototype: Ref<Object>,
    }
}

/// The handle tags of a `Value`.
pub mod tag {
    pub const OBJECT: u64 = 1;
    pub const MORE: u64 = 2;
    pub const ENVIRONMENT: u64 = 3;
    pub const UNKNOWN: u64 = 4;
    /// A text made at run time, one of the records of `text.rs`.
    pub const TEXT: u64 = 5;
    /// A record that a machine or another record keeps its state in.
    pub const STATE: u64 = 6;
}

/// What an object is beyond its properties.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Class {
    Ordinary = 0,
    /// Its own cells are `function::CODE` and `function::ENVIRONMENT`.
    Function = 1,
    /// Its own cell is the number of the native function.
    Native = 2,
    Array = 3,
    Error = 4,
}

/// The cells of a function: two of its own, then the properties every function begins with (ECMAScript §10.2.9
/// SetFunctionName, §10.2.10 SetFunctionLength, §10.2.5 MakeConstructor), which are holes until they are asked for.
pub mod function {
    pub const CODE: u32 = 0;
    pub const ENVIRONMENT: u32 = 1;
    pub const OWN: u32 = 2;
    pub const LENGTH: u32 = 2;
    pub const NAME: u32 = 3;
    pub const PROTOTYPE: u32 = 4;
    /// Cells a new function has room for.
    pub const ROOM: usize = 3;
}

/// The own cell of an array: the `More` that holds its elements.
pub mod array {
    pub const ELEMENTS: u32 = 0;
    pub const OWN: u32 = 1;
}

pub trait ObjectValue: Copy {
    fn object(r: Ref<Object>) -> Value;
    fn as_object(self) -> Option<Ref<Object>>;
}

impl ObjectValue for Value {
    #[inline(always)]
    fn object(r: Ref<Object>) -> Value {
        Value::handle::<{ tag::OBJECT }, _>(r)
    }

    #[inline(always)]
    fn as_object(self) -> Option<Ref<Object>> {
        self.as_handle::<{ tag::OBJECT }, _>()
    }
}

impl Object {
    /// A new object with room for `room` cells, all holes.
    #[inline(always)]
    pub fn make(
        mem: &mut Mem,
        class: Class,
        shape: ShapeId,
        prototype: Ref<Object>,
        room: usize,
    ) -> (Ref<Object>, &mut Object) {
        debug_assert!(
            room > 0,
            "an object without a cell has no place to name more"
        );
        let (r, object) = mem.make::<Object>(room);
        object.prototype = prototype;
        object.class = class as u8;
        object.shape = shape.0;
        (r, object)
    }

    #[inline(always)]
    pub fn shape(&self) -> ShapeId {
        ShapeId(self.shape)
    }

    #[inline(always)]
    pub fn is(&self, class: Class) -> bool {
        self.class == class as u8
    }

    pub fn is_callable(&self) -> bool {
        self.is(Class::Function) || self.is(Class::Native)
    }

    /// Cells the row itself holds.
    #[inline(always)]
    fn direct(&self) -> usize {
        self.cells.len() - self.more as usize
    }

    /// The cell `index`, if the row itself holds it.
    #[inline(always)]
    pub fn near(&self, index: u32) -> Option<Value> {
        if self.more == 0 {
            self.cells.get(index as usize).copied()
        } else {
            self.cells[..self.cells.len() - 1]
                .get(index as usize)
                .copied()
        }
    }

    #[inline(always)]
    pub fn near_mut(&mut self, index: u32) -> Option<&mut Value> {
        let direct = self.direct();
        if (index as usize) < direct {
            self.cells.get_mut(index as usize)
        } else {
            None
        }
    }

    /// The cell `index` of the object `r`: a hole where the shape has a cell that was never written.
    #[inline]
    pub fn cell(mem: &Mem, r: Ref<Object>, index: u32) -> Value {
        let object = mem.get(r);
        match object.near(index) {
            Some(value) => value,
            None => object.far(mem, index),
        }
    }

    #[cold]
    fn far(&self, mem: &Mem, index: u32) -> Value {
        if self.more == 0 {
            return Value::HOLE;
        }
        let more = self.cells[self.cells.len() - 1].as_handle::<{ tag::MORE }, More>();
        let cells = mem
            .get(more.expect("an object with more cells names them"))
            .cells;
        cells
            .get(mem, index - self.direct() as u32)
            .unwrap_or(Value::HOLE)
    }

    #[inline]
    pub fn set_cell(mem: &mut Mem, r: Ref<Object>, index: u32, value: Value) {
        match mem.edit(r).near_mut(index) {
            Some(cell) => *cell = value,
            None => Self::set_far(mem, r, index, value),
        }
    }

    #[cold]
    fn set_far(mem: &mut Mem, r: Ref<Object>, index: u32, value: Value) {
        let object = mem.get(r);
        let last = object.cells.len() - 1;
        let more = if object.more == 0 {
            let moved = object.cells[last];
            let (more, _) = mem.make::<More>(0);
            let cells = List::default().push(mem, moved);
            mem.edit(more).cells = cells;
            let object = mem.edit(r);
            object.more = 1;
            object.cells[last] = Value::handle::<{ tag::MORE }, _>(more);
            more
        } else {
            object.cells[last]
                .as_handle::<{ tag::MORE }, More>()
                .expect("an object with more cells names them")
        };
        let mut cells = mem.get(more).cells;
        let index = index - last as u32;
        while cells.len() <= index {
            cells = cells.push(mem, Value::HOLE);
        }
        cells.set(mem, index, value);
        mem.edit(more).cells = cells;
    }

    /// Gives the object the shape its cells were just written for.
    #[inline(always)]
    pub fn reshape(&mut self, shape: ShapeId) {
        self.shape = shape.0;
    }

    /// Writes the first cells of a new object.
    #[inline(always)]
    pub fn fill(&mut self, values: &[Value]) {
        self.cells[..values.len()].copy_from_slice(values);
    }

    pub fn set_shape(mem: &mut Mem, r: Ref<Object>, shape: ShapeId) {
        mem.edit(r).shape = shape.0;
    }
}

impl More {
    /// A new list of an object's own, such as the elements of an array.
    pub fn of(mem: &mut Mem, cells: List) -> Ref<More> {
        let (r, more) = mem.make::<More>(0);
        more.cells = cells;
        r
    }
    pub fn cells(&self) -> List {
        self.cells
    }
    pub fn set_cells(&mut self, cells: List) {
        self.cells = cells;
    }
}
