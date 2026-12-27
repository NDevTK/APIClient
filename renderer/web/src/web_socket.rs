//! WebSockets Standard §3 The WebSocket interface and §4 Feedback from the protocol. The socket is a request that who runs the page
//! opens (`Use::Socket`), and what comes of it is told by [`hears`]: one task for each thing. What the page sends, and that it closes,
//! are requests too (`Use::Says`), which nothing answers.
//!
//! Residual. Not covered: the socket of a document that goes away while its page stays, a frame's, which goes on. The next diff builds:
//! "make disappear a WebSocket object" where a frame's document ends. Absence shows as: messages that come for a frame that is gone.

use crate::address::{self, Resolved};
use crate::blob;
use crate::body;
use crate::cookie;
use crate::encoding;
use crate::event;
use crate::exception;
use crate::given::Given;
use crate::headers::Headers;
use crate::member::{Built, NEW, attribute, does, web};
use crate::platform;
use crate::request::{self, How, Request, Says, Use};
use crate::security_policy;
use crate::target::OUTSIDE;
use crate::tasks;
use crate::window;
use renderer_heap::{Mem, Ref, Value, record};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, C, D, E, Machine, Next, OWN, Step};
use renderer_js::object::{Object, ObjectValue, Row, tag};
use renderer_js::store::{Name, Store};
use renderer_js::text;
use renderer_js::unknown::known;
use url::Url;

record! {
    pub struct Socket = 140 {
        /// "Ready state", by its number.
        state: u16,
        /// How many messages came.
        messages: u32,
        /// What was sent and has not left, in bytes, and what was given behind the end.
        buffered: f64,
        lost: f64,
        /// The serialized URL.
        url: Value,
        protocol: Value,
        extensions: Value,
        request: Ref<Request>,
        /// 1 where the "binary type" is `arraybuffer`.
        gives_buffers: u32,
        gap: u32,
    }
}

const CONNECTING: u16 = 0;
const OPEN: u16 = 1;
const CLOSING: u16 = 2;
const CLOSED: u16 = 3;

/// RFC 6455 §7.4.1 Defined Status Codes: of a connection that ended without a word, and of a close frame that has no code.
const ABNORMAL: u16 = 1006;

/// What comes of a socket.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Heard {
    /// "The WebSocket connection is established", with what the server chose.
    Open {
        protocol: String,
        extensions: String,
    },
    Text(String),
    Bytes(Vec<u8>),
    /// So many bytes of what was sent have left.
    Left(u32),
    /// "The WebSocket closing handshake is started" by the server.
    Closing,
    /// "The WebSocket connection is closed".
    Closed {
        is_clean: bool,
        code: u16,
        reason: String,
    },
    /// The connection could not be made, or was failed for what the server sent.
    Failed,
}

impl Heard {
    /// Whether nothing comes behind it.
    pub fn is_last(&self) -> bool {
        matches!(self, Heard::Closed { .. } | Heard::Failed)
    }
}

/// What the machine `hears` tells of.
const OPENS: i32 = 0;
const TEXT: i32 = 1;
const BYTES: i32 = 2;
const LEFT: i32 = 3;
const CLOSES: i32 = 4;
const ENDS: i32 = 5;
const FAILS: i32 = 6;

fn of(mem: &Mem, r: Ref<Object>) -> Ref<Socket> {
    let state = platform::state(mem, r).as_handle::<{ tag::STATE }, _>();
    state.expect("a WebSocket has its state")
}

fn this(call: &Call<'_, '_>) -> Ref<Socket> {
    of(call.mem, call.this_node())
}

pub const MEMBERS: &[Built] = &[
    does(NEW, make),
    does("url", |call| Ok(call.mem.get(this(call)).url)),
    does("readyState", |call| {
        Ok(Value::int(call.mem.get(this(call)).state.into()))
    }),
    does("bufferedAmount", |call| {
        let of = call.mem.get(this(call));
        Ok(Value::number(of.buffered + of.lost))
    }),
    does("extensions", |call| Ok(call.mem.get(this(call)).extensions)),
    does("protocol", |call| Ok(call.mem.get(this(call)).protocol)),
    attribute(
        "binaryType",
        |call| {
            let gives_buffers = call.mem.get(this(call)).gives_buffers != 0;
            let word = if gives_buffers { "arraybuffer" } else { "blob" };
            Ok(Value::name(call.interpreter.store.name(word).0))
        },
        |call| {
            let (r, given) = (this(call), call.given(0));
            let word = text::whole(call.interpreter.store, call.mem, given);
            call.mem.edit(r).gives_buffers = u32::from(word.to_string() == "arraybuffer");
            Ok(Value::UNDEFINED)
        },
    ),
    does("send", send),
    does("close", close),
];

