//! Web IDL §3.2 JavaScript type mapping: a value of script as the type a member takes. What runs no code of the page is
//! converted at once; the rest is a machine that rests wherever the page's code runs.

use crate::member::{self, web};
use crate::platform;
use math::power_of_two;
use renderer_content::code::Compare;
use renderer_heap::{List, Mem, Ref, Value};
use renderer_idl::{Dictionary, Given, Integers, Literal, TYPES, TextKind, Type, TypeId};
use renderer_js::assumed::Assumed;
use renderer_js::builtins::buffer::buffer_of;
use renderer_js::bytes::{Bytes, Window};
use renderer_js::convert::{Hint, Unary, at_once};
use renderer_js::interpret::Interpreter;
use renderer_js::keys;
use renderer_js::machine::{A, B, C, D, Machine, Next, OWN, Step};
use renderer_js::need;
use renderer_js::object::{Class, Object, ObjectValue, Row};
use renderer_js::operate::{self, Fault};
use renderer_js::property::{Got, Key};
use renderer_js::spot::{self, Sort};
use renderer_js::store::{Name, Store};
use renderer_js::text;
use renderer_js::unknown::{self, Question, as_unknown};

/// What a conversion came to without the page's code.
pub enum Now {
    Is(Value),
    /// The machine has to do it.
    Runs,
    /// Why the value is none of the type, for a message that begins with which argument it is.
    Wrong(String),
    Gap(&'static str),
    /// What the path is to be asked before the value is looked at once more.
    Asks(Question),
}

impl From<Result<Value, Fault>> for Now {
    fn from(result: Result<Value, Fault>) -> Now {
        match result {
            Ok(v) => Now::Is(v),
            Err(Fault::Object) => Now::Runs,
            Err(Fault::Type(text) | Fault::Range(text)) => Now::Wrong(text.to_owned()),
            Err(Fault::This) => unreachable!("a method of the language has it"),
            Err(Fault::NoBigInt(_) | Fault::Fraction(_)) => {
                Now::Wrong("is not of type 'bigint'.".to_owned())
            }
            Err(Fault::Unknown) => Now::Gap("Web IDL: a conversion of an unknown"),
        }
    }
}

/// Converts `v`, which the path has settled if it can.
pub fn now(interpreter: &Interpreter<'_>, mem: &mut Mem, to: TypeId, v: Value) -> Now {
    let store = interpreter.store;
    let mut of = TYPES[to as usize];
    let is_nothing = v == Value::UNDEFINED || v == Value::NULL;
    // The type inside, where a value has one: it may be null, and it is one of several.
    while as_unknown(v).is_none() {
        of = TYPES[usize::from(match of {
            Type::Nullable(_) if is_nothing => return Now::Is(Value::NULL),
            Type::Nullable(inner) => inner,
            Type::Union(members) => match pick(store, mem, members, v) {
                Picked::Is(member) => {
                    let has_views =
                        |of: &TypeId| matches!(TYPES[usize::from(*of)], Type::Buffer("DataView"));
                    let is_buffer = matches!(TYPES[usize::from(member)], Type::Buffer(_));
                    if is_buffer && is_over_shared(mem, v) && members.iter().any(has_views) {
                        return is_shared("ArrayBufferView");
                    }
                    member
                }
                Picked::Null => return Now::Is(Value::NULL),
                Picked::Iterates => return Now::Runs,
                Picked::None => {
                    let is_view = |of: &TypeId| matches!(TYPES[usize::from(*of)], Type::Buffer(_));
                    let interface = |of: &TypeId| match TYPES[usize::from(*of)] {
                        Type::Is(home) => Some(home.interface().name.to_owned()),
                        Type::Fields(of) => Some(of.name.to_owned()),
                        Type::Sequence(of) => match TYPES[usize::from(of)] {
                            Type::Fields(of) => Some(format!("sequence<{}>", of.name)),
                            _ => None,
                        },
                        _ => None,
                    };
                    let interfaces: Option<Vec<String>> = members.iter().map(interface).collect();
                    if let Some(mut names) = interfaces {
                        names.sort_unstable();
                        let names = names.join(" or ");
                        return Now::Wrong(format!(
                            "The provided value is not of type '({names})'."
                        ));
                    }
                    let takes = |name| {
                        let is_it = |of: &TypeId| matches!(TYPES[usize::from(*of)], Type::Buffer(of) if of == name);
                        members.iter().any(is_it)
                    };
                    if takes("ArrayBuffer")
                        && !takes("SharedArrayBuffer")
                        && members.iter().all(is_view)
                    {
                        let why =
                            "The provided value is not of type '(ArrayBuffer or ArrayBufferView)'.";
                        return Now::Wrong(why.to_owned());
                    }
                    let what = if takes("ArrayBuffer") {
                        "type 'ArrayBuffer'"
                    } else if members.len() > 2 && members.iter().all(is_view) {
                        "type 'ArrayBufferView'"
                    } else {
                        "a type that is taken here"
                    };
                    return Now::Wrong(format!("is not of {what}."));
                }
            },
            _ => break,
        })];
    }
    if as_unknown(v).is_some() {
        return of_unknown(interpreter, mem, to, v);
    }
    let wrong = |name: &str| Now::Wrong(format!("is not of type '{name}'."));
    match of {
        Type::Any => Now::Is(v),
        Type::Undefined => Now::Is(Value::UNDEFINED),
        Type::Boolean => {
            let is = operate::truthy(store, mem, v);
            Now::Is(Value::boolean(is.expect("no unknown, as was seen above")))
        }
        Type::Integer(bits, signed, how) => match at_once(store, mem, Unary::Number, v) {
            Ok(v) => integer(v.as_number().expect("a number"), bits, signed, how),
            other => other.into(),
        },
        Type::Double(single, free) => match at_once(store, mem, Unary::Number, v) {
            Ok(v) => {
                let v = v.as_number().expect("a number");
                let v = if single { f64::from(v as f32) } else { v };
                if free || v.is_finite() {
                    Now::Is(Value::number(v))
                } else {
                    let kind = if single { "float" } else { "double" };
                    Now::Wrong(format!("The provided {kind} value is non-finite."))
                }
            }
            other => other.into(),
        },
        Type::Text(TextKind::NullIsEmpty) if v == Value::NULL => {
            Now::Is(Value::name(Name::EMPTY.0))
        }
        Type::Text(kind) => match at_once(store, mem, Unary::Text, v) {
            Ok(v) => of_text(store, mem, kind, v),
            other => other.into(),
        },
        Type::Symbol if v.as_symbol().is_some() => Now::Is(v),
        Type::Object if v.as_object().is_some() => Now::Is(v),
        Type::Is(home) if home.interface().is_callback => match v.as_object() {
            Some(_) => Now::Is(v),
            None => wrong("Object"),
        },
        Type::Is(home) => match v.as_object() {
            Some(r) if platform::implements(store, mem, r, home) => Now::Is(v),
            _ => wrong(home.interface().name),
        },
        Type::Window => match v.as_object() {
            Some(r) if platform::implements(store, mem, r, renderer_idl::Home::Window) => {
                Now::Is(v)
            }
            _ => wrong("Window"),
        },
        Type::Buffer(name) if is_buffer(mem, v, name) => match is_over_shared(mem, v) {
            true => is_shared(name),
            false => Now::Is(v),
        },
        Type::Unbuilt(name) | Type::Buffer(name) => wrong(name),
        Type::CallbackInterface(_) if v.as_object().is_some() => Now::Is(v),
        Type::CallbackInterface(_) => wrong("Object"),
        Type::Callback if operate::is_callable(mem, v) => Now::Is(v),
        Type::Callback => Now::Wrong("is not of type 'Function'.".to_owned()),
        Type::Handler => Now::Is(if v.as_object().is_some() {
            v
        } else {
            Value::NULL
        }),
        Type::Enumeration(name, words) => match at_once(store, mem, Unary::Text, v) {
            Ok(v) => of_word(store, mem, name, words, v),
            other => other.into(),
        },
        Type::Fields(of) if is_nothing => match fields(of).find(|of| of.2 == Given::Required) {
            Some(_) => Now::Wrong(format!("The provided value is not of type '{}'.", of.name)),
            None => Now::Is(defaults(store, mem, of)),
        },
        Type::Fields(_) if v.as_object().is_some() => Now::Runs,
        Type::Fields(of) => Now::Wrong(format!("The provided value is not of type '{}'.", of.name)),
        Type::Record(..) if v.as_object().is_none() => {
            Now::Wrong("Only objects can be converted to record<K,V> types".to_owned())
        }
        // §3.2.24: any value is one, or what there is a promise for.
        Type::Promise(_) => match v.as_object() {
            Some(r) if mem.get(r).is(Class::Promise) => Now::Is(v),
            _ => Now::Runs,
        },
        Type::Sequence(_) | Type::Frozen(_) | Type::Observable(_) | Type::Record(..) => {
            match v.as_object() {
                Some(_) => Now::Runs,
                None => {
                    Now::Wrong("The provided value cannot be converted to a sequence.".to_owned())
                }
            }
        }
        Type::Nullable(_) | Type::Union(_) => unreachable!("it is one of those inside"),
        Type::BigInt | Type::AsyncSequence(_) => {
            Now::Gap("Web IDL: a bigint or an async sequence as an argument")
        }
        Type::Symbol | Type::Object => wrong("object"),
    }
}

/// Web IDL §3.2.25 Buffer source types: whether the value is one of this name.
fn is_buffer(mem: &Mem, v: Value, name: &str) -> bool {
    if name == "ArrayBuffer" {
        return buffer_of(mem, v).is_some();
    }
    let is_view =
        |r: &Ref<Object>| matches!(mem.get(*r).class(), Class::TypedArray | Class::DataView);
    let Some(r) = v.as_object().filter(is_view) else {
        return false;
    };
    let of = match mem.get(r).class() {
        Class::DataView => "DataView",
        _ => Window::of(mem, r).element.name(),
    };
    name == "ArrayBufferView" || name == of
}

/// Web IDL §3.2.25, step 2 for a view without [AllowShared], which no member here has.
fn is_shared(name: &str) -> Now {
    Now::Wrong(format!("The provided {name} value must not be shared."))
}

fn is_over_shared(mem: &Mem, v: Value) -> bool {
    let r = v.as_object().filter(|r| !mem.get(*r).is(Class::Buffer));
    r.is_some_and(|r| {
        let bytes = Bytes::at(mem, Window::of(mem, r).buffer);
        mem.get(bytes).is_shared()
    })
}

/// An unknown as a type. As a text it is the text of the unknown, with the example's units, each of which says where it came from, so that
/// a text of the DOM is always one. Without an example it has no unit, and says all the same that the unknown's stand there. For a truth and
/// a word of an enumeration the path is asked, and for a number it assumes the example. As any other type the machine takes it for what the
/// path knows it to be, by its sort.
fn of_unknown(interpreter: &Interpreter<'_>, mem: &mut Mem, to: TypeId, v: Value) -> Now {
    let (store, path) = (interpreter.store, interpreter.path);
    if let Some(known) = unknown::known(mem, v) {
        unreachable!(
            "the path settled {v:?} to be {known:?}, which a function is given in its place"
        );
    }
    let mut of = TYPES[to as usize];
    let words = loop {
        of = match of {
            Type::Any | Type::Callback | Type::Handler => return Now::Is(v),
            Type::Text(_) => break None,
            Type::Enumeration(name, words) => break Some((name, words)),
            Type::Boolean => {
                let is_true = Question::Truth(v);
                let answer = unknown::fixed(store, mem, is_true);
                return answer.map_or(Now::Asks(is_true), |yes| Now::Is(Value::boolean(yes)));
            }
            Type::Integer(..) | Type::Double(..) => {
                return match Assumed::Conversion.of(mem, path, v) {
                    Some(example) => now(interpreter, mem, to, example),
                    None => Now::Gap(Assumed::Conversion.words()),
                };
            }
            Type::Nullable(inner) if is_text(TYPES[inner as usize]) => TYPES[inner as usize],
            Type::Union(members) => {
                let mut members = members.iter().map(|member| TYPES[*member as usize]);
                match members.find(|of| is_text(*of)) {
                    Some(text) => text,
                    None => return Now::Runs,
                }
            }
            _ => return Now::Runs,
        }
    };
    // Of a value in JSON that is no text at hand, another text may have one there.
    if let Some(asks) = spot::as_text(store, mem, v) {
        return Now::Asks(asks);
    }
    if let Some((name, words)) = words
        && unknown::sort(mem, v) == Some(Sort::Text)
    {
        for word in words {
            let word = Value::name(store.name(word).0);
            let is_it = Question::Compare(Compare::StrictEqual, v, word);
            match unknown::fixed(store, mem, is_it) {
                None => return Now::Asks(is_it),
                Some(true) => return Now::Is(word),
                Some(false) => {}
            }
        }
        return Now::Wrong(format!(
            "The provided value is not a valid enum value of type {name}."
        ));
    }
    if words.is_some() {
        return Now::Runs;
    }
    let Some(example) = unknown::example(mem, v) else {
        let text = unknown::as_text(store, mem, v, Value::name(Name::EMPTY.0));
        return Now::Is(unknown::example(mem, text).expect("it has no units"));
    };
    // One of an open sort may turn out to be no text on this path, when what was made of its text stays.
    if unknown::sort(mem, v) == Some(Sort::Text) && text::is_text(example) {
        let of = as_unknown(v).expect("an unknown");
        return Now::Is(text::part(store, mem, of, example));
    }
    match at_once(store, mem, Unary::Text, example) {
        Ok(units) => {
            let text = unknown::as_text(store, mem, v, units);
            Now::Is(unknown::example(mem, text).expect("it has these units"))
        }
        Err(Fault::Object) => Now::Gap("Web IDL: an unknown whose example is an object as a text"),
        other => other.into(),
    }
}

/// A text of the DOM as script gets it: the counterpart of `of_unknown`. One with units from outside is an unknown whose example
/// it is, so that what the script asks of it is asked of the path. The whole text of an unknown is that one again, of which the
/// path knows what it was asked before.
pub fn given_back(store: &Store, mem: &mut Mem, v: Value) -> Value {
    match text::is_text(v) {
        true => unknown::whole(store, mem, v),
        false => v,
    }
}

/// Web IDL §3.2.4.9 ConvertToInt ( V, bitLength, signedness ).
fn integer(v: f64, bits: u8, signed: bool, how: Integers) -> Now {
    let (least, most) = match (bits, signed) {
        (64, true) => (-9007199254740991.0, 9007199254740991.0),
        (64, false) => (0.0, 9007199254740991.0),
        (_, true) => (
            -(power_of_two(i32::from(bits) - 1)),
            power_of_two(i32::from(bits) - 1) - 1.0,
        ),
        (_, false) => (0.0, power_of_two(i32::from(bits)) - 1.0),
    };
    let v = match how {
        Integers::Enforced => {
            let name = match (bits, signed) {
                (8, true) => "byte",
                (8, false) => "octet",
                (16, true) => "short",
                (16, false) => "unsigned short",
                (32, true) => "long",
                (32, false) => "unsigned long",
                (_, true) => "long long",
                (_, false) => "unsigned long long",
            };
            if !v.is_finite() {
                let is = if v.is_nan() {
                    "not"
                } else {
                    "infinite and not"
                };
                return Now::Wrong(format!("Value is {is} of type '{name}'."));
            }
            let v = v.trunc();
            if v < least || v > most {
                return Now::Wrong(format!("Value is outside the '{name}' value range."));
            }
            v
        }
        Integers::Clamped if v.is_nan() => 0.0,
        Integers::Clamped => v.clamp(least, most).round_ties_even(),
        Integers::Wrapped if !v.is_finite() => 0.0,
        Integers::Wrapped => {
            let size = power_of_two(i32::from(bits));
            let v = v.trunc() % size;
            let v = if v < 0.0 { v + size } else { v };
            if signed && v >= size / 2.0 {
                v - size
            } else {
                v
            }
        }
    };
    Now::Is(Value::number(v + 0.0))
}

/// Whether what a value became is a text that a page joined and nobody laid flat. What goes to the DOM is read there again and again, as a class
/// or an id is each time that the style of its element is asked, so it is laid flat on its way.
pub fn is_in_pieces(store: &Store, mem: &Mem, to: TypeId, v: Value) -> bool {
    let is_any = matches!(TYPES[to as usize], Type::Any);
    !is_any && text::is_text(v) && text::in_pieces(store, mem, v).is_some()
}

fn is_text(of: Type) -> bool {
    matches!(of, Type::Text(_) | Type::Enumeration(..))
}

fn of_text(store: &Store, mem: &mut Mem, kind: TextKind, v: Value) -> Now {
    match kind {
        TextKind::Plain | TextKind::NullIsEmpty => Now::Is(v),
        TextKind::Bytes => {
            if text::units(store, mem, v).iter().any(|unit| *unit > 0xFF) {
                return Now::Wrong("String contains non ISO-8859-1 code point.".to_owned());
            }
            Now::Is(v)
        }
        TextKind::Scalar => {
            let units = text::units(store, mem, v);
            let is_lone = |c: &Result<char, _>| c.is_err();
            if !char::decode_utf16(units.iter().copied()).any(|c| is_lone(&c)) {
                return Now::Is(v);
            }
            let mut whole = Vec::with_capacity(units.len());
            for c in char::decode_utf16(units) {
                let c = c.unwrap_or(char::REPLACEMENT_CHARACTER);
                whole.extend_from_slice(c.encode_utf16(&mut [0; 2]));
            }
            Now::Is(text::of_units(mem, &whole))
        }
    }
}

fn of_word(store: &Store, mem: &Mem, name: &str, words: &[&str], v: Value) -> Now {
    let whole = text::whole(store, mem, v).to_string();
    match words.iter().find(|word| **word == whole) {
        Some(word) => Now::Is(Value::name(store.name(word).0)),
        None => Now::Wrong(format!(
            "The provided value '{whole}' is not a valid enum value of type {name}."
        )),
    }
}

enum Picked {
    Is(TypeId),
    Null,
    /// It is a sequence if the object has an iterator, which asks the page.
    Iterates,
    None,
}

/// Web IDL §3.2.25 Union types: which of the types a value is, by its own.
fn pick(store: &Store, mem: &Mem, of: &[TypeId], v: Value) -> Picked {
    let find = |is: &dyn Fn(Type) -> bool| {
        let found = of.iter().copied().find(|of| is(TYPES[*of as usize]));
        found.map(Picked::Is)
    };
    let is_number = |of: Type| matches!(of, Type::Integer(..) | Type::Double(..));
    let is_nothing = v == Value::UNDEFINED || v == Value::NULL;
    if is_nothing && find(&|of| matches!(of, Type::Nullable(_))).is_some() {
        return Picked::Null;
    }
    if is_nothing && let Some(picked) = find(&|of| matches!(of, Type::Fields(_) | Type::Undefined))
    {
        return picked;
    }
    if let Some(r) = v.as_object() {
        let is_of = |of: Type| match of {
            Type::Is(home) => platform::implements(store, mem, r, home),
            Type::Window => platform::implements(store, mem, r, renderer_idl::Home::Window),
            Type::Object => true,
            Type::Buffer(name) => is_buffer(mem, v, name),
            Type::Callback | Type::Handler => mem.get(r).is_callable(),
            _ => false,
        };
        let is_in = |of: Type| match of {
            Type::Union(members) => members.iter().any(|of| is_of(TYPES[*of as usize])),
            of => is_of(of),
        };
        if let Some(picked) = find(&is_in) {
            return picked;
        }
        if find(&|of| matches!(of, Type::Sequence(_) | Type::Frozen(_))).is_some() {
            return Picked::Iterates;
        }
        let is_plain = |of: Type| {
            matches!(
                of,
                Type::Fields(_) | Type::Record(..) | Type::CallbackInterface(_)
            )
        };
        if let Some(picked) = find(&is_plain) {
            return picked;
        }
    }
    let first = if v == Value::TRUE || v == Value::FALSE {
        find(&|of| matches!(of, Type::Boolean))
    } else if v.as_number().is_some() {
        find(&is_number)
    } else {
        None
    };
    let last = first
        .or_else(|| find(&is_text))
        .or_else(|| find(&is_number))
        .or_else(|| find(&|of| matches!(of, Type::Boolean | Type::Any)));
    last.unwrap_or(Picked::None)
}

/// Which of these types a value is taken for, by its place: `pick`, for the argument that tells overloads apart. An object without an
/// iterator is no sequence.
pub fn pick_of(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    of: &[TypeId],
    v: Value,
) -> Option<usize> {
    let at = |id| of.iter().position(|of| *of == id);
    let is = |is: &dyn Fn(Type) -> bool| of.iter().position(|of| is(TYPES[*of as usize]));
    match pick(interpreter.store, mem, of, v) {
        Picked::Is(id) => at(id),
        Picked::Null => is(&|of| matches!(of, Type::Nullable(_))),
        Picked::Iterates => {
            let r = v.as_object().expect("only an object iterates");
            let key = Key::Name(Name::ITERATOR);
            let is_iterable = !matches!(interpreter.get(mem, r, key), Got::Absent);
            let list = is(&|of| matches!(of, Type::Sequence(_) | Type::Frozen(_)));
            let plain = is(&|of| matches!(of, Type::Fields(_)));
            if is_iterable { list } else { plain.or(list) }
        }
        Picked::None => None,
    }
}

/// The members of a dictionary, those of what it inherits from first, as a converted one holds them in a `Row`.
pub fn fields(
    of: &'static Dictionary,
) -> impl Iterator<Item = &'static (&'static str, TypeId, Given)> {
    let mut chain = vec![of];
    while let Some(parent) = chain.last().and_then(|of| of.parent) {
        chain.push(parent);
    }
    chain.into_iter().rev().flat_map(|of| of.members)
}

