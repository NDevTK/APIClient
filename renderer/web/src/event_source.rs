//! HTML §9.2 Server-sent events: the interface, and what comes of its connections. Each is a request whose answer comes in pieces
//! (`Use::Events`), told by [`hears`] in one task for each piece. A connection that ends is made again after the reconnection time.
//!
//! Residual. Not covered: the event source of a document that goes away while its page stays, a frame's, which goes on. The next diff builds:
//! §9.2.2's "forcibly closed" where a frame's document ends. Absence shows as: messages that come for a frame that is gone.

use crate::address::{self, Resolved};
use crate::body::{self, Response};
use crate::event;
use crate::exception;
use crate::given::Given;
use crate::headers::Headers;
use crate::member::{Built, NEW, does, web};
use crate::platform;
use crate::request::{self, Ends, How, Reply, Request, Use};
use crate::target::OUTSIDE;
use crate::tasks;
use crate::visit::{self, Happened};
use crate::window;
use mime_sniff::MimeType;
use renderer_base::Text;
use renderer_heap::{Mem, Ref, Value, record};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, C, D, Machine, Next, OWN, Step};
use renderer_js::object::{Object, ObjectValue, tag};
use renderer_js::store::{Name, Store};
use renderer_js::text;
use url::Url;

record! {
    pub struct Source = 141 {
        /// "Ready state", by its number.
        state: u16,
        with_credentials: u32,
        /// How many messages came over the connection, where they are sources.
        messages: u32,
        /// `AT_START` and `BEHIND_RETURN`.
        flags: u32,
        /// "Reconnection time", in milliseconds.
        delay: f64,
        /// The serialized URL, and the one that the next connection is made to: where a redirect led the last.
        url: Value,
        address: Value,
        /// Of the last answer: the origin of its messages.
        origin: Value,
        /// The request of the connection, where there is one.
        request: Ref<Request>,
        /// §9.2.6 Interpreting an event stream: the bytes of the line that is not at its end, the "data buffer" in bytes, with a line feed
        /// behind each line, the "event type buffer", and the "last event ID buffer".
        line: Value,
        data: Value,
        kind: Value,
        id: Value,
        /// "Last event ID string".
        last_id: Value,
    }
}

const CONNECTING: u16 = 0;
const OPEN: u16 = 1;
const CLOSED: u16 = 2;

/// No line of the stream ended yet, so its first may begin with a byte order mark.
const AT_START: u32 = 1;
/// The last piece ended with a carriage return, to which a line feed belongs that comes next.
const BEHIND_RETURN: u32 = 2;

/// Chrome 159's kDefaultReconnectDelay.
const DELAY: f64 = 3000.0;

/// How many bytes of a stream one step looks through.
const STRETCH: u32 = 4096;

/// What the machine `told` tells of.
const CONNECTS: i32 = 0;
const HEAD: i32 = 1;
const PIECE: i32 = 2;
const ENDS: i32 = 3;
const REFUSES: i32 = 4;

fn of(mem: &Mem, r: Ref<Object>) -> Ref<Source> {
    let state = platform::state(mem, r).as_handle::<{ tag::STATE }, _>();
    state.expect("an EventSource has its state")
}

fn this(call: &Call<'_, '_>) -> Ref<Source> {
    of(call.mem, call.this_node())
}

pub const MEMBERS: &[Built] = &[
    does(NEW, make),
    does("url", |call| Ok(call.mem.get(this(call)).url)),
    does("withCredentials", |call| {
        let of = call.mem.get(this(call));
        Ok(Value::boolean(of.with_credentials != 0))
    }),
    does("readyState", |call| {
        Ok(Value::int(call.mem.get(this(call)).state.into()))
    }),
    does("close", |call| {
        let r = this(call);
        let request = call.mem.get(r).request;
        call.mem.edit(r).state = CLOSED;
        if let Some(request) = request.some() {
            call.mem.edit(r).request = Ref::NONE;
            request::cancel(call.interpreter, call.mem, request);
        }
        Ok(Value::UNDEFINED)
    }),
];

