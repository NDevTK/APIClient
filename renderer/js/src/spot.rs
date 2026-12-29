//! Where a value stands in a JSON text that an unknown holds. Another text has another value there, or one where this has none: a
//! member that the text at hand lacks is an unknown too, whose example is undefined.

use crate::interpret::Interpreter;
use crate::object::{Class, Object, ObjectValue, tag};
use crate::operate::{self, Kind};
use crate::property::{Key, array_elements};
use crate::store::{ENUMERABLE, Name, PLAIN, Store};
use crate::text;
use crate::unknown::{self, Question, Unknown, as_unknown};
use renderer_content::code::Compare;
use renderer_heap::{List, Mem, Ref, Value, record};

record! {
    /// A place: the whole text's, or that of a member of the one above.
    pub struct Spot = 34 {
        /// 1 for an object of which the path knows that it has no further member.
        is_whole: u16,
        /// How many elements an array there has, or how many further members the path was given of an object.
        pub length: u32,
        /// The key of the member, an unknown text for a further one, or of the whole the unknown that holds the text.
        pub key: Value,
        pub above: Ref<Spot>,
        /// The members that were read of an object there and that the text lacks: each key and its unknown.
        lacks: List,
        /// The same of the further members, whose names are unknown too.
        further: List,
        /// Those of [`Spot::covers`], each with what it covers.
        covers: List,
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

    /// That of a value which is no unknown, or none for a symbol, a BigInt and a function.
    pub fn of(mem: &Mem, v: Value) -> Option<Sort> {
        SORTS.into_iter().find(|sort| sort.is_of(mem, v))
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

    /// The least value of the sort, where a path has none at hand, or none for those of objects.
    pub fn least(self) -> Option<Value> {
        Some(match self {
            Sort::Text => Value::name(Name::EMPTY.0),
            Sort::Number => Value::int(0),
            Sort::Boolean => Value::TRUE,
            Sort::Nothing => Value::UNDEFINED,
            Sort::Object => Value::NULL,
            Sort::List | Sort::Members => return None,
        })
    }

    /// What `typeof` says of each value of a primitive sort.
    pub fn word(self) -> Option<Name> {
        Some(match self {
            Sort::Text => Name::STRING,
            Sort::Number => Name::NUMBER,
            Sort::Boolean => Name::BOOLEAN,
            Sort::Nothing => Name::UNDEFINED,
            Sort::Object | Sort::List | Sort::Members => return None,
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
                Key::Open(name) => {
                    let example = unknown::example(mem, name);
                    example.map_or("?".to_owned(), |example| {
                        text::whole(store, mem, example).to_string()
                    })
                }
            };
            pointer.push('/');
            pointer += &key.replace('~', "~0").replace('/', "~1");
        }
        (at.key, pointer)
    }

    pub fn may_have(mem: &Mem, object: Ref<Object>, key: Key) -> bool {
        Spot::with(mem, object, key).is_some()
    }

    /// The place of an object or an array that may have a member of this key in another text.
    fn with(mem: &Mem, object: Ref<Object>, key: Key) -> Option<Ref<Spot>> {
        let of = mem.get(object);
        match (of.class(), key) {
            (Class::Json, Key::Name(name)) if name.is_symbol() => None,
            (_, Key::Open(_)) => None,
            (Class::Json, _) => {
                let r = of.own_cell(0).as_handle::<{ tag::STATE }, Spot>();
                Some(r.expect("an object of JSON has its place"))
            }
            (Class::Array, Key::Index(index)) => {
                let spot = mem.get(array_elements(of)).spot.some();
                spot.filter(|spot| index >= mem.get(*spot).length)
            }
            _ => None,
        }
    }

    /// The member that an object or an array of the text lacks: undefined there, and the same unknown at each read.
    pub fn lacks(mem: &mut Mem, object: Ref<Object>, key: Key) -> Option<Value> {
        let r = Spot::with(mem, object, key)?;
        let (lacks, key) = (*mem.get(r).lacks, key.kept());
        // The last word on a key is what stands.
        let mut known = (0..lacks.len()).step_by(2).rev();
        if let Some(at) = known.find(|at| lacks.get(mem, *at) == Some(key)) {
            return lacks.get(mem, at + 1);
        }
        let member = Spot::member(mem, r, key);
        let v = held(mem, member, Value::UNDEFINED);
        let lacks = std::mem::take(&mut mem.edit(r).lacks)
            .push(mem, key)
            .push(mem, v);
        mem.edit(r).lacks = lacks;
        Some(v)
    }
}

impl Spot {
    /// The value of a member that an object of the text lacks, where the page has `otherwise` in its place. None where the path knows that no
    /// text has it, or that this one does.
    pub fn covers(mem: &mut Mem, object: Ref<Object>, key: Key, otherwise: Value) -> Option<Value> {
        let r = Spot::with(mem, object, key)?;
        let (of, key) = (mem.get(r), key.kept());
        let mut lacks = (0..of.lacks.len()).step_by(2);
        let mut covers = (0..of.covers.len()).step_by(2);
        let is_new = !covers.any(|at| of.covers.get(mem, at) == Some(key));
        if of.is_whole != 0 && is_new || lacks.any(|at| of.lacks.get(mem, at) == Some(key)) {
            return None;
        }
        if is_new {
            let covers = std::mem::take(&mut mem.edit(r).covers)
                .push(mem, key)
                .push(mem, otherwise);
            mem.edit(r).covers = covers;
        }
        let member = Spot::member(mem, r, key);
        Some(held(mem, member, otherwise))
    }

