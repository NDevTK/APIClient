//! ECMAScript §22.1 String Objects.
//!
//! Residual: a method of one step reads its text whole. The diff that gives the searching ones a reader of pieces makes machines
//! of them; until then a search through a million units takes one step.

use crate::builtins::symbol::this_primitive;
use crate::builtins::{Call, Constant, ConstantOf, Native, Stop, now, steps};
use crate::convert::{To, Unary};
use crate::machine::native::{A, B, CALLEE, NEW_TARGET, OWN, THIS};
use crate::machine::{Next, Step};
use crate::need;
use crate::number;
use crate::object::{Class, ObjectValue};
use crate::operate::{self, Fault};
use crate::property::Key;
use crate::realm::Intrinsic::{
    Global, TextConstructor as OF, TextIterate, TextIteratorPrototype, TextPrototype as PROTOTYPE,
};
use crate::store::{HIDDEN, Name, Store};
use crate::text;
use renderer_heap::{Mem, Value};
use renderer_unicode::normal::{Form, normalized};
use renderer_unicode::texts::{Beside, FINAL_SIGMA, SIGMA, beside, lowercase, uppercase};

const THIS_TEXT: To = To::ThisText;

const fn method(name: &'static str, length: u8, takes: &'static [To], run: super::Now) -> Native {
    now(PROTOTYPE, name, length, run)
        .takes(THIS_TEXT, takes)
        .reads_units()
}

