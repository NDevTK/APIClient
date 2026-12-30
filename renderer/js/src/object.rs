//! The records of JavaScript values.

use crate::map::Map;
use crate::spot::Spot;
use crate::store::{DICTIONARY, ShapeId, Store};
use renderer_heap::{Cells, List, Mem, Ref, Value, record};

record! {
    /// ECMAScript §10.1 Ordinary Object Internal Methods and Internal Slots: every object of script. The shape says which
    /// cell holds which property, and the first cells hold what the class keeps for itself. A cell past the row is in the
    /// `More` that the last cell then names.
    pub struct Object = 1 {
        class: u8,
        flags: u8,
        shape: u32,
        /// [[Prototype]]; none stands for null.
        pub prototype: Ref<Object>,
        cells: [Value],
    }
}

record! {
    /// What an object has beside its row.
    pub struct More = 2 {
        gap: u16,
        gap2: u32,
        /// Its cells from the last of the row on.
        cells: List,
        /// Its properties whose keys are array indices, if the class has no other place for them.
        pub elements: Ref<Elements>,
        /// The properties of an object whose shape is `DICTIONARY`: each entry has the attributes beside the value.
        pub names: Ref<Map>,
    }
}

record! {
    /// ECMAScript §9.1.1.1 Declarative Environment Records: the bindings of one scope that a function inside it uses. Where
    /// there are more than `Environment::NEAR`, the cell behind those names the `Row` of the others.
    pub struct Environment = 3 {
        gap: u16,
        gap2: u32,
        pub outer: Ref<Environment>,
        pub cells: [Value],
    }
}

record! {
    /// A list that a value names.
    pub struct Row = 29 {
        /// 1 for the members of a dictionary, which a union tells from a sequence by it.
        pub is_dictionary: u16,
        gap2: u32,
        pub cells: List,
    }
}

record! {
    /// The properties of an object whose keys are array indices: a list of plain values with holes, or once they are far
    /// apart or have attributes of their own a map.
    pub struct Elements = 26 {
        /// The attributes a value of the list has not any more since the object was sealed or frozen.
        pub lost: u8,
        /// Whether an array's "length" can be written no more.
        pub fixed_length: u8,
        /// ECMAScript §10.4.2 Array Exotic Objects: "length", which is at least that of the list.
        pub length: u32,
        pub list: List,
        /// Of index to value, with the attributes beside it.
        pub sparse: Ref<Map>,
        /// The place of an array that was read from a JSON text of an unknown, while nobody asked whether it ends where it does: see
        /// `spot::end_of`.
        pub spot: Ref<Spot>,
    }
}

record! {
    /// ECMAScript §6.1.7.1 Property Attributes of an accessor property: [[Get]] and [[Set]], functions or undefined.
    pub struct Accessor = 27 {
        gap: u16,
        gap2: u32,
        pub get: Value,
        pub set: Value,
    }
}

/// The handle tags of a `Value`.
pub mod tag {
    pub const OBJECT: u64 = 1;
    /// ECMAScript §6.1.6.2 The BigInt Type.
    pub const BIGINT: u64 = 2;
    pub const ENVIRONMENT: u64 = 3;
    pub const UNKNOWN: u64 = 4;
    /// A text made at run time, one of the records of `text.rs`.
    pub const TEXT: u64 = 5;
    /// A record of the engine's own, which no script holds.
    pub const STATE: u64 = 6;
}

/// Of an object, beside its shape.
pub mod flag {
    /// The last cell of the row names a `More`.
    pub const MORE: u8 = 1;
    /// As `Shape::special`, of an object whose shape is `DICTIONARY` too.
    pub const SPECIAL: u8 = 2;
    /// [[Extensible]] is false.
    pub const FIXED: u8 = 4;
    /// It has a property whose key is an array index and that is an accessor or not writable.
    pub const SPECIAL_INDEX: u8 = 8;
    /// The bits from here on are the class's own.
    pub const CLASS: u8 = 16;
    /// Of a `Platform`: ECMAScript §B.3.6 The [[IsHTMLDDA]] Internal Slot. It can be called, as `Exotic::calls` says.
    pub const UNDETECTABLE: u8 = CLASS;
    /// Of a function: it was made in a realm that is not the first of its path.
    pub const INNER: u8 = CLASS;
}

