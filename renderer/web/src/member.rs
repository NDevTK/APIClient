//! Web IDL §3.7 Interfaces: the members of the interfaces as functions of script. The Web IDL files say what each takes; the
//! modules of this crate give its algorithm (`Built`), and a member without one does not exist for a page.

use crate::animation;
use crate::convert::{self, Now};
use crate::editing::text_finder;

use crate::media_types::{DECODED, Family};
use crate::remote;
use crate::request::ImageFile;
use crate::security_policy;
use crate::select::Queries;
use crate::style::Blocks;
use crate::talk;
use crate::trusted_types::{self, Takes};
use crate::visit::Noted;
use crate::{
    BUILT, canvas, collection, context_menu, custom_elements, event, file_chooser, handler,
    intersection, iterable, module, named, picker, platform, popover, reflect, rendering, resize,
    script, search_params, service_workers, sheets, svg, tasks, toggling, url_record, window,
};
use media::Facts;
use raster::image::Pixels;
use renderer_base::Text;
use renderer_base::hash::{Numbered, Seeded};
use renderer_css::easing::Curve;
use renderer_dom::custom::Agent;
use renderer_dom::node::{constructor_home, prototype_home};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_html::Html;
use renderer_idl::{
    Argument, Arguments, Given, Home, INTERFACES, Member, Reflect, Set, TYPES, Type, What, flag,
};
use renderer_js::builtins::{self, Call, Constant, Exotic, Made, Native, Role, Run, Stop, Tables};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, C, D, Machine, Next, OPERANDS, OWN, Step, operands};
use renderer_js::object::{Class, Object, ObjectValue, Row, function};
use renderer_js::property::Key;
use renderer_js::realm::{Intrinsic, Realm};
use renderer_js::store::{CONFIGURABLE, ENUMERABLE, HIDDEN, Name, PLAIN, Store};
pub use renderer_layout::lines::Faces;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, Weak};
use std::task::Poll;

/// The algorithm of a member, given `this` and its arguments converted.
#[derive(Clone, Copy)]
pub enum Act {
    Now(fn(&mut Call<'_, '_>) -> Result<Value, Stop>),
    /// A machine with so many cells of its own, whose operands are the function, `this`, a `Row` of the arguments and new.target.
    Steps(u8, fn(&mut Step<'_, '_>) -> Next),
}

/// The algorithms of a member: of an operation or a constructor the first, of an attribute what reads and what writes it.
#[derive(Clone, Copy)]
pub struct Built {
    pub name: &'static str,
    pub does: Act,
    pub sets: Option<Act>,
}

type Simple = fn(&mut Call<'_, '_>) -> Result<Value, Stop>;

/// An attribute that is only read, or an operation.
pub const fn does(name: &'static str, run: Simple) -> Built {
    Built {
        name,
        does: Act::Now(run),
        sets: None,
    }
}

pub const fn attribute(name: &'static str, get: Simple, set: Simple) -> Built {
    Built {
        name,
        does: Act::Now(get),
        sets: Some(Act::Now(set)),
    }
}

pub const fn steps(name: &'static str, own: u8, run: fn(&mut Step<'_, '_>) -> Next) -> Built {
    Built {
        name,
        does: Act::Steps(own, run),
        sets: None,
    }
}

/// An attribute whose getter and setter are machines without cells of their own.
pub const fn attribute_of_steps(
    name: &'static str,
    get: fn(&mut Step<'_, '_>) -> Next,
    set: fn(&mut Step<'_, '_>) -> Next,
) -> Built {
    Built {
        name,
        does: Act::Steps(0, get),
        sets: Some(Act::Steps(0, set)),
    }
}

/// The interface's constructor among its `Built`.
pub const NEW: &str = "constructor";

/// The interface's legacy factory function among its `Built`.
pub const FACTORY: &str = "factory";
/// The algorithm of a stringifier that is no attribute.
const STRINGIFIER: &str = "toString";

/// What a function of script does for a member.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Side {
    Get,
    Set,
    Call,
    New,
}