/// The value a member has that was not given, or a hole for none.
pub fn default(store: &Store, mem: &mut Mem, to: TypeId, given: Given) -> Value {
    let Given::Default(literal) = given else {
        return Value::HOLE;
    };
    match literal {
        Literal::Null => Value::NULL,
        Literal::Boolean(v) => Value::boolean(v),
        Literal::Number(v) => Value::number(v),
        Literal::Text(v) => Value::name(store.name(v).0),
        Literal::Empty => match dictionary_of(to) {
            Some(of) => defaults(store, mem, of),
            None => Row::value(Row::of(mem, List::default())),
        },
    }
}

/// The dictionary that `{}` stands for in a type.
fn dictionary_of(to: TypeId) -> Option<&'static Dictionary> {
    match TYPES[to as usize] {
        Type::Fields(of) => Some(of),
        Type::Union(members) => members
            .iter()
            .find_map(|member| match TYPES[*member as usize] {
                Type::Fields(of) => Some(of),
                _ => None,
            }),
        _ => None,
    }
}

/// A dictionary of which nothing was given.
fn defaults(store: &Store, mem: &mut Mem, of: &'static Dictionary) -> Value {
    let mut cells = List::default();
    for (_, to, given) in fields(of) {
        let v = default(store, mem, *to, *given);
        cells = cells.push(mem, v);
    }
    Row::value(Row::of(mem, cells))
}

