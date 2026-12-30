//! What a page asks of outside: Fetch §2.2.5 Requests, for scripts, images and `fetch()` alike. A request goes to who runs the
//! page (`tasks::untold`) and waits for its answer, and what it was for goes on then.

use crate::address::{self, Resolved};
use crate::base64;
use crate::blob;
use crate::body;
use crate::caches;
use crate::caches::does::Done;
use crate::coming::{self, Coming};
use crate::estimate::{self, Weighs};
use crate::event_source;
use crate::exchange;
use crate::fonts;
use crate::frames;
use crate::headers::{Guard, Headers};
use crate::image;
use crate::imports;
use crate::indexed_db::{self, keeping};
use crate::links;
use crate::load_timing;
use crate::locks;
use crate::member::{Thread, web};
use crate::module;
use crate::picture_document;
use crate::player;
use crate::referrer;
use crate::script;
use crate::security_policy;
use crate::service_workers;
use crate::sheets;
use crate::source_set;
use crate::svg_files;
use crate::tasks;
use crate::visit::{Bounds, TextPiece};
use crate::web_socket::{self, Heard};
use crate::window;
use crate::worker;
use csp::sandbox::Flags;
use encoding::Encoding;
use media::{Facts, Pictures};
use mime_sniff::MimeType;
use renderer_dom::node::{self, Node};
use renderer_dom::{QName, Tree, attributes};
use renderer_heap::{Cells, List, Mem, Record, Ref, Value, record};
use renderer_html::encoding::Kind;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, Next, Step};
use renderer_js::object::{Row, tag};
use renderer_js::realm::Realm;
use renderer_js::store::{Name, Store};
use renderer_js::text;
use renderer_layout::style::Float;
use renderer_layout::tree::{Natural, Pictured};
use renderer_layout::unit::LayoutUnit;
use std::sync::Arc;
use url::{Url, percent};

record! {
    pub struct Request = 49 {
        /// A `Use`.
        purpose: u16,
        /// The number that its answer names, or 0 for one that was not sent.
        pub id: u32,
        /// The number that who runs the page gave it with its answer, from 1 on, and that of the document that asked: see
        /// `frames::number`.
        pub number: u32,
        pub document: u32,
        /// The realm that asked, in which its answer is taken.
        pub realm: Ref<Realm>,
        /// The element that asked, or none.
        pub element: Ref<Node>,
        /// The request of the style sheet or the script that names what is asked for, or none where the document itself does.
        pub by: Ref<Request>,
        /// The number of the request that left for it: its own, or that of the one whose answer it has.
        out: u32,
        /// Of what a page does with a socket, `Says`, packed.
        says: u32,
        /// The promise of `fetch()`, the XMLHttpRequest that sent it, or a hole.
        pub promise: Value,
        /// The module script that waits for it, or the classic one that came of it: `module::Script`, or a hole. Of one whose answer comes in
        /// pieces the row that `load_timing` made as that began.
        pub module: Value,
        pub method: Value,
        /// The serialized URL.
        pub address: Value,
        /// What the page wrote for it, or in the base element that it is resolved with, where an unknown has a part in that; else a hole.
        pub written: Value,
        pub headers: Ref<Headers>,
        /// The object that stands for the headers, once a script asked for it.
        pub headers_object: Value,
        /// Null, or the bytes: see `body`.
        pub body: Value,
        /// 1 for one that nobody is told of: the browser answers it itself (`here`), or it has the answer of another (`joins`), and
        /// `JOINED` while it waits for that.
        is_here: u32,
        /// Of one that was asked for ahead of its element (`ask_ahead`) what asked, an `Ahead`, and else 0.
        is_ahead: u32,
        /// Those that get this one's answer too.
        followers: List<Value>,
        /// The link elements that hear of its answer.
        pub links: List<Value>,
        /// The promises of decode() that an image keeps with its answer.
        pub decodes: List<Value>,
        /// "Keepalive": 1 for one that goes on where the page ends.
        pub keepalive: u16,
        /// 1 for that of an element's image which a style came to name as well.
        pub is_in_style: u16,
        /// `How`, packed, and `navigation` in what that has no use for.
        how: u32,
        /// The referrer policy that is stated for it, as a text, or a hole where what its element says is.
        pub policy: Value,
        /// §2.2.5 "referrer" of a Request object: an address, the empty text for "no-referrer", or a hole for "client". Of a
        /// frame's, once it is answered, `Reply::referrer`.
        pub referrer: Value,
        /// 1 once its body was read.
        pub is_used: u16,
        /// 1 for one of a module worker before that runs, which its owner asks for: HTML §8.1.4.2 "fetch a module worker script graph".
        is_owners: u16,
        /// 1 for an image that nobody waits for any more: its answer is for others that ask for the same.
        is_left: u16,
        /// 1 for a script that a parser put in the document: "parser metadata" is "parser-inserted".
        pub is_parsers: u16,
        /// "Cryptographic nonce metadata", or a hole.
        pub nonce: Value,
        pub integrity: Value,
        pub signal: Value,
        /// Of a navigation, a `Row` that has its `Aim`, of one that a service worker is asked the word of its "destination", and else a hole.
        aim: Value,
        /// The answer: a hole before it, null for a failure, else the `Row` of an image (`image`) or a `Reply`. True for
        /// a document that is not in this renderer, and for one there that is loaded. False: nobody waits for it any more.
        pub answer: Value,
        /// The body of its answer, where the head came before the rest.
        pub coming: Ref<Coming>,
        /// When it was sent, by the clock of the path.
        pub asked: f64,
    }
}

const JOINED: u32 = 2;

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
    /// HTML §4.6.7.21 Link type "stylesheet"; one of a link that the parser made, which scripts behind it wait for; and one of those that
    /// stand before the body, which the first picture waits for as well (§3.1.6 Render-blocking mechanism).
    Style,
    BlockingStyle,
    RenderBlockingStyle,
    /// HTML §8.1.4.2 "fetch a single module script", and one of JSON, of plain text or of a sheet.
    Module,
    JsonModule,
    TextModule,
    StyleModule,
    /// HTML §7.4.2 Navigating: another document for the page's place. Nothing of this one hears of the answer.
    Navigation,
    /// The same of a window that a service worker opens, of which nothing comes back.
    Window,
    /// The same for the place of a document in a frame, which is the request's element.
    Frame,
    /// No request: a document that another renderer shows in a frame, of which who runs the page says when it is loaded.
    FrameLoads,
    /// Fetch §5.6 fetch(), which nothing waits for but its promise.
    Fetch,
    /// XMLHttpRequest §3.5.6 send(), and one for which its script stands still.
    Exchange,
    Pauses,
    /// Beacon §3.1 sendBeacon(), whose answer nobody hears of.
    Beacon,
    /// The same of a violation: Content Security Policy §5.5.
    Report,
    /// HTML §4.6.7.17 Link type "prefetch", for the browser's cache.
    Prefetch,
    /// What only a preload asks for as yet.
    Font,
    Track,
    /// HTML §4.8.11.5 "resource fetch algorithm", of a video or a sound.
    Media,
    /// No request: a video that plays by itself once it is in view, which `rendering::waits_near` waits for.
    Shown,
    /// A sheet that another one names: see `imports`.
    Import,
    /// An image that a style names: see `shown`.
    Backdrop,
    /// The file that a `use` names: see `svg_files`.
    Drawing,
    /// WebSockets Standard §3.1 "establish a WebSocket connection", and no request but what the page does with the one of the request
    /// `sheet`: see `web_socket`.
    Socket,
    Says,
    /// HTML §9.2.2 The `EventSource` interface, whose answer comes in pieces: see `event_source`.
    Events,
    /// HTML §10.2.4 "run a worker", whose answer is the script of the one in `promise`: see `worker`.
    Worker,
    /// HTML §10.3.1 importScripts(), for which the script of a worker stands still.
    Imported,
    /// Service Workers §5.4: no request of a server's, but what a script does to its caches. See `caches`.
    Kept,
    /// The same of what it does to its service workers: see `service_workers`.
    Serves,
    /// The same of its databases: see `indexed_db`.
    Databases,
    /// The same of its locks: see `locks`.
    Locks,
    /// What its storage key keeps: see `estimate`.
    Weighs,
}

/// What a page does with a socket that is open, or with any request ([`Says::Drops`]).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Says {
    /// A message, whose bytes are the body.
    Text,
    Bytes,
    /// It begins the closing handshake with this code, and the body is the reason.
    Closes(Option<u16>),
    /// It wants no answer any more, or no connection that was not made yet.
    Drops,
}

impl Says {
    fn packed(self) -> u32 {
        match self {
            Says::Text => 1,
            Says::Bytes => 2,
            Says::Drops => 3,
            Says::Closes(None) => 4,
            Says::Closes(Some(code)) => 5 | u32::from(code) << 16,
        }
    }

    fn of(packed: u32) -> Option<Says> {
        Some(match packed & 0xFFFF {
            0 => return None,
            1 => Says::Text,
            2 => Says::Bytes,
            3 => Says::Drops,
            4 => Says::Closes(None),
            _ => Says::Closes(Some((packed >> 16) as u16)),
        })
    }
}

impl Use {
    pub fn is_style(self) -> bool {
        matches!(
            self,
            Use::Style | Use::BlockingStyle | Use::RenderBlockingStyle
        )
    }
}