pub const NATIVES: &[Native] = &[
    steps(Global, "String", 1, 2, construct).constructor(OF, PROTOTYPE),
    // §22.1.2.1 String.fromCharCode ( ...codeUnits ).
    now(OF, "fromCharCode", 1, |call| {
        let unit = |v: &Value| operate::int32(v.as_number().expect("converted")) as u16;
        let units: Vec<u16> = call.arguments.iter().map(unit).collect();
        Ok(text::of_units(call.mem, &units))
    })
    .rest(To::Number),
    // §22.1.2.2 String.fromCodePoint ( ...codePoints ).
    now(OF, "fromCodePoint", 1, |call| {
        let mut units = Vec::new();
        for v in call.arguments {
            let v = v.as_number().expect("converted");
            if v.trunc() != v || !(0.0..=1114111.0).contains(&v) {
                let text = format!("Invalid code point {}", number::text(v));
                return Err(call.range_error(&text));
            }
            push_character(&mut units, v as u32);
        }
        Ok(text::of_units(call.mem, &units))
    })
    .rest(To::Number),
    steps(OF, "raw", 1, 5, raw),
    method("at", 1, &[To::Integer], |call| {
        let (length, at) = (call.length(), call.number(0));
        let at = if at < 0.0 { length + at } else { at };
        if at < 0.0 || at >= length {
            return Ok(Value::UNDEFINED);
        }
        Ok(call.cut(at, at + 1.0))
    }),
    method("charAt", 1, &[To::Integer], |call| {
        let at = call.number(0);
        if at < 0.0 || at >= call.length() {
            return Ok(Value::name(Name::EMPTY.0));
        }
        Ok(call.cut(at, at + 1.0))
    }),
    method("charCodeAt", 1, &[To::Integer], |call| {
        let at = call.number(0);
        if at < 0.0 || at >= call.length() {
            return Ok(Value::double(f64::NAN));
        }
        let mut unit = [0];
        text::read(
            call.interpreter.store,
            call.mem,
            call.this,
            at as u32,
            &mut unit,
        );
        Ok(Value::int(i32::from(unit[0])))
    }),
    method("codePointAt", 1, &[To::Integer], |call| {
        let at = call.number(0);
        if at < 0.0 || at >= call.length() {
            return Ok(Value::UNDEFINED);
        }
        let of = text::character(call.interpreter.store, call.mem, call.this, at as u32);
        Ok(Value::int(of.0 as i32))
    }),
    now(PROTOTYPE, "concat", 1, |call| {
        let mut v = call.this;
        for next in call.arguments {
            v = call.join(v, *next)?;
        }
        Ok(v)
    })
    .takes(THIS_TEXT, &[])
    .rest(To::Text),
    steps(PROTOTYPE, "endsWith", 1, 1, |s| search(s, "endsWith")),
    steps(PROTOTYPE, "includes", 1, 1, |s| search(s, "includes")),
    method("indexOf", 1, &[To::Text, To::Integer], |call| {
        let (this, what) = (call.units(call.this), call.units(call.argument(0)));
        let from = call.number(1).clamp(0.0, this.len() as f64) as usize;
        Ok(index(find(&this, &what, from)))
    }),
    method("isWellFormed", 0, &[], |call| {
        let units = call.units(call.this);
        let whole = char::decode_utf16(units).all(|c| c.is_ok());
        Ok(Value::boolean(whole))
    }),
    method("lastIndexOf", 1, &[To::Text, To::MaybeNumber], |call| {
        let (this, what) = (call.units(call.this), call.units(call.argument(0)));
        let from = match call.argument(1).as_number() {
            Some(v) if !v.is_nan() => v.trunc().clamp(0.0, this.len() as f64) as usize,
            _ => this.len(),
        };
        let Some(last) = this.len().checked_sub(what.len()) else {
            return Ok(Value::int(-1));
        };
        let found = (0..=last.min(from))
            .rev()
            .find(|at| this[*at..].starts_with(&what));
        Ok(index(found))
    }),
    method("localeCompare", 1, &[To::Text], |call| {
        let (a, b) = (call.units(call.this), call.units(call.argument(0)));
        let order = collate(&a, &b).ok_or(Stop::Gap(
            "localeCompare of texts beyond ASCII: the root collation's table",
        ))?;
        Ok(Value::int(order as i32))
    }),
    steps(PROTOTYPE, "match", 1, 2, |s| {
        by_symbol(s, Name::MATCH, "match")
    }),
    steps(PROTOTYPE, "matchAll", 1, 2, |s| {
        by_symbol(s, Name::MATCH_ALL, "matchAll")
    }),
    method("normalize", 0, &[To::MaybeText], |call| {
        let units = call.units(call.this);
        let form = match call.argument(0) {
            Value::UNDEFINED => "NFC".to_owned(),
            form => String::from_utf16_lossy(&call.units(form)),
        };
        let form = match &form[..] {
            "NFC" => Form::Nfc,
            "NFD" => Form::Nfd,
            "NFKC" => Form::Nfkc,
            "NFKD" => Form::Nfkd,
            _ => {
                return Err(call
                    .range_error("The normalization form should be one of NFC, NFD, NFKC, NFKD."));
            }
        };
        // Nothing below U+0300 is composed of others, and nothing below U+0080 is taken apart.
        let end = if form == Form::Nfc { 0x300 } else { 0x80 };
        if units.iter().all(|unit| *unit < end) {
            return Ok(call.this);
        }
        let made = normalized(code_points(&units), form);
        Ok(call.of_code_points(&made))
    }),
    method("padEnd", 1, &[To::Length, To::MaybeText], |call| {
        pad(call, false)
    }),
    method("padStart", 1, &[To::Length, To::MaybeText], |call| {
        pad(call, true)
    }),
    method("repeat", 1, &[To::Integer], |call| {
        let count = call.number(0);
        if count < 0.0 || count == f64::INFINITY {
            let text = format!("Invalid count value: {}", number::text(count));
            return Err(call.range_error(&text));
        }
        if call.length() * count > f64::from(text::LONGEST) {
            return Err(call.range_error("Invalid string length"));
        }
        repeated(call, call.this, count as u32)
    }),
    steps(PROTOTYPE, "replace", 2, 4, |s| replace(s, false)),
    steps(PROTOTYPE, "replaceAll", 2, 4, |s| replace(s, true)),
    steps(PROTOTYPE, "search", 1, 2, |s| {
        by_symbol(s, Name::SEARCH_SYMBOL, "search")
    }),
    method("slice", 2, &[To::Integer, To::MaybeInteger], |call| {
        let length = call.length();
        let relative = |v: f64| {
            if v < 0.0 {
                (length + v).max(0.0)
            } else {
                v.min(length)
            }
        };
        let from = relative(call.number(0));
        let to = call.argument(1).as_number().map_or(length, relative);
        Ok(call.cut(from, to.max(from)))
    }),
    steps(PROTOTYPE, "split", 2, 2, split),
    steps(PROTOTYPE, "startsWith", 1, 1, |s| search(s, "startsWith")),
    // §B.2.2.1 String.prototype.substr ( start, length ).
    method("substr", 2, &[To::Integer, To::MaybeInteger], |call| {
        let (length, from) = (call.length(), call.number(0));
        let from = if from < 0.0 {
            (length + from).max(0.0)
        } else {
            from.min(length)
        };
        let count = call.argument(1).as_number().unwrap_or(length);
        Ok(call.cut(from, (from + count.max(0.0)).min(length)))
    }),
    method("substring", 2, &[To::Integer, To::MaybeInteger], |call| {
        let length = call.length();
        let from = call.number(0).clamp(0.0, length);
        let to = call
            .argument(1)
            .as_number()
            .map_or(length, |v| v.clamp(0.0, length));
        Ok(call.cut(from.min(to), from.max(to)))
    }),
    method("toLocaleLowerCase", 0, &[], |call| Ok(cased(call, false))),
    method("toLocaleUpperCase", 0, &[], |call| Ok(cased(call, true))),
    method("toLowerCase", 0, &[], |call| Ok(cased(call, false))),
    now(PROTOTYPE, "toString", 0, |call| {
        this_text(call, "String.prototype.toString")
    }),
    method("toUpperCase", 0, &[], |call| Ok(cased(call, true))),
    method("toWellFormed", 0, &[], |call| {
        let units = call.units(call.this);
        let decoded = char::decode_utf16(units).map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER));
        let units: Vec<u16> = decoded.collect::<String>().encode_utf16().collect();
        Ok(text::of_units(call.mem, &units))
    }),
    method("trim", 0, &[], |call| Ok(trimmed(call, true, true))),
    method("trimEnd", 0, &[], |call| Ok(trimmed(call, false, true))),
    method("trimStart", 0, &[], |call| Ok(trimmed(call, true, false))),
    now(PROTOTYPE, "valueOf", 0, |call| {
        this_text(call, "String.prototype.valueOf")
    }),
    method("@@iterator", 0, &[], |call| {
        let above = call.interpreter.intrinsic(call.mem, TextIteratorPrototype);
        Ok(call.make(Class::TextIterator, above, &[call.this, Value::int(0)]))
    })
    .is(TextIterate),
    // §B.2.2.2 to §B.2.2.14, by §B.2.2.2.1 CreateHTML ( string, tag, attribute, value ).
    method("anchor", 1, &[To::Text], |call| html(call, "a", "name")),
    method("big", 0, &[], |call| html(call, "big", "")),
    method("blink", 0, &[], |call| html(call, "blink", "")),
    method("bold", 0, &[], |call| html(call, "b", "")),
    method("fixed", 0, &[], |call| html(call, "tt", "")),
    method("fontcolor", 1, &[To::Text], |call| {
        html(call, "font", "color")
    }),
    method("fontsize", 1, &[To::Text], |call| {
        html(call, "font", "size")
    }),
    method("italics", 0, &[], |call| html(call, "i", "")),
    method("link", 1, &[To::Text], |call| html(call, "a", "href")),
    method("small", 0, &[], |call| html(call, "small", "")),
    method("strike", 0, &[], |call| html(call, "strike", "")),
    method("sub", 0, &[], |call| html(call, "sub", "")),
    method("sup", 0, &[], |call| html(call, "sup", "")),
];

