//! Literals of objects, arrays and templates, and functions as values.

use super::{Emitter, Task};
use renderer_content::code::{Form, Literal, Math, Member, Op, Prefix, Reg};
use renderer_content::store::Name;
use renderer_content::tree::{At, Declared, FunctionKind, List, Node, PropertyKind};
use renderer_heap::Value;

/// Properties of a literal that are made at once, each value in a cell.
const AT_ONCE: u32 = 60;

impl Emitter<'_> {
    pub(super) fn closure(&mut self, function: u32, to: Reg) {
        let of = &self.script.functions[function as usize];
        let form = match (of.generator, of.is_async) {
            (true, false) => Form::Generator,
            (true, true) => Form::AsyncGenerator,
            (false, true) => Form::Async,
            (false, false) if of.kind == FunctionKind::Normal => Form::Normal,
            (false, false) => Form::Plain,
        };
        self.emit(Op::Closure {
            to,
            form,
            function: self.first_code + function,
        });
    }

    /// Whether a function asks for the object its `super` begins at.
    fn wants_home(&self, function: u32) -> bool {
        let scope = self.script.functions[function as usize].scope;
        let bindings = &self.script.scopes[scope as usize].bindings;
        bindings
            .iter()
            .any(|i| self.script.bindings[*i as usize].declared == Declared::Home)
    }

    /// Whether the value is a function or a class that the text gives no name: ECMAScript §8.4.3 Static Semantics:
    /// IsAnonymousFunctionDefinition ( expr ).
    fn is_unnamed(&self, value: At) -> bool {
        match self.node(value) {
            Node::Function(function) => {
                self.script.functions[function as usize].name == Name::EMPTY
            }
            Node::Class(class) => self.script.classes[class as usize].name == Name::EMPTY,
            _ => false,
        }
    }

    /// What a function that is a member's value is given: its home and the name its key says.
    pub(super) fn member(
        &mut self,
        value: At,
        [f, home, key]: [Reg; 3],
        kind: PropertyKind,
        tasks: &mut Vec<Task>,
    ) {
        let method = !matches!(kind, PropertyKind::Value | PropertyKind::Shorthand);
        if let (Node::Function(function), true) = (self.node(value), method)
            && self.wants_home(function)
        {
            tasks.push(Task::Emit(Op::SetHome { function: f, home }));
        }
        if self.is_unnamed(value) {
            tasks.push(Task::Emit(Op::SetName {
                function: f,
                key,
                prefix: match kind {
                    PropertyKind::Getter => Prefix::Get,
                    PropertyKind::Setter => Prefix::Set,
                    _ => Prefix::None,
                },
            }));
        }
    }

    /// ECMAScript §13.2.5.4 Runtime Semantics: Evaluation of an object literal: the properties up to the first that is more
    /// than a name and a value at once, the others one by one.
    pub(super) fn object(&mut self, list: List, to: Reg) {
        let free = self.free;
        let object = self.take();
        let from = self.free as Reg;
        let mut names = Vec::new();
        let mut homes = Vec::new();
        let mut tasks = Vec::new();
        for i in 0..list.count.min(AT_ONCE) {
            let item = self.items(list)[i as usize];
            let Node::Property { key, value, kind } = self.node(item) else {
                break;
            };
            let Node::Text(name) = self.node(key) else {
                break;
            };
            let simple = !matches!(kind, PropertyKind::Getter | PropertyKind::Setter)
                && !(name == Name::PROTO && kind == PropertyKind::Value)
                && self.store.index(name).is_none()
                && !names.contains(&name);
            if !simple {
                break;
            }
            names.push(name);
            let cell = self.take();
            tasks.push(Task::Value(value, cell));
            if let (Node::Function(function), PropertyKind::Method) = (self.node(value), kind)
                && self.wants_home(function)
            {
                homes.push(cell);
            }
        }
        let at = names.len() as u32;
        let site = self.site(Name::EMPTY);
        self.literals.push(Literal {
            names: names.into(),
            site,
        });
        let literal = self.literals.len() as u32 - 1;
        tasks.push(Task::Emit(Op::Object {
            to: object,
            from,
            literal,
        }));
        tasks.extend(homes.into_iter().map(|function| {
            Task::Emit(Op::SetHome {
                function,
                home: object,
            })
        }));
        tasks.extend([
            Task::Free(from as usize),
            Task::Members { list, at, object },
            Task::Emit(Op::Move { to, from: object }),
            Task::Free(free),
        ]);
        self.plan(&tasks);
    }

    /// One property of a literal, and then those behind it.
    pub(super) fn members(&mut self, list: List, at: u32, object: Reg) {
        let Some(&item) = self.items(list).get(at as usize) else {
            return;
        };
        let free = self.free;
        let mut tasks = Vec::new();
        match self.node(item) {
            Node::Spread(from) => {
                let from = self.operand(from, &[], &mut tasks);
                tasks.push(Task::Emit(Op::CopyProperties { object, from }));
            }
            Node::Property { key, value, kind } => {
                let is_proto = matches!(self.node(key), Node::Text(Name::PROTO));
                if is_proto && kind == PropertyKind::Value {
                    let value = self.operand(value, &[], &mut tasks);
                    tasks.push(Task::Emit(Op::SetPrototype { object, value }));
                } else {
                    let (cell, v) = (self.take(), self.take());
                    self.key(key, cell, &mut tasks);
                    tasks.push(Task::Value(value, v));
                    self.member(value, [v, object, cell], kind, &mut tasks);
                    tasks.push(Task::Emit(Op::Define {
                        object,
                        key: cell,
                        value: v,
                        member: match kind {
                            PropertyKind::Getter => Member::EnumerableGetter,
                            PropertyKind::Setter => Member::EnumerableSetter,
                            _ => Member::Value,
                        },
                    }));
                }
            }
            node => unreachable!("{node:?} is no property"),
        }
        tasks.extend([
            Task::Free(free),
            Task::Members {
                list,
                at: at + 1,
                object,
            },
        ]);
        self.plan(&tasks);
    }

    pub(super) fn array(&mut self, list: List, to: Reg) {
        let free = self.free;
        let array = self.take();
        let mut tasks = Vec::new();
        self.elements_into(list, array, false, &mut tasks);
        tasks.extend([Task::Emit(Op::Move { to, from: array }), Task::Free(free)]);
        self.plan(&tasks);
    }

    /// An array of these elements into the cell: ECMAScript §13.2.4.1 Runtime Semantics: ArrayAccumulation, and
    /// §13.3.8.1 ArgumentListEvaluation of arguments with a spread.
    pub(super) fn elements_into(
        &mut self,
        list: List,
        array: Reg,
        calls: bool,
        tasks: &mut Vec<Task>,
    ) {
        let from = self.free as Reg;
        let plain = self
            .items(list)
            .iter()
            .take_while(|at| !matches!(self.node(**at), Node::Spread(_)))
            .count();
        let first = plain.min(16) as u32;
        for i in 0..first {
            let cell = self.take();
            let item = self.element(list, i, cell);
            tasks.push(item);
        }
        tasks.push(Task::Emit(Op::Array {
            to: array,
            from,
            count: first as u8,
        }));
        let from = if first == 0 { self.take() } else { from };
        if first < list.count {
            tasks.push(Task::Push {
                list,
                at: first,
                array,
                value: from,
                calls,
            });
        }
    }

    /// Adds an element to an array, and then those behind it.
    pub(super) fn push_element(
        &mut self,
        list: List,
        at: u32,
        [array, value]: [Reg; 2],
        calls: bool,
    ) {
        let Some(&item) = self.items(list).get(at as usize) else {
            return;
        };
        let more = Task::Push {
            list,
            at: at + 1,
            array,
            value,
            calls,
        };
        if let Node::Spread(from) = self.node(item) {
            let add = Op::AppendAll { array, from: value };
            self.plan(&[more]);
            // An error stands at the operand in an array, and at the call in a call.
            if !calls {
                self.place = self.script.places[self.script.bare(from) as usize];
            }
            return self.plan(&[Task::Value(from, value), Task::Emit(add)]);
        }
        let item = self.element(list, at, value);
        self.plan(&[item, Task::Emit(Op::Push { array, value }), more]);
    }

    /// Element `i` of an array literal, a hole where the text has none.
    fn element(&mut self, list: List, i: u32, to: Reg) -> Task {
        match self.items(list)[i as usize] {
            0 => {
                let index = self.constant(Value::HOLE);
                Task::Emit(Op::Constant { to, index })
            }
            item => Task::Value(item, to),
        }
    }

    /// ECMAScript §13.2.8.6 Runtime Semantics: Evaluation of a template literal.
    pub(super) fn template(&mut self, list: List, to: Reg) {
        let free = self.free;
        let (out, next) = (self.take(), self.take());
        let mut tasks = Vec::new();
        let mut begun = false;
        for i in 0..list.count {
            let part = self.items(list)[i as usize];
            let into = if begun { next } else { out };
            match self.node(part) {
                Node::Piece { cooked, .. } => {
                    let text = cooked.expect("a template without a tag has no wrong escape");
                    if text == Name::EMPTY && (begun || i + 1 < list.count) {
                        continue;
                    }
                    let index = self.constant(Value::name(text.0));
                    tasks.push(Task::Emit(Op::Constant { to: into, index }));
                }
                _ => tasks.extend([
                    Task::Value(part, into),
                    Task::Emit(Op::ToText { to: into, a: into }),
                ]),
            }
            if begun {
                tasks.push(Task::Emit(super::operation(Math::Add, out, out, next)));
            }
            begun = true;
        }
        tasks.extend([Task::Emit(Op::Move { to, from: out }), Task::Free(free)]);
        self.plan(&tasks);
    }

    /// ECMAScript §13.5.1.2 Runtime Semantics: Evaluation of `delete`.
    pub(super) fn delete(&mut self, a: At, to: Reg) {
        let free = self.free;
        let mut tasks = Vec::new();
        match self.node(a) {
            Node::Chain(end) => {
                // The end of the chain is what is deleted, and where it ends early there is nothing to delete.
                let (early, end_label) = (self.label(), self.label());
                self.chains.push(early);
                let yes = self.constant(Value::TRUE);
                self.plan(&[
                    Task::Delete { a: end, to },
                    Task::Jump(Op::Jump { at: end_label }),
                    Task::Place(early),
                    Task::Emit(Op::Constant { to, index: yes }),
                    Task::Place(end_label),
                    Task::EndChain,
                ]);
                return;
            }
            Node::Member { object, .. } | Node::Index { object, .. } if self.is_super(object) => {
                self.super_place(a, &[], &mut tasks);
                let what = self.store.name("Unsupported reference to 'super'");
                let what = self.constant(Value::name(what.0));
                tasks.push(Task::Emit(Op::NoReference { what }));
            }
            Node::Member { object, name } => {
                let object = self.operand(object, &[], &mut tasks);
                let key = self.take();
                let index = self.constant(Value::name(name.0));
                tasks.extend([
                    Task::Emit(Op::Constant { to: key, index }),
                    Task::Emit(Op::Delete { to, object, key }),
                ]);
            }
            Node::Index { object, key } => {
                let object = self.operand(object, &[key], &mut tasks);
                let key = self.operand(key, &[], &mut tasks);
                tasks.push(Task::Emit(Op::Delete { to, object, key }));
            }
            Node::Identifier {
                name: Name::THIS | Name::NEW_TARGET,
                ..
            } => {
                return self.emit_constant(to, Value::TRUE);
            }
            Node::Identifier { name, .. } => {
                if self.binding(a).is_some() {
                    return self.emit_constant(to, Value::FALSE);
                }
                if self.is_open(a) {
                    return self.delete_name(a, to);
                }
                let (object, key) = (self.take(), self.take());
                let index = self.constant(Value::name(name.0));
                tasks.extend([
                    Task::Emit(Op::Global { to: object }),
                    Task::Emit(Op::Constant { to: key, index }),
                    Task::Emit(Op::Delete { to, object, key }),
                ]);
            }
            _ => {
                let index = self.constant(Value::TRUE);
                tasks.extend([Task::Effect(a), Task::Emit(Op::Constant { to, index })]);
            }
        }
        tasks.push(Task::Free(free));
        self.plan(&tasks);
    }
}
