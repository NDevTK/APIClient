//! What who shows a page gives it when it opens, and what of it that one hears: Chromium's `CommitNavigationParams` and
//! `LocalFrameHost`, as far as they are built.

use crate::auxiliary;
use crate::caches::{self, does::Change};
use crate::channel;
use crate::context_menu;
use crate::cookie;
use crate::drag;
use crate::editing::composition::{self, Composes};
use crate::editing::{clipboard, clipboard_promise, text_finder};
use crate::file_chooser;
use crate::frames::{self, Frame};
use crate::fullscreen;
use crate::history::{self, Steps};
use crate::indexed_db::{self, keeping};
use crate::kept;
use crate::keys;
use crate::load_timing;
use crate::loading;
use crate::locks;
use crate::member::{thread, web};
use crate::others::{self, Became, Does, From, Post};
use crate::own_page;
use crate::page_focus;
use crate::permissions_policy;
use crate::picker;
use crate::player;
use crate::pointer;
use crate::refresh;
use crate::reporting;
use crate::root::{self, Around};
use crate::saving::Piece;
use crate::security_policy;
use crate::service_workers;
use crate::shared_worker;
use crate::simple_dialog;
use crate::storage::{self, Kind};
use crate::tasks;
use crate::window;
use csp::sandbox::Flags;
use encoding::Encoding;
use raster::image::Pixels;
use renderer_dom::node::{self, Node};
use renderer_heap::{Mem, Ref, Value};
use renderer_js::date::Person;
use renderer_js::interpret::Interpreter;

/// What a page finds. Its default is a page of no address that was never there before.
#[derive(Clone, Copy, Debug, Default)]
pub struct Visit<'a> {
    /// What `window.name`, `document.referrer` and `location` with its parts hold, by these names. Parts that are not given are
    /// those of `location.href`.
    pub sources: &'a [(&'a str, &'a str)],
    /// The essence of the type that its bytes are of, one that `loading::Comes` has a document for, or nothing for `text/html`.
    pub kind: &'a str,
    /// The bytes that came where that is a picture, whose document has no text.
    pub file: &'a [u8],
    /// A set-cookie-string for each cookie that a script may see, the first created first.
    pub cookies: &'a [&'a str],
    /// The items of `localStorage` and of `sessionStorage`.
    pub local: &'a [(&'a str, &'a str)],
    pub session: &'a [(&'a str, &'a str)],
    pub entry: Entry<'a>,
    /// The value of the header `Refresh`, or nothing.
    pub refresh: &'a str,
    /// The status of its response, or 0 for one that none brought.
    pub status: u32,
    /// Its headers that state Content Security Policies, each with whether it is one to enforce.
    pub policies: &'a [(bool, &'a str)],
    /// The value of its header `Permissions-Policy`, or nothing.
    pub permissions: &'a str,
    /// What the person allows the site of the page.
    pub permits: Permits,
    /// The values of its header `Reporting-Endpoints`, or nothing.
    pub endpoints: &'a str,
    pub browser: Browser<'a>,
    pub window: Window,
    /// When it opens, in milliseconds since 1970, or none for the interpreter's own time.
    pub time: Option<f64>,
    /// What its random numbers are drawn from, or none for the interpreter's own seed: Math.random's, and by a key that nothing of
    /// those says `crypto`'s.
    pub seed: Option<u64>,
    pub secret: Option<[u64; 4]>,
    /// Whether nothing on its path is unknown, so that no question is asked.
    pub is_plain: bool,
    /// Whether who opened the page has no hold on its window, for whoever says what a page of another origin can do to it.
    pub is_apart: bool,
    /// See `window::is_isolated`.
    pub is_isolated: bool,
    /// See `window::may_open`.
    pub opens_freely: bool,
    /// What its bytes were in.
    pub encoding: Encoding,
    /// The worker that it is there for, where no script is to see the document.
    pub stands: Option<shared_worker::Stands<'a>>,
    /// The same of a service worker.
    pub runs: Option<&'a service_workers::Runs>,
    /// The registration whose active worker serves the document.
    pub served: Option<&'a service_workers::Registration>,
    /// What is around it, where a frame of another renderer shows it.
    pub within: Option<Around<'a>>,
    /// The other windows that it can reach, each as it is there, and who opened its own.
    pub others: &'a [Became],
    pub by: Navigated<'a>,
    /// How large its text was, where all of it is there.
    pub sizes: Sizes,
}

/// The navigation that led to a document.
#[derive(Clone, Copy, Debug, Default)]
pub struct Navigated<'a> {
    /// How many milliseconds it began before the document did.
    pub lead: f64,
    pub how: NavigationType,
    /// None where no request brought it.
    pub timing: Option<&'a Timing>,
}

/// Navigation Timing §4.4 "NavigationTimingType".
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[repr(u8)]
pub enum NavigationType {
    #[default]
    Navigates = 0,
    Reloads,
    Traverses,
}

/// When the parts of a request were done, in milliseconds since it was asked for, and 0 for what a page has as 0: see `load_timing`.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Timing {
    pub redirects: u32,
    pub redirect: [f64; 2],
    pub fetch: f64,
    pub lookup: [f64; 2],
    pub connect: [f64; 2],
    pub secure: f64,
    pub request: f64,
    pub response: f64,
    pub interim: f64,
    pub head: f64,
    pub protocol: String,
    /// `deliveryType`: empty for what a server sent.
    pub delivery: &'static str,
    /// When a service worker was asked for it.
    pub worker: f64,
    pub routed: Routed,
    /// The headers `Content-Encoding` and `Server-Timing`.
    pub encoding: String,
    pub server: String,
}