pub const CONSTANTS: &[ConstantOf] = &[
    (
        PROTOTYPE,
        "trimLeft",
        Constant::Same(PROTOTYPE, "trimStart"),
        HIDDEN,
    ),
    (
        PROTOTYPE,
        "trimRight",
        Constant::Same(PROTOTYPE, "trimEnd"),
        HIDDEN,
    ),
];

impl Call<'_, '_> {
    /// See `code_points`.
    fn of_code_points(&mut self, of: &[u32]) -> Value {
        let mut units = Vec::with_capacity(of.len());
        for c in of {
            match char::from_u32(*c) {
                Some(c) => units.extend_from_slice(c.encode_utf16(&mut [0; 2])),
                None => units.push(*c as u16),
            }
        }
        text::of_units(self.mem, &units)
    }

    /// The length of `this`, which was converted to a text.
    fn length(&self) -> f64 {
        f64::from(text::len(self.interpreter.store, self.mem, self.this))
    }

    pub fn units(&self, v: Value) -> Vec<u16> {
        text::units(self.interpreter.store, self.mem, v)
    }

    /// The units of `this` from one place to another.
    fn cut(&mut self, from: f64, to: f64) -> Value {
        let (from, count) = (from as u32, (to - from) as u32);
        text::cut(self.interpreter.store, self.mem, self.this, from, count)
    }
}

pub fn push_character(units: &mut Vec<u16>, c: u32) {
    match c.checked_sub(0x1_0000) {
        None => units.push(c as u16),
        Some(c) => units.extend([0xD800 + (c >> 10) as u16, 0xDC00 + (c & 0x3FF) as u16]),
    }
}

fn index(found: Option<usize>) -> Value {
    found.map_or(Value::int(-1), |at| Value::number(at as f64))
}

/// ECMAScript §6.1.4.1 StringIndexOf ( string, searchValue, fromIndex ).
pub fn find(units: &[u16], what: &[u16], from: usize) -> Option<usize> {
    let Some(&first) = what.first() else {
        return (from <= units.len()).then_some(from);
    };
    let last = units.len().checked_sub(what.len())?;
    let mut at = from;
    while at <= last {
        at += units[at..=last].iter().position(|unit| *unit == first)?;
        if units[at..].starts_with(what) {
            return Some(at);
        }
        at += 1;
    }
    None
}

/// `find` in a text, of which it reads no more than it looks at.
fn find_in(store: &Store, mem: &Mem, of: Value, what: &[u16], from: u32) -> Option<u32> {
    const WINDOW: usize = 512;
    let all = text::len(store, mem, of) as usize;
    let mut units = vec![0; WINDOW + what.len()];
    let mut at = from as usize;
    while at + what.len() <= all {
        let count = units.len().min(all - at);
        text::read(store, mem, of, at as u32, &mut units[..count]);
        if let Some(found) = find(&units[..count], what, 0) {
            return Some((at + found) as u32);
        }
        // What may begin here and end behind the window is looked for again.
        at += count + 1 - what.len();
    }
    None
}

