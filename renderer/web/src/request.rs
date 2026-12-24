//! What a page asks of outside: Fetch §2.2.5 Requests, for scripts, images and `fetch()` alike. A request goes to who runs the
//! page (`tasks::untold`) and waits for its answer, and what it was for goes on then.

use crate::address::{self, Resolved};
use crate::base64;
use crate::blob;
use crate::body;
use crate::exchange;
use crate::headers::{Guard, Headers};
use crate::member::web;
use crate::mime::Mime;
use crate::module;
use crate::script;
use crate::sheets;
use crate::tasks;
use renderer_dom::Tree;
use renderer_dom::node::Node;
use renderer_heap::{List, Mem, Ref, Value, record};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, Next, Step};
use renderer_js::object::{Row, tag};
use renderer_js::store::Store;
use renderer_js::text;
use url::percent;

record! {
    pub struct Request = 49 {
        /// A `Use`.
        purpose: u16,
        /// The number that its answer names, or 0 for one that was not sent.
        pub id: u32,
        /// The element that asked, or none.
        pub element: Ref<Node>,
        /// The promise of `fetch()`, the XMLHttpRequest that sent it, or a hole.
        pub promise: Value,
        /// The module script that waits for it, or a hole.
        pub module: Value,
        pub method: Value,
        /// The serialized URL.
        pub address: Value,
        pub headers: Ref<Headers>,
        /// The object that stands for the headers, once a script asked for it.
        pub headers_object: Value,
        /// Null, or the bytes: see `body`.
        pub body: Value,
                        /// 1 for one that the browser answers itself: `here`.
        is_here: u32,
                /// 1 while it was asked for ahead of its element: `ask_ahead`.
        is_ahead: u32,
        gap: u32,
        /// "Keepalive": 1 for one that goes on where the page ends.
        pub keepalive: u32,
        /// `How`, packed.
        how: u32,
        /// 1 once its body was read.
        pub is_used: u32,
                pub integrity: Value,
        pub signal: Value,
        /// Of a navigation, a `Row` that has its `Aim`, and else a hole.
        aim: Value,
        /// The answer: a hole before it, null for a failure, else a `Row` of an image's width and height or a `Reply`. False: nobody
        /// waits for it any more.
        pub answer: Value,
    }
}

/// What becomes of the answer.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u16)]
pub enum Use {
    /// "Pending parsing-blocking script".
    Blocks = 0,
    /// "Scripts that will execute when the document has finished parsing".
    Deferred,
    /// "Set of scripts that will execute as soon as possible".
    Async,
    /// "List of scripts that will execute in order as soon as possible".
    Ordered,
    /// HTML §4.8.4.3 "update the image data".
    Image,
    /// The same of an image that delays no load event: its attribute `loading` says `lazy`.
    LazyImage,
    /// HTML §4.6.7.21 Link type "stylesheet", and one of a link that the parser made: scripts behind that wait for it.
    Style,
    BlockingStyle,
    /// HTML §8.1.4.2 "fetch a single module script", and one of JSON or of plain text.
    Module,
    JsonModule,
    TextModule,
    /// HTML §7.4.2 Navigating: another document for the page's place. Nothing of this one hears of the answer.
    Navigation,
    /// Fetch §5.6 fetch(), which nothing waits for but its promise.
    Fetch,
    /// XMLHttpRequest §3.5.6 send(), and one for which its script stands still.
    Exchange,
    Pauses,
    /// Beacon §3.1 sendBeacon(), whose answer nobody hears of.
    Beacon,
}

const USES: [Use; 16] = [
    Use::Blocks,
    Use::Deferred,
    Use::Async,
    Use::Ordered,
    Use::Image,
    Use::LazyImage,
    Use::Style,
    Use::BlockingStyle,
    Use::Module,
    Use::JsonModule,
    Use::TextModule,
    Use::Navigation,
    Use::Fetch,
    Use::Exchange,
    Use::Pauses,
    Use::Beacon,
];

impl Use {
    /// Whether what is asked for the one serves the other: it is of one destination, and is read alike.
    fn is_like(self, other: Use) -> bool {
        let sort = |of: Use| match of {
            Use::Blocks | Use::Deferred | Use::Async | Use::Ordered => 1,
            Use::Image => 2,
            Use::Module => 3,
            Use::Style | Use::BlockingStyle => 4,
            _ => 0,
        };
        sort(self) == sort(other) && sort(self) != 0
    }
}

/// What a request says beside its address, headers and body, each as the place of its word in a list.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct How {
    pub mode: u8,
    pub credentials: u8,
    pub cache: u8,
    pub redirect: u8,
}

