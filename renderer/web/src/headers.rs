//! Fetch §5.1 Headers class, and §2.2.2 Headers, which it stands for.

use crate::given::{Given, GivenText};
use crate::member::{Built, NEW, does, next_type_error, steps};
use crate::platform;
use renderer_heap::{List, Mem, Ref, Value, record};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{Machine, Next, OWN, Step};
use renderer_js::need;
use renderer_js::object::{Object, ObjectValue, Row, tag};
use renderer_js::spot;
use renderer_js::store::Store;
use renderer_js::text;
use renderer_js::unknown;
use request_headers::{self as rules, forbidden_request_header, no_cors_safelisted};

record! {
    /// A header list and its guard.
    pub struct Headers = 55 {
        /// The number of a `Guard`.
        guard: u16,
        gap: u32,
        /// The source that the text of the reply is which a server sent these with, or a hole.
        pub reply: Value,
        /// Of each header its name in small letters, its value, and its name as it is sent, by turns.
        list: List,
    }
}

/// How many of the list are one header's.
const WIDE: usize = 3;

/// "Guard": which changes script may make.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u16)]
pub enum Guard {
    None = 0,
    Request,
    RequestNoCors,
    Response,
    Immutable,
}

const GUARDS: [Guard; 5] = [
    Guard::None,
    Guard::Request,
    Guard::RequestNoCors,
    Guard::Response,
    Guard::Immutable,
];

/// Why a header was not added: with the words that follow the member's name in a TypeError.
pub type Refused = String;

/// Fetch §2.2.2 "header name": RFC 9110 §5.6.2 Tokens.
pub fn is_token(name: &str) -> bool {
    rules::is_token(name.as_bytes())
}

/// Fetch §2.2.1 Methods: one that is no "forbidden method".
pub fn is_method(text: &str) -> bool {
    rules::is_method(text.as_bytes())
}

/// A method that a script gives for a request.
pub enum Method {
    Is(Value),
    /// The text is none.
    Wrong(String),
    /// Fetch §2.2.1 Methods, "forbidden method".
    Forbidden(String),
}

/// Fetch §2.2.1 Methods, "normalize". One that needs none is the text that was given, which says where its units came from.
pub fn method(store: &Store, mem: &Mem, given: Value) -> Method {
    // Who calls a function that nobody called gives it a method, whatever that is.
    let runs = text::runs(store, mem, given, 0, text::len(store, mem, given));
    let mut left: Vec<_> = runs.iter().map(|run| run.of).collect();
    while let Some(of) = left.pop() {
        let v = Value::handle::<{ tag::UNKNOWN }, _>(of);
        if unknown::known(mem, v).is_none() && spot::may_be_function(store, mem, v) {
            return Method::Is(given);
        }
        left.extend(mem.get(of).made_of());
    }
    let said = text::whole(store, mem, given).to_string();
    if !is_token(&said) {
        return Method::Wrong(said);
    }
    let large = said.to_ascii_uppercase();
    match &large[..] {
        "CONNECT" | "TRACE" | "TRACK" => Method::Forbidden(said),
        "DELETE" | "GET" | "HEAD" | "OPTIONS" | "POST" | "PUT" if large != said => {
            Method::Is(Value::name(store.name(&large).0))
        }
        _ => Method::Is(given),
    }
}

/// A header's value as it is sent, whose units are bytes.
fn bytes(value: &str) -> Vec<u8> {
    value.chars().map(|unit| unit as u8).collect()
}

impl Headers {
    pub fn new(mem: &mut Mem, guard: Guard, list: List) -> Ref<Headers> {
        let (r, new) = mem.make::<Headers>(0);
        (new.guard, new.reply, new.list) = (guard as u16, Value::HOLE, list);
        r
    }

    /// A list of the names and values that a server sent.
    pub fn of_pairs(
        store: &Store,
        mem: &mut Mem,
        pairs: impl Iterator<Item = (Value, Value)>,
    ) -> Ref<Headers> {
        let mut list = List::default();
        for (name, value) in pairs {
            let small = text::whole(store, mem, name)
                .to_string()
                .to_ascii_lowercase();
            let small = Value::name(store.name(&small).0);
            list = list.extend(mem, [small, value, name]);
        }
        Headers::new(mem, Guard::Immutable, list)
    }

    pub fn guard(&self) -> Guard {
        GUARDS[usize::from(self.guard)]
    }

    /// The headers as they are sent: names and values.
    pub fn all(store: &Store, mem: &Mem, r: Ref<Headers>) -> Vec<(String, String)> {
        let text = |v| text::whole(store, mem, v).to_string();
        let pairs = Headers::pairs(mem, r);
        pairs
            .map(|(name, value)| (text(name), text(value)))
            .collect()
    }