fn this_text(call: &mut Call<'_, '_>, method: &str) -> Result<Value, Stop> {
    let v = this_primitive(call)?;
    if text::is_text(v) {
        return Ok(v);
    }
    Err(call.type_error(&format!("{method} requires that 'this' be a String")))
}

/// §22.1.1.1 String ( value ).
fn construct(s: &mut Step<'_, '_>) -> Next {
    match s.stage() {
        0 => {
            if s.count() == 0 {
                return s.give(A, Value::name(Name::EMPTY.0), 1);
            }
            let called = s.at(NEW_TARGET) == Value::UNDEFINED;
            if called && let operate::Kind::Symbol(_) = operate::kind(s.at(A)) {
                let v = s.show(s.at(A));
                return Next::Return(text::of_str(s.mem, &v));
            }
            if called && crate::unknown::as_unknown(s.at(A)).is_some() {
                return match s.interpreter.unary(s.mem, Unary::Text, s.frame[A]) {
                    Ok(v) => Next::Return(v),
                    Err(fault) => s.fault(fault),
                };
            }
            s.convert(Unary::Text, A, 1)
        }
        1 if s.at(NEW_TARGET) == Value::UNDEFINED => Next::Return(s.at(A)),
        1 => s.get_name(s.at(NEW_TARGET), Name::PROTOTYPE, OWN, 2),
        _ => {
            debug_assert!(s.at(CALLEE).as_object().is_some(), "a constructor runs");
            let above = s.at(OWN).as_object();
            let above = above.unwrap_or(s.mem.get(s.interpreter.realm).text_prototype);
            let own = [s.at(A)];
            Next::Return(Value::object(s.interpreter.object_of(
                s.mem,
                Class::Text,
                above,
                &own,
            )))
        }
    }
}

/// §22.1.2.4 String.raw ( template, ...substitutions ).
fn raw(s: &mut Step<'_, '_>) -> Next {
    const LITERALS: usize = OWN;
    const LENGTH: usize = OWN + 1;
    const AT: usize = OWN + 2;
    const NOW: usize = OWN + 3;
    const TEXT: usize = OWN + 4;
    let join = |s: &mut Step<'_, '_>| -> Result<(), Next> {
        let text = s.join(s.frame[TEXT], s.frame[NOW])?;
        s.set(TEXT, text);
        Ok(())
    };
    match s.stage() {
        0 => {
            let r = need!(s.to_object(s.frame[A], "String.raw"));
            s.set(AT, Value::int(0));
            s.set(TEXT, Value::name(Name::EMPTY.0));
            s.get_name(Value::object(r), Name::RAW, LITERALS, 1)
        }
        1 => {
            let r = need!(s.to_object(s.frame[LITERALS], "String.raw"));
            s.set(LITERALS, Value::object(r));
            s.get_name(Value::object(r), Name::LENGTH, LENGTH, 2)
        }
        2 => s.convert(Unary::Length, LENGTH, 3),
        3 => {
            let at = s.number(AT);
            if at >= s.number(LENGTH) {
                return Next::Return(s.at(TEXT));
            }
            let key = s.key_at(at);
            s.get(s.at(LITERALS), key, NOW, 4)
        }
        4 => s.convert(Unary::Text, NOW, 5),
        5 => {
            need!(join(s));
            let at = s.number(AT) as usize + 1;
            s.set_number(AT, at as f64);
            if at as f64 >= s.number(LENGTH) || at >= s.count() {
                return s.to(3);
            }
            let v = s.argument(at);
            s.set(NOW, v);
            s.convert(Unary::Text, NOW, 6)
        }
        _ => {
            need!(join(s));
            s.to(3)
        }
    }
}

