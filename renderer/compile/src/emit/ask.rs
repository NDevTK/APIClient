//! Names that the text alone does not settle: those in a `with`, those beside a sloppy direct `eval`, which may declare variables,
//! and in the text of a direct `eval` those of what is around it. ECMAScript §9.1.2.1 GetIdentifierReference ( envRecord, name,
//! strict ) goes out through the scopes: an object that may have the name is asked when the code runs, and a binding is found here.

use super::Emitter;
use renderer_content::code::{Op, Reg};
use renderer_content::source::{Own, Site, Source};
use renderer_content::store::Name;
use renderer_content::tree::{At, Declared, Meaning, Node, ScopeKind};
use renderer_heap::Value;

/// An object that may have the name, in a cell of an environment.
#[derive(Clone, Copy)]
pub(super) struct Asked {
    up: u16,
    index: u32,
    is_with: bool,
}

/// What the name is if no object has it.
#[derive(Clone, Copy)]
pub(super) enum End {
    /// A binding of this text.
    Binding(u32),
    /// One of a text around a direct `eval`.
    Around {
        up: u16,
        index: u32,
        declared: Declared,
    },
    /// The property of an object that has the variables of an `eval`.
    Object {
        up: u16,
        index: u32,
    },
    Global,
}

/// Whether variables are declared in a scope of the kind.
fn has_variables(kind: ScopeKind) -> bool {
    matches!(
        kind,
        ScopeKind::Script
            | ScopeKind::Module
            | ScopeKind::Function
            | ScopeKind::Arrow
            | ScopeKind::Initializer
            | ScopeKind::Body
    )
}

/// A name that no object is asked for.
fn is_own(name: Name) -> bool {
    matches!(
        name,
        Name::THIS | Name::NEW_TARGET | Name::CALLEE | Name::HOME
    )
}