const USES: [Use; 40] = [
    Use::Blocks,
    Use::Deferred,
    Use::Async,
    Use::Ordered,
    Use::Image,
    Use::LazyImage,
    Use::Style,
    Use::BlockingStyle,
    Use::RenderBlockingStyle,
    Use::Module,
    Use::JsonModule,
    Use::TextModule,
    Use::StyleModule,
    Use::Navigation,
    Use::Window,
    Use::Frame,
    Use::FrameLoads,
    Use::Fetch,
    Use::Exchange,
    Use::Pauses,
    Use::Beacon,
    Use::Report,
    Use::Prefetch,
    Use::Font,
    Use::Track,
    Use::Media,
    Use::Shown,
    Use::Import,
    Use::Backdrop,
    Use::Drawing,
    Use::Socket,
    Use::Says,
    Use::Events,
    Use::Worker,
    Use::Imported,
    Use::Kept,
    Use::Serves,
    Use::Databases,
    Use::Locks,
    Use::Weighs,
];

/// What record answers a request.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Gets {
    /// The `Response` of `body`.
    Reply,
    /// The `Row` of `image`.
    Image,
    /// That of `media`.
    Media,
}

impl Use {
    fn gets(self) -> Gets {
        match self {
            Use::Image | Use::LazyImage | Use::Backdrop => Gets::Image,
            Use::Media => Gets::Media,
            _ => Gets::Reply,
        }
    }

    /// Whether what is asked for the one serves the other: it is of one destination, and is read alike.
    fn is_like(self, other: Use) -> bool {
        let sort = |of: Use| match of {
            Use::Blocks | Use::Deferred | Use::Async | Use::Ordered => 1,
            Use::Image | Use::Backdrop => 2,
            Use::Module => 3,
            Use::JsonModule => 8,
            Use::StyleModule => 9,
            Use::Style | Use::BlockingStyle | Use::RenderBlockingStyle | Use::Import => 4,
            Use::Fetch | Use::Exchange => 5,
            Use::Font => 6,
            Use::Track => 7,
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

/// Local Network Access §2.1, behind the word that Chrome 159 has for none.
pub const SPACES: [&str; 4] = ["unknown", "public", "local", "loopback"];

/// §2.2.5 "mode", "credentials mode", "cache mode" and "redirect mode".
pub const MODES: [&str; 5] = ["navigate", "same-origin", "no-cors", "cors", "websocket"];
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
    pub const NAVIGATE: u8 = 0;
    pub const NO_CORS: u8 = 2;
    pub const CORS: u8 = 3;
    /// A credentials mode.
    pub const INCLUDE: u8 = 2;
    /// Redirect modes.
    pub const FOLLOW: u8 = 0;
    pub const MANUAL: u8 = 2;
    /// A cache mode, of a reload.
    pub const NO_CACHE: u8 = 3;
    /// What `fetch()` begins with.
    pub const FETCH: How = How {
        mode: How::CORS,
        credentials: 1,
        cache: 0,
        redirect: 0,
    };

    /// WebSockets Standard §3.1 "establish a WebSocket connection".
    pub const SOCKET: How = How {
        mode: 4,
        credentials: 2,
        cache: 1,
        redirect: 1,
    };

    /// HTML §9.2.2 The `EventSource` interface, without its credentials.
    pub const EVENTS: How = How {
        cache: 1,
        ..How::FETCH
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

impl Use {
    /// Whether what comes runs as a program of the page.
    pub fn runs(self) -> bool {
        use Use::{Async, Blocks, Deferred, Imported, Module, Ordered, Worker};
        matches!(
            self,
            Blocks | Deferred | Async | Ordered | Module | Worker | Imported
        )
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
            redirect: redirect & 0b11,
        }
    }

    /// Local Network Access §3.1.2 "target IP address space": a place of `SPACES`.
    pub fn target(&self) -> u8 {
        (self.how >> 26) as u8 & 0b11
    }

    pub fn set_target(&mut self, space: u8) {
        self.how = self.how & !(0b11 << 26) | u32::from(space) << 26;
    }

    /// Of one that a service worker is asked: 1 for a navigation that loads the document again, 2 for one within the session history.
    pub fn navigation(&self) -> u8 {
        (self.how >> 28) as u8
    }

    pub fn set_navigation(&mut self, which: u8) {
        self.how = self.how & 0x0fff_ffff | u32::from(which) << 28;
    }

    /// The number of the request that left for it, or none where the browser answered it itself.
    fn left(&self) -> Option<u32> {
        let is_own = self.is_here == 1 && self.out == self.id;
        (!is_own).then_some(self.out)
    }

    /// Whether it is the script of a module worker, or one that this imports before it runs.
    pub fn is_of_a_worker(&self) -> bool {
        self.is_owners != 0
    }

    /// §2.2.5 "destination" as a script reads it, or none for the empty one.
    pub fn destination(&self) -> Option<Value> {
        text::is_text(self.aim).then_some(self.aim)
    }

    pub fn set_destination(&mut self, word: Value) {
        self.aim = word;
    }

    /// It is that of the event of this number, which a service worker hears: `Sent::ahead_of`.
    pub fn set_ahead_of(&mut self, event: u32) {
        self.aim = Value::int(event as i32);
    }

    pub fn ahead_of(&self) -> Option<u32> {
        self.aim.as_int().map(|event| event as u32)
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
        let document = frames::number(interpreter, mem);
        let (r, new) = mem.make::<Request>(0);
        (new.purpose, new.address, new.how) = (Use::Fetch as u16, address, how.packed());
        (new.headers, new.headers_object, new.body) = (headers, Value::HOLE, Value::NULL);
        (new.promise, new.answer, new.signal) = (Value::HOLE, Value::HOLE, Value::NULL);
        (new.module, new.aim, new.written) = (Value::HOLE, Value::HOLE, Value::HOLE);
        new.nonce = Value::HOLE;
        new.method = Value::name(interpreter.store.name("GET").0);
        (new.integrity, new.policy, new.referrer) = (empty, Value::HOLE, Value::HOLE);
        new.realm = interpreter.realm;
        new.document = document;
        r
    }

    pub fn set_how(mem: &mut Mem, r: Ref<Request>, how: How) {
        let of = mem.edit(r);
        let target = of.target();
        of.how = how.packed();
        of.set_target(target);
    }
}

/// Where a window stands that a navigation makes: `NavigationPolicy` of Blink.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Disposition {
    /// In a tab in front of this one.
    #[default]
    Front,
    /// In a tab behind this one.
    Behind,
    /// In a window with tabs of its own.
    Window,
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
    /// Where the new window stands.
    pub stands: Disposition,
    /// The new window is a popup, which is to stand so.
    pub popup: Option<Bounds>,
    /// The referrer policy that the element states, or nothing.
    pub policy: String,
    /// HTML §4.6.6 Downloading resources: the document is kept as a file, of this name if it is one.
    pub download: Option<String>,
    /// The number of the window that gets the document, where its container is in another renderer (`others`), and else 0. Of what a frame asks for
    /// it is `FrameOf::goes`.
    pub other: u32,
    /// HTML §4.10.22.3 Form submission algorithm: a form is submitted by it.
    pub is_of_form: bool,
    /// The person followed a link by it.
    pub is_of_link: bool,
    /// What the container that sent its frame there forbade the document then, where one did.
    pub sandbox: Option<Flags>,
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
            Value::number(self.other.into()),
            Value::int(self.stands as i32),
            Value::boolean(self.is_of_form),
            Value::boolean(self.is_of_link),
            self.sandbox
                .map_or(Value::NULL, |of| Value::number(u32::from(of).into())),
        ];
        let bounds = self.popup.into_iter().flat_map(|of| {
            let size = of.size.map(f64::from);
            of.at.map(f64::from).into_iter().chain(size)
        });
        let cells = List::default().extend(mem, cells);
        let cells = cells.extend(mem, bounds.map(Value::number));
        let aim = Row::value(Row::of(mem, cells));
        mem.edit(r).aim = aim;
    }

    fn is_of_form(mem: &Mem, r: Ref<Request>) -> bool {
        let cells = *mem.get(Row::at(mem.get(r).aim)).cells;
        cells.get(mem, 7) == Some(Value::TRUE)
    }

    pub fn of(store: &Store, mem: &Mem, r: Ref<Request>) -> Aim {
        let cells = *mem.get(Row::at(mem.get(r).aim)).cells;
        let at = |i| cells.get(mem, i).expect("each part of an aim");
        let text = |v| text::whole(store, mem, v).to_string();
        let aim = Aim {
            replaces: at(0) == Value::TRUE,
            window: text(at(1)),
            is_alone: at(2) == Value::TRUE,
            stands: match at(6).as_int().expect("where it stands") {
                0 => Disposition::Front,
                1 => Disposition::Behind,
                _ => Disposition::Window,
            },
            popup: cells.get(mem, 10).map(|_| {
                let side = |i| at(i).as_number().expect("a side of a window");
                Bounds {
                    at: [10, 11].map(|i| side(i) as i32),
                    size: [12, 13].map(|i| side(i) as u32),
                }
            }),
            policy: text(at(3)),
            download: Some(at(4)).filter(|v| *v != Value::NULL).map(text),
            other: at(5).as_number().expect("the number of a window") as u32,
            is_of_form: at(7) == Value::TRUE,
            is_of_link: at(8) == Value::TRUE,
            sandbox: at(9).as_number().map(|of| Flags::held(of as u32)),
        };
        referrer::of_aim(mem, r, aim)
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
    /// Shared by all paths that it comes to.
    pub body: Arc<[u8]>,
    /// Whether a redirect led there.
    pub redirected: bool,
    pub kind: Filter,
    /// Which of [`Sent::guards`] an address behind a redirect did not match.
    pub violates: Vec<u32>,
    /// Nobody sent it: a path has it to see what the page does with one.
    pub is_made: bool,
    /// `document.referrer` of the document of a frame that it brings, if who runs the page says that.
    pub referrer: Option<String>,
    /// Of the document of a window that a script opened: its opener policy keeps it from the documents that the opener is among.
    pub is_apart: bool,
    /// The registration whose active worker serves that document.
    pub served: Option<Box<service_workers::Registration>>,
}

impl Reply {
    /// Whether RFC 9111 §5.2.2.5 "no-store" is said of it.
    pub fn is_alone(&self) -> bool {
        self.headers.iter().any(|(name, value)| {
            let mut words = value.split(',').map(str::trim);
            name.eq_ignore_ascii_case("cache-control")
                && words.any(|word| word.eq_ignore_ascii_case("no-store"))
        })
    }

