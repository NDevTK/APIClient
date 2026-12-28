//! WebAssembly §4.6.13 "Expressions", the constant ones: of globals, offsets, tables and element segments.

use super::aggregate::{Array, Struct, small};
use super::run::Around;
use super::{Function, Global};
use renderer_heap::{Mem, Value};
use renderer_wasm::{Constant, Items, Trap};

/// A value: the halves of a number, or a reference.
#[derive(Clone, Copy)]
pub enum Made {
    Number([u64; 2]),
    Reference(Value),
}

impl Made {
    pub fn halves(self) -> [u64; 2] {
        match self {
            Made::Number(halves) => halves,
            Made::Reference(_) => unreachable!("validation saw a number"),
        }
    }

    pub fn number(self) -> u64 {
        self.halves()[0]
    }

    pub fn reference(self) -> Value {
        match self {
            Made::Reference(v) => v,
            Made::Number(_) => unreachable!("validation saw a reference"),
        }
    }
}

/// What the expression comes to.
///
/// Residual. Not covered: a rest within one that makes a long array. The next diff builds: the elements of `Constant::Array` as the instruction
/// `array.new` has them, a piece in each step. Absence shows as: a page that stands still while a module of a few bytes makes an array of 2^27
/// references.
pub fn evaluated(mem: &mut Mem, around: &Around<'_>, of: &[Constant]) -> Result<Made, Trap> {
    let types = &*around.made.module.defined;
    let mut stack: Vec<Made> = Vec::new();
    for step in of {
        let mut pop = || stack.pop().expect("validation counted it");
        let mut two = |then: fn(u64, u64) -> u64| {
            let b = pop().number();
            Made::Number([then(pop().number(), b), 0])
        };
        let new = match *step {
            Constant::Number(v) => Made::Number([v, 0]),
            Constant::Vector(low, high) => Made::Number([low, high]),
            Constant::Global(k) => {
                let of = mem.get(around.instance).globals.get(mem, k);
                let of = mem.get(Global::at(of.expect("validation saw it")));
                match renderer_wasm::Type::of_number(of.of).is_reference() {
                    true => Made::Reference(of.reference),
                    false => Made::Number([of.number, of.high]),
                }
            }
            Constant::Null => Made::Reference(Value::NULL),
            Constant::Function(k) => {
                let r = Function::of(mem, around.instance, around.made, k);
                Made::Reference(Function::value(r))
            }
            Constant::Struct(number) => {
                let new = Struct::new(mem, types, number);
                let fields: Vec<_> = types.fields(number).collect();
                for (field, at) in fields.into_iter().rev() {
                    match pop() {
                        Made::Number(halves) => {
                            Struct::set_number(mem, new, field.of, at, halves);
                        }
                        Made::Reference(v) => Struct::set(mem, new, at, v),
                    }
                }
                Made::Reference(Struct::value(new))
            }
            Constant::StructOfDefaults(number) => {
                Made::Reference(Struct::value(Struct::new(mem, types, number)))
            }
            Constant::Array(number) | Constant::ArrayOfDefaults(number) => {
                let count = pop().number() as u32;
                let of = types.element(number).of;
                let with = match (step, of.size()) {
                    (Constant::Array(_), _) => pop(),
                    (_, Some(_)) => Made::Number([0; 2]),
                    (_, None) => Made::Reference(Value::NULL),
                };
                let new = Array::new(mem, of, number, count).ok_or(Trap::ArrayLength)?;
                match with {
                    Made::Number([0, 0]) => {}
                    Made::Number(halves) => {
                        let size = of.size().expect("of numbers");
                        (0..count).for_each(|i| Array::set_number(mem, new, size, i, halves));
                    }
                    Made::Reference(v) => Array::add(mem, new, (0..count).map(|_| v)),
                }
                Made::Reference(Array::value(new))
            }
            Constant::ArrayOf(number, count) => {
                let of = types.element(number).of;
                let new = Array::new(mem, of, number, count).ok_or(Trap::ArrayLength)?;
                let from = stack.len() - count as usize;
                let values = stack.split_off(from);
                match of.size() {
                    None => Array::add(mem, new, values.into_iter().map(Made::reference)),
                    Some(size) => {
                        for (i, v) in (0..).zip(values) {
                            Array::set_number(mem, new, size, i, v.halves());
                        }
                    }
                }
                Made::Reference(Array::value(new))
            }
            Constant::Small => {
                let v = pop().number() as i32;
                Made::Reference(Value::int(v << 1 >> 1))
            }
            Constant::Internal => {
                let v = pop().reference();
                Made::Reference(small(v).unwrap_or(v))
            }
            Constant::Add32 => two(|a, b| (a as u32).wrapping_add(b as u32).into()),
            Constant::Sub32 => two(|a, b| (a as u32).wrapping_sub(b as u32).into()),
            Constant::Mul32 => two(|a, b| (a as u32).wrapping_mul(b as u32).into()),
            Constant::Add64 => two(u64::wrapping_add),
            Constant::Sub64 => two(u64::wrapping_sub),
            Constant::Mul64 => two(u64::wrapping_mul),
        };
        stack.push(new);
    }
    Ok(stack.pop().expect("validation counted it"))
}

/// An element of one of the module's element segments.
pub fn segment(mem: &mut Mem, around: &Around<'_>, index: u32, at: u32) -> Value {
    match &around.made.module.elements[index as usize].items {
        Items::Functions(all) => {
            let r = Function::of(mem, around.instance, around.made, all[at as usize]);
            Function::value(r)
        }
        Items::Inits(_) => {
            let row = mem.get(around.instance).elements.get(mem, index);
            let row = crate::object::Row::at(row.expect("one for each segment"));
            let v = mem.get(row).cells.get(mem, at);
            v.expect("they were all evaluated")
        }
    }
}