/// What the static routes of a service worker came to for a request.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Routed {
    pub evaluated: f64,
    pub looked: f64,
    /// Words of RouterSourceEnum: the source that a route names, and the one that had the answer.
    pub matched: &'static str,
    pub by: &'static str,
}

/// What the page may know of how the answer to a request of its came.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Load {
    /// None of one that its server does not allow it to.
    pub timing: Option<Timing>,
    /// `Timing::worker` and `Timing::routed` where that is none.
    pub worker: f64,
    pub routed: Routed,
    /// The essence of its type and its status, or nothing.
    pub kind: String,
    pub status: u32,
    pub sizes: Sizes,
}

/// How many bytes a body had before its codings, and behind them.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Sizes {
    pub encoded: u64,
    pub decoded: u64,
}

/// The next of a text that comes in pieces, or its end.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TextPiece<T> {
    Text(T),
    End(Sizes),
}

impl<T> TextPiece<T> {
    pub fn map<U>(self, of: impl FnOnce(T) -> U) -> TextPiece<U> {
        match self {
            TextPiece::Text(text) => TextPiece::Text(of(text)),
            TextPiece::End(sizes) => TextPiece::End(sizes),
        }
    }
}

/// What the page can ask of the browser and the machine, which is also what the browser's requests say.
#[derive(Clone, Copy, Debug)]
pub struct Browser<'a> {
    /// `navigator.userAgent` and `navigator.platform`.
    pub user_agent: &'a str,
    pub platform: &'a str,
    /// `navigator.languages`, the most preferred first, which is never none.
    pub languages: &'a [&'a str],
    /// The IANA name of the machine's time zone.
    pub time_zone: &'a str,
    pub hints: Hints<'a>,
}

/// `navigator.userAgentData`: User-Agent Client Hints §3.
#[derive(Clone, Copy, Debug)]
pub struct Hints<'a> {
    /// Each with its version and its full version.
    pub brands: &'a [[&'a str; 3]],
    pub full_version: &'a str,
    pub platform: &'a str,
    pub platform_version: &'a str,
    pub architecture: &'a str,
    pub bitness: &'a str,
    pub model: &'a str,
    /// With a space between two.
    pub form_factors: &'a str,
    pub mobile: bool,
    pub wow64: bool,
}

impl Default for Hints<'_> {
    fn default() -> Self {
        Hints {
            brands: &[
                ["Chromium", "159", "159.0.8154.112"],
                ["Not/A)Brand", "8", "8.0.0.0"],
            ],
            full_version: "159.0.8154.112",
            platform: "Linux",
            platform_version: "",
            architecture: "x86",
            bitness: "64",
            model: "",
            form_factors: "Desktop",
            mobile: false,
            wow64: false,
        }
    }
}

/// Chrome 159 on Linux, where who opens the page states none.
impl Default for Browser<'_> {
    fn default() -> Self {
        Browser {
            user_agent: "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/159.0.0.0 Safari/537.36",
            platform: "Linux x86_64",
            languages: &renderer_layout::drawing::LANGUAGES,
            time_zone: "UTC",
            hints: Hints::default(),
        }
    }
}

/// How large the page's window is, in pixels of the screen, and the browser's around it and the screen, in CSS pixels at no zoom.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Window {
    pub view: [u32; 2],
    /// `devicePixelRatio`: how many pixels of the screen a CSS pixel is wide, by the screen's own scale and what the person zoomed to.
    pub zoom: f64,
    /// The first of these alone: how many pixels of the screen one of its own is wide.
    pub scale: f64,
    /// Those of the browser's window.
    pub bounds: Bounds,
    pub screen: [u32; 2],
    /// mediaqueries-5 §11.5: the person asks for the dark scheme.
    pub prefers_dark: bool,
    pub owner: Framing,
    /// See `visibility`.
    pub is_hidden: bool,
    /// HTML §7.2.2.5 "Script access to browser interface elements": it has no bars.
    pub is_popup: bool,
    /// mediaqueries-5 §5.7 "display-mode": it has the whole screen, by the page or by the person.
    pub is_full: bool,
}

/// What the person said when a site asked them for something.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Permitted {
    /// Nothing yet: they are to be asked.
    #[default]
    Asks,
    Allowed,
    Blocked,
}

impl Permitted {
    pub fn of(number: u16) -> Permitted {
        let all = [Permitted::Asks, Permitted::Allowed, Permitted::Blocked];
        all[usize::from(number)]
    }
}

/// That of each thing that a site asks for.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Permits {
    pub clipboard_read: Permitted,
    pub local_network: Permitted,
    pub loopback_network: Permitted,
}

impl Permits {
    /// By its name: Permissions §3.3 "powerful feature".
    pub fn named(&self, name: &str) -> Option<Permitted> {
        match name {
            "clipboard-read" => Some(self.clipboard_read),
            "local-network" => Some(self.local_network),
            "loopback-network" => Some(self.loopback_network),
            _ => None,
        }
    }

    pub fn packed(self) -> u16 {
        let [first, second, third] = [
            self.clipboard_read,
            self.local_network,
            self.loopback_network,
        ]
        .map(|of| of as u16);
        first | second << 2 | third << 4
    }

    pub fn of(packed: u16) -> Permits {
        let at = |place: u16| Permitted::of(packed >> (2 * place) & 0b11);
        Permits {
            clipboard_read: at(0),
            local_network: at(1),
            loopback_network: at(2),
        }
    }
}

/// A window's place on the screen and its size, in CSS pixels.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Bounds {
    pub at: [i32; 2],
    pub size: [u32; 2],
}