/// §2.2.5 "mode", "credentials mode", "cache mode" and "redirect mode".
pub const MODES: [&str; 4] = ["navigate", "same-origin", "no-cors", "cors"];
pub const CREDENTIALS: [&str; 3] = ["omit", "same-origin", "include"];
pub const CACHES: [&str; 6] = [
    "default",
    "no-store",
    "reload",
    "no-cache",
    "force-cache",
    "only-if-cached",
];
pub const REDIRECTS: [&str; 3] = ["follow", "error", "manual"];

impl How {
    pub const SAME_ORIGIN: u8 = 1;
    pub const NO_CORS: u8 = 2;
    pub const CORS: u8 = 3;
    /// What `fetch()` begins with.
    pub const FETCH: How = How {
        mode: How::CORS,
        credentials: 1,
        cache: 0,
        redirect: 0,
    };

    /// HTML §2.5.4 CORS settings attributes, "create a potential-CORS request": of an element whose attribute `crossorigin` says so.
    pub fn of_element(crossorigin: Option<&str>) -> How {
        let (mode, credentials) = match crossorigin {
            None => (How::NO_CORS, 2),
            Some(word) if word.eq_ignore_ascii_case("use-credentials") => (How::CORS, 2),
            Some(_) => (How::CORS, 1),
        };
        How {
            mode,
            credentials,
            ..How::FETCH
        }
    }

    fn packed(self) -> u32 {
        u32::from_le_bytes([self.mode, self.credentials, self.cache, self.redirect])
    }
}

impl Request {
    pub fn purpose(&self) -> Use {
        USES[usize::from(self.purpose)]
    }

    pub fn how(&self) -> How {
        let [mode, credentials, cache, redirect] = self.how.to_le_bytes();
        How {
            mode,
            credentials,
            cache,
            redirect,
        }
    }

    pub fn set_purpose(&mut self, purpose: Use) {
        self.purpose = purpose as u16;
    }

    /// A request that is not sent yet, by GET and with nothing else.
    pub fn new(
        interpreter: &Interpreter<'_>,
        mem: &mut Mem,
        address: Value,
        how: How,
    ) -> Ref<Request> {
        let headers = Headers::new(mem, Guard::Request, List::default());
        let empty = Value::name(renderer_js::store::Name::EMPTY.0);
        let (r, new) = mem.make::<Request>(0);
        (new.purpose, new.address, new.how) = (Use::Fetch as u16, address, how.packed());
        (new.headers, new.headers_object, new.body) = (headers, Value::HOLE, Value::NULL);
        (new.promise, new.answer, new.signal) = (Value::HOLE, Value::HOLE, Value::NULL);
        (new.module, new.aim) = (Value::HOLE, Value::HOLE);
        new.method = Value::name(interpreter.store.name("GET").0);
        new.integrity = empty;
        r
    }

    pub fn set_how(mem: &mut Mem, r: Ref<Request>, how: How) {
        mem.edit(r).how = how.packed();
    }
}

/// What of a navigation its request does not say: HTML §7.4.2.2 "navigate" and §7.3.1.7 "choose a navigable".
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Aim {
    /// "History handling behavior" is "replace".
    pub replaces: bool,
    /// The name of the navigable that gets the document, `_blank` for a new one, or nothing for the page's own.
    pub window: String,
    /// HTML §4.6.5 `noopener`: the new window does not know of this one.
    pub is_alone: bool,
    /// The referrer policy that the element states, or nothing.
    pub policy: String,
    /// HTML §4.6.6 Downloading resources: the document is kept as a file, of this name if it is one.
    pub download: Option<String>,
}

impl Aim {
    pub(crate) fn give(&self, store: &Store, mem: &mut Mem, r: Ref<Request>) {
        let text = |of: &str| Value::name(store.name(of).0);
        let cells = [
            Value::boolean(self.replaces),
            text(&self.window),
            Value::boolean(self.is_alone),
            text(&self.policy),
            self.download.as_deref().map_or(Value::NULL, text),
        ];
        let cells = List::default().extend(mem, cells);
        let aim = Row::value(Row::of(mem, cells));
        mem.edit(r).aim = aim;
    }