    /// Fetch §3.5 "extract a MIME type", of one Content-Type alone, or an empty text.
    pub fn kind_of_content(&self) -> String {
        let mut kinds = self.headers.iter();
        let kind = kinds.find(|(name, _)| name.eq_ignore_ascii_case("content-type"));
        kind.map(|(_, value)| value.clone()).unwrap_or_default()
    }

    /// Whether its body is an SVG file where an image was asked for, which Chrome 159 goes by the type alone for.
    pub fn is_drawing(&self) -> bool {
        let kind = MimeType::parse(&self.kind_of_content());
        kind.is_some_and(|kind| kind.essence() == "image/svg+xml")
    }
}

/// How a page wants the answer to a request.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Wants {
    Whole,
    /// The head once it is there, and what comes behind it.
    Pieces,
    /// The same, where Chrome looks into the body for its type before it tells the head.
    Sniffed,
}

/// How an answer in pieces ended.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ends {
    Whole,
    /// The connection was not made, or was lost.
    Failed,
    /// It is a network error by a rule of Fetch's own, as the CORS check is.
    Refused,
}

/// What comes of a request that has more than one answer, one after another.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Comes {
    Socket(Heard),
    /// The head of a reply, without its body.
    Head(Reply),
    Bytes(Vec<u8>),
    Ends(Ends),
    /// Of the text of the page's own document. No request of the page waits for it.
    Markup(TextPiece<Name>),
    /// Of what the page hears of other renderers, as who runs it counts that. No request of the page waits for it.
    Told(u32),
    /// It is a network error since an address behind a redirect did not match these of [`Sent::guards`].
    Forbidden(Vec<u32>),
}

impl Comes {
    /// Whether nothing comes behind it.
    pub fn is_last(&self) -> bool {
        match self {
            Comes::Socket(heard) => heard.is_last(),
            Comes::Ends(_) | Comes::Forbidden(_) | Comes::Markup(TextPiece::End(_)) => true,
            Comes::Head(_) | Comes::Bytes(_) | Comes::Markup(_) | Comes::Told(_) => false,
        }
    }
}

/// "Type" of a response: what a page may see of it.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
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

/// Keeps what the page wrote as the address of a request, where an unknown has a part in it: see [`Request::written`].
pub fn keep_written(store: &Store, mem: &mut Mem, r: Ref<Request>, given: Value) {
    if text::has_parts(store, mem, given) {
        mem.edit(r).written = given;
    }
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
    let r = of_element(interpreter, mem, purpose, element, address, how)?;
    ask(interpreter, mem, r);
    Some(r)
}

/// The request for an element's address, which is not sent yet, or none where it is none.
pub fn of_element(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    purpose: Use,
    element: Ref<Node>,
    address: Value,
    how: How,
) -> Option<Ref<Request>> {
    let document = mem.get(element).owner();
    let store: &Store = interpreter.store;
    let base = address::of_base_element(store, mem, document, address);
    let mut written = [Some(address), base].into_iter().flatten();
    let written = written.find(|v| text::has_parts(store, mem, *v));
    let Resolved::Is(address) = address::resolve(interpreter, mem, document, address) else {
        return None;
    };
    let r = Request::new(interpreter, mem, address, how);
    let is_checked = !matches!(purpose, Use::Image | Use::LazyImage);
    let integrity = QName::plain(interpreter.store.name("integrity"));
    // A processing instruction that names a sheet has none.
    let is_checked = is_checked && mem.get(element).is_a(renderer_dom::Kind::Element);
    let integrity = is_checked.then(|| attributes::get(mem, element, integrity));
    let has_nonce = is_checked && !matches!(purpose, Use::Media | Use::Frame | Use::Shown);
    let nonce = has_nonce.then(|| security_policy::nonce_of(interpreter, mem, element));
    let new = mem.edit(r);
    (new.purpose, new.element) = (purpose as u16, element);
    new.integrity = integrity.flatten().unwrap_or(new.integrity);
    new.written = written.unwrap_or(Value::HOLE);
    new.nonce = nonce.flatten().unwrap_or(Value::HOLE);
    Some(r)
}

/// Asks for what will be needed, unless that is out already: HTML §13.2.8 "list of speculative fetch URLs" and §4.6.7.20 "map of
/// preloaded resources". Given are its integrity, its nonce and the referrer policy that is stated for it, or a hole for each. None for an
/// address that no server is asked for. `is_scanned`: no element asks as yet, so that no violation is reported, and what a policy blocks is
/// not asked for.
pub fn ask_ahead(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    purpose: Use,
    address: Value,
    how: How,
    ([integrity, nonce, policy], is_scanned): ([Value; 3], bool),
) -> Option<Ref<Request>> {
    let whole = text::whole(interpreter.store, mem, address).to_string();
    if !whole.starts_with("http:") && !whole.starts_with("https:") {
        return None;
    }
    let r = Request::new(interpreter, mem, address, how);
    let new = mem.edit(r);
    (new.purpose, new.integrity, new.policy) = (purpose as u16, integrity, policy);
    (new.nonce, new.is_parsers) = (nonce, 1);
    security_policy::upgrade(interpreter, mem, r);
    let all = tasks::of(interpreter, mem);
    if let Some(place) = place_ahead(interpreter, mem, r) {
        return mem.get(all).ahead.get(mem, place).map(request);
    }
    mem.edit(r).is_ahead = Ahead::Other as u32;
    match is_scanned {
        true if security_policy::blocks_ahead(interpreter, mem, r) => return None,
        true => send(interpreter, mem, r, false),
        false => ask(interpreter, mem, r),
    }
    let ahead = std::mem::take(&mut mem.edit(all).ahead).push(mem, value(r));
    mem.edit(all).ahead = ahead;
    Some(r)
}

/// What a request was made for that was sent ahead, as Resource Timing §4.3 asks: another thing, a link, or one of these for which the page is
/// not painted, a link or a script.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u32)]
pub enum Ahead {
    Other = 1,
    Link,
    BlockingLink,
    BlockingScript,
}

/// This is what the request that `ask_ahead` gave is for, where it was not made before for something else.
pub fn is_ahead_for(mem: &mut Mem, r: Ref<Request>, what: Ahead) {
    if mem.get(r).is_ahead == Ahead::Other as u32 {
        mem.edit(r).is_ahead = what as u32;
    }
}

pub fn ahead_for(mem: &Mem, r: Ref<Request>) -> Option<Ahead> {
    let all = [
        Ahead::Other,
        Ahead::Link,
        Ahead::BlockingLink,
        Ahead::BlockingScript,
    ];
    all.into_iter()
        .find(|what| *what as u32 == mem.get(r).is_ahead)
}

/// Where among those that were asked for ahead the one stands that asks for the same as this.
fn place_ahead(interpreter: &Interpreter<'_>, mem: &Mem, r: Ref<Request>) -> Option<u32> {
    let ahead = *mem.get(tasks::of(interpreter, mem)).ahead;
    let of = mem.get(r);
    let is_plain = of.body == Value::NULL && Headers::pairs(mem, of.headers).next().is_none();
    if ahead.is_empty() || of.is_ahead != 0 || !is_plain {
        return None;
    }
    let text = |v| text::whole(interpreter.store, mem, v);
    let is_it = |i: &u32| {
        let out = mem.get(request(ahead.get(mem, *i).expect("inside the list")));
        out.purpose().is_like(of.purpose())
            && out.how() == of.how()
            && text(out.address) == text(of.address)
            && text(out.integrity) == text(of.integrity)
            && text(out.method) == text(of.method)
    };
    (0..ahead.len()).find(is_it)
}

/// The request takes the answer of one that was asked for ahead, if one asks for the same: no one is told of it.
fn joins(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Request>) -> Option<Ref<Request>> {
    let place = place_ahead(interpreter, mem, r)?;
    let all = tasks::of(interpreter, mem);
    let ahead = *mem.get(all).ahead;
    let rest = (0..ahead.len()).filter(|i| *i != place);
    let rest: Vec<Value> = rest.filter_map(|i| ahead.get(mem, i)).collect();
    let rest = List::default().extend(mem, rest);
    mem.edit(all).ahead = rest;
    ahead.get(mem, place).map(request)
}

/// Whether the answer that the request will have is there: that of one that was asked for ahead.
pub fn is_known(interpreter: &Interpreter<'_>, mem: &Mem, r: Ref<Request>) -> bool {
    let requests = *mem.get(window::site(interpreter, mem)).requests;
    let out = requests.get(mem, mem.get(r).out - 1);
    let out = request(out.expect("each has its place by its number"));
    out != r && mem.get(out).answer != Value::HOLE
}

fn is_image(purpose: Use) -> bool {
    purpose.gets() == Gets::Image
}

/// Sends the request, unless a policy of its document blocks it, which is a network error.
pub fn ask(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Request>) {
    let is_blocked = by_its_client(interpreter, mem, r, |interpreter, mem| {
        security_policy::upgrade(interpreter, mem, r);
        security_policy::blocks(interpreter, mem, r)
    });
    send(interpreter, mem, r, is_blocked);
}