/// What a document in a frame has of its container: Blink's FrameOwnerProperties.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Framing {
    /// It is of the dark scheme.
    pub is_dark: bool,
    /// See `frames::has_bars` and `frames::margins`.
    pub has_bars: bool,
    pub margins: [Option<u32>; 2],
}

impl Framing {
    /// That of a page.
    pub const NONE: Framing = Framing {
        is_dark: false,
        has_bars: true,
        margins: [None; 2],
    };
}

impl Window {
    /// How large what shows the page is in its own pixels.
    pub fn viewport(&self) -> [f64; 2] {
        self.view.map(|side| f64::from(side) / self.zoom)
    }
}

impl Default for Window {
    fn default() -> Window {
        Window {
            view: [1280, 720],
            zoom: 1.0,
            scale: 1.0,
            bounds: Bounds {
                at: [0, 0],
                size: [1280, 807],
            },
            screen: [1920, 1080],
            prefers_dark: false,
            owner: Framing::NONE,
            is_hidden: false,
            is_popup: false,
            is_full: false,
        }
    }
}

/// Pointer Events 4 §11.1 MouseEvent interface, of what the person does. `at` and a wheel's way come in pixels of the screen, and the window that hears of it
/// has them in its own: see `pointer::held`. The other two are in CSS pixels at no zoom.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Pointer {
    /// Who runs the page knows it by this: see `Happened::Passes` and `Happened::LeavesWheel`.
    pub number: u32,
    pub act: Act,
    pub at: [f64; 2],
    pub screen: [f64; 2],
    /// How far it came since the last one.
    pub moved: [f64; 2],
    /// `buttons` behind the act.
    pub buttons: u32,
    pub keys: Keys,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act {
    Move,
    /// It went out of the window.
    Leave,
    /// `button`, and how many presses there were in a row with this one.
    Press(u32, u32),
    Release(u32, u32),
    /// `deltaX` and `deltaY`, in pixels, and how far that scrolls.
    Wheel([f64; 2], [f64; 2]),
    /// It is there though it did not move: what it comes into or goes out of by that hears of it, and nothing of a move.
    Over,
    /// A drag goes on over the window, goes out of it, or ends there: see `Changed::Dragged`.
    Drag,
    DragLeave,
    Drop,
}

/// The keys that change what another one or the pointer does, which are down.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Keys {
    pub alt: bool,
    pub control: bool,
    pub meta: bool,
    pub shift: bool,
}

/// UI Events §3.5.1 Interface KeyboardEvent, of a key that the person presses or lets go.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Key<'a> {
    /// See `Happened::LeavesKey`.
    pub act: u32,
    pub is_down: bool,
    pub key: &'a str,
    pub code: &'a str,
    /// `keyCode` and `location`.
    pub number: u32,
    pub location: u32,
    pub repeats: bool,
    /// What it types, a carriage return for Enter, or nothing.
    pub text: &'a str,
    pub keys: Keys,
}

/// HTML §7.4.1.1: the "session history entry" that the page is opened at.
#[derive(Clone, Copy, Debug, Default)]
pub struct Entry<'a> {
    /// Its states and names, as [`Happened::Entry`] gave them, or nothing for one that has none yet: see `history::tells`.
    pub state: &'a [u8],
    /// How many entries of other documents are before and behind it.
    pub before: u32,
    pub behind: u32,
}

/// What who runs the page has it do for a traversal of its history: HTML §7.4.6.1 Updating the traversable. The windows are named by their
/// numbers.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Goes {
    /// The document goes so many of its own entries on, to the one of this address, with its states and names as [`Entry::state`] has them.
    Within {
        window: u32,
        delta: i32,
        address: String,
        state: Vec<u8>,
        /// Which of all entries of the page that is.
        at: u32,
    },
    /// The next document of this frame stands at an entry with these.
    Frame { window: u32, state: Vec<u8> },
    /// The frame goes to an `about:` address, whose document has this markup.
    Blank {
        window: u32,
        address: String,
        markup: Vec<u8>,
        is_first: bool,
    },
}

impl<'a> Visit<'a> {
    pub fn of(sources: &'a [(&'a str, &'a str)]) -> Visit<'a> {
        Visit {
            sources,
            ..Visit::default()
        }
    }
}

/// How an entry of the session history came to be the active one.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum How {
    /// Behind the one that was, and those that were there are gone.
    Pushed,
    Replaced,
    /// So many entries on, or back.
    Went(i32),
}

impl How {
    pub fn of(replaces: bool) -> How {
        if replaces { How::Replaced } else { How::Pushed }
    }
}