impl<'a> Emitter<'a> {
    /// The source that a scope is of, and none for this one, whose number is not known here.
    fn source_at(&self, site: Option<Site>) -> Option<&'a Source> {
        site.map(|site| self.store.source(site.source))
    }

    /// Whether objects are asked for what an identifier names, or the texts around this one.
    pub(super) fn is_open(&self, at: At) -> bool {
        match self.node(at) {
            Node::Identifier { meaning, .. } => match meaning {
                Meaning::Binding(_) => false,
                Meaning::Free => self.stands.is_some(),
                Meaning::AskedFree | Meaning::AskedBinding(_) => true,
            },
            _ => false,
        }
    }

    /// Goes out from the innermost open scope. `declares`: to where a variable of the name is declared, past every `with`.
    fn reference(&mut self, name: Name, meaning: Meaning, declares: bool) -> (Vec<Asked>, End) {
        let mut asked = Vec::new();
        let own = match meaning {
            Meaning::Binding(binding) | Meaning::AskedBinding(binding) => Some(binding),
            _ => None,
        };
        if declares && let Some(binding) = own {
            return (asked, End::Binding(binding));
        }
        let mut up = 0_u32;
        let (mut scope, mut site) = (self.scope, None::<Site>);
        loop {
            let source = self.source_at(site);
            let (tree, plan) = source.map_or((self.script, self.plan), |of| (&of.tree, &of.plan));
            let of = &tree.scopes[scope as usize];
            let binding = match source {
                None => own.filter(|own| tree.bindings[*own as usize].scope == scope),
                Some(source) => source.binding(scope, name),
            };
            let places =
                has_variables(of.kind) || of.kind == ScopeKind::Eval && self.is_strict(site);
            // A script binds no variables but only lexical declarations.
            let binding = binding.filter(|_| !declares || places && of.kind != ScopeKind::Script);
            let end = binding.map(|binding| {
                let declared = tree.bindings[binding as usize].declared;
                let end = match source {
                    None => End::Binding(binding),
                    Some(_) => End::Around {
                        up: up as u16,
                        index: plan.homes[binding as usize]
                            .expect("an `eval` may name each binding"),
                        declared,
                    },
                };
                (end, declared == Declared::Itself)
            });
            if let Some((end, false)) = end {
                return (asked, end);
            }
            if let Some(&index) = plan.owns.get(&Own::Object(scope)) {
                let (up, is_with) = (up as u16, of.kind == ScopeKind::With);
                match declares {
                    false if !is_own(name) => asked.push(Asked { up, index, is_with }),
                    true if places => return (asked, End::Object { up, index }),
                    _ => {}
                }
            }
            if let Some((end, _)) = end {
                return (asked, end);
            }
            up += u32::from(plan.sizes[scope as usize] != 0);
            if up > u16::MAX.into() {
                self.fail(
                    "a binding more than 65,535 environments away: the walk up needs a second step",
                );
                return (asked, End::Global);
            }
            match (of.outer, source) {
                (Some(outer), _) => scope = outer,
                (None, None) => site = self.stands,
                (None, Some(_)) => {
                    site = site.and_then(|site| Site { scope, ..site }.outer(self.store))
                }
            }
            if of.outer.is_none() {
                match site {
                    Some(site) => scope = site.scope,
                    None => return (asked, End::Global),
                }
            }
        }
    }

    /// Whether the text of a scope is strict from its start.
    fn is_strict(&self, site: Option<Site>) -> bool {
        let tree = self.source_at(site).map_or(self.script, |of| &of.tree);
        tree.functions[0].strict
    }

    fn name_of(&self, at: At) -> (Name, Meaning) {
        match self.node(at) {
            Node::Identifier { name, meaning } => (name, meaning),
            node => unreachable!("{node:?} is no identifier"),
        }
    }

    /// Whether an identifier that is a target or a callee has to ask an object, which then has a cell of its own.
    pub(super) fn asks(&mut self, at: At) -> bool {
        if !self.is_open(at) {
            return false;
        }
        let (name, meaning) = self.name_of(at);
        !self.reference(name, meaning, false).0.is_empty()
    }

    /// Puts the first object that has the name into the cell, or undefined. `this` gets it too where it is a `with`'s: ECMAScript
    /// §9.1.1.2.10 WithBaseObject ( ).
    pub(super) fn ask(&mut self, at: At, object: Reg, this: Option<Reg>) {
        let (name, meaning) = self.name_of(at);
        let (asked, _) = self.reference(name, meaning, false);
        let free = self.free;
        let has = self.take();
        let end = self.label();
        for Asked { up, index, is_with } in asked {
            let next = self.label();
            self.emit(Op::GetCellOrHole {
                to: object,
                up,
                index,
            });
            let site = self.site(name);
            self.emit(Op::HasName {
                to: has,
                object,
                is_with,
                site,
            });
            self.jump(Op::JumpFalse { a: has, at: next });
            if let Some(to) = this {
                let from = if is_with { object } else { self.undefined };
                self.emit(Op::Move { to, from });
            }
            self.jump(Op::Jump { at: end });
            self.put_label(next);
        }
        self.emit_constant(object, Value::UNDEFINED);
        if let Some(to) = this {
            self.emit_constant(to, Value::UNDEFINED);
        }
        self.put_label(end);
        self.free = free;
    }

    fn put_label(&mut self, label: u32) {
        self.labels[label as usize] = self.ops.len() as u32;
    }

    /// Reads an identifier from the object that `ask` found, or from where the text says. `quietly`: undefined for a name that
    /// nobody declared, as `typeof` has it.
    pub(super) fn load_name(&mut self, at: At, object: Option<Reg>, to: Reg, quietly: bool) {
        let (name, meaning) = self.name_of(at);
        let (_, end) = self.reference(name, meaning, false);
        let label = self.label();
        if let Some(object) = object {
            let own = self.label();
            self.jump(Op::JumpNullish { a: object, at: own });
            let site = self.site(name);
            self.emit(Op::GetProperty { to, object, site });
            self.jump(Op::Jump { at: label });
            self.put_label(own);
        }
        match end {
            End::Binding(binding) => self.load_binding(name, binding, to),
            End::Around {
                up,
                index,
                declared: Declared::Import,
            } => self.emit(Op::GetImport { to, up, index }),
            End::Around { up, index, .. } => self.emit(Op::GetCell { to, up, index }),
            End::Object { .. } => unreachable!("only a declaration ends at an object"),
            End::Global if name == Name::UNDEFINED => self.emit_constant(to, Value::UNDEFINED),
            End::Global => {
                let site = self.site(name);
                self.emit(match quietly {
                    true => Op::GetGlobalOrUndefined { to, site },
                    false => Op::GetGlobal { to, site },
                });
            }
        }
        self.put_label(label);
    }

    /// Reads an identifier that has to ask.
    pub(super) fn read_name(&mut self, at: At, to: Reg, quietly: bool) {
        let free = self.free;
        let object = self.asks(at).then(|| {
            let object = self.take();
            self.ask(at, object, None);
            object
        });
        self.load_name(at, object, to, quietly);
        self.free = free;
    }

    /// Writes an identifier to the first object that has the name, or to where the text says. ECMAScript §13.15.2 Runtime
    /// Semantics: Evaluation has the reference before the value; Chrome 159 looks for the object once it has the value.
    pub(super) fn store_name(&mut self, at: At, value: Reg) {
        let (name, meaning) = self.name_of(at);
        let (asked, end) = self.reference(name, meaning, false);
        let free = self.free;
        let label = self.label();
        if !asked.is_empty() {
            let object = self.take_beside(value);
            self.ask(at, object, None);
            let own = self.label();
            self.jump(Op::JumpNullish { a: object, at: own });
            let site = self.site(name);
            self.emit(Op::SetProperty {
                object,
                value,
                site,
            });
            self.jump(Op::Jump { at: label });
            self.put_label(own);
        }
        self.store_at(end, name, value);
        self.put_label(label);
        self.free = free;
    }

    /// A free cell, where the value may lie in the first free one, as a function's does.
    fn take_beside(&mut self, value: Reg) -> Reg {
        match self.take() {
            at if at == value => self.take(),
            at => at,
        }
    }

    fn store_at(&mut self, end: End, name: Name, value: Reg) {
        match end {
            End::Binding(binding) => self.store_binding(binding, name, value),
            End::Around {
                declared:
                    declared @ (Declared::Const
                    | Declared::Using
                    | Declared::AwaitUsing
                    | Declared::Import),
                ..
            } => {
                let using = matches!(declared, Declared::Using | Declared::AwaitUsing);
                self.emit(Op::ConstantAssigned { using });
            }
            // As in `store_binding`.
            End::Around {
                declared: Declared::Itself,
                ..
            } => {
                if self.script.functions[self.function as usize].strict {
                    self.emit(Op::ConstantAssigned { using: false });
                }
            }
            End::Around { up, index, .. } => self.emit(Op::SetCell { value, up, index }),
            End::Object { up, index } => {
                let object = self.take_beside(value);
                self.emit(Op::GetCellOrHole {
                    to: object,
                    up,
                    index,
                });
                let site = self.site(name);
                self.emit(Op::SetProperty {
                    object,
                    value,
                    site,
                });
            }
            End::Global => {
                let site = self.site(name);
                self.emit(Op::SetGlobal { value, site });
            }
        }
    }

    /// ECMAScript §13.5.1.2 Runtime Semantics: Evaluation of `delete` of a name.
    pub(super) fn delete_name(&mut self, at: At, to: Reg) {
        let (name, meaning) = self.name_of(at);
        let (asked, end) = self.reference(name, meaning, false);
        let free = self.free;
        let (object, key) = (self.take(), self.take());
        self.emit_constant(key, Value::name(name.0));
        let label = self.label();
        if !asked.is_empty() {
            let own = self.label();
            self.ask(at, object, None);
            self.jump(Op::JumpNullish { a: object, at: own });
            self.emit(Op::Delete { to, object, key });
            self.jump(Op::Jump { at: label });
            self.put_label(own);
        }
        if let End::Global = end {
            self.emit(Op::Global { to: object });
            self.emit(Op::Delete { to, object, key });
        } else {
            self.emit_constant(to, Value::FALSE);
        }
        self.put_label(label);
        self.free = free;
    }

    /// Gives the variable that a declaration makes its value, whatever object has the name: a function's.
    pub(super) fn bind_name(&mut self, at: At, value: Reg) {
        let (name, meaning) = self.name_of(at);
        let (_, end) = self.reference(name, meaning, true);
        let free = self.free;
        self.store_at(end, name, value);
        self.free = free;
    }

    /// ECMAScript §19.2.1.3 EvalDeclarationInstantiation ( body, varEnv, lexEnv, privateEnv, strict ), from step 12 on: the variables
    /// that the text of a direct `eval` declares outside of it. Whether they are the global object's.
    pub(super) fn declare_around(&mut self) -> bool {
        let script = self.script;
        // The text's own environment is not open yet.
        let own = u16::from(self.plan.sizes[0] != 0);
        for global in &script.globals {
            match self.reference(global.name, Meaning::Free, true).1 {
                End::Global => return true,
                End::Object { up, index } => {
                    let up = up - own;
                    let free = self.free;
                    let object = self.take();
                    self.emit(Op::GetCellOrHole {
                        to: object,
                        up,
                        index,
                    });
                    let site = self.site(global.name);
                    self.emit(Op::DeclareName { object, site });
                    self.emit(Op::InitCell {
                        value: object,
                        up,
                        index,
                    });
                    self.free = free;
                }
                // The function has it already.
                End::Binding(_) | End::Around { .. } => {}
            }
        }
        false
    }

    /// The cell of the `this` that `super()` gives a value, of a constructor around a direct `eval`.
    pub(super) fn this_around(&mut self) -> (u16, u32) {
        match self.reference(Name::THIS, Meaning::Free, false).1 {
            End::Around { up, index, .. } => (up, index),
            _ => unreachable!("a `super()` stands in a constructor"),
        }
    }

    /// The cell of a private name of a class around a direct `eval`.
    pub(super) fn private_around(&mut self, name: Name) -> Option<(u16, u32)> {
        let mut up = 0;
        let mut at = Some(self.scope);
        while let Some(scope) = at {
            up += u32::from(self.plan.sizes[scope as usize] != 0);
            at = self.script.scopes[scope as usize].outer;
        }
        let mut at = self.stands;
        while let Some(site) = at {
            let of = self.store.source(site.source);
            let classes = of.tree.classes.iter().zip(0..);
            for (_, class) in classes.filter(|(class, _)| class.scope == site.scope) {
                if let Some(&index) = of.plan.owns.get(&Own::Private(class, name)) {
                    return Some((up as u16, index));
                }
            }
            up += u32::from(of.plan.sizes[site.scope as usize] != 0);
            at = site.outer(self.store);
        }
        None
    }
}