/// Runs this in the realm of its "client": the one that runs, or that of its worker's owner for one that the owner asks.
pub fn by_its_client<R>(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Request>,
    run: impl FnOnce(&mut Interpreter<'_>, &mut Mem) -> R,
) -> R {
    match client(interpreter, mem, r) {
        realm if realm == interpreter.realm => run(interpreter, mem),
        realm => frames::within(interpreter, mem, realm, run),
    }
}

pub fn client(interpreter: &Interpreter<'_>, mem: &Mem, r: Ref<Request>) -> Ref<Realm> {
    let worker = worker::of_realm(mem, interpreter.realm);
    let worker = worker.filter(|_| mem.get(r).is_owners != 0);
    worker.map_or(interpreter.realm, |of| worker::owner(mem, of))
}

/// `is_blocked`: it is not sent, and its answer is a network error.
pub fn send(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Request>, is_blocked: bool) {
    let site = window::site(interpreter, mem);
    let id = mem.get(site).requests.len() + 1;
    mem.edit(r).asked = interpreter.now(mem);
    mem.edit(r).id = id;
    let me = value(r);
    let is_image = is_image(mem.get(r).purpose());
    let out = (!is_blocked).then(|| joins(interpreter, mem, r)).flatten();
    let is_shared = is_image && !is_blocked;
    let out = out.or_else(|| is_shared.then(|| image::asked_by(interpreter, mem, r))?);
    if is_image {
        image::begins(interpreter, mem, r, out.is_none() && !is_blocked);
    }
    let mut is_joined = false;
    mem.edit(r).out = out.map_or(id, |out| mem.get(out).out);
    if let Some(out) = out {
        let followers = std::mem::take(&mut mem.edit(out).followers).push(mem, me);
        mem.edit(out).followers = followers;
        is_joined = mem.get(out).answer == Value::HOLE;
        mem.edit(r).is_here = if is_joined { JOINED } else { 1 };
    }
    let answer = match out {
        Some(out) => match mem.get(out).answer {
            Value::HOLE => None,
            answer if is_image => Some(image::part(interpreter, mem, (r, out), answer)),
            answer => Some(answer),
        },
        None if is_blocked => Some(Value::NULL),
        None if is_at_once(interpreter, mem, r) => {
            mem.edit(r).is_here = 1;
            None
        }
        None => here(interpreter, mem, r),
    };
    let purpose = mem.get(r).purpose();
    // Chrome 159 rejects a `fetch()` that a policy blocks at once.
    let is_refused = is_blocked && purpose == Use::Fetch;
    let stands_still = is_refused || matches!(purpose, Use::Pauses | Use::Imported);
    if let Some(answer) = answer.filter(|_| stands_still) {
        // No task runs before its script goes on.
        let of = mem.edit(r);
        (of.is_here, of.answer) = (1, answer);
        let requests = std::mem::take(&mut mem.edit(site).requests).push(mem, me);
        mem.edit(site).requests = requests;
        return;
    }
    if let Some(answer) = answer {
        mem.edit(r).is_here = 1;
        let machine = web(interpreter.store).answers;
        tasks::queue(
            interpreter,
            mem,
            machine,
            [Value::number(id.into()), answer],
        );
    }
    // Nothing of the page hears of what a navigation brings, and one that joined another is counted with that.
    let waits = u32::from(is_heard(mem, r) && !is_joined);
    let requests = std::mem::take(&mut mem.edit(site).requests).push(mem, me);
    let of = mem.edit(site);
    (of.requests, of.open) = (requests, of.open + waits);
}

/// A request that is not sent, for something of an element that comes to it by itself: it has a number and its answer.
pub fn noted(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    (purpose, element): (Use, Ref<Node>),
    address: Value,
    answer: Value,
) -> Ref<Request> {
    let r = Request::new(interpreter, mem, address, How::of_element(None));
    let site = window::site(interpreter, mem);
    let requests = mem.get(site).requests.len() + 1;
    let of = mem.edit(r);
    (of.purpose, of.element, of.answer) = (purpose as u16, element, answer);
    (of.id, of.out, of.is_here) = (requests, requests, 1);
    let requests = std::mem::take(&mut mem.edit(site).requests).push(mem, value(r));
    mem.edit(site).requests = requests;
    r
}

/// Whether `at_once` gives the answer: the sheet of a link that is in its address is there for the script that made the link.
fn is_at_once(interpreter: &Interpreter<'_>, mem: &Mem, r: Ref<Request>) -> bool {
    let of = mem.get(r);
    let is_sheet = matches!(
        of.purpose(),
        Use::Style | Use::BlockingStyle | Use::RenderBlockingStyle
    );
    is_sheet && {
        let address = text::whole(interpreter.store, mem, of.address);
        address.units().take(5).eq("data:".encode_utf16())
    }
}

/// Gives the element of a request that was just sent the sheet that is in its address. False for any other.
pub fn at_once(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Request>) -> bool {
    if mem.get(r).is_here != 1 || !is_at_once(interpreter, mem, r) {
        return false;
    }
    let answer = here(interpreter, mem, r).expect("the browser answers it");
    let id = mem.get(r).id;
    self::answer(interpreter, mem, id, answer);
    true
}

/// The owner of its worker asks for it, whose document has this number.
pub fn is_of_owner(mem: &mut Mem, r: Ref<Request>, document: u32) {
    let of = mem.edit(r);
    (of.is_owners, of.document) = (1, document);
}

/// Whether anything of the page waits for its answer.
fn is_heard(mem: &Mem, r: Ref<Request>) -> bool {
    !matches!(
        mem.get(r).purpose(),
        Use::Navigation | Use::Window | Use::Beacon | Use::Report | Use::Says
    )
}

/// Whether the browser answers it itself, or another one's answer is its own.
pub fn is_here(mem: &Mem, r: Ref<Request>) -> bool {
    mem.get(r).is_here != 0
}

/// Whether the page may not read what it was answered with: it was asked for without CORS, and of another origin.
pub fn is_foreign(interpreter: &Interpreter<'_>, mem: &Mem, r: Ref<Request>) -> bool {
    let of = mem.get(r);
    let mode = MODES[usize::from(of.how().mode)];
    let address = text::whole(interpreter.store, mem, of.address);
    let own = window::origin(interpreter, mem);
    let own = text::whole(interpreter.store, mem, own).to_string();
    mode != "cors" && !address::is_of_origin(&address.to_string(), &own)
}

/// Whether it was not sent, and its element still wants it.
pub fn is_waited_for(mem: &Mem, r: Ref<Request>) -> bool {
    let of = mem.get(r);
    of.id == 0 && of.answer == Value::HOLE && of.is_left == 0
}

/// Whether who runs the page is told of it.
pub fn is_told(mem: &Mem, r: Ref<Request>) -> bool {
    mem.get(r).is_here == 0
}

/// Fetch §4.3 "scheme fetch" of what the browser has itself: the answer to a request for a `blob:` or a `data:` address, null for a
/// network error, or none for another scheme.
fn here(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Request>) -> Option<Value> {
    let of = mem.get(r);
    let (purpose, has_body) = (of.purpose(), of.body != Value::NULL);
    let is_get = text::whole(interpreter.store, mem, of.method).to_string() == "GET";
    let address = text::whole(interpreter.store, mem, of.address).to_string();
    let (is_blob, is_data) = (address.starts_with("blob:"), address.starts_with("data:"));
    // The document of a `data:` address has an origin of its own, and so is none for a frame here. Nor is one that goes with its bytes.
    let is_far = is_data || has_body && is_get;
    let is_away = matches!(purpose, Use::Navigation | Use::Window | Use::FrameLoads)
        || purpose == Use::Frame && is_far;
    let is_image = matches!(purpose, Use::Image | Use::LazyImage);
    let own = is_image.then(|| picture_document::reply(interpreter, mem, r));
    let own = own.flatten();
    if own.is_none() && !(is_blob || is_data) || is_away {
        return None;
    }
    let reply = match is_blob {
        _ if own.is_some() => own,
        true => blob::reply(interpreter, mem, &address).filter(|_| is_get),
        false => of_data(&address),
    };
    let reads = interpreter.thread.downcast_ref::<Thread>();
    let reads = reads.and_then(|thread| thread.images.as_ref());
    Some(match reply {
        None => Value::NULL,
        Some(reply) if purpose.gets() == Gets::Image => {
            let drawn = reply.is_drawing().then(|| fragment_of(&address));
            let file = reads.and_then(|reads| reads.read(reply.body.to_vec(), drawn));
            let now = mem.get(interpreter.path).time;
            file.map_or(Value::NULL, |file| image(mem, &file, now))
        }
        // Chrome 159 has no words of a decoder for a file of no bytes.
        Some(reply) if purpose.gets() == Gets::Media && reply.body.is_empty() => Value::NULL,
        Some(reply) if purpose.gets() == Gets::Media => {
            let facts = reads.and_then(|reads| reads.played(&reply.body));
            media(mem, facts)
        }
        Some(reply) => body::reply(interpreter, mem, &reply),
    })
}

/// The bytes of a request that the browser answers itself, which was sent just now.
pub fn file_here(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Request>,
) -> Option<Arc<[u8]>> {
    if mem.get(r).is_here != 1 {
        return None;
    }
    let address = text::whole(interpreter.store, mem, mem.get(r).address).to_string();
    let reply = match address.starts_with("data:") {
        true => of_data(&address),
        false => blob::reply(interpreter, mem, &address),
    };
    reply.map(|reply| reply.body)
}

/// What is behind the first `#` of an address.
pub fn fragment_of(address: &str) -> &str {
    address.split_once('#').map_or("", |(_, fragment)| fragment)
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
    let kind = match MimeType::parse(&whole) {
        Some(_) => whole,
        None => "text/plain;charset=US-ASCII".to_owned(),
    };
    Some(Reply {
        url: address.to_owned(),
        status: 200,
        status_text: "OK".to_owned(),
        headers: vec![("content-type".to_owned(), kind)],
        body: body.into(),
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

/// The request that a value is, if it is one.
pub fn of_value(mem: &Mem, v: Value) -> Option<Ref<Request>> {
    let r = v.as_handle::<{ tag::STATE }, Request>()?;
    (mem.kind_of(r) == Request::KIND).then_some(r)
}

pub fn value(r: Ref<Request>) -> Value {
    Value::handle::<{ tag::STATE }, _>(r)
}

/// The bytes of a message that a socket sent are told, and nobody needs them any more.
pub fn is_said(mem: &mut Mem, r: Ref<Request>) {
    mem.edit(r).body = Value::NULL;
}

/// Nobody waits for the answer of the request any more, and who sends it is told so. The answer of an image is for others that ask for
/// the same.
pub fn cancel(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Request>) {
    let is_out = is_open(mem, r) && mem.get(r).id != 0 && is_told(mem, r);
    if is_out && mem.get(r).purpose() != Use::Image {
        load_timing::gives_up(interpreter, mem, r);
    }
    if is_left(interpreter, mem, r) {
        does(interpreter, mem, r, Says::Drops, Value::NULL);
    }
}

/// The same as the document that asked for it goes away, which one whose "keepalive" is set outlives.
pub fn orphans(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Request>) {
    if is_left(interpreter, mem, r) && mem.get(r).keepalive == 0 {
        does(interpreter, mem, r, Says::Drops, Value::NULL);
    }
}

/// Whether the page waits for its answer.
pub fn is_open(mem: &Mem, r: Ref<Request>) -> bool {
    let of = mem.get(r);
    // One that waits for another's of the same address has what that comes to.
    is_heard(mem, r) && of.answer == Value::HOLE && of.is_left == 0 && of.is_here != JOINED
}

/// It ends as if the network had failed, though its reply had begun, and who sends it is told so, but for one whose "keepalive" is set.
pub fn fails(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Request>) {
    let of = mem.get(r);
    let (id, is_out) = (of.id, of.id != 0 && is_told(mem, r));
    let is_images = matches!(of.purpose(), Use::Image | Use::LazyImage);
    if is_out && !is_images && of.keepalive == 0 {
        does(interpreter, mem, r, Says::Drops, Value::NULL);
    }
    let how = match mem.get(r).purpose() {
        Use::Events => Ends::Refused,
        Use::Fetch if !mem.get(r).coming.is_none() => Ends::Failed,
        _ => return answer(interpreter, mem, id, Value::NULL),
    };
    hears(interpreter, mem, id, &Comes::Ends(how));
}

/// Its answer is taken by nobody any more. Whether who sends it is to end it.
fn is_left(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Request>) -> bool {
    let of = mem.get(r);
    if of.answer != Value::HOLE || of.is_left != 0 || !is_heard(mem, r) {
        return false;
    }
    let of = mem.edit(r);
    let is_images = matches!(of.purpose(), Use::Image | Use::LazyImage);
    match is_images {
        true => of.is_left = 1,
        false => of.answer = Value::FALSE,
    }
    let (is_out, is_joined) = (of.id != 0, of.is_here == JOINED);
    if is_out && !is_joined {
        let site = window::site(interpreter, mem);
        mem.edit(site).open -= 1;
    }
    is_out && !is_images && is_told(mem, r)
}

/// Has who runs the page hear what the page does with the request `r`. A message over a socket has no method: `SEND` tells it from the
/// opening in what is said of a page's requests.
pub fn does(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Request>,
    says: Says,
    bytes: Value,
) {
    let of = mem.get(r);
    let new = Request::new(interpreter, mem, of.address, of.how());
    let of = mem.edit(new);
    of.set_purpose(Use::Says);
    of.method = Value::name(interpreter.store.name("SEND").0);
    (of.by, of.body) = (r, bytes);
    of.says = says.packed();
    ask(interpreter, mem, new);
}

/// The request of the page with this number, or none for 0.
pub fn by_number(interpreter: &Interpreter<'_>, mem: &Mem, number: u32) -> Ref<Request> {
    let all = *mem.get(window::site(interpreter, mem)).requests;
    let found = number.checked_sub(1).and_then(|at| all.get(mem, at));
    found.map_or(Ref::NONE, request)
}

/// Whether who asked hears of the head of the reply before all of it is there: `fetch()`, but where its bytes are checked first.
pub fn goes_on_by_head(interpreter: &Interpreter<'_>, mem: &Mem, id: u32) -> bool {
    let of = mem.get(by_number(interpreter, mem, id));
    of.purpose() == Use::Fetch && text::len(interpreter.store, mem, of.integrity) == 0
}

/// The realm that made the request of the page with this number, in which its answer is taken. `realm`: any of the page's.
pub fn realm_of(mem: &Mem, realm: Ref<Realm>, number: u32) -> Ref<Realm> {
    let site = mem.get(window::of_realm(mem, realm)).site;
    let found = mem.get(site).requests.get(mem, number - 1);
    let found = found.expect("an answer names a request that was made");
    mem.get(request(found)).realm
}

/// Whether a link that waits for this answer hears `load`: of what `fetch()` is to have at any status.
pub fn is_good(mem: &Mem, r: Ref<Request>, answer: Value) -> bool {
    match mem.get(r).purpose() {
        _ if answer == Value::NULL => false,
        Use::Fetch => true,
        purpose if purpose.gets() != Gets::Reply => true,
        _ => body::is_ok(mem, body::of(answer)),
    }
}

/// Who runs the page names it so: a document that it brings has that number, and this referrer.
pub fn numbered(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    id: u32,
    number: u32,
    referrer: Option<&str>,
) {
    let all = *mem.get(window::site(interpreter, mem)).requests;
    let me = all.get(mem, id - 1);
    let me = me.expect("an answer names a request that was made");
    let of = mem.edit(request(me));
    if of.purpose() != Use::FrameLoads {
        of.number = number;
    }
    if let Some(referrer) = referrer.filter(|_| of.purpose() == Use::Frame) {
        of.referrer = Value::name(interpreter.store.name(referrer).0);
    }
}

/// The document that this request brings stands in a group of its own, by its opener policy.
pub fn is_apart(interpreter: &Interpreter<'_>, mem: &mut Mem, id: u32) {
    let r = by_number(interpreter, mem, id);
    let mut aim = Aim::of(interpreter.store, mem, r);
    aim.is_alone = true;
    aim.give(interpreter.store, mem, r);
}

/// The request of this number was answered: with the `Row` of an image (`image`), with a reply (`body::reply`), or with
/// null. The document of a frame that is in another renderer: with true.
pub fn answer(interpreter: &mut Interpreter<'_>, mem: &mut Mem, id: u32, answer: Value) {
    let found = *mem.get(window::site(interpreter, mem)).requests;
    let me = found.get(mem, id - 1);
    let me = me.expect("an answer names a request that was made");
    let (home, realm) = (interpreter.realm, mem.get(request(me)).realm);
    interpreter.enter_realm(mem, realm);
    take(interpreter, mem, me, answer);
    interpreter.enter_realm(mem, home);
}

/// This came of what the page does to its caches by the request of this number.
pub fn kept(interpreter: &mut Interpreter<'_>, mem: &mut Mem, id: u32, done: &Done) {
    let r = by_number(interpreter, mem, id);
    if mem.get(r).answer != Value::HOLE {
        return;
    }
    answer(interpreter, mem, id, Value::TRUE);
    let realm = mem.get(r).realm;
    frames::within(interpreter, mem, realm, |interpreter, mem| {
        caches::does_done(interpreter, mem, r, done);
    });
}

/// This came of what the page does to its databases by the request of this number.
pub fn database_did(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    id: u32,
    done: &indexed_db::does::Done,
) {
    let r = by_number(interpreter, mem, id);
    if mem.get(r).answer != Value::HOLE {
        return;
    }
    answer(interpreter, mem, id, Value::TRUE);
    let realm = mem.get(r).realm;
    frames::within(interpreter, mem, realm, |interpreter, mem| {
        keeping::did(interpreter, mem, r, done);
    });
}

/// This came of what the page does to its locks by the request of this number.
pub fn lock_did(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    id: u32,
    done: &locks::does::Done,
) {
    let r = by_number(interpreter, mem, id);
    if mem.get(r).answer != Value::HOLE {
        return;
    }
    answer(interpreter, mem, id, Value::TRUE);
    let realm = mem.get(r).realm;
    frames::within(interpreter, mem, realm, |interpreter, mem| {
        locks::did(interpreter, mem, r, done);
    });
}

/// Asks who runs the page for something of a storage key: `Own`. `what`: the cells of the `Row` that it has for its `module`.
pub fn asks_own(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    purpose: Use,
    address: &str,
    what: impl IntoIterator<Item = Value>,
) {
    let cells = List::default().extend(mem, what);
    let cells = Row::value(Row::of(mem, cells));
    let address = Value::name(interpreter.store.name(address).0);
    let how = How {
        mode: How::SAME_ORIGIN,
        ..How::FETCH
    };
    let r = Request::new(interpreter, mem, address, how);
    let new = mem.edit(r);
    new.set_purpose(purpose);
    new.module = cells;
    send(interpreter, mem, r, false);
}

/// So much its storage key keeps, which the page asked for by the request of this number.
pub fn weighed(interpreter: &mut Interpreter<'_>, mem: &mut Mem, id: u32, of: Weighs) {
    let r = by_number(interpreter, mem, id);
    if mem.get(r).answer != Value::HOLE {
        return;
    }
    answer(interpreter, mem, id, Value::TRUE);
    let realm = mem.get(r).realm;
    frames::within(interpreter, mem, realm, |interpreter, mem| {
        estimate::did(interpreter, mem, r, of);
    });
}

/// This came of what the page does to its service workers by the request of this number.
pub fn served(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    id: u32,
    done: &service_workers::Done,
) {
    let r = by_number(interpreter, mem, id);
    if mem.get(r).answer != Value::HOLE {
        return;
    }
    let realm = mem.get(r).realm;
    frames::within(interpreter, mem, realm, |interpreter, mem| {
        service_workers::acts::did(interpreter, mem, r, done);
    });
    answer(interpreter, mem, id, Value::TRUE);
}

/// Which of [`Sent::guards`] the request of this number violated behind a redirect: said before its answer.
pub fn violated(interpreter: &mut Interpreter<'_>, mem: &mut Mem, id: u32, which: &[u32]) {
    let r = by_number(interpreter, mem, id);
    let (home, realm) = (interpreter.realm, mem.get(r).realm);
    interpreter.enter_realm(mem, realm);
    security_policy::violated(interpreter, mem, r, which);
    interpreter.enter_realm(mem, home);
}

/// This comes of the request of this number, which has more than one answer.
pub fn hears(interpreter: &mut Interpreter<'_>, mem: &mut Mem, id: u32, comes: &Comes) {
    let r = by_number(interpreter, mem, id);
    if mem.get(r).answer != Value::HOLE {
        return;
    }
    let (home, realm) = (interpreter.realm, mem.get(r).realm);
    interpreter.enter_realm(mem, realm);
    let refused = Comes::Ends(Ends::Refused);
    let comes = match comes {
        Comes::Forbidden(which) => {
            security_policy::violated(interpreter, mem, r, which);
            &refused
        }
        Comes::Head(reply) => {
            security_policy::violated(interpreter, mem, r, &reply.violates);
            comes
        }
        comes => comes,
    };
    match comes {
        Comes::Socket(heard) => web_socket::hears(interpreter, mem, r, heard),
        comes if mem.get(r).purpose() != Use::Events => {
            if !reads(interpreter, mem, r, comes) {
                take(interpreter, mem, value(r), Value::NULL);
                return interpreter.enter_realm(mem, home);
            }
        }
        Comes::Head(reply) => event_source::begins(interpreter, mem, r, reply),
        Comes::Bytes(bytes) => event_source::goes_on(interpreter, mem, r, bytes),
        Comes::Ends(how) => event_source::ends(interpreter, mem, r, *how),
        Comes::Markup(_) | Comes::Told(_) => unreachable!("it is for no request of the page"),
        Comes::Forbidden(_) => unreachable!("told as what it ends with"),
    }
    if comes.is_last() {
        mem.edit(r).answer = Value::TRUE;
        let site = window::site(interpreter, mem);
        mem.edit(site).open -= 1;
    }
    interpreter.enter_realm(mem, home);
}

/// The same of one of `fetch()` or of an XMLHttpRequest. Whether it has an answer: a request that ends without a head failed, and so did an
/// XMLHttpRequest whose reply was cut off.
fn reads(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Request>, comes: &Comes) -> bool {
    let is_exchange = mem.get(r).purpose() == Use::Exchange;
    let body = mem.get(r).coming.some();
    match comes {
        Comes::Socket(_) | Comes::Markup(_) | Comes::Told(_) | Comes::Forbidden(_) => {
            unreachable!("not what comes of a reply")
        }
        Comes::Head(head) => {
            let response = body::begins(interpreter, mem, head, r);
            if is_exchange {
                exchange::begins(interpreter, mem, r, response);
            } else {
                let fetched = web(interpreter.store).fetched;
                tasks::queue(interpreter, mem, fetched, [value(r), response]);
            }
        }
        Comes::Bytes(bytes) => {
            let body = body.expect("no byte is told of a reply that no script may read");
            coming::goes_on(interpreter, mem, body, bytes);
            if is_exchange {
                let to = mem.get(body).length;
                coming::takes(interpreter, mem, body, to);
                exchange::goes_on(interpreter, mem, r);
            }
        }
        Comes::Ends(how) => {
            if let Some(body) = body {
                coming::ends(interpreter, mem, body, *how);
            }
            if *how != Ends::Whole && (is_exchange || body.is_none()) {
                return false;
            }
            if is_exchange {
                exchange::ends(interpreter, mem, r);
            }
        }
    }
    true
}

/// The same in the realm that asked.
fn take(interpreter: &mut Interpreter<'_>, mem: &mut Mem, me: Value, answer: Value) {
    let (site, r) = (window::site(interpreter, mem), request(me));
    if mem.get(r).answer != Value::HOLE {
        return;
    }
    if let Some(record) = answer.as_handle::<{ tag::STATE }, Row>() {
        let (is_row, purpose) = (mem.kind_of(record) == Row::KIND, mem.get(r).purpose());
        assert!(
            is_row == (purpose.gets() != Gets::Reply),
            "a request for {purpose:?} wants {:?} and has another record",
            purpose.gets()
        );
    }
    if !is_heard(mem, r) {
        mem.edit(r).answer = answer;
        return;
    }
    mem.edit(site).open -= u32::from(mem.get(r).is_left == 0);
    if is_image(mem.get(r).purpose()) {
        image::list(interpreter, mem, r, answer);
    }
    let is_scripts = matches!(
        mem.get(r).purpose(),
        Use::Fetch | Use::Exchange | Use::Pauses
    );
    if is_scripts && answer != Value::NULL {
        match is_told(mem, r) {
            true => body::is_for_scripts(interpreter.store, mem, body::of(answer), r),
            false => {
                let out = by_number(interpreter, mem, mem.get(r).out);
                let number = mem.get(out).number;
                mem.edit(body::of(answer)).by_request = number;
            }
        }
    }
    let links = std::mem::take(&mut mem.edit(r).links);
    if !links.is_empty() {
        let is_good = is_good(mem, r, answer);
        links::tell_all(interpreter, mem, links, is_good);
    }
    if mem.get(r).is_ahead != 0 {
        mem.edit(r).answer = answer;
        return answers_all(interpreter, mem, r, answer);
    }
    match mem.get(r).purpose() {
        Use::Fetch => {
            mem.edit(r).answer = answer;
            let fetched = web(interpreter.store).fetched;
            tasks::queue(interpreter, mem, fetched, [me, answer]);
        }
        Use::Navigation
        | Use::Window
        | Use::Beacon
        | Use::Report
        | Use::Shown
        | Use::Says
        | Use::Socket => {
            unreachable!("nothing waits for its answer")
        }
        Use::Events => {
            mem.edit(r).answer = answer;
            let answer = (answer != Value::NULL).then(|| body::of(answer));
            event_source::answered(interpreter, mem, r, answer);
        }
        Use::Media => {
            mem.edit(r).answer = answer;
            player::answered(interpreter, mem, r);
        }
        Use::Font if mem.get(r).promise != Value::HOLE => {
            mem.edit(r).answer = answer;
            let is_good = is_good(mem, r, answer) && fonts::is_one(interpreter.store, mem, answer);
            fonts::answered(interpreter, mem, r, is_good);
        }
        Use::Kept => {
            mem.edit(r).answer = answer;
            caches::answered(interpreter, mem, r, answer);
        }
        Use::Databases => {
            mem.edit(r).answer = answer;
            // `database_did` has what came of it. Else who runs the page keeps no databases.
            if answer != Value::TRUE {
                keeping::did(interpreter, mem, r, &indexed_db::does::Done::Apart);
            }
        }
        Use::Locks => {
            mem.edit(r).answer = answer;
            if answer != Value::TRUE {
                locks::did(interpreter, mem, r, &locks::does::Done::Apart);
            }
        }
        Use::Weighs => {
            mem.edit(r).answer = answer;
            if answer != Value::TRUE {
                estimate::did(interpreter, mem, r, Weighs::NOTHING);
            }
        }
        Use::Serves => {
            mem.edit(r).answer = answer;
            // Nobody had anything to say of it.
            if answer == Value::NULL {
                let done = service_workers::Done::Apart;
                service_workers::acts::did(interpreter, mem, r, &done);
            }
        }
        Use::Prefetch | Use::Font | Use::Track => mem.edit(r).answer = answer,
        Use::Pauses | Use::Imported => mem.edit(r).answer = answer,
        Use::Worker => {
            mem.edit(r).answer = answer;
            worker::answered(interpreter, mem, r);
        }
        Use::Exchange => {
            mem.edit(r).answer = answer;
            exchange::answered(interpreter, mem, r);
        }
        Use::Module | Use::JsonModule | Use::TextModule | Use::StyleModule => {
            mem.edit(r).answer = answer;
            module::answered(interpreter, mem, r, answer);
        }
        Use::Image | Use::LazyImage => {
            mem.edit(r).answer = answer;
            if mem.get(r).is_in_style != 0 {
                image::is_in_style(interpreter, mem);
            }
            if mem.get(r).is_left == 0 {
                image::answered(interpreter, mem, r);
                tasks::queue(interpreter, mem, web(interpreter.store).loaded, [me]);
            }
            answers_all(interpreter, mem, r, answer);
        }
        Use::Backdrop => {
            mem.edit(r).answer = answer;
            image::style_answered(interpreter, mem, r);
            answers_all(interpreter, mem, r, answer);
        }
        Use::Drawing => {
            mem.edit(r).answer = answer;
            svg_files::answered(interpreter, mem, r);
        }
        Use::Frame => {
            mem.edit(r).answer = answer;
            frames::answered(interpreter, mem, r);
        }
        Use::FrameLoads => {
            mem.edit(r).answer = answer;
            frames::is_loaded(interpreter, mem, r);
        }
        Use::Import => imports::answered(interpreter, mem, r, answer),
        Use::Style | Use::BlockingStyle | Use::RenderBlockingStyle => {
            sheets::answered(interpreter, mem, r, answer);
            imports::begins(interpreter, mem, r);
        }
        _ => {
            let reply = (answer != Value::NULL).then(|| body::of(answer));
            let reply = reply.filter(|reply| body::is_taken(mem, *reply));
            if let Some(reply) = reply {
                let script = module::classic(interpreter, mem, r, reply);
                mem.edit(r).module = script;
            }
            mem.edit(r).answer = reply.map_or(Value::NULL, |reply| {
                let around = Some(encoding_for(interpreter, mem, r));
                body::text_of(interpreter.store, mem, reply, Kind::Text, around).0
            });
            script::answered(interpreter, mem, me);
        }
    }
}

/// HTML §4.12.1.1 step 25 "encoding" of a script and §4.2.4 that of a link: what the element's `charset` says, or else the document's.
pub fn encoding_for(interpreter: &Interpreter<'_>, mem: &Mem, r: Ref<Request>) -> Encoding {
    let Some(element) = mem.get(r).element.some() else {
        return node::encoding(mem, window::document(interpreter, mem));
    };
    let store = interpreter.store;
    // The processing instruction of a sheet has none.
    let is_element = mem.get(element).is_a(renderer_dom::Kind::Element);
    let get = || attributes::get(mem, element, QName::plain(store.name("charset")));
    let label = is_element.then(get).flatten();
    let label = label.map(|label| text::whole(store, mem, label).to_string());
    match label.filter(|label| !label.is_empty()) {
        // Chrome 159 takes one that names none for windows-1252.
        Some(label) => Encoding::of_label(&label).unwrap_or(Encoding::WINDOWS_1252),
        None => node::encoding(mem, mem.get(element).owner()),
    }
}

/// Gives the answer to those that asked for the same meanwhile.
fn answers_all(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Request>, answer: Value) {
    let followers = std::mem::take(&mut mem.edit(r).followers);
    for follower in Vec::from_iter(followers.iter(mem)) {
        let follower = request(follower);
        let of = mem.edit(follower);
        if of.answer != Value::HOLE || of.is_left != 0 {
            continue;
        }
        debug_assert_eq!(of.is_here, JOINED, "it waits for the one it joined");
        of.is_here = 1;
        let (id, site) = (of.id, window::site(interpreter, mem));
        mem.edit(site).open += 1;
        let answer = match is_image(mem.get(follower).purpose()) {
            true => image::part(interpreter, mem, (follower, r), answer),
            false => answer,
        };
        self::answer(interpreter, mem, id, answer);
    }
}

/// Whether it is for an image that its element has of a source set.
fn is_of_set(interpreter: &Interpreter<'_>, mem: &Mem, r: Ref<Request>) -> bool {
    let element = mem.get(r).element.some();
    element.is_some_and(|element| source_set::is_used(interpreter, mem, element))
}

/// §2.2.5 "destination", of the requests that a page makes.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Destination {
    /// The empty one, of `fetch()`.
    None,
    Script,
    Image,
    /// The same, with the initiator "imageset".
    ImageSet,
    /// That of an image, of a file whose elements the page shows itself.
    Drawing,
    Style,
    Json,
    Text,
    Font,
    Track,
    Document,
    Frame,
    Audio,
    Video,
    /// The empty one, of a WebSocket.
    Socket,
    /// The empty one, of an EventSource.
    Events,
    Worker,
    SharedWorker,
    Report,
    ServiceWorker,
    /// None: what it asks is in `Sent::own`, or `Sent::ahead_of`.
    Own,
}

impl Destination {
    /// Whether its answer is a picture, and not the file.
    pub fn is_image(self) -> bool {
        matches!(self, Destination::Image | Destination::ImageSet)
    }
}

/// What the page asks of who runs it and of no server.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Own {
    /// What it does to its caches.
    Caches(caches::does::Does),
    /// The same of its service workers.
    Workers(service_workers::Does),
    Databases(indexed_db::does::Does),
    Locks(locks::does::Does),
    /// How much its storage key keeps.
    Weighs,
}

/// Who asks, of those that are one document to who sends it: HTML §10.2.4 Processing model, steps "set up a worker environment settings
/// object", for a worker whose script does not come over the network.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Client {
    /// The document, or a worker that is one of its own.
    Itself,
    /// A worker of a `blob:` address, which has the origin of the document and no referrer.
    Blob,
    /// A worker whose origin is no one else's.
    Data,
    /// The document of a frame at such an address as that of `Blob`.
    Frame,
}

/// The words of a directive that judges an address behind a redirect: see `csp::Guard`.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct SourceGuard {
    pub is_enforced: bool,
    pub words: String,
    pub own: String,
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
    /// What the policies of who asks still have to say of the addresses that redirects lead to.
    pub guards: Vec<SourceGuard>,
    pub destination: Destination,
    /// The number of the request that brought the style sheet or the module script that names this one: its address is the referrer.
    pub by: Option<u32>,
    /// §2.2.5 "referrer policy", where the page states one for this request, and else nothing.
    pub policy: &'static str,
    /// §2.2.5 "initiator" is "prefetch".
    pub is_prefetch: bool,
    /// Whether it goes on where the page ends.
    pub keepalive: bool,
    /// One of `SPACES`.
    pub target: &'static str,
    /// The number of the document that asks: see `frames::number`.
    pub document: u32,
    pub client: Client,
    /// Of the document of a frame.
    pub frame: Option<FrameOf>,
    /// The number of the request for a document that another renderer has, where nothing is asked for but when that is loaded: 0 for a
    /// request.
    pub loads: u32,
    /// Of what the page does with a socket or another request, the number of that by the page's own count, and what it is.
    pub says: Option<(u32, Says)>,
    pub own: Option<Own>,
    /// Of a service worker: the number of the event whose own request this is, sent beside it: Service Workers §3.6.
    pub ahead_of: Option<u32>,
    /// §2.2.5 "referrer", where a script named another than its document.
    pub referrer: Option<String>,
    pub wants: Wants,
}