/// What a page did that who shows it has to know of.
#[derive(Clone, PartialEq, Debug)]
pub enum Happened {
    /// `document.title` is another.
    Title(String),
    /// The page's icon is another: its address, or nothing for a page that has none.
    Icon(String),
    /// The page's document has this address now, and these states and names, without a new document.
    Entry {
        address: String,
        state: Vec<u8>,
        how: How,
    },
    /// Its DOMContentLoaded event and its load event were fired.
    ContentLoaded,
    Loaded,
    /// The pointer looks so where it is now: one of css-ui-4 §5.1.1's keywords, but `auto`. Said at each act of it.
    Cursor(&'static str),
    /// A script has the window of its popup stand so: see `window_features`.
    Places(Bounds),
    /// What is under the pointer from now on leads there and has these words, each empty for none.
    Under {
        link: String,
        title: String,
    },
    /// This goes to the system's clipboard. What the page says of it is no leave: who runs it knows whether the person did something in the
    /// page just now.
    Copies(Copied),
    /// A script wants to read the system's clipboard, under this number: who runs the page asks the person, and answers with
    /// `Changed::Reads`.
    ReadsClipboard(u32),
    /// To the search of this number: how many places there are, and which the person is at, from 1 on, or 0.
    Found {
        number: u32,
        count: u32,
        active: u32,
    },
    /// The menu of the browser is asked for: see `context_menu`.
    Menu(context_menu::Asked),
    /// A script set a cookie by this set-cookie-string.
    Cookie(String),
    /// A script stands still for the person's answer to a dialog with this text, and of a prompt with what is written there at first.
    Asks {
        number: u32,
        kind: simple_dialog::Kind,
        said: String,
        first: String,
    },
    /// The page has the person keep a file whose bytes it has itself.
    Saves(Piece),
    /// The answer to `Changed::AsksToLeave`: whether the person is to be asked first.
    MayLeave(bool),
    /// A script wrote an item, or took it away where there is no value, or all items where there is no key.
    Stored {
        kind: Kind,
        key: Option<String>,
        value: Option<String>,
    },
    /// No frame shows any more what the request of this number led to in another renderer.
    FrameGone(u32),
    /// The frame that shows it has a content box of this size and with this `Window::zoom` from now on, and gives what it shows this, with whether the dark scheme is asked
    /// for: first as it begins to.
    FrameSized(u32, window::Framed, (Framing, bool)),
    /// A frame shows a document at an `about:` address with this markup, for which nobody was asked.
    FrameStands {
        window: u32,
        address: String,
        markup: Vec<u8>,
        replaces: bool,
    },
    /// A window of a frame is there, or gone, or a window of the page has another name.
    Windows(Became),
    /// A message goes to a window of another renderer.
    Posts(Post),
    /// This window has the focus now. `is_left`: whether what had it in the document of the one before is to have it no more.
    Focuses {
        window: u32,
        is_left: bool,
    },
    /// A script closes this window, which is a tab's.
    Closes(u32),
    /// The page let the keydown of this `Key::act` go, and had no use of its own for it.
    LeavesKey(u32),
    /// The page did all that it does by the keydown of this `Key::act`.
    HadKey(u32),
    /// The page came to the `Changed::Pings` of this number.
    HadPing(u32),
    /// To the `Changed::FrameSettles` of this number: a `FrameSized` came before where the window has another size.
    FrameSettled(u32),
    /// An element of the document asks for the screen behind an act of the person, or the document gives it back. `Changed::Fills` is the answer
    /// to the asking of this number.
    Fills(bool, u32),
    /// No listener held back this turn of the wheel, by its `Pointer::number`, which came with Ctrl: nothing in the page goes by it.
    LeavesWheel(u32),
    /// The document of a frame has all that the pointer does until its last button is up, or no more than what is over it.
    Captures(bool),
    /// The document of the page's own window, or of one whose container is in another renderer, is loaded no further.
    Stops,
    /// The wheel was turned by so many pixels over the document, whose container is in another renderer and which has no use for it.
    Turns([f64; 2]),
    /// The person drags something of the page from here on: each type with its text, the type of each file, what of `data_transfer::effect` the page allows for it, where it
    /// stands in the window, left, top, width and height, and where the pointer is.
    Drags {
        texts: Vec<[String; 2]>,
        files: Vec<String>,
        allowed: u32,
        area: Option<[f64; 4]>,
        at: [f64; 2],
    },
    /// What a drag does where it is by the act of this number, as one of `data_transfer::effect`.
    DragIs {
        act: u32,
        effect: u32,
    },
    /// A link that fell by the act of this number is to be opened: see `drag::opens`.
    DropOpens(u32),
    /// The act of this number is for the document that another renderer has in this window, at this place of the container's content box.
    /// `enters`: it was not over it before. `leaves`: it is over it no more.
    Passes {
        act: u32,
        window: u32,
        at: [f64; 2],
        enters: bool,
        leaves: bool,
    },
    /// Tab goes on into this window of another renderer, or behind one whose container is there, or before them where it goes back.
    Tabs {
        window: u32,
        is_on: bool,
    },
    /// What a script did with a port whose other end is in another renderer.
    Port(Does),
    /// A SharedWorker was made, whose worker is in a renderer of its own.
    Connects(shared_worker::Connects),
    /// What such a one says of itself, whose renderer this is.
    Worker(shared_worker::Does),
    /// What a service worker says of itself, whose renderer this is.
    Service(service_workers::Says),
    /// The dedicated worker that has this document ended.
    WorkerEnds,
    /// A field has a picker of this number, for what is seen of it: see `picker`.
    Picks {
        number: u32,
        /// Its sides, in the window of the document.
        field: [u32; 4],
        size: [u32; 2],
        /// How much wider it is where it has to be lower than that.
        bar: u32,
        is_rtl: bool,
        /// The page has the keys all the while, and the pointer where that is elsewhere.
        is_loose: bool,
    },
    /// The one of this number is there no more.
    PickerGone(u32),
    /// A control asks for files of the person's, or for one, under this number: see `file_chooser`. `accept`: the attribute of that name.
    Chooses {
        number: u32,
        accept: String,
        is_several: bool,
    },
    /// The film of this number, which is one of a `video`, does this: see `player`.
    Film(u32, player::Does),
    /// So many more bytes of what comes of the request of this number, by the page's own count, were read.
    Took {
        request: u32,
        bytes: u32,
    },
}

/// The same with the number of the document that did it: see `frames::number`.
#[derive(Clone, PartialEq, Debug)]
pub struct Noted {
    pub document: u32,
    pub what: Happened,
}

/// What a drag that comes over a page has.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Carried<'a> {
    /// Each type with a text, which is empty until it is dropped.
    pub texts: &'a [[String; 2]],
    /// The type of each file, and those themselves once they are dropped.
    pub files: &'a [String],
    pub given: Option<&'a [File]>,
    /// Which of `data_transfer::effect` its source allows.
    pub allowed: u32,
}