/// Web IDL §3.2.10 DOMString, of a cell of a machine, which goes on at the stage with a text there: that of an unknown is one whose units say
/// so, as everywhere in the DOM.
pub fn text_in(s: &mut Step<'_, '_>, cell: usize, then: i32) -> Next {
    match now(s.interpreter, s.mem, renderer_idl::TEXT, s.at(cell)) {
        Now::Is(v) => s.give(cell, v, then),
        Now::Wrong(why) => s.type_error(&why),
        Now::Gap(gap) => Next::Gap(gap),
        Now::Asks(question) => Next::Ask(question),
        Now::Runs => {
            let again = s.stage();
            text_by_page(s, cell, again)
        }
    }
}

/// The text that an object in a cell gives by the page's own code, which may be an unknown.
fn text_by_page(s: &mut Step<'_, '_>, cell: usize, then: i32) -> Next {
    let given = [s.at(cell), Value::int(Unary::Text as i32), Value::TRUE];
    s.run(Machine::Unary, given, cell, then)
}

/// Converts the first cell to the type of the number in the second, for what the number in the third says (`Context`).
/// The fourth has the member of a dictionary that it is for, if it is for one: the number of its type and its place.
pub fn convert(s: &mut Step<'_, '_>) -> Next {
    const OUT: usize = OWN;
    const NOW: usize = OWN + 1;
    const AT: usize = OWN + 2;
    const ITERATOR: usize = OWN + 3;
    const NEXT: usize = OWN + 4;
    /// Whether a key of a record became another as a text, which may be one that is there.
    const REMADE: usize = OWN + 5;
    /// The stage behind the read of a sequence's method.
    const METHOD: i32 = 20;
    let to = s.number(B) as TypeId;
    let stage = s.stage();
    if stage == 0 {
        let v = s.at(A);
        return match now(s.interpreter, s.mem, to, v) {
            Now::Is(v) if is_in_pieces(s.interpreter.store, s.mem, to, v) => {
                s.run(Machine::LayFlat, [v], A, 0)
            }
            Now::Is(v) => Next::Return(v),
            Now::Wrong(why) => wrong(s, &why),
            Now::Gap(gap) => Next::Gap(gap),
            Now::Asks(question) => Next::Ask(question),
            Now::Runs => s.to(1),
        };
    }
    let of = TYPES[to as usize];
    // A sequence is made of an unknown by what iterates it.
    let iterates = matches!(
        of,
        Type::Sequence(_) | Type::Frozen(_) | Type::Observable(_)
    );
    // The cell itself is looked at: once the path was asked `at` gives what it settled.
    if stage == 1 && as_unknown(s.frame[A]).is_some() && !iterates {
        need!(s.take_sort(A, false, Assumed::Object));
        debug_assert!(
            as_unknown(s.at(A)).is_none(),
            "a sort stands for the unknown"
        );
        return s.to(0);
    }
    match of {
        Type::Nullable(inner) => become_type(s, inner),
        Type::Text(_) | Type::Enumeration(..) => match stage {
            1 => text_by_page(s, A, 0),
            _ => unreachable!("a text is converted by the first stage"),
        },
        Type::Integer(..) | Type::Double(..) => {
            let given = [s.at(A), Value::int(Hint::Number as i32)];
            s.run(Machine::ToPrimitive, given, A, 0)
        }
        // §3.2.17 Dictionary types.
        Type::Fields(of) => match stage {
            1 => {
                let out = Row::of(s.mem, List::default());
                s.mem.edit(out).is_dictionary = 1;
                let out = Row::value(out);
                s.set(OUT, out);
                s.set_number(AT, 0.0);
                s.to(2)
            }
            2 => {
                let Some((name, ..)) = fields(of).nth(s.number(AT) as usize) else {
                    return Next::Return(s.at(OUT));
                };
                let (from, name) = (s.at(A), s.store().name(name));
                s.get_name(from, name, NOW, 3)
            }
            3 => {
                let at = s.number(AT) as usize;
                let (_, member, given) = *fields(of).nth(at).expect("read just now");
                let v = s.at(NOW);
                let failed = |s: &mut Step<'_, '_>, why: &str| wrong(s, &unread(of, at, why));
                if v != Value::UNDEFINED {
                    return match now(s.interpreter, s.mem, member, v) {
                        Now::Is(v) => s.give(NOW, v, 4),
                        Now::Gap(gap) => Next::Gap(gap),
                        Now::Wrong(why) => match why.strip_prefix("is not of type ") {
                            Some("'Function'.") => failed(s, "The given value is not a function."),
                            Some(which) => {
                                failed(s, &format!("Failed to convert value to {which}"))
                            }
                            None => failed(s, &why),
                        },
                        Now::Runs | Now::Asks(_) => {
                            let machine = web(s.interpreter.store).convert;
                            let place = Value::int((u32::from(to) << MEMBERS | at as u32) as i32);
                            let given = [v, Value::int(member.into()), s.at(C), place];
                            s.run(machine, given, NOW, 4)
                        }
                    };
                }
                if given == Given::Required {
                    return failed(s, "Required member is undefined.");
                }
                let store = s.interpreter.store;
                let v = default(store, s.mem, member, given);
                s.give(NOW, v, 4)
            }
            _ => {
                let (out, v) = (s.row(OUT), s.frame[NOW]);
                Row::push(s.mem, out, v);
                s.set_number(AT, s.number(AT) + 1.0);
                s.to(2)
            }
        },
        // §3.2.18 Sequences: "create a sequence from an iterable", and the arrays that are made of them.
        Type::Sequence(inner) | Type::Frozen(inner) | Type::Observable(inner) => match stage {
            1 => {
                let out = Row::value(Row::of(s.mem, List::default()));
                s.set(OUT, out);
                if as_unknown(s.at(A)).is_some() {
                    return s.run(Machine::GetIterator, [s.at(A), Value::FALSE], ITERATOR, 2);
                }
                s.get_name(s.at(A), Name::ITERATOR, ITERATOR, METHOD)
            }
            METHOD => {
                let (from, method) = (s.at(A), s.at(ITERATOR));
                if !operate::is_callable(s.mem, method) {
                    return wrong(s, "The object must have a callable @@iterator property.");
                }
                s.call(method, from, &[], ITERATOR, 2)
            }
            2 if s.at(ITERATOR).as_object().is_none() => {
                s.type_error("Result of the Symbol.iterator method is not an object")
            }
            2 => s.get_name(s.at(ITERATOR), Name::NEXT, NEXT, 3),
            3 => s.run(Machine::StepIterator, [s.at(ITERATOR), s.at(NEXT)], NOW, 4),
            4 => {
                let v = s.at(NOW);
                if v == Value::HOLE {
                    return Next::Return(s.at(OUT));
                }
                if let Now::Wrong(why) = now(s.interpreter, s.mem, inner, v) {
                    // It is no argument, which a message would count.
                    return match why.strip_prefix("is not of type ") {
                        Some(which) => wrong(s, &format!("Failed to convert value to {which}")),
                        None => match why.starts_with(char::is_lowercase) {
                            true => wrong(s, &format!("The provided value {why}")),
                            false => wrong(s, &why),
                        },
                    };
                }
                let machine = web(s.interpreter.store).convert;
                let given = [v, Value::int(inner.into()), s.at(C), s.at(D)];
                s.run(machine, given, NOW, 5)
            }
            _ => {
                let (out, v) = (s.row(OUT), s.frame[NOW]);
                Row::push(s.mem, out, v);
                s.work.charge(1);
                s.to(3)
            }
        },
        Type::Promise(_) => match stage {
            1 => {
                let promise = s.interpreter.new_promise(s.mem);
                s.set(OUT, promise);
                let given = [promise, s.at(A), Value::FALSE];
                s.run(Machine::Settle, given, NOW, 2)
            }
            _ => Next::Return(s.at(OUT)),
        },
        // §3.2.23 Records: a `Row` of the keys and the values by turns.
        Type::Record(names, inner) => match stage {
            1 => {
                let out = Row::value(Row::of(s.mem, List::default()));
                s.set(OUT, out);
                s.set_number(AT, 0.0);
                let flags = keys::ALL | keys::VISIBLE;
                s.run(
                    Machine::Keys,
                    [s.at(A), Value::int(flags.into())],
                    ITERATOR,
                    2,
                )
            }
            2 => {
                let keys = *s.mem.get(s.row(ITERATOR)).cells;
                let Some(key) = keys.get(s.mem, s.number(AT) as u32) else {
                    return Next::Return(s.at(OUT));
                };
                let (from, key) = (s.at(A), Key::from_kept(key));
                let name = key.value(s.mem);
                let name = unknown::known(s.mem, name).unwrap_or(name);
                match now(s.interpreter, s.mem, names, name) {
                    Now::Is(made) => {
                        s.set(NEXT, made);
                        if made != name {
                            s.set(REMADE, Value::TRUE);
                        }
                    }
                    Now::Wrong(why) => return wrong(s, &why),
                    Now::Runs | Now::Gap(_) | Now::Asks(_) => {
                        unreachable!("a key is a text or a symbol")
                    }
                }
                s.get(from, key, NOW, 3)
            }
            3 => {
                let machine = web(s.interpreter.store).convert;
                s.run(
                    machine,
                    [s.at(NOW), Value::int(inner.into()), s.at(C), s.at(D)],
                    NOW,
                    4,
                )
            }
            _ => {
                let (out, key, v) = (s.row(OUT), s.frame[NEXT], s.frame[NOW]);
                // Residual: once a key was remade each looks at all before it. The diff that finds names by a map ends that; until
                // then a record of thousands of texts, one with a lone surrogate, is converted in steps that grow.
                let cells = *s.mem.get(out).cells;
                let store = s.interpreter.store;
                let is_same = |i: &u32| {
                    let of = cells.get(s.mem, *i).expect("inside of the list");
                    operate::strictly_equal(store, s.mem, of, key)
                };
                let may_be_there = s.at(REMADE) == Value::TRUE;
                let mut places = (0..cells.len()).step_by(2).filter(|_| may_be_there);
                let same = places.find(is_same);
                match same {
                    Some(at) => cells.set(s.mem, at + 1, v),
                    None => {
                        Row::push(s.mem, out, key);
                        Row::push(s.mem, out, v);
                    }
                }
                s.set_number(AT, s.number(AT) + 1.0);
                s.to(2)
            }
        },
        Type::Union(members) => match stage {
            1 => {
                let v = s.at(A);
                match pick(s.interpreter.store, s.mem, members, v) {
                    Picked::Iterates => s.get_name(v, Name::ITERATOR, NOW, 2),
                    Picked::Is(member) => become_type(s, member),
                    Picked::Null | Picked::None => unreachable!("found at once"),
                }
            }
            _ => {
                let method = s.at(NOW);
                let iterates = !matches!(method, Value::UNDEFINED | Value::NULL);
                if iterates && !operate::is_callable(s.mem, method) {
                    return wrong(s, "@@iterator must be a callable.");
                }
                let fits = |of: &&TypeId| match TYPES[**of as usize] {
                    Type::Sequence(_) | Type::Frozen(_) => iterates,
                    Type::Fields(_) | Type::Record(..) | Type::Text(_) => !iterates,
                    _ => false,
                };
                match members.iter().find(fits) {
                    Some(member) => become_type(s, *member),
                    None => wrong(s, "is not of a type that is taken here."),
                }
            }
        },
        _ => unreachable!("a type that is converted at once"),
    }
}

