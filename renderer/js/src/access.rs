//! What the interpreter's instructions do where their short way in the loop does not lead: properties, names, members of
//! literals and classes. Each gives a value, or says why the instruction leaves the loop.

use crate::assumed::Assumed;
use crate::builtins::typed_array;
use crate::call::{Args, Invoke};
use crate::codes;
use crate::convert::{self, Unary};
use crate::interpret::{Interpreter, Leave, Rest};
use crate::machine::{Machine, Unit, operands, unit};
use crate::map::Map;
use crate::measure;
use crate::object::{Accessor, Class, Environment, Object, ObjectValue, flag, function, tag};
use crate::operate::{self, Fault, Kind};
use crate::property::{Descriptor, Got, Key, Property, Put, elements};
use crate::realm::Intrinsic;
use crate::spot::{self, Sort, Spot};
use crate::store::{
    ACCESSOR, CONFIGURABLE, DICTIONARY, ENUMERABLE, HIDDEN, Name, PLAIN, ShapeId, Store, WRITABLE,
};
use crate::text;
use crate::unknown::{self, Question, as_unknown};
use renderer_content::code::{Compare, Math, Member, Prefix};
use renderer_content::tree::Node;
use renderer_heap::{List, Mem, Ref, Value, record};

record! {
    /// Where a script's `let`, `const` or `class` lives, for the other scripts of the realm.
    pub struct Lexical = 30 {
        constant: u16,
        index: u32,
        home: Ref<Environment>,
    }
}

impl Lexical {
    /// Of a binding that another module exports, for the cell of the name that imports it.
    pub fn of(mem: &mut Mem, home: Ref<Environment>, index: u32) -> Value {
        let (r, new) = mem.make::<Lexical>(0);
        (new.constant, new.index, new.home) = (1, index, home);
        Value::handle::<{ tag::STATE }, _>(r)
    }
}

/// What the cell of an imported name says: the value of the binding, or a hole where it has none yet. A module's namespace is
/// the cell's own value.
#[inline]
pub fn imported(mem: &Mem, cell: Value) -> Value {
    match cell.as_handle::<{ tag::STATE }, Lexical>() {
        Some(r) => {
            let of = mem.get(r);
            Environment::get(mem, of.home, of.index)
        }
        None => cell,
    }
}

type Slow<T> = Result<T, Leave>;

fn gap<T>(what: &'static str) -> Slow<T> {
    Err(Leave::Rest(Rest::Gap(what)))
}

fn call(callee: Value, this: Value, arguments: Args) -> Leave {
    Leave::Invoke(Invoke {
        callee,
        this,
        new_target: Value::UNDEFINED,
        arguments,
    })
}

/// ECMAScript §13.3.7.2 GetSuperConstructor and GetSuperBase: the prototype of the object, or null.
pub fn above(mem: &Mem, of: Value) -> Value {
    let r = of.as_object().expect("a function or a home object");
    mem.get(r)
        .prototype
        .some()
        .map_or(Value::NULL, Value::object)
}

/// Whether an object whose shape a site remembers for a new key takes it still: it is extensible, and nothing above it has a
/// setter or a read-only property, or is a proxy.
#[inline]
pub fn takes_key(mem: &Mem, r: Ref<Object>) -> bool {
    let object = mem.get(r);
    let mut at = object.prototype;
    while let Some(above) = at.some() {
        let above = mem.get(above);
        if above.has(flag::SPECIAL) {
            return false;
        }
        at = above.prototype;
    }
    !object.has(flag::FIXED)
}