/// A file of the person's.
#[derive(Clone, PartialEq, Debug)]
pub struct File {
    pub name: String,
    /// Its media type, by its name, or nothing.
    pub kind: String,
    /// When it was changed last, in milliseconds since 1970.
    pub modified: f64,
    pub bytes: Vec<u8>,
}

/// What is copied, in each of the forms that it has.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Copied {
    /// `text/plain` and `text/html`.
    pub text: Option<String>,
    pub html: Option<String>,
    pub picture: Option<Pixels>,
    /// The types that the site gave more of it, each with its data, in units of UTF-16.
    pub custom: Vec<[Vec<u16>; 2]>,
}

/// What is on the clipboard, in each of the forms that it has.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Clip {
    /// `text/plain` and `text/html`.
    pub text: Option<String>,
    pub html: Option<String>,
    /// Which units of the markup are meant, where that has more around them, by which they look as they do. All of them without.
    pub part: Option<[u32; 2]>,
    /// The file of `image/png`.
    pub picture: Option<Vec<u8>>,
    /// See `Copied::custom`.
    pub custom: Vec<[Vec<u16>; 2]>,
}

/// What changed outside of the page.
#[derive(Clone, Copy, Debug)]
pub enum Changed<'a> {
    /// The person pastes this.
    Pastes(&'a Clip),
    /// Their input method does this with the text under way.
    Composes(Composes<'a>),
    /// The answer to the `Happened::ReadsClipboard` of this number, in the document of this window: what is there, or none where the person
    /// allowed no read.
    Reads {
        window: u32,
        number: u32,
        clip: Option<&'a Clip>,
    },
    /// The person allows the site of the page in this window this from now on.
    Permits {
        window: u32,
        now: Permits,
    },
    /// They look for this text in the documents of this window that are here: see `text_finder`. The answer has the number.
    Finds {
        window: u32,
        number: u32,
        text: &'a str,
    },
    /// They go to another place of it: whether on or back, from the end of these documents, and from the last to the first.
    FindsNext {
        window: u32,
        number: u32,
        how: [bool; 3],
    },
    /// They are done, and what they were at is selected, or not.
    EndsFind {
        window: u32,
        selects: bool,
    },
    /// Who runs the page wants to know when it comes to this, which is a task as each act of the person's.
    Pings {
        window: u32,
        number: u32,
    },
    /// The document in this window has the screen that `Happened::Fills` asked for by this number, or has it no more, or did not get it. By 0 it is taken
    /// from the document, whatever that asked for since.
    Fills {
        window: u32,
        is_on: bool,
        number: u32,
    },
    /// The same of what another renderer shows in this window, whose container is here.
    FrameFills {
        window: u32,
        is_on: bool,
    },
    /// Who runs the page is to hear once the container of this window is laid out as it is by the changes before this one.
    FrameSettles {
        window: u32,
        number: u32,
    },
    /// They chose this in the menu that `Happened::Menu` had last.
    Menu(context_menu::Choice),
    /// The cookies that a script of the document in this window may see are these from now on, as [`Visit::cookies`] has them. So many of the
    /// `Happened::Cookie` of the page are in it.
    Cookies {
        window: u32,
        all: &'a [String],
        written: u32,
    },
    /// An item has this value now, or is gone, or all are where there is no key. `by`: the address of the other document that did
    /// it, of which the page hears by the event `storage`, or none for a write of its own that the store changed or refused.
    Stored {
        window: u32,
        kind: Kind,
        key: Option<&'a str>,
        value: Option<&'a str>,
        by: Option<&'a str>,
    },
    /// Another renderer, or the person, changed the caches of the document in this window.
    Caches {
        window: u32,
        change: &'a Change,
    },
    /// The same of its databases.
    Databases {
        window: u32,
        change: &'a indexed_db::does::Change,
    },
    /// The same of its locks.
    Locks {
        window: u32,
        change: locks::does::Broken,
    },
    /// This became of a registration of service workers of the storage key of the document in this window.
    Workers {
        window: u32,
        change: &'a service_workers::Change,
    },
    /// The service worker whose renderer this is hears this.
    Event(&'a service_workers::Event),
    /// Another renderer of the page has another window, or one of its windows is gone or has another name.
    Windows(&'a Became),
    /// The history of the page around all, whose window is this one, has these entries, as `messages::visit::Input::History` has it.
    History {
        window: u32,
        steps: Steps,
        is_joint: bool,
        heard: u32,
    },
    Goes(&'a Goes),
    /// A document of another renderer has the window of this number go somewhere: see `frames::goes`.
    FrameGoes {
        window: u32,
        number: u32,
        is_first: bool,
    },
    /// A document of another renderer has the document of this window go to this address, which is its own but for the fragment.
    Moves {
        window: u32,
        address: &'a str,
        replaces: bool,
    },
    /// So many bytes of the messages went on that `Happened::Posts` had.
    PostsTaken(u32),
    /// A message from another renderer, and the numbers of the ports that came with it.
    Posted {
        from: From<'a>,
        /// See `others::posted`.
        number: [u32; 2],
        value: &'a [u8],
        ports: &'a [u32],
    },
    /// What `Happened` has of these names, of another renderer. A Tab comes into the page's own window, or from one whose container it has.
    Focuses {
        window: u32,
        is_left: bool,
    },
    Tabs {
        window: u32,
        is_on: bool,
    },
    /// Whether the document of this window, which another renderer has, may have a use for the wheel.
    Holds {
        window: u32,
        is_held: bool,
    },
    /// The wheel was turned over this window, whose document has no use for it.
    Turns {
        window: u32,
        delta: [f64; 2],
    },
    /// The person did something in a document that is in one of the page.
    Touched,
    /// Nothing is at the other end of the port of this number any more.
    PortCloses(u32),
    /// Another renderer connects to the worker that this one is there for, by the port of this number.
    Connects(u32),
    /// The worker did not run to which the SharedWorker connects whose port has this number, or its script threw.
    ConnectFails(u32, Option<&'a shared_worker::Thrown>),
    /// The person did something with the pointer, or with a key.
    /// In the window of this number, whose container is in another renderer, or in the first document with 0.
    Pointer(u32, Pointer),
    /// What a drag that comes over this window has, before its first act there, and as it is dropped.
    Dragged(u32, Carried<'a>),
    /// The drag that began in this window is over, with this effect, where the pointer is by now.
    DragEnds(u32, Pointer, u32),
    Key(Key<'a>),
    /// The person made the browser's window larger or smaller, or its container is of another size, or what is around the page in it.
    Window(u32, Window),
    /// The picker of this number is seen in a window of this size, which has the number `window`, and the picker `document` as a document. Its
    /// acts and its end are `Pointer`, `Key` and `Retires`.
    Picker {
        number: u32,
        window: u32,
        document: u32,
        size: [u32; 2],
    },
    /// Nobody shows it.
    PickerRefused(u32),
    /// The decoder makes nothing of this picture of the film of this number, by which that ends.
    FilmBreaks(u32, player::Break),
    /// The window of this number, which one of the documents opened, is that of a tab with these sizes, and the `about:blank` in it is of this
    /// number: see `frames::number`.
    Stands {
        window: u32,
        number: u32,
        sizes: Window,
    },
    /// Another document is to take the place of the one of this window, which is asked whether it wants the person to be asked before that: `unload`.
    AsksToLeave(u32),
    /// The person stops the document of this window: see `stopping`.
    Stops(u32),
    /// The person chose these files, or left without any, where `Happened::Chooses` asked under this number.
    Chosen(u32, Option<&'a [File]>),
    /// The document of this window, whose container is in another renderer, is to go: another renderer has the next, or none is left.
    Retires(u32),
    /// A page of the browser's own holds something else, of which the element of this id is seen: see `own_page`.
    Content {
        edits: &'a [own_page::Edit],
        seen: &'a str,
    },
}

/// Lets the page find what changed.
pub fn changed(interpreter: &mut Interpreter<'_>, mem: &mut Mem, what: &Changed<'_>) {
    match *what {
        Changed::Cookies {
            window,
            all,
            written,
        } => at_root(interpreter, mem, window, |interpreter, mem| {
            cookie::renew(interpreter, mem, all, written);
        }),
        Changed::Stored {
            window,
            kind,
            key,
            value,
            by,
        } => at_root(interpreter, mem, window, |interpreter, mem| {
            storage::changed(interpreter, mem, kind, [key, value, by]);
        }),
        Changed::Caches { window, change } => {
            at_root(interpreter, mem, window, |interpreter, mem| {
                caches::changed(interpreter, mem, change);
            })
        }
        Changed::Databases { window, change } => {
            at_root(interpreter, mem, window, |interpreter, mem| {
                keeping::changed(interpreter, mem, change);
            })
        }
        Changed::Locks { window, change } => {
            at_root(interpreter, mem, window, |interpreter, mem| {
                locks::changed(interpreter, mem, change);
            })
        }
        Changed::Workers { window, change } => {
            at_root(interpreter, mem, window, |interpreter, mem| {
                service_workers::changed(interpreter, mem, change);
            })
        }
        Changed::Event(event) => service_workers::scope::hears(interpreter, mem, event),
        Changed::Windows(what) => others::changed(interpreter, mem, what),
        Changed::History {
            window,
            mut steps,
            is_joint,
            heard,
        } => {
            if let Some(frame) = others::find(interpreter, mem, window) {
                let of = mem.edit(frame);
                // Those that it made since are still on their way.
                for _ in 0..of.pushed.saturating_sub(heard).min(history::MOST) {
                    steps = steps.pushed();
                }
                (of.steps, of.is_joint) = ([steps.at, steps.count], is_joint.into());
            }
        }
        Changed::Goes(Goes::Within {
            window,
            delta,
            address,
            state,
            at,
        }) => at_root(interpreter, mem, *window, |interpreter, mem| {
            history::goes_within(interpreter, mem, (*delta, *at), address, state);
        }),
        Changed::Goes(Goes::Frame { window, state }) => {
            frames::is_kept(interpreter, mem, *window, state);
        }
        Changed::Goes(Goes::Blank {
            window,
            address,
            markup,
            is_first,
        }) => frames::goes_blank(interpreter, mem, (*window, *is_first), (address, markup)),
        Changed::FrameGoes {
            window,
            number,
            is_first,
        } => frames::goes(interpreter, mem, (window, is_first), number),
        Changed::Moves {
            window,
            address,
            replaces,
        } => at_root(interpreter, mem, window, |interpreter, mem| {
            refresh::moves(interpreter, mem, address, replaces);
        }),
        Changed::PostsTaken(weight) => others::taken(interpreter, mem, weight),
        Changed::Posted {
            from,
            number,
            value,
            ports,
        } => others::posted(interpreter, mem, (from, number), (value, ports)),
        Changed::Focuses { window, is_left } => {
            page_focus::is_moved(interpreter, mem, window, is_left);
        }
        Changed::Tabs { window, is_on } => page_focus::tabbed(interpreter, mem, window, is_on),
        Changed::Holds { window, is_held } => frames::holds(interpreter, mem, window, is_held),
        Changed::Turns { window, delta } => pointer::turned(interpreter, mem, window, delta),
        Changed::Touched => window::touches(interpreter, mem),
        Changed::PortCloses(number) => channel::is_closed(interpreter, mem, number),
        Changed::Connects(number) => shared_worker::is_connected(interpreter, mem, number),
        Changed::ConnectFails(number, thrown) => {
            shared_worker::is_failed(interpreter, mem, number, thrown);
        }
        Changed::Pointer(window, what) => at_root(interpreter, mem, window, |interpreter, mem| {
            pointer::queue(interpreter, mem, &what);
        }),
        Changed::Dragged(window, own) => at_root(interpreter, mem, window, |interpreter, mem| {
            drag::comes(interpreter, mem, &own);
        }),
        Changed::DragEnds(window, act, effect) => {
            at_root(interpreter, mem, window, |interpreter, mem| {
                drag::queue_end(interpreter, mem, &act, effect);
            });
        }
        Changed::Key(what) => keys::queue(interpreter, mem, &what),
        Changed::Pastes(clip) => clipboard::queue_paste(interpreter, mem, clip),
        Changed::Composes(what) => composition::queue(interpreter, mem, what),
        Changed::Reads {
            window,
            number,
            clip,
        } => at_root(interpreter, mem, window, |interpreter, mem| {
            clipboard_promise::answered(interpreter, mem, number, clip);
        }),
        Changed::Permits { window, now } => {
            at_root(interpreter, mem, window, |interpreter, mem| {
                clipboard_promise::permits(interpreter, mem, now);
            })
        }
        Changed::Finds {
            window,
            number,
            text,
        } => at_root(interpreter, mem, window, |interpreter, mem| {
            text_finder::queue(interpreter, mem, number, text);
        }),
        Changed::FindsNext {
            window,
            number,
            how,
        } => at_root(interpreter, mem, window, |interpreter, mem| {
            text_finder::queue_next(interpreter, mem, number, how);
        }),
        Changed::EndsFind { window, selects } => {
            at_root(interpreter, mem, window, |interpreter, mem| {
                text_finder::ends_search(interpreter, mem, selects);
            });
        }
        Changed::Pings { window, number } => {
            at_root(interpreter, mem, window, |interpreter, mem| {
                let given = [Value::number(number.into())];
                tasks::queue_of_person(interpreter, mem, web(interpreter.store).had_ping, given);
            })
        }
        Changed::Fills {
            window,
            is_on,
            number,
        } => at_root(interpreter, mem, window, |interpreter, mem| {
            fullscreen::is_answered(interpreter, mem, is_on, number);
        }),
        Changed::FrameFills { window, is_on } => {
            fullscreen::frame_fills(interpreter, mem, window, is_on);
        }
        Changed::FrameSettles { window, number } => {
            fullscreen::frame_settles(interpreter, mem, window, number);
        }
        Changed::Menu(choice) => context_menu::queue(interpreter, mem, choice),
        Changed::Window(window, sizes) => at_root(interpreter, mem, window, |interpreter, mem| {
            window::resize(interpreter, mem, sizes);
        }),
        Changed::Picker {
            number,
            window,
            document,
            size,
        } => picker::is_shown(interpreter, mem, number, (window, document), size),
        Changed::PickerRefused(number) => picker::is_refused(interpreter, mem, number),
        Changed::FilmBreaks(film, at) => player::film_breaks(interpreter, mem, film, at),
        Changed::Stops(window) => at_root(interpreter, mem, window, |interpreter, mem| {
            tasks::queue_of_person(interpreter, mem, web(interpreter.store).stop, []);
        }),
        Changed::Chosen(number, files) => file_chooser::chosen(interpreter, mem, number, files),
        Changed::Retires(window @ picker::WINDOWS..) => picker::retires(interpreter, mem, window),
        Changed::Stands {
            window,
            number,
            sizes,
        } => auxiliary::stands(interpreter, mem, (window, number), sizes),
        Changed::AsksToLeave(window) => at_root(interpreter, mem, window, |interpreter, mem| {
            let own = frames::value(frames::current(interpreter, mem));
            tasks::queue(interpreter, mem, web(interpreter.store).ask_to_leave, [own]);
        }),
        Changed::Retires(window) => at_root(interpreter, mem, window, |interpreter, mem| {
            frames::is_to_retire(interpreter, mem);
        }),
        Changed::Content { edits, seen } => own_page::queue(interpreter, mem, edits, seen),
    }
}

/// Runs this in the document of the window of this number, whose container is in another renderer or which is that of a picker, if it is here
/// still.
fn at_root(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    window: u32,
    run: impl FnOnce(&mut Interpreter<'_>, &mut Mem),
) {
    let frame = match window {
        picker::WINDOWS.. => picker::find(interpreter, mem, window),
        _ => others::find(interpreter, mem, window),
    };
    if let Some(realm) = frame.and_then(|frame| frames::realm_here(mem, frame)) {
        frames::within(interpreter, mem, realm, run);
    }
}

/// Notes it for who runs the page, if that one asks for it. What a picker does in its own document is nothing of the page's. Places in the
/// window of the document go out in pixels of the screen.
pub fn happened(interpreter: &mut Interpreter<'_>, mem: &Mem, what: impl FnOnce() -> Happened) {
    if thread(interpreter).notes && !picker::is_own(interpreter, mem) {
        debug_assert!(
            mem.get(frames::current(interpreter, mem)).number < picker::WINDOWS,
            "what a picker that is gone did is told in the document of its field"
        );
        let document = frames::number(interpreter, mem);
        let mut what = what();
        if let Happened::Turns(at)
        | Happened::Passes { at, .. }
        | Happened::Menu(context_menu::Asked { at, .. }) = &mut what
        {
            let zoom = window::sizes(interpreter, mem).zoom;
            *at = at.map(|side| side * zoom);
        }
        if let Happened::Drags { area, at, .. } = &mut what {
            let zoom = window::sizes(interpreter, mem).zoom;
            *area = area.map(|area| area.map(|side| side * zoom));
            *at = at.map(|side| side * zoom);
        }
        thread(interpreter).happened.push(Noted { document, what });
    }
}

/// Makes the interpreter's realm, which was just made, one of a Window with a new document, which finds what the visit has.
pub fn open(interpreter: &mut Interpreter<'_>, mem: &mut Mem, visit: &Visit<'_>) -> Ref<Node> {
    let path = interpreter.path;
    let of = mem.edit(path);
    of.is_plain = visit.is_plain.into();
    of.time = visit.time.unwrap_or(of.time);
    of.draws = visit.seed.unwrap_or(of.draws);
    of.secret = visit.secret.unwrap_or(of.secret);
    let language = visit.browser.languages.first().unwrap_or(&"en-US");
    interpreter.person = Person::of(language, visit.browser.time_zone);
    let document = finds(interpreter, mem, None, visit);
    let around = visit.within.unwrap_or_default();
    others::begin(interpreter, mem, around.windows);
    if visit.within.is_some() || !visit.others.is_empty() {
        // Who runs the page says which window has the focus.
        let site = window::site(interpreter, mem);
        mem.edit(site).focus = Ref::NONE;
    }
    for of in visit.others {
        others::changed(interpreter, mem, of);
    }
    begins_at(interpreter, mem, &visit.entry);
    document
}

/// The page around all is at this entry of its history as the document whose realm runs begins.
fn begins_at(interpreter: &mut Interpreter<'_>, mem: &mut Mem, entry: &Entry<'_>) {
    let steps = Steps {
        at: entry.before,
        count: entry.before + 1 + entry.behind,
    };
    history::set_used(interpreter, mem, steps);
    if frames::is_outermost(interpreter, mem) {
        let past = history::past(interpreter, mem);
        mem.edit(past).before = entry.before;
    }
}

/// A document of the origin of this renderer's comes into a navigable whose container is in another one, or takes the place of one that was
/// there: it is as near to the others as one of their own frames, by HTML §8.1.2 "agent clusters". `number`: see `frames::number`.
pub fn joins(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    (frame, number): (Ref<Frame>, u32),
    visit: &Visit<'_>,
) {
    let site = window::site(interpreter, mem);
    let (realm, is_kept) = frames::is_joined(interpreter, mem, (frame, number));
    let at = window::At {
        frame,
        site,
        is_kept,
    };
    frames::within(interpreter, mem, realm, |interpreter, mem| {
        finds(interpreter, mem, Some(at), visit);
        begins_at(interpreter, mem, &visit.entry);
        loading::begin(interpreter, mem, frame);
    });
}

/// Makes the realm that runs one of a Window with a new document. `at`: see `window::open`.
fn finds(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    at: Option<window::At>,
    visit: &Visit<'_>,
) -> Ref<Node> {
    let kind = match visit.kind {
        "" => loading::HTML,
        kind => kind,
    };
    let document = window::open(interpreter, mem, at, visit, kind);
    let policies = visit.policies.iter();
    let enforced = policies.filter(|(is_enforced, _)| *is_enforced);
    let stated = Flags::stated(enforced.map(|(_, header)| *header));
    root::begin(interpreter, mem, visit.within.as_ref(), stated);
    cookie::fill(interpreter, mem, visit.cookies);
    storage::fill(interpreter, mem, Kind::Local, visit.local);
    storage::fill(interpreter, mem, Kind::Session, visit.session);
    let state = kept::read(interpreter, mem, visit.entry.state).unwrap_or(Value::NULL);
    let given = kept::read(interpreter, mem, visit.entry.state).unwrap_or(Value::NULL);
    history::stands(interpreter, mem, [state, given]);
    node::set_encoding(mem, document, visit.encoding);
    let own = visit.within.map_or("", |of| of.own);
    security_policy::begin(interpreter, mem, (visit.policies, own), visit.status);
    let withheld = visit.within.map_or(Default::default(), |of| of.withheld);
    let header = Some(visit.permissions).filter(|of| !of.is_empty());
    permissions_policy::begin(interpreter, mem, withheld, header);
    clipboard_promise::permits(interpreter, mem, visit.permits);
    reporting::begin(interpreter, mem, visit.endpoints);
    refresh::plan(interpreter, mem, visit.refresh);
    if let Some(served) = visit.served {
        service_workers::is_served(interpreter, mem, served);
    }
    let address = visit.sources.iter().find(|of| of.0 == "location.href");
    let address = address.map(|of| of.1);
    load_timing::begins(interpreter, mem, &visit.by, (address, kind, visit.status));
    document
}