/// Goes on as the conversion to another type.
fn become_type(s: &mut Step<'_, '_>, to: TypeId) -> Next {
    s.set_number(B, f64::from(to));
    s.to(0)
}

/// The throw of a value that is none of the type.
fn wrong(s: &mut Step<'_, '_>, why: &str) -> Next {
    let of = s.number(C) as i32;
    let why = match s.at(D).as_int() {
        Some(member) => {
            let (to, at) = (
                member as u32 >> MEMBERS,
                member as u32 & ((1 << MEMBERS) - 1),
            );
            let Type::Fields(of) = TYPES[to as usize] else {
                unreachable!("only a dictionary has members");
            };
            &unread(of, at as usize, why)
        }
        None => why,
    };
    let text = web(s.interpreter.store).message(of, why);
    s.type_error(&text)
}

/// How many bits the place of a dictionary's member has beside the number of its type.
const MEMBERS: u32 = 8;

/// What Chrome says of a member that cannot be converted: it names the dictionary that has the member itself.
fn unread(of: &'static Dictionary, at: usize, why: &str) -> String {
    let name = fields(of).nth(at).expect("the place of a member").0;
    let has = |of: &&Dictionary| of.members.iter().any(|own| own.0 == name);
    let of = std::iter::successors(Some(of), |of| of.parent).find(has);
    let of = of.expect("one of them has it").name;
    format!("Failed to read the '{name}' property from '{of}': {why}")
}

