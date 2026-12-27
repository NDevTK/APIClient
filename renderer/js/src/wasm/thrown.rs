//! Exceptions: WebAssembly §4.2.12 "Tag Instances" and §4.2.13 "Exception Instances", and what a script has for them.

use super::Compiled;
use crate::interpret::Interpreter;
use crate::object::{Class, ObjectValue};
use crate::realm::Intrinsic;
use crate::store::{Name, Store};
use renderer_heap::{Cells, List, Mem, Ref, Value, record};
use renderer_wasm::{Catch, Caught, Function, Signature, Type};

record! {
    pub struct Tag = 154 {
        /// 1 for that of what scripts throw: WebAssembly JavaScript Interface §5.9.1 "JavaScript Exceptions".
        pub is_js: u16,
        /// The number of its signature in the store, whose parameters are what an exception of it has.
        pub signature: u32,
        /// The Tag object that a script has for it, or a hole.
        pub object: Value,
    }
}

record! {
    pub struct Exception = 156 {
        gap: u16,
        gap2: u32,
        pub tag: Ref<Tag>,
        /// Its values by the rows that registers have.
        pub numbers: List<u64>,
        pub references: List<Value>,
        /// The Exception object that a script has for it, or a hole.
        pub object: Value,
    }
}

impl Tag {
    pub fn new(mem: &mut Mem, signature: u32) -> Ref<Tag> {
        let (r, new) = mem.make::<Tag>(0);
        (new.signature, new.object) = (signature, Value::HOLE);
        r
    }

    /// WebAssembly JavaScript Interface §5.9.1 "get the JavaScript exception tag", the one of a realm.
    pub fn of_scripts(mem: &mut Mem, store: &Store, object: Value) -> Ref<Tag> {
        let signature = store.wasm.types.of_signature(&Signature {
            params: [Type::EXTERN].into(),
            results: [].into(),
        });
        let (r, new) = mem.make::<Tag>(0);
        (new.is_js, new.signature, new.object) = (1, signature, object);
        r
    }

    /// Whether an exception of one is one of the other: every realm has a tag for what scripts throw.
    pub fn is(mem: &Mem, one: Ref<Tag>, other: Ref<Tag>) -> bool {
        one == other || mem.get(one).is_js & mem.get(other).is_js != 0
    }

    pub fn params<'s>(mem: &Mem, store: &'s Store, r: Ref<Tag>) -> &'s [Type] {
        &store.wasm.types.signature(mem.get(r).signature).params
    }
}

impl Exception {
    pub fn new(
        mem: &mut Mem,
        tag: Ref<Tag>,
        numbers: List<u64>,
        references: List<Value>,
    ) -> Ref<Exception> {
        let (r, new) = mem.make::<Exception>(0);
        (new.tag, new.numbers, new.references) = (tag, numbers, references);
        new.object = Value::HOLE;
        r
    }

    /// One of zeros and nulls, for what goes into it one after the other.
    pub fn of_defaults(mem: &mut Mem, store: &Store, tag: Ref<Tag>) -> Ref<Exception> {
        let params = Tag::params(mem, store, tag);
        let count = |of: bool| params.iter().filter(move |all| all.is_reference() == of);
        let numbers = count(false).map(|of| of.width()).sum();
        let references = count(true).map(|_| Value::NULL);
        let numbers = List::of_defaults(mem, numbers);
        let references = List::default().extend(mem, references);
        Exception::new(mem, tag, numbers, references)
    }
}

impl Interpreter<'_> {
    /// WebAssembly JavaScript Interface §5.6 "call an Exported Function", what it throws for an exception that no function caught.
    pub fn thrown_by_wasm(&mut self, mem: &mut Mem, r: Ref<Exception>) -> Value {
        let of = mem.get(r);
        if mem.get(of.tag).is_js != 0 {
            return of.references.get(mem, 0).expect("the value thrown");
        }
        if of.object != Value::HOLE {
            return of.object;
        }
        let above = self.intrinsic(mem, Intrinsic::WasmExceptionPrototype);
        let given = [Exception::value(r)];
        let new = self.object_of(mem, Class::WasmException, above, &given);
        mem.edit(r).object = Value::object(new);
        Value::object(new)
    }

    /// The exception that WebAssembly has for what a script threw, or none for an error that it does not catch.
    pub fn exception_of(&mut self, mem: &mut Mem, v: Value) -> Option<Ref<Exception>> {
        if let Some(r) = v.as_object() {
            if mem.get(r).is(Class::WasmException) {
                return Some(Exception::at(mem.get(r).own_cell(0)));
            }
            if mem.get(r).is(Class::Error) && self.field(mem, r, Name::UNCAUGHT).is_some() {
                return None;
            }
        }
        let tag = self.intrinsic(mem, Intrinsic::WasmJsTag);
        let tag = Tag::at(mem.get(tag).own_cell(0));
        let references = List::default().push(mem, v);
        Some(Exception::new(mem, tag, List::default(), references))
    }
}

/// §4.6.2 "Control Instructions", throw_ref: the catch of the function that an exception goes to which this instruction threw, by the
/// innermost block that has one, and how many handlers were asked.
pub fn catch<'c>(
    mem: &Mem,
    (code, by): (&'c Function, u32),
    tags: Cells<Value>,
    exception: Ref<Exception>,
) -> (Option<&'c Catch>, u32) {
    let tag = mem.get(exception).tag;
    let (mut most, mut asked) = (u32::MAX, 0);
    // Of two blocks that the instruction is in, the inner one began later.
    for handler in code.handlers.iter().rev() {
        asked += 1;
        if handler.depth > most || !(handler.from..handler.to).contains(&by) {
            continue;
        }
        for catch in &handler.catches {
            asked += 1;
            match catch.of {
                Caught::All => return (Some(catch), asked),
                Caught::Tag(k) => {
                    let wants = tags.get(mem, k).expect("validation saw it");
                    if Tag::is(mem, Tag::at(wants), tag) {
                        return (Some(catch), asked);
                    }
                }
                Caught::Outside(depth) => most = depth,
            }
        }
    }
    (None, asked)
}

/// The tags that a module has of its own, for an instance of it.
pub fn made(mem: &mut Mem, of: &Compiled, imported: List<Value>) -> List<Value> {
    let own = &of.module.tags[imported.len() as usize..];
    own.iter().fold(imported, |all, kind| {
        let tag = Tag::new(mem, of.module.types[*kind as usize]);
        all.push(mem, Tag::value(tag))
    })
}