    pub fn of(store: &Store, mem: &Mem, r: Ref<Request>) -> Aim {
        let cells = mem.get(Row::at(mem.get(r).aim)).cells;
        let at = |i| cells.get(mem, i).expect("each part of an aim");
        let text = |v| text::whole(store, mem, v).to_string();
        Aim {
            replaces: at(0) == Value::TRUE,
            window: text(at(1)),
            is_alone: at(2) == Value::TRUE,
            policy: text(at(3)),
            download: Some(at(4)).filter(|v| *v != Value::NULL).map(text),
        }
    }
}

/// What the network answered: Fetch §2.2.6 Responses, whose body is there as a whole.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Reply {
    /// The last of its URL list.
    pub url: String,
    pub status: u16,
    pub status_text: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
    /// Whether a redirect led there.
    pub redirected: bool,
    pub kind: Filter,
}

/// "Type" of a response: what a page may see of it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[repr(u16)]
pub enum Filter {
    #[default]
    Basic = 0,
    Cors,
    Default,
    Error,
    /// Nothing at all, though an element may use it.
    Opaque,
    OpaqueRedirect,
}

/// Asks for an element's address, or none where it is none.
pub fn ask_for(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    purpose: Use,
    element: Ref<Node>,
    address: Value,
    how: How,
) -> Option<Ref<Request>> {
    let document = mem.get(element).owner();
    let Resolved::Is(address) = address::resolve(interpreter, mem, document, address) else {
        return None;
    };
    if let Some(out) = taken(interpreter, mem, purpose, address, how) {
        mem.edit(out).element = element;
        return Some(out);
    }
    let r = Request::new(interpreter, mem, address, how);
    let new = mem.edit(r);
    (new.purpose, new.element) = (purpose as u16, element);
    ask(interpreter, mem, r);
    Some(r)
}

/// Asks for what an element will name, unless that is out already: HTML §13.2.8 "list of speculative fetch URLs".
pub fn ask_ahead(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    purpose: Use,
    address: Value,
    how: How,
) {
    let whole = text::whole(interpreter.store, mem, address).to_string();
    let is_sent = whole.starts_with("http:") || whole.starts_with("https:");
    if !is_sent || place_ahead(interpreter, mem, purpose, &whole, how).is_some() {
        return;
    }
    let r = Request::new(interpreter, mem, address, how);
    let new = mem.edit(r);
    (new.purpose, new.is_ahead) = (purpose as u16, 1);
    ask(interpreter, mem, r);
    let all = tasks::of(interpreter, mem);
    let ahead = mem.get(all).ahead.push(mem, value(r));
    mem.edit(all).ahead = ahead;
}

/// Where among those that were asked for ahead the one stands that is for this use, address and way to ask.
fn place_ahead(
    interpreter: &Interpreter<'_>,
    mem: &Mem,
    purpose: Use,
    address: &str,
    how: How,
) -> Option<u32> {
    let ahead = mem.get(tasks::of(interpreter, mem)).ahead;
    let is_it = |i: &u32| {
        let of = mem.get(request(ahead.get(mem, *i).expect("inside the list")));
        of.purpose().is_like(purpose)
            && of.how() == how
            && text::whole(interpreter.store, mem, of.address).to_string() == address
    };
    (0..ahead.len()).find(is_it)
}

/// The request that was sent ahead for this, now that of an element. One that was answered gives its answer in a task of its own.
pub fn taken(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    purpose: Use,
    address: Value,
    how: How,
) -> Option<Ref<Request>> {
    let all = tasks::of(interpreter, mem);
    let ahead = mem.get(all).ahead;
    if ahead.is_empty() {
        return None;
    }
    let whole = text::whole(interpreter.store, mem, address).to_string();
    let place = place_ahead(interpreter, mem, purpose, &whole, how)?;
    let r = request(ahead.get(mem, place).expect("inside the list"));
    let rest = (0..ahead.len()).filter(|i| *i != place);
    let rest: Vec<Value> = rest.filter_map(|i| ahead.get(mem, i)).collect();
    let rest = List::default().extend(mem, rest);
    let of = mem.edit(all);
    (of.ahead, of.open) = (rest, of.open + 1);
    let of = mem.edit(r);
    (of.is_ahead, of.purpose, of.address) = (0, purpose as u16, address);
    let (id, answer) = (of.id, std::mem::replace(&mut of.answer, Value::HOLE));
    if answer != Value::HOLE {
        let machine = web(interpreter.store).answers;
        tasks::queue(
            interpreter,
            mem,
            machine,
            [Value::number(id.into()), answer],
        );
    }
    Some(r)
}