    /// The object that the member stands in and the names of all its members that cover null or undefined, where this is one of them.
    pub fn covers_nothing(mem: &Mem, member: Ref<Spot>) -> Option<(Ref<Spot>, Vec<Name>)> {
        let (key, above) = (mem.get(member).key, mem.get(member).above.some()?);
        let covers = &mem.get(above).covers;
        let empty = (0..covers.len()).step_by(2).filter_map(|at| {
            let is_empty = matches!(covers.get(mem, at + 1)?, Value::NULL | Value::UNDEFINED);
            covers.get(mem, at).filter(|_| is_empty)
        });
        let empty: Vec<Value> = empty.collect();
        let names = empty.iter().filter_map(|key| key.as_name().map(Name));
        let names = names.collect();
        empty.contains(&key).then_some((above, names))
    }

    /// The page deletes a member: the object lacks it whatever the text is.
    pub fn forget(mem: &mut Mem, object: Ref<Object>, key: Key) {
        if mem.get(object).is(Class::Json)
            && let Some(r) = Spot::with(mem, object, key)
        {
            let lacks = std::mem::take(&mut mem.edit(r).lacks)
                .push(mem, key.kept())
                .push(mem, Value::UNDEFINED);
            mem.edit(r).lacks = lacks;
        }
    }
}

/// The number that a text from outside spells, as JSON does: an unknown one where the text is, whose other values are sought as those in JSON are.
pub fn number_in(store: &Store, mem: &mut Mem, text: Value) -> Value {
    let example = unknown::example(mem, text).expect("a text that was read");
    let spelled = text::whole(store, mem, example).to_string();
    let number = Value::number(spelled.parse().expect("a number as JSON has it"));
    if as_unknown(text).is_none() {
        return number;
    }
    let spot = Spot::whole(mem, text);
    let v = held(mem, spot, number);
    unknown::always(mem, v, Sort::Number);
    v
}

/// Whether an object of the text has no member of this key in any text that the path stands for, which it is asked where nothing says it.
/// One that it has after all is a property of the object from now on.
pub fn has_none(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    object: Ref<Object>,
    key: Key,
) -> Result<bool, Question> {
    let Some(member) = Spot::lacks(mem, object, key) else {
        return Ok(true);
    };
    let is_none = Question::Is(member, Sort::Nothing);
    let is_none = unknown::fixed(interpreter.store, mem, is_none).ok_or(is_none)?;
    if !is_none {
        interpreter.define_own(mem, object, key, member, PLAIN);
    }
    Ok(is_none)
}

fn place_of(mem: &Mem, object: Ref<Object>) -> Ref<Spot> {
    let place = mem.get(object).own_cell(0);
    let place = place.as_handle::<{ tag::STATE }, Spot>();
    place.expect("an object of JSON has its place")
}

/// What `further` does at most, where so many members are known: each name that is an unknown is told from all others, and one more is.
pub fn price_of_further(mem: &Mem, object: Ref<Object>, known: usize) -> u64 {
    let of = mem.get(place_of(mem, object));
    let names = known as u64 + u64::from(of.length) + u64::from(of.lacks.len() / 2);
    names * (1 + u64::from(of.length))
}

/// Has the path say that an object of the text has no member but those that are `known`, or how many more: the name of each is an unknown
/// that is none of the others, and its value a member that the text at hand lacks. Gives the names of those that it has, first of the ones that
/// the page read by name.
pub fn further(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    object: Ref<Object>,
    known: &[Value],
) -> Result<Vec<Value>, Question> {
    let place = place_of(mem, object);
    let store = interpreter.store;
    let (mut read, mut given): (Vec<Value>, Vec<Value>) = (Vec::new(), Vec::new());
    let lacks = *mem.get(place).lacks;
    for at in (0..lacks.len()).step_by(2) {
        let kept = lacks.get(mem, at).expect("a key");
        let key = Key::from_kept(kept);
        if read.contains(&kept) {
            continue;
        }
        if interpreter.own(mem, object, key).is_none() {
            has_none(interpreter, mem, object, key)?;
        }
        let own = interpreter.own(mem, object, key);
        if own.is_some_and(|own| own.has(ENUMERABLE)) {
            given.push(kept);
        }
        read.push(kept);
    }
    // Whether it has one of these is asked where the page reads what they cover.
    let covers = *mem.get(place).covers;
    let keys = (0..covers.len()).step_by(2);
    read.extend(keys.filter_map(|at| covers.get(mem, at)));
    while mem.get(place).is_whole == 0 {
        let of = mem.get(place);
        let (further, count) = (*of.further, of.length);
        let member = match further.get(mem, 2 * count + 1) {
            Some(member) => member,
            None => {
                let names = (0..count).filter_map(|i| further.get(mem, 2 * i));
                let names: Vec<Value> = names.chain(known.iter().chain(&read).copied()).collect();
                let name = other_name(store, mem, place, &names);
                let at = Spot::member(mem, place, name);
                let member = held(mem, at, Value::UNDEFINED);
                let further = std::mem::take(&mut mem.edit(place).further);
                mem.edit(place).further = further.push(mem, name).push(mem, member);
                member
            }
        };
        let is_none = Question::Is(member, Sort::Nothing);
        if unknown::fixed(store, mem, is_none).ok_or(is_none)? {
            mem.edit(place).is_whole = 1;
        } else {
            let name = mem.get(place).further.get(mem, 2 * count);
            let name = Key::Open(name.expect("beside its value"));
            interpreter.define_own(mem, object, name, member, PLAIN);
            mem.edit(place).length = count + 1;
        }
    }
    let of = mem.get(place);
    let names = (0..of.length).filter_map(|i| of.further.get(mem, 2 * i));
    Ok(given.into_iter().chain(names).collect())
}

/// An unknown text that is none of these keys. Its example is the first letter, or letters, that none of them is.
fn other_name(store: &Store, mem: &mut Mem, place: Ref<Spot>, keys: &[Value]) -> Value {
    let texts = keys.iter().map(|key| match Key::from_kept(*key) {
        Key::Open(name) => unknown::example(mem, name).expect("made with one"),
        Key::Index(index) => Value::name(store.name(&index.to_string()).0),
        Key::Name(name) => Value::name(name.0),
    });
    let texts: Vec<Value> = texts.collect();
    let spelled: Vec<String> = texts
        .iter()
        .map(|v| text::whole(store, mem, *v).to_string())
        .collect();
    let letters = |i: usize| {
        char::from(b'a' + (i % 26) as u8)
            .to_string()
            .repeat(i / 26 + 1)
    };
    let mut all = (0..).map(letters);
    let example = all.find(|name| !spelled.contains(name));
    let mut whole = mem.get(place);
    while let Some(above) = whole.above.some() {
        whole = mem.get(above);
    }
    let of = whole.key;
    let example = Value::name(
        store
            .name(&example.expect("there are more names than keys"))
            .0,
    );
    let name = unknown::as_text(store, mem, of, example);
    for (key, text) in keys.iter().zip(texts) {
        let other = if as_unknown(*key).is_some() {
            *key
        } else {
            text
        };
        let is_it = Question::Compare(Compare::StrictEqual, name, other);
        unknown::settle(store, mem, is_it, false);
    }
    name
}

/// The value of a JSON text of which the path was given that it is one, where the text at hand is none, or there is none at hand.
pub fn root(mem: &mut Mem, text: Value) -> Value {
    debug_assert!(
        unknown::example(mem, text).is_none_or(text::is_text),
        "what is read as JSON is a text"
    );
    let whole = Spot::whole(mem, text);
    held(mem, whole, Value::HOLE)
}

/// What the name of a source has before the function whose arguments it says.
pub const ARGUMENTS: &str = "arguments of ";

/// The same where the source says what is in the scopes around it too: see `inside.rs`.
pub const SCOPE: &str = "scope of ";

/// Whether the source of this name says what the page's own code gives a function.
pub fn is_of_code(name: &str) -> bool {
    name.starts_with(ARGUMENTS) || name.starts_with(SCOPE)
}

/// What the source is called whose text of JSON a value stands in.
pub fn source(store: &Store, mem: &Mem, v: Value) -> Option<String> {
    let json = |r: Ref<Object>| {
        let of = Some(mem.get(r)).filter(|of| of.is(Class::Json))?;
        of.own_cell(0).as_handle::<{ tag::STATE }, Spot>()
    };
    let at = of(mem, v).or_else(|| v.as_object().and_then(json))?;
    let mut whole = mem.get(at);
    while let Some(above) = whole.above.some() {
        whole = mem.get(above);
    }
    let source = as_unknown(whole.key).and_then(|of| mem.get(of).source());
    source.map(|name| store.text(name).to_string())
}

/// Whether the value stands in what the page's own code gives a function that nobody called, or in the scopes around one that nobody made: that may
/// be a function too, while what stands in any other JSON text is none.
pub fn may_be_function(store: &Store, mem: &Mem, v: Value) -> bool {
    source(store, mem, v).is_some_and(|name| is_of_code(&name))
}

/// Whether the value is what an argument of a function that nothing in the page called has under the name `fetch`. Who calls such a function gives it
/// the browser's `fetch`, or one that ends there: SvelteKit's `load({ fetch })` has it so, as on crates.io, and the
/// clients of openapi-fetch and Apollo take it as an option of this name.
pub fn is_given_fetch(store: &Store, mem: &Mem, v: Value) -> bool {
    let name = of(mem, v).map(|at| Key::from_kept(mem.get(at).key));
    let fetch = Key::Name(store.name("fetch"));
    name == Some(fetch) && source(store, mem, v).is_some_and(|name| is_of_code(&name))
}

/// The member of such an object that is the text which the page's own code makes of it.
pub const TEXT: &str = "(text)";

/// Whether the value is an object with members that an argument of a function has which nobody called, or that is one.
pub fn is_given_object(store: &Store, mem: &Mem, v: Value) -> bool {
    let is_object = v.as_object().is_some_and(|r| mem.get(r).is(Class::Json));
    is_object && may_be_function(store, mem, v)
}

/// The same value, which is a text on the path from here on.
pub fn is_text(store: &Store, mem: &mut Mem, v: Value) -> Value {
    let is_text = Question::Is(v, Sort::Text);
    if unknown::fixed(store, mem, is_text).is_none() {
        unknown::settle(store, mem, is_text, true);
    }
    v
}

/// Asks what a value in a JSON text is until the path knows its sort: first that of the text at hand, then each that nothing has left out.
/// Null and an empty object or array, whose members are questions of their own, are what the path then knows the value to be.
pub fn find_sort(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    v: Value,
) -> Result<(), Question> {
    const ALL: [Sort; 6] = [
        Sort::Text,
        Sort::Number,
        Sort::Boolean,
        Sort::Nothing,
        Sort::List,
        Sort::Members,
    ];
    let store = interpreter.store;
    let shown = unknown::example(mem, v);
    let is_null = Question::Compare(Compare::StrictEqual, v, Value::NULL);
    if shown == Some(Value::NULL) && unknown::fixed(store, mem, is_null).ok_or(is_null)? {
        return Ok(());
    }
    let shown = shown.and_then(|v| ALL.into_iter().find(|sort| sort.is_of(mem, v)));
    let others = ALL.into_iter().filter(|sort| Some(*sort) != shown);
    let mut open: Vec<Sort> = shown.into_iter().chain(others).collect();
    open.retain(|sort| unknown::fixed(store, mem, Question::Is(v, *sort)) != Some(false));
    let may_be_null = unknown::may_be_null(store, mem, v);
    let Some(sort) = open.first().copied() else {
        unknown::settles_null(mem, v);
        return Ok(());
    };
    let is_it = Question::Is(v, sort);
    if unknown::fixed(store, mem, is_it).is_none() {
        if open.len() > 1 || may_be_null {
            return Err(is_it);
        }
        unknown::settle(store, mem, is_it, true);
    }
    let is_there = unknown::example(mem, v).is_some_and(|v| sort.is_of(mem, v));
    if matches!(sort, Sort::List | Sort::Members) && !is_there {
        container(interpreter, mem, v, sort);
    }
    Ok(())
}

/// The empty object or array that a path goes on with which was given that a value there is one: each member of it is a question of its own.
pub fn container(interpreter: &Interpreter<'_>, mem: &mut Mem, v: Value, sort: Sort) -> Value {
    let (r, spot) = (as_unknown(v), of(mem, v));
    let (r, spot) = (r.expect("an open value"), spot.expect("in JSON"));
    let made = if sort == Sort::List {
        let list = interpreter.array(mem, List::default());
        let elements = array_elements(mem.get(list.as_object().expect("an array")));
        mem.edit(elements).spot = spot;
        list
    } else {
        let above = mem.get(interpreter.realm).object_prototype;
        let place = Value::handle::<{ tag::STATE }, _>(spot);
        Value::object(interpreter.object_of(mem, Class::Json, above, &[place]))
    };
    mem.edit(r).settled = made;
    made
}

/// Whether an object is an array of a text of which nobody asked yet whether it ends where it does.
pub fn is_open(mem: &Mem, r: Ref<Object>) -> bool {
    let of = mem.get(r);
    of.is(Class::Array) && !mem.get(array_elements(of)).spot.is_none()
}

/// Has the path say that an array of the text ends where it does, or how many more elements it has: each is a member that the text lacks. Of one
/// that has some it is asked first whether it is empty, which is another matter to most pages than how many there are.
/// Whoever reads the length of an array or comes to its end asks it once.
pub fn end_of(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    object: Ref<Object>,
) -> Result<(), Question> {
    let elements = array_elements(mem.get(object));
    let first = mem.get(elements).list.get(mem, 0);
    if let Some(first) = first.filter(|v| of(mem, *v).is_some()) {
        let is_empty = Question::Is(first, Sort::Nothing);
        if unknown::fixed(interpreter.store, mem, is_empty).ok_or(is_empty)? {
            let of = mem.edit(elements);
            (of.length, of.list, of.spot) = (0, List::default(), Ref::default());
            return Ok(());
        }
    }
    while let Some(spot) = mem.get(elements).spot.some() {
        let length = mem.get(spot).length;
        // A page that added elements of its own did so behind the end, as it stood there.
        let is_as_read = mem.get(elements).length == length;
        if !is_as_read || has_none(interpreter, mem, object, Key::Index(length))? {
            mem.edit(elements).spot = Ref::default();
        } else {
            mem.edit(spot).length = length + 1;
        }
    }
    Ok(())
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