/// "Constructor steps". The first connection is asked for by a task, as in Chrome 159.
fn make(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let store: &Store = call.interpreter.store;
    let given = call.given(0);
    let document = window::document(call.interpreter, call.mem);
    let Resolved::Is(url) = address::resolve(call.interpreter, call.mem, document, given) else {
        let given = text::whole(store, call.mem, given);
        let why = format!("Cannot open an EventSource to '{given}'. The URL is invalid.");
        return Err(exception::throw(call, "SyntaxError", &why));
    };
    let with_credentials = call.given_field(1, 0) == Value::TRUE;
    let empty = Value::name(Name::EMPTY.0);
    let (r, new) = call.mem.make::<Source>(0);
    (new.url, new.address, new.origin) = (url, url, empty);
    (new.line, new.data, new.kind) = (empty, empty, empty);
    (new.id, new.last_id) = (empty, empty);
    (new.delay, new.with_credentials) = (DELAY, with_credentials.into());
    let state = Value::handle::<{ tag::STATE }, _>(r);
    let me = platform::make(call.interpreter, call.mem, Home::EventSource, state);
    let machine = web(store).events;
    let given = [Value::object(me), Value::int(CONNECTS)];
    tasks::queue(call.interpreter, call.mem, machine, given);
    platform::made(call, me)
}

/// §9.2.3 Processing model "reestablish the connection", and the first of them, for the object in `A`.
fn connects(s: &mut Step<'_, '_>) -> Next {
    let (store, me) = (s.interpreter.store, s.at(A));
    let r = of(s.mem, s.object(A));
    let of = s.mem.get(r);
    let (address, id, with_credentials) = (of.address, of.last_id, of.with_credentials);
    if of.state != CONNECTING {
        return Next::Return(Value::UNDEFINED);
    }
    debug_assert!(of.request.is_none(), "it has one connection at a time");
    let how = How {
        credentials: if with_credentials != 0 { 2 } else { 1 },
        ..How::EVENTS
    };
    let request = Request::new(s.interpreter, s.mem, address, how);
    if id != Value::name(Name::EMPTY.0) {
        let name = Value::name(store.name("Last-Event-ID").0);
        let pair = (name, body::encoded(store, s.mem, id));
        let headers = Headers::of_pairs(store, s.mem, [pair].into_iter());
        s.mem.edit(request).headers = headers;
    }
    let of = s.mem.edit(request);
    of.set_purpose(Use::Events);
    of.promise = me;
    s.mem.edit(r).request = request;
    request::ask(s.interpreter, s.mem, request);
    Next::Return(Value::UNDEFINED)
}

fn queue(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Request>, given: [Value; 3]) {
    let [what, first, second] = given;
    let given = [mem.get(r).promise, what, first, second];
    tasks::queue(interpreter, mem, web(interpreter.store).events, given);
}

/// The head of an answer came from this address: whether it has an event stream, as Chrome 159 asks.
fn head(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Request>,
    url: Value,
    of: (u16, &str),
) {
    let (status, kind) = of;
    let is_stream = status == 200
        && MimeType::parse(kind).is_some_and(|kind| {
            let charset = kind.parameter("charset");
            kind.essence() == "text/event-stream"
                && charset.is_none_or(|of| of.is_empty() || of.eq_ignore_ascii_case("utf-8"))
        });
    let given = [Value::int(HEAD), url, Value::boolean(is_stream)];
    queue(interpreter, mem, r, given);
}

/// The head of the answer to the connection's request.
pub fn begins(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Request>, reply: &Reply) {
    let url = text::of_str(mem, &reply.url);
    let kind = reply.kind_of_content();
    head(interpreter, mem, r, url, (reply.status, &kind));
}

/// The next bytes of the stream, which all paths that they come to share.
pub fn goes_on(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Request>, bytes: &[u8]) {
    let (request, count) = (mem.get(r).id, bytes.len() as u32);
    visit::happened(interpreter, mem, || Happened::Took {
        request,
        bytes: count,
    });
    let bytes = interpreter.store.intern(Text::Latin1(bytes.into()));
    let given = [Value::int(PIECE), Value::name(bytes.0), Value::HOLE];
    queue(interpreter, mem, r, given);
}

pub fn ends(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Request>, how: Ends) {
    let what = match how {
        Ends::Whole | Ends::Failed => ENDS,
        Ends::Refused => REFUSES,
    };
    queue(
        interpreter,
        mem,
        r,
        [Value::int(what), Value::HOLE, Value::HOLE],
    );
}

/// The whole answer of an address that the browser has itself, or none where it is a network error.
pub fn answered(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Request>,
    answer: Option<Ref<Response>>,
) {
    let Some(answer) = answer else {
        return ends(interpreter, mem, r, Ends::Refused);
    };
    let kind = body::kind(interpreter.store, mem, answer);
    let (url, status, bytes) = body::parts(mem, answer);
    let kind = kind.unwrap_or_default();
    head(interpreter, mem, r, url, (status, &kind));
    queue(interpreter, mem, r, [Value::int(PIECE), bytes, Value::HOLE]);
    ends(interpreter, mem, r, Ends::Whole);
}