/// Sends the request.
pub fn ask(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Request>) {
    let all = tasks::of(interpreter, mem);
    let requests = mem.get(all).requests;

    let id = requests.len() + 1;
    mem.edit(r).id = id;
    let me = value(r);
    let requests = requests.push(mem, me);
    if let Some(answer) = here(interpreter, mem, r) {
        mem.edit(r).is_here = 1;
        let machine = web(interpreter.store).answers;
        tasks::queue(
            interpreter,
            mem,
            machine,
            [Value::number(id.into()), answer],
        );
    }
    // Nothing of the page hears of what a navigation brings.
    let waits = u32::from(is_heard(mem, r));
    let of = mem.edit(all);
    (of.requests, of.open) = (requests, of.open + waits);
}

/// Whether anything of the page waits for its answer.
fn is_heard(mem: &Mem, r: Ref<Request>) -> bool {
    let of = mem.get(r);
    of.is_ahead == 0 && !matches!(of.purpose(), Use::Navigation | Use::Beacon)
}

/// Whether who runs the page is told of it.
pub fn is_told(mem: &Mem, r: Ref<Request>) -> bool {
    mem.get(r).is_here == 0
}

/// Fetch §4.3 "scheme fetch" of what the browser has itself: the answer to a request for a `blob:` or a `data:` address, null for a
/// network error, or none for another scheme.
///
/// Residual: an image, whose size a decoder outside of the renderer says, is asked of who runs the page by its `data:` address, and
/// one of a `blob:` address fails. The message that takes the bytes of an image to the decoder brings both.
fn here(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Request>) -> Option<Value> {
    let of = mem.get(r);
    let (purpose, method) = (of.purpose(), of.method);
    let address = text::whole(interpreter.store, mem, of.address).to_string();
    let (is_blob, is_data) = (address.starts_with("blob:"), address.starts_with("data:"));
    let is_image = matches!(purpose, Use::Image | Use::LazyImage);
    if !(is_blob || is_data) || purpose == Use::Navigation || is_image && is_data {
        return None;
    }
    let is_get = text::whole(interpreter.store, mem, method).to_string() == "GET";
    let reply = match is_blob {
        true => blob::reply(interpreter, mem, &address).filter(|_| is_get && !is_image),
        false => of_data(&address),
    };
    Some(match reply {
        Some(reply) => body::reply(interpreter, mem, &reply),
        None => Value::NULL,
    })
}

/// Fetch §6 "data: URL processor" and what "scheme fetch" makes of it.
fn of_data(address: &str) -> Option<Reply> {
    let bare = address.split('#').next().expect("a first part");
    let (kind, body) = bare.strip_prefix("data:")?.split_once(',')?;
    let mut kind = kind.trim_matches(' ');
    let mut body = percent::decode(body.as_bytes(), false);
    let word = kind.len().checked_sub("base64".len());
    if let Some(at) = word.filter(|at| kind.is_char_boundary(*at))
        && kind[at..].eq_ignore_ascii_case("base64")
        && let Some(before) = kind[..at].trim_end_matches(' ').strip_suffix(';')
    {
        body = base64::decoded(body.into_iter().map(u16::from))?;
        kind = before;
    }
    let whole = match kind.starts_with(';') {
        true => format!("text/plain{kind}"),
        false => kind.to_owned(),
    };
    let kind = match Mime::parse(&whole) {
        Some(_) => whole,
        None => "text/plain;charset=US-ASCII".to_owned(),
    };
    Some(Reply {
        url: address.to_owned(),
        status: 200,
        status_text: "OK".to_owned(),
        headers: vec![("content-type".to_owned(), kind)],
        body,
        ..Reply::default()
    })
}

/// The task that answers such a request: its number and the answer.
pub fn answers(s: &mut Step<'_, '_>) -> Next {
    let (id, given) = (s.number(A) as u32, s.at(B));
    answer(s.interpreter, s.mem, id, given);
    Next::Return(Value::UNDEFINED)
}

pub fn request(v: Value) -> Ref<Request> {
    v.as_handle::<{ tag::STATE }, _>().expect("a request")
}

pub fn value(r: Ref<Request>) -> Value {
    Value::handle::<{ tag::STATE }, _>(r)
}

/// Nobody waits for the answer of the request any more.
///
/// Residual: who sends it is not told, so its answer still comes and is let go. It comes with `Cancel` of the messages.
pub fn cancel(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Request>) {
    let of = mem.edit(r);
    if of.answer == Value::HOLE {
        of.answer = Value::FALSE;
        if of.id != 0 {
            let all = tasks::of(interpreter, mem);
            mem.edit(all).open -= 1;
        }
    }
}

