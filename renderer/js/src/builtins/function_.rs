//! ECMAScript §20.2 Function Objects.

use crate::builtins::{Home, Native, Role, Run, now, steps, tail};
use crate::call::{Args, Invoke};
use crate::convert::{Unary, integer};
use crate::environment;
use crate::interpret::Interpreter;
use crate::machine::native::{self, A, B, NEW_TARGET, OWN, THIS};
use crate::machine::{Early, Machine, Next, Step};
use crate::need;
use crate::object::{Class, Environment, Object, ObjectValue, Row, function};
use crate::operate;
use crate::property::{Got, Key};
use crate::realm::Intrinsic::{self, FunctionPrototype as PROTOTYPE, *};
use crate::store::{CONFIGURABLE, Name};
use crate::text;
use crate::trace::{self, Of};
use crate::unknown::{self, as_unknown};
use renderer_compile::compiler;
use renderer_content::code::Form;
use renderer_content::source::{Around, Entry, Site};
use renderer_content::tree::FunctionKind;
use renderer_heap::{List, Mem, Ref, Value};
use std::sync::Arc;

/// What Chrome says of the two properties, and of `callee`, where they are not to be read.
pub const RESTRICTED: &str = "'caller', 'callee', and 'arguments' properties may not be accessed on strict mode functions or the arguments objects for calls to them";

/// Function.prototype.caller and .arguments, which the standard allows of plain functions of sloppy code (§17.1 Forbidden Extensions) and of no other
/// (§20.2.3): of the last call of the function that has not ended. Chrome 159 writes nothing there.
fn activation(s: &mut Step<'_, '_>, asked: Of) -> Next {
    if s.stage() == 0 {
        need!(plain(s));
        s.enter(1);
        let function = s.at(THIS);
        return Next::Activation {
            function,
            asked,
            into: OWN,
        };
    }
    match s.at(OWN) {
        Value::HOLE => Next::Gap("the `arguments` of a function that does not name them itself"),
        found => Next::Return(found),
    }
}

/// Whether `this` is a function that has the two.
fn plain(s: &mut Step<'_, '_>) -> Early<()> {
    let r = s.frame[THIS].as_object().map(|r| s.mem.get(r));
    let of = r.filter(|of| of.is(Class::Function));
    let is_plain = of.is_some_and(|of| {
        let number = of.own_cell(function::CODE).as_int().expect("its code") as u32;
        let (source, number) = s.interpreter.store.source_of(number);
        let of = &source.tree.functions[number as usize];
        of.kind == FunctionKind::Normal && !of.strict && !of.generator && !of.is_async
    });
    match is_plain {
        true => Ok(()),
        false => Err(s.type_error(RESTRICTED)),
    }
}

pub const NATIVES: &[Native] = &[
    steps(Global, "Function", 1, 3, |s| dynamic(s, "", Form::Normal))
        .constructor(FunctionConstructor, PROTOTYPE),
    steps(Global, "GeneratorFunction", 1, 3, |s| {
        dynamic(s, "", Form::Generator)
    })
    .role(Role::Abstract(Some(GeneratorFunctionPrototype as Home)))
    .is(GeneratorFunctionConstructor),
    steps(Global, "AsyncFunction", 1, 3, |s| {
        dynamic(s, "async ", Form::Async)
    })
    .role(Role::Abstract(Some(AsyncFunctionPrototype as Home)))
    .is(AsyncFunctionConstructor),
    steps(Global, "AsyncGeneratorFunction", 1, 3, |s| {
        dynamic(s, "async ", Form::AsyncGenerator)
    })
    .role(Role::Abstract(Some(
        AsyncGeneratorFunctionPrototype as Home,
    )))
    .is(AsyncGeneratorFunctionConstructor),
    // §19.2.1 eval ( x ), called as any function is.
    steps(Global, "eval", 1, 0, |s| {
        let given = s.at(A);
        match need!(environment::evaluated(s, given)) {
            Some(text) => s.run_last(Machine::Evaluate, [text]),
            None => match (s.interpreter.store.tables.code_of)(s.mem, given) {
                code if code == given => Next::Return(given),
                code => s.run_last(Machine::Evaluate, [code, Value::HOLE, given]),
            },
        }
    })
    .is(Intrinsic::Eval),
    Native::of(
        PROTOTYPE as Home,
        "apply",
        2,
        Run::Passes(apply_passes, 1, apply),
    ),
    steps(PROTOTYPE, "bind", 1, 3, bind),
    Native::of(
        PROTOTYPE as Home,
        "call",
        1,
        Run::Passes(call_passes, 0, call),
    ),
    now(PROTOTYPE, "toString", 0, to_text),
    steps(PROTOTYPE, "arguments", 0, 1, |s| {
        activation(s, Of::Arguments)
    })
    .getter(),
    steps(PROTOTYPE, "arguments", 1, 0, |s| {
        need!(plain(s));
        Next::Return(Value::UNDEFINED)
    })
    .role(Role::Setter),
    steps(PROTOTYPE, "caller", 0, 1, |s| activation(s, Of::Caller)).getter(),
    steps(PROTOTYPE, "caller", 1, 0, |s| {
        need!(plain(s));
        Next::Return(Value::UNDEFINED)
    })
    .role(Role::Setter),
    // §20.2.3.6 Function.prototype [ %Symbol.hasInstance% ] ( V ).
    steps(PROTOTYPE, "@@hasInstance", 1, 1, |s| match s.stage() {
        0 => s.run(Machine::HasInstance, [s.at(THIS), s.at(A)], OWN, 1),
        _ => Next::Return(s.at(OWN)),
    })
    .role(Role::Fixed(0))
    .is(HasInstance),
];