#[derive(Clone, Copy)]
enum Does {
    Built(Act),
    /// The machine of this number does.
    Machine(u32),
    Reflects(&'static Reflect),
    /// The member at this place of the dictionary that the event was made of.
    Field(u32),
    /// An event handler IDL attribute.
    Handler,
    /// [PutForwards], [Replaceable] and [LegacyLenientSetter].
    Sets(Set),
    /// An interface that a script cannot construct.
    Refuses,
    /// HTML §3.2.3 HTML element constructors.
    Makes,
    /// An attribute of an SVG element that is an object of the interface.
    Object(Home),
}

/// One function: whose it is, what it takes, and what it does.
struct Bound {
    home: Home,
    name: &'static str,
    side: Side,
    flags: u16,
    does: Does,
    /// The arguments of each overload.
    takes: Vec<Arguments>,
    /// Whether it gives a promise, which what it would throw then rejects.
    promises: bool,
}

/// Whether what a member does is for the document whose script called it, and not for that of its own window: it posts, navigates, closes or gives the focus.
fn asks_caller(of: &Bound) -> bool {
    match (of.home, of.name) {
        (Home::Window, "postMessage" | "close" | "focus") => true,
        (Home::Window | Home::Document, "location") => of.side == Side::Set,
        (Home::Location, "assign" | "replace") => true,
        (Home::Location, _) => of.side == Side::Set,
        _ => false,
    }
}

/// What this crate keeps beside js's tables.
pub struct Web {
    bound: Vec<Bound>,
    /// What each of them gives an injection sink.
    pub sinks: Vec<Takes>,
    /// The machines of `convert` and of `tree`.
    pub convert: Machine,
    pub insert: Machine,
    /// `markup::parse`.
    pub parse: Machine,
    /// Those of `target`, `handler` and `abort`.
    pub dispatch: Machine,
    pub report: Machine,
    pub reported: Machine,
    pub checkpoint: Machine,
    pub rejections: Machine,
    pub compile: Machine,
    pub abort: Machine,
    pub time_out: Machine,
    /// Those of `tasks` and `script`.
    pub timer: Machine,
    pub frame: Machine,
    /// `window::resizes`.
    pub resizes: Machine,
    /// `visibility::changes`.
    pub visibility: Machine,
    /// Those of `canvas::offscreen`.
    pub canvas_commits: Machine,
    pub placeholder: Machine,
    /// What a frame does, and the task that `intersection` queues.
    pub callbacks: Machine,
    pub resized: Machine,
    pub crossed: Machine,
    /// Those of `animation`.
    pub finish_all: Machine,
    pub keyframe: Machine,
    pub keyframes: Machine,
    pub comes_near: Machine,
    pub paints: Machine,
    pub largest: Machine,
    pub shifts: Machine,
    pub buffer_full: Machine,
    pub load_ends: Machine,
    pub tells: Machine,
    pub fire: Machine,
    pub becomes: Machine,
    pub svg_loads: Machine,
    pub content_loaded: Machine,
    pub shows: Machine,
    pub execute: Machine,
    pub loaded: Machine,
    pub frame_shows: Machine,
    pub frame_loads: Machine,
    pub retires: Machine,
    pub is_closing: Machine,
    pub stop: Machine,
    pub ends_load: Machine,
    pub frame_told: Machine,
    /// Those of `url_record` and `search_params`.
    pub parse_address: Machine,
    pub encode: Machine,
    pub divide: Machine,
    pub write_form: Machine,
    /// The prototypes of the iterators of the interfaces whose declaration has pairs.
    pub iterators: Vec<(Home, builtins::Home)>,
    /// That of the iterators of a ReadableStream, and the numbers of the functions `size` of the two strategies.
    pub stream_iterator: builtins::Home,
    pub sizes: [u32; 2],
    /// Those of `custom_elements`.
    pub react: Machine,
    pub reacting: Machine,
    pub walks: Machine,
    pub upgrade: Machine,
    pub create: Machine,
    pub construct: Machine,
    pub parsed: Machine,
    pub settled: Machine,
    /// That of `shadow`.
    pub slots_change: Machine,
    /// Those of `focus`, and what of `view` and `tree` goes with them.
    pub area: Machine,
    pub refocus: Machine,
    pub choice_tells: Machine,
    pub choice_shows: Machine,
    /// See `picker`.
    /// See `editing::text_finder`.
    pub finds: Machine,
    pub searches: Machine,
    pub finds_next: Machine,
    pub shows_found: Machine,
    /// See `context_menu`.
    pub menu_opens: Machine,
    pub menu_by_key: Machine,
    pub menu_does: Machine,
    pub picker_opens: Machine,
    pub picker_fits: Machine,
    pub picker_shows: Machine,
    pub picker_chosen: Machine,
    pub picker_chose: Machine,
    pub picker_draws: Machine,
    pub picker_slides: Machine,
    pub files_chosen: Machine,
    pub clipboard_settles: Machine,
    pub clipboard_writes: Machine,
    pub clipboard_type: Machine,
    pub picker_offers: Machine,
    pub picker_renews: Machine,
    pub picker_renewed: Machine,
    pub picker_suggests: Machine,
    pub picker_reads: Machine,
    pub picker_sets: Machine,
    pub picker_closed: Machine,
    pub attends: Machine,
    pub loses_focus: Machine,
    pub gets_focus: Machine,
    pub shows_focus: Machine,
    pub views_focus: Machine,
    pub tabs: Machine,
    pub framed: Machine,
    pub show: Machine,
    /// That of `fragment`.
    pub applied: Machine,
    pub removes: Machine,
    /// Those of `range`, and cloneNode().
    pub range_contents: Machine,
    pub range_insert: Machine,
    pub clone_node: Machine,
    /// Those of `subtle`.
    pub normalize: Machine,
    pub hashes: Machine,
    pub ciphers: Machine,
    pub derives: Machine,
    pub powers: Machine,
    pub primes: Machine,
    pub seals: Machine,
    /// `audio::render::renders` and `audio::context::turns`.
    pub render_audio: Machine,
    pub turn_audio: Machine,
    /// `caches::came`.
    pub cache_came: Machine,
    pub cache_put: Machine,
    /// `cookie::read`.
    pub cookies_read: Machine,
    /// `sensors::tells`.
    pub senses: Machine,
    /// `browser::calls_back`.
    pub calls_back: Machine,
    /// `broadcast::brings`.
    pub broadcast: Machine,
    /// `notification::permission_asked`.
    pub permission_asked: Machine,
    /// `notification::state`.
    pub notification_state: Machine,
    /// `scheduler::posted`.
    pub posted: Machine,
    /// Those of `locks`.
    pub lock_granted: Machine,
    pub lock_released: Machine,
    pub lock_settles: Machine,
    /// Those of `fonts`.
    pub font_ended: Machine,
    /// The number of each font among the contents of the store, made once: see `fonts::number`.
    pub(crate) fonts: Mutex<Numbered<Name, [u32; 2]>>,
    pub fonts_loaded: Machine,
    /// Those of `indexed_db`.
    pub to_key: Machine,
    pub operate: Machine,
    pub perform: Machine,
    pub finish_transaction: Machine,
    pub abort_transaction: Machine,
    pub fail_request: Machine,
    pub tell_abort: Machine,
    pub proceed: Machine,
    pub keeps_commit: Machine,
    pub hears_of_version: Machine,
    pub force_close: Machine,
    /// `player::run`.
    pub player: Machine,
    /// `media_source::buffer::run`.
    pub media_source: Machine,
    /// `image::updates`.
    pub image_updates: Machine,
    /// `svg_files::drawn`.
    pub drawn: Machine,
    /// Those of `own_page`.
    pub fill: Machine,
    pub nears: Machine,
    /// `image::decode`.
    pub decode: Machine,
    /// `editing::frame_selection::tell`.
    pub selection_changed: Machine,
    pub field_selection_changed: Machine,
    /// `editing::frame_selection::tell_select`.
    pub selected: Machine,
    /// `editing::frame_selection::selects_all` and `editing::selection_controller::selects`.
    pub selects_all: Machine,
    pub selects: Machine,
    /// `editing::edits`: has the tree have the changes of a command, and does one.
    pub edits: Machine,
    pub does_edit: Machine,
    /// See `editing::composition`.
    pub composes: Machine,
    pub writes_text: Machine,
    /// `editing::field_commands`, and `editing::exec`: does a command of a script.
    pub does_in_field: Machine,
    pub executes: Machine,
    pub turns_back: Machine,
    /// `editing::clipboard`.
    pub copies: Machine,
    pub pastes: Machine,
    /// What is selected as `text/html`: `editing::styled_markup::write`.
    pub styled_markup: Machine,
    /// `editing::sanitized`.
    pub sanitizes: Machine,
    /// `editing::selection_controller::autoscrolls`.
    pub selection_scrolls: Machine,
    pub streams: Machine,
    pub settings: Machine,
    pub idle: Machine,
    /// Those of `fetch` and `body`.
    pub fetched: Machine,
    pub consumed: Machine,
    pub compiles_wasm: Machine,
    pub violation: Machine,
    pub comply: Machine,
    pub judged: Machine,
    pub streams_wasm: Machine,
    promised: Machine,
    /// Those of `clone` and `channel`.
    pub clone: Machine,
    pub deliver: Machine,
    pub deliver_said: Machine,
    pub send: Machine,
    pub worker_runs: Machine,
    pub worker_says: Machine,
    pub worker_failed: Machine,
    pub worker_connects: Machine,
    pub worker_threw: Machine,
    /// Those of `service_workers`.
    pub service_changed: Machine,
    pub service_did: Machine,
    pub service_event: Machine,
    pub service_ran: Machine,
    pub service_waited: Machine,
    pub service_done: Machine,
    pub service_makes: Machine,
    pub url_pattern: Machine,
    pub service_answers: Machine,
    pub service_reads: Machine,
    pub message: Machine,
    pub clicked: Machine,
    pub fills: Machine,
    /// `uncalled::call`.
    pub calls: Machine,
    /// `uncalled::in_place`.
    pub calls_in_place: Machine,
    pub points: Machine,
    /// `pointer::looks`.
    pub looks: Machine,
    pub turns: Machine,
    pub slides: Machine,
    pub types: Machine,
    pub hears_key: Machine,
    /// Those of `drag`, and `drop::writes`.
    pub drag_starts: Machine,
    pub drag_tells: Machine,
    pub drag_over: Machine,
    pub drag_ended: Machine,
    pub drag_scrolls: Machine,
    pub drop_writes: Machine,
    /// `fullscreen::answers`.
    pub screen_answers: Machine,
    /// `fullscreen::settles`.
    pub screen_settles: Machine,
    /// `keys::had_ping`.
    pub had_ping: Machine,
    /// `observer::notify` and `timeline::notify`.
    pub notify: Machine,
    pub observe: Machine,
    /// Those of `reporting`.
    pub tells_reports: Machine,
    pub delivers: Machine,
    /// Those of `module`, and the native that reports a rejection.
    pub arrived: Machine,
    pub run_module: Machine,
    pub import_map: Machine,
    pub javascript: Machine,
    pub activate: Machine,
    pub restore: Machine,
    /// That of `details`.
    pub toggle: Machine,
    pub raised: toggling::Machines,
    /// Those of `unload` and of `refresh`.
    pub ask_to_leave: Machine,
    pub saves: Machine,
    pub hide: Machine,
    pub refresh: Machine,
    /// Those of `submission` and of `validity`.
    pub submit: Machine,
    pub depart: Machine,
    pub validate: Machine,
    /// That of `request`.
    pub answers: Machine,
    /// Those of `form_data` and of `file_reader`.
    pub collect: Machine,
    pub reads_file: Machine,
    /// That of `kept`.
    pub keep: Machine,
    pub leaves_page: Machine,
    pub reset: Machine,
    pub exchange: Machine,
    /// `web_socket::told`.
    pub socket: Machine,
    /// `event_source::told`.
    pub events: Machine,
    pub extract: Machine,
    pub parse_document: Machine,
    pub writes_apart: Machine,
    pub zooms: Machine,
    pub parse_xml: Machine,
    pub parse_xml_fragment: Machine,
    pub serialize_xml: Machine,
    pub serialize: Machine,
    pub rejects: u32,
    pub animates: u32,
    pub observable_array: crate::observable_array::Traps,
    /// `history::traverse` and `history::tells`, and those of `navigation`.
    pub traverse: Machine,
    pub entered: Machine,
    pub goes: Machine,
    pub commits: Machine,
    pub arrives: Machine,
    pub finishes: Machine,
    pub aborts: Machine,
    /// `forward`.
    forward: Machine,
    /// Those of `storage`, and the numbers of the functions that begin them.
    pub read_named: Machine,
    pub write_named: Machine,
    pub reads_named: u32,
    pub writes_named: u32,
    arguments: Machine,
    /// Web IDL §2.13.5.13 [LegacyUnforgeable]: beside an interface the object of a realm that has such members of it, and their
    /// names. Each new object of the interface gets them as its own.
    pub unforgeable: Vec<(Home, builtins::Home, Vec<&'static str>)>,
}

/// What an interpreter keeps for this crate.
pub struct Thread {
    /// Whether the text of an exception that nobody caught or canceled is printed.
    pub prints_errors: bool,
    /// The text of each such exception, on whatever path, until who runs the page takes them.
    pub threw: Vec<String>,
    /// What a page came to that is not built and that it can go on without, until who runs it is told.
    pub missed: Vec<&'static str>,
    /// Whether what a page did is noted for who runs it, and what was since that one took it: see `visit`.
    pub notes: bool,
    /// Whether a person has the page before them, who answers its dialogs.
    pub has_person: bool,
    /// Whether the windows that a script opens are the page's own to go on with, as on a path that nobody has before them: see
    /// `frames::navigate`.
    pub has_tabs: bool,
    /// The codecs that who runs the page decodes.
    pub decodes: &'static [Family],
    /// A frame of a document is over, and nobody has its picture yet.
    pub has_frame: bool,
    /// The boxes of each document by whose sizes no ResizeObserver has anything new to hear.
    pub sized: Vec<Weak<()>>,
    pub happened: Vec<Noted>,
    /// What a path posted that is not the visit's, until who runs it takes that.
    pub said: Vec<talk::Said>,
    /// The types of the events that a page listens for, on whatever path, until who runs it takes them.
    pub listens: Vec<Name>,
    /// The curves of easing functions by their texts.
    pub curves: HashMap<Text, Curve, Seeded>,
    pub addresses: crate::address::Addresses,
    pub html: Html,
    /// What the sounds of a page are made with.
    pub audio: crate::audio::Made,
    /// The key under which an object keeps its listeners.
    pub listeners: Name,
    /// The key under which an image keeps its request.
    pub request: Name,
    /// The key under which an element keeps its `image::Loader`.
    pub image: Name,
    /// The key under which a `use` keeps its `svg_files::File`.
    pub drawing: Name,
    /// The key under which a video or a sound keeps its `player::Player`.
    pub player: Name,
    /// The key under which an element keeps how far it is scrolled, and the document how far the window is.
    pub scrolled: Name,
    /// The key under which a select keeps what the person's acts on it left.
    pub choice: Name,
    /// What texts are measured with: none where who runs the page gave none.
    pub faces: Option<Box<dyn Faces + Send>>,
    /// What reads the images that the page itself has the bytes of: none without them, and then none of those comes.
    pub images: Option<Box<ReadsImage>>,
    pub handlers: handler::Names,
    pub queries: Queries,
    /// Those read as XPath expressions.
    pub xpaths: crate::xpath::Programs,
    pub styles: Blocks,
    pub sheets: sheets::Read,
    pub canvases: canvas::Canvases,
    /// What each Content Security Policy says, by its text and whether a `meta` element states it.
    pub policies: RefCell<HashMap<(Name, bool), Arc<csp::Policy>>>,
    /// The key under which a canvas keeps its context.
    pub canvas: Name,
    pub looks: crate::vitals::Looks,
}

pub fn thread<'a>(interpreter: &'a mut Interpreter<'_>) -> &'a mut Thread {
    let thread = interpreter.thread.downcast_mut();
    thread.expect("an interpreter of a store with this crate's tables")
}

/// Lets go of all that the thread made of what it read, and of what is derived from this world: a path goes on as it would have gone with
/// that, which is for a test to see.
#[cfg(debug_assertions)]
pub fn lets_go(interpreter: &mut Interpreter<'_>, mem: &mut Mem) {
    sheets::forget(mem);
    let of = thread(interpreter);
    (of.curves, of.queries) = (HashMap::default(), Queries::default());
    (of.xpaths, of.styles) = (Default::default(), Blocks::default());
    (of.sheets, of.canvases) = (sheets::Read::default(), canvas::Canvases::default());
    (of.policies, of.looks) = (RefCell::default(), Default::default());
    of.sized.clear();
    of.addresses.clear();
    crate::animation::keyframes::lets_go();
    interpreter.lets_go();
}

/// Who decodes the images of a page, of which the same bytes are the same at any time.
pub trait Images {
    /// An image by its file, or none for bytes that are none. `drawn`: the fragment of its address, of an SVG.
    fn read(&self, file: Vec<u8>, drawn: Option<&str>) -> Option<ImageFile>;
    /// What another fragment names in the SVG that this image is of.
    fn part(&self, image: u32, fragment: &str) -> Option<ImageFile>;
    /// The number of a glyph's picture, by which it is an image as another, and its size in pixels. None for bytes that are none.
    fn glyph(&self, of: &fonts::Picture) -> Option<(u32, [u32; 2])>;
    /// The pixels of the image of this number, if anyone here has them.
    fn pixels(&self, image: u32) -> Option<Pixels>;
    /// The first picture of a file all of whose bytes are there, which has no number here.
    fn whole(&self, _file: Vec<u8>) -> Option<Pixels> {
        None
    }
    /// What a file of sound or video says of itself.
    fn played(&self, _file: &[u8]) -> Option<Facts> {
        None
    }
    /// What a film shows, for whoever asks for it first, or that it comes yet, and is asked for where it was not; or none where nobody here makes it. A film
    /// without a picture at that time has none.
    fn film(&self, _of: FilmPicture) -> Option<Poll<Option<Pixels>>> {
        None
    }
}

/// What a film shows at a time, in microseconds, in a size.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct FilmPicture {
    /// Its number, as `visit::Happened::Film` has it.
    pub film: u32,
    pub at: u64,
    pub size: [i32; 2],
}

/// One that has sizes only.
impl<F: Fn(Vec<u8>, Option<&str>) -> Option<ImageFile>> Images for F {
    fn read(&self, file: Vec<u8>, drawn: Option<&str>) -> Option<ImageFile> {
        self(file, drawn)
    }

