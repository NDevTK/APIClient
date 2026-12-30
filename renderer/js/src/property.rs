//! ECMAScript §10.1 Ordinary Object Internal Methods and Internal Slots and those of the exotic objects that differ from
//! them in what a key names, as far as they run no code of the page: a getter, a setter or a proxy that is met is told to
//! the caller, who calls it.

use crate::assumed::Assumed;
use crate::builtins::typed_array;
use crate::interpret::{Interpreter, environment_of};
use crate::map::{self, Entry, Map};
use crate::measure::{self, Negative};
use crate::object::{
    Accessor, Class, Elements, Environment, Object, ObjectValue, Row, array, flag, function, tag,
};
use crate::operate::{self, Kind};
use crate::realm::{Intrinsic, Realm};
use crate::spot::{self, Spot};
use crate::store::{
    ACCESSOR, CONFIGURABLE, DICTIONARY, ENUMERABLE, Name, PLAIN, ShapeId, Store, WRITABLE,
};
use crate::text;
use crate::unknown::{self, Question, as_unknown};
use renderer_content::code::Compare;
use renderer_content::store::{Symbol, SymbolSort};
use renderer_content::tree::FunctionKind;
use renderer_heap::{List, Mem, Ref, Value};
use std::cmp::Ordering;

/// ECMAScript §6.1.7 The Object Type: a property key. One that is an array index is always an `Index`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Key {
    Index(u32),
    Name(Name),
    /// A text that is unknown, of which the path was asked that it is none of the object's other names: see `Interpreter::asks_name`.
    Open(Value),
}

impl Key {
    #[inline]
    pub fn of(store: &Store, name: Name) -> Key {
        store.index(name).map_or(Key::Name(name), Key::Index)
    }

    /// The key as a value of script: a text or a symbol.
    pub fn value(self, mem: &mut Mem) -> Value {
        match self {
            Key::Open(v) => v,
            Key::Index(index) => operate::to_text(mem, Value::number(f64::from(index))),
            Key::Name(name) => Value::name(name.0),
        }
    }

    /// The key as the engine keeps it in a list: an index as a number.
    pub fn kept(self) -> Value {
        match self {
            Key::Open(v) => v,
            Key::Index(index) => Value::number(f64::from(index)),
            Key::Name(name) => Value::name(name.0),
        }
    }

    /// The key that `kept` gave.
    pub fn from_kept(v: Value) -> Key {
        if as_unknown(v).is_some() {
            return Key::Open(v);
        }
        match v.as_number() {
            Some(index) => Key::Index(index as u32),
            None => Key::Name(Name(
                v.as_name().or(v.as_symbol()).expect("a key that was kept"),
            )),
        }
    }
}

/// Where a property's value lies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// A cell the shape names.
    Cell(u32),
    /// An entry of the object's own map, or of that of its elements.
    Entry(Ref<Map>, u32),
    /// An element of the list.
    Dense(u32),
    /// A cell of an environment, where an element of an `arguments` lies that is a parameter.
    Shared(Ref<Environment>, u32),
    /// The length of an array.
    Length,
    /// What the class computes: a unit of a text, or an element of a typed array.
    Computed,
}

/// ECMAScript §6.1.7.1 Property Attributes: an own property that was found. Of an accessor the value is its `Accessor`.
#[derive(Clone, Copy, Debug)]
pub struct Property {
    pub value: Value,
    pub attributes: u8,
    pub place: Place,
}

impl Property {
    /// §10.4.6.5 [[GetOwnProperty]] ( P ) of a module's export. Where the binding has no value yet, reading the property throws.
    pub fn of_export(
        interpreter: &Interpreter<'_>,
        mem: &mut Mem,
        name: Name,
        value: Value,
    ) -> Property {
        let place = Place::Computed;
        if value != Value::HOLE {
            let attributes = WRITABLE | ENUMERABLE;
            return Property {
                value,
                attributes,
                place,
            };
        }
        let get = interpreter.loose(mem, "early", Value::name(name.0));
        Property {
            value: Accessor::of(mem, get, Value::UNDEFINED),
            attributes: ACCESSOR | ENUMERABLE,
            place,
        }
    }

    pub fn is_accessor(&self) -> bool {
        self.attributes & ACCESSOR != 0
    }

    pub fn has(&self, attribute: u8) -> bool {
        self.attributes & attribute != 0
    }
}

/// ECMAScript §6.2.6 The Property Descriptor Specification Type.
#[derive(Clone, Copy, Debug, Default)]
pub struct Descriptor {
    pub value: Option<Value>,
    pub get: Option<Value>,
    pub set: Option<Value>,
    pub writable: Option<bool>,
    pub enumerable: Option<bool>,
    pub configurable: Option<bool>,
}

impl Descriptor {
    /// That of a data property with these attributes.
    pub fn data(value: Value, attributes: u8) -> Descriptor {
        Descriptor {
            value: Some(value),
            writable: Some(attributes & WRITABLE != 0),
            enumerable: Some(attributes & ENUMERABLE != 0),
            configurable: Some(attributes & CONFIGURABLE != 0),
            ..Descriptor::default()
        }
    }

    pub fn is_accessor(&self) -> bool {
        self.get.is_some() || self.set.is_some()
    }

    pub fn is_data(&self) -> bool {
        self.value.is_some() || self.writable.is_some()
    }
}

/// What reading a property came to.
#[derive(Clone, Copy, Debug)]
pub enum Got {
    Value(Value),
    /// The getter, to be called with the receiver as `this`.
    Getter(Value),
    /// The [[Get]] of this proxy goes on.
    Proxy(Ref<Object>),
    Absent,
    /// Whether a key that was unknown when it was written is this one is asked of the path first.
    Ask(Question),
}

/// What writing a property came to.
#[derive(Clone, Copy, Debug)]
pub enum Put {
    Done,
    /// ECMAScript §10.1.9.2 OrdinarySetWithOwnDescriptor returned false, which strict code throws for.
    Refused(Refusal),
    /// The setter, to be called with the receiver and the value.
    Setter(Value),
    Proxy(Ref<Object>),
    /// The length of an array is set to what is no length yet: its conversions come first.
    Length,
    /// An element of a typed array: the value is converted first.
    Element(Ref<Object>, Key),
    /// See `Got::Ask`.
    Ask(Question),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    ReadOnly,
    /// A new key of what is no object.
    NotMade,
    NoSetter,
    /// A new key of an object that takes none.
    Fixed,
    /// The same of a definition.
    Closed,
    /// A proxy's handler said no.
    ByProxy,
    /// A property that is not configurable is to become another.
    Redefined,
    /// ECMAScript §10.4.6.10 [[Set]] ( P, V, Receiver ): nobody writes what a module exports.
    OfModule,
    /// ECMAScript §10.4.5.3 [[DefineOwnProperty]] ( P, Desc ): a typed array has no such element.
    NoIndex,
    /// Web IDL §3.9.3 [[DefineOwnProperty]]: what the web keeps under an index or a name is to be an accessor.
    Named,
    /// It is written, and its interface has no setter.
    OfWeb,
    /// It is defined, and its interface has no setter.
    WebDefines,
}

