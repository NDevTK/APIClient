//! A function that stands in the code of another which did not come so far, or which nobody called: made with the scopes around it, whose
//! variables are what somebody says. What its text has outside of all functions is the page's own.

use crate::access::imported;
use crate::interpret::{Interpreter, environment_of};
use crate::object::{Class, Environment, Object, ObjectValue, function};
use crate::property::Key;
use crate::spot::Spot;
use crate::store::{Name, Store};
use crate::unknown;
use renderer_content::source::Source;
use renderer_content::tree::{Declared, Node, ScopeKind};
use renderer_heap::{Mem, Ref, Value};
use std::collections::{HashMap, HashSet};

/// The scopes around a function in its text, the innermost first, without that of the text.
fn around(source: &Source, function: u32) -> impl Iterator<Item = u32> {
    let scopes = &source.tree.scopes;
    let own = source.tree.functions[function as usize].scope;
    let outer = move |scope: &u32| scopes[*scope as usize].outer;
    std::iter::successors(outer(&own), outer).take_while(|scope| *scope != 0)
}

/// Whether [`Interpreter::make_inside`] makes this one: it stands in another function, and in no class, whose scope has more than its names say.
pub fn is_inside(source: &Source, function: u32) -> bool {
    let scopes = &source.tree.scopes;
    let is_open = |scope: u32| {
        let of = &scopes[scope as usize];
        let is_class = matches!(of.kind, ScopeKind::Class | ScopeKind::Initializer);
        !is_class && !of.dynamic
    };
    let mut all = around(source, function).peekable();
    all.peek().is_some() && all.all(is_open)
}

/// The member of an object of a JSON text, which the text at hand may lack.
pub fn member(interpreter: &mut Interpreter<'_>, mem: &mut Mem, of: Value, name: Name) -> Value {
    let Some(object) = unknown::known(mem, of).and_then(Value::as_object) else {
        return Value::UNDEFINED;
    };
    let key = Key::Name(name);
    let own = interpreter.own(mem, object, key).map(|own| own.value);
    let value = own.or_else(|| Spot::lacks(interpreter.store, mem, object, key));
    value.unwrap_or(Value::UNDEFINED)
}

fn constant(node: Node) -> Option<Value> {
    Some(match node {
        Node::Text(name) => Value::name(name.0),
        Node::Number(v) => Value::number(v),
        Node::Boolean(v) => Value::boolean(v),
        Node::Null => Value::NULL,
        _ => return None,
    })
}

/// The environment of a text's own scope, or what is around that where it has none, by any function of the text.
fn outside(store: &Store, mem: &Mem, of: Ref<Object>) -> Ref<Environment> {
    let code = mem.get(of).own_cell(function::CODE).as_int();
    let (source, number) = store.source_of(code.expect("a function has its code") as u32);
    let mut at = environment_of(mem.get(of).own_cell(function::ENVIRONMENT));
    for scope in around(source, number) {
        if source.plan.sizes[scope as usize] != 0 {
            at = mem.get(at).outer;
        }
    }
    at
}

/// The code of the function that a name of the text's own scope is, one that it imports among them, by any function of the text.
pub fn function_named(store: &Store, mem: &Mem, of: Ref<Object>, binding: u32) -> Option<u32> {
    let object = mem.get(value_named(store, mem, of, binding)?.as_object()?);
    let code = object
        .is(Class::Function)
        .then(|| object.own_cell(function::CODE))?;
    Some(code.as_int()? as u32)
}

/// The value that a name of the text's own scope has, one that it imports among them, by any function of the text. None is one that has none yet, as that of
/// a module in a circle of imports which did not run by now.
///
/// Residual. Not covered: `Callers::comes` reads each script once, so what such a name has later. The next diff builds: it is read again once the module ran.
/// Absence shows as: an argument that is a constant of another module, with a value that is made up.
pub fn value_named(store: &Store, mem: &Mem, of: Ref<Object>, binding: u32) -> Option<Value> {
    let code = mem.get(of).own_cell(function::CODE).as_int()?;
    let (source, _) = store.source_of(code as u32);
    let home = source.plan.homes[binding as usize]?;
    let value = imported(mem, Environment::get(mem, outside(store, mem, of), home));
    (value != Value::HOLE).then_some(value)
}

