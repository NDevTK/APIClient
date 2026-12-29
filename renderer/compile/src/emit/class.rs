//! ECMAScript §15.7 Class Definitions, private names, and `super`.

use super::{Emitter, Home, Task};
use renderer_content::code::{Form, Member, Op, Reg, cell};
use renderer_content::source::Own;
use renderer_content::store::Name;
use renderer_content::tree::{
    At, ClassElement, Declared, ElementKind, FunctionKind, List, Node, PropertyKind,
};
use renderer_heap::Value;

impl Emitter<'_> {
    /// ECMAScript §15.7.14 Runtime Semantics: ClassDefinitionEvaluation.
    pub(super) fn class(&mut self, number: u32, to: Reg) {
        let script = self.script;
        let class = &script.classes[number as usize];
        let free = self.free;
        let (made, _) = (self.take(), self.take());
        let (parent, above) = (self.take(), self.take());
        let name = self.take();
        let mut tasks = vec![Task::OpenScope(class.scope)];
        let mut known = Vec::new();
        for element in &class.elements {
            let Node::PrivateName { name: private, .. } = self.node(element.key) else {
                continue;
            };
            if known.contains(&private) {
                continue;
            }
            known.push(private);
            let spelled = self.store.name(&format!("#{}", self.store.text(private)));
            let constant = self.constant(Value::name(spelled.0));
            tasks.extend([
                Task::Emit(Op::PrivateName {
                    to: name,
                    name: constant,
                }),
                Task::Emit(Op::InitCell {
                    value: name,
                    up: 0,
                    index: self.plan.owns[&Own::Private(number, private)],
                }),
            ]);
        }
        if class.heritage == 0 {
            let index = self.constant(Value::HOLE);
            tasks.push(Task::Emit(Op::Constant { to: parent, index }));
        } else {
            let null = self.constant(Value::NULL);
            let (site, on) = (self.site(Name::PROTOTYPE), self.label());
            tasks.extend([
                Task::Value(class.heritage, parent),
                Task::Emit(Op::Heritage { a: parent }),
                Task::Emit(Op::Constant {
                    to: above,
                    index: null,
                }),
                Task::Jump(Op::JumpNullish { a: parent, at: on }),
                Task::Emit(Op::GetProperty {
                    to: above,
                    object: parent,
                    site,
                }),
                Task::Place(on),
            ]);
        }
        let Node::Function(constructor) = self.node(class.constructor) else {
            unreachable!("a class has a constructor");
        };
        tasks.extend([
            Task::Emit(Op::Class {
                to: made,
                from: parent,
                function: self.first_code + constructor,
            }),
            Task::Elements {
                class: number,
                at: 0,
                made,
            },
            Task::CloseScope(class.scope),
            Task::Emit(Op::Move { to, from: made }),
            Task::Free(free),
        ]);
        self.plan(&tasks);
    }

    /// One element of a class, and then those behind it; at the end the fields and the name.
    pub(super) fn elements(&mut self, number: u32, at: u32, made: Reg) {
        let script = self.script;
        let class = &script.classes[number as usize];
        let free = self.free;
        let mut tasks = Vec::new();
        let Some(element) = class.elements.get(at as usize) else {
            let f = self.take();
            let form = Form::Plain;
            if let Some(fields) = class.fields {
                tasks.extend([
                    Task::Emit(Op::Closure {
                        to: f,
                        form,
                        function: self.first_code + fields,
                    }),
                    Task::Emit(Op::SetHome {
                        function: f,
                        home: made + 1,
                    }),
                    Task::Emit(Op::SetFields {
                        class: made,
                        function: f,
                    }),
                ]);
            }
            if class.itself != 0 {
                tasks.push(Task::Initialize {
                    target: class.itself,
                    value: made,
                    from: 0,
                });
            }
            if let Some(statics) = class.statics {
                let this = self.take();
                tasks.extend([
                    Task::Emit(Op::Closure {
                        to: f,
                        form,
                        function: self.first_code + statics,
                    }),
                    Task::Emit(Op::SetHome {
                        function: f,
                        home: made,
                    }),
                    Task::Emit(Op::Move {
                        to: this,
                        from: made,
                    }),
                    Task::Emit(Op::Call {
                        to: f,
                        from: f,
                        count: 0,
                        is_bare: false,
                    }),
                ]);
            }
            tasks.push(Task::Free(free));
            return self.plan(&tasks);
        };
        let on = if element.is_static { made } else { made + 1 };
        let (key, f) = (self.take(), self.take());
        let private = match self.node(element.key) {
            Node::PrivateName { name, .. } => Some(name),
            _ => None,
        };
        let (kind, member) = match element.kind {
            ElementKind::Method => (PropertyKind::Method, Member::Method),
            ElementKind::Getter => (PropertyKind::Getter, Member::Getter),
            ElementKind::Setter => (PropertyKind::Setter, Member::Setter),
            ElementKind::Field | ElementKind::StaticBlock => {
                if let Some(&index) = self.plan.owns.get(&Own::Key(number, at)) {
                    self.key(element.key, key, &mut tasks);
                    tasks.push(Task::Emit(Op::InitCell {
                        value: key,
                        up: 0,
                        index,
                    }));
                }
                tasks.extend([
                    Task::Free(free),
                    Task::Elements {
                        class: number,
                        at: at + 1,
                        made,
                    },
                ]);
                return self.plan(&tasks);
            }
        };
        if private.is_none() {
            self.key(element.key, key, &mut tasks);
        }
        tasks.push(Task::Value(element.value, f));
        self.member(element.value, [f, on, key], kind, &mut tasks);
        match private {
            None => tasks.push(Task::Emit(Op::Define {
                object: on,
                key,
                value: f,
                member,
            })),
            Some(name) if element.is_static => {
                let key = self.private_name(number, name, &mut tasks);
                tasks.push(Task::Emit(Op::DefinePrivate {
                    object: on,
                    key,
                    value: f,
                    member,
                }));
            }
            Some(_) => tasks.push(Task::Emit(Op::InitCell {
                value: f,
                up: 0,
                index: self.plan.owns[&Own::Method(number, at)],
            })),
        }
        tasks.extend([
            Task::Free(free),
            Task::Elements {
                class: number,
                at: at + 1,
                made,
            },
        ]);
        self.plan(&tasks);
    }

    /// A cell with the private name that a class gives a word.
    pub(super) fn private_name(&mut self, class: u32, name: Name, tasks: &mut Vec<Task>) -> Reg {
        let to = self.take();
        let Some(&index) = self.plan.owns.get(&Own::Private(class, name)) else {
            // No scope opens between here and where the name is used.
            let (up, index) = self.private_around(name).expect("the parser found it");
            tasks.push(Task::Emit(Op::GetCell { to, up, index }));
            return to;
        };
        tasks.push(Task::OwnCell { class, index, to });
        to
    }

    /// Reads a cell that a class keeps in its scope.
    pub(super) fn own_cell(&mut self, class: u32, index: u32, to: Reg) {
        let up = self.up(self.script.classes[class as usize].scope);
        self.emit(Op::GetCell { to, up, index });
    }

    /// The class whose initializers the function is, and the tasks of all of them: ECMAScript §7.3.33
    /// InitializeInstanceElements ( O, constructor ), the private methods first.
    pub(super) fn initializers(&mut self) -> Result<Vec<Task>, &'static str> {
        let script = self.script;
        let is_static = self.function().kind == FunctionKind::Statics;
        let own = Some(self.function);
        let number = script.classes.iter().position(|class| {
            let of = if is_static {
                class.statics
            } else {
                class.fields
            };
            of == own
        });
        let number = number.expect("initializers are a class's") as u32;
        let class = &script.classes[number as usize];
        // Each initializer opens a scope of its own.
        self.in_class = Some(class.scope);
        let mut tasks = Vec::new();
        for (i, element) in class.elements.iter().enumerate() {
            let Node::PrivateName { name, .. } = self.node(element.key) else {
                continue;
            };
            let member = match element.kind {
                ElementKind::Method => Member::Method,
                ElementKind::Getter => Member::Getter,
                ElementKind::Setter => Member::Setter,
                _ => continue,
            };
            if element.is_static || is_static {
                continue;
            }
            let free = self.free;
            let key = self.private_name(number, name, &mut tasks);
            let value = self.take();
            tasks.extend([
                Task::OwnCell {
                    class: number,
                    index: self.plan.owns[&Own::Method(number, i as u32)],
                    to: value,
                },
                Task::Emit(Op::DefinePrivate {
                    object: cell::THIS,
                    key,
                    value,
                    member,
                }),
            ]);
            self.free = free;
        }
        tasks.push(Task::Fields {
            class: number,
            at: 0,
            is_static,
        });
        Ok(tasks)
    }

    /// One field or static block, and then those behind it.
    pub(super) fn fields(&mut self, number: u32, at: u32, is_static: bool) {
        let script = self.script;
        let Some(element) = script.classes[number as usize].elements.get(at as usize) else {
            return;
        };
        let free = self.free;
        let mut tasks = Vec::new();
        if element.is_static == is_static {
            match element.kind {
                ElementKind::StaticBlock => tasks.push(Task::Statement(element.value)),
                ElementKind::Field => self.field(number, at, element, &mut tasks),
                _ => {}
            }
        }
        tasks.extend([
            Task::Free(free),
            Task::Fields {
                class: number,
                at: at + 1,
                is_static,
            },
        ]);
        self.plan(&tasks);
    }

    /// ECMAScript §7.3.32 DefineField ( receiver, fieldRecord ).
    fn field(&mut self, number: u32, at: u32, element: &ClassElement, tasks: &mut Vec<Task>) {
        let object = cell::THIS;
        let private = match self.node(element.key) {
            Node::PrivateName { name, .. } => Some(name),
            _ => None,
        };
        let key = match private {
            Some(name) => self.private_name(number, name, tasks),
            None => {
                let key = self.take();
                match self.plan.owns.get(&Own::Key(number, at)) {
                    Some(&index) => tasks.push(Task::OwnCell {
                        class: number,
                        index,
                        to: key,
                    }),
                    None => self.key(element.key, key, tasks),
                }
                key
            }
        };
        let value = self.take();
        if element.scope == 0 {
            tasks.push(Task::Value(element.value, value));
        } else {
            tasks.extend([
                Task::OpenScope(element.scope),
                Task::Value(element.value, value),
                Task::CloseScope(element.scope),
            ]);
        }
        self.member(
            element.value,
            [value, object, key],
            PropertyKind::Value,
            tasks,
        );
        let member = Member::Value;
        tasks.push(Task::Emit(if private.is_some() {
            Op::DefinePrivate {
                object,
                key,
                value,
                member,
            }
        } else {
            Op::Define {
                object,
                key,
                value,
                member,
            }
        }));
    }

    /// The constructor of a class with a heritage whose text has none: it passes its arguments on, without a look at the
    /// iterator of arrays.
    pub(super) fn passes_on(&mut self) -> Vec<Task> {
        self.rest = self.take();
        self.new_target = self.take();
        let from = self.take();
        let (new_target, arguments) = (self.take(), self.take());
        vec![
            Task::Emit(Op::SuperConstructor {
                to: from,
                function: cell::FUNCTION,
            }),
            Task::Emit(Op::Move {
                to: new_target,
                from: self.new_target,
            }),
            Task::Emit(Op::Move {
                to: arguments,
                from: self.rest,
            }),
            Task::Emit(Op::ConstructWith {
                to: cell::THIS,
                from,
            }),
            Task::Emit(Op::Fields {
                this: cell::THIS,
                function: cell::FUNCTION,
            }),
        ]
    }

    /// Whether an object is `super`, whose members are read in another way.
    pub(super) fn is_super(&self, object: At) -> bool {
        matches!(self.node(object), Node::Super { .. })
    }

    /// The key of a member of `super`, with the home object in the cell behind it, and `this`.
    pub(super) fn super_place(
        &mut self,
        member: At,
        then: &[At],
        tasks: &mut Vec<Task>,
    ) -> (Reg, Reg) {
        let (object, key) = match self.node(member) {
            Node::Member { object, name } => (object, Err(name)),
            Node::Index { object, key } => (object, Ok(key)),
            node => unreachable!("{node:?} is no member"),
        };
        let Node::Super { this, home } = self.node(object) else {
            unreachable!("just asked");
        };
        let this = self.operand(this, then, tasks);
        let (key_cell, home_cell) = (self.take(), self.take());
        match key {
            Ok(key) => tasks.push(Task::Value(key, key_cell)),
            Err(name) => {
                let index = self.constant(Value::name(name.0));
                tasks.push(Task::Emit(Op::Constant {
                    to: key_cell,
                    index,
                }));
            }
        }
        tasks.push(Task::Value(home, home_cell));
        (key_cell, this)
    }

    /// ECMAScript §13.3.7.1 Runtime Semantics: Evaluation of `super(...)`.
    pub(super) fn super_call(&mut self, names: At, arguments: List, to: Reg) {
        let free = self.free;
        let mut tasks = Vec::new();
        let function = self.operand(names + 1, &[], &mut tasks);
        let (from, new_target) = (self.take(), self.take());
        tasks.extend([
            Task::Emit(Op::SuperConstructor { to: from, function }),
            Task::Value(names + 2, new_target),
        ]);
        let made = from;
        let call = match self.arguments(arguments, &mut tasks) {
            Some(count) => Op::Construct {
                to: made,
                from,
                count,
            },
            None => Op::ConstructWith { to: made, from },
        };
        tasks.push(Task::Emit(call));
        tasks.extend([
            Task::BindThis { names, value: made },
            Task::Emit(Op::Fields {
                this: made,
                function,
            }),
            Task::Emit(Op::Move { to, from: made }),
            Task::Free(free),
        ]);
        self.plan(&tasks);
    }

    /// ECMAScript §9.1.1.3.1 BindThisValue ( envRec, val ).
    pub(super) fn bind_this(&mut self, names: At, value: Reg) {
        let Some(binding) = self.binding(names) else {
            let free = self.free;
            let was = self.take();
            let (up, index) = self.this_around();
            self.emit(Op::GetCellOrHole { to: was, up, index });
            self.emit(Op::Unbound { a: was });
            self.emit(Op::InitCell { value, up, index });
            self.free = free;
            return;
        };
        match self.home_of(binding).expect("its scope is open") {
            Home::Cell(to) => {
                self.emit(Op::Unbound { a: to });
                self.emit(Op::Move { to, from: value });
            }
            Home::Environment(index) => {
                let free = self.free;
                let was = self.take();
                let up = self.up(self.script.bindings[binding as usize].scope);
                self.emit(Op::GetCellOrHole { to: was, up, index });
                self.emit(Op::Unbound { a: was });
                self.emit(Op::InitCell { value, up, index });
                self.free = free;
            }
        }
    }

    /// A cell with the `this` of a derived constructor, a hole where no `super()` has made it.
    pub(super) fn this_of_constructor(&mut self) -> Reg {
        let scope = self.function().scope;
        let script = self.script;
        let bindings = &script.scopes[scope as usize].bindings;
        let this = bindings
            .iter()
            .copied()
            .find(|i| script.bindings[*i as usize].declared == Declared::This);
        match this.and_then(|binding| self.home_of(binding)) {
            Some(Home::Cell(at)) => at,
            None => cell::THIS,
            Some(Home::Environment(index)) => {
                let to = self.take();
                let up = self.up(scope);
                self.emit(Op::GetCellOrHole { to, up, index });
                to
            }
        }
    }
}