impl Refusal {
    /// What `Reflect.set` and `Reflect.defineProperty` give. Of an object of the web Chrome 159 says that it was done, where
    /// Web IDL §3.9.3 returns false.
    pub fn says(self) -> bool {
        matches!(self, Refusal::Named | Refusal::OfWeb | Refusal::WebDefines)
    }
}

/// Keys past which an object that gets them by computed names keeps them in a map.
const KEYS_BY_SHAPE: u32 = 512;
/// The same of an object of the web: the global has a name for each interface, and then those of the page's scripts, which are read by
/// their sites as any other's.
const KEYS_OF_WEB: u32 = 4096;
/// How far past its end an array's list is filled with holes for a new element.
const GAP: u32 = 1024;

/// Whether a text of the length has a unit at `index`.
pub fn reaches(length: Value, index: u32) -> Question {
    Question::Compare(Compare::Greater, length, Value::number(index.into()))
}

pub fn text_index(store: &Store, mem: &Mem, text: Value, index: u32) -> bool {
    index < text::len(store, mem, text)
}

pub fn elements(mem: &Mem, r: Ref<Object>) -> Option<Ref<Elements>> {
    let object = mem.get(r);
    if object.is(Class::Array) {
        return Some(array_elements(object));
    }
    mem.get(object.more()?).elements.some()
}

/// The elements of an array.
#[inline(always)]
pub fn array_elements(array: &Object) -> Ref<Elements> {
    let own = array.own_cell(array::ELEMENTS);
    own.as_handle::<{ tag::STATE }, Elements>()
        .expect("an array names its elements")
}

/// An element of an `arguments` that is a parameter: where that lives, and the element's attributes.
#[derive(Clone, Copy)]
pub struct Shared {
    environment: Ref<Environment>,
    cell: u32,
    pub attributes: u8,
}

/// The attributes that an element lost stand below the number of the parameter's cell.
const LOST: u32 = PLAIN as u32 + 1;

/// Element `index` of an `arguments`, if that is a parameter.
pub fn shared(mem: &Mem, r: Ref<Object>, index: u32) -> Option<Shared> {
    let object = mem.get(r);
    if !object.is(Class::Arguments) || object.own_cell(1) == Value::HOLE {
        return None;
    }
    let cells = *mem.get(Row::at(object.own_cell(1))).cells;
    let cell = cells.get(mem, index).and_then(Value::as_int)? as u32;
    Some(Shared {
        environment: environment_of(object.own_cell(0)),
        cell: cell / LOST,
        attributes: PLAIN & !((cell % LOST) as u8),
    })
}

/// §10.4.4.2 [[DefineOwnProperty]] ( P, Desc ): the element stays the parameter with other attributes.
fn share_as(mem: &mut Mem, r: Ref<Object>, index: u32, cell: u32, attributes: u8) {
    let cells = *mem.get(Row::at(mem.get(r).own_cell(1))).cells;
    let lost = u32::from(PLAIN & !attributes);
    cells.set(mem, index, Value::int((cell * LOST + lost) as i32));
    mem.edit(r).raise(flag::SPECIAL_INDEX);
}

/// How many elements of an `arguments` may be parameters.
pub fn shared_end(mem: &Mem, r: Ref<Object>) -> u32 {
    let object = mem.get(r);
    if !object.is(Class::Arguments) || object.own_cell(1) == Value::HOLE {
        return 0;
    }
    mem.get(Row::at(object.own_cell(1))).cells.len()
}

/// Makes an element of an `arguments` the parameter in the environment's cell, if the call had it.
pub fn share(mem: &mut Mem, r: Ref<Object>, environment: Value, parameter: u16, cell: u32) {
    let index = u32::from(parameter);
    let of = elements(mem, r).expect("an `arguments` has elements");
    let list = *mem.get(of).list;
    if index >= list.len() {
        return;
    }
    list.set(mem, index, Value::HOLE);
    if mem.get(r).own_cell(1) == Value::HOLE {
        let cells = Row::value(Row::of(mem, List::default()));
        let object = mem.edit(r);
        object.set_own_cell(0, environment);
        object.set_own_cell(1, cells);
    }
    let cells = Row::at(mem.get(r).own_cell(1));
    while mem.get(cells).cells.len() < index {
        Row::push(mem, cells, Value::HOLE);
    }
    Row::push(mem, cells, Value::int((cell * LOST) as i32));
}

/// Makes an element that is a parameter one of the object's own, with the same value.
fn unshare(mem: &mut Mem, r: Ref<Object>, index: u32) {
    let of = shared(mem, r, index).expect("just found");
    let value = Environment::get(mem, of.environment, of.cell);
    let cells = *mem.get(Row::at(mem.get(r).own_cell(1))).cells;
    cells.set(mem, index, Value::HOLE);
    let of = elements(mem, r).expect("an `arguments` has elements");
    mem.get(of).list.set(mem, index, value);
}

pub fn attributes_of(beside: Value) -> u8 {
    beside.as_int().expect("an entry has its attributes") as u8
}