/// What the container of a frame and its navigation say of the document that comes: HTML §7.4.2.2 "navigate".
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct FrameOf {
    /// The number of its window: see `others`.
    pub window: u32,
    /// §7.3.1 "target name".
    pub name: String,
    /// What its attribute `sandbox` forbids the document, and what stands around it in this renderer.
    pub sandbox: Flags,
    /// The attribute `allow`, whether there is one `allowfullscreen`, and the "declared origin" of Permissions Policy, or nothing for one that is
    /// no one else's.
    pub allow: String,
    pub allows_full_screen: bool,
    pub declared: String,
    pub replaces: bool,
    /// The number by which who runs the page has the navigation, where one of another renderer began it, and else 0: see `frames::goes`.
    pub goes: u32,
}

impl FrameOf {
    fn of(interpreter: &Interpreter<'_>, mem: &Mem, r: Ref<Request>) -> FrameOf {
        let (store, element) = (interpreter.store, mem.get(r).element);
        let attribute = |name| {
            let element = element.some()?;
            let v = script::attribute_of(interpreter, mem, element, name)?;
            Some(text::whole(store, mem, v).to_string())
        };
        let aim = Aim::of(store, mem, r);
        let frame = frames::asking(interpreter, mem, r);
        FrameOf {
            window: frame.map_or(0, |frame| mem.get(frame).number),
            name: aim.window,
            sandbox: frame.map_or(Flags::NONE, |frame| frames::next_flags(mem, frame)),
            allow: attribute("allow").unwrap_or_default(),
            allows_full_screen: attribute("allowfullscreen").is_some(),
            declared: match frame.map_or(Value::HOLE, |frame| mem.get(frame).declared) {
                Value::HOLE => String::new(),
                declared => text::whole(store, mem, declared).to_string(),
            },
            replaces: aim.replaces,
            goes: aim.other,
        }
    }
}