/// What asks `Tables::may_compile`: §19.2.1.2 HostEnsureCanCompileStrings has the "compilationType" of the first two.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Compiles {
    Eval = 0,
    Function,
    Wasm,
}

/// Asks the host whether the text may be compiled, and the cell gets the text that is; the machine goes on at the stage. `given`: the object
/// that it is the code of, or a hole.
pub fn ask_host(
    s: &mut Step<'_, '_>,
    (text, given): (Value, Value),
    by: Compiles,
    into: usize,
    then: i32,
) -> Next {
    match s.interpreter.store.tables.may_compile {
        Some(machine) => {
            let given = [text, Value::int(by as i32), given];
            s.run(machine, given, into, then)
        }
        None => s.give(into, text, then),
    }
}

/// Has the store read a text; the cell gets the number of its code and the machine goes on at the stage.
pub fn read(s: &mut Step<'_, '_>, given: Value, entry: Entry, into: usize, then: i32) -> Next {
    let text = text::whole(s.interpreter.store, s.mem, given);
    s.work.charge(compiler::cost(text.len()));
    s.expect(into, then);
    let text = Arc::new(text);
    Next::Read { text, entry, given }
}

impl Step<'_, '_> {
    /// Has the store read the text of a function of this name and these parameters, as a host writes one: HTML §8.1.8.1 "getting
    /// the current value of the event handler". It stands in the innermost of the scopes that were read as `code`, as
    /// `read_scopes` has them, or else in the global one. `read_code` has it at the stage `then`.
    pub fn read_function(
        &mut self,
        name: &str,
        parameters: &str,
        body: Value,
        scopes: Option<u32>,
        into: usize,
        then: i32,
    ) -> Next {
        let head = format!("(function {name}({parameters}");
        let parameters_end = head.len() as u32;
        let head = text::of_str(self.mem, &(head + ") {\n"));
        let whole = need!(self.join(head, body));
        let end = text::of_str(self.mem, "\n})");
        let whole = need!(self.join(whole, end));
        let site = scopes.map(|code| {
            let source = self.interpreter.store.source_number(code);
            let scopes = &self.interpreter.store.source(source).tree.scopes;
            Site {
                source,
                scope: scopes.len() as u32 - 1,
            }
        });
        let entry = Entry::Function {
            parameters_end,
            site,
        };
        read(self, whole, entry, into, then)
    }

    /// Has the store read so many scopes, one in the other, each of an object: `code_read` has the code that they are of, which is
    /// never run.
    pub fn read_scopes(&mut self, count: usize, into: usize, then: i32) -> Next {
        let text = text::of_str(self.mem, &("with (0) ".repeat(count) + ";"));
        read(self, text, Entry::Script, into, then)
    }

    /// Has the store read the text of a classic script: `script_read` has it at the stage `then`.
    pub fn read_script(&mut self, text: Value, into: usize, then: i32) -> Next {
        read(self, text, Entry::Script, into, then)
    }

    /// The same of a script that is run for its value, which the call of its function returns.
    pub fn read_valued(&mut self, text: Value, into: usize, then: i32) -> Next {
        read(self, text, Entry::Valued, into, then)
    }

