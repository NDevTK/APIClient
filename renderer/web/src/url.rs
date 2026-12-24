//! URL §6.1 URL class.

use crate::member::{self, Act, Built, NEW, does, web};
use crate::platform;
use crate::search_params;
use crate::url_record::{self, Address, Part, Written};
use renderer_content::store::Name;
use renderer_heap::{Mem, Ref, Value, record};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, C, D, Next, OWN, Step};
use renderer_js::measure::{self, Negative};
use renderer_js::need;
use renderer_js::object::{Object, ObjectValue, tag};
use renderer_js::pattern;
use renderer_js::store::Store;
use renderer_js::text;
use renderer_js::unknown::{self, Question};
use url::{Front, Url};

record! {
    /// What a URL object keeps.
    pub struct Of = 71 {
        gap: u16,
        more: u32,
        address: Ref<Address>,
        /// Its URLSearchParams, or a hole before it is asked for.
        params: Value,
    }
}

fn of(mem: &Mem, r: Ref<Object>) -> Ref<Of> {
    let state = platform::state(mem, r).as_handle::<{ tag::STATE }, _>();
    state.expect("a URL has its state")
}

fn this(call: &Call<'_, '_>) -> Ref<Object> {
    let this = call.this.as_object();
    this.expect("`this` is checked before an algorithm runs")
}

fn address(call: &Call<'_, '_>) -> Ref<Address> {
    call.mem.get(of(call.mem, this(call))).address
}

/// Gives the URL whose query changed for its list the new one with its mark, a text or an unknown.
pub fn take_query(mem: &mut Mem, url: Value, query: Value) {
    let of = of(mem, url.as_object().expect("a URL"));
    let address = mem.get(of).address;
    url_record::put(mem, address, Written::Query, query);
}

const fn both(name: &'static str, get: Act, set: fn(&mut Step<'_, '_>) -> Next) -> Built {
    Built {
        name,
        does: get,
        sets: Some(Act::Steps(3, set)),
    }
}

/// An attribute of what stands before the path, which is always known.
const fn front(
    name: &'static str,
    get: fn(&mut Call<'_, '_>) -> Result<Value, Stop>,
    set: fn(&mut Step<'_, '_>) -> Next,
) -> Built {
    both(name, Act::Now(get), set)
}