impl Sent {
    /// The navigation that brings the page its own document, for who runs it.
    pub fn of_page(address: &str) -> Sent {
        Sent {
            method: "GET".to_owned(),
            address: address.to_owned(),
            headers: Vec::new(),
            body: None,
            mode: MODES[usize::from(How::NAVIGATE)],
            credentials: CREDENTIALS[2],
            cache: CACHES[0],
            redirect: REDIRECTS[0],
            integrity: String::new(),
            destination: Destination::Document,
            by: None,
            policy: "",
            is_prefetch: false,
            keepalive: false,
            target: SPACES[0],
            document: 0,
            client: Client::Itself,
            frame: None,
            guards: Vec::new(),
            loads: 0,
            says: None,
            own: None,
            ahead_of: None,
            referrer: None,
            wants: Wants::Pieces,
        }
    }

    /// Whether the document that a frame asks for is none for the renderer of a page at this address: it is of another origin, or `sandbox`
    /// gives it one of its own. It is said by who runs the page, and this is for one that has no zone beside it.
    pub fn is_far(&self, page: &str) -> bool {
        let sandbox = self.frame.as_ref().map_or(Flags::NONE, |of| of.sandbox);
        let origin = |address: &str| {
            let url = Url::parse(address, None)?;
            Some(url.origin().to_string()).filter(|origin| origin != "null")
        };
        let own = origin(&self.address);
        sandbox.is_alone() || own.is_none() || own != origin(page)
    }