impl Interpreter<'_> {
    /// The function that reads an own property of an object of the host whose value is not there: see `Exotic::reads`.
    pub fn reads_own(&mut self, mem: &mut Mem, r: Ref<Object>, key: Key) -> Option<Value> {
        if !mem.get(r).class().is_exotic() {
            return None;
        }
        (self.store.tables.exotic.reads)(self, mem, r, key)
    }

    /// The key of a property that the page goes over, as a value of script: see [`spot::named`].
    pub fn name_in(&mut self, mem: &mut Mem, of: Value, key: Key) -> Value {
        let of = unknown::known(mem, of).unwrap_or(of);
        let r = of.as_object().filter(|r| {
            let class = mem.get(*r).class();
            matches!(class, Class::Ordinary | Class::Json)
        });
        let own = r.and_then(|r| self.own(mem, r, key));
        let value = own.filter(|own| !own.is_accessor()).map(|own| own.value);
        let named = value.and_then(|value| spot::named(self.store, mem, value, key));
        named.unwrap_or_else(|| key.value(mem))
    }

    /// ECMAScript §10.1.5.1 OrdinaryGetOwnProperty ( O, P ), and that of the exotic objects but a proxy's.
    pub fn own(&mut self, mem: &mut Mem, r: Ref<Object>, key: Key) -> Option<Property> {
        let object = mem.get(r);
        match object.class() {
            Class::Ordinary | Class::Json => {}
            Class::Array if key == Key::Name(Name::LENGTH) => {
                let elements = mem.get(array_elements(object));
                if elements.spot.some().is_some() {
                    Assumed::Json.mark(mem, self.path);
                }
                let elements = mem.get(array_elements(mem.get(r)));
                return Some(Property {
                    value: Value::number(f64::from(elements.length)),
                    attributes: if elements.fixed_length != 0 {
                        0
                    } else {
                        WRITABLE
                    },
                    place: Place::Length,
                });
            }
            Class::Text => {
                let (text, length) = (object.own_cell(0), object.own_cell(1));
                let own = match key {
                    Key::Name(Name::LENGTH) => Some((length, 0)),
                    Key::Index(index) => self
                        .unit_of(mem, text, length, index)
                        .map(|unit| (unit, ENUMERABLE)),
                    _ => None,
                };
                if let Some((value, attributes)) = own {
                    return Some(Property {
                        value,
                        attributes,
                        place: Place::Computed,
                    });
                }
            }
            Class::Platform | Class::NamedElement => {
                let own = self.store.tables.exotic.own;
                if let Some(found) = own(self, mem, r, key) {
                    return Some(found);
                }
            }
            Class::Namespace => {
                let name = match key {
                    Key::Index(index) => self.store.name(&index.to_string()),
                    Key::Name(name) => name,
                    Key::Open(_) => return None,
                };
                if !name.is_symbol() {
                    return self.exported(mem, r, name);
                }
            }
            Class::TypedArray => {
                if let Some(index) = typed_array::index(self.store, key) {
                    let value = typed_array::element(self.store, mem, r, index)?;
                    return Some(Property {
                        value,
                        attributes: PLAIN,
                        place: Place::Computed,
                    });
                }
            }
            Class::Proxy => unreachable!("a proxy's own properties are its handler's to say"),
            _ => {}
        }
        if mem.get(r).shape() == DICTIONARY
            && let Some(property) = self.own_open(mem, r, key)
        {
            return Some(property);
        }
        match key {
            Key::Index(index) => self.own_element(mem, r, index),
            Key::Name(name) => self.own_name(mem, r, name),
            Key::Open(_) => None,
        }
    }

    /// The map of an object's names where one of them is unknown.
    fn open_names(mem: &Mem, r: Ref<Object>) -> Option<Ref<Map>> {
        if mem.get(r).shape() != DICTIONARY {
            return None;
        }
        let map = names_of(mem, r);
        mem.get(map).has_unknown_key().then_some(map)
    }

    /// Whether an unknown name of an object is this key, or the first of them that the path was not asked about.
    ///
    /// Residual: a key whose operation asks nothing first is taken for none of them, and the path says that it assumed so. The diff that
    /// lets each such operation ask leaves the mark out; until then a page that defines a member over an unknown one shows it.
    fn open_name(&self, mem: &Mem, r: Ref<Object>, key: Key) -> Option<Result<Property, Question>> {
        let map = Interpreter::open_names(mem, r)?;
        let of = match key {
            Key::Index(index) => Value::name(self.store.name(&index.to_string()).0),
            Key::Name(name) if name.is_symbol() => return None,
            key => key.kept(),
        };
        let entries =
            || (0..mem.get(map).end()).filter_map(|i| Some((i, Map::entry(mem, map, i)?)));
        let found = |(position, entry): (u32, Entry)| Property {
            value: entry.value,
            attributes: attributes_of(entry.beside),
            place: Place::Entry(map, position),
        };
        // It is looked for as it is first, since each of the others may have been asked about many.
        if as_unknown(of).is_some()
            && let Some(it) = entries().find(|(_, entry)| entry.key == of)
        {
            return Some(Ok(found(it)));
        }
        let mut asks = None;
        for (position, entry) in entries().filter(|(_, entry)| as_unknown(entry.key).is_some()) {
            let is_it = Question::Compare(Compare::StrictEqual, entry.key, of);
            match unknown::fixed(self.store, mem, is_it) {
                Some(true) => return Some(Ok(found((position, entry)))),
                Some(false) => {}
                None => asks = asks.or(Some(is_it)),
            }
        }
        asks.map(Err)
    }

    fn own_open(&self, mem: &mut Mem, r: Ref<Object>, key: Key) -> Option<Property> {
        match self.open_name(mem, r, key)? {
            Ok(property) => Some(property),
            Err(_) => {
                Assumed::Write.mark(mem, self.path);
                None
            }
        }
    }

    /// ECMAScript §10.4.3.5 StringGetOwnProperty ( S, P ) of the text of an object and its length.
    fn unit_of(&self, mem: &mut Mem, text: Value, length: Value, index: u32) -> Option<Value> {
        let store = self.store;
        let Some(is_there) = unknown::fixed(store, mem, reaches(length, index)) else {
            Assumed::Object.mark(mem, self.path);
            let by_example = text_index(store, mem, text, index);
            return by_example.then(|| text::unit_text(store, mem, text, index));
        };
        if !is_there {
            return None;
        }
        let of = unknown::whole(store, mem, text);
        if let Some(of) = unknown::known(mem, of) {
            return Some(text::unit_text(store, mem, of, index));
        }
        let places = [index, index + 1].map(|at| Value::number(at.into()));
        Some(measure::cut(store, mem, of, places, Negative::Zero))
    }

    /// What the path is asked before the object says whether it has a property of this key.
    #[inline]
    pub fn asks_name(&self, mem: &Mem, r: Ref<Object>, key: Key) -> Option<Question> {
        let object = mem.get(r);
        if object.shape() != DICTIONARY && !object.is(Class::Text) {
            return None;
        }
        self.asks_open(mem, r, key)
    }

    fn asks_open(&self, mem: &Mem, r: Ref<Object>, key: Key) -> Option<Question> {
        if let (Key::Index(index), Class::Text) = (key, mem.get(r).class()) {
            let question = reaches(mem.get(r).own_cell(1), index);
            return unknown::fixed(self.store, mem, question)
                .is_none()
                .then_some(question);
        }
        self.open_name(mem, r, key)?.err()
    }

    fn own_element(&self, mem: &Mem, r: Ref<Object>, index: u32) -> Option<Property> {
        if let Some(of) = shared(mem, r, index) {
            return Some(Property {
                value: Environment::get(mem, of.environment, of.cell),
                attributes: of.attributes,
                place: Place::Shared(of.environment, of.cell),
            });
        }
        let of = mem.get(elements(mem, r)?);
        if let Some(map) = of.sparse.some() {
            let key = Key::Index(index).kept();
            let position = Map::find(self.store, mem, map, key)?;
            let entry = Map::entry(mem, map, position)?;
            return Some(Property {
                value: entry.value,
                attributes: attributes_of(entry.beside),
                place: Place::Entry(map, position),
            });
        }
        let value = of.list.get(mem, index).filter(|v| *v != Value::HOLE)?;
        Some(Property {
            value,
            attributes: PLAIN & !of.lost,
            place: Place::Dense(index),
        })
    }

    pub fn own_name(&mut self, mem: &mut Mem, r: Ref<Object>, name: Name) -> Option<Property> {
        let shape = mem.get(r).shape();
        if shape == DICTIONARY {
            let map = names_of(mem, r);
            let position = Map::find(self.store, mem, map, Value::name(name.0))?;
            let entry = Map::entry(mem, map, position)?;
            return Some(Property {
                value: entry.value,
                attributes: attributes_of(entry.beside),
                place: Place::Entry(map, position),
            });
        }
        let (cell, attributes) = self.ways.own(self.store, shape, name)?;
        let mut value = Object::cell(mem, r, cell);
        if value == Value::HOLE {
            value = self.fill(mem, r, cell);
        }
        Some(Property {
            value,
            attributes,
            place: Place::Cell(cell),
        })
    }

    /// The value of a cell the engine fills when it is first asked for: ECMAScript §10.2.9 SetFunctionName, §10.2.10
    /// SetFunctionLength and §10.2.5 MakeConstructor, whose results the function's text or the table of natives says.
    #[cold]
    pub fn fill(&self, mem: &mut Mem, r: Ref<Object>, index: u32) -> Value {
        let object = mem.get(r);
        let number = object.own_cell(function::CODE).as_int();
        let number = number.expect("a function has its number") as u32;
        // A built-in has a cell more of its own.
        let index_of = index - u32::from(object.is(Class::Native));
        let value = if index_of == function::NAME {
            self.first_name(mem, r)
        } else if object.is(Class::Native) {
            let native = self.store.tables.native(number);
            match index_of {
                function::LENGTH => Value::int(i32::from(native.length)),
                _ => panic!("a hole in the cell {index} of a built-in function"),
            }
        } else {
            assert!(
                object.is(Class::Function),
                "only a function has cells that are filled when they are asked for"
            );
            // Its text says all three, so its code need not be made for them.
            let (source, number) = self.store.source_of(number);
            let function = &source.tree.functions[number as usize];
            match index {
                function::LENGTH => Value::number(f64::from(function.length)),
                function::PROTOTYPE => {
                    let above = match (function.generator, function.is_async) {
                        (false, _) => Intrinsic::ObjectPrototype,
                        (true, false) => Intrinsic::GeneratorPrototype,
                        (true, true) => Intrinsic::AsyncGeneratorPrototype,
                    };
                    let constructs = function.kind != FunctionKind::Method && !function.generator;
                    // Whoever asks first may be of another realm.
                    let realm = self.realm_of(mem, mem.get(r)).expect("a function has one");
                    let above = Realm::get(mem, realm, above);
                    let shape = self.roots[if constructs { 3 } else { 0 }];
                    let (prototype, new) = Object::make(mem, Class::Ordinary, shape, above, 4);
                    if constructs {
                        new.set_own_cell(0, Value::object(r));
                    }
                    Value::object(prototype)
                }
                _ => panic!("a hole in the cell {index} of a function"),
            }
        };
        Object::set_cell(mem, r, index, value);
        value
    }

    /// ECMAScript §10.1.8.1 OrdinaryGet ( O, P, Receiver ) up to what has to be called.
    pub fn get(&mut self, mem: &mut Mem, from: Ref<Object>, key: Key) -> Got {
        if let Some(value) = self.own_quickly(mem, from, key) {
            return Got::Value(value);
        }
        if let Key::Name(name) = key
            && let Some(got) = self.ways.find(self.store, mem, from, name)
        {
            return got;
        }
        let (mut at, mut climbs) = (from, 0);
        loop {
            let object = mem.get(at);
            if object.is(Class::Proxy) {
                return Got::Proxy(at);
            }
            let ends =
                object.is(Class::TypedArray) && typed_array::index(self.store, key).is_some();
            let above = object.prototype;
            if object.class().is_exotic()
                && let Some(getter) = (self.store.tables.exotic.reads)(self, mem, at, key)
            {
                return Got::Getter(getter);
            }
            if let Some(question) = self.asks_name(mem, at, key) {
                return Got::Ask(question);
            }
            if let Some(property) = self.own(mem, at, key) {
                if let (Key::Name(name), Place::Cell(cell) | Place::Entry(_, cell)) =
                    (key, property.place)
                {
                    let found = Some((cell, property.is_accessor()));
                    self.ways.note(mem, (from, name), climbs, found);
                }
                return got(mem, property);
            }
            // §10.4.5.4: a numeric key of a typed array is asked of nobody else.
            match above.some().filter(|_| !ends) {
                Some(above) => at = above,
                None => {
                    if let Key::Name(name) = key {
                        self.ways.note(mem, (from, name), climbs, None);
                    }
                    return Got::Absent;
                }
            }
            climbs += 1;
        }
    }

    /// The value of an element or of the length of an object that has them in a row, where nothing else may answer for it.
    #[inline]
    fn own_quickly(&self, mem: &mut Mem, r: Ref<Object>, key: Key) -> Option<Value> {
        let object = mem.get(r);
        // A name that the path does not know may be this one.
        if object.shape() == DICTIONARY {
            return None;
        }
        match (object.class(), key) {
            (Class::Array, Key::Index(index)) => {
                let list = *mem.get(array_elements(object)).list;
                list.get(mem, index).filter(|v| *v != Value::HOLE)
            }
            (Class::Array, Key::Name(Name::LENGTH)) => {
                let elements = mem.get(array_elements(object));
                let length = Value::number(f64::from(elements.length));
                elements.spot.is_none().then_some(length)
            }
            (Class::Arguments, Key::Index(index)) => {
                let own = self.own_element(mem, r, index)?;
                (!own.is_accessor()).then_some(own.value)
            }
            (Class::TypedArray, Key::Index(index)) => {
                typed_array::element(self.store, mem, r, index.into())
            }
            _ => None,
        }
    }

    /// ECMAScript §7.3.2 Get ( O, P ), or none where code of the page would run, the path would be asked or a text from outside may say another.
    pub fn read_now(&mut self, mem: &mut Mem, r: Ref<Object>, key: Key) -> Option<Value> {
        if key == Key::Name(Name::LENGTH) && spot::is_open(mem, r) {
            return None;
        }
        match self.get(mem, r, key) {
            Got::Value(v) => Some(v),
            Got::Absent if spot::opens(self, mem, r, key) => None,
            Got::Absent => (!Spot::may_have(mem, r, key)).then_some(Value::UNDEFINED),
            Got::Getter(_) | Got::Proxy(_) | Got::Ask(_) => None,
        }
    }

    /// ECMAScript §7.3.2 Get ( O, P ) of an object whose getters and proxies do not matter: the engine's own reading.
    pub fn get_now(&mut self, mem: &mut Mem, r: Ref<Object>, key: Key) -> Value {
        match self.get(mem, r, key) {
            Got::Value(v) => v,
            _ => Value::UNDEFINED,
        }
    }

    /// The object whose properties a value that is no object has: ECMAScript §7.1.18 ToObject ( argument ), without the
    /// object. None for undefined and null.
    pub fn prototype_of_primitive(&self, mem: &Mem, v: Value) -> Option<Ref<Object>> {
        let of = match operate::kind(v) {
            Kind::Undefined | Kind::Null => return None,
            Kind::Boolean(_) => Intrinsic::BooleanPrototype,
            Kind::Number(_) => Intrinsic::NumberPrototype,
            Kind::Text(_) => Intrinsic::TextPrototype,
            Kind::Symbol(_) => Intrinsic::SymbolPrototype,
            Kind::BigInt(_) => Intrinsic::BigIntPrototype,
            Kind::Object(r) => return mem.get(r).prototype.some(),
            Kind::Unknown(_) => return None,
        };
        Some(self.intrinsic(mem, of))
    }

    /// ECMAScript §7.3.3 GetV ( V, P ) of a value that is no object and has properties.
    pub fn get_of(&mut self, mem: &mut Mem, v: Value, key: Key) -> Got {
        if let Some(r) = v.as_object() {
            return self.get(mem, r, key);
        }
        if text::is_text(v) {
            match key {
                Key::Name(Name::LENGTH) => {
                    return Got::Value(Value::number(f64::from(text::len(self.store, mem, v))));
                }
                Key::Index(index) if text_index(self.store, mem, v, index) => {
                    return Got::Value(text::unit_text(self.store, mem, v, index));
                }
                _ => {}
            }
        }
        let prototype = self
            .prototype_of_primitive(mem, v)
            .expect("undefined and null have no properties");
        self.get(mem, prototype, key)
    }

    /// ECMAScript §10.1.9.2 OrdinarySetWithOwnDescriptor ( O, P, V, Receiver, ownDesc ) up to what has to be called.
    pub fn put(
        &mut self,
        mem: &mut Mem,
        into: Ref<Object>,
        key: Key,
        value: Value,
        receiver: Value,
    ) -> Put {
        // Web IDL §3.9.2 [[Set]]: the named property setter, where the receiver is the object itself.
        if mem.get(into).class().is_exotic()
            && receiver == Value::object(into)
            && let Some(setter) = (self.store.tables.exotic.writes)(self, mem, into, key)
        {
            return Put::Setter(setter);
        }
        let mut at = into;
        let found = loop {
            let object = mem.get(at);
            if object.is(Class::Proxy) {
                return Put::Proxy(at);
            }
            // §10.4.6.10 [[Set]] ( P, V, Receiver ).
            if object.is(Class::Namespace) {
                return Put::Refused(Refusal::OfModule);
            }
            let above = object.prototype;
            if object.is(Class::TypedArray)
                && let Some(index) = typed_array::index(self.store, key)
            {
                // §10.4.5.5 [[Set]] ( P, V, Receiver ).
                if Value::object(at) == receiver {
                    return Put::Element(at, key);
                }
                if typed_array::element(self.store, mem, at, index).is_none() {
                    return Put::Done;
                }
            }
            if let Some(question) = self.asks_name(mem, at, key) {
                return Put::Ask(question);
            }
            if let Some(property) = self.own(mem, at, key) {
                break Some((at, property));
            }
            match above.some() {
                Some(above) => at = above,
                None => break None,
            }
        };
        if let Some((holder, property)) = found {
            if property.is_accessor() {
                let setter = mem.get(Accessor::at(property.value)).set;
                return if setter == Value::UNDEFINED {
                    Put::Refused(Refusal::NoSetter)
                } else {
                    Put::Setter(setter)
                };
            }
            let is_of_web =
                property.place == Place::Computed && mem.get(holder).class().is_exotic();
            if is_of_web && (Value::object(holder) == receiver || !property.has(WRITABLE)) {
                return Put::Refused(Refusal::OfWeb);
            }
            if !property.has(WRITABLE) {
                return Put::Refused(Refusal::ReadOnly);
            }
            if Value::object(holder) == receiver {
                return self.write(mem, holder, property.place, value);
            }
        }
        let Some(r) = receiver.as_object() else {
            return Put::Refused(Refusal::NotMade);
        };
        if r != into || found.is_some() {
            let to = mem.get(r);
            if to.is(Class::Proxy) || to.is(Class::Namespace) {
                return Put::Proxy(r);
            }
            if to.is(Class::TypedArray)
                && let Some(index) = typed_array::index(self.store, key)
            {
                // §10.4.5.3 [[DefineOwnProperty]] ( P, Desc ) refuses an element that is not there.
                return match typed_array::element(self.store, mem, r, index) {
                    Some(_) => Put::Element(r, key),
                    None => Put::Refused(Refusal::Redefined),
                };
            }
            if let Some(own) = self.own(mem, r, key) {
                if own.is_accessor() || !own.has(WRITABLE) {
                    return Put::Refused(Refusal::ReadOnly);
                }
                return self.write(mem, r, own.place, value);
            }
        }
        if self.keeps_own(mem, r, key) {
            return Put::Refused(Refusal::OfWeb);
        }
        self.add(mem, r, key, value, PLAIN)
    }

    /// Whether the web alone says what is under a key of an object of it, there or not.
    fn keeps_own(&mut self, mem: &mut Mem, r: Ref<Object>, key: Key) -> bool {
        mem.get(r).class().is_exotic() && (self.store.tables.exotic.keeps)(self, mem, r, key)
    }

    /// Writes the value of a data property where it lies.
    pub fn write(&mut self, mem: &mut Mem, r: Ref<Object>, place: Place, value: Value) -> Put {
        match place {
            Place::Cell(cell) => Object::set_cell(mem, r, cell, value),
            Place::Entry(map, position) => {
                let beside = Map::entry(mem, map, position).expect("just found").beside;
                Map::set(mem, map, position, value, beside);
            }
            Place::Dense(index) => {
                let elements = elements(mem, r).expect("just found");
                mem.get(elements).list.set(mem, index, value);
            }
            Place::Shared(environment, cell) => Environment::set(mem, environment, cell, value),
            Place::Length => {
                let Some(length) = value.as_number() else {
                    return Put::Length;
                };
                if f64::from(length as u32) != length {
                    return Put::Length;
                }
                if !self.set_length(mem, r, length as u32) {
                    return Put::Refused(Refusal::ReadOnly);
                }
            }
            Place::Computed => unreachable!("what a class computes is written by its class"),
        }
        Put::Done
    }

    /// Adds an own property that the object does not have: ECMAScript §10.1.6.3 ValidateAndApplyPropertyDescriptor, step
    /// 2, and §10.4.2.1 [[DefineOwnProperty]] of an array.
    pub fn add(
        &mut self,
        mem: &mut Mem,
        r: Ref<Object>,
        key: Key,
        value: Value,
        attributes: u8,
    ) -> Put {
        if mem.get(r).has(flag::FIXED) {
            return Put::Refused(Refusal::Fixed);
        }
        match key {
            Key::Name(name) => self.add_name(mem, r, name, value, attributes),
            Key::Open(_) => {
                self.to_dictionary(mem, r);
                let (map, beside) = (names_of(mem, r), Value::int(i32::from(attributes)));
                Map::add(self.store, mem, map, key.kept(), value, beside);
            }
            Key::Index(index) => {
                if attributes != PLAIN {
                    mem.edit(r).raise(flag::SPECIAL_INDEX);
                }
                let of = elements_for(mem, r);
                if mem.get(r).is(Class::Array)
                    && index >= mem.get(of).length
                    && mem.get(of).fixed_length != 0
                {
                    return Put::Refused(Refusal::ReadOnly);
                }
                self.add_element(mem, of, index, value, attributes);
            }
        }
        Put::Done
    }

    pub fn add_name(
        &mut self,
        mem: &mut Mem,
        r: Ref<Object>,
        name: Name,
        value: Value,
        attributes: u8,
    ) {
        let shape = mem.get(r).shape();
        let most = match mem.get(r).is(Class::Platform) {
            true => KEYS_OF_WEB,
            false => KEYS_BY_SHAPE,
        };
        if shape != DICTIONARY && self.store.shape(shape).keys < most {
            let grown = self.store.grown(shape, name, attributes);
            Object::set_shape(self.store, mem, r, grown);
            let cell = self.store.shape(grown).cells - 1;
            return Object::set_cell(mem, r, cell, value);
        }
        self.to_dictionary(mem, r);
        let restricts = attributes & ACCESSOR != 0 || attributes & WRITABLE == 0;
        if restricts && name != Name::PROTO {
            mem.edit(r).raise(flag::SPECIAL);
        }
        let map = names_of(mem, r);
        let beside = Value::int(i32::from(attributes));
        Map::add(self.store, mem, map, Value::name(name.0), value, beside);
    }

    /// Takes these names from an object of the engine's own making, which keeps a shape: a page's global object is read by its sites, and
    /// `delete` would move its keys into a map.
    pub fn take_names(&mut self, mem: &mut Mem, r: Ref<Object>, is_taken: impl Fn(Name) -> bool) {
        let shape = mem.get(r).shape();
        assert!(shape != DICTIONARY, "its keys lie in a map");
        let mut keys: Vec<_> = self.store.keys(shape).collect();
        keys.reverse();
        let Some(first) = keys.iter().position(|(name, ..)| is_taken(*name)) else {
            return;
        };
        let moved = keys.split_off(first);
        let mut to = shape;
        for _ in &moved {
            to = self
                .store
                .shape(to)
                .before
                .expect("as many as there are keys");
        }
        let values: Vec<_> = moved
            .iter()
            .map(|(_, cell, _)| {
                let value = Object::cell(mem, r, *cell);
                Object::set_cell(mem, r, *cell, Value::HOLE);
                value
            })
            .collect();
        for ((name, _, attributes), value) in moved.into_iter().zip(values) {
            if !is_taken(name) {
                to = self.store.grown(to, name, attributes);
                Object::set_cell(mem, r, self.store.shape(to).cells - 1, value);
            }
        }
        Object::set_shape(self.store, mem, r, to);
    }

    /// Moves the properties the shape names into a map of the object's own.
    pub fn to_dictionary(&mut self, mem: &mut Mem, r: Ref<Object>) {
        let shape = mem.get(r).shape();
        if shape == DICTIONARY {
            return;
        }
        let mut keys: Vec<_> = self.store.keys(shape).collect();
        keys.reverse();
        let map = Map::new(mem);
        for (name, cell, attributes) in keys {
            // A function's own three may not have been asked for yet: a map has no holes for them.
            let mut value = Object::cell(mem, r, cell);
            if value == Value::HOLE {
                value = self.fill(mem, r, cell);
            }
            let beside = Value::int(i32::from(attributes));
            Map::add(self.store, mem, map, Value::name(name.0), value, beside);
        }
        Object::empty(mem, r);
        let more = Object::make_more(mem, r);
        mem.edit(more).names = map;
        Object::set_shape(self.store, mem, r, DICTIONARY);
    }

    fn add_element(
        &mut self,
        mem: &mut Mem,
        of: Ref<Elements>,
        index: u32,
        value: Value,
        attributes: u8,
    ) {
        let elements = mem.get(of);
        let (len, sparse) = (elements.list.len(), elements.sparse.some());
        let room = len.saturating_add(GAP);
        if sparse.is_none() && attributes == PLAIN && index < room {
            let mut list = std::mem::take(&mut mem.edit(of).list);
            match index.cmp(&len) {
                Ordering::Less => list.set(mem, index, value),
                _ => {
                    let holes = (len..index).map(|_| Value::HOLE);
                    list = list.extend(mem, holes.chain([value]));
                }
            }
            let elements = mem.edit(of);
            elements.list = list;
            elements.length = elements.length.max(index + 1);
            return;
        }
        let map = self.sparse_of(mem, of);
        let key = Key::Index(index).kept();
        let beside = Value::int(i32::from(attributes));
        Map::add(self.store, mem, map, key, value, beside);
        let elements = mem.edit(of);
        elements.length = elements.length.max(index + 1);
    }

    /// Moves the elements into a map, where each has attributes of its own.
    fn sparse_of(&mut self, mem: &mut Mem, of: Ref<Elements>) -> Ref<Map> {
        let elements = mem.get(of);
        if let Some(map) = elements.sparse.some() {
            return map;
        }
        let (list, attributes) = (*elements.list, PLAIN & !elements.lost);
        let map = Map::new(mem);
        for index in 0..list.len() {
            let value = list.get(mem, index).unwrap_or_default();
            if value != Value::HOLE {
                let beside = Value::int(i32::from(attributes));
                let key = Key::Index(index).kept();
                Map::add(self.store, mem, map, key, value, beside);
            }
        }
        let elements = mem.edit(of);
        elements.sparse = map;
        elements.list = List::default();
        map
    }

    /// ECMAScript §10.4.2.4 ArraySetLength ( A, Desc ), steps 6 to 17: whether every element past it could go.
    pub fn set_length(&mut self, mem: &mut Mem, r: Ref<Object>, length: u32) -> bool {
        let of = array_elements(mem.get(r));
        let elements = mem.get(of);
        if length == elements.length {
            return true;
        }
        if elements.fixed_length != 0 {
            return false;
        }
        let (list, lost, sparse) = (*elements.list, elements.lost, elements.sparse.some());
        let mut end = length;
        if let Some(map) = sparse {
            // Residual: this looks at every element of a sparse array in one step. The diff that makes a machine of it lets
            // it rest; until then cutting one of a million elements takes one step.
            let mut past: Vec<(u32, u32, u8)> = (0..mem.get(map).end())
                .filter_map(|position| {
                    let entry = Map::entry(mem, map, position)?;
                    let Key::Index(index) = Key::from_kept(entry.key) else {
                        unreachable!("elements have indices")
                    };
                    (index >= length).then(|| (index, position, attributes_of(entry.beside)))
                })
                .collect();
            past.sort_unstable();
            while let Some((index, position, attributes)) = past.pop() {
                if attributes & CONFIGURABLE == 0 {
                    end = index + 1;
                    break;
                }
                Map::remove(self.store, mem, map, position);
            }
        } else if length < list.len() {
            if lost & CONFIGURABLE != 0 {
                let kept = (length..list.len()).rev();
                let mut kept = kept.filter(|i| list.get(mem, *i) != Some(Value::HOLE));
                end = kept.next().map_or(length, |last| last + 1);
            }
            if end < list.len() {
                let cut = std::mem::take(&mut mem.edit(of).list).cut(mem, end);
                mem.edit(of).list = cut;
            }
        }
        mem.edit(of).length = end;
        end == length
    }

    /// ECMAScript §10.1.6.3 ValidateAndApplyPropertyDescriptor ( O, P, extensible, Desc, current ), with §10.4.2.1 and
    /// §10.4.5.3 for arrays and typed arrays.
    pub fn define(&mut self, mem: &mut Mem, r: Ref<Object>, key: Key, to: &Descriptor) -> Put {
        if mem.get(r).is(Class::TypedArray)
            && let Some(index) = typed_array::index(self.store, key)
        {
            let differs = to.is_accessor()
                || to.configurable == Some(false)
                || to.enumerable == Some(false)
                || to.writable == Some(false);
            let absent = typed_array::element(self.store, mem, r, index).is_none();
            return if absent {
                Put::Refused(Refusal::NoIndex)
            } else if differs {
                Put::Refused(Refusal::Redefined)
            } else if to.value.is_some() {
                Put::Element(r, key)
            } else {
                Put::Done
            };
        }
        // Web IDL §3.9.3 [[DefineOwnProperty]].
        if mem.get(r).class().is_exotic()
            && let Some(setter) = (self.store.tables.exotic.writes)(self, mem, r, key)
        {
            return if to.is_accessor() {
                Put::Refused(Refusal::Named)
            } else {
                Put::Setter(setter)
            };
        }
        if self.keeps_own(mem, r, key) {
            let is_accessor = to.is_accessor() && matches!(key, Key::Index(_));
            return Put::Refused(if is_accessor {
                Refusal::Named
            } else {
                Refusal::WebDefines
            });
        }
        // §10.4.6.7 [[DefineOwnProperty]] ( P, Desc ).
        if mem.get(r).is(Class::Namespace)
            && let Some(old) = self
                .own(mem, r, key)
                .filter(|old| old.place == Place::Computed)
        {
            let differs = to.is_accessor()
                || to.configurable == Some(true)
                || to.enumerable == Some(false)
                || to.writable == Some(false)
                || to
                    .value
                    .is_some_and(|v| !operate::same_value(self.store, mem, v, old.value));
            return if differs {
                Put::Refused(Refusal::Redefined)
            } else {
                Put::Done
            };
        }
        let flag = |given: Option<bool>, attribute| {
            if given == Some(true) { attribute } else { 0 }
        };
        let Some(old) = self.own(mem, r, key) else {
            let shared = flag(to.enumerable, ENUMERABLE) | flag(to.configurable, CONFIGURABLE);
            let (value, attributes) = if to.is_accessor() {
                let undefined = Value::UNDEFINED;
                let (get, set) = (to.get.unwrap_or(undefined), to.set.unwrap_or(undefined));
                (Accessor::of(mem, get, set), shared | ACCESSOR)
            } else {
                let value = to.value.unwrap_or(Value::UNDEFINED);
                (value, shared | flag(to.writable, WRITABLE))
            };
            return match self.add(mem, r, key, value, attributes) {
                Put::Refused(Refusal::Fixed) => {
                    let export = mem.get(r).is(Class::Namespace)
                        && !matches!(key, Key::Name(name) if name.is_symbol());
                    Put::Refused(if export {
                        Refusal::Redefined
                    } else {
                        Refusal::Closed
                    })
                }
                put => put,
            };
        };
        let refused = Put::Refused(Refusal::Redefined);
        if !old.has(CONFIGURABLE) {
            let changes =
                |given: Option<bool>, attribute| given.is_some_and(|g| g != old.has(attribute));
            if to.configurable == Some(true) || changes(to.enumerable, ENUMERABLE) {
                return refused;
            }
            if old.is_accessor() {
                let accessor = mem.get(Accessor::at(old.value));
                let same = |given: Option<Value>, is| given.is_none_or(|given| given == is);
                if to.is_data() || !same(to.get, accessor.get) || !same(to.set, accessor.set) {
                    return refused;
                }
            } else if to.is_accessor() {
                return refused;
            } else if !old.has(WRITABLE) {
                if to.writable == Some(true) {
                    return refused;
                }
                if let Some(value) = to.value
                    && !operate::same_value(self.store, mem, value, old.value)
                {
                    return refused;
                }
            }
        }
        let keep = |given: Option<bool>, attribute| match given {
            Some(given) => {
                if given {
                    attribute
                } else {
                    0
                }
            }
            None => old.attributes & attribute,
        };
        let shared = keep(to.enumerable, ENUMERABLE) | keep(to.configurable, CONFIGURABLE);
        let (value, attributes) = if to.is_accessor() || old.is_accessor() && !to.is_data() {
            let (get, set) = if old.is_accessor() {
                let accessor = mem.get(Accessor::at(old.value));
                (accessor.get, accessor.set)
            } else {
                (Value::UNDEFINED, Value::UNDEFINED)
            };
            let (get, set) = (to.get.unwrap_or(get), to.set.unwrap_or(set));
            (Accessor::of(mem, get, set), shared | ACCESSOR)
        } else if old.is_accessor() {
            let value = to.value.unwrap_or(Value::UNDEFINED);
            (value, shared | flag(to.writable, WRITABLE))
        } else {
            let value = to.value.unwrap_or(old.value);
            (value, shared | keep(to.writable, WRITABLE))
        };
        if old.place == Place::Length {
            if to.value.is_some() {
                // The conversions of the value come before anything is looked at, so it is a length by now.
                let length = value.as_number().expect("a length") as u32;
                let whole = self.set_length(mem, r, length);
                self.fix_length(mem, r, attributes);
                return if whole { Put::Done } else { refused };
            }
            self.fix_length(mem, r, attributes);
            return Put::Done;
        }
        if attributes != old.attributes {
            let mut place = old.place;
            if let (Place::Shared(environment, cell), Key::Index(index)) = (place, key) {
                if !to.is_accessor() {
                    Environment::set(mem, environment, cell, value);
                    if attributes & WRITABLE != 0 {
                        share_as(mem, r, index, cell, attributes);
                        return Put::Done;
                    }
                }
                unshare(mem, r, index);
                place = Place::Dense(index);
            }
            self.change(mem, r, key, place, attributes);
        }
        let place = self.own(mem, r, key).expect("it stands").place;
        self.write(mem, r, place, value)
    }

    fn fix_length(&mut self, mem: &mut Mem, r: Ref<Object>, attributes: u8) {
        if attributes & WRITABLE == 0 {
            let of = array_elements(mem.get(r));
            mem.edit(of).fixed_length = 1;
            mem.edit(r).raise(flag::SPECIAL);
        }
    }

    /// Gives an own property other attributes.
    fn change(&mut self, mem: &mut Mem, r: Ref<Object>, key: Key, place: Place, attributes: u8) {
        let beside = Value::int(i32::from(attributes));
        match (place, key) {
            (Place::Cell(_), Key::Name(name)) => {
                let shape = mem.get(r).shape();
                let to = |of: Name, was: u8| if of == name { attributes } else { was };
                let shape = self.store.changed(shape, to);
                Object::set_shape(self.store, mem, r, shape);
            }
            (Place::Entry(map, position), _) => {
                let value = Map::entry(mem, map, position).expect("just found").value;
                Map::set(mem, map, position, value, beside);
                mem.edit(r).raise(flag::SPECIAL | flag::SPECIAL_INDEX);
            }
            (Place::Dense(_), Key::Index(index)) => {
                let of = elements(mem, r).expect("just found");
                let map = self.sparse_of(mem, of);
                let position = Map::find(self.store, mem, map, Key::Index(index).kept());
                let position = position.expect("it was in the list");
                let value = Map::entry(mem, map, position).expect("just found").value;
                Map::set(mem, map, position, value, beside);
                mem.edit(r).raise(flag::SPECIAL_INDEX);
            }
            _ => unreachable!("{place:?} has the attributes its class gives it"),
        }
    }

    /// ECMAScript §7.3.5 CreateDataProperty and the like for an object of the engine's own making: adds or overwrites.
    pub fn define_own(
        &mut self,
        mem: &mut Mem,
        r: Ref<Object>,
        key: Key,
        value: Value,
        attributes: u8,
    ) {
        let to = Descriptor::data(value, attributes);
        let put = self.define(mem, r, key, &to);
        debug_assert!(
            matches!(put, Put::Done),
            "an own object refused a key: {put:?}"
        );
    }

    /// ECMAScript §10.1.10.1 OrdinaryDelete ( O, P ).
    pub fn delete(&mut self, mem: &mut Mem, r: Ref<Object>, key: Key) -> bool {
        if let Key::Index(index) = key
            && shared(mem, r, index).is_some_and(|of| of.attributes & CONFIGURABLE != 0)
        {
            unshare(mem, r, index);
        }
        let Some(old) = self.own(mem, r, key) else {
            return true;
        };
        Spot::forget(self.store, mem, r, key);
        if old.place == Place::Computed && mem.get(r).class().is_exotic() {
            return (self.store.tables.exotic.deletes)(self, mem, r, key);
        }
        if !old.has(CONFIGURABLE) || matches!(old.place, Place::Length | Place::Computed) {
            return false;
        }
        match (old.place, key) {
            (Place::Cell(cell), Key::Name(name)) => {
                let shape = mem.get(r).shape();
                let last = self.store.shape(shape);
                if last.name == name && !mem.get(r).is(Class::Function) {
                    let before = last.before.expect("a key has a shape before it");
                    Object::set_cell(mem, r, cell, Value::HOLE);
                    Object::set_shape(self.store, mem, r, before);
                } else {
                    self.to_dictionary(mem, r);
                    return self.delete_entry(mem, names_of(mem, r), Value::name(name.0));
                }
            }
            (Place::Entry(map, position), _) => Map::remove(self.store, mem, map, position),
            (Place::Dense(index), _) => {
                let of = elements(mem, r).expect("just found");
                let list = *mem.get(of).list;
                if index + 1 == list.len() {
                    let cut = std::mem::take(&mut mem.edit(of).list).cut(mem, index);
                    mem.edit(of).list = cut;
                } else {
                    list.set(mem, index, Value::HOLE);
                }
            }
            (place, key) => unreachable!("{key:?} does not lie at {place:?}"),
        }
        true
    }

    fn delete_entry(&mut self, mem: &mut Mem, map: Ref<Map>, key: Value) -> bool {
        let position = Map::find(self.store, mem, map, map::key(key));
        Map::remove(self.store, mem, map, position.expect("it was a key"));
        true
    }

    /// ECMAScript §7.3.14 SetIntegrityLevel ( O, level ) of an object that is no proxy: no key is added any more, none is
    /// configured and, with `frozen`, no value is written.
    pub fn restrict(&mut self, mem: &mut Mem, r: Ref<Object>, frozen: bool) {
        let without = |attributes: u8| {
            let write = if frozen && attributes & ACCESSOR == 0 {
                WRITABLE
            } else {
                0
            };
            attributes & !(CONFIGURABLE | write)
        };
        for index in 0..shared_end(mem, r) {
            let Some(of) = shared(mem, r, index) else {
                continue;
            };
            let attributes = without(of.attributes);
            if frozen {
                unshare(mem, r, index);
                self.change(mem, r, Key::Index(index), Place::Dense(index), attributes);
            } else {
                share_as(mem, r, index, of.cell, attributes);
            }
        }
        let shape = mem.get(r).shape();
        if shape == DICTIONARY {
            restrict_entries(mem, names_of(mem, r), without);
        } else {
            let changed = self.store.changed(shape, |name, attributes| {
                if name.is_symbol() && self.is_private(name) {
                    attributes
                } else {
                    without(attributes)
                }
            });
            Object::set_shape(self.store, mem, r, changed);
        }
        if let Some(of) = elements(mem, r) {
            match mem.get(of).sparse.some() {
                Some(map) => restrict_entries(mem, map, without),
                None => {
                    mem.edit(of).lost |= PLAIN & !without(PLAIN);
                }
            }
            if frozen && mem.get(r).is(Class::Array) {
                mem.edit(of).fixed_length = 1;
            }
        }
        let object = mem.edit(r);
        object.raise(flag::FIXED);
        if frozen {
            object.raise(flag::SPECIAL | flag::SPECIAL_INDEX);
        }
    }

    /// Whether the object has named properties that script writes. Web IDL §3.9.5 [[PreventExtensions]]: it always takes more.
    pub fn has_names(&self, mem: &Mem, r: Ref<Object>) -> bool {
        let names = self.store.tables.exotic.names;
        mem.get(r).class().is_exotic() && names(self, mem, r).is_some()
    }

    /// Whether a key is one no script sees.
    pub fn is_private(&self, name: Name) -> bool {
        name.is_symbol() && matches!(self.store.symbol(name).sort, SymbolSort::Private(_))
    }
}