    /// The script that was read as a function to call with the global object, or the SyntaxError of a text that is none. `host`: its
    /// [[HostDefined]], which who loads what its `import()`s ask for has back. `shown`: the address that the stack of an error says.
    pub fn script_read(
        &mut self,
        from: usize,
        host: Value,
        shown: Value,
    ) -> Result<Ref<Object>, Value> {
        let (code, form) = (self.code_read(from, host, shown)?, Form::Plain);
        let root = self.interpreter.root(self.mem, host, Value::HOLE, shown);
        Ok(self.interpreter.closure(self.mem, code, root, form))
    }

    /// Has the store read the text of a module: `module_read` has it at the stage `then`.
    pub fn read_module(&mut self, text: Value, into: usize, then: i32) -> Next {
        read(self, text, Entry::Module, into, then)
    }

    /// The code of the module, or the SyntaxError of a text that is none.
    pub fn module_read(&mut self, from: usize, host: Value, shown: Value) -> Result<u32, Value> {
        self.code_read(from, host, shown)
    }

    /// The number of the code that was read, or the SyntaxError of a text that is none, which knows its place in the text of this
    /// [[HostDefined]] and address: undefined for one that a script evaluates.
    pub fn code_read(&mut self, from: usize, host: Value, shown: Value) -> Result<u32, Value> {
        if let Some(code) = self.at(from).as_int() {
            return Ok(code as u32);
        }
        let cells = *self.mem.get(self.row(from)).cells;
        let [why, line, column] = [0, 1, 2].map(|i| {
            cells
                .get(self.mem, i)
                .expect("what is wrong, and its place")
        });
        let why = self.show(why);
        let prototype = Intrinsic::SyntaxErrorPrototype;
        let error = self.interpreter.error(self.mem, prototype, &why);
        let place = List::default().extend(self.mem, [host, shown, line, column]);
        let place = Row::value(Row::of(self.mem, place));
        self.interpreter.place(self.mem, error, place);
        Err(error)
    }

    /// The function that was read, in the scopes of these objects, the outermost first, or the SyntaxError of a text that is none.
    /// `shown`: the address that the stack of an error says.
    pub fn read_code(
        &mut self,
        from: usize,
        objects: &[Value],
        shown: Value,
    ) -> Result<Ref<Object>, Value> {
        // The function is the only one of the text's top level.
        let (code, form) = (
            self.code_read(from, Value::UNDEFINED, shown)? + 1,
            Form::Normal,
        );
        let mut around = self
            .interpreter
            .root(self.mem, Value::UNDEFINED, Value::HOLE, shown);
        for object in objects {
            around = Environment::of(self.mem, around, 1);
            Environment::set(self.mem, around, 0, *object);
        }
        Ok(self.interpreter.closure(self.mem, code, around, form))
    }
}

/// The text in `A`. `B`: true where the host was asked before. `C`: the object that it is the code of, or a hole.
pub fn evaluate(s: &mut Step<'_, '_>) -> Next {
    use crate::machine::{A, B, C, OWN};
    const BY: usize = OWN + 1;
    match s.stage() {
        0 if s.at(B) == Value::TRUE => s.to(1),
        0 => {
            let text = s.at(A);
            ask_host(s, (text, s.at(C)), Compiles::Eval, A, 1)
        }
        1 => read(s, s.frame[A], Entry::Eval(Around::default()), OWN, 2),
        2 => {
            s.enter(3);
            Next::Caller { into: BY }
        }
        _ => {
            let host = host_by(s, BY);
            let code = match s.code_read(OWN, host, Value::UNDEFINED) {
                Ok(code) => code,
                Err(error) => return Next::Throw(error),
            };
            let root = root_by(s, BY);
            let function = s.interpreter.closure(s.mem, code, root, Form::Plain);
            let global = Value::object(s.mem.get(s.interpreter.realm).global);
            tail(Value::object(function), global, Args::NONE)
        }
    }
}

/// What a text stands in that the page's own call in the cell, as `Next::Caller` puts it, has evaluated: it has the [[HostDefined]] of that
/// call's text, and null where no call of the page evaluates it.
fn root_by(s: &mut Step<'_, '_>, by: usize) -> Ref<Environment> {
    let host = host_by(s, by);
    s.interpreter.root(s.mem, host, Value::HOLE, s.at(by))
}