macro_rules! of_front {
    ($name:literal, $read:expr, $write:ident) => {
        front(
            $name,
            |call| {
                let read: fn(Front<'_>) -> String = $read;
                let text = url_record::front(call.store(), call.mem, address(call), read);
                Ok(text::of_str(call.mem, &text))
            },
            |s| write_front(s, Url::$write),
        )
    };
}

pub const URL: &[Built] = &[
    Built {
        name: NEW,
        does: Act::Steps(1, new),
        sets: None,
    },
    Built {
        name: "parse",
        does: Act::Steps(1, parse),
        sets: None,
    },
    Built {
        name: "canParse",
        does: Act::Steps(1, can_parse),
        sets: None,
    },
    both("href", Act::Steps(0, href), set_href),
    does("origin", |call| {
        let url = url_record::url(call.store(), call.mem, address(call));
        Ok(text::of_str(call.mem, &url.origin().to_string()))
    }),
    of_front!("protocol", |front| front.protocol().into(), set_protocol),
    of_front!("username", |front| front.username().into(), set_username),
    of_front!("password", |front| front.password().into(), set_password),
    of_front!("host", |front| front.host().into(), set_host),
    of_front!("hostname", |front| front.host_name().into(), set_hostname),
    of_front!(
        "port",
        |front| { front.port().map_or(String::new(), |port| port.to_string()) },
        set_port
    ),
    both("pathname", Act::Steps(0, pathname), set_pathname),
    both("search", Act::Steps(1, search), set_search),
    does("searchParams", |call| {
        let (object, of) = (this(call), of(call.mem, this(call)));
        if call.mem.get(of).params == Value::HOLE {
            let query = url_record::query(call.mem, address(call));
            let params = search_params::of_query(call, query, Value::object(object));
            call.mem.edit(of).params = params;
        }
        Ok(call.mem.get(of).params)
    }),
    both("hash", Act::Steps(1, hash), set_hash),
    Built {
        name: "toJSON",
        does: Act::Steps(0, href),
        sets: None,
    },
];

/// Parses the first two arguments; the result is `url_record::parse`'s, in the cell.
fn parses(s: &mut Step<'_, '_>, into: usize) -> Next {
    let given = s.mem.get(s.row(C)).cells;
    let argument = |i| given.get(s.mem, i).unwrap_or(Value::HOLE);
    let given = [argument(0), argument(1)];
    s.run(web(s.interpreter.store).parse_address, given, into, 1)
}

/// A URL object of the address.
pub fn holder(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    address: Ref<Address>,
) -> Ref<Object> {
    let (r, new) = mem.make::<Of>(0);
    (new.address, new.params) = (address, Value::HOLE);
    let state = Value::handle::<{ tag::STATE }, _>(r);
    platform::make(interpreter, mem, Home::URL, state)
}

/// The object of a new address, whose prototype is that of new.target if the member is the constructor.
fn made(s: &mut Step<'_, '_>, address: Value) -> Next {
    let address = url_record::at(address).expect("an address");
    let r = holder(s.interpreter, s.mem, address);
    let mut call = Call {
        interpreter: s.interpreter,
        mem: s.mem,
        this: s.frame[B],
        arguments: &[],
        new_target: s.frame[D],
        callee: s.frame[A].as_object().expect("the member"),
        with: Value::HOLE,
    };
    if call.new_target == Value::UNDEFINED {
        return Next::Return(Value::object(r));
    }
    match platform::made(&mut call, r) {
        Ok(v) => Next::Return(v),
        Err(stop) => member::next(stop),
    }
}

fn new(s: &mut Step<'_, '_>) -> Next {
    if s.stage() == 0 {
        return parses(s, OWN);
    }
    match s.at(OWN) {
        Value::NULL => s.type_error("Failed to construct 'URL': Invalid base URL"),
        Value::UNDEFINED => s.type_error("Failed to construct 'URL': Invalid URL"),
        address => made(s, address),
    }
}

fn parse(s: &mut Step<'_, '_>) -> Next {
    if s.stage() == 0 {
        return parses(s, OWN);
    }
    match s.at(OWN) {
        Value::NULL | Value::UNDEFINED => Next::Return(Value::NULL),
        address => made(s, address),
    }
}

fn can_parse(s: &mut Step<'_, '_>) -> Next {
    if s.stage() == 0 {
        return parses(s, OWN);
    }
    s.return_boolean(!matches!(s.at(OWN), Value::NULL | Value::UNDEFINED))
}

fn this_of(s: &Step<'_, '_>) -> Ref<Of> {
    of(s.mem, s.object(B))
}

pub fn address_of(s: &Step<'_, '_>) -> Ref<Address> {
    s.mem.get(this_of(s)).address
}

/// The value that an attribute is set to.
fn value(s: &mut Step<'_, '_>) -> Value {
    let given = s.mem.get(s.row(C)).cells;
    let v = given.get(s.mem, 0).expect("a setter has a value");
    unknown::whole(s.interpreter.store, s.mem, v)
}

pub fn href(s: &mut Step<'_, '_>) -> Next {
    let address = address_of(s);
    Next::Return(need!(url_record::href(s, address)))
}

fn set_href(s: &mut Step<'_, '_>) -> Next {
    if s.stage() == 0 {
        return parses(s, OWN);
    }
    let Some(address) = url_record::at(s.at(OWN)) else {
        return s.type_error("Failed to set the 'href' property on 'URL': Invalid URL");
    };
    let of = this_of(s);
    s.mem.edit(of).address = address;
    renew(s.interpreter.store, s.mem, of);
    Next::Return(Value::UNDEFINED)
}

/// Gives the list of the query, if somebody has it, what it is now.
fn renew(store: &Store, mem: &mut Mem, of: Ref<Of>) {
    let (params, address) = (mem.get(of).params, mem.get(of).address);
    if let Some(params) = params.as_object() {
        let query = url_record::query(mem, address);
        search_params::renew(store, mem, params, query);
    }
}

pub fn write_front(s: &mut Step<'_, '_>, set: fn(&mut Url, &str)) -> Next {
    let (store, v) = (s.interpreter.store, value(s));
    if !url_record::is_known(s.mem, v) {
        return Next::Gap("an unknown as the scheme, the authority or the port of an address");
    }
    let address = address_of(s);
    let mut url = url_record::url(store, s.mem, address);
    set(&mut url, &url_record::string(store, s.mem, v));
    url_record::write(s.mem, address, &url, Written::Front);
    // Chrome 159 has `mailto:a` with another scheme become `https://a/`.
    if url_record::has_opaque_path(s.mem, address) && !url.has_opaque_path() {
        url_record::write(s.mem, address, &url, Written::Path);
    }
    Next::Return(Value::UNDEFINED)
}

pub fn set_pathname(s: &mut Step<'_, '_>) -> Next {
    let store = s.interpreter.store;
    let address = address_of(s);
    if url_record::has_opaque_path(s.mem, address) {
        return Next::Return(Value::UNDEFINED);
    }
    if s.stage() == 0 {
        let v = value(s);
        s.set(OWN, v);
        if !url_record::is_known(s.mem, v) {
            return s.to(1);
        }
        let mut url = url_record::url(store, s.mem, address);
        url.set_pathname(&url_record::string(store, s.mem, v));
        url_record::write(s.mem, address, &url, Written::Path);
        return Next::Return(Value::UNDEFINED);
    }
    let v = s.at(OWN);
    let begins = Question::Match(pattern::ready(store, "^\\/", ""), v, 0);
    let begins = need!(url_record::answer(s, begins));
    let example = url_record::string(store, s.mem, v);
    let stays = pattern::ready(store, &url_record::path_stays(), "");
    let path = match need!(url_record::answer(s, Question::Match(stays, v, 0))) {
        true if begins => v,
        true => {
            let (slash, v) = (
                Value::name(store.name("/").0),
                url_record::text_of(store, s.mem, v),
            );
            let path = need!(s.join(slash, v));
            unknown::whole(store, s.mem, path)
        }
        false => {
            let mut url = url_record::url(store, s.mem, address);
            url.set_pathname(&example);
            url_record::remade(s.mem, &[v], url.path())
        }
    };
    url_record::put(s.mem, address, Written::Path, path);
    Next::Return(Value::UNDEFINED)
}

/// The query or the fragment with its mark, or an empty text where nothing is behind that.
fn marked(s: &mut Step<'_, '_>, mark: &str, part: Value) -> Next {
    let equal = renderer_content::code::Compare::StrictEqual;
    let mark = Value::name(s.interpreter.store.name(mark).0);
    match need!(url_record::answer(s, Question::Compare(equal, part, mark))) {
        true => Next::Return(Value::name(Name::EMPTY.0)),
        false => Next::Return(part),
    }
}

pub fn pathname(s: &mut Step<'_, '_>) -> Next {
    Next::Return(url_record::path(s.mem, address_of(s)))
}

pub fn search(s: &mut Step<'_, '_>) -> Next {
    let query = url_record::query(s.mem, address_of(s));
    marked(s, "?", query)
}

pub fn hash(s: &mut Step<'_, '_>) -> Next {
    let fragment = url_record::fragment(s.mem, address_of(s));
    marked(s, "#", fragment)
}

pub fn set_search(s: &mut Step<'_, '_>) -> Next {
    let next = set_marked(s, "?", Part::Query, Written::Query, |url, v| {
        url.set_search(v)
    });
    if matches!(next, Next::Return(_)) {
        renew(s.interpreter.store, s.mem, this_of(s));
    }
    next
}

pub fn set_hash(s: &mut Step<'_, '_>) -> Next {
    set_marked(s, "#", Part::Fragment, Written::Fragment, |url, v| {
        url.set_hash(v);
    })
}

/// Sets the query or the fragment to a value that may begin with its mark.
fn set_marked(
    s: &mut Step<'_, '_>,
    mark: &str,
    part: Part,
    written: Written,
    set: fn(&mut Url, &str),
) -> Next {
    const PLACE: usize = OWN + 1;
    let (store, address) = (s.interpreter.store, address_of(s));
    match s.stage() {
        0 => {
            let v = value(s);
            s.set(OWN, v);
            if !url_record::is_known(s.mem, v) {
                return s.to(1);
            }
            let mut url = url_record::url(store, s.mem, address);
            set(&mut url, &url_record::string(store, s.mem, v));
            url_record::write(s.mem, address, &url, written);
            Next::Return(Value::UNDEFINED)
        }
        1 => {
            let v = s.at(OWN);
            let begins = pattern::ready(store, &format!("^\\{mark}"), "");
            let mut v = v;
            if need!(url_record::answer(s, Question::Match(begins, v, 0))) {
                let places = [Value::int(1), Value::double(f64::INFINITY)];
                v = measure::cut(store, s.mem, v, places, Negative::FromEnd);
            }
            s.give(PLACE, v, 2)
        }
        2 => {
            let v = s.at(PLACE);
            let empty = Value::name(Name::EMPTY.0);
            let equal = renderer_content::code::Compare::StrictEqual;
            if need!(url_record::answer(s, Question::Compare(equal, v, empty))) {
                url_record::put(s.mem, address, written, empty);
                return Next::Return(Value::UNDEFINED);
            }
            let (machine, given) = url_record::encodes(store, v, part);
            s.run(machine, given, OWN, 3)
        }
        _ => {
            let v = s.at(OWN);
            let v = url_record::text_of(store, s.mem, v);
            let v = need!(s.join(Value::name(store.name(mark).0), v));
            let v = unknown::whole(store, s.mem, v);
            url_record::put(s.mem, address, written, v);
            Next::Return(Value::UNDEFINED)
        }
    }
}