/// The task for the object in `A` of what came, by its number in `B`, with its parts in `C` and `D`.
pub fn told(s: &mut Step<'_, '_>) -> Next {
    let store = s.interpreter.store;
    let r = of(s.mem, s.object(A));
    let what = s.at(B).as_int().expect("what came of it");
    if what == CONNECTS {
        return connects(s);
    }
    if s.mem.get(r).state == CLOSED {
        return Next::Return(Value::UNDEFINED);
    }
    if what == PIECE {
        return reads(s, r);
    }
    let (me, url, is_stream) = (s.at(A), s.at(C), s.at(D) == Value::TRUE);
    let of = s.mem.edit(r);
    let name = match what {
        HEAD if is_stream => {
            let empty = Value::name(Name::EMPTY.0);
            (of.state, of.address, of.flags) = (OPEN, url, AT_START);
            (of.line, of.data, of.kind, of.id) = (empty, empty, empty, of.last_id);
            of.messages = 0;
            let url = Url::parse(&text::whole(store, s.mem, url).to_string(), None);
            let origin = url.expect("an address that was asked for").origin();
            let origin = Value::name(store.name(&origin.to_string()).0);
            s.mem.edit(r).origin = origin;
            "open"
        }
        ENDS => {
            (of.state, of.request) = (CONNECTING, Ref::NONE);
            let delay = of.delay;
            let given = [me, Value::int(CONNECTS)];
            let machine = web(store).events;
            tasks::queue_later(s.interpreter, s.mem, machine, given, delay);
            "error"
        }
        // "Fail the connection".
        _ => {
            of.state = CLOSED;
            let request = std::mem::replace(&mut of.request, Ref::NONE);
            request::cancel(s.interpreter, s.mem, request);
            "error"
        }
    };
    let new = event::create(s.interpreter, s.mem, Home::Event, name, 0, &[]);
    let given = [Value::object(new), me, Value::int(OUTSIDE)];
    s.run_last(web(store).dispatch, given)
}

/// §9.2.5 Parsing an event stream, of the piece in `C`, an event at a time.
fn reads(s: &mut Step<'_, '_>, r: Ref<Source>) -> Next {
    /// Where the line begins, and how far it was looked through.
    const FROM: usize = OWN;
    const SEEN: usize = OWN + 1;
    const DATA: usize = OWN + 2;
    const KIND: usize = OWN + 3;
    const GOT: usize = OWN + 4;
    const LOOKS: i32 = 1;
    const FIRES: i32 = 2;
    let (store, piece) = (s.interpreter.store, s.at(C));
    let len = text::len(store, s.mem, piece);
    if s.stage() == FIRES {
        let of = s.mem.get(r);
        let given = [
            ("data", s.at(DATA)),
            ("origin", of.origin),
            ("lastEventId", of.last_id),
        ];
        let kind = text::whole(store, s.mem, s.at(KIND)).to_string();
        let home = Home::MessageEvent;
        let new = event::create(s.interpreter, s.mem, home, &kind, 0, &given);
        let given = [Value::object(new), s.at(A), Value::int(OUTSIDE)];
        return s.run(web(store).dispatch, given, GOT, LOOKS);
    }
    if s.stage() == 0 {
        let is_behind = s.mem.get(r).flags & BEHIND_RETURN != 0;
        if is_behind && len > 0 {
            s.mem.edit(r).flags &= !BEHIND_RETURN;
        }
        let is_feed =
            is_behind && len > 0 && text::view(store, s.mem, piece).unit(s.mem, 0) == FEED;
        s.set_number(FROM, f64::from(u8::from(is_feed)));
        s.set_number(SEEN, f64::from(u8::from(is_feed)));
    }
    let (mut from, begins) = (s.number(FROM) as u32, s.number(SEEN) as u32);
    let mut at = begins;
    let view = text::view(store, s.mem, piece);
    while at < len && at - begins < STRETCH {
        let unit = view.unit(s.mem, at);
        at += 1;
        if !matches!(unit, FEED | RETURN) {
            continue;
        }
        let end = text::cut(store, s.mem, piece, from, at - 1 - from);
        let before = s.mem.get(r).line;
        let line = match s.join(before, end) {
            Ok(line) => line,
            Err(next) => return next,
        };
        s.mem.edit(r).line = Value::name(Name::EMPTY.0);
        if unit == RETURN && at == len {
            s.mem.edit(r).flags |= BEHIND_RETURN;
        } else if unit == RETURN && view.unit(s.mem, at) == FEED {
            at += 1;
        }
        from = at;
        let event = match interprets(s, r, line) {
            Ok(event) => event,
            Err(next) => return next,
        };
        let Some((kind, data)) = event else {
            continue;
        };
        s.work.charge(u64::from(at - begins));
        s.set_number(FROM, from.into());
        s.set_number(SEEN, at.into());
        s.set(KIND, kind);
        if !s.interpreter.asks_sources {
            return s.give(DATA, data, FIRES);
        }
        let of = s.mem.edit(r);
        of.messages += 1;
        let (count, url, request) = (of.messages, of.url, of.request);
        let id = s.mem.get(request).id;
        let url = text::whole(store, s.mem, url);
        let source = store.name(&format!("reply {id}.{count} to GET {url}"));
        let given = [Value::name(source.0), data];
        return s.run(Machine::ReadSource, given, DATA, FIRES);
    }
    s.work.charge(u64::from(at - begins));
    if at < len {
        s.set_number(FROM, from.into());
        s.set_number(SEEN, at.into());
        return s.to(LOOKS);
    }
    let rest = text::cut(store, s.mem, piece, from, len - from);
    let before = s.mem.get(r).line;
    match s.join(before, rest) {
        Ok(line) => s.mem.edit(r).line = line,
        Err(next) => return next,
    }
    Next::Return(Value::UNDEFINED)
}

