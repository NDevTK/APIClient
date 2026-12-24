//! Where a value stands in a JSON text that an unknown holds. Another text has another value there, or one where this has none: a
//! member that the text at hand lacks is an unknown too, whose example is undefined.

use crate::object::{Class, Object, tag};
use crate::operate::{self, Kind};
use crate::property::Key;
use crate::store::{Name, Store};
use crate::text;
use crate::unknown::{self, Question, Unknown, as_unknown};
use renderer_heap::{List, Mem, Ref, Value, record};

record! {
    /// A place: the whole text's, or that of a member of the one above.
    pub struct Spot = 34 {
        gap: u16,
        gap2: u32,
        /// The key of the member, or of the whole the unknown that holds the text.
        pub key: Value,
        pub above: Ref<Spot>,
        /// The members that were read of an object there and that the text lacks: each key and its unknown.
        lacks: List,
    }
}

/// What a value is, in the words of a question about its place.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u8)]
pub enum Sort {
    Text,
    Number,
    Boolean,
    /// Undefined, or no value.
    Nothing,
    /// ECMAScript §13.5.3's `object`: null, an array or one with members.
    Object,
    List,
    /// Any object with members that is no array.
    Members,
}

pub const SORTS: [Sort; 7] = [
    Sort::Text,
    Sort::Number,
    Sort::Boolean,
    Sort::Nothing,
    Sort::Object,
    Sort::List,
    Sort::Members,
];

impl Sort {
    pub fn is_of(self, mem: &Mem, v: Value) -> bool {
        let kind = operate::kind(v);
        let list = |r: Ref<Object>| mem.get(r).is(Class::Array);
        match self {
            Sort::Text => matches!(kind, Kind::Text(_)),
            Sort::Number => matches!(kind, Kind::Number(_)),
            Sort::Boolean => matches!(kind, Kind::Boolean(_)),
            Sort::Nothing => matches!(kind, Kind::Undefined),
            Sort::Object => matches!(kind, Kind::Object(_) | Kind::Null),
            Sort::List => matches!(kind, Kind::Object(r) if list(r)),
            Sort::Members => matches!(kind, Kind::Object(r) if !list(r)),
        }
    }

    /// The one that `typeof` has this word for, of those that JSON has.
    pub fn of_word(word: Name) -> Option<Sort> {
        Some(match word {
            Name::STRING => Sort::Text,
            Name::NUMBER => Sort::Number,
            Name::BOOLEAN => Sort::Boolean,
            Name::UNDEFINED => Sort::Nothing,
            Name::OBJECT => Sort::Object,
            _ => return None,
        })
    }

    /// Whether a value of this sort is one of the other, where that says it.
    pub fn says(self, other: Sort) -> Option<bool> {
        match (self, other) {
            (Sort::Object, Sort::List | Sort::Members) => None,
            (Sort::List | Sort::Members, Sort::Object) => Some(true),
            (one, other) => Some(one == other),
        }
    }
}

impl Spot {
    /// That of the whole text of an unknown.
    pub fn whole(mem: &mut Mem, of: Value) -> Ref<Spot> {
        let (r, new) = mem.make::<Spot>(0);
        new.key = of;
        r
    }

    /// `key` as `Key::kept` gives it.
    pub fn member(mem: &mut Mem, above: Ref<Spot>, key: Value) -> Ref<Spot> {
        let (r, new) = mem.make::<Spot>(0);
        (new.key, new.above) = (key, above);
        r
    }

    /// The unknown that holds the text, and the place in it as RFC 6901 JSON Pointer.
    pub fn place(store: &Store, mem: &Mem, r: Ref<Spot>) -> (Value, String) {
        let (mut keys, mut at) = (Vec::new(), mem.get(r));
        while let Some(above) = at.above.some() {
            keys.push(at.key);
            at = mem.get(above);
        }
        let mut pointer = String::new();
        for key in keys.into_iter().rev() {
            let key = match Key::from_kept(key) {
                Key::Name(name) => store.text(name).to_string(),
                Key::Index(index) => index.to_string(),
            };
            pointer.push('/');
            pointer += &key.replace('~', "~0").replace('/', "~1");
        }
        (at.key, pointer)
    }

    /// The member that an object of the text lacks: undefined there, and the same unknown at each read.
    pub fn lacks(mem: &mut Mem, object: Ref<Object>, key: Key) -> Option<Value> {
        let of = mem.get(object);
        if !of.is(Class::Json) || matches!(key, Key::Name(name) if name.is_symbol()) {
            return None;
        }
        let r = of.own_cell(0).as_handle::<{ tag::STATE }, Spot>();
        let r = r.expect("an object of JSON has its place");
        let (lacks, key) = (mem.get(r).lacks, key.kept());
        let mut known = (0..lacks.len()).step_by(2);
        if let Some(at) = known.find(|at| lacks.get(mem, *at) == Some(key)) {
            return lacks.get(mem, at + 1);
        }
        let member = Spot::member(mem, r, key);
        let v = held(mem, member, Value::UNDEFINED);
        let lacks = lacks.push(mem, key).push(mem, v);
        mem.edit(r).lacks = lacks;
        Some(v)
    }
}

/// The value `v` that stands there, as an unknown.
pub fn held(mem: &mut Mem, at: Ref<Spot>, v: Value) -> Value {
    let mut whole = mem.get(at);
    while let Some(above) = whole.above.some() {
        whole = mem.get(above);
    }
    let of = whole.key;
    let unknown = unknown::derived(mem, &[of], v);
    if let Some(r) = as_unknown(unknown) {
        mem.edit(r).spot = at;
    }
    unknown
}

/// The same for a text, whose units say that they stand there, and no longer which units of the JSON they are.
pub fn held_text(store: &Store, mem: &mut Mem, at: Ref<Spot>, v: Value) -> Value {
    let units = text::units(store, mem, v);
    let v = text::of_units(mem, &units);
    let unknown = held(mem, at, v);
    if let Some(r) = as_unknown(unknown) {
        let part = text::part(store, mem, r, v);
        mem.edit(r).show(part);
    }
    unknown
}

/// Where the value of an unknown stands, if that is in JSON and the path does not know it yet.
pub fn of(mem: &Mem, v: Value) -> Option<Ref<Spot>> {
    let r: Ref<Unknown> = as_unknown(v)?;
    unknown::known(mem, v)
        .is_none()
        .then(|| mem.get(r).spot.some())?
}

/// What a page is asked that takes a value there for one of this sort, where the text at hand has none or no value, or true or false, which
/// no page wants for another: whether another text has one.
pub fn as_sort(store: &Store, mem: &Mem, v: Value, sort: Sort) -> Option<Question> {
    of(mem, v)?;
    let example = unknown::example(mem, v);
    let question = Question::Is(v, sort);
    let is_open = unknown::fixed(store, mem, question).is_none();
    let is_none = example
        .is_none_or(|v| [Value::UNDEFINED, Value::NULL, Value::TRUE, Value::FALSE].contains(&v));
    (is_none && is_open).then_some(question)
}

pub fn as_text(store: &Store, mem: &Mem, v: Value) -> Option<Question> {
    as_sort(store, mem, v, Sort::Text)
}
