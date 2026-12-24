//! The interpreter. It keeps nothing between two instructions but the frame: a rest writes where the function goes on
//! into it, and any world of the instance can be run from there, by any thread.

use crate::code::{Code, Compare, Math, Op, Reg, cell};
use crate::object::{Class, Environment, More, Object, ObjectValue, Realm, array, function, tag};
use crate::store::{ENUMERABLE, Name, PLAIN, ShapeId, Store, WRITABLE};
use renderer_base::Work;
use renderer_heap::{FRAME, List, Mem, Ref, Stack, Value};
use std::cmp::Ordering;

/// Why the interpreter came back.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Rest {
    /// The work given is done.
    Quantum,
    /// Enough was made for a trace.
    Full,
    /// The first frame returned.
    Done(Value),
    /// Nothing caught what was thrown.
    Thrown(Value),
}

/// What a property site met last: a thread's own, so that a path cannot tell whether it stood.
#[derive(Clone, Copy)]
struct Seen {
    shape: ShapeId,
    how: How,
    cell: u32,
    /// For a property of a prototype: the object's prototype, and the prototype's own if the property is there.
    first: Ref<Object>,
    first_shape: ShapeId,
    second: Ref<Object>,
    second_shape: ShapeId,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum How {
    Nothing,
    Own,
    First,
    Second,
    /// The key was added, which led to the shape in `first_shape`.
    Added,
}

const NO_SHAPE: ShapeId = ShapeId(u32::MAX);
const UNSEEN: Seen = Seen {
    shape: NO_SHAPE,
    how: How::Nothing,
    cell: 0,
    first: Ref::NONE,
    first_shape: NO_SHAPE,
    second: Ref::NONE,
    second_shape: NO_SHAPE,
};

/// The interpreter of a thread: the store it reads and what it remembers of it.
pub struct Interpreter<'s> {
    pub store: &'s Store,
    seen: Vec<Seen>,
    /// The shapes every function, array and object without keys begins with.
    roots: [ShapeId; 4],
    /// What `print` was given.
    pub printed: Vec<String>,
}