/// The request of this number was answered: with a `Row` of an image's width and height, with a reply (`body::reply`), or with
/// null.
pub fn answer(interpreter: &Interpreter<'_>, mem: &mut Mem, id: u32, answer: Value) {
    let all = tasks::of(interpreter, mem);
    let found = mem.get(all).requests.get(mem, id - 1);
    let me = found.expect("an answer names a request that was made");
    let r = request(me);
    if mem.get(r).answer != Value::HOLE {
        return;
    }
    if !is_heard(mem, r) {
        mem.edit(r).answer = answer;
        return;
    }
    mem.edit(all).open -= 1;
    match mem.get(r).purpose() {
        Use::Fetch => {
            mem.edit(r).answer = answer;
            let fetched = web(interpreter.store).fetched;
            tasks::queue(interpreter, mem, fetched, [me]);
        }
        Use::Navigation | Use::Beacon => unreachable!("nothing waits for its answer"),
        Use::Pauses => mem.edit(r).answer = answer,
        Use::Exchange => {
            mem.edit(r).answer = answer;
            exchange::answered(interpreter, mem, r);
        }
        Use::Module | Use::JsonModule | Use::TextModule => {
            mem.edit(r).answer = answer;
            module::answered(interpreter, mem, r, answer);
        }
        Use::Image | Use::LazyImage => {
            mem.edit(r).answer = answer;
            tasks::queue(interpreter, mem, web(interpreter.store).loaded, [me]);
        }
        Use::Style | Use::BlockingStyle => {
            sheets::answered(interpreter, mem, r, answer);
            tasks::queue(interpreter, mem, web(interpreter.store).loaded, [me]);
        }
        _ => {
            mem.edit(r).answer = match answer {
                Value::NULL => Value::NULL,
                reply => body::script_of(interpreter, mem, body::of(reply)),
            };
            script::answered(interpreter, mem, me);
        }
    }
}

/// §2.2.5 "destination", of the requests that a page makes.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Destination {
    /// The empty one, of `fetch()`.
    None,
    Script,
    Image,
    Style,
    Json,
    Text,
    Document,
}

/// The parts of a request as who sends it reads them.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Sent {
    pub method: String,
    pub address: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<Vec<u8>>,
    pub mode: &'static str,
    pub credentials: &'static str,
    pub cache: &'static str,
    pub redirect: &'static str,
    pub integrity: String,
    pub destination: Destination,
    /// Whether it goes on where the page ends.
    pub keepalive: bool,
}

impl Sent {
    pub fn of(interpreter: &Interpreter<'_>, mem: &Mem, r: Ref<Request>) -> Sent {
        let (store, of) = (interpreter.store, mem.get(r));
        let text = |v| text::whole(store, mem, v).to_string();
        let how = of.how();
        Sent {
            method: text(of.method),
            address: text(of.address),
            headers: Headers::all(store, mem, of.headers),
            body: (of.body != Value::NULL).then(|| body::bytes(store, mem, of.body)),
            mode: MODES[usize::from(how.mode)],
            credentials: CREDENTIALS[usize::from(how.credentials)],
            cache: CACHES[usize::from(how.cache)],
            redirect: REDIRECTS[usize::from(how.redirect)],
            integrity: text(of.integrity),
            keepalive: of.keepalive != 0,
            destination: match of.purpose() {
                Use::Fetch | Use::Exchange | Use::Pauses | Use::Beacon => Destination::None,
                Use::Image | Use::LazyImage => Destination::Image,
                Use::Style | Use::BlockingStyle => Destination::Style,
                Use::JsonModule => Destination::Json,
                Use::TextModule => Destination::Text,
                Use::Navigation => Destination::Document,
                _ => Destination::Script,
            },
        }
    }
}

/// The same as the texts of the page.
pub struct Parts {
    pub method: Value,
    pub address: Value,
    /// Names and values.
    pub headers: Vec<(Value, Value)>,
    /// The bytes, as units.
    pub body: Option<Value>,
}

impl Parts {
    pub fn of(mem: &Mem, r: Ref<Request>) -> Parts {
        let of = mem.get(r);
        Parts {
            method: of.method,
            address: of.address,
            headers: Headers::pairs(mem, of.headers).collect(),
            body: Some(of.body).filter(|body| *body != Value::NULL),
        }
    }
}

/// The value of an image's size as `answer` takes it.
pub fn size(mem: &mut Mem, width: u32, height: u32) -> Value {
    let size = [width, height].map(|v| Value::number(f64::from(v)));
    let size = List::default().extend(mem, size);
    Row::value(Row::of(mem, size))
}