impl Interpreter<'_> {
    pub fn leave_with(&mut self, mem: &mut Mem, fault: Fault) -> Leave {
        match self.fault(mem, fault) {
            Ok(thrown) => Leave::Throw(thrown),
            Err(gap) => Leave::Rest(Rest::Gap(gap)),
        }
    }

    pub fn unary(&mut self, mem: &mut Mem, how: Unary, a: Value) -> Result<Value, Fault> {
        // A text is its own text and its own key, and an unknown one is found by its handle.
        if matches!(how, Unary::Text | Unary::Key) && unknown::sort(mem, a) == Some(Sort::Text) {
            return Ok(unknown::known(mem, a).unwrap_or(a));
        }
        if matches!(how, Unary::Number | Unary::Numeric)
            && unknown::sort(mem, a) == Some(Sort::Number)
        {
            return Ok(unknown::known(mem, a).unwrap_or(a));
        }
        let store = self.store;
        if how == Unary::Text
            && let Some(is) = unknown::known(mem, a)
        {
            return convert::said_of(store, mem, a, is);
        }
        let v = unknown::operate(mem, [a], |mem, [a]| convert::at_once(store, mem, how, a))?;
        if matches!(how, Unary::Text | Unary::Key) && unknown::sort(mem, a) == Some(Sort::Number) {
            unknown::always(mem, v, Sort::Text);
            unknown::is_said_of(mem, v, a);
        }
        match how {
            Unary::Negate => codes::stepped(mem, v, a, Math::Mul, -1.0, false),
            Unary::BitNot => codes::stepped(mem, v, a, Math::Xor, -1.0, false),
            _ => {}
        }
        match how {
            Unary::Text => unknown::always(mem, v, Sort::Text),
            // What is no BigInt for sure becomes a number.
            Unary::BigInt | Unary::Key => {}
            _ if unknown::is_no_bigint(mem, a) => unknown::always(mem, v, Sort::Number),
            _ => {}
        }
        Ok(v)
    }

    /// ECMAScript §13.4 Update Expressions: the number or the BigInt `a` with `by` added, which is 1 or -1.
    pub fn increase(&mut self, mem: &mut Mem, a: Value, by: i8) -> Slow<Value> {
        let one = crate::convert::one_of(mem, a, by);
        // What `a` was converted to is no text.
        self.math(mem, Math::Add, a, one)
            .map_err(|fault| self.leave_with(mem, fault))
    }

    /// The name of the identifier an instruction is of, for the error of a binding that has no value yet.
    pub fn name_at(&self, code: u32, op: u32) -> Value {
        let (source, _) = self.store.source_of(code);
        let from = self.store.code(code).place(op) as usize;
        let is_part = |unit: &u16| {
            char::from_u32(u32::from(*unit))
                .is_some_and(|c| c.is_alphanumeric() || c == '$' || c == '_')
        };
        let units = (from..).map_while(|i| source.text.unit(i));
        let name: Vec<u16> = units.take_while(is_part).collect();
        Value::name(self.store.intern(renderer_base::Text::from_units(&name)).0)
    }

    /// The ReferenceError of a binding used before its declaration ran, or of `this` before `super()` did.
    #[cold]
    pub fn early(&mut self, mem: &mut Mem, name: Value) -> Value {
        let name = Name(name.as_name().expect("a binding's name"));
        let text = if name == Name::THIS {
            "Must call super constructor in derived class before accessing 'this' or returning from derived constructor".to_owned()
        } else {
            let name = self.store.text(name);
            format!("Cannot access '{name}' before initialization")
        };
        self.error(mem, Intrinsic::ReferenceErrorPrototype, &text)
    }

    /// ECMAScript §6.2.5.5 GetValue ( V ) of the property `name`, whose site is `slot`.
    #[inline(never)]
    pub fn property(&mut self, mem: &mut Mem, from: Value, name: Name, slot: usize) -> Slow<Value> {
        let got = if let Some(r) = from.as_object() {
            if name == Name::LENGTH && spot::is_open(mem, r) {
                return Err(Leave::Call(
                    Machine::GetValue,
                    operands([from, Value::name(name.0)]),
                ));
            }
            self.get_at(mem, r, name, slot)
        } else if text::is_text(from) {
            if name == Name::LENGTH {
                return Ok(Value::number(f64::from(text::len(self.store, mem, from))));
            }
            let above = mem.get(self.realm).text_prototype;
            if let Some(v) = self.seen_own(mem, above, slot) {
                return Ok(v);
            }
            self.get_at(mem, above, name, slot)
        } else if as_unknown(from).is_some() {
            if self.probes(slot)
                && let Some(v) = spot::lacks_mark(self, mem, from, Key::Name(name))
            {
                return Ok(v);
            }
            return self.property_of_unknown(mem, from, Key::Name(name));
        } else if let Some(above) = self.prototype_of_primitive(mem, from) {
            self.get_at(mem, above, name, slot)
        } else {
            let error = self.nothing_read(mem, from, Key::Name(name));
            return Err(Leave::Throw(error));
        };
        if matches!(got, Got::Absent) {
            // Each sort of primitive values is one shape, of a number that no object's has.
            let shape = match from.as_object() {
                Some(r) => mem.get(r).shape(),
                None => ShapeId(u32::MAX - 1 - from.tag() as u32),
            };
            self.lacks_at(slot, shape);
        }
        self.reached(mem, got, from, Key::Name(name))
    }

    /// The value that reading came to, or the getter's or the proxy's turn.
    fn reached(&mut self, mem: &mut Mem, got: Got, receiver: Value, key: Key) -> Slow<Value> {
        match got {
            Got::Value(v) => Ok(v),
            // The machine asks, and reads again.
            Got::Ask(_) => {
                let given = [receiver, key.kept(), receiver];
                Err(Leave::Call(Machine::GetValue, operands(given)))
            }
            Got::Absent => {
                let of = receiver.as_object();
                if of.is_some_and(|r| spot::opens(self, mem, r, key)) {
                    let given = [receiver, key.kept(), receiver];
                    return Err(Leave::Call(Machine::GetValue, operands(given)));
                }
                let lacks = of.and_then(|r| Spot::lacks(self.store, mem, r, key));
                Ok(lacks.unwrap_or(Value::UNDEFINED))
            }
            Got::Getter(getter) => Err(call(getter, receiver, Args::NONE)),
            Got::Proxy(proxy) => {
                let given = [Value::object(proxy), key.kept(), receiver];
                Err(Leave::Call(Machine::ProxyGet, operands(given)))
            }
        }
    }

    /// A property of an unknown: another unknown, whose example is the example's property. The page's own run would throw
    /// where the example is undefined or null, which is a question of its own.
    ///
    /// Residual: that question is not asked, so no world shows the throw. The diff that builds the solver's domains asks
    /// it here as `Question::Nullish`; until then a `catch` behind such a read is never seen to run.
    fn property_of_unknown(&mut self, mem: &mut Mem, from: Value, key: Key) -> Slow<Value> {
        if let Some(known) = unknown::known(mem, from) {
            if known == Value::UNDEFINED || known == Value::NULL {
                let error = self.nothing_read(mem, known, key);
                return Err(Leave::Throw(error));
            }
            let got = self.get_of(mem, known, key);
            return self.reached(mem, got, known, key);
        }
        let known = unknown::example(mem, from);
        if self.may_be_another(mem, from, known, key) {
            return Err(Leave::Call(Machine::OfSpot, operands([from, key.kept()])));
        }
        if let Some(any) = self.of_every(mem, from, key) {
            let got = self.get_of(mem, any, key);
            return self.reached(mem, got, from, key);
        }
        if key == Key::Name(Name::LENGTH) && unknown::sort(mem, from) == Some(Sort::Text) {
            return Ok(measure::length(self.store, mem, from));
        }
        let known = known.filter(|v| *v != Value::UNDEFINED && *v != Value::NULL);
        let example = match known.map(|v| self.get_of(mem, v, key)) {
            Some(Got::Value(v)) => v,
            Some(Got::Absent) => Value::UNDEFINED,
            _ => Value::HOLE,
        };
        let v = unknown::derived(mem, &[from], example);
        if key == Key::Name(Name::LENGTH) {
            measure::measure(mem, v, from, None);
        }
        Ok(v)
    }

    /// Any value of the sort that an unknown is known to be of, where the property is one that all values of the sort have from their
    /// prototype or lack: none of a text's own.
    fn of_every(&self, mem: &Mem, from: Value, key: Key) -> Option<Value> {
        let sort = unknown::sort(mem, from)?;
        let is_own = match key {
            Key::Name(name) => name == Name::LENGTH,
            Key::Index(_) | Key::Open(_) => true,
        };
        (sort != Sort::Nothing && !(sort == Sort::Text && is_own))
            .then(|| unknown::of_sort(mem, from))?
    }

    #[inline(never)]
    pub fn set_property(
        &mut self,
        mem: &mut Mem,
        into: Value,
        name: Name,
        value: Value,
        slot: usize,
        strict: bool,
    ) -> Slow<()> {
        match into.as_object() {
            Some(r) => {
                let put = self.put_at(mem, r, name, value, slot);
                self.wrote(mem, put, into, Key::Name(name), value, strict)
            }
            None => Err(self.write_by_machine(into, Key::Name(name), value, strict)),
        }
    }

    fn write_by_machine(&self, into: Value, key: Key, value: Value, strict: bool) -> Leave {
        let given = [into, key.kept(), value, Value::boolean(strict)];
        Leave::Call(Machine::PutValue, operands(given))
    }

    fn wrote(
        &mut self,
        mem: &mut Mem,
        put: Put,
        into: Value,
        key: Key,
        value: Value,
        strict: bool,
    ) -> Slow<()> {
        match put {
            Put::Done => Ok(()),
            Put::Refused(why) if strict => Err(Leave::Throw(self.refused(mem, why, key, into))),
            Put::Refused(_) => Ok(()),
            Put::Setter(setter) => Err(call(setter, into, Args::of_slice(mem, &[value]))),
            Put::Proxy(_) | Put::Length | Put::Element(..) | Put::Ask(_) => {
                Err(self.write_by_machine(into, key, value, strict))
            }
        }
    }

    /// ECMAScript §6.2.5.5 GetValue ( V ) of `from[key]`.
    #[inline(never)]
    pub fn item(&mut self, mem: &mut Mem, from: Value, key: Value) -> Slow<Value> {
        if as_unknown(from).is_some() || as_unknown(key).is_some() {
            return self.item_of_unknown(mem, from, key);
        }
        if matches!(operate::kind(key), Kind::Object(_))
            || from == Value::UNDEFINED
            || from == Value::NULL
        {
            return Err(Leave::Call(Machine::GetValue, operands([from, key])));
        }
        if let (Some(r), Some(at @ 0..)) = (from.as_object(), key.as_int())
            && mem.get(r).is(Class::TypedArray)
        {
            let element = typed_array::element_at(self.store, mem, r, at as u32);
            return Ok(element.unwrap_or(Value::UNDEFINED));
        }
        if text::is_text(from)
            && let Some(at @ 0..) = key.as_int()
            && let Some(unit) = text::unit(self.store, mem, from, at as u32)
        {
            return Ok(text::short(mem, &[unit]));
        }
        let key = self.key(mem, key);
        if let (Key::Index(index), true) = (key, text::is_text(from))
            && index < text::len(self.store, mem, from)
        {
            return self.unit_at(mem, from, index);
        }
        if let (Key::Name(name), Some(r)) = (key, from.as_object())
            && let Some(Got::Value(value)) = self.ways.find(self.store, mem, r, name)
        {
            return Ok(value);
        }
        let got = self.get_of(mem, from, key);
        self.reached(mem, got, from, key)
    }

    fn unit_at(&mut self, mem: &mut Mem, v: Value, index: u32) -> Slow<Value> {
        if text::in_pieces(self.store, mem, v).is_some() {
            let given = [v, Value::int(index as i32), Value::int(Unit::Item as i32)];
            return Err(Leave::Call(Machine::UnitAt, operands(given)));
        }
        Ok(unit(self.store, mem, v, index, false))
    }

    /// `from[key]` where one of the two is unknown: of those the path has settled the property, and otherwise an unknown.
    pub(crate) fn item_of_unknown(
        &mut self,
        mem: &mut Mem,
        from: Value,
        key: Value,
    ) -> Slow<Value> {
        if let (Some(from), Some(key)) = (unknown::known(mem, from), unknown::known(mem, key)) {
            return Err(Leave::Call(Machine::GetValue, operands([from, key])));
        }
        // What the path has settled one of them to be, an object as well.
        let [from, key] = [from, key].map(|v| unknown::known(mem, v).unwrap_or(v));
        let known = unknown::example(mem, from).zip(unknown::example(mem, key));
        if known.is_some_and(|known| text::is_text(known.0))
            && let Some(at) = unknown::known(mem, key).and_then(Value::as_int)
            && at >= 0
        {
            // ECMAScript §10.4.3.5 StringGetOwnProperty ( S, P ): a unit, or nothing behind the end.
            return Err(Leave::Call(
                Machine::UnitOf,
                operands([from, Value::int(at)]),
            ));
        }
        if let Some(key) =
            unknown::known(mem, key).filter(|key| !matches!(operate::kind(*key), Kind::Object(_)))
        {
            let of = self.key(mem, key);
            if self.may_be_another(mem, from, known.map(|known| known.0), of) {
                return Err(Leave::Call(Machine::OfSpot, operands([from, of.kept()])));
            }
            if self.of_every(mem, from, of).is_some() {
                return self.property_of_unknown(mem, from, of);
            }
        }
        // Of a key in JSON that no text at hand has, the path says what it is.
        let is_said_nowhere = spot::of(mem, key).is_some() && unknown::example(mem, key).is_none();
        if from.as_object().is_some() && is_said_nowhere {
            return Err(Leave::Call(Machine::MemberOf, operands([from, key])));
        }
        if let (Some(r), Some((_, example))) = (from.as_object(), known)
            && (text::is_text(example)
                || self.has_objects(mem, r, example)
                || self.may_name(mem, r, key))
        {
            return Err(Leave::Call(Machine::MemberOf, operands([from, key])));
        }
        Ok(self.item_by_example(mem, from, key))
    }

    /// Whether the key is a value in JSON that may be another one than the text at hand has, so that the page asks which of the properties it names. Of a
    /// list only where that has objects: see `has_objects`.
    fn may_name(&self, mem: &Mem, r: Ref<Object>, key: Value) -> bool {
        let is_list = mem.get(r).is(Class::Array);
        let is_open = spot::of(mem, key).is_some() && unknown::sort(mem, key).is_none();
        is_open && (!is_list || self.has_objects(mem, r, Value::int(0)))
    }

    /// Whether the element at `index` or the first one is an object. Which of the objects an unknown number names is asked, since each is itself;
    /// of other values the one there is an unknown made of the number, as a table of a cipher gives them.
    fn has_objects(&self, mem: &Mem, r: Ref<Object>, index: Value) -> bool {
        let Some(elements) = elements(mem, r).filter(|_| index.as_number().is_some()) else {
            return false;
        };
        let elements = mem.get(elements);
        if elements.sparse.some().is_some() {
            return false;
        }
        let list = *elements.list;
        let at = index.as_int().and_then(|at| u32::try_from(at).ok());
        let is_object = |at: u32| list.get(mem, at).is_some_and(|v| v.as_object().is_some());
        at.is_some_and(is_object) || is_object(0)
    }

    /// Whether `from` stands in a JSON text whose value there has no such property, so that another may be what the page expects.
    /// Of a text it does not say that, as pages look for members of theirs in any value that they are given, unless the text is all of the
    /// JSON: that is as well one that holds what the page looks for.
    /// One that the path knows to be a text, a number or a boolean is no other.
    fn may_be_another(
        &mut self,
        mem: &mut Mem,
        from: Value,
        example: Option<Value>,
        key: Key,
    ) -> bool {
        let Some(spot) = spot::of(mem, from) else {
            return false;
        };
        if unknown::sort(mem, from).is_some_and(|sort| sort != Sort::Nothing) {
            return false;
        }
        let is_whole = mem.get(spot).above.is_none();
        let example = example.filter(|v| *v != Value::UNDEFINED && *v != Value::NULL);
        example.is_none_or(|v| {
            (is_whole || !text::is_text(v)) && matches!(self.get_of(mem, v, key), Got::Absent)
        })
    }

    /// What a page that reads this property of a value takes it for: an array where arrays have it and texts do not, or both do.
    pub fn expected(&mut self, mem: &mut Mem, key: Key) -> Sort {
        let realm = mem.get(self.realm);
        let (texts, lists) = (
            realm.text_prototype,
            self.intrinsic(mem, Intrinsic::ArrayPrototype),
        );
        let mut has = |r| self.own(mem, r, key).is_some();
        match key {
            Key::Index(_) => Sort::List,
            key if has(lists) && key != Key::Name(Name::CONSTRUCTOR) => Sort::List,
            key if has(texts) && key != Key::Name(Name::CONSTRUCTOR) => Sort::Text,
            _ => Sort::Members,
        }
    }

    /// `from[key]` of the examples, as an unknown made of the two.
    pub fn item_by_example(&mut self, mem: &mut Mem, from: Value, key: Value) -> Value {
        let known = unknown::example(mem, from).zip(unknown::example(mem, key));
        let known = known.filter(|(from, key)| {
            *from != Value::UNDEFINED
                && *from != Value::NULL
                && !matches!(operate::kind(*key), Kind::Object(_) | Kind::Unknown(_))
        });
        let example = known.map_or(Value::HOLE, |(from, key)| {
            let key = self.key(mem, key);
            match self.get_of(mem, from, key) {
                Got::Value(v) => v,
                Got::Absent => Value::UNDEFINED,
                Got::Getter(_) | Got::Proxy(_) | Got::Ask(_) => Value::HOLE,
            }
        });
        unknown::derived(mem, &[from, key], example)
    }

    #[inline(never)]
    pub fn set_item(
        &mut self,
        mem: &mut Mem,
        into: Value,
        key: Value,
        value: Value,
        strict: bool,
    ) -> Slow<()> {
        if let (Some(r), Some(at @ 0..)) = (into.as_object(), key.as_int())
            && mem.get(r).is(Class::TypedArray)
            && typed_array::set_number_at(mem, r, at as u32, value)
        {
            return Ok(());
        }
        let is_key = !matches!(operate::kind(key), Kind::Object(_) | Kind::Unknown(_));
        let Some(r) = into.as_object().filter(|_| is_key) else {
            let given = [into, key, value, Value::boolean(strict)];
            return Err(Leave::Call(Machine::PutValue, operands(given)));
        };
        let key = self.key(mem, key);
        let put = match key {
            Key::Name(name) => self.put_name(mem, r, name, value),
            key => self.put(mem, r, key, value, into),
        };
        self.wrote(mem, put, into, key, value, strict)
    }

    /// Deletes a property at once, where that says true and runs nobody's code.
    pub fn deletes(&mut self, mem: &mut Mem, from: Value, key: Value) -> bool {
        let Some(r) = from.as_object().filter(|r| !mem.get(*r).is(Class::Proxy)) else {
            return false;
        };
        if matches!(operate::kind(key), Kind::Object(_) | Kind::Unknown(_)) {
            return false;
        }
        let key = self.key(mem, key);
        self.asks_name(mem, r, key).is_none() && self.delete(mem, r, key)
    }

    /// ECMAScript §13.10.1 Runtime Semantics: Evaluation of `key in of`, or none where a machine finds it.
    pub fn is_in(&mut self, mem: &mut Mem, key: Value, of: Value) -> Option<bool> {
        let r = of.as_object()?;
        if matches!(operate::kind(key), Kind::Object(_) | Kind::Unknown(_)) {
            return None;
        }
        let key = self.key(mem, key);
        let has = match self.get(mem, r, key) {
            Got::Proxy(_) | Got::Ask(_) => return None,
            got => !matches!(got, Got::Absent),
        };
        (has || !Spot::may_have(mem, r, key)).then_some(has)
    }

    /// Whether what a `for`-`in` walks still has a key.
    ///
    /// Residual: a proxy is not asked. The diff that makes a machine of this calls its trap; until then a key that a proxy's
    /// handler lost while the loop ran is visited all the same.
    pub fn still_has(&mut self, mem: &mut Mem, of: Value, kept: Value) -> bool {
        match of.as_object() {
            Some(r) => self.has(mem, r, Key::from_kept(kept)).unwrap_or(true),
            None => true,
        }
    }

    /// ECMAScript §9.1.1.4.6 GetBindingValue ( name, strict ) of the global environment; with `asks` undefined for a name
    /// nobody declared: ECMAScript §13.5.3 The typeof Operator.
    #[inline(never)]
    pub fn get_global(
        &mut self,
        mem: &mut Mem,
        name: Name,
        slot: usize,
        asks: bool,
    ) -> Slow<Value> {
        if let Some(r) = self.lexical(mem, name) {
            let of = mem.get(r);
            let value = Environment::get(mem, of.home, of.index);
            if value == Value::HOLE {
                return Err(Leave::Throw(self.early(mem, Value::name(name.0))));
            }
            return Ok(value);
        }
        let global = mem.get(self.realm).global;
        let got = self.get_at(mem, global, name, slot);
        // The site holds as long as no script declares the name.
        let lexicals = mem.get(mem.get(self.realm).lexicals).shape();
        self.seen_beside(slot, lexicals);
        if let (Got::Absent, false) = (got, asks) {
            let text = format!("{} is not defined", self.store.text(name));
            return Err(Leave::Throw(self.error(
                mem,
                Intrinsic::ReferenceErrorPrototype,
                &text,
            )));
        }
        self.reached(mem, got, Value::object(global), Key::Name(name))
    }

    fn lexical(&self, mem: &Mem, name: Name) -> Option<Ref<Lexical>> {
        let r = mem.get(self.realm).lexicals;
        let shape = mem.get(r).shape();
        let v = if shape == DICTIONARY {
            let map = crate::property::names_of(mem, r);
            Map::get(self.store, mem, map, Value::name(name.0))?.value
        } else {
            let (cell, _) = self.ways.own(self.store, shape, name)?;
            Object::cell(mem, r, cell)
        };
        v.as_handle::<{ tag::STATE }, Lexical>()
    }

    /// ECMAScript §9.1.1.4.5 SetMutableBinding ( name, value, S ) of the global environment.
    #[inline(never)]
    pub fn set_global(
        &mut self,
        mem: &mut Mem,
        name: Name,
        value: Value,
        strict: bool,
    ) -> Slow<()> {
        if let Some(r) = self.lexical(mem, name) {
            let of = mem.get(r);
            let (home, index, constant) = (of.home, of.index, of.constant != 0);
            if Environment::get(mem, home, index) == Value::HOLE {
                return Err(Leave::Throw(self.early(mem, Value::name(name.0))));
            }
            if constant {
                let text = "Assignment to constant variable.";
                return Err(Leave::Throw(self.type_error(mem, text)));
            }
            Environment::set(mem, home, index, value);
            return Ok(());
        }
        let global = mem.get(self.realm).global;
        let key = Key::Name(name);
        if strict && !self.has(mem, global, key).unwrap_or(true) {
            let text = format!("{} is not defined", self.store.text(name));
            let of = Intrinsic::ReferenceErrorPrototype;
            return Err(Leave::Throw(self.error(mem, of, &text)));
        }
        let into = Value::object(global);
        let put = self.put(mem, global, key, value, into);
        self.wrote(mem, put, into, key, value, strict)
    }

    /// The error of a declaration that another stands in the way of: ECMAScript §16.1.7 GlobalDeclarationInstantiation (
    /// script, env ), steps 3 and 4.
    fn declared(&mut self, mem: &mut Mem, name: Name) -> Leave {
        let text = format!(
            "Identifier '{}' has already been declared",
            self.store.text(name)
        );
        Leave::Throw(self.error(mem, Intrinsic::SyntaxErrorPrototype, &text))
    }

    /// ECMAScript §9.1.1.4.16 CreateGlobalVarBinding ( name, deletable ) and §9.1.1.4.17 CreateGlobalFunctionBinding (
    /// name, value, deletable ), whose value follows.
    pub fn declare_global(
        &mut self,
        mem: &mut Mem,
        name: Name,
        function: bool,
        stays: bool,
        asks: bool,
    ) -> Slow<()> {
        if self.lexical(mem, name).is_some() {
            return Err(self.declared(mem, name));
        }
        let global = mem.get(self.realm).global;
        let key = Key::Name(name);
        let old = self.own(mem, global, key);
        let fresh = |old: &Property| old.has(CONFIGURABLE);
        match old {
            Some(old) if !function || !fresh(&old) => {
                let writable = !old.is_accessor() && old.has(WRITABLE) && old.has(ENUMERABLE);
                if function && !writable {
                    let name = self.store.text(name);
                    let text = format!("Identifier '{name}' has already been declared");
                    return Err(Leave::Throw(self.type_error(mem, &text)));
                }
                Ok(())
            }
            old => {
                if old.is_none() && mem.get(global).has(flag::FIXED) {
                    let text = "Cannot add a global variable, object is not extensible";
                    return Err(Leave::Throw(self.type_error(mem, text)));
                }
                let attributes = if stays { WRITABLE | ENUMERABLE } else { PLAIN };
                if !asks {
                    self.define_own(mem, global, key, Value::UNDEFINED, attributes);
                }
                Ok(())
            }
        }
    }

    /// Lets the scripts that follow see a `let`, a `const` or a `class` of this one.
    pub fn declare_lexical(
        &mut self,
        mem: &mut Mem,
        name: Name,
        home: Ref<Environment>,
        index: u32,
        constant: bool,
    ) -> Slow<()> {
        let key = Key::Name(name);
        let global = mem.get(self.realm).global;
        let fixed = self
            .own(mem, global, key)
            .is_some_and(|own| !own.has(CONFIGURABLE));
        if fixed || self.lexical(mem, name).is_some() {
            return Err(self.declared(mem, name));
        }
        let (r, new) = mem.make::<Lexical>(0);
        (new.constant, new.index, new.home) = (u16::from(constant), index, home);
        let lexicals = mem.get(self.realm).lexicals;
        let v = Value::handle::<{ tag::STATE }, _>(r);
        self.add(mem, lexicals, key, v, PLAIN);
        Ok(())
    }

    /// ECMAScript §7.3.7 CreateDataPropertyOrThrow ( O, P, V ) and §13.2.5.5 Runtime Semantics: PropertyDefinitionEvaluation
    /// of a method or an accessor. The key was converted before.
    pub fn define_member(
        &mut self,
        mem: &mut Mem,
        object: Value,
        key: Value,
        value: Value,
        member: Member,
    ) -> Slow<()> {
        let r = object
            .as_object()
            .expect("a literal, a class or an instance");
        let is_open = unknown::known(mem, key).is_none()
            && unknown::sort(mem, key) == Some(Sort::Text)
            && convert::takes_unknown_names(mem, r);
        let key = if is_open {
            Some(key)
        } else {
            Assumed::Member.of(mem, self.path, key)
        };
        let Some(key) = key else {
            return gap(Assumed::Member.words());
        };
        let key = self.key(mem, key);
        let accessor = |get, set, enumerable| Descriptor {
            get,
            set,
            enumerable: Some(enumerable),
            configurable: Some(true),
            ..Descriptor::default()
        };
        let to = match member {
            Member::Value => Descriptor::data(value, PLAIN),
            Member::Method => Descriptor::data(value, HIDDEN),
            Member::Getter => accessor(Some(value), None, false),
            Member::Setter => accessor(None, Some(value), false),
            Member::EnumerableGetter => accessor(Some(value), None, true),
            Member::EnumerableSetter => accessor(None, Some(value), true),
        };
        if convert::needs_machine(mem, r, key, &to) {
            // A field of a class whose instance is a proxy or an array.
            let given = [object, key.kept(), convert::descriptor_row(mem, &to)];
            return Err(Leave::Call(Machine::Define, operands(given)));
        }
        match self.define(mem, r, key, &to) {
            Put::Done => Ok(()),
            Put::Refused(why) => Err(Leave::Throw(self.refused(mem, why, key, object))),
            put => unreachable!("a definition came to {put:?}"),
        }
    }

    /// Writes a field of the engine's own under a key no script sees.
    pub fn set_field(&mut self, mem: &mut Mem, r: Ref<Object>, name: Name, value: Value) {
        match self.own(mem, r, Key::Name(name)) {
            Some(own) => {
                self.write(mem, r, own.place, value);
            }
            None => self.add_name(mem, r, name, value, PLAIN),
        }
    }

    pub fn field(&mut self, mem: &mut Mem, r: Ref<Object>, name: Name) -> Option<Value> {
        self.own(mem, r, Key::Name(name)).map(|own| own.value)
    }

    /// ECMAScript §10.2.9 SetFunctionName ( F, name, prefix ), and nothing to a class that has a `name` of its own.
    pub fn set_name(&mut self, mem: &mut Mem, r: Ref<Object>, key: Value, prefix: Prefix) {
        let named = self.own(mem, r, Key::Name(Name::NAME));
        let is_own = mem.get(r).is(Class::Function)
            && named
                .is_some_and(|own| own.value == Value::name(Name::EMPTY.0) && !own.has(WRITABLE));
        if !is_own {
            return;
        }
        let mut name = match key.as_symbol() {
            Some(symbol) => match self.store.symbol(Name(symbol)).description {
                None => Value::name(Name::EMPTY.0),
                Some(text) if self.is_private(Name(symbol)) => Value::name(text.0),
                Some(text) => {
                    let text = format!("[{}]", self.store.text(text));
                    Value::name(self.store.name(&text).0)
                }
            },
            // The text of an unknown key is another unknown, or itself.
            None => self.unary(mem, Unary::Text, key).unwrap_or(key),
        };
        let prefix = match prefix {
            Prefix::None => None,
            Prefix::Get => Some("get "),
            Prefix::Set => Some("set "),
        };
        if let Some(prefix) = prefix {
            let prefix = Value::name(self.store.name(prefix).0);
            name = self.math(mem, Math::Add, prefix, name).unwrap_or(name);
        }
        self.define_own(mem, r, Key::Name(Name::NAME), name, CONFIGURABLE);
    }

    /// ECMAScript §15.7.14 Runtime Semantics: ClassDefinitionEvaluation, steps 6 to 18: the constructor and the prototype.
    /// The parent is a hole where the class has no heritage, and `above` what its `prototype` is.
    pub fn class(
        &mut self,
        mem: &mut Mem,
        code: u32,
        outer: Ref<Environment>,
        parent: Value,
        above: Value,
    ) -> Slow<(Value, Value)> {
        let realm = mem.get(self.realm);
        let (object, function) = (realm.object_prototype, realm.function_prototype);
        let (above_prototype, above_constructor) = match parent {
            Value::HOLE => (object, function),
            Value::NULL => (Ref::NONE, function),
            parent => {
                let Some(prototype) = above
                    .as_object()
                    .or((above == Value::NULL).then_some(Ref::NONE))
                else {
                    let v = self.show(mem, above);
                    let text =
                        format!("Class extends value does not have valid prototype property {v}");
                    return Err(Leave::Throw(self.type_error(mem, &text)));
                };
                (prototype, parent.as_object().expect("a constructor"))
            }
        };
        let (prototype, new) =
            Object::make(mem, Class::Ordinary, self.roots[3], above_prototype, 4);
        let shape = self.roots[5];
        let own_prototype = Value::object(prototype);
        new.set_own_cell(0, Value::HOLE);
        let (r, object) = Object::make(
            mem,
            Class::Function,
            shape,
            above_constructor,
            function::ROOM + 1,
        );
        object.set_own_cell(function::CODE, Value::int(code as i32));
        object.set_own_cell(
            function::ENVIRONMENT,
            Value::handle::<{ tag::ENVIRONMENT }, _>(outer),
        );
        if self.is_inner {
            object.raise(flag::INNER);
        }
        Object::set_cell(mem, r, function::PROTOTYPE, own_prototype);
        Object::set_cell(mem, prototype, 0, Value::object(r));
        self.set_field(mem, r, Name::HOME_OBJECT, own_prototype);
        Ok((Value::object(r), own_prototype))
    }

    fn private_name(&self, key: Value) -> String {
        let name = Name(key.as_symbol().expect("a private name"));
        let name = self.store.symbol(name).description;
        name.map_or(String::new(), |name| self.store.text(name).to_string())
    }

    /// The own property of a private name, or the error of an object without it.
    fn private(&mut self, mem: &mut Mem, object: Value, key: Value, what: &str) -> Slow<Property> {
        if as_unknown(object).is_some() {
            return gap("a private member of an unknown");
        }
        let name = Name(key.as_symbol().expect("a private name"));
        let own = object
            .as_object()
            .and_then(|r| self.own_private(mem, r, name));
        own.ok_or_else(|| {
            let (name, reads) = (self.private_name(key), what == "read");
            let text = if object == Value::UNDEFINED || object == Value::NULL {
                let of = self.show(mem, object);
                match reads {
                    true => format!("Cannot read properties of {of} (reading '{name}')"),
                    false => format!("Cannot set properties of {of} (setting '{name}')"),
                }
            } else {
                format!(
                    "Cannot {what} private member {name} {} an object whose class did not declare it",
                    if reads { "from" } else { "to" }
                )
            };
            Leave::Throw(self.type_error(mem, &text))
        })
    }

    /// A private member lies among the other keys of any object, a proxy's too, which no trap sees.
    fn own_private(&mut self, mem: &mut Mem, r: Ref<Object>, name: Name) -> Option<Property> {
        self.own_name(mem, r, name)
    }

    /// ECMAScript §7.3.31 PrivateGet ( O, P ).
    pub fn get_private(&mut self, mem: &mut Mem, object: Value, key: Value) -> Slow<Value> {
        let own = self.private(mem, object, key, "read")?;
        if !own.is_accessor() {
            return Ok(own.value);
        }
        match mem.get(Accessor::at(own.value)).get {
            Value::UNDEFINED => {
                let name = self.private_name(key);
                let text = format!("'{name}' was defined without a getter");
                Err(Leave::Throw(self.type_error(mem, &text)))
            }
            getter => Err(call(getter, object, Args::NONE)),
        }
    }

    /// ECMAScript §7.3.32 PrivateSet ( O, P, value ).
    pub fn set_private(
        &mut self,
        mem: &mut Mem,
        object: Value,
        key: Value,
        value: Value,
    ) -> Slow<()> {
        let own = self.private(mem, object, key, "write")?;
        if !own.is_accessor() {
            if !own.has(WRITABLE) {
                let name = self.private_name(key);
                let text = format!("Private method '{name}' is not writable");
                return Err(Leave::Throw(self.type_error(mem, &text)));
            }
            let r = object.as_object().expect("it has the member");
            self.write(mem, r, own.place, value);
            return Ok(());
        }
        match mem.get(Accessor::at(own.value)).set {
            Value::UNDEFINED => {
                let name = self.private_name(key);
                let text = format!("'{name}' was defined without a setter");
                Err(Leave::Throw(self.type_error(mem, &text)))
            }
            setter => Err(call(setter, object, Args::of_slice(mem, &[value]))),
        }
    }

    /// ECMAScript §13.10.1 Runtime Semantics: Evaluation of `#name in object`.
    pub fn has_private(&mut self, mem: &mut Mem, object: Value, key: Value) -> Slow<Value> {
        if as_unknown(object).is_some() {
            return gap("a private member of an unknown");
        }
        let Some(r) = object.as_object() else {
            let (name, object) = (self.private_name(key), self.show(mem, object));
            let text = format!("Cannot use 'in' operator to search for '{name}' in {object}");
            return Err(Leave::Throw(self.type_error(mem, &text)));
        };
        let name = Name(key.as_symbol().expect("a private name"));
        Ok(Value::boolean(self.own_private(mem, r, name).is_some()))
    }

    /// ECMAScript §7.3.28 PrivateFieldAdd ( O, P, value ) and §7.3.29 PrivateMethodOrAccessorAdd ( O, method ).
    pub fn define_private(
        &mut self,
        mem: &mut Mem,
        object: Value,
        key: Value,
        value: Value,
        member: Member,
    ) -> Slow<()> {
        let r = object.as_object().expect("an instance or a class");
        let name = Name(key.as_symbol().expect("a private name"));
        let old = self.own_private(mem, r, name);
        let half = matches!(member, Member::Getter | Member::Setter)
            && old.is_some_and(|old| {
                let accessor = old.is_accessor().then(|| mem.get(Accessor::at(old.value)));
                accessor.is_some_and(|accessor| {
                    let other = if member == Member::Getter {
                        accessor.get
                    } else {
                        accessor.set
                    };
                    other == Value::UNDEFINED
                })
            });
        if old.is_some() && !half {
            let name = self.private_name(key);
            let text = &format!("Cannot initialize {name} twice on the same object");
            return Err(Leave::Throw(self.type_error(mem, text)));
        }
        let (value, attributes) = match member {
            Member::Value => (value, WRITABLE),
            Member::Method => (value, 0),
            _ => {
                let old = old.map(|old| mem.get(Accessor::at(old.value)));
                let undefined = (Value::UNDEFINED, Value::UNDEFINED);
                let (mut get, mut set) = old.map_or(undefined, |old| (old.get, old.set));
                if member == Member::Getter {
                    get = value;
                } else {
                    set = value;
                }
                (Accessor::of(mem, get, set), ACCESSOR)
            }
        };
        match old {
            Some(old) => {
                self.write(mem, r, old.place, value);
            }
            // [[Extensible]] says nothing of private names.
            None => self.add_name(mem, r, name, value, attributes),
        }
        Ok(())
    }

    /// ECMAScript §13.2.8.4 GetTemplateObject ( templateLiteral ): one object for each place in the source.
    pub fn template(&mut self, mem: &mut Mem, code: u32, template: u32) -> Value {
        let (source, _) = self.store.source_of(code);
        let map = mem.get(self.realm).templates;
        // A node of a source: both numbers are the store's, and the pair is only ever compared.
        let site = f64::from(source.first_code) * f64::from(u32::MAX) + f64::from(template);
        let key = crate::map::key(Value::number(site));
        if let Some(entry) = Map::get(self.store, mem, map, key) {
            return entry.value;
        }
        let tree = &source.tree;
        let Node::Tagged { parts, .. } = tree.node(template) else {
            unreachable!("a tagged template has parts");
        };
        let (mut cooked, mut raw) = (List::default(), List::default());
        for part in tree.items(parts) {
            if let Node::Piece { cooked: c, raw: r } = tree.node(*part) {
                let c = c.map_or(Value::UNDEFINED, |name| Value::name(name.0));
                cooked = cooked.push(mem, c);
                raw = raw.push(mem, Value::name(r.0));
            }
        }
        let (object, raw) = (self.array(mem, cooked), self.array(mem, raw));
        let (r, of_raw) = (object.as_object(), raw.as_object());
        let r = r.expect("an array");
        self.restrict(mem, of_raw.expect("an array"), true);
        self.define_own(mem, r, Key::Name(Name::RAW), raw, 0);
        self.restrict(mem, r, true);
        Map::add(self.store, mem, map, key, object, Value::HOLE);
        object
    }
}