fn host_by(s: &Step<'_, '_>, by: usize) -> Value {
    if s.at(by) == Value::UNDEFINED {
        return Value::NULL;
    }
    let calls = *s.mem.get(Row::at(s.at(by))).cells;
    let caller = trace::Call::at(s.mem, calls, 0).expect("a call");
    s.interpreter.host_of(s.mem, caller.callee)
}

/// §20.2.1.1.1 CreateDynamicFunction ( constructor, newTarget, kind, parameterArgs, bodyArg ).
fn dynamic(s: &mut Step<'_, '_>, before: &str, form: Form) -> Next {
    const TEXT: usize = OWN;
    const END: usize = OWN + 1;
    const NOW: usize = OWN + 2;
    let count = s.count();
    let stage = s.stage();
    let store = s.interpreter.store;
    let add = |s: &mut Step<'_, '_>, text: &str| -> Result<(), Next> {
        let text = text::of_str(s.mem, text);
        let whole = s.join(s.frame[TEXT], text)?;
        s.set(TEXT, whole);
        Ok(())
    };
    let code = |s: &Step<'_, '_>, i: usize| (store.tables.code_of)(s.mem, s.argument(i));
    match stage {
        0 => {
            s.set(TEXT, Value::name(Name::EMPTY.0));
            let star = matches!(form, Form::Generator | Form::AsyncGenerator);
            let star = if star { "*" } else { "" };
            need!(add(s, &format!("({before}function{star} anonymous(")));
            if count < 2 {
                return s.to(-2);
            }
            s.set(NOW, code(s, 0));
            s.convert(Unary::Text, NOW, 1)
        }
        // The parameters, each behind a comma.
        1.. => {
            let at = stage as usize;
            let whole = need!(s.join(s.frame[TEXT], s.frame[NOW]));
            s.set(TEXT, whole);
            if at + 1 == count {
                return s.to(-2);
            }
            need!(add(s, ","));
            s.set(NOW, code(s, at));
            s.convert(Unary::Text, NOW, stage + 1)
        }
        -2 => {
            need!(add(s, "\n"));
            let end = text::len(store, s.mem, s.frame[TEXT]);
            s.set(END, Value::int(end as i32));
            need!(add(s, ") {\n"));
            if count == 0 {
                return s.give(NOW, Value::name(Name::EMPTY.0), -3);
            }
            s.set(NOW, code(s, count - 1));
            s.convert(Unary::Text, NOW, -3)
        }
        -3 => {
            let whole = need!(s.join(s.frame[TEXT], s.frame[NOW]));
            s.set(TEXT, whole);
            need!(add(s, "\n})"));
            let whole = s.frame[TEXT];
            ask_host(s, (whole, Value::HOLE), Compiles::Function, TEXT, -7)
        }
        -7 => {
            let parameters_end = s.at(END).as_int().expect("a place in the text") as u32;
            read(
                s,
                s.frame[TEXT],
                Entry::Function {
                    parameters_end,
                    site: None,
                },
                END,
                -4,
            )
        }
        -4 => {
            if let Err(error) = s.code_read(END, Value::UNDEFINED, Value::UNDEFINED) {
                return Next::Throw(error);
            }
            match s.at(NEW_TARGET) {
                Value::UNDEFINED => s.give(NOW, Value::UNDEFINED, -5),
                from => s.get_name(from, Name::PROTOTYPE, NOW, -5),
            }
        }
        -5 => {
            s.enter(-6);
            Next::Caller { into: TEXT }
        }
        _ => {
            // The function is the only one of the text's top level.
            let code = s.at(END).as_int().expect("the number of its code") as u32 + 1;
            let root = root_by(s, TEXT);
            let r = s.interpreter.closure(s.mem, code, root, form);
            if s.at(NEW_TARGET) != Value::UNDEFINED {
                let above = s.class_above(NOW);
                s.mem.edit(r).prototype = above;
            }
            Next::Return(Value::object(r))
        }
    }
}

/// The function that `apply` and `call` are called on.
fn called(s: &mut Step<'_, '_>) -> Early<Value> {
    let v = s.at(THIS);
    if operate::is_callable(s.mem, v) || as_unknown(v).is_some() {
        return s.callable(v);
    }
    let name = s.interpreter.method_name(s.mem, s.at(native::CALLEE));
    let kind = s.show(operate::type_of(s.mem, v));
    let kind = match &kind[..] {
        _ if v == Value::NULL => "null".to_owned(),
        "undefined" => kind,
        "object" => format!("an {kind}"),
        _ => format!("a {kind}"),
    };
    let v = s.show(v);
    Err(s.type_error(&format!(
        "{name} was called on {v}, which is {kind} and not a function"
    )))
}