    /// The same as values of the page.
    pub fn pairs(mem: &Mem, r: Ref<Headers>) -> impl Iterator<Item = (Value, Value)> {
        let list = *mem.get(r).list;
        let at = move |i| list.get(mem, i).expect("a name and its value");
        (0..list.len())
            .step_by(WIDE)
            .map(move |i| (at(i + 2), at(i + 1)))
    }

    /// The values of a name, where they stand.
    fn of_name(mem: &Mem, r: Ref<Headers>, name: Value) -> Vec<(u32, Value)> {
        let list = *mem.get(r).list;
        (0..list.len())
            .step_by(WIDE)
            .filter(|i| list.get(mem, *i) == Some(name))
            .map(|i| (i, list.get(mem, i + 1).expect("its value")))
            .collect()
    }

    /// "Get" a header from the list: its values, parted by commas.
    pub fn get(store: &Store, mem: &mut Mem, r: Ref<Headers>, name: &str) -> Option<Value> {
        let name = Value::name(store.name(name).0);
        let mut found = Headers::of_name(mem, r, name).into_iter();
        let (_, mut whole) = found.next()?;
        for (_, value) in found {
            let comma = Value::name(store.name(", ").0);
            // A text that is too long to be one ends where it does.
            whole = text::join(store, mem, whole, comma).unwrap_or(whole);
            whole = text::join(store, mem, whole, value).unwrap_or(whole);
        }
        Some(whole)
    }

    /// The same for a script that reads it into the first own cell, with this stage behind it. What a server sent under the name is a source, as the text
    /// of its reply is: `header <name> of <that of the text>`. Those of RFC 9110 §8 Representation Data and Metadata say how the body is read, so that
    /// another one would be another body's, and are what they are.
    ///
    /// Residual. Not covered: a header that the server did not send, and all of them together, as `getAllResponseHeaders()` and an iterator have them. The
    /// next diff builds: a question whether it is there, and a text joined of the sources. Absence shows as: a value out of the one or the other that a
    /// record says is written in the page's code.
    pub fn read(
        s: &mut Step<'_, '_>,
        r: Ref<Headers>,
        name: &str,
        read: i32,
    ) -> Result<Option<Value>, Next> {
        let store: &Store = s.interpreter.store;
        let named = Value::name(store.name(name).0);
        if s.stage() == read {
            let read = s.at(OWN);
            let at = Headers::of_name(s.mem, r, named)[0].0;
            // Whoever reads the list wants texts there: of an unknown its text, whose units say where they are from.
            let text = unknown::example(s.mem, read).filter(|v| text::is_text(*v));
            let text = text.expect("the source of a header holds a text");
            s.mem.get(r).list.set(s.mem, at + 1, text);
            Headers::remove(s.mem, r, named, 1);
            return Ok(Some(read));
        }
        let reply = s.mem.get(r).reply;
        let Some(value) = Headers::get(store, s.mem, r, name) else {
            return Ok(None);
        };
        let is_asked = s.interpreter.asks_sources && reply != Value::HOLE;
        if !is_asked || name.starts_with("content-") || text::has_parts(store, s.mem, value) {
            return Ok(Some(value));
        }
        let of = text::whole(store, s.mem, reply).to_string();
        let source = Value::name(store.name(&format!("header {name} of {of}")).0);
        Err(s.run(Machine::ReadSource, [source, value], OWN, read))
    }

    /// §5.1 "append" a header, and with `sets` in the place of those of its name.
    pub fn add(
        store: &Store,
        mem: &mut Mem,
        r: Ref<Headers>,
        name: Value,
        value: Value,
        sets: bool,
    ) -> Result<(), Refused> {
        let value = normalized(store, mem, value);
        let said = text::whole(store, mem, name).to_string();
        let worth = text::whole(store, mem, value).to_string();
        if !is_token(&said) {
            return Err("Invalid name".to_owned());
        }
        if !rules::is_value(&bytes(&worth)) {
            return Err("Invalid value".to_owned());
        }
        let written = name;
        let name = said.to_ascii_lowercase();
        let named = Value::name(store.name(&name).0);
        match mem.get(r).guard() {
            Guard::Immutable => return Err("Headers are immutable".to_owned()),
            Guard::Request if forbidden_request_header(name.as_bytes(), &bytes(&worth)) => {
                return Ok(());
            }
            Guard::RequestNoCors => {
                let together = match Headers::get(store, mem, r, &name).filter(|_| !sets) {
                    Some(old) => format!("{}, {worth}", text::whole(store, mem, old)),
                    None => worth,
                };
                if !no_cors_safelisted(name.as_bytes(), &bytes(&together)) {
                    return Ok(());
                }
            }
            Guard::Response if matches!(&name[..], "set-cookie" | "set-cookie2") => return Ok(()),
            _ => {}
        }
        let first = Headers::of_name(mem, r, named).first().map(|of| of.0);
        if let Some(first) = first.filter(|_| sets) {
            mem.get(r).list.set(mem, first + 1, value);
            Headers::remove(mem, r, named, 1);
            return Ok(());
        }
        // All of one name are sent as the first was written.
        let first = first.and_then(|first| mem.get(r).list.get(mem, first + 2));
        let written = first.unwrap_or(written);
        let list = std::mem::take(&mut mem.edit(r).list).extend(mem, [named, value, written]);
        mem.edit(r).list = list;
        Ok(())
    }