/// Residual: a map of a million entries is restricted in one step. The diff that makes a machine of Object.freeze rests.
fn restrict_entries(mem: &mut Mem, map: Ref<Map>, without: impl Fn(u8) -> u8) {
    for position in 0..mem.get(map).end() {
        if let Some(entry) = Map::entry(mem, map, position) {
            let beside = Value::int(i32::from(without(attributes_of(entry.beside))));
            Map::set(mem, map, position, entry.value, beside);
        }
    }
}

/// What a property that was found gives its reader.
pub fn got(mem: &Mem, property: Property) -> Got {
    if !property.is_accessor() {
        return Got::Value(property.value);
    }
    match mem.get(Accessor::at(property.value)).get {
        Value::UNDEFINED => Got::Value(Value::UNDEFINED),
        getter => Got::Getter(getter),
    }
}

/// The map of an object whose shape is `DICTIONARY`.
/// A key that no script can spell, for what the engine keeps in an object as a property.
pub fn own_key(store: &Store, name: &str) -> Name {
    let description = Some(store.name(name));
    let sort = SymbolSort::Private(None);
    store.symbol_of(Symbol { description, sort })
}

/// The value under a key that no script has, which the engine put there: `Interpreter::own_name` for who only reads.
pub fn kept(store: &Store, mem: &Mem, r: Ref<Object>, key: Name) -> Option<Value> {
    let shape = mem.get(r).shape();
    if shape == DICTIONARY {
        let map = names_of(mem, r);
        let position = Map::find(store, mem, map, Value::name(key.0))?;
        return Map::entry(mem, map, position).map(|entry| entry.value);
    }
    let (cell, _) = store.find(shape, key)?;
    Some(Object::cell(mem, r, cell))
}