    pub fn of(interpreter: &Interpreter<'_>, mem: &Mem, r: Ref<Request>) -> Sent {
        let (store, of) = (interpreter.store, mem.get(r));
        let text = |v| text::whole(store, mem, v).to_string();
        let how = of.how();
        let empty = Value::name(renderer_js::store::Name::EMPTY.0);
        let by = match of.purpose() {
            Use::Says => None,
            _ => of.by.some().and_then(|by| mem.get(by).left()),
        };
        debug_assert!(
            by.is_none() || mem.get(of.by).answer != Value::HOLE,
            "what names a request was read, so it came"
        );
        let asker = match worker::of_realm(mem, of.realm) {
            Some(r) if of.is_owners != 0 => worker::owner(mem, r),
            _ => of.realm,
        };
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
            target: SPACES[usize::from(of.target())],
            document: of.document,
            client: match worker::of_realm(mem, asker) {
                Some(r) => worker::client(store, mem, r),
                None if window::is_of_blob(interpreter, mem, asker) => Client::Frame,
                None => Client::Itself,
            },
            frame: (of.purpose() == Use::Frame).then(|| FrameOf::of(interpreter, mem, r)),
            loads: match of.purpose() {
                Use::FrameLoads => of.number,
                _ => 0,
            },
            by,
            // What the browser had itself has an address of no server, which is no referrer.
            policy: match by.is_none() && !of.by.is_none() && of.purpose() != Use::Says {
                true => "no-referrer",
                false if of.referrer == empty => "no-referrer",
                false => referrer::of(interpreter, mem, r),
            },
            says: Says::of(of.says).map(|says| (mem.get(of.by).id, says)),
            is_prefetch: of.purpose() == Use::Prefetch,
            own: caches::of_request(store, mem, r)
                .map(Own::Caches)
                .or_else(|| service_workers::acts::of_request(store, mem, r).map(Own::Workers))
                .or_else(|| keeping::of_request(interpreter, mem, r).map(Own::Databases))
                .or_else(|| locks::of_request(interpreter, mem, r).map(Own::Locks))
                .or_else(|| (of.purpose() == Use::Weighs).then_some(Own::Weighs)),
            ahead_of: of.ahead_of(),
            referrer: (of.purpose() == Use::Fetch)
                .then_some(of.referrer)
                .filter(|of| ![Value::HOLE, empty].contains(of))
                .map(text),
            guards: security_policy::guards(interpreter, mem, r),
            wants: match of.purpose() {
                Use::Events => Wants::Pieces,
                _ if of.is_ahead != 0 => Wants::Whole,
                // Fetch §4.1 Main fetch: a body whose integrity is checked is read whole before anybody hears of the head.
                Use::Fetch if goes_on_by_head(interpreter, mem, of.id) => Wants::Pieces,
                Use::Exchange => Wants::Sniffed,
                _ => Wants::Whole,
            },
            destination: match of.purpose() {
                Use::Fetch if of.ahead_of().is_some() => Destination::Own,
                Use::Fetch | Use::Exchange | Use::Pauses | Use::Beacon | Use::Prefetch => {
                    Destination::None
                }
                Use::Report => Destination::Report,
                Use::Kept | Use::Serves | Use::Databases | Use::Locks | Use::Weighs => {
                    Destination::Own
                }
                Use::Socket | Use::Says => Destination::Socket,
                Use::Events => Destination::Events,
                Use::Worker => worker::destination(mem, worker::for_whom(mem, r)),
                Use::Font => Destination::Font,
                Use::Track => Destination::Track,
                Use::Image | Use::LazyImage if is_of_set(interpreter, mem, r) => {
                    Destination::ImageSet
                }
                Use::Image | Use::LazyImage | Use::Backdrop => Destination::Image,
                Use::Drawing => Destination::Drawing,
                Use::Style
                | Use::BlockingStyle
                | Use::RenderBlockingStyle
                | Use::Import
                | Use::StyleModule => Destination::Style,
                Use::JsonModule => Destination::Json,
                Use::TextModule => Destination::Text,
                Use::Navigation | Use::Window => Destination::Document,
                Use::Frame if of.element.is_none() => Destination::Document,
                Use::Frame | Use::FrameLoads => Destination::Frame,
                Use::Media if player::is_video(mem, of.element) => Destination::Video,
                Use::Media => Destination::Audio,
                Use::Module if of.is_owners != 0 => {
                    let r = worker::of_realm(mem, of.realm);
                    worker::destination(mem, r.expect("its owner asks for it"))
                }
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
    /// See [`Request::written`].
    pub written: Option<Value>,
    /// It asks for another document in place of the page's, as a link does. The submission of a form is none of these.
    pub is_page: bool,
}

impl Parts {
    pub fn of(mem: &Mem, r: Ref<Request>) -> Parts {
        let of = mem.get(r);
        let is_page = match of.purpose() {
            Use::Navigation => !Aim::is_of_form(mem, r),
            // Of a window that a script opened, and not of a frame.
            Use::Frame => of.element.is_none() && !Aim::is_of_form(mem, r),
            purpose => purpose == Use::Window,
        };
        Parts {
            method: of.method,
            address: of.address,
            headers: Headers::pairs(mem, of.headers).collect(),
            body: Some(of.body).filter(|body| *body != Value::NULL),
            written: Some(of.written).filter(|v| *v != Value::HOLE),
            is_page,
        }
    }
}

/// What a file of sound or video says of itself, as `answer` takes it: its width and height, 0 without pictures, at `LENGTH` how many seconds it has,
/// at `SOUND` whether it has any, and at `PICTURES` how those are coded, or null. None for a file that is none.
pub fn media(mem: &mut Mem, facts: Option<Facts>) -> Value {
    let mut all = List::default();
    if let Some(of) = facts {
        let [width, height] = of.size.unwrap_or_default().map(f64::from);
        let facts = [width, height, of.duration].map(Value::number);
        let pictures = of.pictures.map_or(Value::NULL, |of| Value::int(of as i32));
        let others = [Value::boolean(of.has_sound), pictures];
        all = all.extend(mem, facts.into_iter().chain(others));
    }
    Row::value(Row::of(mem, all))
}

pub const LENGTH: u32 = 2;
pub const SOUND: u32 = 3;
const PICTURES: u32 = 4;

/// How the pictures of a file are coded, by what `media` made of it.
pub fn pictures(mem: &Mem, facts: Ref<Row>) -> Option<Pictures> {
    let said = mem
        .get(facts)
        .cells
        .get(mem, PICTURES)
        .and_then(Value::as_int);
    let all = [Pictures::H264, Pictures::Vp8, Pictures::Vp9, Pictures::Av1];
    all.into_iter().find(|of| said == Some(*of as i32))
}

/// An image that came.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct ImageFile {
    /// css-images-3 §4.1 "concrete object size", where nothing says one.
    pub size: [f64; 2],
    /// By which who draws the page knows it.
    pub name: u32,
    pub bytes: u64,
    /// Its answer says `no-store`: another document asks for itself.
    pub is_alone: bool,
    /// Of one that is drawn in any size.
    pub sides: Option<Sides>,
}

/// css-images-3 §4.1 "natural dimensions" of a drawing: the sides that it says, and its width over its height.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Sides {
    pub size: [Option<f32>; 2],
    pub ratio: Option<f32>,
}

