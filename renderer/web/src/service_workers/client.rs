//! Service Workers §4.2 Client and §4.3 Clients: the documents and workers of the storage key, of which who runs the page says what they are as somebody
//! asks. A window opens or has the focus behind a click on a notification alone, which only a path has (`made`), with the words of Chrome
//! (service_worker_clients.cc and service_worker_window_client.cc, 159.0.8154.112).

use super::acts::{self, Act};
use super::does::{Client, KINDS};
use super::scope;
use crate::address;
use crate::channel::{self, Kind};
use crate::given::Given;
use crate::member::{Built, does, steps};
use crate::platform;
use crate::request::{self, How, Request, Use};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::object::{Object, ObjectValue, Row};
use renderer_js::store::Store;
use renderer_js::text;

/// The cells of one: its name, its address, the place of its kind in `KINDS`, and what of `Client` is true.
const ID: u32 = 0;
const ADDRESS: u32 = 1;
const KIND: u32 = 2;
const NESTED: u32 = 3;
const HIDDEN: u32 = 4;
const FOCUSED: u32 = 5;

pub fn row_of(mem: &mut Mem, of: &Client) -> Value {
    let [id, address] = [&of.id, &of.address].map(|of| text::of_str(mem, of));
    let kind = Value::int(of.kind.into());
    let is = [of.is_nested, of.is_hidden, of.is_focused].map(Value::boolean);
    let cells = [id, address, kind].into_iter().chain(is);
    let cells = List::default().extend(mem, cells);
    Row::value(Row::of(mem, cells))
}

fn cell(mem: &Mem, row: Value, i: u32) -> Value {
    let cells = &mem.get(Row::at(row)).cells;
    cells.get(mem, i).expect("each part of a client")
}

pub fn of_row(store: &Store, mem: &Mem, row: Value) -> Client {
    let text = |i| text::whole(store, mem, cell(mem, row, i)).to_string();
    let is = |i| cell(mem, row, i) == Value::TRUE;
    Client {
        id: text(ID),
        address: text(ADDRESS),
        kind: kind(mem, row),
        is_nested: is(NESTED),
        is_hidden: is(HIDDEN),
        is_focused: is(FOCUSED),
    }
}

fn kind(mem: &Mem, row: Value) -> u8 {
    let kind = cell(mem, row, KIND).as_int();
    kind.expect("a place in the list") as u8
}

/// The object of one, which is another each time.
pub fn of(interpreter: &mut Interpreter<'_>, mem: &mut Mem, of: &Client) -> Value {
    let row = row_of(mem, of);
    let home = match of.kind {
        0 => Home::WindowClient,
        _ => Home::Client,
    };
    Value::object(platform::make(interpreter, mem, home, row))
}

/// The name, by what is behind the object.
pub fn id_of(mem: &Mem, state: Value) -> Value {
    cell(mem, state, ID)
}

fn own(call: &Call<'_, '_>, i: u32) -> Value {
    let this: Ref<Object> = call.this_node();
    cell(call.mem, platform::state(call.mem, this), i)
}

fn word(call: &Call<'_, '_>, of: &str) -> Result<Value, Stop> {
    Ok(Value::name(call.interpreter.store.name(of).0))
}

pub const CLIENT: &[Built] = &[
    does("url", |call| Ok(own(call, ADDRESS))),
    does("id", |call| Ok(own(call, ID))),
    does("type", |call| {
        let kind = own(call, KIND).as_int().expect("a place in the list");
        word(call, KINDS[kind as usize])
    }),
    does("frameType", |call| {
        let is_window = own(call, KIND) == Value::int(0);
        word(
            call,
            match (is_window, own(call, NESTED) == Value::TRUE) {
                (false, _) => "none",
                (true, false) => "top-level",
                (true, true) => "nested",
            },
        )
    }),
    steps("postMessage", 1, |s| channel::post(s, Kind::Client)),
];