/// §22.1.3.7 String.prototype.endsWith ( searchString [ , endPosition ] ), §22.1.3.8 includes and §22.1.3.24 startsWith.
fn search(s: &mut Step<'_, '_>, name: &'static str) -> Next {
    match s.stage() {
        0 => {
            if s.at(THIS) == Value::UNDEFINED || s.at(THIS) == Value::NULL {
                return s.type_error(&format!(
                    "String.prototype.{name} called on null or undefined"
                ));
            }
            s.convert(Unary::Text, THIS, 1)
        }
        // §22.2.7.6 IsRegExp ( argument ).
        1 if s.at(A).as_object().is_some() => s.get_name(s.at(A), Name::MATCH, OWN, 2),
        1 => s.convert(Unary::Text, A, 3),
        2 => {
            let v = s.at(OWN);
            let class = s.mem.get(s.object(A)).class();
            let is = if v == Value::UNDEFINED {
                class == Class::Regexp
            } else {
                operate::truthy(s.interpreter.store, s.mem, v)
            };
            if is {
                return s.type_error(&format!(
                    "First argument to String.prototype.{name} must not be a regular expression"
                ));
            }
            s.convert(Unary::Text, A, 3)
        }
        3 if s.at(B) == Value::UNDEFINED => s.to(4),
        3 => s.convert(Unary::Integer, B, 4),
        _ => {
            let store = s.interpreter.store;
            let (this, what) = (
                text::units(store, s.mem, s.at(THIS)),
                text::units(store, s.mem, s.at(A)),
            );
            let length = this.len() as f64;
            let at = s.at(B).as_number().map(|v| v.clamp(0.0, length) as usize);
            s.work.charge(1 + (this.len() / 16) as u64);
            let yes = match name {
                "startsWith" => this[at.unwrap_or(0)..].starts_with(&what),
                "endsWith" => this[..at.unwrap_or(this.len())].ends_with(&what),
                _ => find(&this, &what, at.unwrap_or(0)).is_some(),
            };
            s.return_boolean(yes)
        }
    }
}

/// §22.1.3.13 String.prototype.match ( regexp ), §22.1.3.14 matchAll and §22.1.3.21 search: the method of the argument's
/// symbol, or that of a new RegExp.
fn by_symbol(s: &mut Step<'_, '_>, symbol: Name, name: &'static str) -> Next {
    match s.stage() {
        0 => {
            if s.at(THIS) == Value::UNDEFINED || s.at(THIS) == Value::NULL {
                return s.type_error(&format!(
                    "String.prototype.{name} called on null or undefined"
                ));
            }
            if s.at(A).as_object().is_none() {
                return s.to(4);
            }
            if symbol == Name::MATCH_ALL && s.mem.get(s.object(A)).is(Class::Regexp) {
                return s.get_name(s.at(A), Name::FLAGS, OWN, 1);
            }
            s.to(3)
        }
        1 => {
            if s.at(OWN) == Value::UNDEFINED || s.at(OWN) == Value::NULL {
                return s.type_error(
                    "String.prototype.matchAll called with a non-global RegExp argument",
                );
            }
            s.convert(Unary::Text, OWN, 2)
        }
        2 => {
            let flags = text::units(s.interpreter.store, s.mem, s.at(OWN));
            if !flags.contains(&u16::from(b'g')) {
                return s.type_error(
                    "String.prototype.matchAll called with a non-global RegExp argument",
                );
            }
            s.to(3)
        }
        3 => s.get(s.at(A), Key::Name(symbol), OWN, 5),
        5 => match need!(s.method(OWN)) {
            Some(method) => {
                let this = s.at(THIS);
                let given = crate::call::Args::of_slice(s.mem, &[this]);
                super::tail(method, s.at(A), given)
            }
            None => s.to(4),
        },
        4 => s.convert(Unary::Text, THIS, 6),
        6 => {
            let regexp = s
                .interpreter
                .intrinsic(s.mem, crate::realm::Intrinsic::RegexpConstructor);
            let flags = text::of_str(s.mem, "g");
            let given = [s.at(A), flags];
            let count = if symbol == Name::MATCH_ALL { 2 } else { 1 };
            s.construct(Value::object(regexp), &given[..count], OWN, 7)
        }
        7 => s.get(s.at(OWN), Key::Name(symbol), OWN + 1, 8),
        _ => {
            let method = need!(s.callable(s.frame[OWN + 1]));
            let this = s.at(THIS);
            let given = crate::call::Args::of_slice(s.mem, &[this]);
            super::tail(method, s.at(OWN), given)
        }
    }
}