/// "Constructor steps", in the order in which Chrome 159 looks.
fn make(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let store: &Store = call.interpreter.store;
    let (given, protocols) = (call.given(0), call.given(1));
    let document = window::document(call.interpreter, call.mem);
    let wrong = |call: &mut Call<'_, '_>, why: String| exception::throw(call, "SyntaxError", &why);
    let Resolved::Is(mut address) =
        address::resolve_in_utf_8(call.interpreter, call.mem, document, given)
    else {
        let given = text::whole(store, call.mem, given);
        return Err(wrong(call, format!("The URL '{given}' is invalid.")));
    };
    let whole = text::whole(store, call.mem, address).to_string();
    let scheme = whole.split(':').next().expect("an address has a scheme");
    let scheme = match scheme {
        "http" => "ws",
        "https" => "wss",
        "ws" | "wss" => "",
        _ => {
            let why = format!(
                "The URL's scheme must be either 'http', 'https', 'ws', or 'wss'. '{scheme}' is not allowed."
            );
            return Err(wrong(call, why));
        }
    };
    if !scheme.is_empty() {
        let colon = whole.find(':').expect("an address has a scheme") as u32;
        let len = whole.len() as u32;
        let rest = text::cut(store, call.mem, address, colon, len - colon);
        address = call.join(Value::name(store.name(scheme).0), rest)?;
    }
    if let Some((_, fragment)) = whole.split_once('#') {
        let why = format!(
            "The URL contains a fragment identifier ('{fragment}'). Fragment identifiers are not allowed in WebSocket URLs."
        );
        return Err(wrong(call, why));
    }
    let all: Vec<Value> = match protocols {
        Value::HOLE => Vec::new(),
        v if text::is_text(v) => vec![v],
        v => call.mem.get(Row::at(v)).cells.iter(call.mem).collect(),
    };
    let names: Vec<String> = all
        .iter()
        .map(|v| text::whole(store, call.mem, *v).to_string())
        .collect();
    if let Some(name) = names.iter().find(|name| !is_protocol(name)) {
        let why = format!("The subprotocol '{}' is invalid.", spelled(name));
        return Err(wrong(call, why));
    }
    let is_double = |at: &usize| names[..*at].contains(&names[*at]);
    if let Some(at) = (0..names.len()).find(is_double) {
        let why = format!("The subprotocol '{}' is duplicated.", spelled(&names[at]));
        return Err(wrong(call, why));
    }
    let upgraded = security_policy::upgraded(call.interpreter, call.mem, address, Use::Socket);
    let address = upgraded.unwrap_or(address);
    let whole = text::whole(store, call.mem, address).to_string();
    if whole.starts_with("ws:")
        && window::is_of_https(call.interpreter, call.mem)
        && !is_near(&whole)
    {
        let why =
            "An insecure WebSocket connection may not be initiated from a page loaded over HTTPS.";
        return Err(exception::throw(call, "SecurityError", why));
    }
    let empty = Value::name(Name::EMPTY.0);
    let r = Request::new(call.interpreter, call.mem, address, How::SOCKET);
    request::keep_written(store, call.mem, r, given);
    let (socket, new) = call.mem.make::<Socket>(0);
    (new.url, new.protocol, new.extensions) = (address, empty, empty);
    new.request = r;
    let state = Value::handle::<{ tag::STATE }, _>(socket);
    let me = platform::make(call.interpreter, call.mem, Home::WebSocket, state);
    let mut listed = None;
    for v in all {
        listed = Some(match listed {
            Some(before) => {
                let before = call.join(before, Value::name(store.name(", ").0))?;
                call.join(before, v)?
            }
            None => v,
        });
    }
    if let Some(listed) = listed {
        let name = Value::name(store.name("Sec-WebSocket-Protocol").0);
        let headers = Headers::of_pairs(store, call.mem, [(name, listed)].into_iter());
        call.mem.edit(r).headers = headers;
    }
    let of = call.mem.edit(r);
    of.set_purpose(Use::Socket);
    of.promise = Value::object(me);
    // Chrome 159 closes it at once, and tells of an error alone.
    if security_policy::blocks(call.interpreter, call.mem, r) {
        call.mem.edit(socket).state = CLOSED;
        let error = Value::name(store.name("error").0);
        let fire = web(store).fire;
        tasks::queue(call.interpreter, call.mem, fire, [Value::object(me), error]);
        return platform::made(call, me);
    }
    request::send(call.interpreter, call.mem, r, false);
    platform::made(call, me)
}