pub const WINDOW: &[Built] = &[
    does("visibilityState", |call| {
        let is_hidden = own(call, HIDDEN) == Value::TRUE;
        word(call, if is_hidden { "hidden" } else { "visible" })
    }),
    does("focused", |call| Ok(own(call, FOCUSED))),
    does("focus", |call| {
        if scope::interacts(call.interpreter, call.mem) {
            let promise = call.interpreter.new_promise(call.mem);
            acts::settles(call.interpreter, call.mem, promise, call.this, false);
            return Ok(promise);
        }
        let why = "Not allowed to focus a window.";
        Ok(super::rejected(call, "InvalidAccessError", why))
    }),
    does("navigate", |call| {
        let given = call.given(0);
        let given = text::whole(call.interpreter.store, call.mem, given).to_string();
        let written = call.given(0);
        let address = super::resolved(call, written).filter(|of| !of.starts_with("about:"));
        let Some(address) = address else {
            let why = format!("'{given}' is not a valid URL.");
            return Ok(super::rejected(call, "", &why));
        };
        if address.starts_with("file:") {
            let why = format!("'{address}' cannot navigate.");
            return Ok(super::rejected(call, "", &why));
        }
        let given = [own(call, ID), text::of_str(call.mem, &address)];
        Ok(acts::does(
            call.interpreter,
            call.mem,
            Act::Navigates,
            &given,
        ))
    }),
];

/// §4.3.3 openWindow(): the navigation of a window that no path has, so the promise has null as for one of another origin.
fn opens(interpreter: &mut Interpreter<'_>, mem: &mut Mem, to: Value) {
    let how = How {
        mode: How::NAVIGATE,
        credentials: How::INCLUDE,
        redirect: How::MANUAL,
        ..How::FETCH
    };
    let r = Request::new(interpreter, mem, to, how);
    mem.edit(r).set_purpose(Use::Window);
    request::send(interpreter, mem, r, false);
}

pub const CLIENTS: &[Built] = &[
    does("get", |call| {
        let id = call.given(0);
        // One of ours has 36 characters.
        if text::len(call.interpreter.store, call.mem, id) > 36 {
            let promise = call.interpreter.new_promise(call.mem);
            acts::settles(call.interpreter, call.mem, promise, Value::UNDEFINED, false);
            return Ok(promise);
        }
        Ok(acts::does(call.interpreter, call.mem, Act::Names, &[id]))
    }),
    does("matchAll", |call| {
        let [is_of_all, kind] = [0, 1].map(|i| call.given_field(0, i));
        let kind = text::whole(call.interpreter.store, call.mem, kind).to_string();
        let kind = KINDS.iter().position(|of| *of == kind);
        let kind = Value::int(kind.map_or(-1, |kind| kind as i32));
        let given = [kind, is_of_all];
        Ok(acts::does(call.interpreter, call.mem, Act::Matches, &given))
    }),
    does("claim", |call| {
        Ok(acts::does(call.interpreter, call.mem, Act::Claims, &[]))
    }),
    does("openWindow", |call| {
        let given = call.given(0);
        let Some(address) = super::resolved(call, given) else {
            let given = text::whole(call.interpreter.store, call.mem, given);
            let why = format!("'{given}' is not a valid URL.");
            return Ok(super::rejected(call, "", &why));
        };
        if ["file:", "view-source:"]
            .iter()
            .any(|of| address.starts_with(of))
        {
            let why = format!("'{address}' cannot be opened.");
            return Ok(super::rejected(call, "", &why));
        }
        if scope::interacts(call.interpreter, call.mem) {
            let to = address::written(call.interpreter, call.mem, &address, given);
            opens(call.interpreter, call.mem, to);
            let promise = call.interpreter.new_promise(call.mem);
            acts::settles(call.interpreter, call.mem, promise, Value::NULL, false);
            return Ok(promise);
        }
        let why = "Not allowed to open a window.";
        Ok(super::rejected(call, "InvalidAccessError", why))
    }),
];