/// §22.1.3.23 String.prototype.split ( separator, limit ).
fn split(s: &mut Step<'_, '_>) -> Next {
    let (separator, limit) = (s.at(A), s.at(B));
    match s.stage() {
        0 => {
            if s.at(THIS) == Value::UNDEFINED || s.at(THIS) == Value::NULL {
                return s.type_error("String.prototype.split called on null or undefined");
            }
            if separator.as_object().is_none() {
                return s.to(2);
            }
            s.get(separator, Key::Name(Name::SPLIT_SYMBOL), OWN, 1)
        }
        1 => match need!(s.method(OWN)) {
            Some(method) => {
                let given = crate::call::Args::of_slice(s.mem, &[s.frame[THIS], limit]);
                super::tail(method, separator, given)
            }
            None => s.to(2),
        },
        2 => s.convert(Unary::Text, THIS, 3),
        3 if limit == Value::UNDEFINED => s.give(OWN, Value::double(4294967295.0), 4),
        3 => {
            s.set(OWN, limit);
            s.convert(Unary::Number, OWN, 4)
        }
        4 => {
            let limit = operate::int32(s.number(OWN)) as u32;
            s.set_number(OWN, f64::from(limit));
            s.set(OWN + 1, Value::boolean(separator == Value::UNDEFINED));
            s.convert(Unary::Text, A, 5)
        }
        _ => {
            let limit = s.number(OWN) as usize;
            let store = s.interpreter.store;
            let this = s.at(THIS);
            let mut list = renderer_heap::List::default();
            if limit == 0 {
                return Next::Return(s.array(list));
            }
            if s.at(OWN + 1) == Value::TRUE {
                list = list.push(s.mem, this);
                return Next::Return(s.array(list));
            }
            let (units, what) = (
                text::units(store, s.mem, this),
                text::units(store, s.mem, separator),
            );
            s.work.charge(1 + (units.len() / 8) as u64);
            // Residual: the pieces are made in one step. The diff that keeps the place in a cell lets this rest.
            let mut at = 0;
            let mut ends = Vec::new();
            if what.is_empty() {
                ends.extend((0..units.len()).map(|i| (i, i + 1)));
            } else {
                while let Some(found) = find(&units, &what, at) {
                    ends.push((at, found));
                    at = found + what.len();
                }
                ends.push((at, units.len()));
            }
            for (from, to) in ends.into_iter().take(limit) {
                let piece = text::cut(store, s.mem, this, from as u32, (to - from) as u32);
                list = list.push(s.mem, piece);
            }
            Next::Return(s.array(list))
        }
    }
}

/// §22.1.3.19 String.prototype.replace ( searchValue, replaceValue ) and §22.1.3.20 replaceAll.
fn replace(s: &mut Step<'_, '_>, all: bool) -> Next {
    const AT: usize = OWN + 1;
    const DONE: usize = OWN + 2;
    const NOW: usize = OWN + 3;
    let (what, with) = (s.at(A), s.at(B));
    match s.stage() {
        0 => {
            if s.at(THIS) == Value::UNDEFINED || s.at(THIS) == Value::NULL {
                return s.type_error("String.prototype.replace called on null or undefined");
            }
            if what.as_object().is_none() {
                return s.to(4);
            }
            if all && s.mem.get(s.object(A)).is(Class::Regexp) {
                return s.get_name(what, Name::FLAGS, OWN, 1);
            }
            s.to(3)
        }
        1 => {
            if s.at(OWN) == Value::UNDEFINED || s.at(OWN) == Value::NULL {
                return s.type_error("replaceAll must be called with a global RegExp");
            }
            s.convert(Unary::Text, OWN, 2)
        }
        2 => {
            let flags = text::units(s.interpreter.store, s.mem, s.at(OWN));
            if !flags.contains(&u16::from(b'g')) {
                return s.type_error("replaceAll must be called with a global RegExp");
            }
            s.to(3)
        }
        3 => s.get(what, Key::Name(Name::REPLACE), OWN, 11),
        11 => match need!(s.method(OWN)) {
            Some(method) => {
                let given = crate::call::Args::of_slice(s.mem, &[s.frame[THIS], with]);
                super::tail(method, what, given)
            }
            None => s.to(4),
        },
        4 => s.convert(Unary::Text, THIS, 5),
        5 => s.convert(Unary::Text, A, 6),
        6 if operate::is_callable(s.mem, with) => s.to(7),
        6 => s.convert(Unary::Text, B, 7),
        7 => {
            s.set(OWN, Value::name(Name::EMPTY.0));
            s.set(AT, Value::int(0));
            s.set(DONE, Value::int(0));
            s.to(8)
        }
        // The next place, and the text up to it.
        8 => {
            let store = s.interpreter.store;
            let sought = text::units(store, s.mem, what);
            let from = s.number(AT) as u32;
            let found = find_in(store, s.mem, s.at(THIS), &sought, from);
            let end = found.unwrap_or_else(|| text::len(store, s.mem, s.at(THIS)));
            s.work.charge(1 + u64::from(end.saturating_sub(from) / 16));
            let done = s.number(DONE) as u32;
            let Some(found) = found.filter(|_| all || s.at(AT) == Value::int(0) && done == 0)
            else {
                return s.to(10);
            };
            let before = text::cut(store, s.mem, s.frame[THIS], done, found - done);
            let text = need!(s.join(s.frame[OWN], before));
            s.set(OWN, text);
            let count = sought.len() as u32;
            s.set_number(DONE, f64::from(found + count));
            s.set_number(AT, f64::from(found + count.max(1)));
            let place = Value::number(f64::from(found));
            if operate::is_callable(s.mem, with) {
                return s.call(with, Value::UNDEFINED, &[what, place, s.at(THIS)], NOW, 9);
            }
            s.work.charge(u64::from(text::len(store, s.mem, with) / 16));
            match substitution(store, s.mem, with, s.frame[THIS], found, &[what], None) {
                Ok(v) => s.give(NOW, v, 12),
                Err(fault) => s.fault(fault),
            }
        }
        9 => s.convert(Unary::Text, NOW, 12),
        12 => {
            let (text, v) = (s.at(OWN), s.at(NOW));
            let text = need!(s.join(text, v));
            s.set(OWN, text);
            s.to(if all { 8 } else { 10 })
        }
        _ => {
            let store = s.interpreter.store;
            let (this, done) = (s.at(THIS), s.number(DONE) as u32);
            let rest = text::len(store, s.mem, this) - done;
            let rest = text::cut(store, s.mem, this, done, rest);
            let text = s.at(OWN);
            Next::Return(need!(s.join(text, rest)))
        }
    }
}

