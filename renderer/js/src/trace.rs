//! The calls that an error was made in, as Chrome 159 has them: no standard says what an error's `stack` is, and
//! <https://v8.dev/docs/stack-trace-api> says it of V8. What a page can read of it was asked of that browser.

use crate::builtins::Home;
use crate::interpret::Interpreter;
use crate::machine::{self, Machine};
use crate::map::Map;
use crate::object::{Accessor, Class, Object, ObjectValue, Row, function, tag};
use crate::operate::{self, Kind};
use crate::property::{Descriptor, Key, names_of};
use crate::realm::Intrinsic;
use crate::store::{ACCESSOR, CONFIGURABLE, DICTIONARY, Name};
use crate::text;
use renderer_content::code::{Op, cell};
use renderer_content::source::{Entry, Site, Source};
use renderer_content::tree::{At, FunctionKind, Node, Tree};
use renderer_heap::{Cells, Frame, List, Mem, Ref, Stack, Value, record};

record! {
    /// What `Name::TRACE` of an object is.
    pub struct Trace = 35 {
        /// Whether the calls are known: an error that the engine makes has them once it is thrown.
        is_known: u16,
        gap: u32,
        /// `CELLS` values for each call, the innermost first.
        pub calls: List,
        /// The message that an error was made with, or a hole for an object that is no error, whose `message` is read.
        pub message: Value,
        /// What `stack` is once someone asked for it or wrote it, and before that a hole.
        pub shown: Value,
        /// Of the SyntaxError of a script or a module a `Row` of its [[HostDefined]], its address and the line and the column, or else a hole.
        place: Value,
    }
}

/// The function, its `this`, the instruction that it runs or a hole where it is built in, and whether it constructs.
const CELLS: u32 = 4;

/// What is asked of an activation: see `Interpreter::activation`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Of {
    /// The function whose code called it: null for one of strict code, and none of a text that is no function's.
    Caller,
    Arguments,
}

/// A call among those of a trace.
#[derive(Clone, Copy, Debug)]
pub struct Call {
    pub callee: Value,
    pub this: Value,
    pub op: Option<u32>,
    pub constructs: bool,
}

impl Call {
    pub fn at(mem: &Mem, calls: Cells, i: u32) -> Option<Call> {
        let cell = |k| calls.get(mem, i * CELLS + k);
        Some(Call {
            callee: cell(0)?,
            this: cell(1)?,
            op: cell(2)?.as_int().map(|op| op as u32),
            constructs: cell(3)? == Value::TRUE,
        })
    }

    pub fn cells(self) -> [Value; CELLS as usize] {
        let op = self.op.map_or(Value::HOLE, |op| Value::int(op as i32));
        [self.callee, self.this, op, Value::boolean(self.constructs)]
    }

    fn function(self) -> Ref<Object> {
        self.callee.as_object().expect("a call is of a function")
    }
}

/// Where a call stands.
#[derive(Debug, Default)]
pub struct Place {
    /// The address of the text, or what it says that it is called; empty for one that has none, and nothing where it was evaluated.
    pub address: Option<String>,
    /// Of a text that was evaluated: what evaluated it.
    pub origin: Option<String>,
    pub line: u32,
    pub column: u32,
    /// The unit of the text.
    pub at: u32,
}

impl Trace {
    pub fn of(
        interpreter: &mut Interpreter<'_>,
        mem: &mut Mem,
        r: Ref<Object>,
    ) -> Option<Ref<Trace>> {
        // A thrown proxy is no error, and nobody asks its handler.
        if mem.get(r).is(Class::Proxy) {
            return None;
        }
        let v = interpreter.field(mem, r, Name::TRACE)?;
        v.as_handle::<{ tag::STATE }, Trace>()
    }

    pub fn count(&self) -> u32 {
        self.calls.len() / CELLS
    }
}