/// What `call` and `apply` call, where that is no unknown, and an argument of theirs as the function gets it.
fn passed(mem: &Mem, of: &Invoke) -> Option<Value> {
    operate::is_callable(mem, of.this).then_some(of.this)
}

fn as_known(mem: &Mem, v: Value) -> Value {
    unknown::known(mem, v).unwrap_or(v)
}

/// `call` where it is told what to call.
fn call_passes(_: &mut Interpreter<'_>, mem: &mut Mem, of: &Invoke) -> Option<Invoke> {
    let callee = passed(mem, of)?;
    let mut buffer = Vec::new();
    let mut given = of.arguments.slice(mem, &mut buffer).iter();
    let this = as_known(mem, given.next().copied().unwrap_or(Value::UNDEFINED));
    let given: Vec<Value> = given.map(|v| as_known(mem, *v)).collect();
    Some(Invoke {
        callee,
        this,
        new_target: Value::UNDEFINED,
        arguments: Args::of_slice(mem, &given),
    })
}

/// `apply` of few arguments, whose object gives them without code of the page.
fn apply_passes(interpreter: &mut Interpreter<'_>, mem: &mut Mem, of: &Invoke) -> Option<Invoke> {
    const MOST: i32 = 64;
    let callee = passed(mem, of)?;
    let mut buffer = Vec::new();
    let given = of.arguments.slice(mem, &mut buffer);
    let [this, from] = [0, 1].map(|i| given.get(i).copied().unwrap_or(Value::UNDEFINED));
    let mut read = |mem: &mut Mem, r, key| match interpreter.get(mem, r, key) {
        Got::Value(v) => Some(v),
        Got::Absent => Some(Value::UNDEFINED),
        _ => None,
    };
    let mut given = Vec::new();
    if !matches!(from, Value::UNDEFINED | Value::NULL) {
        let r = from.as_object()?;
        let length = read(mem, r, Key::Name(Name::LENGTH))?.as_int()?;
        for i in 0..Some(length).filter(|length| *length <= MOST)? {
            given.push(read(mem, r, Key::Index(i as u32))?);
        }
    }
    Some(Invoke {
        callee,
        this: as_known(mem, this),
        new_target: Value::UNDEFINED,
        arguments: Args::of_slice(mem, &given),
    })
}

/// §20.2.3.1 Function.prototype.apply ( thisArg, argArray ).
fn apply(s: &mut Step<'_, '_>) -> Next {
    match s.stage() {
        0 => {
            let callee = need!(called(s));
            if s.at(B) == Value::UNDEFINED || s.at(B) == Value::NULL {
                return tail(callee, s.at(A), Args::NONE);
            }
            s.run(Machine::ListOf, [s.at(B)], OWN, 1)
        }
        _ => {
            let arguments = Args::of_row(s.mem, s.at(OWN));
            tail(s.at(THIS), s.at(A), arguments)
        }
    }
}

/// §7.3.18 CreateListFromArrayLike ( obj ): a `Row`.
pub fn list_of(s: &mut Step<'_, '_>) -> Next {
    use crate::machine::{A, B, C, D, OWN};
    let from = s.at(A);
    match s.stage() {
        0 => {
            let Some(r) = from.as_object() else {
                return s.type_error("CreateListFromArrayLike called on non-object");
            };
            need!(s.ask_end(r));
            if s.mem.get(r).is(Class::Array) {
                let of = s.mem.get(crate::property::array_elements(s.mem.get(r)));
                let list = *of.list;
                let whole = of.length == list.len() && list.len() <= 64;
                if whole && (0..list.len()).all(|i| list.get(s.mem, i) != Some(Value::HOLE)) {
                    let copy: Vec<_> = (0..list.len()).filter_map(|i| list.get(s.mem, i)).collect();
                    let list = List::default().extend(s.mem, copy);
                    return Next::Return(Row::value(Row::of(s.mem, list)));
                }
            }
            s.get_name(from, Name::LENGTH, B, 1)
        }
        1 => s.convert(Unary::Length, B, 2),
        2 => {
            if s.number(B) > f64::from(crate::call::MOST_ARGUMENTS) {
                return Next::Throw(s.interpreter.too_deep(s.mem));
            }
            let out = Row::of(s.mem, List::default());
            s.set(C, Row::value(out));
            s.set(D, Value::int(0));
            s.to(3)
        }
        3 => {
            let at = s.number(D);
            if at == s.number(B) {
                return Next::Return(s.at(C));
            }
            s.get(from, Key::Index(at as u32), OWN, 4)
        }
        _ => {
            let (out, v) = (s.row(C), s.at(OWN));
            Row::push(s.mem, out, v);
            let next = s.number(D) + 1.0;
            s.set_number(D, next);
            s.to(3)
        }
    }
}