    /// Takes out the headers of the name but the first `keeps`.
    fn remove(mem: &mut Mem, r: Ref<Headers>, name: Value, keeps: usize) {
        let gone: Vec<u32> = Headers::of_name(mem, r, name)
            .iter()
            .map(|of| of.0)
            .collect();
        let list = *mem.get(r).list;
        let stays = (0..list.len()).filter(|i| {
            !gone
                .iter()
                .skip(keeps)
                .any(|at| (*at..at + WIDE as u32).contains(i))
        });
        let kept: Vec<Value> = stays.filter_map(|i| list.get(mem, i)).collect();
        let list = List::default().extend(mem, kept);
        mem.edit(r).list = list;
    }

    /// Another list of the same headers and the same guard.
    pub fn copy(mem: &mut Mem, r: Ref<Headers>) -> Ref<Headers> {
        let (guard, reply, list) = (mem.get(r).guard(), mem.get(r).reply, *mem.get(r).list);
        let all: Vec<Value> = (0..list.len()).filter_map(|i| list.get(mem, i)).collect();
        let list = List::default().extend(mem, all);
        let new = Headers::new(mem, guard, list);
        mem.edit(new).reply = reply;
        new
    }

    /// Adds the headers of another list, but for those that the guard refuses.
    pub fn take(store: &Store, mem: &mut Mem, r: Ref<Headers>, from: Ref<Headers>) {
        let list = *mem.get(from).list;
        for i in (0..list.len()).step_by(WIDE) {
            let of = |i| list.get(mem, i).expect("a name and its value");
            let (name, value) = (of(i + 2), of(i + 1));
            let added = Headers::add(store, mem, r, name, value, false);
            debug_assert!(added.is_ok(), "a header of a list is one");
        }
    }

    /// §5.1 "fill" with what a HeadersInit was converted to: a `Row` of `Row`s of two, or one of names and values by turns.
    pub fn fill(store: &Store, mem: &mut Mem, r: Ref<Headers>, with: Value) -> Result<(), Refused> {
        let given = *mem.get(Row::at(with)).cells;
        let given: Vec<Value> = (0..given.len()).filter_map(|i| given.get(mem, i)).collect();
        let is_pair = |v: &Value| v.as_handle::<{ tag::STATE }, Row>().is_some();
        if given.first().is_some_and(is_pair) {
            for pair in given {
                let pair = *mem.get(Row::at(pair)).cells;
                let (Some(name), Some(value), 2) = (pair.get(mem, 0), pair.get(mem, 1), pair.len())
                else {
                    return Err("Invalid value".to_owned());
                };
                Headers::add(store, mem, r, name, value, false)?;
            }
            return Ok(());
        }
        for pair in given.chunks(2) {
            Headers::add(store, mem, r, pair[0], pair[1], false)?;
        }
        Ok(())
    }

    /// §2.2.2 "sort and combine", which are the value pairs to iterate over: the names in their order, `set-cookie` as often as
    /// it stands.
    fn sorted(store: &Store, mem: &mut Mem, r: Ref<Headers>) -> Vec<[Value; 2]> {
        let list = *mem.get(r).list;
        let names = (0..list.len())
            .step_by(WIDE)
            .filter_map(|i| list.get(mem, i));
        let mut names: Vec<(String, Value)> = names
            .map(|name| (text::whole(store, mem, name).to_string(), name))
            .collect();
        names.sort_by(|a, b| a.0.cmp(&b.0));
        names.dedup_by(|a, b| a.0 == b.0);
        let mut all = Vec::new();
        for (said, name) in names {
            if said == "set-cookie" {
                let each = Headers::of_name(mem, r, name).into_iter();
                all.extend(each.map(|(_, value)| [name, value]));
            } else {
                let value = Headers::get(store, mem, r, &said).expect("a name of the list");
                all.push([name, value]);
            }
        }
        all
    }
}