impl ImageFile {
    pub fn of(size: [u32; 2], name: u32) -> ImageFile {
        ImageFile {
            size: size.map(f64::from),
            name,
            bytes: 0,
            is_alone: false,
            sides: None,
        }
    }

    /// The same as layout has it.
    pub fn natural(&self) -> Natural {
        let whole = self.size.map(|side| Some(side as f32));
        let size = self.sides.map_or(whole, |sides| sides.size);
        let ratio = self.sides.and_then(|sides| sides.ratio);
        Natural {
            shows: Pictured::Image(self.name),
            ratio: ratio.map(|ratio| Float::of(ratio.into())),
            ..Natural::of(size.map(|side| side.map(LayoutUnit::of)))
        }
    }

    /// Of the cells that [`image`] made.
    pub fn read(mem: &Mem, cells: Cells<Value>) -> ImageFile {
        let number = |i| cells.get(mem, i).and_then(Value::as_number);
        let said = |i| number(i).map(|v| v as f32);
        ImageFile {
            size: [0, 1].map(|i| number(i).expect("an image has a size")),
            name: number(2).expect("an image has a name") as u32,
            bytes: number(3).expect("its file has a length") as u64,
            is_alone: cells.get(mem, 5) == Some(Value::TRUE),
            sides: (cells.len() > 6).then(|| Sides {
                size: [said(6), said(7)],
                ratio: said(8),
            }),
        }
    }

    /// What an element shows that has the answer to this request: the image of its file, or for a video no picture as large as that. None
    /// while there is no answer, or for a file that is no image.
    pub fn of_answer(mem: &Mem, r: Ref<Request>) -> Option<ImageFile> {
        let answer = mem.get(r.some()?).answer;
        let cells = *mem.get(answer.as_handle::<{ tag::STATE }, Row>()?).cells;
        if mem.get(r).purpose() != Use::Media {
            return Some(ImageFile::read(mem, cells));
        }
        let side = |i| cells.get(mem, i).and_then(Value::as_number);
        Some(ImageFile {
            size: [side(0)?, side(1)?],
            name: 0,
            bytes: 0,
            is_alone: false,
            sides: None,
        })
    }

    /// When it was there, by the clock of the path that had it.
    pub fn loaded(mem: &Mem, cells: Cells<Value>) -> f64 {
        let time = cells.get(mem, 4).and_then(Value::as_number);
        time.expect("it came at some time")
    }
}

/// The value of an image as `answer` takes it: its size, its name, how many bytes its file has, when it came and whether it is `alone`, and of
/// a drawing its natural dimensions, null for one that it has not.
pub fn image(mem: &mut Mem, file: &ImageFile, loaded: f64) -> Value {
    let ImageFile {
        size: [width, height],
        name,
        bytes,
        is_alone,
        sides,
    } = *file;
    let all = [width, height, name.into(), bytes as f64, loaded];
    let mut all = all.map(Value::number).to_vec();
    all.push(Value::boolean(is_alone));
    if let Some(Sides {
        size: [width, height],
        ratio,
    }) = sides
    {
        let said = |v: Option<f32>| v.map_or(Value::NULL, |v| Value::number(v.into()));
        all.extend([width, height, ratio].map(said));
    }
    let cells = List::default().extend(mem, all);
    Row::value(Row::of(mem, cells))
}