/// ECMAScript §22.1.3.19.1 GetSubstitution ( matched, str, position, captures, namedCaptures, replacementTemplate ): the first of
/// the captures is what was matched, and `named` has the texts of the groups that `with` names, in its order. The result is made
/// of pieces of what is given, so it costs the template's length.
pub fn substitution(
    store: &Store,
    mem: &mut Mem,
    with: Value,
    this: Value,
    at: u32,
    captures: &[Value],
    named: Option<&[Value]>,
) -> Result<Value, Fault> {
    let mut named = named.map(|named| named.iter());
    const DOLLAR: u16 = b'$' as u16;
    let units = text::units(store, mem, with);
    let digit = |i: usize| {
        let digit = units.get(i)?.checked_sub(u16::from(b'0'))?;
        (digit < 10).then_some(digit as usize)
    };
    let group = |n: usize| (1..captures.len()).contains(&n);
    let mut out = Value::name(Name::EMPTY.0);
    // Where the units begin that stand for themselves.
    let (mut plain, mut i) = (0, 0);
    while i < units.len() {
        if units[i] != DOLLAR || i + 1 == units.len() {
            i += 1;
            continue;
        }
        let (part, end) = match u8::try_from(units[i + 1]).unwrap_or(0) {
            b'$' => (text::cut(store, mem, with, i as u32, 1), i + 2),
            b'&' => (captures[0], i + 2),
            b'`' => (text::cut(store, mem, this, 0, at), i + 2),
            b'\'' => {
                let all = text::len(store, mem, this);
                let from = (at + text::len(store, mem, captures[0])).min(all);
                (text::cut(store, mem, this, from, all - from), i + 2)
            }
            b'<' if let Some(named) = &mut named
                && let Some(end) = units[i..].iter().position(|unit| *unit == u16::from(b'>')) =>
            {
                let value = named.next().copied();
                (value.unwrap_or(Value::UNDEFINED), i + end + 1)
            }
            _ => {
                let one = digit(i + 1);
                let two = one.zip(digit(i + 2)).map(|(a, b)| a * 10 + b);
                let two = two.filter(|n| group(*n)).map(|n| (n, 3));
                let one = one.filter(|n| group(*n)).map(|n| (n, 2));
                match two.or(one) {
                    Some((n, count)) => (captures[n], i + count),
                    None => {
                        i += 1;
                        continue;
                    }
                }
            }
        };
        let before = text::cut(store, mem, with, plain as u32, (i - plain) as u32);
        out = text::join(store, mem, out, before)?;
        if part != Value::UNDEFINED {
            out = text::join(store, mem, out, part)?;
        }
        (plain, i) = (end, end);
    }
    let rest = text::cut(store, mem, with, plain as u32, (units.len() - plain) as u32);
    text::join(store, mem, out, rest)
}

/// §22.1.3.17.1 StringPaddingBuiltinsImpl ( O, maxLength, fillString, placement ).
fn pad(call: &mut Call<'_, '_>, before: bool) -> Result<Value, Stop> {
    let (length, end) = (call.length(), call.number(0));
    let with = match call.argument(1) {
        Value::UNDEFINED => call.text(" "),
        with => with,
    };
    let store = call.interpreter.store;
    let each = f64::from(text::len(store, call.mem, with));
    if end <= length || each == 0.0 {
        return Ok(call.this);
    }
    if end > f64::from(text::LONGEST) {
        return Err(call.range_error("Invalid string length"));
    }
    let missing = end - length;
    let filled = repeated(call, with, (missing / each) as u32)?;
    let rest = text::cut(store, call.mem, with, 0, (missing % each) as u32);
    let filled = call.join(filled, rest)?;
    let (left, right) = if before {
        (filled, call.this)
    } else {
        (call.this, filled)
    };
    call.join(left, right)
}

/// The text so many times in a row, joined of halves.
fn repeated(call: &mut Call<'_, '_>, v: Value, count: u32) -> Result<Value, Stop> {
    let mut out = Value::name(Name::EMPTY.0);
    for bit in (0..u32::BITS - count.leading_zeros()).rev() {
        out = call.join(out, out)?;
        if count >> bit & 1 == 1 {
            out = call.join(out, v)?;
        }
    }
    Ok(out)
}