/// What a question came to: an answer, or something to be done first.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Decided {
    No,
    Yes,
    Not,
}

/// Whether two values are compared by a machine: texts that a step does not read whole, and an object that is converted.
fn by_machine(store: &Store, mem: &Mem, compare: Compare, a: Value, b: Value) -> bool {
    let strict = matches!(compare, Compare::StrictEqual | Compare::StrictNotEqual);
    let is_object = |v| matches!(operate::kind(v), Kind::Object(_));
    if !strict && (is_object(a) || is_object(b)) {
        let equality = matches!(compare, Compare::Equal | Compare::NotEqual);
        let nothing = |v| v == Value::UNDEFINED || v == Value::NULL;
        // Objects are the same or not, and nothing equals one.
        return !(equality && (is_object(a) && is_object(b) || nothing(a) || nothing(b)));
    }
    operate::are_long_texts(store, mem, compare, a, b)
}

#[inline(never)]
#[track_caller]
pub fn decide(
    store: &Store,
    mem: &mut Mem,
    path: Ref<unknown::Path>,
    question: &Question,
) -> Decided {
    let at_hand = match *question {
        Question::Compare(compare, a, b) => operate::at_hand(store, mem, compare, a, b),
        Question::Truth(v) if as_unknown(v).is_none() => operate::truthy(store, mem, v),
        _ => None,
    };
    if let Some(yes) = at_hand {
        return if yes { Decided::Yes } else { Decided::No };
    }
    let answer = match question.known(mem) {
        Some(Question::Compare(compare, a, b)) if by_machine(store, mem, compare, a, b) => None,
        // A comparison that throws is the machine's to throw.
        Some(question) => question.of_known(store, mem).ok(),
        None if wants_primitive(mem, *question) => None,
        None => unknown::ask(store, mem, path, *question),
    };
    match answer {
        Some(true) => Decided::Yes,
        Some(false) => Decided::No,
        None => Decided::Not,
    }
}

