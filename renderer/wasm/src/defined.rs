//! WebAssembly §2.3.8 to §2.3.11: the types that modules define, of functions, structures and arrays. Each has a number, one for all modules
//! that a store has, so that two are one where §3.1.4 "Type Equivalence" has them equal: where their whole recursive groups are.

use crate::types::{Heap, Signature, Type, are};
use renderer_base::Shelf;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

/// The numbers from here on name the types of the recursive group that a definition is in, by their place there.
pub(crate) const WITHIN: u32 = 1 << 30;
/// How many types stand above one: WebAssembly JavaScript Interface §8 "Implementation-defined Limits".
const MOST_ABOVE: usize = 63;

/// §2.3.9 "Composite Types".
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Composite {
    Func(Signature),
    Struct(Arc<[Field]>),
    Array(Field),
}

/// §2.3.9 "Composite Types", a field of a structure or the elements of an array.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Field {
    pub of: Storage,
    pub is_mutable: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Storage {
    I8,
    I16,
    Value(Type),
}

/// §2.3.10 "Recursive Types", one of a group.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub(crate) struct SubType {
    pub is_final: bool,
    /// The one type that it may say is above it.
    pub above: Option<u32>,
    pub kind: Composite,
}

struct Known {
    of: SubType,
    /// Those above it, the topmost first, and itself behind them.
    chain: Box<[u32]>,
    /// Of a structure, the first of the cells of each field, and how many there are.
    places: Box<[u16]>,
    count: u16,
}

#[derive(Default)]
struct Groups {
    /// The number of the first type of each.
    first: HashMap<Box<[SubType]>, u32>,
    /// How many types there are.
    count: u32,
}

/// What all modules have defined.
#[derive(Default)]
pub struct Types {
    groups: Mutex<Groups>,
    all: Shelf<Known>,
}

impl std::fmt::Debug for Types {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("types")
    }
}

impl Storage {
    /// §2.3.9 "unpacked type".
    pub fn unpacked(self) -> Type {
        match self {
            Storage::I8 | Storage::I16 => Type::I32,
            Storage::Value(of) => of,
        }
    }

    /// How many cells of a structure a value takes: one for each 32 bits, or one for a reference.
    pub fn cells(self) -> u16 {
        self.size().map_or(1, |size| size.div_ceil(4) as u16)
    }

    pub fn is_packed(self) -> bool {
        !matches!(self, Storage::Value(_))
    }

    /// How many bytes an element of an array takes, or none for a reference.
    pub fn size(self) -> Option<u32> {
        match self {
            Storage::I8 => Some(1),
            Storage::I16 => Some(2),
            Storage::Value(of) => match of {
                Type::I32 | Type::F32 => Some(4),
                Type::I64 | Type::F64 => Some(8),
                Type::V128 => Some(16),
                Type::Ref(..) => None,
            },
        }
    }

    fn is(self, of: Storage, types: &Types) -> bool {
        match (self, of) {
            (Storage::Value(one), Storage::Value(of)) => one.is(of, types),
            _ => self == of,
        }
    }

    fn within(self, first: u32) -> Storage {
        match self {
            Storage::Value(of) => Storage::Value(within(of, first)),
            _ => self,
        }
    }
}

impl Field {
    /// §3.3.8 "Composite Types", those of fields.
    fn is(self, of: Field, types: &Types) -> bool {
        match (self.is_mutable, of.is_mutable) {
            (true, true) => self.of == of.of,
            (false, false) => self.of.is(of.of, types),
            _ => false,
        }
    }

    fn within(self, first: u32) -> Field {
        Field {
            of: self.of.within(first),
            ..self
        }
    }
}

/// The type with the numbers of its group's types, of which the first has this one.
fn within(of: Type, first: u32) -> Type {
    match of {
        Type::Ref(Heap::Of(place), null) if place >= WITHIN => {
            Type::Ref(Heap::Of(first + (place - WITHIN)), null)
        }
        _ => of,
    }
}

impl SubType {
    fn within(&self, first: u32) -> SubType {
        let row = |of: &[Type]| of.iter().map(|of| within(*of, first)).collect();
        SubType {
            is_final: self.is_final,
            above: self.above.map(|above| match above.checked_sub(WITHIN) {
                Some(place) => first + place,
                None => above,
            }),
            kind: match &self.kind {
                Composite::Func(of) => Composite::Func(Signature {
                    params: row(&of.params),
                    results: row(&of.results),
                }),
                Composite::Struct(fields) => {
                    Composite::Struct(fields.iter().map(|of| of.within(first)).collect())
                }
                Composite::Array(of) => Composite::Array(of.within(first)),
            },
        }
    }
}

/// Where the fields of a structure lie, and how many cells they take.
fn places(kind: &Composite) -> (Box<[u16]>, u16) {
    let Composite::Struct(fields) = kind else {
        return (Box::default(), 0);
    };
    let mut count = 0;
    let places = fields.iter().map(|field| {
        count += field.of.cells();
        count - field.of.cells()
    });
    (places.collect(), count)
}

impl Types {
    /// The number of the first type of a recursive group, whose types refer to each other as `WITHIN` it.
    pub(crate) fn group(&self, group: Vec<SubType>) -> u32 {
        let mut groups = self.groups.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(first) = groups.first.get(&group[..]) {
            return *first;
        }
        let first = groups.count;
        groups.count += group.len() as u32;
        assert!(groups.count < WITHIN, "2^30 types");
        for (number, of) in (first..).zip(&group) {
            let of = of.within(first);
            // One that names itself or a later one is refused by who reads the group.
            let above = of.above.filter(|above| *above < number);
            let above = above.map_or(&[][..], |above| &self.all.get(above).chain);
            let chain = above.iter().copied().chain([number]).collect();
            let (places, count) = places(&of.kind);
            let known = Known {
                of,
                chain,
                places,
                count,
            };
            self.all.put(number, known);
        }
        groups.first.insert(group.into(), first);
        first
    }