/// Converts what a member is called with in the order of its arguments, and then runs it. The function, `this`, a `Row` of
/// what was given, and new.target. What is converted lies in a `Row` of the machine's own.
pub fn arguments(s: &mut Step<'_, '_>) -> Next {
    const OUT: usize = OWN;
    const NOW: usize = OWN + 1;
    let callee = s.object(A);
    let number = web(s.interpreter.store).number_of(s.interpreter.store, s.mem, callee);
    let given = *s.mem.get(s.row(C)).cells;
    if s.stage() == 0 {
        let out = Row::value(Row::of(s.mem, List::default()));
        s.set(OUT, out);
        return s.to(1);
    }
    let out = s.row(OUT);
    if s.stage() == 2 {
        let v = s.frame[NOW];
        Row::push(s.mem, out, v);
        return s.to(1);
    }
    let at = s.mem.get(out).cells.len();
    let all: Vec<Value> = (0..given.len())
        .filter_map(|i| given.get(s.mem, i))
        .collect();
    let Some(takes) = member::takes(s.interpreter, s.mem, number, &all) else {
        let context = member::context(number, 0);
        let why = web(s.interpreter.store).refusal(context, member::UNRESOLVED);
        return s.type_error(&why);
    };
    let Some((to, how)) = member::taken(takes, at, given.len()) else {
        let all = *s.mem.get(out).cells;
        let all: Vec<Value> = (0..at).filter_map(|i| all.get(s.mem, i)).collect();
        let (this, new_target) = (s.at(B), s.at(D));
        return member::perform(s, number, callee, this, &all, new_target);
    };
    let v = given.get(s.mem, at).unwrap_or(Value::UNDEFINED);
    if v == Value::UNDEFINED && how != Given::Required && how != Given::Rest {
        let store = s.interpreter.store;
        let v = default(store, s.mem, to, how);
        return s.give(NOW, v, 2);
    }
    let context = member::context(number, at);
    let machine = web(s.interpreter.store).convert;
    s.run(
        machine,
        [v, Value::int(to.into()), Value::int(context)],
        NOW,
        2,
    )
}

pub fn is_enumeration(to: TypeId) -> bool {
    matches!(TYPES[to as usize], Type::Enumeration(..))
}