macro_rules! classes {
    ($($(#[$doc:meta])* $name:ident = $own:literal,)*) => {
        /// What an object is beyond its properties, and how many of its first cells are its class's own.
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        #[repr(u8)]
        pub enum Class { $($(#[$doc])* $name,)* }
        const OWN: &[u32] = &[$($own,)*];
        const CLASSES: &[Class] = &[$(Class::$name,)*];

        impl Class {
            /// By the number that it is as a `u8`.
            pub fn of(number: u8) -> Class {
                CLASSES[usize::from(number)]
            }
        }
    };
}
classes! {
    Ordinary = 0,
    /// Its own cells are `function::CODE` and `function::ENVIRONMENT`.
    Function = 2,
    /// The number of the native function, what it was made with if anything, and its realm.
    Native = 3,
    /// ECMAScript §10.4.1 Bound Function Exotic Objects: the target, `this` and a `Row` of the arguments.
    Bound = 3,
    /// Its `Elements`.
    Array = 1,
    Error = 0,
    /// ECMAScript §10.4.4 Arguments Exotic Objects: the environment of the parameters, and a `Row` with the cell there of
    /// each element that is one, or a hole. Such an element is a hole among the object's own.
    Arguments = 2,
    /// ECMAScript §20.3.4, §20.4.4, §21.1.4 and §21.2.4: the primitive value.
    Primitive = 1,
    /// ECMAScript §10.4.3 String Exotic Objects: the text and its length, which is unknown where the text has units from outside.
    Text = 2,
    /// ECMAScript §24.1.4 and §24.2.5: the `Map` of its entries.
    Map = 1,
    Set = 1,
    WeakMap = 1,
    WeakSet = 1,
    /// ECMAScript §23.1.5, §22.1.5, §24.1.5 and §24.2.6 iterators: what is iterated, how far, and in which form.
    ArrayIterator = 3,
    TextIterator = 2,
    MapIterator = 4,
    /// ECMAScript §22.2.8 Properties of RegExp Instances: the source, the flags, and the program's place in the store.
    Regexp = 1,
    /// An ordinary object that was read from a JSON text which an unknown holds: its `Spot`.
    Json = 1,
    /// What JSON.rawJSON gives.
    RawJson = 0,
    /// ECMAScript §22.2.9 RegExp String Iterator Objects: the matcher, the text, and whether it is global, unicode or done.
    RegexpTextIterator = 3,
    /// ECMAScript §27.5 Generator Objects: the `Row` of its frame while it rests, and its state.
    Generator = 2,
    AsyncGenerator = 4,
    /// ECMAScript §27.2.6 Properties of Promise Instances: the state, the result, the reactions, and whether it is handled.
    Promise = 4,
    /// ECMAScript §10.5 Proxy Object Internal Methods and Internal Slots: the target and the handler, null once it is
    /// revoked, and whether it can be called (1) and constructs (2).
    Proxy = 3,
    /// ECMAScript §21.4.6 Properties of Date Instances: the time value.
    Date = 1,
    /// ECMA-402 §10.4, §11.4, §13.4, §16.4, §17.4 and §18.4: the service, the text of its settings, and the function that its `format`
    /// or its `compare` gives.
    Intl = 3,
    /// ECMA-402 §19.5.3 Properties of Segments Instances and §19.6.3 Properties of Segment Iterator Instances: what is segmented and how, the
    /// text, and where the iterator is in it.
    Segments = 2,
    SegmentIterator = 3,
    /// ECMAScript §27.1.3 iterator helpers and the wrapper of Iterator.from: the iterator, its `next`, and the helper's own.
    IteratorHelper = 8,
    WrappedIterator = 2,
    /// ECMAScript §25.1.6 Properties of ArrayBuffer Instances.
    Buffer = 1,
    /// ECMAScript §25.2.6 Properties of SharedArrayBuffer Instances, with how many bytes one of a fixed length has, or a hole.
    SharedBuffer = 2,
    /// ECMAScript §10.4.5 TypedArray Exotic Objects and §25.3.5 Properties of DataView Instances: the buffer, the offset,
    /// the length and the kind of element.
    TypedArray = 4,
    DataView = 4,
    /// ECMAScript §26.1.5 and §26.2.4: what it holds weakly.
    WeakRef = 1,
    /// Explicit Resource Management §12.3.4 and §12.4.4: the `Row` of what it disposes of, or null once it did.
    DisposableStack = 1,
    AsyncDisposableStack = 1,
    /// A `Row` of a call as `trace::Call` has it.
    CallSite = 1,
    /// WebAssembly JavaScript Interface §5: the number of a module in the store, the `wasm::Instance` and the object of its exports, and what
    /// a memory, a table, a global, a tag or an exception is.
    WasmModule = 1,
    WasmInstance = 2,
    WasmMemory = 1,
    WasmTable = 1,
    WasmGlobal = 1,
    WasmTag = 1,
    WasmException = 1,
    /// WebAssembly JavaScript Interface §5.10 "WebAssembly GC objects": the structure or the array.
    WasmObject = 1,
    /// Temporal: what `temporal::state::Is` is made of.
    TemporalInstant = 2,
    TemporalDate = 2,
    TemporalTime = 1,
    TemporalDateTime = 3,
    TemporalZonedDateTime = 4,
    TemporalDuration = 10,
    TemporalYearMonth = 2,
    TemporalMonthDay = 2,
    FinalizationRegistry = 2,
    /// ECMAScript §27.1.6.1 Async-from-Sync Iterator Objects: the iterator and its `next`.
    AsyncFromSync = 2,
    /// ECMAScript §10.4.6 Module Namespace Exotic Objects.
    Namespace = 1,
    /// Web IDL §2.12 Objects implementing interfaces that are no nodes: the number of the interface, and its state.
    Platform = 2,
    /// DOM §4.9 Interface Element: the parent, the previous and the next sibling and the document, as every node has them;
    /// then the first and the last child, the name and the attributes.
    Element = 8,
    /// An element that has properties beside its own as `Class::Platform` has, the options of a select and the controls of a form:
    /// Web IDL §3.9 Legacy platform objects.
    NamedElement = 8,
    /// DOM §4.10 Interface CharacterData: the links of a node, then the data and for an instruction the target.
    TextNode = 5,
    CDataSection = 5,
    Comment = 5,
    ProcessingInstruction = 6,
    /// DOM §4.6 Interface DocumentType: the links, the name and the two identifiers.
    DocumentType = 7,
    /// DOM §4.5 Interface Document: the links, the first and the last child, the changes to its trees, and its state.
    Document = 8,
    /// DOM §4.7 Interface DocumentFragment: the links, the first and the last child, a name and the host.
    DocumentFragment = 8,
    ShadowRoot = 8,
    /// DOM §4.9.2 Interface Attr: the links, the element, the name and the value.
    Attr = 7,
}

impl Class {
    /// Whether `Exotic` has something to say of its objects.
    pub const fn is_exotic(self) -> bool {
        matches!(self, Class::Platform | Class::NamedElement)
    }

    pub const COUNT: usize = CLASSES.len();

    /// Cells the class keeps for itself.
    pub const fn own(self) -> u32 {
        OWN[self as usize]
    }
}

/// The cells of a function: two of its own, then the properties every function begins with (ECMAScript §10.2.9
/// SetFunctionName, §10.2.10 SetFunctionLength, §10.2.5 MakeConstructor), which are holes until they are asked for.
pub mod function {
    pub const CODE: u32 = 0;
    pub const ENVIRONMENT: u32 = 1;
    /// Of a native one, which has its length and its name a cell further on than the others.
    pub const REALM: u32 = 2;
    pub const LENGTH: u32 = 2;
    pub const NAME: u32 = 3;
    pub const PROTOTYPE: u32 = 4;
    /// Cells a new function has room for.
    pub const ROOM: usize = 3;
}

/// The own cell of an array: its `Elements`.
pub mod array {
    pub const ELEMENTS: u32 = 0;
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
            room > class.own() as usize,
            "an object without a cell for a property has no place to name more"
        );
        let (r, object) = mem.make::<Object>(room);
        object.prototype = prototype;
        object.class = class as u8;
        // The name and the length of a function cannot be written, and a proxy says itself.
        object.flags = match class {
            Class::Function | Class::Native | Class::Bound | Class::Proxy => flag::SPECIAL,
            _ => 0,
        };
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

    #[inline(always)]
    pub fn class(&self) -> Class {
        CLASSES[self.class as usize]
    }

    #[inline(always)]
    pub fn has(&self, flag: u8) -> bool {
        self.flags & flag != 0
    }

    pub fn raise(&mut self, flag: u8) {
        self.flags |= flag;
    }

    pub fn lower(&mut self, flag: u8) {
        self.flags &= !flag;
    }

    /// Whether it has ECMAScript §B.3.6's [[IsHTMLDDA]].
    pub fn is_undetectable(&self) -> bool {
        self.has(flag::UNDETECTABLE) && self.is(Class::Platform)
    }

    /// ECMAScript §7.2.3 IsCallable ( argument ).
    pub fn is_callable(&self) -> bool {
        match self.class() {
            Class::Function | Class::Native | Class::Bound => true,
            Class::Proxy => self.own_cell(2) != Value::int(0),
            Class::Platform => self.has(flag::UNDETECTABLE),
            _ => false,
        }
    }

    /// A cell the class keeps for itself.
    #[inline(always)]
    pub fn own_cell(&self, index: u32) -> Value {
        self.cells[index as usize]
    }

    #[inline(always)]
    pub fn set_own_cell(&mut self, index: u32, value: Value) {
        self.cells[index as usize] = value;
    }

    /// Two objects with rows of one length become each other: whoever names the one finds what the other was.
    pub fn exchange(mem: &mut Mem, a: Ref<Object>, b: Ref<Object>) {
        let of = |mem: &Mem, r: Ref<Object>| {
            let object = mem.get(r);
            let head = (object.class, object.flags, object.shape, object.prototype);
            (head, object.cells.to_vec())
        };
        let (was_a, was_b) = (of(mem, a), of(mem, b));
        debug_assert_eq!(was_a.1.len(), was_b.1.len(), "their rows are of one length");
        for (r, (head, cells)) in [(a, was_b), (b, was_a)] {
            let object = mem.edit(r);
            (object.class, object.flags, object.shape, object.prototype) = head;
            object.cells.copy_from_slice(&cells);
        }
    }

    /// Whether it has no property of its own, and anybody may give it one.
    pub fn is_bare(&self) -> bool {
        self.flags == 0 && self.shape() == ShapeId::root(self.class().own())
    }

    /// An object without properties is another without any from now on, with what that keeps for itself.
    pub fn becomes(mem: &mut Mem, r: Ref<Object>, other: Ref<Object>) {
        let of = mem.get(other);
        let (class, flags, shape, prototype) = (of.class, of.flags, of.shape, of.prototype);
        let own: Vec<Value> = of.cells[..of.class().own() as usize].to_vec();
        let object = mem.edit(r);
        debug_assert!(
            object.cells.len() > own.len() && object.is_bare(),
            "the row has room for what the class keeps for itself"
        );
        (object.class, object.flags, object.shape, object.prototype) =
            (class, flags, shape, prototype);
        object.cells.fill(Value::HOLE);
        object.cells[..own.len()].copy_from_slice(&own);
    }

    /// Cells the row itself holds.
    #[inline(always)]
    fn direct(&self) -> usize {
        self.cells.len() - (self.flags & flag::MORE) as usize
    }

    /// The cell `index`, if the row itself holds it.
    #[inline(always)]
    pub fn near(&self, index: u32) -> Option<Value> {
        if self.flags & flag::MORE == 0 {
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

    /// The cell `index`, in the row or beside it: a hole where the shape has a cell that was never written.
    #[inline(always)]
    pub fn at(&self, mem: &Mem, index: u32) -> Value {
        match self.near(index) {
            Some(value) => value,
            None => self.far(mem, index),
        }
    }

    /// The same of the object `r`.
    #[inline]
    pub fn cell(mem: &Mem, r: Ref<Object>, index: u32) -> Value {
        mem.get(r).at(mem, index)
    }

    /// What the object has beside its row, if anything.
    #[inline]
    pub fn more(&self) -> Option<Ref<More>> {
        if self.flags & flag::MORE == 0 {
            return None;
        }
        let more = self.cells[self.cells.len() - 1].as_handle::<{ tag::STATE }, More>();
        Some(more.expect("an object with more cells names them"))
    }

    /// What its cells hold, those of its properties and of its class.
    pub fn values<'m>(&'m self, mem: &'m Mem) -> impl Iterator<Item = Value> + 'm {
        let more = self.more().map(|more| *mem.get(more).cells);
        let more = more.into_iter();
        let more = more.flat_map(move |of| (0..of.len()).filter_map(move |i| of.get(mem, i)));
        (0..).map_while(|i| self.near(i)).chain(more)
    }

    #[inline(never)]
    fn far(&self, mem: &Mem, index: u32) -> Value {
        let Some(more) = self.more() else {
            return Value::HOLE;
        };
        let cells = *mem.get(more).cells;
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

    /// The `More` of the object, made if it has none: the last cell of the row moves into it.
    pub fn make_more(mem: &mut Mem, r: Ref<Object>) -> Ref<More> {
        let object = mem.get(r);
        if let Some(more) = object.more() {
            return more;
        }
        let last = object.cells.len() - 1;
        debug_assert!(
            last as u32 >= object.class().own(),
            "a class's own cells stay in the row"
        );
        let moved = object.cells[last];
        let (more, _) = mem.make::<More>(0);
        if moved != Value::HOLE {
            let cells = List::default().push(mem, moved);
            mem.edit(more).cells = cells;
        }
        let object = mem.edit(r);
        object.flags |= flag::MORE;
        object.cells[last] = Value::handle::<{ tag::STATE }, _>(more);
        more
    }

    #[inline(never)]
    pub fn set_far(mem: &mut Mem, r: Ref<Object>, index: u32, value: Value) {
        let more = Self::make_more(mem, r);
        let mut cells = std::mem::take(&mut mem.edit(more).cells);
        let index = index - mem.get(r).direct() as u32;
        while cells.len() <= index {
            cells = cells.push(mem, Value::HOLE);
        }
        cells.set(mem, index, value);
        mem.edit(more).cells = cells;
    }

    /// Gives a new object the shape its cells were just written for.
    #[inline(always)]
    pub fn reshape(&mut self, shape: ShapeId) {
        self.shape = shape.0;
    }

    /// Writes the first cells of a new object.
    #[inline(always)]
    pub fn fill(&mut self, values: &[Value]) {
        self.cells[..values.len()].copy_from_slice(values);
    }

    pub fn set_shape(store: &Store, mem: &mut Mem, r: Ref<Object>, shape: ShapeId) {
        let special = shape != DICTIONARY && store.shape(shape).special;
        let object = mem.edit(r);
        object.shape = shape.0;
        if special {
            object.flags |= flag::SPECIAL;
        }
    }

    /// Lets go of every cell but the class's own, which a map then holds.
    pub fn empty(mem: &mut Mem, r: Ref<Object>) {
        let object = mem.edit(r);
        let (own, direct) = (object.class().own() as usize, object.direct());
        object.cells[own..direct].fill(Value::HOLE);
        if let Some(more) = object.more() {
            mem.edit(more).cells = List::default();
        }
    }
}

impl Row {
    pub fn of(mem: &mut Mem, cells: List) -> Ref<Row> {
        let (r, row) = mem.make::<Row>(0);
        row.cells = cells;
        r
    }

    /// The row a value of the engine's own names.
    pub fn at(v: Value) -> Ref<Row> {
        v.as_handle::<{ tag::STATE }, Row>()
            .expect("a value that names a row")
    }

    pub fn value(r: Ref<Row>) -> Value {
        Value::handle::<{ tag::STATE }, _>(r)
    }

    pub fn push(mem: &mut Mem, r: Ref<Row>, value: Value) {
        let cells = std::mem::take(&mut mem.edit(r).cells).push(mem, value);
        mem.edit(r).cells = cells;
    }
}

impl Accessor {
    pub fn of(mem: &mut Mem, get: Value, set: Value) -> Value {
        let (r, accessor) = mem.make::<Accessor>(0);
        (accessor.get, accessor.set) = (get, set);
        Value::handle::<{ tag::STATE }, _>(r)
    }

    /// The accessor that a property's value is.
    pub fn at(v: Value) -> Ref<Accessor> {
        v.as_handle::<{ tag::STATE }, Accessor>()
            .expect("an accessor property's value")
    }
}

impl Environment {
    /// Cells the record itself holds.
    pub const NEAR: usize = 28;

    pub fn of(mem: &mut Mem, outer: Ref<Environment>, cells: usize) -> Ref<Environment> {
        let (r, new) = mem.make::<Environment>(cells.min(Self::NEAR + 1));
        new.outer = outer;
        if cells > Self::NEAR {
            let far = List::of_defaults(mem, (cells - Self::NEAR) as u32);
            let far = Row::value(Row::of(mem, far));
            mem.edit(r).cells[Self::NEAR] = far;
        }
        r
    }

    /// ECMAScript §14.7.4.4 CreatePerIterationEnvironment ( perIterationBindings ): one with the same values.
    pub fn copy(mem: &mut Mem, old: Ref<Environment>) -> Ref<Environment> {
        let count = mem.get(old).cells.len();
        let (r, _) = mem.make::<Environment>(count);
        let mut cells = [Value::HOLE; Self::NEAR + 1];
        let from = mem.get(old);
        let outer = from.outer;
        cells[..count].copy_from_slice(&from.cells);
        if count > Self::NEAR {
            let from = *mem.get(Row::at(cells[Self::NEAR])).cells;
            let mut far = List::with_room(mem, from.len());
            for i in 0..from.len() {
                let value = from.get(mem, i).unwrap_or_default();
                far = far.push(mem, value);
            }
            cells[Self::NEAR] = Row::value(Row::of(mem, far));
        }
        let new = mem.edit(r);
        new.outer = outer;
        new.cells.copy_from_slice(&cells[..count]);
        r
    }

    #[inline(always)]
    pub fn get(mem: &Mem, r: Ref<Environment>, index: u32) -> Value {
        if (index as usize) < Self::NEAR {
            mem.get(r).cells[index as usize]
        } else {
            Self::far(mem, r)
                .0
                .get(mem, index - Self::NEAR as u32)
                .unwrap_or_default()
        }
    }

    #[inline(always)]
    pub fn set(mem: &mut Mem, r: Ref<Environment>, index: u32, value: Value) {
        if (index as usize) < Self::NEAR {
            mem.edit(r).cells[index as usize] = value;
        } else {
            let (list, _) = Self::far(mem, r);
            list.set(mem, index - Self::NEAR as u32, value);
        }
    }

    #[cold]
    fn far(mem: &Mem, r: Ref<Environment>) -> (Cells, Ref<Row>) {
        let row = Row::at(mem.get(r).cells[Self::NEAR]);
        (*mem.get(row).cells, row)
    }
}