/// RFC 6455 §4.1 Client Requirements, step 10 of the request: a token of printable characters without a separator.
fn is_protocol(name: &str) -> bool {
    let is_separator = |c: char| "()<>@,;:\\\"/[]?={} \t".contains(c);
    let is_part = |c: char| matches!(c, '!'..='~') && !is_separator(c);
    !name.is_empty() && name.chars().all(is_part)
}

/// How Chrome 159 writes a subprotocol in an exception.
fn spelled(name: &str) -> String {
    let unit = |unit: u16| match unit {
        0x5C => "\\\\".to_owned(),
        0x20..=0x7E => char::from(unit as u8).to_string(),
        _ => format!("\\u{unit:04X}"),
    };
    name.encode_utf16().map(unit).collect()
}

/// Secure Contexts §3.1 "is origin potentially trustworthy", of the hosts that are this machine: a page of `https:` may open these.
fn is_near(address: &str) -> bool {
    let url = Url::parse(address, None).expect("an address that was resolved");
    cookie::is_local(url.host_str().expect("a ws: address has a host"))
}

/// "send(data)".
fn send(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let (r, given) = (this(call), call.given(0));
    let state = call.mem.get(r).state;
    if state == CONNECTING {
        let why = "Still in CONNECTING state.";
        return Err(exception::throw(call, "InvalidStateError", why));
    }
    let is_text = text::is_text(given);
    let (bytes, _) = body::extracted(call.interpreter, call.mem, given)?;
    let count = f64::from(text::len(call.interpreter.store, call.mem, bytes));
    if state != OPEN {
        call.mem.edit(r).lost += count;
        return Ok(Value::UNDEFINED);
    }
    call.mem.edit(r).buffered += count;
    let says = if is_text { Says::Text } else { Says::Bytes };
    let request = call.mem.get(r).request;
    request::does(call.interpreter, call.mem, request, says, bytes);
    Ok(Value::UNDEFINED)
}

/// "close(code, reason)".
fn close(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let (r, store) = (this(call), call.interpreter.store);
    let number = |v: Value| v.as_number().expect("a number was made of it") as u16;
    let mut code = Some(call.given(0)).filter(|v| *v != Value::HOLE);
    code = code.map(|v| known(call.mem, v).unwrap_or(v));
    let mut code = code.map(number);
    // Chrome 159 takes 0 for the code that is left out before a reason.
    if call.given(1) != Value::HOLE {
        code = code.or(Some(0));
    }
    if let Some(code) = code.filter(|code| !matches!(code, 1000 | 3000..=4999)) {
        let why = format!(
            "The close code must be either 1000, or between 3000 and 4999. {code} is neither."
        );
        return Err(exception::throw(call, "InvalidAccessError", &why));
    }
    let reason = match call.given(1) {
        Value::HOLE => Value::name(Name::EMPTY.0),
        v => body::encoded(store, call.mem, v),
    };
    let len = text::len(store, call.mem, reason);
    if len > 123 {
        let why = "The close reason must not be greater than 123 UTF-8 bytes.";
        return Err(exception::throw(call, "SyntaxError", why));
    }
    let state = call.mem.get(r).state;
    if matches!(state, CLOSING | CLOSED) {
        return Ok(Value::UNDEFINED);
    }
    call.mem.edit(r).state = CLOSING;
    let request = call.mem.get(r).request;
    if state == OPEN {
        let says = Says::Closes(code);
        request::does(call.interpreter, call.mem, request, says, reason);
        return Ok(Value::UNDEFINED);
    }
    request::cancel(call.interpreter, call.mem, request);
    let me = call.this;
    let machine = web(store).socket;
    tasks::queue(call.interpreter, call.mem, machine, [me, Value::int(FAILS)]);
    Ok(Value::UNDEFINED)
}

/// Something comes of the socket that the request `r` opened: the task that tells the object.
pub fn hears(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Request>, heard: &Heard) {
    let me = mem.get(r).promise;
    let text = |mem: &mut Mem, of: &str| text::of_str(mem, of);
    let mut is_ended_well = false;
    let (what, first, second) = match heard {
        Heard::Open {
            protocol,
            extensions,
        } => (OPENS, text(mem, protocol), text(mem, extensions)),
        Heard::Text(of) => (TEXT, text(mem, of), Value::HOLE),
        Heard::Bytes(of) => (BYTES, text::of_latin1(mem, of), Value::HOLE),
        Heard::Left(count) => (LEFT, Value::number((*count).into()), Value::HOLE),
        Heard::Closing => (CLOSES, Value::HOLE, Value::HOLE),
        Heard::Closed {
            is_clean,
            code,
            reason,
        } => {
            is_ended_well = *is_clean;
            (ENDS, Value::int((*code).into()), text(mem, reason))
        }
        Heard::Failed => (FAILS, Value::HOLE, Value::HOLE),
    };
    let machine = web(interpreter.store).socket;
    let given = [
        me,
        Value::int(what),
        first,
        second,
        Value::boolean(is_ended_well),
    ];
    tasks::queue(interpreter, mem, machine, given);
}