impl Interpreter<'_> {
    /// Gives an object a `stack` of its own, which says nothing until the calls are known.
    pub fn give_trace(&mut self, mem: &mut Mem, r: Ref<Object>, message: Value) {
        let get = Value::object(self.intrinsic(mem, Intrinsic::StackGetter));
        let set = Value::object(self.intrinsic(mem, Intrinsic::StackSetter));
        let accessor = Accessor::of(mem, get, set);
        let (key, attributes) = (Key::Name(Name::STACK), CONFIGURABLE | ACCESSOR);
        match self.own(mem, r, key) {
            Some(_) => {
                let accessor = Descriptor {
                    get: Some(get),
                    set: Some(set),
                    enumerable: Some(false),
                    ..Descriptor::default()
                };
                self.define(mem, r, key, &accessor);
            }
            None => {
                self.add(mem, r, key, accessor, attributes);
            }
        }
        let (trace, new) = mem.make::<Trace>(0);
        (new.message, new.shown, new.place) = (message, Value::HOLE, Value::HOLE);
        let trace = Value::handle::<{ tag::STATE }, _>(trace);
        self.set_field(mem, r, Name::TRACE, trace);
    }

    /// Notes the built-in function of one step that an error was made in, which has no frame.
    #[cold]
    pub fn made_in(&mut self, mem: &mut Mem, thrown: Value, call: Call) {
        let trace = thrown.as_object().and_then(|r| Trace::of(self, mem, r));
        let Some(trace) = trace.filter(|trace| mem.get(*trace).is_known == 0) else {
            return;
        };
        if mem.get(trace).calls.is_empty() && self.is_shown(mem, call) {
            let calls = List::default().extend(mem, call.cells());
            mem.edit(trace).calls = calls;
        }
    }

    /// An error that the engine made is thrown here.
    #[cold]
    pub fn thrown_at(&mut self, mem: &mut Mem, stack: &Stack, thrown: Value) {
        let trace = thrown.as_object().and_then(|r| Trace::of(self, mem, r));
        if let Some(trace) = trace.filter(|trace| mem.get(*trace).is_known == 0) {
            self.trace(mem, stack, trace, Value::UNDEFINED);
        }
        let mut at = (stack.size() > 0).then(|| stack.running());
        while let Some(frame) = at {
            let is_machine = stack
                .cell(mem, frame, machine::cell::MACHINE as usize)
                .as_int();
            if is_machine.is_none() {
                let function = stack.cell(mem, frame, cell::FUNCTION as usize);
                let next = stack.cell(mem, frame, cell::PC as usize);
                let path = mem.edit(self.path);
                (path.thrown, path.thrown_in, path.thrown_at) = (thrown, function, next);
                return;
            }
            at = stack.caller(mem, frame);
        }
    }

    /// Says where in a text the SyntaxError is.
    pub fn place(&mut self, mem: &mut Mem, error: Value, place: Value) {
        let trace = error.as_object().and_then(|r| Trace::of(self, mem, r));
        let trace = trace.expect("an error of the engine's own has one");
        mem.edit(trace).place = place;
    }

    /// Where a value was thrown, if it was the last one that was, or where the text is wrong that it is the SyntaxError of, and the
    /// [[HostDefined]] of that text.
    pub fn thrown_place(&mut self, mem: &mut Mem, thrown: Value) -> Option<(Place, Value)> {
        let trace = thrown.as_object().and_then(|r| Trace::of(self, mem, r));
        let place = trace.map_or(Value::HOLE, |trace| mem.get(trace).place);
        if place != Value::HOLE {
            let cells = *mem.get(Row::at(place)).cells;
            let [host, shown, line, column] =
                [0, 1, 2, 3].map(|i| cells.get(mem, i).expect("each part of a place"));
            let number = |of: Value| of.as_int().expect("a line or a column") as u32;
            let shown = Shown::of(mem, shown);
            let address = shown.address().map(|of| self.address_text(mem, of));
            let (line, column) = shown.shift((number(line), number(column)));
            let place = Place {
                address,
                line,
                column,
                ..Place::default()
            };
            return Some((place, host));
        }
        let path = mem.get(self.path);
        let next = path.thrown_at.as_int().filter(|_| path.thrown == thrown)?;
        let call = Call {
            callee: path.thrown_in,
            this: Value::UNDEFINED,
            op: Some(next.saturating_sub(1) as u32),
            constructs: false,
        };
        let host = self.host_of(mem, call.callee);
        Some((self.place_in_trace(mem, call)?, host))
    }

    /// The [[HostDefined]] of the text that made an error.
    pub fn made_by(&mut self, mem: &mut Mem, error: Value) -> Option<Value> {
        let trace = Trace::of(self, mem, error.as_object()?)?;
        let calls = *mem.get(trace).calls;
        let functions = (0..mem.get(trace).count()).filter_map(|i| calls.get(mem, i * CELLS));
        let by = functions
            .filter_map(Value::as_object)
            .find(|r| mem.get(*r).is(Class::Function))?;
        Some(self.host_of(mem, Value::object(by)))
    }

    /// Gives a trace the calls that stand on the stack, `Error.stackTraceLimit` of them, below the last one of `below` where that is a
    /// function.
    pub fn trace(&mut self, mem: &mut Mem, stack: &Stack, trace: Ref<Trace>, below: Value) {
        mem.edit(trace).is_known = 1;
        let error = self.intrinsic(mem, Intrinsic::ErrorConstructor);
        let key = Key::Name(Name::STACK_TRACE_LIMIT);
        let limit = self.own(mem, error, key).filter(|own| !own.is_accessor());
        let Some(limit) = limit.and_then(|own| own.value.as_number()) else {
            mem.edit(trace).shown = Value::UNDEFINED;
            return;
        };
        let most = limit.max(0.0) as u32;
        let mut calls = std::mem::take(&mut mem.edit(trace).calls);
        let mut is_below = below.as_object().is_none();
        let mut at = (stack.size() > 0).then(|| stack.running());
        while let Some(frame) = at {
            if calls.len() / CELLS >= most {
                break;
            }
            at = stack.caller(mem, frame);
            let Some(call) = self.call_of(mem, stack, frame, at) else {
                continue;
            };
            if is_below && self.is_shown(mem, call) {
                calls = calls.extend(mem, call.cells());
            }
            is_below |= call.callee == below;
        }
        let count = calls.len().min(most.saturating_mul(CELLS));
        let calls = calls.cut(mem, count);
        mem.edit(trace).calls = calls;
    }

    /// The call that a frame is of, or none for a machine that is no function.
    fn call_of(
        &self,
        mem: &Mem,
        stack: &Stack,
        frame: Frame,
        caller: Option<Frame>,
    ) -> Option<Call> {
        let cell = |of: Frame, at: usize| stack.cell(mem, of, at);
        if let Some(machine) = cell(frame, machine::cell::MACHINE as usize).as_int() {
            Machine::of(machine).native_of(self.store)?;
            // One that another machine runs for itself is nobody's call, whatever it keeps in the place of the function.
            let callee = cell(frame, machine::native::CALLEE);
            callee
                .as_object()
                .filter(|r| mem.get(*r).is(Class::Native))?;
            return Some(Call {
                callee,
                this: cell(frame, machine::native::THIS),
                op: None,
                constructs: cell(frame, machine::native::NEW_TARGET) != Value::UNDEFINED,
            });
        }
        let next = |of: Frame| {
            let next = cell(of, cell::PC as usize).as_int();
            next.expect("a frame says where it goes on") as usize
        };
        let callee = cell(frame, cell::FUNCTION as usize);
        let code = self.store.code(number_of(mem, callee));
        let constructs = code.class
            || code.derived
            || caller.is_some_and(|caller| {
                match cell(caller, machine::cell::MACHINE as usize).as_int() {
                    Some(machine) => Machine::of(machine) == Machine::Constructed,
                    None => {
                        let code = self
                            .store
                            .code(number_of(mem, cell(caller, cell::FUNCTION as usize)));
                        matches!(code.ops[next(caller).saturating_sub(1)], Op::New { .. })
                    }
                }
            });
        Some(Call {
            callee,
            this: cell(frame, cell::THIS as usize),
            op: Some(next(frame).saturating_sub(1) as u32),
            constructs,
        })
    }

    /// Whether Chrome says of a call that it stands: a member of an interface has no frame there, nor have the constructors that V8 has
    /// an instruction for.
    fn is_shown(&self, mem: &Mem, call: Call) -> bool {
        if call.op.is_some() {
            return true;
        }
        let native = self.store.tables.native(number_of(mem, call.callee));
        let of = native.is.filter(|_| call.constructs);
        let is_error = of.is_some_and(|of| ERRORS.iter().any(|error| *error as Home == of));
        native.home < crate::realm::HOMES && !is_error
    }

    fn source_at(&self, mem: &Mem, callee: Value) -> (&Source, u32) {
        self.store.source_of(number_of(mem, callee))
    }

    /// The name of a call's function, or none.
    pub fn name_in_trace(&mut self, mem: &mut Mem, call: Call) -> Option<String> {
        let r = call.function();
        let own = self.own(mem, r, Key::Name(Name::NAME));
        let own = own.map(|own| own.value).filter(|v| text::is_text(*v));
        let name = own.map(|v| text::whole(self.store, mem, v).to_string());
        if call.op.is_none() {
            return name.filter(|name| !name.is_empty());
        }
        let (source, number) = self.source_at(mem, call.callee);
        let function = &source.tree.functions[number as usize];
        match (function.kind, &source.entry) {
            (FunctionKind::Fields, _) => Some("<instance_members_initializer>".to_owned()),
            (FunctionKind::Statics, _) => Some("<static_initializer>".to_owned()),
            // The text that a timer is given is a script of its own to V8.
            (FunctionKind::Eval, Entry::Eval(around)) => {
                let shown = self.shown_as(mem, call.callee);
                let is_evaluated =
                    around.site.is_some() || matches!(Shown::of(mem, shown), Shown::By(_));
                is_evaluated.then(|| "eval".to_owned())
            }
            // ECMAScript §20.2.1.1.1 CreateDynamicFunction names it so.
            (_, Entry::Function { .. }) if self.store.name("anonymous") == function.name => {
                Some("eval".to_owned())
            }
            _ => name.filter(|name| !name.is_empty()).or_else(|| {
                (function.given_to != 0).then(|| self.member_text(&source.tree, function.given_to))
            }),
        }
    }

    /// The member that a function was assigned to, as V8 infers its name: `a.b` of `a.prototype.b`.
    fn member_text(&self, tree: &Tree, mut of: At) -> String {
        let mut parts = Vec::new();
        loop {
            let (part, object) = match tree.node(tree.bare(of)) {
                Node::Identifier { name, .. } if name == Name::THIS => break,
                Node::Identifier { name, .. } => (self.store.text(name).to_string(), 0),
                Node::Member { object, name } | Node::PrivateMember { object, name, .. } => {
                    (self.store.text(name).to_string(), object)
                }
                Node::Index { object, key } => match tree.node(tree.bare(key)) {
                    Node::Text(name) => (self.store.text(name).to_string(), object),
                    _ => ("<computed>".to_owned(), object),
                },
                _ => break,
            };
            if part != "prototype" || object == 0 {
                parts.push(part);
            }
            if object == 0 {
                break;
            }
            of = object;
        }
        parts.reverse();
        parts.join(".")
    }

    /// Whether a call had no `this`, or the global object.
    pub fn is_top_level(&self, mem: &Mem, call: Call) -> bool {
        let is_window = |r: Ref<Object>| mem.get(r).is(self.store.tables.global.0);
        let global = Value::object(self.intrinsic(mem, Intrinsic::Global));
        matches!(call.this, Value::UNDEFINED | Value::NULL | Value::HOLE)
            || call.this == global
            || self.store.tables.global.0 != Class::Ordinary
                && call.this.as_object().is_some_and(is_window)
    }

    /// The name of the class of a call's `this`: V8's `JSReceiver::GetConstructorName`.
    pub fn type_in_trace(&mut self, mem: &mut Mem, call: Call) -> Option<String> {
        if self.is_top_level(mem, call) {
            return None;
        }
        let of = match operate::kind(call.this) {
            Kind::Object(r) => r,
            _ => return self.prototype_name(mem, call.this),
        };
        let object = mem.get(of);
        let class = match object.class() {
            Class::Proxy => Some("Proxy"),
            Class::Arguments => Some("Arguments"),
            _ => None,
        };
        if let Some(class) = class {
            return Some(class.to_owned());
        }
        let text_of = |interpreter: &Self, mem: &Mem, v: Option<Value>| {
            let v = v.filter(|v| text::is_text(*v))?;
            Some(text::whole(interpreter.store, mem, v).to_string()).filter(|text| !text.is_empty())
        };
        if object.is_callable() {
            let name = self.peek(mem, of, Name::NAME);
            return Some(text_of(self, mem, name).unwrap_or_else(|| "Function".to_owned()));
        }
        let above = mem.get(of).prototype.some();
        let constructor = above.and_then(|above| self.peek(mem, above, Name::CONSTRUCTOR));
        let constructor = constructor.and_then(|v| v.as_object());
        let name = constructor.and_then(|r| self.peek(mem, r, Name::NAME));
        let name = text_of(self, mem, name).filter(|name| name != "Object");
        let tag = self.peek(mem, of, Name::TO_STRING_TAG);
        let name = name.or_else(|| text_of(self, mem, tag));
        Some(name.unwrap_or_else(|| "Object".to_owned()))
    }

    fn prototype_name(&self, mem: &Mem, v: Value) -> Option<String> {
        let above = self.prototype_of_primitive(mem, v)?;
        let constructor = self.peek(mem, above, Name::CONSTRUCTOR)?.as_object()?;
        let name = self.peek(mem, constructor, Name::NAME)?;
        Some(text::whole(self.store, mem, name).to_string())
    }

    /// The name of the property of a call's `this` that its function is, where that is one: V8's `CallSiteInfo::GetMethodName`.
    pub fn method_in_trace(
        &mut self,
        mem: &mut Mem,
        call: Call,
        name: Option<&str>,
    ) -> Option<String> {
        if self.is_top_level(mem, call) {
            return None;
        }
        let first = match call.this.as_object() {
            Some(r) => r,
            None => self.prototype_of_primitive(mem, call.this)?,
        };
        let is_it = |mem: &Mem, v: Value, is_accessor: bool| {
            if !is_accessor {
                return v == call.callee;
            }
            let accessor = mem.get(Accessor::at(v));
            accessor.get == call.callee || accessor.set == call.callee
        };
        let bare = name.map(|name| {
            let bare = name.strip_prefix("get ").or(name.strip_prefix("set "));
            bare.unwrap_or(name)
        });
        if let Some(bare) = bare {
            let key = Key::of(self.store, self.store.name(bare));
            let mut at = Some(first);
            while let Some(r) = at.filter(|r| !mem.get(*r).is(Class::Proxy)) {
                if let Some(own) = self.own(mem, r, key) {
                    if is_it(mem, own.value, own.is_accessor()) {
                        return Some(bare.to_owned());
                    }
                    break;
                }
                at = mem.get(r).prototype.some();
            }
        }
        let mut found = None;
        let mut at = Some(first);
        while let Some(r) = at.filter(|r| !mem.get(*r).is(Class::Proxy)) {
            for key in self.names_at(mem, r) {
                let Some(own) = self.own_name(mem, r, key) else {
                    continue;
                };
                if is_it(mem, own.value, own.is_accessor()) {
                    if found.is_some() {
                        return None;
                    }
                    found = Some(self.store.text(key).to_string());
                }
            }
            at = mem.get(r).prototype.some();
        }
        found
    }

    /// The names of an object's own properties that are texts and no indices.
    fn names_at(&self, mem: &Mem, r: Ref<Object>) -> Vec<Name> {
        let shape = mem.get(r).shape();
        if shape == DICTIONARY {
            let map = names_of(mem, r);
            let all =
                (0..mem.get(map).end()).filter_map(|i| Map::entry(mem, map, i)?.key.as_name());
            return all.map(Name).collect();
        }
        let keys = self.store.keys(shape).map(|(name, ..)| name);
        keys.filter(|name| !name.is_symbol()).collect()
    }

    /// Where a call of the page's own function stands.
    pub fn place_in_trace(&self, mem: &Mem, call: Call) -> Option<Place> {
        let op = call.op?;
        let number = number_of(mem, call.callee);
        let (source, _) = self.store.source_of(number);
        let at = self.store.code(number).place(op);
        let shown = Shown::of(mem, self.shown_as(mem, call.callee));
        let (mut line, column) = shown.shift(source.position(at));
        if let Entry::Function { .. } = source.entry
            && self.store.name("anonymous") != source.tree.functions[1].name
        {
            // The text of a handler stands behind the line that the host wrote before it.
            line = line.saturating_sub(1).max(1);
        }
        let mut place = Place {
            line,
            column,
            at,
            ..Place::default()
        };
        if let Entry::Eval(around) = &source.entry
            && let Some(site) = around.site
        {
            place.origin = Some(self.evaluated_at(mem, call.callee, site));
        } else {
            match shown {
                Shown::By(caller) => place.origin = Some(self.evaluated_by(mem, caller)),
                Shown::At(address, _) => place.address = Some(self.address_text(mem, address)),
            }
        }
        if let Some(said) = source.tree.said {
            place.address = Some(self.store.text(said).to_string());
        }
        Some(place)
    }

    fn address_text(&self, mem: &Mem, shown: Value) -> String {
        if text::is_text(shown) {
            text::whole(self.store, mem, shown).to_string()
        } else {
            String::new()
        }
    }

    /// The line and the column where the function of a call begins.
    pub fn function_in_trace(&self, mem: &Mem, call: Call) -> Option<(u32, u32)> {
        call.op?;
        let (source, number) = self.source_at(mem, call.callee);
        let shown = Shown::of(mem, self.shown_as(mem, call.callee));
        Some(shown.shift(source.position(source.tree.functions[number as usize].from)))
    }

    /// What says where the text of a direct `eval` comes from: the call, and where that is evaluated itself the one around it.
    fn evaluated_at(&self, mem: &Mem, callee: Value, site: Site) -> String {
        let (mut out, mut ends) = (String::new(), 0);
        let mut at = Some(site);
        while let Some(site) = at {
            let source = self.store.source(site.source);
            let tree = &source.tree;
            let function = &tree.functions[tree.scopes[site.scope as usize].function as usize];
            let is_it = |eval: u32| tree.evals[eval as usize].scope == site.scope;
            let eval = tree
                .nodes
                .iter()
                .position(|node| matches!(node, Node::Eval(eval) if is_it(*eval)));
            let place = eval.map_or(0, |eval| tree.places[eval]);
            out += &format!(
                "eval at {} (",
                named_or(&self.store.text(function.name).to_string())
            );
            ends += 1;
            at = None;
            if let Some(said) = source.tree.said {
                out += &placed(&self.store.text(said).to_string(), source.position(place));
            } else if let Entry::Eval(around) = &source.entry
                && around.site.is_some()
            {
                at = around.site;
            } else {
                let shown = Shown::of(mem, self.shown_as(mem, callee));
                let address = shown.address().unwrap_or(Value::HOLE);
                let place = shown.shift(source.position(place));
                out += &placed(&self.address_text(mem, address), place);
            }
        }
        out + &")".repeat(ends)
    }

    /// The same of an indirect one, by the call that evaluated it.
    fn evaluated_by(&self, mem: &Mem, caller: Call) -> String {
        let (mut out, mut ends) = (String::new(), 0);
        let mut at = Some(caller);
        while let Some(caller) = at.take() {
            let number = number_of(mem, caller.callee);
            let (source, function) = self.store.source_of(number);
            let name = self
                .store
                .text(source.tree.functions[function as usize].name)
                .to_string();
            out += &format!("eval at {} (", named_or(&name));
            ends += 1;
            let op = caller.op.expect("a call of the page's own");
            let place = source.position(self.store.code(number).place(op));
            let shown = Shown::of(mem, self.shown_as(mem, caller.callee));
            if let Some(said) = source.tree.said {
                out += &placed(&self.store.text(said).to_string(), place);
            } else {
                match shown {
                    Shown::By(caller) => at = Some(caller),
                    Shown::At(address, _) => {
                        out += &placed(&self.address_text(mem, address), shown.shift(place));
                    }
                }
            }
        }
        out + &")".repeat(ends)
    }

    /// The nearest call of the page's own on the stack, for a text that a built-in function evaluates.
    pub fn caller(&self, mem: &Mem, stack: &Stack) -> Option<Call> {
        let mut at = (stack.size() > 0).then(|| stack.running());
        while let Some(frame) = at {
            at = stack.caller(mem, frame);
            let call = self.call_of(mem, stack, frame, at);
            if let Some(call) = call.filter(|call| call.op.is_some()) {
                return Some(call);
            }
        }
        None
    }

    /// What is asked of a function's last activation on the stack that has not ended: null where there is none, and a hole where it keeps no such
    /// thing.
    ///
    /// Residual. Not covered: the arguments of a function whose text does not name `arguments`, and which has them in no place. The next diff builds:
    /// how many a call was given, and those behind the parameters, in the frame. Absence shows as: a gap by `Function.prototype.arguments`.
    pub fn activation(&self, mem: &Mem, stack: &Stack, function: Value, asked: Of) -> Value {
        let own = |frame| stack.cell(mem, frame, cell::FUNCTION as usize);
        // The frame of a machine has the machine's number there, or a built-in function.
        let is_code = |frame| {
            let is_machine = stack.cell(mem, frame, machine::cell::MACHINE as usize);
            is_machine.as_int().is_none() && own(frame).as_object().is_some()
        };
        let mut at = (stack.size() > 0).then(|| stack.running());
        while let Some(frame) = at.filter(|frame| !is_code(*frame) || own(*frame) != function) {
            at = stack.caller(mem, frame);
        }
        match at {
            None => Value::NULL,
            Some(frame) if asked == Of::Arguments => {
                let code = self.store.code(number_of(mem, function));
                match code.arguments {
                    0 => Value::HOLE,
                    cell => stack.cell(mem, frame, cell.into()),
                }
            }
            Some(frame) => {
                let mut at = stack.caller(mem, frame);
                loop {
                    let Some(frame) = at else {
                        break Value::NULL;
                    };
                    if is_code(frame) {
                        let caller = own(frame);
                        let (source, number) = self.store.source_of(number_of(mem, caller));
                        let of = &source.tree.functions[number as usize];
                        let is_text = matches!(
                            of.kind,
                            FunctionKind::Script | FunctionKind::Module | FunctionKind::Eval
                        );
                        if !is_text {
                            break if of.strict { Value::NULL } else { caller };
                        }
                    }
                    at = stack.caller(mem, frame);
                    // The page is not told which function called the built-in one that calls it.
                    let call = self.call_of(mem, stack, frame, at);
                    if call.is_some_and(|call| call.op.is_none()) {
                        break Value::NULL;
                    }
                }
            }
        }
    }

    /// The `Row` that asked for it gets the address of the script that called what runs, the line and the column, unless it has another
    /// already. It stays empty where no script of the page did.
    #[cold]
    pub fn place_of_step(&mut self, mem: &mut Mem, stack: &Stack) {
        let Some(row) = self.wants_place.replace(Ref::NONE).some() else {
            return;
        };
        if !mem.get(row).cells.is_empty() {
            return;
        }
        let call = self.caller(mem, stack);
        let Some(place) = call.and_then(|call| self.place_in_trace(mem, call)) else {
            return;
        };
        let address = text::of_str(mem, &place.address.unwrap_or_default());
        let [line, column] = [place.line, place.column].map(|of| Value::number(of.into()));
        let cells = List::default().extend(mem, [address, line, column]);
        mem.edit(row).cells = cells;
    }

    /// The line of a call in a trace: V8's `SerializeCallSiteInfo`.
    pub fn line_in_trace(&mut self, mem: &mut Mem, call: Call) -> String {
        let place = match self.place_in_trace(mem, call) {
            None => "<anonymous>".to_owned(),
            Some(place) => {
                let address = place
                    .address
                    .as_deref()
                    .filter(|address| !address.is_empty());
                let origin = place.origin.filter(|_| address.is_none());
                let before = origin.map_or(String::new(), |origin| origin + ", ");
                let at = (place.line, place.column);
                before + &placed(address.unwrap_or("<anonymous>"), at)
            }
        };
        let name = self.name_in_trace(mem, call);
        if call.constructs {
            return format!("new {} ({place})", name.as_deref().unwrap_or("<anonymous>"));
        }
        let class = self.type_in_trace(mem, call);
        let method = self.method_in_trace(mem, call, name.as_deref());
        let called = match (name, class) {
            (None, None) => return place,
            (None, Some(class)) => {
                format!("{class}.{}", method.as_deref().unwrap_or("<anonymous>"))
            }
            (Some(name), None) => name,
            (Some(name), Some(class)) => {
                let is_plain = name
                    .chars()
                    .all(|c| c == '$' || c == '_' || c.is_alphanumeric());
                let begins = name.starts_with(|c: char| !c.is_ascii_digit());
                let before = if is_plain && begins && !name.starts_with(&class) {
                    format!("{class}.")
                } else {
                    String::new()
                };
                let method = method.filter(|method| !ends_with(&name, method));
                let method = method.map_or(String::new(), |method| format!(" [as {method}]"));
                format!("{before}{name}{method}")
            }
        };
        format!("{called} ({place})")
    }
}