/// A native function: the arguments, and `this` before them, lie in the cells of the caller's frame.
type Native = fn(&mut Interpreter<'_>, &mut Mem, &[Value]) -> Value;
const NATIVES: &[(Name, Native)] = &[(Name::PRINT, |interpreter, mem, arguments| {
    let texts: Vec<_> = arguments[1..]
        .iter()
        .map(|v| interpreter.show(mem, *v))
        .collect();
    interpreter.printed.push(texts.join(" "));
    Value::UNDEFINED
})];

fn ints(v: f64) -> i32 {
    // ECMAScript §7.1.6 ToInt32: modulo 2^32.
    if v.is_finite() && v.abs() < 2f64.powi(63) {
        v as i64 as i32
    } else if v.is_finite() {
        let m = v.trunc() % 2f64.powi(32);
        (if m < 0.0 { m + 2f64.powi(32) } else { m }) as u32 as i32
    } else {
        0
    }
}

fn arithmetic(math: Math, a: f64, b: f64) -> Value {
    let (x, y) = (ints(a), ints(b));
    match math {
        Math::Add => Value::number(a + b),
        Math::Sub => Value::number(a - b),
        Math::Mul => Value::number(a * b),
        Math::Div => Value::number(a / b),
        Math::Mod => Value::number(a % b),
        Math::Exp => panic!(
            "ECMAScript §6.1.6.1.3 Number::exponentiate is not built: port fdlibm's pow, as Chromium runs it"
        ),
        Math::And => Value::int(x & y),
        Math::Or => Value::int(x | y),
        Math::Xor => Value::int(x ^ y),
        Math::Shl => Value::int(x.wrapping_shl(y as u32)),
        Math::Sar => Value::int(x.wrapping_shr(y as u32)),
        Math::Shr => Value::number(f64::from((x as u32).wrapping_shr(y as u32))),
    }
}

impl<'s> Interpreter<'s> {
    pub fn new(store: &'s Store) -> Interpreter<'s> {
        let ordinary = store.root(0);
        let mut function = store.root(function::OWN);
        for (name, attributes) in [
            (Name::LENGTH, 4),
            (Name::NAME, 4),
            (Name::PROTOTYPE, WRITABLE),
        ] {
            function = store.grown(function, name, attributes);
        }
        let array = store.root(array::OWN);
        let prototype = store.grown(ordinary, Name::CONSTRUCTOR, PLAIN & !ENUMERABLE);
        Interpreter {
            store,
            seen: Vec::new(),
            roots: [ordinary, function, array, prototype],
            printed: Vec::new(),
        }
    }

    /// ECMAScript §9.3.1 InitializeHostDefinedRealm ( ), with the few intrinsics that are built.
    pub fn realm(&self, mem: &mut Mem) -> Ref<Realm> {
        let ordinary = self.roots[0];
        let (object_prototype, _) = Object::make(mem, Class::Ordinary, ordinary, Ref::NONE, 8);
        let under =
            |mem: &mut Mem, prototype| Object::make(mem, Class::Ordinary, ordinary, prototype, 4).0;
        let function_prototype = under(mem, object_prototype);
        let array_prototype = under(mem, object_prototype);
        let error_prototype = under(mem, object_prototype);
        let type_error_prototype = under(mem, error_prototype);
        let reference_error_prototype = under(mem, error_prototype);
        let global = under(mem, object_prototype);
        for (prototype, name) in [
            (error_prototype, Name::ERROR),
            (type_error_prototype, Name::TYPE_ERROR),
            (reference_error_prototype, Name::REFERENCE_ERROR),
        ] {
            self.define(
                mem,
                prototype,
                Name::NAME,
                Value::name(name.0),
                PLAIN & !ENUMERABLE,
            );
        }
        for (i, (name, _)) in NATIVES.iter().enumerate() {
            let shape = self.store.root(1);
            let (r, native) = Object::make(mem, Class::Native, shape, function_prototype, 2);
            *native.near_mut(0).expect("a new object's first cell") = Value::int(i as i32);
            self.define(mem, global, *name, Value::object(r), PLAIN & !ENUMERABLE);
        }
        let (r, realm) = mem.make::<Realm>(0);
        realm.global = global;
        realm.object_prototype = object_prototype;
        realm.function_prototype = function_prototype;
        realm.array_prototype = array_prototype;
        realm.error_prototype = error_prototype;
        realm.type_error_prototype = type_error_prototype;
        realm.reference_error_prototype = reference_error_prototype;
        r
    }

    /// Puts the frame of the script `code` on an empty stack, where `run` finds it.
    pub fn enter(&self, mem: &mut Mem, stack: &mut Stack, realm: Ref<Realm>, code: u32) {
        let function = self.closure(mem, realm, code, Ref::NONE);
        stack.push(
            mem,
            self.store.code(code).frame as usize,
            Value::UNDEFINED,
            0,
            0,
            1,
        );
        let frame = stack.frame();
        frame[cell::PC as usize] = Value::int(0);
        frame[cell::ENVIRONMENT as usize] = environment(Ref::NONE);
        frame[cell::FUNCTION as usize] = Value::object(function);
        frame[cell::THIS as usize] = Value::object(mem.get(realm).global);
    }

    fn closure(
        &self,
        mem: &mut Mem,
        realm: Ref<Realm>,
        code: u32,
        outer: Ref<Environment>,
    ) -> Ref<Object> {
        let prototype = mem.get(realm).function_prototype;
        let (r, object) = Object::make(
            mem,
            Class::Function,
            self.roots[1],
            prototype,
            function::ROOM,
        );
        *object.near_mut(function::CODE).expect("room for its own") = Value::int(code as i32);
        *object
            .near_mut(function::ENVIRONMENT)
            .expect("room for its own") = environment(outer);
        r
    }

    /// The cell of an own data property, whose value is a hole while nobody asked for it.
    fn own(&self, mem: &Mem, r: Ref<Object>, name: Name) -> Option<u32> {
        self.store
            .find(mem.get(r).shape(), name)
            .map(|(cell, _)| cell)
    }

    /// Adds or overwrites an own property.
    fn define(&self, mem: &mut Mem, r: Ref<Object>, name: Name, value: Value, attributes: u8) {
        let shape = mem.get(r).shape();
        let cell = match self.store.find(shape, name) {
            Some((cell, _)) => cell,
            None => {
                let grown = self.store.grown(shape, name, attributes);
                Object::set_shape(mem, r, grown);
                self.store.shape(grown).cells - 1
            }
        };
        Object::set_cell(mem, r, cell, value);
    }

    /// The value of a cell the engine fills when it is first asked for: ECMAScript §10.2.9 SetFunctionName, §10.2.10
    /// SetFunctionLength and §10.2.5 MakeConstructor, whose results the function's code says.
    #[cold]
    fn fill(&self, mem: &mut Mem, realm: Ref<Realm>, r: Ref<Object>, index: u32) -> Value {
        let object = mem.get(r);
        assert!(
            object.is(Class::Function),
            "only a function has cells that are filled when they are asked for"
        );
        let code = object
            .near(function::CODE)
            .and_then(Value::as_int)
            .expect("a function has its code");
        let code = self.store.code(code as u32);
        let value = match index {
            function::LENGTH => Value::int(i32::from(code.parameters)),
            function::NAME => Value::name(code.name.0),
            function::PROTOTYPE if code.arrow => Value::UNDEFINED,
            function::PROTOTYPE => {
                let above = mem.get(realm).object_prototype;
                let (prototype, new) = Object::make(mem, Class::Ordinary, self.roots[3], above, 4);
                *new.near_mut(0).expect("a new object's first cell") = Value::object(r);
                Value::object(prototype)
            }
            _ => panic!(
                "a hole in the cell {index} of a function: only its own three are filled late"
            ),
        };
        Object::set_cell(mem, r, index, value);
        value
    }

    /// ECMAScript §10.1.8.1 OrdinaryGet ( O, P, Receiver ), for data properties, and what the site remembers of it.
    #[inline(never)]
    fn get(
        &mut self,
        mem: &mut Mem,
        realm: Ref<Realm>,
        from: Ref<Object>,
        name: Name,
        site: u32,
    ) -> Option<Value> {
        let shape = mem.get(from).shape();
        let (mut at, mut depth) = (from, 0);
        let mut first = (Ref::NONE, NO_SHAPE);
        loop {
            let object = mem.get(at);
            if depth == 1 {
                first = (at, object.shape());
            }
            if object.is(Class::Array) && name == Name::LENGTH {
                return Some(Value::number(f64::from(elements(mem, at).len())));
            }
            if let Some(cell) = self.own(mem, at, name) {
                let value = Object::cell(mem, at, cell);
                if value == Value::HOLE {
                    return Some(self.fill(mem, realm, at, cell));
                }
                self.seen[site as usize] = Seen {
                    shape,
                    how: [How::Own, How::First, How::Second]
                        .get(depth)
                        .copied()
                        .unwrap_or(How::Nothing),
                    cell,
                    first: first.0,
                    first_shape: first.1,
                    second: at,
                    second_shape: mem.get(at).shape(),
                };
                return Some(value);
            }
            at = object.prototype.some()?;
            depth += 1;
        }
    }

    /// ECMAScript §10.1.9.2 OrdinarySetWithOwnDescriptor ( O, P, V, Receiver, ownDesc ) for data properties.
    ///
    /// Residual: attributes are not asked, since nothing built makes a property that is not writable. The diff that
    /// builds Object.defineProperty asks them here; until then an assignment to a read-only property would succeed.
    #[inline(never)]
    fn set(&mut self, mem: &mut Mem, r: Ref<Object>, name: Name, value: Value, site: u32) {
        let shape = mem.get(r).shape();
        let mut seen = Seen { shape, ..UNSEEN };
        if let Some((cell, _)) = self.store.find(shape, name) {
            (seen.how, seen.cell) = (How::Own, cell);
        } else {
            let grown = self.store.grown(shape, name, PLAIN);
            (seen.how, seen.cell, seen.first_shape) =
                (How::Added, self.store.shape(grown).cells - 1, grown);
            Object::set_shape(mem, r, grown);
        }
        Object::set_cell(mem, r, seen.cell, value);
        self.seen[site as usize] = seen;
    }

    /// An Error of the realm with `text` as its message: ECMAScript §20.5.6 NativeError Object Structure.
    #[cold]
    fn error(&self, mem: &mut Mem, prototype: Ref<Object>, text: &str) -> Value {
        let (r, _) = Object::make(mem, Class::Error, self.roots[0], prototype, 2);
        let message = Value::name(self.store.name(text).0);
        self.define(mem, r, Name::MESSAGE, message, PLAIN & !ENUMERABLE);
        Value::object(r)
    }

    fn type_error(&self, mem: &mut Mem, realm: Ref<Realm>, text: &str) -> Value {
        let prototype = mem.get(realm).type_error_prototype;
        self.error(mem, prototype, text)
    }

    /// ECMAScript §7.1.17 ToString ( argument ) of what is built, for `print` and messages.
    fn show(&self, mem: &Mem, v: Value) -> String {
        if let Some(v) = v.as_int() {
            return v.to_string();
        }
        if let Some(v) = v.as_double() {
            return number_text(v);
        }
        if let Some(name) = v.as_name() {
            return self.store.text(Name(name)).to_owned();
        }
        if let Some(r) = v.as_object() {
            if mem.get(r).is(Class::Error) {
                let part = |name| {
                    let mut at = Some(r);
                    while let Some(r) = at {
                        if let Some(cell) = self.own(mem, r, name) {
                            return self.show(mem, Object::cell(mem, r, cell));
                        }
                        at = mem.get(r).prototype.some();
                    }
                    String::new()
                };
                return format!("{}: {}", part(Name::NAME), part(Name::MESSAGE));
            }
            return "[object Object]".to_owned();
        }
        match v {
            Value::UNDEFINED => "undefined",
            Value::NULL => "null",
            Value::TRUE => "true",
            Value::FALSE => "false",
            _ => panic!("{v:?} is no value of script"),
        }
        .to_owned()
    }

    fn truthy(&self, v: Value) -> bool {
        match v {
            Value::TRUE => true,
            Value::FALSE | Value::UNDEFINED | Value::NULL => false,
            v => {
                if let Some(v) = v.as_number() {
                    return v != 0.0 && !v.is_nan();
                }
                v.as_name() != Some(Name::EMPTY.0)
            }
        }
    }

    /// ECMAScript §7.1.4 ToNumber ( argument ) of a value that is no object.
    fn number(&self, v: Value) -> f64 {
        if let Some(v) = v.as_number() {
            return v;
        }
        match v {
            Value::UNDEFINED => f64::NAN,
            Value::NULL | Value::FALSE => 0.0,
            Value::TRUE => 1.0,
            _ => panic!(
                "ECMAScript §7.1.4 ToNumber of {v:?} is not built: StringToNumber, and ToPrimitive as a step machine"
            ),
        }
    }

    /// The operator on values that are not both int32s.
    #[inline(never)]
    fn math(&self, math: Math, a: Value, b: Value) -> Value {
        if math == Math::Add && (a.as_name().is_some() || b.as_name().is_some()) {
            panic!(
                "ECMAScript §13.15.3 ApplyStringOrNumericBinaryOperator on texts is not built: a text record of the heap"
            );
        }
        arithmetic(math, self.number(a), self.number(b))
    }

    /// ECMAScript §7.2.15 IsStrictlyEqual ( x, y ).
    fn strict_equal(&self, a: Value, b: Value) -> bool {
        match (a.as_number(), b.as_number()) {
            (Some(a), Some(b)) => a == b,
            _ => a == b,
        }
    }

    #[inline(never)]
    fn compare(&self, compare: Compare, a: Value, b: Value) -> bool {
        let order = |a: Value, b: Value| {
            if a.as_name().is_some() && b.as_name().is_some() {
                panic!(
                    "ECMAScript §7.2.13 IsLessThan of two texts is not built: compare their code units"
                );
            }
            self.number(a).partial_cmp(&self.number(b))
        };
        match compare {
            Compare::Less => order(a, b) == Some(Ordering::Less),
            Compare::Greater => order(a, b) == Some(Ordering::Greater),
            Compare::LessEqual => matches!(order(a, b), Some(Ordering::Less | Ordering::Equal)),
            Compare::GreaterEqual => {
                matches!(order(a, b), Some(Ordering::Greater | Ordering::Equal))
            }
            Compare::StrictEqual => self.strict_equal(a, b),
            Compare::StrictNotEqual => !self.strict_equal(a, b),
            Compare::Equal | Compare::NotEqual => {
                let nullish = |v| v == Value::UNDEFINED || v == Value::NULL;
                let equal = if nullish(a) || nullish(b) {
                    nullish(a) && nullish(b)
                } else if a.as_boolean().is_some() || b.as_boolean().is_some() {
                    self.number(a) == self.number(b)
                } else {
                    self.strict_equal(a, b)
                };
                equal == (compare == Compare::Equal)
            }
        }
    }

    fn type_of(&self, mem: &Mem, v: Value) -> Name {
        if v.as_number().is_some() {
            return Name::NUMBER;
        }
        if v.as_name().is_some() {
            return Name::STRING;
        }
        match v {
            Value::UNDEFINED => Name::UNDEFINED,
            Value::TRUE | Value::FALSE => Name::BOOLEAN,
            v => match v.as_object() {
                Some(r) if mem.get(r).is_callable() => Name::FUNCTION,
                _ => Name::OBJECT,
            },
        }
    }

    /// Runs the world's frames until the work given is done, enough was made for a trace, or no frame is left.
    pub fn run(
        &mut self,
        mem: &mut Mem,
        stack: &mut Stack,
        realm: Ref<Realm>,
        work: &mut Work,
    ) -> Rest {
        self.seen.resize(self.store.site_count(), UNSEEN);
        let store = self.store;
        // Counted here and charged at the rest, so that the count stays in a register of the machine.
        let begun = work.left();
        let mut left = begun;
        let mut code: &Code = store.code(running(mem, stack.frame()));
        let mut frame: &mut [Value; FRAME] = stack.frame();
        let mut pc = frame[cell::PC as usize]
            .as_int()
            .expect("a frame says where it goes on") as usize;

        macro_rules! rest {
            ($why:expr) => {{
                frame[cell::PC as usize] = Value::int(pc as i32);
                work.charge((begun - left) as u64);
                return $why;
            }};
        }
        // Goes on in the frame that runs now, at the place it says.
        macro_rules! resume {
            () => {{
                frame = stack.frame();
                code = store.code(running(mem, frame));
                pc = frame[cell::PC as usize]
                    .as_int()
                    .expect("a frame says where it goes on") as usize;
            }};
        }
        // ECMAScript §6.2.4 The Completion Record Specification Type: looks for the handler of a throw, frame by frame.
        macro_rules! throw {
            ($value:expr) => {{
                let value = $value;
                loop {
                    let at = pc as u32 - 1;
                    if let Some(handler) = code.handlers.iter().find(|h| h.from <= at && at < h.to)
                    {
                        frame[handler.value as usize] = value;
                        pc = handler.at as usize;
                        break;
                    }
                    let first = stack.at_first();
                    stack.pop(mem);
                    if first {
                        work.charge((begun - left) as u64);
                        return Rest::Thrown(value);
                    }
                    resume!();
                }
                continue;
            }};
        }
        macro_rules! type_error {
            ($($text:tt)*) => { throw!(self.type_error(mem, realm, &format!($($text)*))) };
        }
        macro_rules! jump {
            ($when:expr, $at:expr) => {
                if $when {
                    pc = $at as usize;
                }
            };
        }
        macro_rules! at {
            ($reg:expr) => {
                frame[$reg as usize]
            };
        }
        // After an instruction that made records.
        macro_rules! made {
            () => {
                if mem.full() {
                    rest!(Rest::Full);
                }
            };
        }

        loop {
            if left <= 0 {
                rest!(Rest::Quantum);
            }
            left -= 1;
            let op = code.ops[pc];
            pc += 1;
            match op {
                Op::Move { to, from } => at!(to) = at!(from),
                Op::Int { to, value } => at!(to) = Value::int(value),
                Op::Constant { to, index } => at!(to) = code.constants[index as usize],

                Op::Add { to, a, b } => {
                    let (a, b) = (at!(a), at!(b));
                    at!(to) = match Value::ints(a, b).and_then(|(a, b)| a.checked_add(b)) {
                        Some(v) => Value::int(v),
                        None => match (a.as_number(), b.as_number()) {
                            (Some(a), Some(b)) => Value::number(a + b),
                            _ => self.math(Math::Add, a, b),
                        },
                    };
                }
                Op::Sub { to, a, b } => {
                    let (a, b) = (at!(a), at!(b));
                    at!(to) = match Value::ints(a, b).and_then(|(a, b)| a.checked_sub(b)) {
                        Some(v) => Value::int(v),
                        None => match (a.as_number(), b.as_number()) {
                            (Some(a), Some(b)) => Value::number(a - b),
                            _ => self.math(Math::Sub, a, b),
                        },
                    };
                }
                Op::Mul { to, a, b } => {
                    let (a, b) = (at!(a), at!(b));
                    at!(to) = match (a.as_number(), b.as_number()) {
                        (Some(a), Some(b)) => Value::number(a * b),
                        _ => self.math(Math::Mul, a, b),
                    };
                }
                Op::Math { math, to, a, b } => {
                    let (a, b) = (at!(a), at!(b));
                    at!(to) = match (Value::ints(a, b), math) {
                        (Some((a, b)), Math::And) => Value::int(a & b),
                        (Some((a, b)), Math::Or) => Value::int(a | b),
                        (Some((a, b)), Math::Xor) => Value::int(a ^ b),
                        _ => self.math(math, a, b),
                    };
                }
                Op::AddInt { to, a, value } => {
                    let a = at!(a);
                    at!(to) = match a.as_int().and_then(|a| a.checked_add(value)) {
                        Some(v) => Value::int(v),
                        None => self.math(Math::Add, a, Value::int(value)),
                    };
                }
                Op::SubInt { to, a, value } => {
                    let a = at!(a);
                    at!(to) = match a.as_int().and_then(|a| a.checked_sub(value)) {
                        Some(v) => Value::int(v),
                        None => self.math(Math::Sub, a, Value::int(value)),
                    };
                }
                Op::MathInt { math, to, a, value } => {
                    let a = at!(a);
                    at!(to) = match (a.as_int(), math) {
                        (Some(a), Math::Or) => Value::int(a | value),
                        (Some(a), Math::And) => Value::int(a & value),
                        (Some(a), Math::Shr) if a >= 0 => Value::int(a.wrapping_shr(value as u32)),
                        (Some(a), Math::Sar) => Value::int(a.wrapping_shr(value as u32)),
                        (Some(a), Math::Shl) => Value::int(a.wrapping_shl(value as u32)),
                        _ => self.math(math, a, Value::int(value)),
                    };
                }
                Op::Compare { compare, to, a, b } => {
                    at!(to) = Value::boolean(self.compare(compare, at!(a), at!(b)));
                }
                Op::Not { to, a } => at!(to) = Value::boolean(!self.truthy(at!(a))),
                Op::Negate { to, a } => at!(to) = Value::number(-self.number(at!(a))),
                Op::ToNumber { to, a } => {
                    let a = at!(a);
                    at!(to) = if a.as_number().is_some() {
                        a
                    } else {
                        Value::number(self.number(a))
                    };
                }
                Op::BitNot { to, a } => at!(to) = Value::int(!ints(self.number(at!(a)))),
                Op::TypeOf { to, a } => at!(to) = Value::name(self.type_of(mem, at!(a)).0),

                Op::Jump { at } => pc = at as usize,
                Op::JumpTrue { a, at } => {
                    let a = at!(a);
                    jump!(
                        a == Value::TRUE || (a != Value::FALSE && self.truthy(a)),
                        at
                    );
                }
                Op::JumpFalse { a, at } => {
                    let a = at!(a);
                    jump!(
                        a == Value::FALSE || (a != Value::TRUE && !self.truthy(a)),
                        at
                    );
                }
                Op::JumpLess { a, b, at } => {
                    let (a, b) = (at!(a), at!(b));
                    let less = match Value::ints(a, b) {
                        Some((a, b)) => a < b,
                        None => self.compare(Compare::Less, a, b),
                    };
                    jump!(less, at);
                }
                Op::JumpNotLess { a, b, at } => {
                    let (a, b) = (at!(a), at!(b));
                    let less = match Value::ints(a, b) {
                        Some((a, b)) => a < b,
                        None => self.compare(Compare::Less, a, b),
                    };
                    jump!(!less, at);
                }
                Op::JumpStrictEqual { a, b, at } => jump!(self.strict_equal(at!(a), at!(b)), at),
                Op::JumpNotStrictEqual { a, b, at } => {
                    jump!(!self.strict_equal(at!(a), at!(b)), at)
                }
                Op::JumpNullish { a, at } => {
                    jump!(at!(a) == Value::UNDEFINED || at!(a) == Value::NULL, at)
                }
                Op::JumpIf { compare, a, b, at } => {
                    jump!(self.compare(compare, at!(a), at!(b)), at)
                }
                Op::JumpUnless { compare, a, b, at } => {
                    jump!(!self.compare(compare, at!(a), at!(b)), at)
                }

                Op::Initialized { a, name } => {
                    if at!(a) == Value::HOLE {
                        let name = code.constants[name as usize];
                        throw!(self.early(mem, realm, name));
                    }
                }
                Op::ConstantAssigned => type_error!("Assignment to constant variable."),
                Op::GetGlobal { to, site } | Op::GetGlobalOrUndefined { to, site } => {
                    let global = mem.get(realm).global;
                    let name = code.sites[site as usize].name;
                    match self.get(mem, realm, global, name, code.first_site + site) {
                        Some(value) => at!(to) = value,
                        None if matches!(op, Op::GetGlobalOrUndefined { .. }) => {
                            at!(to) = Value::UNDEFINED
                        }
                        None => {
                            let prototype = mem.get(realm).reference_error_prototype;
                            throw!(self.error(
                                mem,
                                prototype,
                                &format!("{} is not defined", store.text(name))
                            ));
                        }
                    }
                }
                Op::SetGlobal { value, site } => {
                    let global = mem.get(realm).global;
                    self.set(
                        mem,
                        global,
                        code.sites[site as usize].name,
                        at!(value),
                        code.first_site + site,
                    );
                }
                Op::DeclareGlobal { site } => {
                    let global = mem.get(realm).global;
                    let name = code.sites[site as usize].name;
                    if self.own(mem, global, name).is_none() {
                        self.define(mem, global, name, Value::UNDEFINED, WRITABLE | ENUMERABLE);
                    }
                }

                Op::PushEnvironment { cells } => {
                    let outer = environment_of(at!(cell::ENVIRONMENT));
                    let (r, new) = mem.make::<Environment>(cells as usize);
                    new.outer = outer;
                    at!(cell::ENVIRONMENT) = environment(r);
                    made!();
                }
                Op::PopEnvironment => {
                    at!(cell::ENVIRONMENT) =
                        environment(mem.get(environment_of(at!(cell::ENVIRONMENT))).outer);
                }
                Op::CopyEnvironment => {
                    let old = environment_of(at!(cell::ENVIRONMENT));
                    let count = mem.get(old).cells.len();
                    let (r, _) = mem.make::<Environment>(count);
                    let mut cells = [Value::HOLE; 32];
                    let from = mem.get(old);
                    let outer = from.outer;
                    cells[..count].copy_from_slice(&from.cells);
                    let new = mem.edit(r);
                    new.outer = outer;
                    new.cells.copy_from_slice(&cells[..count]);
                    at!(cell::ENVIRONMENT) = environment(r);
                    made!();
                }
                Op::GetCell { to, up, index } => {
                    let mut r = environment_of(at!(cell::ENVIRONMENT));
                    for _ in 0..up {
                        r = mem.get(r).outer;
                    }
                    let value = mem.get(r).cells[index as usize];
                    if value == Value::HOLE {
                        throw!(self.early(mem, realm, Value::name(Name::EMPTY.0)));
                    }
                    at!(to) = value;
                }
                Op::SetCell { value, up, index } | Op::InitCell { value, up, index } => {
                    let mut r = environment_of(at!(cell::ENVIRONMENT));
                    for _ in 0..up {
                        r = mem.get(r).outer;
                    }
                    let value = at!(value);
                    let place = &mut mem.edit(r).cells[index as usize];
                    if *place == Value::HOLE && matches!(op, Op::SetCell { .. }) {
                        throw!(self.early(mem, realm, Value::name(Name::EMPTY.0)));
                    }
                    *place = value;
                }

                Op::GetProperty { to, object, site } => {
                    let from = at!(object);
                    let slot = (code.first_site + site) as usize;
                    if let Some(r) = from.as_object() {
                        let object = mem.get(r);
                        let seen = &self.seen[slot];
                        if object.shape() == seen.shape {
                            let found = match seen.how {
                                How::Own => object.near(seen.cell),
                                How::First if object.prototype == seen.first => {
                                    let first = mem.get(seen.first);
                                    if first.shape() == seen.first_shape {
                                        first.near(seen.cell)
                                    } else {
                                        None
                                    }
                                }
                                How::Second if object.prototype == seen.first => {
                                    let first = mem.get(seen.first);
                                    if first.shape() == seen.first_shape
                                        && first.prototype == seen.second
                                    {
                                        let second = mem.get(seen.second);
                                        if second.shape() == seen.second_shape {
                                            second.near(seen.cell)
                                        } else {
                                            None
                                        }
                                    } else {
                                        None
                                    }
                                }
                                _ => None,
                            };
                            if let Some(value) = found.filter(|v| *v != Value::HOLE) {
                                at!(to) = value;
                                continue;
                            }
                        }
                        let name = code.sites[site as usize].name;
                        at!(to) = self
                            .get(mem, realm, r, name, slot as u32)
                            .unwrap_or(Value::UNDEFINED);
                        made!();
                    } else {
                        let name = store.text(code.sites[site as usize].name);
                        if from == Value::UNDEFINED || from == Value::NULL {
                            let from = self.show(mem, from);
                            type_error!("Cannot read properties of {from} (reading '{name}')");
                        }
                        panic!(
                            "ECMAScript §6.2.5.5 GetValue of `{name}` of the primitive {from:?} is not built: its prototypes"
                        );
                    }
                }
                Op::SetProperty {
                    object,
                    value,
                    site,
                } => {
                    let (into, value) = (at!(object), at!(value));
                    let slot = (code.first_site + site) as usize;
                    if let Some(r) = into.as_object() {
                        let seen = self.seen[slot];
                        if mem.get(r).shape() == seen.shape {
                            let object = mem.edit(r);
                            if let Some(cell) = object.near_mut(seen.cell) {
                                *cell = value;
                                if seen.how == How::Added {
                                    object.reshape(seen.first_shape);
                                }
                                continue;
                            }
                        }
                        self.set(mem, r, code.sites[site as usize].name, value, slot as u32);
                        made!();
                    } else if into == Value::UNDEFINED || into == Value::NULL {
                        let (into, name) = (
                            self.show(mem, into),
                            store.text(code.sites[site as usize].name),
                        );
                        type_error!("Cannot set properties of {into} (setting '{name}')");
                    }
                }
                Op::GetItem { to, object, key } => {
                    let (from, key) = (at!(object), at!(key));
                    let Some(r) = from.as_object() else {
                        panic!(
                            "ECMAScript §13.3.3 EvaluatePropertyAccessWithExpressionKey on {from:?} is not built"
                        );
                    };
                    let Some(index) = key
                        .as_int()
                        .filter(|i| *i >= 0 && mem.get(r).is(Class::Array))
                    else {
                        panic!(
                            "ECMAScript §7.1.19 ToPropertyKey of {key:?} is not built: names found at run time"
                        );
                    };
                    at!(to) = match elements(mem, r).get(mem, index as u32) {
                        Some(Value::HOLE) | None => Value::UNDEFINED,
                        Some(value) => value,
                    };
                }
                Op::SetItem { object, key, value } => {
                    let (into, key, value) = (at!(object), at!(key), at!(value));
                    let index = key.as_int().filter(|i| *i >= 0).map(|i| i as u32);
                    let r = into.as_object().filter(|r| mem.get(*r).is(Class::Array));
                    let (Some(r), Some(index)) = (r, index) else {
                        panic!(
                            "ECMAScript §7.1.19 ToPropertyKey of {key:?} is not built: names found at run time"
                        );
                    };
                    let list = elements(mem, r);
                    match index.cmp(&list.len()) {
                        Ordering::Less => list.set(mem, index, value),
                        Ordering::Equal => {
                            push(mem, r, value);
                            made!();
                        }
                        Ordering::Greater => {
                            panic!(
                                "ECMAScript §10.4.2.1 [[DefineOwnProperty]] past an array's end is not built: sparse elements"
                            )
                        }
                    }
                }
                Op::Object { to, from, literal } => {
                    let literal = &code.literals[literal as usize];
                    let slot = (code.first_site + literal.site) as usize;
                    let mut shape = self.seen[slot].shape;
                    if shape == NO_SHAPE {
                        shape = literal.names.iter().fold(self.roots[0], |shape, name| {
                            store.grown(shape, *name, PLAIN)
                        });
                        self.seen[slot].shape = shape;
                    }
                    let count = literal.names.len();
                    let direct = count.min(28);
                    let prototype = mem.get(realm).object_prototype;
                    let (r, object) =
                        Object::make(mem, Class::Ordinary, shape, prototype, direct.max(1));
                    let values = &frame[from as usize..from as usize + count];
                    object.fill(&values[..direct]);
                    for (i, value) in values.iter().enumerate().skip(direct) {
                        Object::set_cell(mem, r, i as u32, *value);
                    }
                    at!(to) = Value::object(r);
                    made!();
                }
                Op::Array { to, from, count } => {
                    let mut list = List::with_room(mem, u32::from(count).max(3));
                    for value in &frame[from as usize..from as usize + count as usize] {
                        list = list.push(mem, *value);
                    }
                    let elements = More::of(mem, list);
                    let prototype = mem.get(realm).array_prototype;
                    let (r, object) = Object::make(mem, Class::Array, self.roots[2], prototype, 2);
                    object.fill(&[Value::handle::<{ tag::MORE }, _>(elements)]);
                    at!(to) = Value::object(r);
                    made!();
                }
                Op::Push { array, value } => {
                    let r = at!(array).as_object().expect("an array literal's array");
                    push(mem, r, at!(value));
                    made!();
                }

                Op::Closure { to, function } => {
                    let outer = environment_of(at!(cell::ENVIRONMENT));
                    at!(to) = Value::object(self.closure(mem, realm, function, outer));
                    made!();
                }
                Op::Call { to, from, count } => {
                    let callee = at!(from);
                    let object = callee.as_object().map(|r| mem.get(r));
                    if let Some(object) = object.filter(|o| o.is(Class::Function)) {
                        let (Some(id), Some(outer)) = (
                            object.near(function::CODE).and_then(Value::as_int),
                            object.near(function::ENVIRONMENT),
                        ) else {
                            unreachable!("a function has its code and its environment");
                        };
                        at!(cell::PC) = Value::int(pc as i32);
                        code = store.code(id as u32);
                        pc = 0;
                        let given = 2 + count.min(code.parameters) as usize;
                        let function = cell::FUNCTION as usize;
                        stack.push(
                            mem,
                            code.frame as usize,
                            Value::UNDEFINED,
                            from as usize,
                            given,
                            function,
                        );
                        frame = stack.frame();
                        at!(cell::ENVIRONMENT) = outer;
                    } else if let Some(object) = object.filter(|o| o.is(Class::Native)) {
                        let native = object
                            .near(0)
                            .and_then(Value::as_int)
                            .expect("a native has its number");
                        let first = from as usize + 1;
                        let given = &frame[first..first + 1 + count as usize];
                        let value = NATIVES[native as usize].1(self, mem, given);
                        at!(to) = value;
                        made!();
                    } else {
                        let callee = self.show(mem, callee);
                        type_error!("{callee} is not a function");
                    }
                }
                Op::New { from, count, .. } => {
                    let callee = at!(from);
                    let r = callee
                        .as_object()
                        .filter(|r| mem.get(*r).is(Class::Function));
                    let id = r
                        .and_then(|r| mem.get(r).near(function::CODE))
                        .and_then(Value::as_int);
                    let (Some(r), Some(id)) = (r, id.filter(|id| !store.code(*id as u32).arrow))
                    else {
                        let callee = self.show(mem, callee);
                        type_error!("{callee} is not a constructor");
                    };
                    // ECMAScript §10.2.2 [[Construct]] ( argumentsList, newTarget ), step 5: OrdinaryCreateFromConstructor.
                    let mut prototype = Object::cell(mem, r, function::PROTOTYPE);
                    if prototype == Value::HOLE {
                        prototype = self.fill(mem, realm, r, function::PROTOTYPE);
                    }
                    let prototype = prototype
                        .as_object()
                        .unwrap_or_else(|| mem.get(realm).object_prototype);
                    let room = store.code(id as u32).this_room.max(2) as usize;
                    let (this, _) =
                        Object::make(mem, Class::Ordinary, self.roots[0], prototype, room);
                    at!(from + 1) = Value::object(this);
                    let outer = mem
                        .get(r)
                        .near(function::ENVIRONMENT)
                        .expect("a function has its environment");
                    at!(cell::PC) = Value::int(pc as i32);
                    code = store.code(id as u32);
                    pc = 0;
                    let given = 2 + count.min(code.parameters) as usize;
                    let function = cell::FUNCTION as usize;
                    stack.push(
                        mem,
                        code.frame as usize,
                        Value::UNDEFINED,
                        from as usize,
                        given,
                        function,
                    );
                    frame = stack.frame();
                    at!(cell::ENVIRONMENT) = outer;
                    made!();
                }
                Op::Return { a } => {
                    let (value, this) = (at!(a), at!(cell::THIS));
                    let first = stack.at_first();
                    stack.pop(mem);
                    if first {
                        work.charge((begun - left) as u64);
                        return Rest::Done(value);
                    }
                    resume!();
                    // The caller's instruction before the one it goes on at is the call, which says where the result goes.
                    match code.ops[pc - 1] {
                        Op::Call { to, .. } => at!(to) = value,
                        // §10.2.2, step 10: only an object takes the place of the new one.
                        Op::New { to, .. } => {
                            at!(to) = if value.as_object().is_some() {
                                value
                            } else {
                                this
                            }
                        }
                        op => unreachable!("{op:?} calls nothing"),
                    }
                }
                Op::Throw { a } => throw!(at!(a)),
            }
        }
    }

    #[cold]
    fn early(&self, mem: &mut Mem, realm: Ref<Realm>, name: Value) -> Value {
        let name = self
            .store
            .text(Name(name.as_name().expect("a binding's name")));
        let prototype = mem.get(realm).reference_error_prototype;
        self.error(
            mem,
            prototype,
            &format!("Cannot access '{name}' before initialization"),
        )
    }
}

/// The number of the running function's code.
#[inline(always)]
fn running(mem: &Mem, frame: &[Value; FRAME]) -> u32 {
    let function: Reg = cell::FUNCTION;
    let r = frame[function as usize]
        .as_object()
        .expect("a frame names its function");
    mem.get(r)
        .near(function::CODE)
        .and_then(Value::as_int)
        .expect("a function has its code") as u32
}

#[inline(always)]
fn environment(r: Ref<Environment>) -> Value {
    Value::handle::<{ tag::ENVIRONMENT }, _>(r)
}

#[inline(always)]
fn environment_of(v: Value) -> Ref<Environment> {
    v.as_handle::<{ tag::ENVIRONMENT }, _>()
        .expect("a frame names its environment")
}

fn elements(mem: &Mem, r: Ref<Object>) -> List {
    mem.get(elements_of(mem, r)).cells()
}

fn elements_of(mem: &Mem, r: Ref<Object>) -> Ref<More> {
    let own = mem
        .get(r)
        .near(array::ELEMENTS)
        .and_then(|v| v.as_handle::<{ tag::MORE }, More>());
    own.expect("an array names its elements")
}

fn push(mem: &mut Mem, r: Ref<Object>, value: Value) {
    let at = elements_of(mem, r);
    let list = mem.get(at).cells().push(mem, value);
    mem.edit(at).set_cells(list);
}

/// ECMAScript §6.1.6.1.20 Number::toString ( x, radix ) for radix 10: Rust writes the shortest digits that read back as
/// the number, as the section asks, and the form follows from where the point is.
fn number_text(v: f64) -> String {
    if v.is_nan() {
        return "NaN".to_owned();
    }
    if v.is_infinite() {
        return if v > 0.0 { "Infinity" } else { "-Infinity" }.to_owned();
    }
    if v == 0.0 {
        return "0".to_owned();
    }
    let text = format!("{:e}", v.abs());
    let (digits, exponent) = text.split_once('e').expect("Rust writes an exponent");
    let digits = digits.replace('.', "");
    let (k, n) = (
        digits.len() as i32,
        exponent.parse::<i32>().expect("an exponent") + 1,
    );
    let sign = if v < 0.0 { "-" } else { "" };
    if k <= n && n <= 21 {
        format!("{sign}{digits}{}", "0".repeat((n - k) as usize))
    } else if 0 < n && n <= 21 {
        format!("{sign}{}.{}", &digits[..n as usize], &digits[n as usize..])
    } else if -6 < n && n <= 0 {
        format!("{sign}0.{}{digits}", "0".repeat(-n as usize))
    } else {
        let e = n - 1;
        let (first, rest) = digits.split_at(1);
        let point = if rest.is_empty() { "" } else { "." };
        format!(
            "{sign}{first}{point}{rest}e{}{}",
            if e < 0 { '-' } else { '+' },
            e.abs()
        )
    }
}