/// §4: the task for the object in `A` of what came, by its number in `B`, with its parts in `C` to `E`.
pub fn told(s: &mut Step<'_, '_>) -> Next {
    const DATA: usize = OWN;
    const GOT: usize = OWN + 1;
    const READ: i32 = 1;
    const FAILED: i32 = 2;
    let (store, me) = (s.interpreter.store, s.at(A));
    let r = of(s.mem, s.object(A));
    let what = s.at(B).as_int().expect("what came of it");
    let (state, first, second) = (s.mem.get(r).state, s.at(C), s.at(D));
    let close = |s: &mut Step<'_, '_>, is_clean: bool, code: u16, reason: Value| {
        let given = [
            ("wasClean", Value::boolean(is_clean)),
            ("code", Value::int(code.into())),
            ("reason", reason),
        ];
        let new = event::create(s.interpreter, s.mem, Home::CloseEvent, "close", 0, &given);
        let given = [Value::object(new), me, Value::int(OUTSIDE)];
        s.run_last(web(store).dispatch, given)
    };
    let empty = Value::name(Name::EMPTY.0);
    if s.stage() == FAILED {
        return close(s, false, ABNORMAL, empty);
    }
    if s.stage() == 0 && state == CLOSED {
        return Next::Return(Value::UNDEFINED);
    }
    match what {
        LEFT => {
            s.mem.edit(r).buffered -= first.as_number().expect("a count of bytes");
            Next::Return(Value::UNDEFINED)
        }
        OPENS if state == CONNECTING => {
            let of = s.mem.edit(r);
            (of.state, of.protocol, of.extensions) = (OPEN, first, second);
            let new = event::create(s.interpreter, s.mem, Home::Event, "open", 0, &[]);
            let given = [Value::object(new), me, Value::int(OUTSIDE)];
            s.run_last(web(store).dispatch, given)
        }
        TEXT | BYTES if s.stage() == 0 => {
            if state != OPEN {
                return Next::Return(Value::UNDEFINED);
            }
            let (url, request) = (s.mem.get(r).url, s.mem.get(r).request);
            let of = s.mem.edit(r);
            of.messages += 1;
            let (count, gives_buffers) = (of.messages, of.gives_buffers != 0);
            if what == TEXT && s.interpreter.asks_sources {
                let id = s.mem.get(request).id;
                let url = text::whole(store, s.mem, url);
                let source = store.name(&format!("reply {id}.{count} to GET {url}"));
                return s.run(
                    Machine::ReadSource,
                    [Value::name(source.0), first],
                    DATA,
                    READ,
                );
            }
            let data = match what {
                TEXT => first,
                _ if gives_buffers => {
                    let bytes = body::bytes(store, s.mem, first);
                    Value::object(encoding::buffer(s.interpreter, s.mem, &bytes))
                }
                _ => {
                    let parts = [first, empty, Value::HOLE];
                    Value::object(blob::make(s.interpreter, s.mem, parts, 0.0))
                }
            };
            s.give(DATA, data, READ)
        }
        TEXT | BYTES => {
            let url = text::whole(store, s.mem, s.mem.get(r).url).to_string();
            let origin = Url::parse(&url, None).expect("an address that was resolved");
            let origin = Value::name(store.name(&origin.origin().to_string()).0);
            let given = [("data", s.at(DATA)), ("origin", origin)];
            let home = Home::MessageEvent;
            let new = event::create(s.interpreter, s.mem, home, "message", 0, &given);
            let given = [Value::object(new), me, Value::int(OUTSIDE)];
            s.run_last(web(store).dispatch, given)
        }
        CLOSES => {
            s.mem.edit(r).state = CLOSING;
            Next::Return(Value::UNDEFINED)
        }
        ENDS => {
            let code = first.as_int().expect("a close code") as u16;
            // Chrome 159's own condition: what was sent has left as well.
            let has_left = s.mem.get(r).buffered == 0.0;
            let is_clean = s.at(E) == Value::TRUE && state == CLOSING && has_left;
            s.mem.edit(r).state = CLOSED;
            close(s, is_clean && code != ABNORMAL, code, second)
        }
        FAILS => {
            s.mem.edit(r).state = CLOSED;
            let new = event::create(s.interpreter, s.mem, Home::Event, "error", 0, &[]);
            let given = [Value::object(new), me, Value::int(OUTSIDE)];
            s.run(web(store).dispatch, given, GOT, FAILED)
        }
        // It opened behind close().
        _ => Next::Return(Value::UNDEFINED),
    }
}
