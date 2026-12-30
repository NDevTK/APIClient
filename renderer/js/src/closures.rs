//! The functions of a page's own scripts that a world can reach, for who calls one that nothing was seen to call.

use crate::interpret::{self, Interpreter};
use crate::machine::{self, A, B, C, D, Machine};
use crate::object::{Class, Object, ObjectValue, Row, flag, function};
use crate::property::Key;
use crate::store::{DICTIONARY, Name, Store};
use renderer_base::hash::Numbered;
use renderer_content::code::{self, Op};
use renderer_content::tree::FunctionKind;
use renderer_heap::{Mem, Ref, Root, Stack, Value, World};
use std::collections::{HashMap, HashSet, VecDeque};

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

    /// Whether the function stands there in this world, and its `this` as `closures` finds one.
    pub fn is_in(&self, mem: &Mem) -> bool {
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

/// What walks of whole worlds found, the last first: of each code the first function. Worlds that parted behind the place of one have the same
/// functions where it found them, so that one walk answers for all of them.
#[derive(Default)]
pub struct Walks(VecDeque<(u32, HashMap<u32, Closure>)>);

/// How many walks are kept.
const WALKS: usize = 8;

impl Walks {
    /// The function of the code of `of` in a world that may have made its records itself, if one stands there. One that ran as the world of
    /// `of` did has it at the same place in a release build, and only what it did since may be another; else it is looked for.
    pub fn find(&mut self, world: &World, of: &Closure) -> Option<Closure> {
        if of.is_in(&world.mem) {
            return Some(of.clone());
        }
        let there = |walk: &HashMap<u32, Closure>| {
            let found = walk.get(&of.code)?;
            found.is_in(&world.mem).then(|| found.clone())
        };
        let known = self.0.iter().enumerate();
        if let Some((at, found)) = known
            .filter_map(|(at, of)| Some((at, there(&of.1)?)))
            .next()
        {
            self.0.swap(0, at);
            return Some(found);
        }
        there(self.walk(world, 0))
    }

    /// The function of this code that something leads to in this very world, or in one that was made again as it. `number`: that of the world, which is not 0
    /// and which no other has.
    pub fn reaches(&mut self, world: &World, number: u32, code: u32) -> Option<Closure> {
        debug_assert_ne!(number, 0, "the walks of `find` have none");
        if let Some(at) = self.0.iter().position(|(of, _)| *of == number) {
            self.0.swap(0, at);
            let found = self.0[0].1.get(&code)?;
            if found.is_in(&world.mem) {
                return Some(found.clone());
            }
            // One that was made again has its records at other places in a build with asserts.
            self.0.pop_front();
        }
        self.walk(world, number).get(&code).cloned()
    }

    fn walk(&mut self, world: &World, number: u32) -> &HashMap<u32, Closure> {
        let (all, _) = closures(world, 0, None, |_| true, &mut |_, _| ());
        let all = all.into_iter().map(|found| (found.code, found));
        self.0.push_front((number, all.collect()));
        self.0.truncate(WALKS);
        &self.0[0].1
    }
}

/// The first function of each code that is wanted, in the order in which they were made, and how many records it has. `from`: of those made since the world gave this for `World::now`, or 0. `before`: what was forked from it then, as
/// `World::reached` has it.
pub fn closures(
    world: &World,
    from: u64,
    before: Option<&Root>,
    is_wanted: impl Fn(u32) -> bool,
    also: &mut dyn FnMut(Ref<Object>, &Object),
) -> (Vec<Closure>, usize) {
    let (mut all, mut met) = (Vec::new(), HashSet::new());
    let is_one = |object: &Object| {
        let code = object
            .is(Class::Function)
            .then(|| object.own_cell(function::CODE));
        code.and_then(Value::as_int)
            .is_some_and(|code| is_wanted(code as u32))
    };
    if from > 0 {
        let (may_have, looked) = world.may_have_since(from, &is_one);
        if !may_have {
            return (all, looked);
        }
    }
    let reached = world.reached(from, before);
    let mut places: Numbered<Value, usize> = Numbered::default();
    let looked = world.each_of::<Object>(&reached, &mut |r, object| {
        also(r, object);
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
    let mut heirs: Numbered<u64, Ref<Object>> = Numbered::default();
    world.each_of::<Object>(&reached, &mut |r, object| {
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

/// Where an object has a function: under this name.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Held {
    pub object: Ref<Object>,
    pub name: Name,
}

/// A call that a path is about to do and rests at: `Rest::Missing`.
#[derive(Debug)]
pub struct Met {
    /// The page's code that does it, and the instruction there.
    pub site: (u32, u32),
    pub callee: Value,
    pub this: Value,
    pub given: Vec<Value>,
    /// The object that the caller has at hand, or who called that one, which has the callee as a member.
    pub held: Option<Held>,
}

/// Calls of the page that are looked through for who holds a function.
///
/// A placeholder: who takes a function from an object to call it has the object in a variable, and what runs it is a helper of that at the most.
const HOLDERS: usize = 3;

impl Held {
    /// The member of an ordinary object that this function is.
    pub fn of(store: &Store, mem: &Mem, object: Value, function: Value) -> Option<Held> {
        let r = object.as_object()?;
        let of = mem.get(r);
        // One with a map of its own had members taken away, or has very many: it is no part of a page that others are like.
        if !of.is(Class::Ordinary) || of.shape() == DICTIONARY {
            return None;
        }
        let mut keys = store.keys(of.shape());
        let (name, _, _) = keys.find(|(_, cell, _)| Object::cell(mem, r, *cell) == function)?;
        Some(Held { object: r, name })
    }

    /// The names of all members of that object.
    pub fn names(&self, store: &Store, mem: &Mem) -> Vec<Name> {
        let keys = store.keys(mem.get(self.object).shape());
        keys.map(|(name, _, _)| name).collect()
    }
}

/// The call that the path rests at. `None` for a construction, and outside of all scripts.
pub fn met(store: &Store, mem: &Mem, stack: &Stack) -> Option<Met> {
    let site = interpret::asks_at(mem, stack)?;
    let running = stack.running();
    let cell = |at: usize| stack.cell(mem, running, at);
    let entered = cell(machine::cell::MACHINE as usize).as_int();
    let (callee, this, given) = if entered.is_some() {
        debug_assert_eq!(entered, Some(Machine::Enter.number()), "it enters a call");
        if cell(C) != Value::UNDEFINED {
            return None;
        }
        let row = Row::at(cell(D));
        let cells = *mem.get(row).cells;
        let given = (0..cells.len()).map(|i| cells.get(mem, i).unwrap_or(Value::UNDEFINED));
        (cell(A), cell(B), given.collect())
    } else {
        let Op::Call {
            from,
            count,
            is_bare,
            ..
        } = store.code(site.0).ops[site.1 as usize]
        else {
            return None;
        };
        let from = from as usize;
        let given = (0..count as usize).map(|i| cell(from + 2 + i)).collect();
        let this = if is_bare {
            Value::UNDEFINED
        } else {
            cell(from + 1)
        };
        (cell(from), this, given)
    };
    let first = Some(running);
    let frames = std::iter::successors(first, |frame| stack.caller(mem, *frame));
    let is_page = |frame: &_| {
        let machine = stack.cell(mem, *frame, machine::cell::MACHINE as usize);
        machine.as_int().is_none()
    };
    let mut held = Held::of(store, mem, this, callee);
    for frame in frames.filter(is_page).take(HOLDERS) {
        let code = stack.cell(mem, frame, code::cell::FUNCTION as usize);
        let code = code.as_object().expect("a frame names its function");
        let code = mem.get(code).own_cell(function::CODE).as_int();
        let code = store.code(code.expect("a function has its code") as u32);
        let mut cells = (code::cell::THIS as usize..code.frame as usize).rev();
        held = held.or_else(|| {
            cells.find_map(|at| Held::of(store, mem, stack.cell(mem, frame, at), callee))
        });
    }
    Some(Met {
        site,
        callee,
        this,
        given,
        held,
    })
}

impl Interpreter<'_> {
    /// Runs the machine on these operands in the place of the call that the path rests at: what it gives goes where the callee's result would.
    pub fn exchanges<const N: usize>(
        &mut self,
        mem: &mut Mem,
        stack: &mut Stack,
        machine: Machine,
        given: [Value; N],
    ) {
        let entered = stack.frame()[machine::cell::MACHINE as usize].as_int();
        if entered.is_some() {
            stack.pop(mem);
        } else {
            // What a frame gets is of the instruction before the one that it goes on at.
            let frame = stack.frame();
            let next = interpret::resting(frame) + 1;
            frame[code::cell::PC as usize] = Value::int(next as i32);
        }
        self.push_machine(mem, stack, machine, &machine::operands(given));
    }

    /// Gives an ordinary object the members of another in the place of its own.
    pub fn becomes(&mut self, mem: &mut Mem, r: Ref<Object>, other: Ref<Object>) {
        let store = self.store;
        let all = |of: &Object| -> Vec<_> { store.keys(of.shape()).collect() };
        for (name, _, _) in all(mem.get(r)) {
            self.delete(mem, r, Key::Name(name));
        }
        for (name, cell, attributes) in all(mem.get(other)).into_iter().rev() {
            let value = Object::cell(mem, other, cell);
            self.add(mem, r, Key::Name(name), value, attributes);
        }
    }
}