    /// The number of a type of functions that nothing is said of but its signature.
    pub fn of_signature(&self, of: &Signature) -> u32 {
        self.group(vec![SubType {
            is_final: true,
            above: None,
            kind: Composite::Func(of.clone()),
        }])
    }

    pub fn kind(&self, number: u32) -> &Composite {
        &self.all.get(number).of.kind
    }

    /// Of a type of functions.
    pub fn signature(&self, number: u32) -> &Signature {
        match self.kind(number) {
            Composite::Func(of) => of,
            _ => unreachable!("a function has a type of functions"),
        }
    }

    /// The fields of a structure, and the first cell of each.
    pub fn fields(&self, number: u32) -> impl Iterator<Item = (Field, u16)> {
        let known = self.all.get(number);
        let fields = match &known.of.kind {
            Composite::Struct(fields) => &fields[..],
            _ => unreachable!("a structure has a type of structures"),
        };
        fields.iter().copied().zip(known.places.iter().copied())
    }

    /// How many cells a structure has.
    pub fn count(&self, number: u32) -> u16 {
        self.all.get(number).count
    }

    /// What the elements of an array are.
    pub fn element(&self, number: u32) -> Field {
        match self.kind(number) {
            Composite::Array(of) => *of,
            _ => unreachable!("an array has a type of arrays"),
        }
    }

    /// §3.3.3 "Heap Types", two that are defined: whether the first is the other or below it.
    pub fn is(&self, one: u32, other: u32) -> bool {
        if one == other {
            return true;
        }
        let place = self.all.get(other).chain.len() - 1;
        self.all.get(one).chain.get(place) == Some(&other)
    }

    /// §3.2.11 "Subtypes": whether what the type says of the one above it holds, or V8's words for why not. `at`: its number in its module, and that
    /// of the other.
    pub(crate) fn is_valid(&self, number: u32, at: (usize, usize)) -> Result<(), String> {
        let known = self.all.get(number);
        let Some(above) = known.of.above else {
            return Ok(());
        };
        let other = &self.all.get(above).of;
        let (at, over) = at;
        if other.is_final {
            return Err(format!("type {at} extends final type {over}"));
        }
        if known.chain.len() - 1 > MOST_ABOVE {
            return Err(format!(
                "type {at}: subtyping depth is greater than allowed ({MOST_ABOVE})"
            ));
        }
        let is = match (&known.of.kind, &other.kind) {
            (Composite::Func(one), Composite::Func(of)) => {
                are(&of.params, &one.params, self) && are(&one.results, &of.results, self)
            }
            (Composite::Struct(all), Composite::Struct(of)) => {
                all.len() >= of.len() && all.iter().zip(&of[..]).all(|(one, of)| one.is(*of, self))
            }
            (Composite::Array(one), Composite::Array(of)) => one.is(*of, self),
            _ => false,
        };
        match is {
            true => Ok(()),
            false => Err(format!("type {at} has invalid explicit supertype {over}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Composite, Field, Storage, SubType, Types, WITHIN};
    use crate::types::{Heap, Type};

    fn structure(above: Option<u32>, fields: &[(Storage, bool)]) -> SubType {
        let fields = fields.iter().map(|(of, is_mutable)| Field {
            of: *of,
            is_mutable: *is_mutable,
        });
        SubType {
            is_final: false,
            above,
            kind: Composite::Struct(fields.collect()),
        }
    }

    #[test]
    fn a_group_is_the_same_wherever_it_is_said() {
        let types = Types::default();
        let list = |of| {
            structure(
                None,
                &[(Storage::Value(Type::Ref(Heap::Of(of), true)), true)],
            )
        };
        let one = types.group(vec![list(WITHIN)]);
        let two = types.group(vec![list(WITHIN + 1), list(WITHIN)]);
        assert_eq!(types.group(vec![list(WITHIN)]), one);
        assert_eq!(types.group(vec![list(one)]), two + 2, "it names another");
        assert!(!types.is(two, one) && !types.is(one, two + 1));
    }

    #[test]
    fn one_below_another_is_of_it() {
        let types = Types::default();
        let number = (Storage::Value(Type::I64), false);
        let top = types.group(vec![structure(None, &[number])]);
        let more = [
            number,
            (Storage::I8, true),
            (Storage::Value(Type::V128), false),
        ];
        let below = types.group(vec![structure(Some(top), &more)]);
        assert_eq!(types.is_valid(below, (1, 0)), Ok(()));
        assert!(types.is(below, top) && !types.is(top, below));
        assert_eq!(types.count(below), 7);
        let places: Vec<u16> = types.fields(below).map(|(_, at)| at).collect();
        assert_eq!(places, [0, 2, 3]);
        let wrong = types.group(vec![structure(Some(below), &[number])]);
        let why = "type 2 has invalid explicit supertype 1";
        assert_eq!(types.is_valid(wrong, (2, 1)), Err(why.to_owned()));
        let is = |one, of| Heap::is(one, of, &types);
        assert!(is(Heap::Of(below), Heap::Eq) && is(Heap::None, Heap::Of(top)));
        assert!(!is(Heap::Of(below), Heap::Array) && !is(Heap::NoFunc, Heap::Of(top)));
    }
}
