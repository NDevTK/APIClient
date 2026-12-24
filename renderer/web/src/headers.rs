//! Fetch §5.1 Headers class, and §2.2.2 Headers, which it stands for.

use crate::given::{Given, GivenText};
use crate::member::{Built, NEW, does, steps};
use crate::platform;
use renderer_heap::{List, Mem, Ref, Value, record};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{Next, OWN, Step};
use renderer_js::object::{Object, ObjectValue, Row, tag};
use renderer_js::operate;
use renderer_js::realm::Intrinsic;
use renderer_js::store::Store;
use renderer_js::text;

record! {
    /// A header list and its guard.
    pub struct Headers = 55 {
        /// The number of a `Guard`.
        guard: u16,
        gap: u32,
        /// Names, in small letters, and values by turns.
        pub list: List,
    }
}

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
    let is_one = |b: u8| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b);
    !name.is_empty() && name.bytes().all(is_one)
}

/// "Forbidden request-header": script cannot set it, and nothing says so.
fn is_forbidden(name: &str, value: &str) -> bool {
    const NAMES: [&str; 20] = [
        "accept-charset",
        "accept-encoding",
        "access-control-request-headers",
        "access-control-request-method",
        "connection",
        "content-length",
        "cookie",
        "cookie2",
        "date",
        "dnt",
        "expect",
        "host",
        "keep-alive",
        "origin",
        "referer",
        "set-cookie",
        "te",
        "trailer",
        "transfer-encoding",
        "upgrade",
    ];
    const METHODS: [&str; 3] = [
        "x-http-method",
        "x-http-method-override",
        "x-method-override",
    ];
    let forbids = |method: &str| {
        let method = method.trim().to_ascii_uppercase();
        matches!(&method[..], "CONNECT" | "TRACE" | "TRACK")
    };
    NAMES.contains(&name)
        || name == "via"
        || name.starts_with("proxy-")
        || name.starts_with("sec-")
        || METHODS.contains(&name) && value.split(',').any(forbids)
}

/// "No-CORS-safelisted request-header", as far as a request without CORS may carry it.
fn is_simple(name: &str, value: &str) -> bool {
    let is_short = value.len() <= 128;
    let essence = || {
        value
            .split(';')
            .next()
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase()
    };
    is_short
        && match name {
            "accept" | "accept-language" | "content-language" => true,
            "content-type" => matches!(
                &essence()[..],
                "application/x-www-form-urlencoded" | "multipart/form-data" | "text/plain"
            ),
            _ => false,
        }
}

impl Headers {
    pub fn new(mem: &mut Mem, guard: Guard, list: List) -> Ref<Headers> {
        let (r, new) = mem.make::<Headers>(0);
        (new.guard, new.list) = (guard as u16, list);
        r
    }

    fn guard(&self) -> Guard {
        GUARDS[usize::from(self.guard)]
    }

    /// The headers as they are sent: names and values.
    pub fn all(store: &Store, mem: &Mem, r: Ref<Headers>) -> Vec<(String, String)> {
        let list = mem.get(r).list;
        let at = |i| {
            let v = list.get(mem, i).expect("a name and its value");
            text::whole(store, mem, v).to_string()
        };
        let pairs = (0..list.len()).step_by(2);
        pairs.map(|i| (at(i), at(i + 1))).collect()
    }

    /// The values of a name, where they stand.
    fn of_name(mem: &Mem, r: Ref<Headers>, name: Value) -> Vec<(u32, Value)> {
        let list = mem.get(r).list;
        (0..list.len())
            .step_by(2)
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
        if worth.contains(['\0', '\r', '\n']) {
            return Err("Invalid value".to_owned());
        }
        let name = said.to_ascii_lowercase();
        let named = Value::name(store.name(&name).0);
        match mem.get(r).guard() {
            Guard::Immutable => return Err("Headers are immutable".to_owned()),
            Guard::Request if is_forbidden(&name, &worth) => return Ok(()),
            Guard::RequestNoCors => {
                let together = match Headers::get(store, mem, r, &name).filter(|_| !sets) {
                    Some(old) => format!("{}, {worth}", text::whole(store, mem, old)),
                    None => worth,
                };
                if !is_simple(&name, &together) {
                    return Ok(());
                }
            }
            Guard::Response if matches!(&name[..], "set-cookie" | "set-cookie2") => return Ok(()),
            _ => {}
        }
        if sets {
            let old = Headers::of_name(mem, r, named);
            if let Some((first, _)) = old.first() {
                mem.get(r).list.set(mem, first + 1, value);
                Headers::remove(mem, r, named, 1);
                return Ok(());
            }
        }
        let list = mem.get(r).list.extend(mem, [named, value]);
        mem.edit(r).list = list;
        Ok(())
    }