const FEED: u16 = 0x0A;
const RETURN: u16 = 0x0D;

/// §9.2.6 Interpreting an event stream, a line of it: the type and the data of the event that it fires, if it does.
fn interprets(
    s: &mut Step<'_, '_>,
    r: Ref<Source>,
    mut line: Value,
) -> Result<Option<(Value, Value)>, Next> {
    let store: &Store = s.interpreter.store;
    let empty = Value::name(Name::EMPTY.0);
    let cut = |mem: &mut Mem, of: Value, from: u32| {
        let len = text::len(store, mem, of);
        text::cut(store, mem, of, from, len - from)
    };
    let head = |mem: &Mem, of: Value| {
        // The longest name of a field is of five letters.
        let mut head = [0; 6];
        let count = (text::len(store, mem, of) as usize).min(head.len());
        text::read(store, mem, of, 0, &mut head[..count]);
        (head, count)
    };
    if s.mem.get(r).flags & AT_START != 0 {
        s.mem.edit(r).flags &= !AT_START;
        if head(s.mem, line).0[..3] == [0xEF, 0xBB, 0xBF] {
            line = cut(s.mem, line, 3);
        }
    }
    let len = text::len(store, s.mem, line);
    if len == 0 {
        let of = s.mem.edit(r);
        of.last_id = of.id;
        let kind = std::mem::replace(&mut of.kind, empty);
        let data = std::mem::replace(&mut of.data, empty);
        let count = text::len(store, s.mem, data);
        if count == 0 {
            return Ok(None);
        }
        let data = text::cut(store, s.mem, data, 0, count - 1);
        let kind = match kind == empty {
            true => Value::name(store.name("message").0),
            false => kind,
        };
        return Ok(Some((kind, body::spelled(store, s.mem, data))));
    }
    let (head, count) = head(s.mem, line);
    let head = &head[..count];
    let colon = head.iter().position(|unit| *unit == u16::from(b':'));
    let name = match colon {
        Some(colon) => &head[..colon],
        None if count as u32 == len => head,
        None => return Ok(None),
    };
    let name = String::from_utf16_lossy(name);
    let mut value = colon.map_or(empty, |colon| cut(s.mem, line, colon as u32 + 1));
    if text::len(store, s.mem, value) > 0 {
        let mut first = [0];
        text::read(store, s.mem, value, 0, &mut first);
        if first == [u16::from(b' ')] {
            value = cut(s.mem, value, 1);
        }
    }
    match &name[..] {
        "event" => {
            let kind = body::spelled(store, s.mem, value);
            s.mem.edit(r).kind = kind;
        }
        "data" => {
            let line = s.join(value, Value::name(store.name("\n").0))?;
            let before = s.mem.get(r).data;
            let data = s.join(before, line)?;
            s.mem.edit(r).data = data;
        }
        "id" => {
            let is_whole = !text::units(store, s.mem, value).contains(&0);
            if is_whole {
                let id = body::spelled(store, s.mem, value);
                s.mem.edit(r).id = id;
            }
        }
        // Chrome 159 takes the field without a value for the default.
        "retry" => {
            let digits = text::whole(store, s.mem, value).to_string();
            let is_number = digits.bytes().all(|byte| byte.is_ascii_digit());
            let delay = match &digits[..] {
                "" => Some(DELAY),
                digits => digits.parse::<u64>().ok().map(|delay| delay as f64),
            };
            if let Some(delay) = delay.filter(|_| is_number) {
                s.mem.edit(r).delay = delay;
            }
        }
        _ => {}
    }
    Ok(None)
}