/// Whether a question compares an unknown with an object that is converted first.
pub fn wants_primitive(mem: &Mem, question: Question) -> bool {
    let Question::Compare(compare, a, b) = question else {
        return false;
    };
    let strict = matches!(compare, Compare::StrictEqual | Compare::StrictNotEqual);
    let is_object =
        |v| unknown::known(mem, v).is_some_and(|v| matches!(operate::kind(v), Kind::Object(_)));
    !strict && (is_object(a) || is_object(b))
}

/// The result of a comparison, or none where a machine finds it.
#[inline(never)]
pub fn compared(
    store: &Store,
    mem: &mut Mem,
    compare: Compare,
    a: Value,
    b: Value,
) -> Option<Value> {
    if let Some(yes) = operate::at_hand(store, mem, compare, a, b) {
        return Some(Value::boolean(yes));
    }
    match Question::Compare(compare, a, b).known(mem) {
        Some(Question::Compare(compare, a, b)) if by_machine(store, mem, compare, a, b) => None,
        None if wants_primitive(mem, Question::Compare(compare, a, b)) => None,
        // A comparison that throws is the machine's to throw.
        Some(question) => question.of_known(store, mem).ok().map(Value::boolean),
        None => {
            let question = Question::Compare(compare, a, b);
            Some(unknown::answer(store, mem, question, false))
        }
    }
}

/// Whether a value that is no number equals another only if it is the same: no BigInt, no unknown and no text made at run
/// time.
#[inline(always)]
pub fn plain(v: Value) -> bool {
    const _: () = assert!(
        tag::BIGINT == 2 && tag::ENVIRONMENT == 3 && tag::UNKNOWN == 4 && tag::TEXT == 5,
        "the tags are asked for as one range"
    );
    v.tag().wrapping_sub(tag::BIGINT) > 3
}
