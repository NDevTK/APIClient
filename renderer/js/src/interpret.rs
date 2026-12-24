//! The interpreter. It keeps nothing between two instructions but the frame: a rest writes where the function goes on
//! into it, and any world of the instance can be run from there, by any thread.

use crate::object::{Class, Environment, More, Object, ObjectValue, Realm, array, function, tag};
use crate::operate::{self, Kind};
use crate::store::{ENUMERABLE, Name, PLAIN, ShapeId, Store, WRITABLE};
use crate::unknown::{self, Path, Question, as_unknown, ask};
use renderer_base::Work;
use renderer_content::code::{Code, Compare, Math, Op, Reg, cell};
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
    /// The instruction asks what the path has not settled: it runs again once `Path::answer` said how the path goes on.
    /// `likely` is the answer the values' examples give.
    Fork {
        code: u32,
        at: u32,
        likely: Option<bool>,
    },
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
const NATIVES: &[(Name, Native)] = &[
    (Name::PRINT, |interpreter, mem, arguments| {
        let texts: Vec<_> = arguments[1..]
            .iter()
            .map(|v| interpreter.show(mem, *v))
            .collect();
        interpreter.printed.push(texts.join(" "));
        Value::UNDEFINED
    }),
    // `unknown(source, example)`: what a page would read from outside, for a script that has no page.
    (Name::UNKNOWN, |_, mem, arguments| {
        let source = arguments
            .get(1)
            .and_then(|v| v.as_name())
            .expect("a source is named by a text");
        let example = arguments.get(2).copied().unwrap_or(Value::HOLE);
        unknown::from_outside(mem, Name(source), example)
    }),
];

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

    /// A path that has run nothing, in a new realm: ECMAScript §9.3.1 InitializeHostDefinedRealm ( ), with the few
    /// intrinsics that are built.
    pub fn path(&self, mem: &mut Mem) -> Ref<Path> {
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
        let (path, new) = mem.make::<Path>(0);
        new.realm = r;
        path
    }

    /// Puts the frame of the script `code` on an empty stack, where `run` finds it.
    pub fn enter(&self, mem: &mut Mem, stack: &mut Stack, path: Ref<Path>, code: u32) {
        let realm = mem.get(path).realm;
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

    /// What `print` and a message write for a value: ECMAScript §20.5.3.4 Error.prototype.toString for an error, and
    /// otherwise as `text`.
    fn show(&self, mem: &Mem, v: Value) -> String {
        if let Some(r) = as_unknown(v) {
            let source = mem
                .get(r)
                .source()
                .map_or(String::new(), |name| self.store.text(name).to_string());
            let example = unknown::example(mem, v).map_or(String::new(), |v| self.text(v));
            return format!("unknown({source}) {example}").trim_end().to_owned();
        }
        let Some(r) = v.as_object().filter(|r| mem.get(*r).is(Class::Error)) else {
            return self.text(v);
        };
        let part = |name| {
            let mut at = Some(r);
            while let Some(r) = at {
                if let Some(cell) = self.own(mem, r, name) {
                    return self.text(Object::cell(mem, r, cell));
                }
                at = mem.get(r).prototype.some();
            }
            String::new()
        };
        format!("{}: {}", part(Name::NAME), part(Name::MESSAGE))
    }

    /// ECMAScript §7.1.17 ToString ( argument ) of a primitive. An object's own conversion runs the page's code, which only
    /// a step machine can, so an object has one text here whatever it is.
    fn text(&self, v: Value) -> String {
        match operate::kind(v) {
            Kind::Undefined => "undefined".to_owned(),
            Kind::Null => "null".to_owned(),
            Kind::Boolean(v) => v.to_string(),
            Kind::Number(v) => number_text(v),
            Kind::Text(name) => self.store.text(name).to_string(),
            Kind::Object(_) => "[object Object]".to_owned(),
            Kind::Unknown(_) => "[unknown]".to_owned(),
        }
    }

    /// Runs the world's frames until the work given is done, enough was made for a trace, or no frame is left.
    pub fn run(
        &mut self,
        mem: &mut Mem,
        stack: &mut Stack,
        path: Ref<Path>,
        work: &mut Work,
    ) -> Rest {
        let realm = mem.get(path).realm;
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
            ($why:expr) => {
                break Ok($why)
            };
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
        // The answer to a question, or a rest at this instruction for the driver to give one.
        macro_rules! answer {
            ($question:expr) => {{
                let question = $question;
                match ask(mem, path, question) {
                    Some(yes) => yes,
                    None => break Err(question),
                }
            }};
        }
        macro_rules! equal {
            ($a:expr, $b:expr) => {{
                let (a, b) = ($a, $b);
                match (as_unknown(a), as_unknown(b)) {
                    (None, None) => operate::strictly_equal(a, b),
                    _ => answer!(Question::Compare(Compare::StrictEqual, a, b)),
                }
            }};
        }
        // After an instruction that made records.
        macro_rules! made {
            () => {
                if mem.full() {
                    rest!(Rest::Full);
                }
            };
        }

        // Why it rests, or the question it rests at.
        let why = loop {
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
                            _ => apply(mem, Math::Add, a, b),
                        },
                    };
                }
                Op::Sub { to, a, b } => {
                    let (a, b) = (at!(a), at!(b));
                    at!(to) = match Value::ints(a, b).and_then(|(a, b)| a.checked_sub(b)) {
                        Some(v) => Value::int(v),
                        None => match (a.as_number(), b.as_number()) {
                            (Some(a), Some(b)) => Value::number(a - b),
                            _ => apply(mem, Math::Sub, a, b),
                        },
                    };
                }
                Op::Mul { to, a, b } => {
                    let (a, b) = (at!(a), at!(b));
                    at!(to) = match (a.as_number(), b.as_number()) {
                        (Some(a), Some(b)) => Value::number(a * b),
                        _ => apply(mem, Math::Mul, a, b),
                    };
                }
                Op::Math { math, to, a, b } => {
                    let (a, b) = (at!(a), at!(b));
                    at!(to) = match (Value::ints(a, b), math) {
                        (Some((a, b)), Math::And) => Value::int(a & b),
                        (Some((a, b)), Math::Or) => Value::int(a | b),
                        (Some((a, b)), Math::Xor) => Value::int(a ^ b),
                        _ => apply(mem, math, a, b),
                    };
                }
                Op::AddInt { to, a, value } => {
                    let a = at!(a);
                    at!(to) = match a.as_int().and_then(|a| a.checked_add(value)) {
                        Some(v) => Value::int(v),
                        None => apply(mem, Math::Add, a, Value::int(value)),
                    };
                }
                Op::SubInt { to, a, value } => {
                    let a = at!(a);
                    at!(to) = match a.as_int().and_then(|a| a.checked_sub(value)) {
                        Some(v) => Value::int(v),
                        None => apply(mem, Math::Sub, a, Value::int(value)),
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
                        _ => apply(mem, math, a, Value::int(value)),
                    };
                }
                Op::Compare { compare, to, a, b } => {
                    at!(to) = unknown::operate(mem, [at!(a), at!(b)], |_, [a, b]| {
                        Value::boolean(operate::compare(compare, a, b))
                    });
                }
                Op::Not { to, a } => {
                    at!(to) = unknown::operate(mem, [at!(a)], |_, [a]| {
                        Value::boolean(!operate::truthy(a))
                    });
                }
                Op::Negate { to, a } => {
                    // §13.5.5 Unary - Operator: 0 becomes -0, which a product keeps and a difference from 0 loses.
                    at!(to) = apply(mem, Math::Mul, at!(a), Value::int(-1));
                }
                Op::ToNumber { to, a } => {
                    let a = at!(a);
                    at!(to) = match a.as_number() {
                        Some(_) => a,
                        None => unknown::operate(mem, [a], |_, [a]| operate::numeric(a)),
                    };
                }
                Op::BitNot { to, a } => at!(to) = apply(mem, Math::Xor, at!(a), Value::int(-1)),
                Op::TypeOf { to, a } => {
                    at!(to) = unknown::operate(mem, [at!(a)], |mem, [a]| operate::type_of(mem, a));
                }

                Op::Jump { at } => pc = at as usize,
                Op::JumpTrue { a, at } => {
                    let a = at!(a);
                    let truthy =
                        a == Value::TRUE || a != Value::FALSE && answer!(Question::Truth(a));
                    jump!(truthy, at);
                }
                Op::JumpFalse { a, at } => {
                    let a = at!(a);
                    let truthy =
                        a == Value::TRUE || a != Value::FALSE && answer!(Question::Truth(a));
                    jump!(!truthy, at);
                }
                Op::JumpLess { a, b, at } => {
                    let (a, b) = (at!(a), at!(b));
                    let less = match Value::ints(a, b) {
                        Some((a, b)) => a < b,
                        None => answer!(Question::Compare(Compare::Less, a, b)),
                    };
                    jump!(less, at);
                }
                Op::JumpNotLess { a, b, at } => {
                    let (a, b) = (at!(a), at!(b));
                    let less = match Value::ints(a, b) {
                        Some((a, b)) => a < b,
                        None => answer!(Question::Compare(Compare::Less, a, b)),
                    };
                    jump!(!less, at);
                }
                Op::JumpStrictEqual { a, b, at } => {
                    let equal = equal!(at!(a), at!(b));
                    jump!(equal, at);
                }
                Op::JumpNotStrictEqual { a, b, at } => {
                    let equal = equal!(at!(a), at!(b));
                    jump!(!equal, at);
                }
                Op::JumpNullish { a, at } => {
                    let a = at!(a);
                    let nullish = match as_unknown(a) {
                        None => a == Value::UNDEFINED || a == Value::NULL,
                        Some(_) => answer!(Question::Nullish(a)),
                    };
                    jump!(nullish, at);
                }
                Op::JumpIf { compare, a, b, at } => {
                    let yes = answer!(Question::Compare(compare, at!(a), at!(b)));
                    jump!(yes, at);
                }
                Op::JumpUnless { compare, a, b, at } => {
                    let yes = answer!(Question::Compare(compare, at!(a), at!(b)));
                    jump!(!yes, at);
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
                    } else if as_unknown(from).is_some() {
                        let name = code.sites[site as usize].name;
                        at!(to) = self.get_of_unknown(mem, realm, from, name, slot as u32);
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
        };
        let why = why.unwrap_or_else(|question| {
            // The instruction runs again, and is charged then.
            pc -= 1;
            left += 1;
            Rest::Fork {
                code: running(mem, frame),
                at: pc as u32,
                likely: question.likely(mem),
            }
        });
        frame[cell::PC as usize] = Value::int(pc as i32);
        work.charge((begun - left) as u64);
        why
    }

    /// A property of an unknown: another unknown, whose example is the example's property. The page's own run would throw
    /// where the example is undefined or null, which is a question of its own.
    ///
    /// Residual: that question is not asked, so no world shows the throw. The diff that builds the solver's domains asks
    /// it here as `Question::Nullish`; until then a `catch` behind such a read is never seen to run.
    fn get_of_unknown(
        &mut self,
        mem: &mut Mem,
        realm: Ref<Realm>,
        from: Value,
        name: Name,
        site: u32,
    ) -> Value {
        let object = unknown::example(mem, from).and_then(|v| v.as_object());
        let found = object.and_then(|r| self.get(mem, realm, r, name, site));
        let example = found
            .filter(|v| as_unknown(*v).is_none())
            .unwrap_or(Value::HOLE);
        unknown::operate(mem, [from], |_, _| example)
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

/// The operator on values that are not both the numbers its fast form takes.
#[inline(never)]
fn apply(mem: &mut Mem, math: Math, a: Value, b: Value) -> Value {
    unknown::operate(mem, [a, b], |_, [a, b]| operate::math(math, a, b))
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
