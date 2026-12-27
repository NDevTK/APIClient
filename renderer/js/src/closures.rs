//! The functions of a page's own scripts that a world can reach, for who calls one that nothing was seen to call.

use crate::object::{Class, Object, ObjectValue, flag, function};
use crate::store::Store;
use renderer_content::tree::FunctionKind;
use renderer_heap::{Mem, Ref, Value, World};
use std::collections::{HashMap, HashSet};

#[derive(Clone, PartialEq, Eq, Debug)]
/// A function, with what a call of it finds: the object that holds it as a property, or one that inherits it from that where there is
/// one, and else undefined.
pub struct Closure {
    pub code: u32,
    pub function: Ref<Object>,
    pub this: Value,
}

impl Closure {
    /// How many arguments the function names, or of a class as many less than -1.
    pub fn takes(&self, store: &Store) -> i32 {
        let (source, number) = store.source_of(self.code);
        let of = &source.tree.functions[number as usize];
        let count = i32::try_from(of.parameters.count).expect("the parameters of a text");
        match of.kind {
            FunctionKind::Constructor | FunctionKind::Derived => -count - 1,
            _ => count,
        }
    }

    /// The same in a world that may have made its records itself, if a function of the code stands there. One that ran as the other did has
    /// them at the same places in a release build, and only what it did since may be another; else they are looked for.
    pub fn found_in(&self, world: &World) -> Option<Closure> {
        if self.is_in(&world.mem) {
            return Some(self.clone());
        }
        let (all, _) = closures(world, |code| code == self.code);
        all.into_iter().next()
    }

    /// Whether the function stands there in this world, and its `this` as `closures` finds one.
    fn is_in(&self, mem: &Mem) -> bool {
        let function = Value::object(self.function);
        let is_it = mem.begins(self.function) && {
            let object = mem.get(self.function);
            object.is(Class::Function)
                && object.own_cell(function::CODE) == Value::int(self.code as i32)
        };
        let holds = |r: Ref<Object>| mem.get(r).values(mem).any(|v| v == function);
        let is_its = |r: Ref<Object>| {
            mem.begins(r) && (holds(r) || mem.get(r).prototype.some().is_some_and(holds))
        };
        is_it && self.this.as_object().is_none_or(is_its)
    }
}

/// The first function of each code that is wanted, in the order in which they were made, and how many records were looked at.
pub fn closures(world: &World, is_wanted: impl Fn(u32) -> bool) -> (Vec<Closure>, usize) {
    let (mut all, mut met) = (Vec::new(), HashSet::new());
    let mut places = HashMap::new();
    let mut looked = world.each::<Object>(&mut |r, object| {
        // Residual. Not covered: the functions of a frame and of a worker. The next diff builds: a call in the realm and on the stack of the
        // agent whose function it is. Absence shows as: a worker's script of which nothing is called that it does not call itself.
        if !object.is(Class::Function) || object.has(flag::INNER) {
            return;
        }
        let code = object.own_cell(function::CODE).as_int();
        let code = code.expect("a function has its code") as u32;
        if is_wanted(code) && met.insert(code) {
            places.insert(Value::object(r), all.len());
            all.push(Closure {
                code,
                function: r,
                this: Value::UNDEFINED,
            });
        }
    });
    if all.is_empty() {
        return (all, looked);
    }
    let mem = &world.mem;
    // The first object under each other.
    let mut heirs = HashMap::new();
    looked += world.each::<Object>(&mut |r, object| {
        if let Some(above) = object.prototype.some() {
            heirs.entry(above.number()).or_insert(r);
        }
        if object.is(Class::Array) {
            return;
        }
        for v in object.values(mem) {
            if let Some(at) = places.get(&v)
                && all[*at].this == Value::UNDEFINED
            {
                all[*at].this = Value::object(r);
            }
        }
    });
    for of in &mut all {
        let heir = of.this.as_object().and_then(|r| heirs.get(&r.number()));
        // A function is the `constructor` of its own prototype.
        let is_own = |r: &&Ref<Object>| Some(**r) != of.this.as_object();
        if let Some(heir) = heir.filter(is_own) {
            of.this = Value::object(*heir);
        }
    }
    (all, looked)
}