    fn part(&self, _: u32, _: &str) -> Option<ImageFile> {
        None
    }

    fn glyph(&self, _: &fonts::Picture) -> Option<(u32, [u32; 2])> {
        None
    }

    fn pixels(&self, _: u32) -> Option<Pixels> {
        None
    }
}

pub type ReadsImage = dyn Images + Send;

pub fn web(store: &Store) -> &Web {
    let web = store.tables.more.downcast_ref();
    web.expect("a store that this crate's tables were given to")
}

/// The number a conversion keeps for its messages: of the function, and of the argument.
pub fn context(number: u16, argument: u32) -> i32 {
    i32::from(number) << 8 | argument.min(255) as i32
}

impl Web {
    pub fn number_of(&self, store: &Store, mem: &Mem, callee: Ref<Object>) -> u16 {
        let number = mem.get(callee).own_cell(function::CODE).as_int();
        store
            .tables
            .native(number.expect("a built-in's number") as u32)
            .data
    }

    /// The interface whose member the function of this number is.
    pub fn home(&self, number: u16) -> Home {
        self.bound[usize::from(number)].home
    }

    /// How Trusted Types §3 "Algorithms" names the function of this number as a sink.
    pub fn sink_name(&self, number: u16) -> String {
        let bound = &self.bound[usize::from(number)];
        let of = bound.home.interface().name;
        match bound.side {
            Side::New => format!("{of} constructor"),
            Side::Get | Side::Set | Side::Call => format!("{of} {}", bound.name),
        }
    }

    /// `context` of a function's member, for a message that is about no argument.
    pub fn context_of(&self, store: &Store, mem: &Mem, callee: Ref<Object>) -> i32 {
        context(self.number_of(store, mem, callee), 0)
    }

    /// The arguments of each overload of the function.
    fn overloads(&self, number: u16) -> &[Arguments] {
        &self.bound[usize::from(number)].takes
    }

    /// The context of a member that did not run itself.
    pub fn context_by_name(&self, home: Home, name: &str) -> i32 {
        let is_it = |of: &Bound| of.home == home && of.name == name;
        let place = self.bound.iter().position(is_it);
        context(place.expect("a member that is built") as u16, 0)
    }

    /// The message of a refusal by the member that a context is of.
    pub fn refusal(&self, context: i32, why: &str) -> String {
        let bound = &self.bound[(context >> 8) as usize];
        let (name, of) = (bound.name, bound.home.interface().name);
        let which = match bound.side {
            Side::Set => format!("Failed to set the '{name}' property on '{of}'"),
            Side::Get => format!("Failed to read the '{name}' property from '{of}'"),
            Side::Call => format!("Failed to execute '{name}' on '{of}'"),
            Side::New => format!("Failed to construct '{name}'"),
        };
        format!("{which}: {why}")
    }