/// §22.1.3.28 String.prototype.toLowerCase ( ) and §22.1.3.30 toUpperCase, by the Unicode Default Case Conversion with
/// SpecialCasing.txt, of which only the sigma at the end of a word looks around itself.
fn cased(call: &mut Call<'_, '_>, upper: bool) -> Value {
    let units = call.units(call.this);
    if units.iter().all(|unit| *unit < 0x80) {
        let map = |unit: &u16| {
            let byte = *unit as u8;
            u16::from(if upper {
                byte.to_ascii_uppercase()
            } else {
                byte.to_ascii_lowercase()
            })
        };
        let mapped: Vec<u16> = units.iter().map(map).collect();
        return if mapped == units {
            call.this
        } else {
            text::of_units(call.mem, &mapped)
        };
    }
    let of: Vec<u32> = code_points(&units).collect();
    let mut out = Vec::with_capacity(of.len());
    for (at, c) in of.iter().copied().enumerate() {
        let mapped = if upper { uppercase(c) } else { lowercase(c) };
        match mapped {
            Some(_) if c == SIGMA && !upper && is_final(&of, at) => out.push(FINAL_SIGMA),
            Some(mapped) => out.extend_from_slice(mapped),
            None => out.push(c),
        }
    }
    call.of_code_points(&out)
}

/// The Unicode Standard §3.13 Default Case Algorithms, the condition Final_Sigma: a cased letter stands before it and none behind
/// it, whatever stands between that a word passes over.
///
/// A row of what is passed over is looked through again at each sigma beside it.
fn is_final(of: &[u32], at: usize) -> bool {
    let cased = |c: &u32| match beside(*c) {
        Beside::Ignored => None,
        side => Some(side == Beside::Cased),
    };
    let before = of[..at].iter().rev().find_map(cased);
    before == Some(true) && of[at + 1..].iter().find_map(cased) != Some(true)
}

/// The code points of a text, where a surrogate that is no half of a pair is one.
fn code_points(units: &[u16]) -> impl Iterator<Item = u32> + '_ {
    let characters = char::decode_utf16(units.iter().copied());
    characters.map(|c| c.map_or_else(|lone| lone.unpaired_surrogate().into(), u32::from))
}

/// §22.1.3.32.1 TrimString ( string, where ).
fn trimmed(call: &mut Call<'_, '_>, start: bool, end: bool) -> Value {
    let units = call.units(call.this);
    let is_text = |unit: &u16| !number::is_space(*unit);
    let from = if start {
        units.iter().position(is_text).unwrap_or(units.len())
    } else {
        0
    };
    let to = if end {
        units.iter().rposition(is_text).map_or(from, |i| i + 1)
    } else {
        units.len()
    };
    call.cut(from as f64, to.max(from) as f64)
}

fn html(call: &mut Call<'_, '_>, tag: &str, attribute: &str) -> Result<Value, Stop> {
    let mut open = format!("<{tag}");
    if !attribute.is_empty() {
        let v = String::from_utf16_lossy(&call.units(call.argument(0))).replace('"', "&quot;");
        open.push_str(&format!(" {attribute}=\"{v}\""));
    }
    open.push('>');
    let (open, close) = (call.text(&open), call.text(&format!("</{tag}>")));
    let v = call.join(open, call.this)?;
    call.join(v, close)
}

/// The order of two texts by the root collation of the Unicode Collation Algorithm, as ICU has it: the characters that are
/// no letters in this order, then digits, then letters whatever their case, and a small one first where nothing else
/// differs. None where a character is not of ASCII.
fn collate(a: &[u16], b: &[u16]) -> Option<std::cmp::Ordering> {
    const ORDER: &[u8] = b"\t\n\x0B\x0C\r _-,;:!?.'\"()[]{}@*/\\&#%`^+<=>|~$0123456789";
    let weigh = |unit: &u16| -> Option<Option<(u8, bool)>> {
        let byte = u8::try_from(*unit).ok().filter(u8::is_ascii)?;
        if byte.is_ascii_alphabetic() {
            let letter = byte.to_ascii_lowercase() - b'a' + ORDER.len() as u8;
            return Some(Some((letter, byte.is_ascii_uppercase())));
        }
        // The other control characters weigh nothing.
        Some(
            ORDER
                .iter()
                .position(|c| *c == byte)
                .map(|at| (at as u8, false)),
        )
    };
    let weights = |units: &[u16]| -> Option<Vec<(u8, bool)>> {
        let all: Option<Vec<_>> = units.iter().map(weigh).collect();
        Some(all?.into_iter().flatten().collect())
    };
    let (a, b) = (weights(a)?, weights(b)?);
    let first = a.iter().map(|w| w.0).cmp(b.iter().map(|w| w.0));
    Some(first.then_with(|| a.iter().map(|w| w.1).cmp(b.iter().map(|w| w.1))))
}
