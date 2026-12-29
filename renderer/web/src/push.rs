//! Push API §7 to §9: `registration.pushManager`, what a registration is subscribed to, and what a service worker hears by it, with the texts of Chrome 159.
//!
//! No push service has this browser as its client, so who has the page before them is told so once they allow notifications, as Chrome tells where it has
//! none. Where nobody has, a site that has or gets a subscription is a path, on which the address and the keys of that are sources.
//!
//! Residual. Not covered: where the bytes of `getKey()` come from, which are those of the example alone, as with every buffer (`body`). The next diff
//! builds: a source of bytes. Absence shows as: a page that sends its keys as it made a text of them, whose record has them for its own.

use crate::given::Given;
use crate::member::{Built, NEW, does, steps, web};
use crate::notification;
use crate::service_workers::{self, registered_at};
use crate::url_record::{self, answer};
use crate::{base64, blob, body, browser, encoding, event, exception, platform, worker};
use renderer_content::code::Compare;
use renderer_heap::{List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{Machine, Next, OWN, Step};
use renderer_js::object::{Object, ObjectValue, Row};
use renderer_js::realm::Intrinsic;
use renderer_js::store::{Name, Store};
use renderer_js::unknown::Question;
use renderer_js::{need, text};

/// The sources of a path: whether the site has a subscription from before, and what stands in one.
pub const HAS: &str = "whether there is a push subscription";
pub const PARTS: [&str; 3] = [
    "address of the push subscription",
    "p256dh key of the push subscription",
    "auth secret of the push subscription",
];

/// What stands there while the page asks for nothing else: the generator of P-256 as the key, and a secret of 16 bytes.
const EXAMPLES: [&str; 3] = [
    "https://fcm.googleapis.com/fcm/send/example",
    "BGsX0fLhLEJH-Lzm5WOkQPJ3A32BLeszoPShOUXYmMKWT-NC4v4af5uO5-tKfA-eFivOM1drMV7Oy7ZAaDe_UfU",
    "AAECAwQFBgcICQoLDA0ODw",
];

/// The names of these and what they are.
pub fn parts() -> impl Iterator<Item = (&'static str, &'static str)> {
    PARTS.into_iter().zip(EXAMPLES)
}

/// The cells of a subscription: its parts, and the options: `userVisibleOnly`, and the bytes of `applicationServerKey` as a text or null.
const ONLY_VISIBLE: u32 = 3;
const KEY: u32 = 4;

fn cell(mem: &Mem, row: Value, i: u32) -> Value {
    let cells = &mem.get(Row::at(row)).cells;
    cells.get(mem, i).expect("each part of a subscription")
}

fn own(call: &Call<'_, '_>, i: u32) -> Value {
    cell(call.mem, platform::state(call.mem, call.this_node()), i)
}

/// §7 "application server key": an uncompressed point of P-256, or as Chrome has it a number of its older service.
fn is_key(bytes: &[u8]) -> bool {
    let is_number = !bytes.is_empty() && bytes.iter().all(u8::is_ascii_digit);
    bytes.len() == 65 && bytes[0] == 4 || is_number && bytes.len() < 255
}

/// The bytes of a member `applicationServerKey` as a text, null for none, or the exception.
fn key_of(s: &mut Step<'_, '_>, given: Value) -> Result<Value, (&'static str, &'static str)> {
    if given == Value::NULL {
        return Ok(given);
    }
    let store = s.interpreter.store;
    let key = match text::is_text(given) {
        false => encoding::units_of(store, s.mem, given),
        true => {
            let units = Vec::from_iter(text::whole(store, s.mem, given).units());
            let is_padded = units.contains(&u16::from(b'='));
            let bytes = base64::of_url(units.into_iter()).filter(|_| !is_padded);
            let bytes = bytes.ok_or((
                "InvalidCharacterError",
                "The provided applicationServerKey is not encoded as base64url without padding.",
            ))?;
            text::of_latin1(s.mem, &bytes)
        }
    };
    match is_key(&body::bytes(store, s.mem, key)) {
        true => Ok(key),
        false => Err((
            "InvalidAccessError",
            "The provided applicationServerKey is not valid.",
        )),
    }
}

/// Reads the sources of a subscription one after the other into the cell and the two behind it: the stages from `first` on to `then`, three of them.
fn reads(s: &mut Step<'_, '_>, into: usize, first: i32, then: i32) -> Next {
    let store = s.interpreter.store;
    let place = usize::try_from(s.stage() - first).expect("a stage of these");
    if place == PARTS.len() {
        return s.to(then);
    }
    let given = [PARTS[place], EXAMPLES[place]].map(|of| Value::name(store.name(of).0));
    s.run(Machine::ReadSource, given, into + place, s.stage() + 1)
}

/// The registration has a subscription of the parts in these cells.
fn is_subscribed(s: &mut Step<'_, '_>, parts: usize, options: [Value; 2]) -> Value {
    let cells = [0, 1, 2].map(|i| s.at(parts + i));
    let cells = List::default().extend(s.mem, cells.into_iter().chain(options));
    let row = Row::value(Row::of(s.mem, cells));
    let r = registered_at(platform::state(s.mem, s.this_node()));
    s.mem.edit(r).push = row;
    row
}

fn object_of(interpreter: &mut Interpreter<'_>, mem: &mut Mem, row: Value) -> Value {
    Value::object(platform::make(
        interpreter,
        mem,
        Home::PushSubscription,
        row,
    ))
}

/// The object of a subscription of these parts that no registration has any more.
pub fn made_up(interpreter: &mut Interpreter<'_>, mem: &mut Mem, parts: [Value; 3]) -> Value {
    let cells = parts.into_iter().chain([Value::TRUE, Value::NULL]);
    let cells = List::default().extend(mem, cells);
    let row = Row::value(Row::of(mem, cells));
    object_of(interpreter, mem, row)
}

fn gives(s: &mut Step<'_, '_>, what: Value) -> Next {
    let promise = s.interpreter.new_promise(s.mem);
    let given = [promise, what, Value::FALSE, promise];
    s.run_last(web(s.interpreter.store).settled, given)
}

/// §7.2 subscribe()
fn subscribes(s: &mut Step<'_, '_>) -> Next {
    const STATE: usize = OWN;
    const PARTS: usize = OWN + 1;
    const MAY: i32 = 1;
    const SAID: i32 = 3;
    const READS: i32 = 4;
    const HAS: i32 = 8;
    let of = registered_at(platform::state(s.mem, s.this_node()));
    let refused = |s: &mut Step<'_, '_>, name: &str, why: &str| {
        let why = format!("Registration failed - {why}");
        exception::next_whole(s, name, &why)
    };
    match s.stage() {
        0 => {
            if !service_workers::has_active(s.mem, of) {
                let why = "Subscription failed - no active Service Worker";
                return exception::next_whole(s, "AbortError", why);
            }
            let given = s.given_field(0, 0);
            match key_of(s, given) {
                Err((name, why)) => exception::next(s, name, why),
                Ok(Value::NULL) => {
                    let why = match is_worker(s) {
                        true => "gcm_sender_id not found in manifest",
                        false => "manifest empty or missing",
                    };
                    let why = format!("missing applicationServerKey, and {why}");
                    refused(s, "AbortError", &why)
                }
                Ok(_) => notification::reads_state(s, STATE, MAY),
            }
        }
        SAID => {
            let is_visible = s.given_field(0, 1) == Value::TRUE;
            if !is_visible || !need!(notification::is_allowed(s, STATE)) {
                return refused(s, "NotAllowedError", "permission denied");
            }
            if crate::member::thread(s.interpreter).has_person {
                return refused(s, "AbortError", "push service not available");
            }
            match s.mem.get(of).push {
                known if is_row(known) => {
                    let object = object_of(s.interpreter, s.mem, known);
                    gives(s, object)
                }
                _ => s.to(READS),
            }
        }
        HAS => {
            let given = s.given_field(0, 0);
            let key = key_of(s, given).expect("it was one before");
            let row = is_subscribed(s, PARTS, [Value::TRUE, key]);
            let object = object_of(s.interpreter, s.mem, row);
            gives(s, object)
        }
        READS.. => reads(s, PARTS, READS, HAS),
        // Nobody is asked for a worker.
        MAY if is_worker(s) => s.to(SAID),
        _ => notification::asks(s, STATE, MAY, SAID),
    }
}

fn is_worker(s: &Step<'_, '_>) -> bool {
    worker::of_realm(s.mem, s.interpreter.realm).is_some()
}

fn is_row(v: Value) -> bool {
    v != Value::HOLE && v != Value::NULL
}

/// §7.3 getSubscription()
fn finds(s: &mut Step<'_, '_>) -> Next {
    const GOT: usize = OWN;
    const ASKED: i32 = 1;
    const READS: i32 = 2;
    const HAS: i32 = 6;
    let store = s.interpreter.store;
    let of = registered_at(platform::state(s.mem, s.this_node()));
    match s.stage() {
        0 => match s.mem.get(of).push {
            Value::HOLE if !crate::member::thread(s.interpreter).has_person => {
                let given = [self::HAS, "false"].map(|of| Value::name(store.name(of).0));
                s.run(Machine::ReadSource, given, GOT, ASKED)
            }
            Value::HOLE | Value::NULL => gives(s, Value::NULL),
            known => {
                let object = object_of(s.interpreter, s.mem, known);
                gives(s, object)
            }
        },
        ASKED => {
            let yes = Value::name(store.name("true").0);
            let has = Question::Compare(Compare::StrictEqual, s.at(GOT), yes);
            match need!(answer(s, has)) {
                true => s.to(READS),
                false => {
                    s.mem.edit(of).push = Value::NULL;
                    gives(s, Value::NULL)
                }
            }
        }
        HAS => {
            let row = is_subscribed(s, GOT, [Value::TRUE, Value::NULL]);
            let object = object_of(s.interpreter, s.mem, row);
            gives(s, object)
        }
        _ => reads(s, GOT, READS, HAS),
    }
}

pub const MANAGER: &[Built] = &[
    does("supportedContentEncodings", |call| {
        let global = call.interpreter.intrinsic(call.mem, Intrinsic::Global);
        let key = platform::own_name(call.interpreter.store, "supportedContentEncodings");
        if let Some(kept) = call.interpreter.own_name(call.mem, global, key) {
            return Ok(kept.value);
        }
        let store = call.interpreter.store;
        let names = ["aes128gcm", "aesgcm"].map(|name| Value::name(store.name(name).0));
        let names = List::default().extend(call.mem, names);
        let list = call.interpreter.array(call.mem, names);
        let r = list.as_object().expect("an array");
        call.interpreter.restrict(call.mem, r, true);
        platform::keep(call.interpreter, call.mem, global, key, list);
        Ok(list)
    }),
    steps("subscribe", 4, subscribes),
    steps("getSubscription", 3, finds),
    steps("permissionState", 1, |s| {
        if s.given_field(0, 1) != Value::TRUE {
            let why = "Push subscriptions that don't enable userVisibleOnly are not supported.";
            return exception::next_whole(s, "NotSupportedError", why);
        }
        if s.stage() == 0 {
            return notification::reads_state(s, OWN, 1);
        }
        let state = match need!(notification::is_open(s, OWN)) {
            true => Value::name(s.interpreter.store.name("prompt").0),
            false => s.at(OWN),
        };
        gives(s, state)
    }),
];

pub const SUBSCRIPTION: &[Built] = &[
    does("endpoint", |call| Ok(own(call, 0))),
    does("expirationTime", |_| Ok(Value::NULL)),
    does("options", |call| {
        let state = platform::state(call.mem, call.this_node());
        let home = Home::PushSubscriptionOptions;
        let object = platform::same(call, "options", home)?;
        let r = object.as_object().expect("just made");
        platform::set(call.mem, r, home, state);
        Ok(object)
    }),
    does("getKey", |call| {
        let store = call.interpreter.store;
        let name = text::whole(store, call.mem, call.given(0)).to_string();
        let part = own(call, if name == "p256dh" { 1 } else { 2 });
        let part = text::whole(store, call.mem, part);
        // A path may have any text there.
        let bytes = base64::of_url(part.units()).unwrap_or_default();
        let bytes = text::of_latin1(call.mem, &bytes);
        let buffer = encoding::buffer_of_text(call.interpreter, call.mem, bytes);
        Ok(Value::object(buffer))
    }),
    steps("unsubscribe", 0, |s| {
        let state = platform::state(s.mem, s.this_node());
        let all = service_workers::subscribed(s.interpreter, s.mem);
        let of = all.into_iter().find(|r| s.mem.get(*r).push == state);
        if let Some(of) = of {
            s.mem.edit(of).push = Value::NULL;
        }
        gives(s, Value::boolean(of.is_some()))
    }),
    does("toJSON", |call| {
        let [endpoint, p256dh, auth] = [0, 1, 2].map(|i| own(call, i));
        let keys = [("p256dh", p256dh), ("auth", auth)];
        let keys = browser::object(call.interpreter, call.mem, keys);
        let all = [
            ("endpoint", endpoint),
            ("expirationTime", Value::NULL),
            ("keys", keys),
        ];
        Ok(browser::object(call.interpreter, call.mem, all))
    }),
];

pub const OPTIONS: &[Built] = &[
    does("userVisibleOnly", |call| Ok(own(call, ONLY_VISIBLE))),
    does("applicationServerKey", |call| {
        let this = call.this_node();
        let key = platform::own_name(call.interpreter.store, "applicationServerKey");
        if let Some(kept) = call.interpreter.own_name(call.mem, this, key) {
            return Ok(kept.value);
        }
        let made = match own(call, KEY) {
            Value::NULL => Value::NULL,
            bytes => {
                let buffer = encoding::buffer_of_text(call.interpreter, call.mem, bytes);
                Value::object(buffer)
            }
        };
        platform::keep(call.interpreter, call.mem, this, key, made);
        Ok(made)
    }),
];

/// §9.1 PushMessageData of these bytes, which stand as units of a text, or of the unknown that the text of a path's is.
pub fn data(interpreter: &mut Interpreter<'_>, mem: &mut Mem, bytes: Value) -> Value {
    let home = Home::PushMessageData;
    Value::object(platform::make(interpreter, mem, home, bytes))
}

fn bytes(call: &mut Call<'_, '_>) -> Value {
    let own = platform::state(call.mem, call.this_node());
    if url_record::is_known(call.mem, own) {
        return own;
    }
    let text = url_record::text_of(call.interpreter.store, call.mem, own);
    body::encoded(call.interpreter.store, call.mem, text)
}

fn text_of(store: &Store, mem: &mut Mem, r: Ref<Object>) -> Value {
    match platform::state(mem, r) {
        own if url_record::is_known(mem, own) => body::spelled(store, mem, own),
        own => own,
    }
}

pub const DATA: &[Built] = &[
    does("arrayBuffer", |call| {
        let of = bytes(call);
        let made = encoding::buffer_of_text(call.interpreter, call.mem, of);
        Ok(Value::object(made))
    }),
    does("bytes", |call| {
        let of = bytes(call);
        let made = encoding::array_of_text(call.interpreter, call.mem, of);
        Ok(Value::object(made))
    }),
    does("blob", |call| {
        let empty = Value::name(Name::EMPTY.0);
        let own = [bytes(call), empty, Value::HOLE];
        let made = blob::make(call.interpreter, call.mem, own, 0.0);
        Ok(Value::object(made))
    }),
    steps("json", 1, |s| match s.stage() {
        0 => {
            let text = text_of(s.interpreter.store, s.mem, s.this_node());
            s.catch_at(2);
            s.run(Machine::ReadJson, [text], OWN, 1)
        }
        1 => Next::Return(s.at(OWN)),
        _ => {
            let thrown = s.caught().as_object().expect("a SyntaxError");
            let name = s.interpreter.store.name("message");
            let said = s.interpreter.own_name(s.mem, thrown, name);
            let said = said.expect("it says why").value;
            let said = text::whole(s.interpreter.store, s.mem, said);
            let why = format!("Failed to execute 'json' on 'PushMessageData': {said}");
            let above = Intrinsic::SyntaxErrorPrototype;
            let error = s.interpreter.error(s.mem, above, &why);
            Next::Throw(error)
        }
    }),
    // Chrome 159 keeps a byte order mark here.
    does("text", |call| {
        Ok(text_of(call.interpreter.store, call.mem, call.this_node()))
    }),
];

/// §9.3 PushEvent
pub const EVENT: &[Built] = &[
    does(NEW, |call| -> Result<Value, Stop> {
        let made = event::construct(call)?;
        let r: Ref<Object> = made.as_object().expect("an event");
        let home = Home::PushEvent;
        let store = call.interpreter.store;
        let bytes = match event::member(call.mem, r, home, "data") {
            Value::UNDEFINED | Value::NULL => return Ok(made),
            of if text::is_text(of) => body::encoded(store, call.mem, of),
            of => encoding::units_of(store, call.mem, of),
        };
        let data = data(call.interpreter, call.mem, bytes);
        event::set_member(call.mem, r, home, "data", data);
        Ok(made)
    }),
    does("data", |call| {
        let data = event::member(call.mem, call.this_node(), Home::PushEvent, "data");
        Ok(if data == Value::UNDEFINED {
            Value::NULL
        } else {
            data
        })
    }),
];