/// §20.2.3.2 Function.prototype.bind ( thisArg, ...args ), with §10.4.1.3 BoundFunctionCreate.
fn bind(s: &mut Step<'_, '_>) -> Next {
    const BOUND: usize = OWN;
    const LENGTH: usize = OWN + 1;
    let target = s.at(THIS);
    match s.stage() {
        0 => {
            if !operate::is_callable(s.mem, target) {
                return s.type_error("Bind must be called on a function");
            }
            crate::proxy::prototype_of(s, target, LENGTH, 1)
        }
        1 => {
            let above = s.at(LENGTH).as_object().unwrap_or_default();
            let given = s.arguments_from(1);
            let row = given.row(s.mem);
            let own = [target, s.at(A), row];
            let bound = s.interpreter.object_of(s.mem, Class::Bound, above, &own);
            s.set(BOUND, Value::object(bound));
            let name = Key::Name(Name::LENGTH).kept();
            crate::proxy::own_of(s, target, name, LENGTH, 2)
        }
        2 if s.at(LENGTH) == Value::UNDEFINED => s.give(LENGTH, Value::int(0), 4),
        2 => s.get_name(target, Name::LENGTH, LENGTH, 3),
        3 => {
            let given = s.count().saturating_sub(1) as f64;
            let length = match s.at(LENGTH).as_number() {
                Some(v) if v == f64::INFINITY => v,
                Some(v) if v == f64::NEG_INFINITY => 0.0,
                Some(v) => (integer(v) - given).max(0.0),
                None => 0.0,
            };
            s.give(LENGTH, Value::number(length), 4)
        }
        4 => {
            let (bound, length) = (s.object(BOUND), s.at(LENGTH));
            let key = Key::Name(Name::LENGTH);
            s.interpreter
                .define_own(s.mem, bound, key, length, CONFIGURABLE);
            s.get_name(target, Name::NAME, LENGTH, 5)
        }
        _ => {
            let name = s.at(LENGTH);
            let name = if text::is_text(name) {
                name
            } else {
                Value::name(Name::EMPTY.0)
            };
            let prefix = text::of_str(s.mem, "bound ");
            let name = need!(s.join(prefix, name));
            let bound = s.object(BOUND);
            let key = Key::Name(Name::NAME);
            s.interpreter
                .define_own(s.mem, bound, key, name, CONFIGURABLE);
            Next::Return(s.at(BOUND))
        }
    }
}

/// §20.2.3.3 Function.prototype.call ( thisArg, ...args ).
fn call(s: &mut Step<'_, '_>) -> Next {
    let callee = need!(called(s));
    let arguments = s.arguments_from(1);
    tail(callee, s.at(A), arguments)
}

/// §20.2.3.5 Function.prototype.toString ( ).
fn to_text(call: &mut super::Call<'_, '_>) -> Result<Value, super::Stop> {
    let this = call.of_sort(call.this)?;
    if !operate::is_callable(call.mem, this) {
        return Err(
            call.type_error("Function.prototype.toString requires that 'this' be a Function")
        );
    }
    let r = this.as_object().expect("it can be called");
    let object = call.mem.get(r);
    let store = call.interpreter.store;
    if object.is(Class::Function) {
        let id = object.own_cell(function::CODE).as_int().expect("its code");
        let (source, number) = store.source_of(id as u32);
        let of = &source.tree.functions[number as usize];
        let whole = Value::name(source.whole(store).0);
        return Ok(text::cut(store, call.mem, whole, of.from, of.to - of.from));
    }
    let name = match object.class() {
        Class::Native if crate::wasm::exported(call.mem, this).is_some() => {
            let of = call.interpreter.show(call.mem, this);
            return Ok(call.text(&of));
        }
        Class::Native => {
            let number = object
                .own_cell(function::CODE)
                .as_int()
                .expect("its number");
            store.text(store.natives()[number as usize]).to_string()
        }
        _ => String::new(),
    };
    Ok(call.text(&format!("function {name}() {{ [native code] }}")))
}