/// What names of the scopes around the function are, by any that its text reads there: none for one of a scope that is not around it.
pub fn values_of(store: &Store, mem: &Mem, of: Ref<Object>, names: &[u32]) -> Vec<Value> {
    let code = mem.get(of).own_cell(function::CODE).as_int();
    let (source, number) = store.source_of(code.expect("a function has its code") as u32);
    let mut at = environment_of(mem.get(of).own_cell(function::ENVIRONMENT));
    let mut environments = HashMap::new();
    for scope in around(source, number) {
        environments.insert(scope, at);
        if source.plan.sizes[scope as usize] != 0 {
            at = mem.get(at).outer;
        }
    }
    environments.insert(0, at);
    let value = |name: &u32| {
        let scope = source.tree.bindings[*name as usize].scope;
        let home = source.plan.homes[*name as usize]?;
        let of = *environments.get(&scope)?;
        Some(imported(mem, Environment::get(mem, of, home)))
    };
    names.iter().filter_map(value).collect()
}

impl Interpreter<'_> {
    /// Makes the function of this code, `beside`: any function of the same text. In the scopes between it and the text's own a name that is
    /// declared as a function is that function, one that is never written again has its constant, and any other is the member of `lacks` that its name says.
    ///
    /// Residual. Not covered: a value that the page's own code computes for a name, as in `const api = useApi()`. The next diff builds: the
    /// declaration is run for it, with these scopes. Absence shows as: both arms of a setting that a call reads and that nobody ever changes.
    pub fn make_inside(
        &mut self,
        mem: &mut Mem,
        beside: Ref<Object>,
        code: u32,
        lacks: Value,
    ) -> Ref<Object> {
        let store: &Store = self.store;
        let (source, number) = store.source_of(code);
        debug_assert!(is_inside(source, number), "it is one that can be made so");
        let (sizes, homes) = (&source.plan.sizes, &source.plan.homes);
        let mut inner = outside(store, mem, beside);
        let mut scopes: Vec<u32> = around(source, number).collect();
        scopes.reverse();
        let mut made = HashMap::from([(0, inner)]);
        for scope in &scopes {
            if sizes[*scope as usize] != 0 {
                inner = Environment::of(mem, inner, sizes[*scope as usize] as usize);
            }
            made.insert(*scope, inner);
        }
        let mut had = HashSet::new();
        // The nearest has its name for itself.
        for scope in scopes.iter().rev() {
            for binding in &source.tree.scopes[*scope as usize].bindings {
                let Some(home) = homes[*binding as usize] else {
                    continue;
                };
                let of = &source.tree.bindings[*binding as usize];
                let first = source.first(*binding);
                let node = first.map(|first| source.tree.node(source.tree.bare(first.value)));
                let is_const = first.is_some_and(|first| !first.is_written);
                let function = match node {
                    Some(Node::Function(function)) => Some(function),
                    _ => None,
                };
                // One that is written where its name is declared stands in that scope, or in one that is open while its value is made.
                let within = function.and_then(|function| {
                    let scope = source.tree.functions[function as usize].scope;
                    let outer = source.tree.scopes[scope as usize].outer?;
                    Some((function, *made.get(&outer)?))
                });
                let value = if let Some((function, within)) = within {
                    let form = source.tree.functions[function as usize].form();
                    let made = self.closure(mem, source.first_code + function, within, form);
                    Value::object(made)
                } else if let Some(value) = node.and_then(constant).filter(|_| is_const) {
                    value
                } else {
                    let name = match of.declared {
                        Declared::This => store.name("this"),
                        _ => first.map_or(of.name, |first| first.name),
                    };
                    let name = match had.insert(name) {
                        true => name,
                        false => store.name(&format!("{} {scope}", store.text(name))),
                    };
                    member(self, mem, lacks, name)
                };
                Environment::set(mem, made[scope], home, value);
            }
        }
        let form = source.tree.functions[number as usize].form();
        let scope = source.tree.functions[number as usize].scope;
        let outer = source.tree.scopes[scope as usize].outer;
        self.closure(mem, code, made[&outer.expect("it is inside")], form)
    }
}