/// "Normalize" a header value: without the white space around it.
fn normalized(store: &Store, mem: &mut Mem, value: Value) -> Value {
    let units = text::units(store, mem, value);
    let is_space = |unit: &&u16| matches!(**unit, 0x09 | 0x0A | 0x0D | 0x20);
    let before = units.iter().take_while(is_space).count();
    let behind = units[before..].iter().rev().take_while(is_space).count();
    let len = units.len() - before - behind;
    if len == units.len() {
        return value;
    }
    text::cut(store, mem, value, before as u32, len as u32)
}

pub fn of(mem: &Mem, r: Ref<Object>) -> Ref<Headers> {
    let state = platform::state(mem, r).as_handle::<{ tag::STATE }, _>();
    state.expect("a Headers has its list")
}

/// An object that stands for the list.
pub fn object(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Headers>) -> Value {
    let state = Value::handle::<{ tag::STATE }, _>(r);
    Value::object(platform::make(interpreter, mem, Home::Headers, state))
}

fn this(call: &Call<'_, '_>) -> Ref<Headers> {
    let this = call.this.as_object();
    of(
        call.mem,
        this.expect("`this` is checked before an algorithm runs"),
    )
}

fn wrong(call: &mut Call<'_, '_>, why: &str) -> Stop {
    crate::member::type_error(call, why)
}

fn adds(call: &mut Call<'_, '_>, sets: bool) -> Result<Value, Stop> {
    let (r, name, value) = (this(call), call.given(0), call.given(1));
    match Headers::add(call.interpreter.store, call.mem, r, name, value, sets) {
        Ok(()) => Ok(Value::UNDEFINED),
        Err(why) => Err(wrong(call, &why)),
    }
}

/// The name an argument is, which is one or a TypeError.
fn name_of(call: &mut Call<'_, '_>) -> Result<String, Stop> {
    let name = call.text_of(0).expect("a ByteString").to_string();
    if is_token(&name) {
        Ok(name.to_ascii_lowercase())
    } else {
        Err(wrong(call, "Invalid name"))
    }
}

pub const MEMBERS: &[Built] = &[
    does(NEW, |call| {
        let r = Headers::new(call.mem, Guard::None, List::default());
        let init = call.given(0);
        if init != Value::HOLE
            && let Err(why) = Headers::fill(call.interpreter.store, call.mem, r, init)
        {
            return Err(wrong(call, &why));
        }
        let made = object(call.interpreter, call.mem, r);
        platform::made(call, made.as_object().expect("just made"))
    }),
    does("append", |call| adds(call, false)),
    does("set", |call| adds(call, true)),
    does("delete", |call| {
        let (r, name) = (this(call), name_of(call)?);
        if call.mem.get(r).guard() == Guard::Immutable {
            return Err(wrong(call, "Headers are immutable"));
        }
        let name = Value::name(call.interpreter.store.name(&name).0);
        Headers::remove(call.mem, r, name, 0);
        Ok(Value::UNDEFINED)
    }),
    steps("get", 1, |s| {
        let r = of(s.mem, s.this_node());
        let name = text::whole(s.interpreter.store, s.mem, s.given(0)).to_string();
        if !is_token(&name) {
            return next_type_error(s, "Invalid name");
        }
        let found = need!(Headers::read(s, r, &name.to_ascii_lowercase(), 1));
        Next::Return(found.unwrap_or(Value::NULL))
    }),
    does("has", |call| {
        let (r, name) = (this(call), name_of(call)?);
        let name = Value::name(call.interpreter.store.name(&name).0);
        let has = !Headers::of_name(call.mem, r, name).is_empty();
        Ok(Value::boolean(has))
    }),
    does("getSetCookie", |call| {
        let r = this(call);
        let name = Value::name(call.interpreter.store.name("set-cookie").0);
        let all = Headers::of_name(call.mem, r, name).into_iter();
        let all: Vec<Value> = all.map(|of| of.1).collect();
        let all = List::default().extend(call.mem, all);
        Ok(call.interpreter.array(call.mem, all))
    }),
];

/// For the iterators of a Headers: the pair with a number, of what the list is now.
pub fn pair_at(store: &Store, mem: &mut Mem, headers: Ref<Object>, i: u32) -> Option<[Value; 2]> {
    let r = of(mem, headers);
    Headers::sorted(store, mem, r).get(i as usize).copied()
}