/// Has the object keep another value under a key that `kept` finds. False where there is none.
pub fn keep_again(store: &Store, mem: &mut Mem, r: Ref<Object>, key: Name, value: Value) -> bool {
    let shape = mem.get(r).shape();
    if shape == DICTIONARY {
        let map = names_of(mem, r);
        let Some(position) = Map::find(store, mem, map, Value::name(key.0)) else {
            return false;
        };
        let old = Map::entry(mem, map, position).expect("it was found");
        Map::set(mem, map, position, value, old.beside);
        return true;
    }
    let Some((cell, _)) = store.find(shape, key) else {
        return false;
    };
    Object::set_cell(mem, r, cell, value);
    true
}

pub fn names_of(mem: &Mem, r: Ref<Object>) -> Ref<Map> {
    let more = mem.get(r).more().expect("a dictionary lies beside the row");
    mem.get(more).names
}

/// The elements of an object, made if it has none.
pub fn elements_for(mem: &mut Mem, r: Ref<Object>) -> Ref<Elements> {
    if let Some(of) = elements(mem, r) {
        return of;
    }
    let more = Object::make_more(mem, r);
    let (of, _) = mem.make::<Elements>(0);
    mem.edit(more).elements = of;
    of
}

/// The shape an object of these keys and plain values has.
pub fn shape_of(store: &Store, root: ShapeId, names: &[Name]) -> ShapeId {
    names
        .iter()
        .fold(root, |shape, name| store.grown(shape, *name, PLAIN))
}