    /// Takes out the headers of the name but the first `keeps`.
    fn remove(mem: &mut Mem, r: Ref<Headers>, name: Value, keeps: usize) {
        let gone: Vec<u32> = Headers::of_name(mem, r, name)
            .iter()
            .map(|of| of.0)
            .collect();
        let list = mem.get(r).list;
        let stays = (0..list.len()).filter(|i| !gone.iter().skip(keeps).any(|at| at / 2 == i / 2));
        let kept: Vec<Value> = stays.filter_map(|i| list.get(mem, i)).collect();
        let list = List::default().extend(mem, kept);
        mem.edit(r).list = list;
    }

    /// Another list of the same headers and the same guard.
    pub fn copy(mem: &mut Mem, r: Ref<Headers>) -> Ref<Headers> {
        let (guard, list) = (mem.get(r).guard(), mem.get(r).list);
        let all: Vec<Value> = (0..list.len()).filter_map(|i| list.get(mem, i)).collect();
        let list = List::default().extend(mem, all);
        Headers::new(mem, guard, list)
    }

    /// Adds the headers of another list, but for those that the guard refuses.
    pub fn take(store: &Store, mem: &mut Mem, r: Ref<Headers>, from: Ref<Headers>) {
        let list = mem.get(from).list;
        for i in (0..list.len()).step_by(2) {
            let of = |i| list.get(mem, i).expect("a name and its value");
            let (name, value) = (of(i), of(i + 1));
            let added = Headers::add(store, mem, r, name, value, false);
            debug_assert!(added.is_ok(), "a header of a list is one");
        }
    }

    /// §5.1 "fill" with what a HeadersInit was converted to: a `Row` of `Row`s of two, or one of names and values by turns.
    pub fn fill(store: &Store, mem: &mut Mem, r: Ref<Headers>, with: Value) -> Result<(), Refused> {
        let given = mem.get(Row::at(with)).cells;
        let given: Vec<Value> = (0..given.len()).filter_map(|i| given.get(mem, i)).collect();
        let is_pair = |v: &Value| v.as_handle::<{ tag::STATE }, Row>().is_some();
        if given.first().is_some_and(is_pair) {
            for pair in given {
                let pair = mem.get(Row::at(pair)).cells;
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

    /// §2.2.2 "sort and combine": the names in their order, `set-cookie` as often as it stands.
    fn sorted(store: &Store, mem: &mut Mem, r: Ref<Headers>) -> Vec<[Value; 2]> {
        let list = mem.get(r).list;
        let names = (0..list.len()).step_by(2).filter_map(|i| list.get(mem, i));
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
    does("get", |call| {
        let (r, name) = (this(call), name_of(call)?);
        let found = Headers::get(call.interpreter.store, call.mem, r, &name);
        Ok(found.unwrap_or(Value::NULL))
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

/// Web IDL §3.7.9 Iterable declarations, of names with their values.
///
/// Residual: an iterator is an array's over what the list was when it was asked for. One of its own class, which looks at the list
/// again at each step, comes with the other pair iterators, FormData's and URLSearchParams'; until then a header that is added
/// while a page iterates is not met.
pub const ITERATES: &[Built] = &[
    steps("entries", 1, |s| {
        iterates(s, |s, pair| {
            let pair = List::default().extend(s.mem, pair);
            s.interpreter.array(s.mem, pair)
        })
    }),
    steps("keys", 1, |s| iterates(s, |_, pair| pair[0])),
    steps("values", 1, |s| iterates(s, |_, pair| pair[1])),
    steps("forEach", 1, |s| {
        let r = of(s.mem, s.this_node());
        if s.stage() == 0 {
            let callback = s.given(0);
            if !operate::is_callable(s.mem, callback) {
                return s.type_error(
                    "Failed to execute 'forEach' on 'Headers': parameter 1 is not of type 'Function'.",
                );
            }
            s.set(OWN, Value::int(0));
            return s.to(1);
        }
        let at = s.at(OWN).as_int().expect("a count");
        let all = Headers::sorted(s.interpreter.store, s.mem, r);
        let Some([name, value]) = all.get(at as usize).copied() else {
            return Next::Return(Value::UNDEFINED);
        };
        s.set(OWN, Value::int(at + 1));
        let (this, callback) = (Value::object(s.this_node()), s.given(0));
        let on = match s.given(1) {
            Value::HOLE => Value::UNDEFINED,
            on => on,
        };
        s.call(
            callback,
            on,
            &[value, name, this],
            renderer_js::machine::cell::INTO as usize,
            1,
        )
    }),
];

/// The iterator over an array of what `gives` makes of each pair.
fn iterates(s: &mut Step<'_, '_>, gives: fn(&mut Step<'_, '_>, [Value; 2]) -> Value) -> Next {
    if s.stage() == 1 {
        return Next::Return(s.at(OWN));
    }
    let r = of(s.mem, s.this_node());
    let all = Headers::sorted(s.interpreter.store, s.mem, r);
    let all: Vec<Value> = all.into_iter().map(|pair| gives(s, pair)).collect();
    let all = List::default().extend(s.mem, all);
    let array = s.interpreter.array(s.mem, all);
    let values = s.interpreter.intrinsic(s.mem, Intrinsic::ArrayValues);
    s.call(Value::object(values), array, &[], OWN, 1)
}