/// The constructors whose call Chrome leaves out.
const ERRORS: [Intrinsic; 11] = [
    Intrinsic::ErrorConstructor,
    Intrinsic::EvalErrorConstructor,
    Intrinsic::RangeErrorConstructor,
    Intrinsic::ReferenceErrorConstructor,
    Intrinsic::SyntaxErrorConstructor,
    Intrinsic::TypeErrorConstructor,
    Intrinsic::UriErrorConstructor,
    Intrinsic::AggregateErrorConstructor,
    Intrinsic::SuppressedErrorConstructor,
    Intrinsic::ArrayConstructor,
    Intrinsic::ProxyConstructor,
];

/// What `Interpreter::root` keeps of where a text comes from.
#[derive(Clone, Copy)]
enum Shown {
    /// The call that evaluated it.
    By(Call),
    /// Its address, or what stands for one that has none, and the line and the column of that document that it begins at.
    At(Value, (u32, u32)),
}

impl Shown {
    fn of(mem: &Mem, v: Value) -> Shown {
        if v.tag() != tag::STATE {
            return Shown::At(v, (1, 1));
        }
        let cells = *mem.get(Row::at(v)).cells;
        if let Some(call) = Call::at(mem, cells, 0) {
            return Shown::By(call);
        }
        let number = |i| cells.get(mem, i).and_then(Value::as_int);
        let [line, column] = [1, 2].map(|i| number(i).expect("a line and a column") as u32);
        Shown::At(cells.get(mem, 0).expect("an address"), (line, column))
    }

    fn address(self) -> Option<Value> {
        match self {
            Shown::By(_) => None,
            Shown::At(address, _) => Some(address),
        }
    }

    /// A place in the text as one in its document.
    fn shift(self, (line, column): (u32, u32)) -> (u32, u32) {
        let Shown::At(_, (first, from)) = self else {
            return (line, column);
        };
        let column = if line == 1 { column + from - 1 } else { column };
        (line + first - 1, column)
    }
}

fn number_of(mem: &Mem, callee: Value) -> u32 {
    let r = callee.as_object().expect("a call is of a function");
    let number = mem.get(r).own_cell(function::CODE).as_int();
    number.expect("a function has its number") as u32
}

fn named_or(name: &str) -> &str {
    if name.is_empty() { "<anonymous>" } else { name }
}

fn placed(address: &str, (line, column): (u32, u32)) -> String {
    format!("{address}:{line}:{column}")
}

/// V8's `StringEndsWithMethodName`: whether the last part of a name is the method's.
fn ends_with(name: &str, method: &str) -> bool {
    let before = name.strip_suffix(method);
    before.is_some_and(|before| before.is_empty() || before.ends_with(['.', ' ']))
}