    /// The message of a TypeError about an argument, or about the member where that is what it says.
    pub fn message(&self, context: i32, why: &str) -> String {
        if why.starts_with(|c: char| c.is_ascii_lowercase()) {
            let why = match self.bound[(context >> 8) as usize].side {
                Side::Set => match why.strip_prefix("is not of type ") {
                    Some(name) => format!("Failed to convert value to {name}"),
                    None => format!("The provided value {why}"),
                },
                _ => format!("parameter {} {why}", (context & 0xFF) + 1),
            };
            return self.refusal(context, &why);
        }
        self.refusal(context, why)
    }
}

/// What Chrome says where `takes` finds none.
pub const UNRESOLVED: &str = "Overload resolution failed.";

/// Web IDL §3.6 Overload resolution algorithm: what the function takes that is given these values, or none where it takes no such object.
pub fn takes(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    number: u16,
    given: &[Value],
) -> Option<Arguments> {
    let all = web(interpreter.store).overloads(number);
    let ([] | [_]) = all else {
        let longest = all.iter().map(|takes| takes.len()).max();
        let count = given.len().min(longest.expect("two overloads"));
        let fits = |takes: &&Arguments| {
            let is_open = takes.last().is_some_and(|last| last.1 == Given::Rest);
            needs(takes) as usize <= count && (count <= takes.len() || is_open)
        };
        let left: Vec<Arguments> = all.iter().filter(fits).copied().collect();
        let [first, others @ ..] = &left[..] else {
            // Too few were given for any: the one that wants the least says so.
            let least = all.iter().min_by_key(|takes| needs(takes));
            return least.copied();
        };
        // "Distinguishing argument index": the first place where they take different types.
        let kind = |takes: &Arguments, i| taken(takes, i, count as u32).map(|taken| taken.0);
        let differs = |i: &u32| others.iter().any(|of| kind(of, *i) != kind(first, *i));
        let Some(place) = (0..count as u32).find(differs) else {
            return Some(first);
        };
        let kinds: Vec<_> = left.iter().filter_map(|of| kind(of, place)).collect();
        let picked = convert::pick_of(interpreter, mem, &kinds, given[place as usize]);
        let is_object = |of: &renderer_idl::TypeId| matches!(TYPES[*of as usize], Type::Is(_));
        if picked.is_none() && kinds.iter().all(is_object) {
            return None;
        }
        return Some(left[picked.unwrap_or(0)]);
    };
    Some(all.first().copied().unwrap_or(&[]))
}

/// How many arguments have to be given: Web IDL §3.7.7 Operations, the length of the function.
fn needs(takes: Arguments) -> u32 {
    takes
        .iter()
        .take_while(|argument| argument.1 == Given::Required)
        .count() as u32
}

/// The type of argument `at` of `given`, and how it is asked for; none behind the last.
pub fn taken(takes: Arguments, at: u32, given: u32) -> Option<Argument> {
    match takes.get(at as usize) {
        Some((_, Given::Rest)) if at >= given => None,
        Some(argument) => Some(*argument),
        None => {
            let last = takes
                .last()
                .filter(|last| last.1 == Given::Rest && at < given);
            last.copied()
        }
    }
}

/// Every function of a member begins here. Web IDL §3.7.7 Operations: what one throws that gives a promise is a promise rejected
/// with it.
fn enter(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let web = web(call.interpreter.store);
    let promises = web.bound[usize::from(call.data())].promises;
    match run(call) {
        Err(Stop::Throw(error)) if promises => {
            let promise = call.interpreter.new_promise(call.mem);
            call.interpreter.reject(call.mem, promise, error);
            Ok(promise)
        }
        Err(Stop::Run(machine, mut given)) if promises => {
            given[OPERANDS - 1] = Value::int(machine.number());
            Err(Stop::Run(web.promised, given))
        }
        came => came,
    }
}

/// Runs the machine whose number is the last operand on the others, for a member that gives a promise.
fn promised(s: &mut Step<'_, '_>) -> Next {
    const GAVE: i32 = 1;
    const THREW: i32 = 2;
    match s.stage() {
        0 => {
            s.catch_at(THREW);
            let number = s.at(A + OPERANDS - 1).as_int().expect("a machine's number");
            let given = [0, 1, 2, 3].map(|i| s.at(A + i));
            s.run(Machine::of(number), given, OWN, GAVE)
        }
        GAVE => Next::Return(s.at(OWN)),
        _ => {
            let (error, promise) = (s.caught(), s.interpreter.new_promise(s.mem));
            s.interpreter.reject(s.mem, promise, error);
            Next::Return(promise)
        }
    }
}

/// The TypeError of the member that runs, whose words are `why`.
pub fn type_error(call: &mut Call<'_, '_>, why: &str) -> Stop {
    let store = call.interpreter.store;
    let of = web(store).context_of(store, call.mem, call.callee);
    call.type_error(&web(store).refusal(of, why))
}

/// The same as what the machine of a member does next.
pub fn next_type_error(s: &mut Step<'_, '_>, why: &str) -> Next {
    let store = s.interpreter.store;
    let of = web(store).context_of(store, s.mem, s.object(A));
    s.type_error(&web(store).refusal(of, why))
}

/// It checks `this`, converts what the member was given, and does what it does.
fn run(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let store = call.interpreter.store;
    let web = web(store);
    let number = call.data();
    let bound = &web.bound[usize::from(number)];
    if bound.side == Side::New {
        let of = bound.name;
        if matches!(bound.does, Does::Refuses) {
            return Err(
                call.type_error(&format!("Failed to construct '{of}': Illegal constructor"))
            );
        }
        if !call.constructs() {
            let why = "Please use the 'new' operator, this DOM object constructor cannot be called as a function.";
            return Err(call.type_error(&format!("Failed to construct '{of}': {why}")));
        }
    } else if bound.flags & flag::STATIC == 0 {
        // Web IDL §3.7.6 Attributes and §3.7.7 Operations: no `this` is the global object.
        if call.this == Value::UNDEFINED || call.this == Value::NULL {
            call.this = Value::object(call.interpreter.intrinsic(call.mem, Intrinsic::Global));
        }
        let this = call.this.as_object();
        let is_one = this.is_some_and(|r| platform::implements(store, call.mem, r, bound.home));
        // Web IDL §3.7.7 has a security check besides, by which this one alone of a window's is one for those of other origins as well.
        let is_far = bound.home == Home::Window
            && bound.name == "postMessage"
            && this.is_some_and(|r| remote::frame_of(call.interpreter, call.mem, r).is_some());
        if !is_far && !is_one {
            if bound.flags & flag::LENIENT_THIS != 0 {
                return Ok(Value::UNDEFINED);
            }
            return Err(if bound.promises {
                type_error(call, "Illegal invocation")
            } else {
                call.type_error("Illegal invocation")
            });
        }
    }
    if matches!(bound.does, Does::Sets(_)) {
        // The value goes on as it is.
        let given = [call.argument(0)];
        return does_judged(call, bound, &given);
    }
    let count = call.arguments.len() as u32;
    let Some(takes) = takes(call.interpreter, call.mem, number, call.arguments) else {
        let why = web.refusal(context(number, 0), UNRESOLVED);
        return Err(call.type_error(&why));
    };
    if count < needs(takes) {
        let why = format!(
            "{} argument{} required, but only {count} present.",
            needs(takes),
            if needs(takes) == 1 { "" } else { "s" },
        );
        return Err(call.type_error(&web.message(context(number, 0), &why)));
    }
    let mut converted = Vec::new();
    while let Some((to, how)) = taken(takes, converted.len() as u32, count) {
        let v = call.argument(converted.len());
        if v == Value::UNDEFINED && how != Given::Required && how != Given::Rest {
            converted.push(convert::default(store, call.mem, to, how));
            continue;
        }
        match convert::now(call.interpreter, call.mem, to, v) {
            Now::Is(v) if !convert::is_in_pieces(store, call.mem, to, v) => converted.push(v),
            Now::Wrong(why) => {
                // Web IDL §3.7.6 Attributes: a text that is no value of an enumeration changes nothing.
                if bound.side == Side::Set && convert::is_enumeration(to) {
                    return Ok(Value::UNDEFINED);
                }
                let text = web.message(context(number, converted.len() as u32), &why);
                return Err(call.type_error(&text));
            }
            Now::Gap(gap) => return Err(Stop::Gap(gap)),
            // Nothing of the page has run, so the machine begins anew.
            Now::Is(_) | Now::Runs | Now::Asks(_) => {
                let given = List::default().extend(call.mem, call.arguments.iter().copied());
                let given = Row::value(Row::of(call.mem, given));
                let callee = Value::object(call.callee);
                let given = operands([callee, call.this, given, call.new_target]);
                return Err(Stop::Run(web.arguments, given));
            }
        }
    }
    does_with(call, number, &converted)
}

/// Asks for what goes to an injection sink before the function does what it does.
fn does_with(call: &mut Call<'_, '_>, number: u16, given: &[Value]) -> Result<Value, Stop> {
    let web = web(call.interpreter.store);
    let bound = &web.bound[usize::from(number)];
    match web.sinks[usize::from(number)] {
        Takes::None => does_judged(call, bound, given),
        _ => {
            let given = trusted_types::judge(call, given)?;
            does_judged(call, bound, &given)
        }
    }
}

fn does_judged(call: &mut Call<'_, '_>, bound: &Bound, given: &[Value]) -> Result<Value, Stop> {
    let mut call = Call {
        interpreter: call.interpreter,
        mem: call.mem,
        this: call.this,
        arguments: given,
        new_target: call.new_target,
        callee: call.callee,
        with: call.with,
    };
    // HTML §4.13.7 [CEReactions].
    let queue = (bound.flags & flag::REACTIONS != 0 && bound.side != Side::Get)
        .then(|| custom_elements::active(call.interpreter, call.mem))
        .flatten()
        .map(|agent| (agent, Agent::push(call.mem, agent)));
    let gives = match bound.does {
        Does::Built(Act::Now(run)) => run(&mut call),
        Does::Built(Act::Steps(..)) => unreachable!("a machine has a number"),
        Does::Machine(number) => {
            let row = List::default().extend(call.mem, given.iter().copied());
            let row = Row::value(Row::of(call.mem, row));
            let callee = Value::object(call.callee);
            let given = operands([callee, call.this, row, call.new_target]);
            Err(Stop::Run(Machine::native(number), given))
        }
        Does::Reflects(how) if bound.side == Side::Get => reflect::get(&mut call, how),
        Does::Reflects(how) => reflect::set(&mut call, how),
        Does::Field(place) => Ok(event::get(&mut call, place)),
        Does::Handler if bound.side == Side::Get => handler::read(&mut call, bound.name),
        Does::Handler => handler::write(&mut call, bound.name),
        Does::Sets(Set::Nothing) => Ok(Value::UNDEFINED),
        Does::Sets(Set::Replaces) => {
            let this = call.this.as_object().expect("checked before");
            let (name, value) = (call.store().name(bound.name), call.argument(0));
            let interpreter = &mut *call.interpreter;
            interpreter.define_own(call.mem, this, Key::Name(name), value, PLAIN);
            Ok(Value::UNDEFINED)
        }
        Does::Sets(Set::Forwards(name)) => {
            let store = call.interpreter.store;
            let given = operands([
                call.this,
                Value::name(store.name(bound.name).0),
                Value::name(store.name(name).0),
                call.argument(0),
            ]);
            Err(Stop::Run(web(store).forward, given))
        }
        Does::Sets(_) => unreachable!("an attribute that is written has an algorithm"),
        Does::Object(of) => svg::get(&mut call, bound.name, of),
        Does::Makes => custom_elements::construct(&mut call, bound.home),
        Does::Refuses => unreachable!("refused before its arguments were looked at"),
    };
    let gives = match queue {
        Some((agent, from)) => custom_elements::behind(&mut call, agent, from, gives),
        None => gives,
    };
    let gives = if bound.flags & flag::REACTIONS != 0 && bound.side != Side::Get {
        popover::behind(&mut call, gives)
    } else {
        gives
    };
    let store = call.interpreter.store;
    gives.map(|v| convert::given_back(store, call.mem, v))
}

/// Web IDL §3.7.7.1.1 Default toJSON operation: a new object with the attributes of the interface and of those it inherits from, by
/// their getters, which run no code of the page. An interface that has the operation has no attribute of a type without a JSON form.
pub fn to_json(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    to_json_of(call, |_| true)
}

/// The same of the attributes alone that `has` says.
pub fn to_json_of(call: &mut Call<'_, '_>, has: fn(&str) -> bool) -> Result<Value, Stop> {
    let web = web(call.interpreter.store);
    let mut chain = vec![web.home(call.data())];
    while let Some(above) = chain[chain.len() - 1].interface().parent {
        chain.push(above);
    }
    let above = call
        .interpreter
        .intrinsic(call.mem, Intrinsic::ObjectPrototype);
    let made = call
        .interpreter
        .object_of(call.mem, Class::Ordinary, above, &[]);
    for home in chain.into_iter().rev() {
        let getters = web.bound.iter();
        for bound in getters.filter(|of| of.home == home && of.side == Side::Get && has(of.name)) {
            let value = does_judged(call, bound, &[])?;
            let key = Key::of(
                call.interpreter.store,
                call.interpreter.store.name(bound.name),
            );
            call.interpreter
                .define_own(call.mem, made, key, value, PLAIN);
        }
    }
    Ok(Value::object(made))
}

/// Web IDL §3.7.6 Attributes, the setter of one with [PutForwards]: the attribute of the object in `A` whose name is in `B` is an
/// object, whose own of the name in `C` gets the value in `D`.
fn forward(s: &mut Step<'_, '_>) -> Next {
    let name = |s: &Step<'_, '_>, cell| Name(s.at(cell).as_name().expect("an attribute's name"));
    match s.stage() {
        0 => {
            let (from, name) = (s.at(A), name(s, B));
            s.get_name(from, name, OWN, 1)
        }
        1 => {
            let Some(into) = s.at(OWN).as_object() else {
                return s.type_error("The attribute's value is not an object.");
            };
            let (key, value) = (Key::Name(name(s, C)), s.at(D));
            s.put(into, key, value, 2)
        }
        _ => Next::Return(Value::UNDEFINED),
    }
}

/// `enter` behind the conversions, as the last step of the machine that made them.
pub fn perform(
    s: &mut Step<'_, '_>,
    number: u16,
    callee: Ref<Object>,
    this: Value,
    given: &[Value],
    new_target: Value,
) -> Next {
    let mut call = call_of(s, callee, this, new_target);
    came(does_with(&mut call, number, given))
}

/// The same behind `trusted_types::judged`.
pub fn perform_judged(
    s: &mut Step<'_, '_>,
    number: u16,
    callee: Ref<Object>,
    this: Value,
    given: &[Value],
    new_target: Value,
) -> Next {
    let bound = &web(s.interpreter.store).bound[usize::from(number)];
    let mut call = call_of(s, callee, this, new_target);
    came(does_judged(&mut call, bound, given))
}

fn call_of<'a, 'i>(
    s: &'a mut Step<'_, 'i>,
    callee: Ref<Object>,
    this: Value,
    new_target: Value,
) -> Call<'a, 'i> {
    Call {
        interpreter: s.interpreter,
        mem: s.mem,
        this,
        arguments: &[],
        new_target,
        callee,
        with: Value::HOLE,
    }
}

fn came(gives: Result<Value, Stop>) -> Next {
    match gives {
        Ok(v) => Next::Return(v),
        Err(stop) => next(stop),
    }
}

/// Why a function of one step gave no value, as what a machine does next.
pub fn next(stop: Stop) -> Next {
    match stop {
        Stop::Throw(v) => Next::Throw(v),
        Stop::Gap(gap) => Next::Gap(gap),
        Stop::Run(machine, given) => Next::Become(machine, given),
        Stop::Invoke(call) => Next::Tail(call),
    }
}

/// js's tables with the interfaces behind them. `is_asked`: a page may make a value of a source by `unknown`, as those of the tests do.
pub fn tables(is_asked: bool) -> Tables {
    let mut tables = Tables::new();
    // What a script without a page has, and none of a page.
    let is_other = |native: &Native| match native.name {
        "createRealm" | "write" => false,
        "unknown" => is_asked,
        _ => true,
    };
    tables.natives.retain(is_other);
    let machine = |tables: &mut Tables, name, own, run| {
        let number = tables.natives.len() as u32;
        let machine = Native::of(0, name, 0, Run::Steps(own, run)).role(Role::Loose);
        tables.natives.push(machine);
        Machine::native(number)
    };
    let mut bound = Vec::new();
    let convert = machine(&mut tables, "convert", 6, convert::convert);
    let arguments = machine(&mut tables, "arguments", 2, convert::arguments);
    let insert = machine(&mut tables, "insert", 5, crate::tree::insert);
    let parse = machine(&mut tables, "parse", 1, crate::markup::parse);
    let dispatch = machine(&mut tables, "dispatch", 10, crate::target::dispatch);
    let report = machine(&mut tables, "report", 1, crate::target::report);
    let reported = machine(&mut tables, "reported", 2, crate::target::reported);
    let violation = machine(&mut tables, "violation", 1, security_policy::report);
    let comply = machine(&mut tables, "comply", 1, trusted_types::comply);
    let judged = machine(&mut tables, "judged", 2, trusted_types::judged);
    let may_compile = machine(&mut tables, "may_compile", 1, security_policy::may_compile);
    tables.may_compile = Some(may_compile);
    tables.code_of = trusted_types::code_of;
    let checkpoint = machine(&mut tables, "checkpoint", 1, crate::target::checkpoint);
    let rejections = machine(&mut tables, "rejections", 2, crate::target::rejections);
    let compile = machine(&mut tables, "compile", 2, handler::compile);
    let abort = machine(&mut tables, "abort", 3, crate::abort::abort);
    let time_out = machine(&mut tables, "time_out", 0, crate::abort::time_out);
    let timer = machine(&mut tables, "timer", 1, tasks::timer);
    let frame = machine(&mut tables, "frame", 4, rendering::frame);
    let callbacks = machine(&mut tables, "frame callbacks", 4, tasks::callbacks);
    let resized = machine(&mut tables, "resize observers", 4, resize::resized);
    let finish_all = machine(
        &mut tables,
        "finish all",
        0,
        animation::playback::finish_all,
    );
    let keyframe = machine(&mut tables, "keyframe", 5, animation::argument::read_one);
    let keyframes = machine(&mut tables, "keyframes", 4, animation::argument::read);
    let resizes = machine(&mut tables, "window resizes", 0, window::resizes);
    let visibility = machine(&mut tables, "visibility", 1, crate::visibility::changes);
    let canvas_commits = machine(&mut tables, "canvas commits", 1, canvas::commits);
    let placeholder = machine(&mut tables, "placeholder", 0, canvas::placeholder);
    let crossed = machine(&mut tables, "intersections", 0, intersection::crossed);
    let buffer_full = machine(&mut tables, "buffer full", 2, crate::performance::full);
    let load_ends = machine(&mut tables, "load ends", 0, crate::load_timing::load_ends);
    let paints = machine(&mut tables, "paints", 2, crate::paint_timing::marks);
    let largest = machine(&mut tables, "largest", 2, crate::largest_paint::looks);
    let shifts = machine(&mut tables, "shifts", 4, crate::layout_shift::looks);
    let comes_near = machine(
        &mut tables,
        "comes_near",
        0,
        crate::intersection::comes_near,
    );
    let tells = machine(
        &mut tables,
        "intersection observers",
        3,
        intersection::tells,
    );
    let fire = machine(&mut tables, "fire", 0, tasks::fire);
    let becomes = machine(&mut tables, "becomes", 1, tasks::becomes);
    let svg_loads = machine(
        &mut tables,
        "svg_loads",
        crate::svg_load::CELLS,
        crate::svg_load::loads,
    );
    let content_loaded = machine(&mut tables, "content_loaded", 1, tasks::content_loaded);
    let shows = machine(&mut tables, "shows", 0, tasks::shows);
    let execute = machine(&mut tables, "execute", 2, script::execute);
    let loaded = machine(&mut tables, "loaded", 1, script::loaded);
    let idle = machine(&mut tables, "idle", 1, tasks::idle);
    let fetched = machine(&mut tables, "fetched", 0, crate::fetch::fetched);
    let consumed = machine(&mut tables, "consumed", 1, crate::body::consumed);
    let compiles_wasm = machine(&mut tables, "compiles_wasm", 1, crate::wasm::compiles);
    let streams_wasm = machine(&mut tables, "streams_wasm", 0, crate::wasm::streamed);
    let promised = machine(&mut tables, "promised", 1, promised);
    let clone = machine(&mut tables, "clone", 4, crate::clone::clone);
    let deliver = machine(&mut tables, "deliver", 0, crate::channel::deliver);
    let said = crate::channel::deliver_said;
    let deliver_said = machine(&mut tables, "deliver_said", 2, said);
    let send = machine(&mut tables, "send", 3, crate::channel::send);
    let worker_runs = machine(&mut tables, "worker runs", 1, crate::worker::runs);
    let worker_says = machine(&mut tables, "worker says", 0, crate::worker::says);
    let worker_failed = machine(&mut tables, "worker failed", 1, crate::worker::failed);
    let worker_connects = machine(
        &mut tables,
        "worker connects",
        0,
        crate::shared_worker::connected,
    );
    let worker_threw = machine(&mut tables, "worker threw", 0, crate::shared_worker::threw);
    let mut service = |name, own, run| machine(&mut tables, name, own, run);
    let service_changed = service("service changed", 1, service_workers::is_changed);
    let service_did = service("service did", 0, service_workers::acts::is_done);
    let service_event = service("service event", 1, service_workers::scope::dispatches);
    let service_ran = service("service ran", 0, service_workers::scope::ran);
    let service_waited = service("service waited", 2, service_workers::scope::waited);
    let service_done = service("service done", 0, service_workers::scope::done);
    let service_makes = service("service makes", 6, service_workers::made::made);
    let url_pattern = service("URL pattern", 6, crate::url_pattern::makes);
    let service_answers = service("service answers", 0, service_workers::scope::answers);
    let service_reads = service("service reads", 0, crate::streams::body::sends_on);
    let message = machine(&mut tables, "message", 2, crate::channel::from_outside);
    let calls = machine(&mut tables, "calls", 3, crate::uncalled::call);
    let calls_in_place = machine(&mut tables, "calls_in_place", 3, crate::uncalled::in_place);
    let clicked = machine(&mut tables, "clicked", 5, crate::person::click);
    let fills = machine(&mut tables, "fills", 4, crate::filling::fills);
    let points = machine(&mut tables, "points", 7, crate::pointer::points);
    let looks = machine(&mut tables, "looks", 0, crate::pointer::looks);
    let turns = machine(&mut tables, "turns", 0, crate::pointer::turns);
    let slides = machine(&mut tables, "slides", 0, crate::scroll_bar::slides);
    let types = machine(&mut tables, "types", 1, crate::keys::types);
    let hears_key = machine(&mut tables, "hears_key", 2, crate::keys::hears_key);
    let drag_starts = machine(&mut tables, "drag_starts", 3, crate::drag::starts);
    let drag_tells = machine(&mut tables, "drag_tells", 0, crate::drag::tells_in);
    let drag_over = machine(&mut tables, "drag_over", 5, crate::drag::over);
    let drag_ended = machine(&mut tables, "drag_ended", 1, crate::drag::ended);
    let drag_scrolls = machine(&mut tables, "drag_scrolls", 0, crate::drag::scrolls_on);
    let drop_writes = machine(&mut tables, "drop_writes", 3, crate::editing::drop::writes);
    let screen_answers = machine(&mut tables, "screen_answers", 1, crate::fullscreen::answers);
    let screen_settles = machine(&mut tables, "screen_settles", 2, crate::fullscreen::settles);
    let had_ping = machine(&mut tables, "had_ping", 1, crate::keys::had_ping);
    let notify = machine(&mut tables, "notify", 5, crate::observer::notify);
    let arrived = machine(&mut tables, "arrived", 1, module::arrived);
    let import_map = machine(&mut tables, "import_map", 4, crate::import_map::register);
    let javascript = machine(&mut tables, "javascript", 2, crate::javascript::evaluate);
    let activate = machine(&mut tables, "activate", 2, crate::activation::activate);
    let exchange = machine(&mut tables, "exchange", 1, crate::exchange::proceed);
    let socket = machine(&mut tables, "socket", 2, crate::web_socket::told);
    let events = machine(&mut tables, "events", 2, crate::event_source::told);
    let extract = machine(&mut tables, "extract", 1, crate::body::extract);
    let parse_document = machine(
        &mut tables,
        "parse_document",
        2,
        crate::markup::parse_document,
    );
    let writes_apart = machine(&mut tables, "writes_apart", 1, crate::reopen::writes_apart);
    let zooms = machine(&mut tables, "zooms", 2, crate::picture_document::click);
    let parse_xml = machine(&mut tables, "parse_xml", 1, crate::markup::parse_xml);
    let parse_xml_fragment = machine(&mut tables, "parse_xml", 1, crate::xml_markup::parse);
    let serialize_xml = machine(
        &mut tables,
        "serialize_xml",
        crate::xml_markup::CELLS,
        crate::xml_markup::serialize,
    );
    let serialize = machine(&mut tables, "serialize", 6, |s| {
        crate::markup::serialize(s, crate::markup::Of::Inside)
    });
    let reset = machine(&mut tables, "reset", 1, crate::forms::reset);
    let collect = machine(&mut tables, "collect", 2, crate::form_data::collect);
    let reads_file = machine(&mut tables, "reads_file", 1, crate::file_reader::reads);
    let answers = machine(&mut tables, "answers", 0, crate::request::answers);
    let submit = machine(&mut tables, "submit", 4, crate::submission::submit);
    let depart = machine(&mut tables, "depart", 2, crate::history::depart);
    let validate = machine(&mut tables, "validate", 3, crate::validity::validate);
    let ask_to_leave = machine(&mut tables, "ask_to_leave", 2, crate::unload::ask);
    let hide = machine(&mut tables, "hide", 2, crate::unload::hide);
    let saves = machine(&mut tables, "saves", 4, crate::saving::saves);
    let refresh = machine(&mut tables, "refresh", 0, crate::refresh::refresh);
    let toggle = machine(&mut tables, "toggle", 0, crate::details::toggle);
    let restore = machine(&mut tables, "restore", 1, crate::history::restore);
    let keep = machine(&mut tables, "keep", 4, crate::kept::write);
    let leaves_page = machine(&mut tables, "leaves_page", 3, crate::channel::says);
    let run_module = machine(&mut tables, "run_module", 1, module::run);
    let observe = machine(&mut tables, "observe", 3, crate::timeline::notify);
    let tells_reports = machine(&mut tables, "tells_reports", 1, crate::reporting::tells);
    let delivers = machine(&mut tables, "delivers", 0, crate::reporting::delivers);
    let traverse = machine(&mut tables, "traverse", 0, crate::history::traverse);
    let entered = machine(&mut tables, "entered", 1, crate::history::tells);
    let goes = machine(&mut tables, "goes", 2, crate::navigation::goes);
    let commits = machine(&mut tables, "commits", 7, crate::navigation::commits);
    let arrives = machine(&mut tables, "arrives", 0, crate::navigation::arrives);
    let finishes = machine(&mut tables, "finishes", 1, crate::navigation::finishes);
    let aborts = machine(&mut tables, "aborts", 2, crate::navigation::aborts);
    let forward = machine(&mut tables, "forward", 1, forward);
    let read_named = machine(&mut tables, "read_named", 1, named::reads_name);
    let write_named = machine(&mut tables, "write_named", 0, named::writes_name);
    let mut function = |run| {
        let number = tables.natives.len() as u32;
        let native = Native::of(0, "", 0, Run::Now(run)).role(Role::Loose);
        tables.natives.push(native);
        number
    };
    let rejects = function(module::rejects);
    let animates = function(crate::smil::heard);
    let reads_named = function(named::read_named);
    let writes_named = function(named::write_named);
    let observable_array = crate::observable_array::traps(&mut tables);
    let parse_address = machine(&mut tables, "parse_address", 5, url_record::parse);
    let encode = machine(&mut tables, "encode", 0, url_record::encode);
    let divide = machine(&mut tables, "divide", 4, search_params::divide);
    let write_form = machine(&mut tables, "write_form", 3, search_params::write);
    let streams = machine(&mut tables, "streams", 1, crate::streams::run);
    let settings = machine(
        &mut tables,
        "settings",
        3,
        crate::streams::strategy::settings,
    );
    let react = machine(&mut tables, "react", 3, custom_elements::react);
    let reacting = machine(&mut tables, "reacting", 2, custom_elements::reacting);
    let walks = machine(&mut tables, "walks", 0, custom_elements::walks);
    let upgrade = machine(&mut tables, "upgrade", 1, custom_elements::upgrade);
    let create = machine(&mut tables, "create", 1, custom_elements::create);
    let construct = machine(&mut tables, "construct", 1, custom_elements::construct_with);
    let parsed = machine(&mut tables, "parsed", 3, custom_elements::parsed);
    let slots_change = machine(&mut tables, "slots_change", 3, crate::shadow::slots_change);
    let area = machine(&mut tables, "area", 1, crate::focus::area);
    let refocus = machine(&mut tables, "refocus", 2, crate::focus::refocus);
    let choice_tells = machine(&mut tables, "choice_tells", 2, crate::select_type::tells);
    let choice_shows = machine(
        &mut tables,
        "choice_shows",
        1,
        crate::select_type::shows_end,
    );
    let finds = machine(&mut tables, "finds", 4, text_finder::finds);
    let searches = machine(&mut tables, "searches", 2, text_finder::searches);
    let finds_next = machine(&mut tables, "finds_next", 1, text_finder::finds_next);
    let shows_found = machine(&mut tables, "shows_found", 2, text_finder::shows_found);
    let menu_opens = machine(&mut tables, "menu_opens", 0, context_menu::opens);
    let menu_by_key = machine(&mut tables, "menu_by_key", 4, context_menu::by_key);
    let menu_does = machine(&mut tables, "menu_does", 0, context_menu::does);
    let picker_opens = machine(&mut tables, "picker_opens", 0, picker::opens);
    let picker_fits = machine(&mut tables, "picker_fits", 0, picker::fits);
    let picker_shows = machine(&mut tables, "picker_shows", 1, picker::shows_chosen);
    let picker_chosen = machine(&mut tables, "picker_chosen", 2, picker::brings_chosen);
    let picker_chose = machine(&mut tables, "picker_chose", 1, picker::chose);
    let picker_draws = machine(&mut tables, "picker_draws", 1, picker::draws);
    let picker_slides = machine(&mut tables, "picker_slides", 1, picker::slides);
    let picker_offers = machine(&mut tables, "picker_offers", 0, picker::offers);
    let picker_renews = machine(&mut tables, "picker_renews", 0, picker::renews);
    let picker_renewed = machine(&mut tables, "picker_renewed", 4, picker::renewed);
    let picker_suggests = machine(&mut tables, "picker_suggests", 2, picker::suggests);
    let files_chosen = machine(&mut tables, "files_chosen", 1, file_chooser::has_chosen);
    let clipboard_settles = machine(
        &mut tables,
        "clipboard_settles",
        1,
        crate::editing::clipboard_promise::settles,
    );
    let clipboard_writes = machine(
        &mut tables,
        "clipboard_writes",
        4,
        crate::editing::clipboard_promise::has_form,
    );
    let clipboard_type = machine(
        &mut tables,
        "clipboard_type",
        1,
        crate::editing::clipboard_item::has_type,
    );
    let picker_reads = machine(&mut tables, "picker_reads", 0, picker::reads);
    let picker_sets = machine(&mut tables, "picker_sets", 1, picker::sets);
    let picker_closed = machine(&mut tables, "picker_closed", 1, picker::closed);
    let attends = machine(&mut tables, "attends", 1, crate::page_focus::attends);
    let loses_focus = machine(&mut tables, "loses_focus", 1, crate::page_focus::loses);
    let gets_focus = machine(&mut tables, "gets_focus", 1, crate::page_focus::gains);
    let shows_focus = machine(&mut tables, "shows_focus", 1, crate::page_focus::shows);
    let views_focus = machine(&mut tables, "views_focus", 2, crate::page_focus::views);
    let tabs = machine(&mut tables, "tabs", 2, crate::page_focus::tabs);
    let frame_shows = machine(&mut tables, "frame_shows", 2, crate::frames::shows);
    let frame_told = machine(&mut tables, "frame_told", 1, crate::frames::told);
    let frame_loads = machine(&mut tables, "frame_loads", 1, crate::frames::loads);
    let retires = machine(&mut tables, "retires", 2, crate::frames::retires);
    let is_closing = machine(&mut tables, "is_closing", 1, crate::auxiliary::is_closing);
    let stop = machine(&mut tables, "stop", 0, crate::stopping::stop);
    let ends_load = machine(&mut tables, "ends_load", 0, crate::stopping::ends_load);
    let framed = machine(&mut tables, "framed", 1, crate::focus::framed);
    let show = machine(&mut tables, "show", 2, crate::view::show);
    let applied = machine(&mut tables, "applied", 4, crate::fragment::applied);
    let removes = machine(&mut tables, "removes", 1, crate::tree::removes);
    let range_contents = machine(&mut tables, "range_contents", 6, crate::range::whole);
    let range_insert = machine(&mut tables, "range_insert", 5, crate::range::insert);
    let cookies_read = machine(&mut tables, "cookies_read", 1, crate::cookie::read);
    let senses = machine(&mut tables, "senses", 0, crate::sensors::tells);
    let calls_back = machine(&mut tables, "calls_back", 1, crate::browser::calls_back);
    let broadcast = machine(&mut tables, "broadcast", 0, crate::broadcast::brings);
    let permission_asked = machine(
        &mut tables,
        "permission_asked",
        1,
        crate::notification::permission_asked,
    );
    let notification_state = machine(
        &mut tables,
        "notification_state",
        1,
        crate::notification::state,
    );
    let posted = machine(&mut tables, "posted", 1, crate::scheduler::posted);
    let lock_granted = machine(&mut tables, "lock_granted", 2, crate::locks::granted);
    let lock_released = machine(&mut tables, "lock_released", 0, crate::locks::released);
    let lock_settles = machine(&mut tables, "lock_settles", 0, crate::locks::settles);
    let normalize = machine(&mut tables, "normalize", 4, crate::subtle::normalize);
    let hashes = machine(&mut tables, "hashes", 3, crate::subtle::hashes);
    let ciphers = machine(&mut tables, "ciphers", 2, crate::subtle::ciphers);
    let derives = machine(&mut tables, "derives", 6, crate::subtle::stretches);
    let powers = machine(&mut tables, "powers", 1, crate::subtle::powers);
    let primes = machine(&mut tables, "primes", 1, crate::subtle::primes);
    let seals = machine(&mut tables, "seals", 2, crate::subtle::seals);
    let render_audio = machine(
        &mut tables,
        "render_audio",
        3,
        crate::audio::render::renders,
    );
    let turn_audio = machine(&mut tables, "turn_audio", 0, crate::audio::context::turns);
    let cache_came = machine(&mut tables, "cache_came", 0, crate::caches::came);
    let cache_put = machine(&mut tables, "cache_put", 0, crate::caches::puts);
    let font_ended = machine(&mut tables, "font_ended", 0, crate::fonts::ended);
    let fonts_loaded = machine(&mut tables, "fonts_loaded", 1, crate::fonts::loaded);
    let to_key = machine(&mut tables, "to_key", 2, crate::indexed_db::key::convert);
    let operate = machine(
        &mut tables,
        "operate",
        4,
        crate::indexed_db::operations::operate,
    );
    let perform = machine(
        &mut tables,
        "perform",
        4,
        crate::indexed_db::transaction::perform,
    );
    let finish_transaction = machine(
        &mut tables,
        "finish_transaction",
        2,
        crate::indexed_db::transaction::finish,
    );
    let abort_transaction = machine(
        &mut tables,
        "abort_transaction",
        0,
        crate::indexed_db::transaction::abort,
    );
    let fail_request = machine(
        &mut tables,
        "fail_request",
        2,
        crate::indexed_db::transaction::fail,
    );
    let tell_abort = machine(
        &mut tables,
        "tell_abort",
        2,
        crate::indexed_db::transaction::tell_abort,
    );
    let proceed = machine(&mut tables, "proceed", 4, crate::indexed_db::open::proceed);
    let keeps_commit = machine(
        &mut tables,
        "keeps_commit",
        5,
        crate::indexed_db::keeping::commits,
    );
    let hears_of_version = machine(
        &mut tables,
        "hears_of_version",
        4,
        crate::indexed_db::open::hears_of_version,
    );
    let force_close = machine(
        &mut tables,
        "force_close",
        4,
        crate::indexed_db::open::force_close,
    );
    let player = machine(&mut tables, "player", 2, crate::player::run);
    let media_source = machine(
        &mut tables,
        "mediaSource",
        1,
        crate::media_source::buffer::run,
    );
    let fill = machine(&mut tables, "fill", 4, crate::own_page::fill);
    let nears = machine(&mut tables, "nears", 2, crate::own_page::nears);
    let image_updates = machine(&mut tables, "image_updates", 0, crate::image::updates);
    let drawn = machine(&mut tables, "drawn", 1, crate::svg_files::drawn);
    let decode = machine(&mut tables, "decode", 3, crate::image::decode);
    let clone_node = machine(&mut tables, "clone_node", 3, |s| {
        crate::node::clone(s, false)
    });
    let selection_changed = machine(
        &mut tables,
        "selection_changed",
        0,
        crate::editing::frame_selection::tell,
    );
    let field_selection_changed = machine(
        &mut tables,
        "field_selection_changed",
        0,
        crate::editing::frame_selection::tell_field,
    );
    let selected = machine(
        &mut tables,
        "selected",
        0,
        crate::editing::frame_selection::tell_select,
    );
    let selects_all = machine(
        &mut tables,
        "selects_all",
        1,
        crate::editing::frame_selection::selects_all,
    );
    let selects = machine(
        &mut tables,
        "selects",
        1,
        crate::editing::selection_controller::selects,
    );
    let edits = machine(&mut tables, "edits", 2, crate::editing::edits::applies);
    let composes = machine(
        &mut tables,
        "composes",
        2,
        crate::editing::composition::does,
    );
    let writes_text = machine(&mut tables, "writes_text", 1, crate::typing::writes_text);
    let does_edit = machine(&mut tables, "does_edit", 3, crate::editing::edits::does);
    let does_in_field = machine(
        &mut tables,
        "does_in_field",
        2,
        crate::editing::field_commands::does,
    );
    let executes = machine(&mut tables, "executes", 2, crate::editing::exec::executes);
    let turns_back = machine(
        &mut tables,
        "turns_back",
        2,
        crate::editing::edits::turns_back,
    );
    let copies = machine(&mut tables, "copies", 2, crate::editing::clipboard::copies);
    let styled_markup = machine(
        &mut tables,
        "styled_markup",
        crate::editing::styled_markup::CELLS,
        crate::editing::styled_markup::write,
    );
    let sanitizes = machine(
        &mut tables,
        "sanitizes",
        crate::editing::sanitized::CELLS,
        crate::editing::sanitized::sanitizes,
    );
    let pastes = machine(&mut tables, "pastes", 3, crate::editing::clipboard::pastes);
    let selection_scrolls = machine(
        &mut tables,
        "selection_scrolls",
        0,
        crate::editing::selection_controller::autoscrolls,
    );
    let settled = machine(&mut tables, "settled", 1, custom_elements::settled);
    let raised =
        toggling::Machines::new(&mut |name, own, run| machine(&mut tables, name, own, run));
    let sizes = crate::streams::sizes(&mut tables);
    for interface in INTERFACES {
        let above = interface.parent.map(prototype_home);
        let above = match interface.name {
            "DOMException" => Intrinsic::ErrorPrototype as builtins::Home,
            _ => above.unwrap_or(Intrinsic::ObjectPrototype as builtins::Home),
        };
        tables.homes.push(Made {
            class: Class::Ordinary,
            above: Some(above),
        });
        let above = interface.parent.map(constructor_home);
        tables.homes.push(Made {
            class: Class::Native,
            above: Some(above.unwrap_or(Intrinsic::FunctionPrototype as builtins::Home)),
        });
    }
    for home in Home::all() {
        constructor(&mut tables, &mut bound, home);
    }
    let mut unforgeable = Vec::new();
    for home in Home::all() {
        let own = members(&mut tables, &mut bound, home);
        unforgeable.extend(own.map(|(object, names)| (home, object, names)));
    }
    for (alias, name) in crate::ALIASES {
        let global = Intrinsic::Global as builtins::Home;
        let same = Constant::SameAs(global, name);
        tables.constants.push((global, alias, same, HIDDEN));
    }
    crate::ambient::console(&mut tables);
    crate::remote::functions(&mut tables);
    crate::wasm::members(&mut tables);
    crate::css::namespace(&mut tables);
    let pairs = |home: &Home| {
        let iterable = home.interface().special.iterable;
        built(*home).is_some() && iterable.is_some_and(|of| of.len() == 2)
    };
    let pairs: Vec<Home> = Home::all().filter(pairs).collect();
    let iterators = pairs
        .into_iter()
        .map(|home| (home, iterable::members(&mut tables, home)));
    let iterators = iterators.collect();
    let stream_iterator = crate::streams::iterator(&mut tables);
    let globals = Home::all().filter(|home| home.interface().is_global);
    let globals = globals.map(|home| (home.interface().exposed, prototype_home(home)));
    tables.global = (Class::Platform, globals.collect());
    let resolve = Native::of(
        0,
        "resolve",
        1,
        Run::Steps(0, crate::import_map::meta_resolve),
    );
    tables.resolve = Some(tables.natives.len() as u32);
    tables.natives.push(resolve.role(Role::Later));
    tables.exotic = Exotic {
        own: |interpreter, mem, r, key| {
            named::own(interpreter, mem, r, key)
                .or_else(|| collection::own(interpreter, mem, r, key))
        },
        indices: collection::indices,
        names: named::names,
        reads: named::reads,
        writes: named::writes,
        calls: collection::calls,
        keeps: named::keeps,
        deletes: named::deletes,
    };
    // A machine of a member has a number of its own beside that of the function that begins it. Those that ask who called stand together.
    for asks in [false, true] {
        let first = tables.natives.len() as u32;
        for of in &mut bound {
            if let Does::Built(Act::Steps(own, run)) = of.does
                && asks_caller(of) == asks
            {
                let number = tables.natives.len() as u32;
                let machine = Native::of(0, of.name, 0, Run::Steps(own, run)).role(Role::Loose);
                tables.natives.push(machine);
                of.does = Does::Machine(number);
            }
        }
        let numbers = [first, tables.natives.len() as u32].map(|of| Machine::native(of).number());
        tables.asks_caller = numbers[0]..numbers[1];
    }
    tables.more = Box::new(Web {
        sinks: bound.iter().map(sinks_of).collect(),
        bound,
        convert,
        insert,
        parse,
        dispatch,
        report,
        reported,
        checkpoint,
        rejections,
        compile,
        abort,
        time_out,
        timer,
        frame,
        callbacks,
        resized,
        crossed,
        finish_all,
        keyframe,
        keyframes,
        resizes,
        visibility,
        canvas_commits,
        placeholder,
        comes_near,
        paints,
        largest,
        shifts,
        buffer_full,
        load_ends,
        tells,
        fire,
        becomes,
        svg_loads,
        content_loaded,
        shows,
        execute,
        loaded,
        frame_shows,
        frame_loads,
        retires,
        is_closing,
        stop,
        ends_load,
        frame_told,
        parse_address,
        encode,
        divide,
        write_form,
        iterators,
        stream_iterator,
        sizes,
        react,
        reacting,
        walks,
        upgrade,
        create,
        construct,
        parsed,
        settled,
        slots_change,
        area,
        refocus,
        choice_tells,
        choice_shows,
        finds,
        searches,
        finds_next,
        shows_found,
        menu_opens,
        menu_by_key,
        menu_does,
        picker_opens,
        picker_fits,
        picker_shows,
        picker_chosen,
        picker_chose,
        picker_draws,
        picker_slides,
        clipboard_settles,
        clipboard_writes,
        clipboard_type,
        files_chosen,
        picker_offers,
        picker_renews,
        picker_renewed,
        picker_suggests,
        picker_reads,
        picker_sets,
        picker_closed,
        attends,
        loses_focus,
        gets_focus,
        shows_focus,
        views_focus,
        tabs,
        framed,
        show,
        applied,
        removes,
        range_contents,
        range_insert,
        clone_node,
        player,
        media_source,
        image_updates,
        drawn,
        fill,
        nears,
        decode,
        normalize,
        hashes,
        ciphers,
        derives,
        powers,
        primes,
        seals,
        render_audio,
        turn_audio,
        cache_came,
        cache_put,
        cookies_read,
        senses,
        calls_back,
        broadcast,
        permission_asked,
        notification_state,
        posted,
        lock_granted,
        lock_released,
        lock_settles,
        font_ended,
        fonts: Mutex::default(),
        fonts_loaded,
        to_key,
        operate,
        perform,
        finish_transaction,
        abort_transaction,
        fail_request,
        tell_abort,
        proceed,
        keeps_commit,
        hears_of_version,
        force_close,
        selection_changed,
        field_selection_changed,
        selected,
        selects_all,
        selects,
        edits,
        does_edit,
        composes,
        writes_text,
        does_in_field,
        executes,
        turns_back,
        copies,
        pastes,
        styled_markup,
        sanitizes,
        selection_scrolls,
        streams,
        settings,
        idle,
        fetched,
        consumed,
        compiles_wasm,
        violation,
        comply,
        judged,
        streams_wasm,
        promised,
        clone,
        deliver,
        deliver_said,
        send,
        worker_runs,
        worker_says,
        worker_failed,
        worker_connects,
        worker_threw,
        service_changed,
        service_did,
        service_event,
        service_ran,
        service_waited,
        service_done,
        service_makes,
        url_pattern,
        service_answers,
        service_reads,
        message,
        clicked,
        fills,
        calls,
        calls_in_place,
        points,
        looks,
        turns,
        slides,
        types,
        hears_key,
        drag_starts,
        drag_tells,
        drag_over,
        drag_ended,
        drag_scrolls,
        drop_writes,
        screen_answers,
        screen_settles,
        had_ping,
        notify,
        observe,
        tells_reports,
        delivers,
        arrived,
        run_module,
        import_map,
        javascript,
        activate,
        restore,
        toggle,
        raised,
        ask_to_leave,
        saves,
        hide,
        refresh,
        submit,
        depart,
        validate,
        answers,
        collect,
        reads_file,
        keep,
        leaves_page,
        reset,
        exchange,
        socket,
        events,
        extract,
        parse_document,
        writes_apart,
        zooms,
        parse_xml,
        parse_xml_fragment,
        serialize_xml,
        serialize,
        rejects,
        animates,
        observable_array,
        traverse,
        entered,
        goes,
        commits,
        arrives,
        finishes,
        aborts,
        forward,
        read_named,
        write_named,
        reads_named,
        writes_named,
        arguments,
        unforgeable,
    });
    tables.thread = |store| {
        Box::new(Thread {
            prints_errors: false,
            decodes: DECODED,
            threw: Vec::new(),
            missed: Vec::new(),
            listens: Vec::new(),
            curves: HashMap::default(),
            addresses: HashMap::default(),
            notes: false,
            has_person: false,
            has_tabs: false,
            has_frame: false,
            sized: Vec::new(),
            happened: Vec::new(),
            said: Vec::new(),
            html: Html::new(store),
            audio: Default::default(),
            listeners: platform::own_name(store, "listeners"),
            request: platform::own_name(store, "request"),
            image: platform::own_name(store, "image"),
            drawing: platform::own_name(store, "drawing"),
            player: platform::own_name(store, "player"),
            scrolled: platform::own_name(store, "scrolled"),
            choice: platform::own_name(store, "choice"),
            canvas: platform::own_name(store, "canvas"),
            looks: Default::default(),
            canvases: canvas::Canvases::default(),
            policies: RefCell::default(),
            faces: None,
            images: None,
            handlers: handler::Names::new(store),
            queries: Queries::default(),
            xpaths: crate::xpath::Programs::default(),
            styles: Blocks::default(),
            sheets: sheets::Read::default(),
        })
    };
    tables
}

/// Web IDL §3.3.17 [SecureContext]: takes the members that a page without a secure context does not find.
pub fn hide_secure(interpreter: &mut Interpreter<'_>, mem: &mut Mem) {
    let store = interpreter.store;
    let mut hidden: Vec<(Ref<Object>, HashSet<Name>)> = Vec::new();
    let mut hides = |r, name| match hidden.iter_mut().find(|(of, _)| *of == r) {
        Some((_, names)) => _ = names.insert(name),
        None => hidden.push((r, HashSet::from([name]))),
    };
    for of in &web(store).bound {
        if of.flags & flag::SECURE != 0 {
            let r = Realm::home(mem, interpreter.realm, object_home(of.home));
            hides(r, store.name(of.name));
        }
    }
    let global = interpreter.intrinsic(mem, Intrinsic::Global);
    for home in Home::all() {
        if home.interface().is_secure {
            hides(global, store.name(home.interface().name));
        }
    }
    for (r, names) in hidden {
        interpreter.take_names(mem, r, |name| names.contains(&name));
    }
}

/// The algorithms of an interface that a page finds: one of `BUILT`, an event's or an HTML element's.
pub fn built(home: Home) -> Option<Vec<Built>> {
    let of = |home| BUILT.iter().find(|of| of.0 == home).map(|of| of.1.concat());
    if let Some(mut own) = of(home) {
        // What a worker's global object, its navigator and its location have of the mixins that a window's have too.
        let window = match home {
            Home::WorkerGlobalScope
            | Home::DedicatedWorkerGlobalScope
            | Home::SharedWorkerGlobalScope
            | Home::ServiceWorkerGlobalScope => Home::Window,
            Home::WorkerNavigator => Home::Navigator,
            Home::WorkerLocation => Home::Location,
            _ => return Some(own),
        };
        let mut shared = of(window).expect("a page has them");
        shared.retain(|built| {
            let has = |member: &Member| member.name == built.name;
            home.interface().members.iter().any(has)
                && !own.iter().any(|own| own.name == built.name)
        });
        own.append(&mut shared);
        return Some(own);
    }
    if event::is_whole(home) {
        let mut above = home.interface().parent;
        while let Some(of) = above {
            if !event::is_whole(of) && !BUILT.iter().any(|built| built.0 == of) {
                return None;
            }
            above = of.interface().parent;
        }
        return Some(event::NEW_ONE.to_vec());
    }
    // An element of the interface is made whatever stands of it, so its constructor is there to ask what an element is.
    (home.is(Home::HTMLElement) || home.is(Home::SVGElement)).then(Vec::new)
}

fn sinks_of(bound: &Bound) -> Takes {
    match bound.side {
        Side::Get => Takes::None,
        Side::Set | Side::Call | Side::New => {
            trusted_types::takes(bound.home, bound.name, &bound.takes)
        }
    }
}

fn native(bound: &mut Vec<Bound>, home: builtins::Home, of: Bound) -> Native {
    let length = of.takes.iter().map(|takes| needs(takes)).min().unwrap_or(0) as u8;
    let mut native = Native::of(home, of.name, length, Run::Now(enter));
    // Web IDL §3.3.7 [Exposed].
    let interface = of.home.interface();
    let mut members = interface.members.iter();
    let member = members.find(|member| of.side != Side::New && member.name == of.name);
    native.kinds = member.map_or(interface.exposed, |member| member.exposed(interface));
    native.data = u16::try_from(bound.len()).expect("fewer than 2^16 functions");
    bound.push(of);
    native
}

/// Web IDL §3.7.1 Interface object, a property of the global object if the interface is built.
fn constructor(tables: &mut Tables, bound: &mut Vec<Bound>, home: Home) {
    let interface = home.interface();
    let of = built(home);
    let does = of.iter().flatten().find(|built| built.name == NEW);
    assert!(
        does.is_none() || !interface.constructors.is_empty(),
        "{} has no constructor to build",
        interface.name
    );
    let native = native(
        bound,
        Intrinsic::Global as builtins::Home,
        Bound {
            home,
            name: interface.name,
            side: Side::New,
            flags: 0,
            does: match does {
                Some(built) => Does::Built(built.does),
                None if home.is(Home::HTMLElement) => Does::Makes,
                None => Does::Refuses,
            },
            takes: interface.constructors.to_vec(),
            promises: false,
        },
    );
    let prototype = Some(prototype_home(home));
    let mut native = native.role(match of {
        _ if interface.is_nameless => Role::Abstract(None),
        Some(_) => Role::Constructor(prototype),
        None => Role::Abstract(prototype),
    });
    native.is = Some(constructor_home(home));
    tables.natives.push(native);
    let factory = of.iter().flatten().find(|built| built.name == FACTORY);
    if let Some(built) = factory {
        let (name, takes) = interface.factory.expect("a factory of the interface");
        let bound_to = Bound {
            home,
            name,
            side: Side::New,
            flags: 0,
            does: Does::Built(built.does),
            takes: vec![takes],
            promises: false,
        };
        let native = self::native(bound, Intrinsic::Global as builtins::Home, bound_to);
        tables
            .natives
            .push(native.role(Role::Factory(prototype_home(home))));
    }
    let tag = Constant::Text(interface.name);
    tables
        .constants
        .push((prototype_home(home), "@@toStringTag", tag, CONFIGURABLE));
    for (name, value) in interface.constants {
        for of in [prototype_home(home), constructor_home(home)] {
            tables
                .constants
                .push((of, name, Constant::Number(*value), ENUMERABLE));
        }
    }
}

/// Web IDL §3.7.6 Attributes: the members of a global interface are the object's own, and of another those of its prototype.
fn object_home(home: Home) -> builtins::Home {
    match home.interface().is_global {
        true => Intrinsic::Global as builtins::Home,
        false => prototype_home(home),
    }
}

/// Puts the members of an interface where a page finds them. Returns the object with those that go to each object of the interface,
/// and their names.
fn members(
    tables: &mut Tables,
    bound: &mut Vec<Bound>,
    home: Home,
) -> Option<(builtins::Home, Vec<&'static str>)> {
    let interface = home.interface();
    let is_built = built(home).is_some();
    let of = built(home).unwrap_or_default();
    for built in &of {
        let name = built.name.strip_prefix("static ").unwrap_or(built.name);
        let has = interface.members.iter().any(|member| member.name == name);
        assert!(
            has || built.name == NEW
                || built.name == FACTORY
                || built.name == STRINGIFIER && interface.special.stringifier == Some(""),
            "{} has no member {}",
            interface.name,
            built.name
        );
    }
    // Web IDL §3.7.6 Attributes: those of a global interface are the object's own.
    let object = object_home(home);
    let mut unforgeable: Option<(builtins::Home, Vec<&'static str>)> = None;
    for member in interface.members {
        // A name in two words is that of a static one beside another.
        let is_static = member.flags & flag::STATIC != 0;
        let named = |built: &&Built| built.name.strip_prefix("static ") == Some(member.name);
        let built = of.iter().find(named).filter(|_| is_static);
        let built = built.or_else(|| of.iter().find(|built| built.name == member.name));
        let object = if member.flags & flag::STATIC != 0 {
            constructor_home(home)
        } else if member.flags & flag::UNFORGEABLE != 0 && !interface.is_global && built.is_some() {
            let (object, names) = unforgeable.get_or_insert_with(|| {
                tables.homes.push(Made {
                    class: Class::Ordinary,
                    above: Some(Intrinsic::ObjectPrototype as builtins::Home),
                });
                (tables.homes.len() as builtins::Home - 1, Vec::new())
            });
            names.push(member.name);
            *object
        } else {
            object
        };
        match &member.what {
            What::Attribute(takes, set, reflects) => {
                accessors(
                    tables,
                    bound,
                    home,
                    object,
                    member,
                    built,
                    takes,
                    *set,
                    reflects.as_ref(),
                );
            }
            What::Operation(signatures) => {
                let Some(built) = built else { continue };
                let of = Bound {
                    home,
                    name: member.name,
                    side: Side::Call,
                    flags: member.flags,
                    does: Does::Built(built.does),
                    takes: signatures.iter().map(|signature| signature.takes).collect(),
                    promises: signatures.iter().any(|signature| {
                        matches!(TYPES[signature.gives as usize], Type::Promise(_))
                    }),
                };
                let attributes = match member.flags & flag::UNFORGEABLE {
                    0 => PLAIN,
                    _ => ENUMERABLE,
                };
                tables
                    .natives
                    .push(native(bound, object, of).role(Role::Fixed(attributes)));
            }
        }
    }
    if let Some(of_text) = interface.special.stringifier
        && let Some(built) = of.iter().find(|built| match of_text {
            "" => built.name == STRINGIFIER,
            of_text => built.name == of_text,
        })
    {
        // Web IDL §3.7.8 Stringifiers, of an attribute or with an algorithm of its own.
        let of = Bound {
            home,
            name: "toString",
            side: Side::Call,
            flags: 0,
            does: Does::Built(built.does),
            takes: vec![&[]],
            promises: false,
        };
        let native = native(bound, object, of).role(Role::Fixed(PLAIN));
        tables.natives.push(native);
    }
    if interface.special.indexed_getter && is_built {
        // Web IDL §3.7.9 Iterable declarations: what is indexed iterates as an array does.
        let values = Constant::Same(Intrinsic::ArrayPrototype, "values");
        tables
            .constants
            .push((object, "@@iterator", values, HIDDEN));
        if interface.special.iterable.is_some() {
            for name in ["entries", "forEach", "keys", "values"] {
                let same = Constant::Same(Intrinsic::ArrayPrototype, name);
                tables.constants.push((object, name, same, PLAIN));
            }
        }
    }
    let hidden = |member: &&Member| {
        member.flags & flag::UNSCOPABLE != 0 && of.iter().any(|built| built.name == member.name)
    };
    let names: Vec<_> = interface
        .members
        .iter()
        .filter(hidden)
        .map(|member| member.name)
        .collect();
    if !names.is_empty() {
        tables.unscopables.push((object, names));
    }
    unforgeable
}

#[allow(clippy::too_many_arguments)]
fn accessors(
    tables: &mut Tables,
    bound: &mut Vec<Bound>,
    home: Home,
    object: builtins::Home,
    member: &'static Member,
    built: Option<&Built>,
    takes: Arguments,
    set: Set,
    reflects: Option<&'static Reflect>,
) {
    let reads = match (built, reflects) {
        (Some(built), _) => Does::Built(built.does),
        _ if let Type::Is(of) = TYPES[takes[0].0 as usize]
            && svg::is_built(home, member.name, of) =>
        {
            Does::Object(of)
        }
        (None, Some(reflects)) if reflects.reads && reflect::is_built(reflects) => {
            Does::Reflects(reflects)
        }
        _ if handler::is_one(member) && self::built(home).is_some() => Does::Handler,
        _ => match event::field(home, member.name) {
            Some(place) if self::built(home).is_some() => Does::Field(place),
            _ => return,
        },
    };
    let of = |side, does, takes| Bound {
        home,
        name: member.name,
        side,
        flags: member.flags,
        does,
        takes,
        promises: false,
    };
    let getter = native(bound, object, of(Side::Get, reads, Vec::new()));
    tables.natives.push(getter.role(Role::Getter));
    let writes = match (set, built.and_then(|built| built.sets), reflects) {
        (Set::Never, ..) => return,
        (Set::Yes, Some(sets), _) => Does::Built(sets),
        (Set::Yes, None, Some(reflects)) => Does::Reflects(reflects),
        (Set::Yes, None, None) if handler::is_one(member) => Does::Handler,
        (Set::Yes, None, None) => {
            panic!(
                "{}.{} has no algorithm that writes it",
                home.interface().name,
                member.name
            )
        }
        (set, ..) => Does::Sets(set),
    };
    let setter = native(bound, object, of(Side::Set, writes, vec![takes]));
    tables.natives.push(setter.role(Role::Setter));
}
