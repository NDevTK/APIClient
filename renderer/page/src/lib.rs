//! A document that runs: its parser, its scripts and what waits for its turn, in one world. What a page is lies in the world's
//! records and on its stack, so it rests anywhere, a fork copies it and any thread goes on with it.
//!
//! `run` goes on until the page has to be told something: what a script it asked for holds, or that time passes.
#![forbid(unsafe_code)]

pub mod drawing;
pub mod own_lines;
pub mod picture;
mod selected;
pub mod source;
mod workers;

use media::Facts;
use renderer_base::Work;
use renderer_dom::{Changes, Node, Tree, node};
use renderer_heap::{Heap, Kind, List, Mem, Ref, Value, World, record};
use renderer_html::{Parser, Place, Start};
use renderer_js::call::WHOSE;
pub use renderer_js::closures::Held;
use renderer_js::closures::{self, Closure, Met};
use renderer_js::interpret::{self, Interpreter};
use renderer_js::machine::{self, Machine, operands};
use renderer_js::object::{Class, Object, ObjectValue, Row, tag};
use renderer_js::realm::{Intrinsic, Realm};
use renderer_js::store::{Name, Store};
use renderer_js::text;
use renderer_js::unknown::{Path, example};
pub use renderer_web::body::ahead as text_of_script;
pub use renderer_web::caches::does as caches;
pub use renderer_web::context_menu::Choice;
use renderer_web::cookie;
pub use renderer_web::editing::composition::Composes;
pub use renderer_web::estimate::Weighs;
use renderer_web::filling;
pub use renderer_web::filling::{Offers, Sort as Entered};
use renderer_web::frames::Frame;
pub use renderer_web::headers::is_method;
pub use renderer_web::history::Steps;
pub use renderer_web::indexed_db::does as databases;
use renderer_web::load_timing;
use renderer_web::loading;
pub use renderer_web::loading::Reads;
pub use renderer_web::locks::does as locks;
pub use renderer_web::markup::Gives;
pub use renderer_web::media_types;
use renderer_web::media_types::{DECODED, Family};
pub use renderer_web::member::{Faces, FilmPicture, Images, ReadsImage};
use renderer_web::member::{thread, web};
pub use renderer_web::kept::texts as texts_of;
pub use renderer_web::others::{self, Became, Post, is_given};
pub use renderer_web::own_page::Edit;
pub use renderer_web::person::By;
pub use renderer_web::picker;
pub use renderer_web::player::{Break as FilmBreak, Does as FilmDoes, Shot};
use renderer_web::reopen::{Ended, Opened};
use renderer_web::request::{self, Request};
pub use renderer_web::request::{
    Aim, Client, Destination, Disposition, Filter, ImageFile, Own, Parts, Parts as RequestParts,
    Reply, Says, Sent, Sides, SourceGuard, Use, Wants, fragment_of,
};
pub use renderer_web::request::{Comes, Ends};
pub use renderer_web::root::{Around, Flags, Inherited};
use renderer_web::script::{self, Prepared, Prepares};
pub use renderer_web::search_params::name_in;
pub use renderer_web::service_workers;
use renderer_web::service_workers::made::{self, Made};
pub use renderer_web::shared_worker;
use renderer_web::sheets::{self, Beside};
pub use renderer_web::simple_dialog::Kind as Asks;
use renderer_web::simple_dialog::{self, Dialog};
use renderer_web::stopping;
pub use renderer_web::storage::Kind as Area;
use renderer_web::talk;
pub use renderer_web::talk::{Event, Said, Talk};
use renderer_web::tasks::{self, Ready};
use renderer_web::uncalled;
pub use renderer_web::visit::{
    Act, Bounds, Browser, Carried, Changed, Clip, Copied, Entry, File, Framing, Goes, Happened,
    Hints, How, Key, Keys, Load, Navigated, NavigationType, Noted, Permits, Permitted, Pointer,
    Routed, Sizes, TextPiece, Timing, Visit, Window,
};
pub use renderer_web::web_socket::Heard;
use renderer_web::{
    body, custom_elements, document, element, event_timing, exchange, frames, history, javascript,
    links, long_task, markup, pace, person, rendering, reopen, scan, svg_load, target, visit,
    window, xml_markup,
};
use renderer_xml::Parser as Xml;
use std::collections::HashMap;
use std::sync::Arc;

record! {
    /// What the world's anchor names, and nothing beside it is held outside of the world.
    pub struct Page = 20 {
        /// 1 while the parser reads what the script on top of the stack writes.
        parses: u8,
        /// 1 if who runs the page was told that nothing is left to do now: then time goes on.
        waited: u8,
        /// What the stack is for, a `Runs`.
        runs: u16,
        /// 1 where the person did something whose task did not begin yet.
        acted: u16,
        path: Ref<Path>,
        /// The outermost of its documents whose container, if it has one, is in another renderer: the first of those that are there. Its window's
        /// realm is that of the last where none is.
        top: Ref<Frame>,
        realm: Ref<Realm>,
        /// The one whose task the stack is.
        here: Ref<Frame>,
        /// The one whose parser reads what the script on top of the stack writes, which may be of another.
        into: Ref<Frame>,
                /// The request that the script on top of the stack stands still for.
        pauses: Ref<Request>,
        /// The dialog that it stands still for.
        dialog: Ref<Dialog>,
        /// The request that the machine at the bottom of the stack ends.
        running: Ref<Request>,
                /// The title that who runs the page was told, and the number of the document's change that was the last by then.
        title: Value,
        /// The address of the icon that it was told, or a hole.
        icon: Value,
        /// How many tasks and scripts of the parser began, and in workers how many began, ended or stood still: the page is asked for its next task
        /// between any two of these.
        begun: u64,
                        titled_at: u32,
        /// 1 where another document is about to take its place: see `Pages::hides`.
        leaving: u32,
        /// The text a script writes, while the driver that asked for it looks, or a hole.
        written: Value,
        /// Beside workers: how much work the page itself did, how much it had done as its task began, and at how much the agent whose turn it is
        /// lets another have one. See `workers`.
        work: f64,
        began_at: f64,
        until: f64,
        /// 1 once who runs the page was told of the turn that is about to begin.
        turned: u32,
        /// 1 while a task runs or its end was not looked at, which began at this time of the page's clock.
        is_timed: u32,
        since: f64,
    }
}

/// What the machine at the bottom of the stack is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u16)]
enum Runs {
    /// A task, and the jobs behind it.
    Task = 0,
    Jobs,
    /// A script that the parser met, whose jobs are its own work.
    Script,
    /// The constructor of a custom element that the parser met.
    Custom,
    /// A task of `javascript::evaluate`, which gives the text of the next document or undefined.
    Address,
    /// `unload::hide`.
    Hides,
    /// The jobs behind the latter.
    Left,
}

/// Where a parser of either language stands.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Behind {
    Html(Place),
    Xml(renderer_xml::Place),
}

/// HTML §13.2.7 The end, its steps.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u32)]
enum Phase {
    /// The parser has more to read.
    Parses = 0,
    /// The scripts for the end run.
    Deferred,
    /// DOMContentLoaded is queued, and the load event waits for what delays it.
    Loads,
    /// What its styles name was asked for, which delays it too.
    Shows,
    /// The load event is queued, or the document was stopped.
    Done = stopping::DONE,
}

/// What a document did that had its turn.
#[derive(Clone, PartialEq, Debug)]
enum Went {
    /// It goes on, or something stands on the stack.
    On,
    /// The page rests.
    Rest(Rest),
    /// The parser has read what it has.
    Input,
    /// There is nothing to do for it but its tasks.
    Waits,
}

/// A store of what pages name, with the interfaces of the web.
pub fn store() -> Store {
    Store::with(renderer_web::tables(false))
}

/// The same for pages of our own, which have `unknown`: see `renderer_web::tables`.
pub fn asked_store() -> Store {
    Store::with(renderer_web::tables(true))
}

/// The records of this crate.
pub const KINDS: &[Kind] = &[Kind::of::<Page>()];

/// Those of all that a page is made of.
const ALL_KINDS: [&[Kind]; 6] = [
    renderer_js::KINDS,
    renderer_dom::KINDS,
    renderer_html::KINDS,
    renderer_xml::KINDS,
    renderer_web::KINDS,
    KINDS,
];
const _: () = Kind::are_apart(&ALL_KINDS);

/// A heap for pages, of so many bytes at most.
pub fn heap(ceiling: usize) -> Arc<Heap> {
    Heap::new(&ALL_KINDS.concat(), ceiling)
}

/// A field that a person fills, by its place and its selector: how, and the name of the source that says with what.
pub struct FilledField {
    pub place: Vec<u32>,
    pub selector: String,
    pub how: Entered,
    pub source: Name,
    pub offers: Option<Offers>,
}

/// Fields of a page that a person fills together: see [`Pages::takes_entries`]. Each element has its place and its selector.
pub struct Entries {
    /// What the first field is, as [`person::kind`] has it.
    pub kind: Name,
    pub fields: Vec<FilledField>,
    /// Each with its kind.
    pub buttons: Vec<(Vec<u32>, String, Name)>,
}

/// Why a page rests.
#[derive(Clone, Debug, PartialEq)]
pub enum Rest {
    /// A script rests, for a reason of its own that ends no script.
    Script(interpret::Rest),
    /// The parser's work is done, or the world is to be traced before its next step.
    Quantum,
    Full,
    /// The page wants what stands at the address: who runs it gives [`Pages::answer`] now or later.
    Ask(Asked),
    /// There is nothing to do before a request is answered, or before so many milliseconds pass on the page's clock, if it has a
    /// task for that time. They pass when the page goes on without an answer. The text of its own document counts among the requests until
    /// it had all of it: see [`Pages::feed`].
    Waits {
        requests: u32,
        time: Option<f64>,
    },
    /// A script gives a parser this text, for a driver that asked with [`Pages::asks_writes`]: `document.write()` that of the
    /// page, and any other member one of a fragment, whose scripts do not run by that. The parser stands where the text goes, and
    /// gets it when the page goes on.
    Write {
        by: Gives,
        parser: Reads,
        text: Value,
    },
    /// A script or a click takes the page to another document. It goes on until who runs it ends it, and hears nothing of what came
    /// of that.
    Leaves(Leaves),
    /// A script or a click takes the page to an address that holds something unknown, for a driver that asked with
    /// [`Pages::asks_writes`]: the text as the page gave it, before it is parsed, and the member that did: `location` for that and
    /// what a Location has, whose setters of a part give the whole address, and `href` for a link.
    Goes {
        member: Name,
        text: Value,
    },
    /// The end of [`Pages::hides`].
    Left,
    /// The page called `alert` with this text, as the program of an attack does.
    Fired(Value),
    /// How the person does what [`Pages::click`] asked for, or none where nobody can click that element: it is clicked all the same.
    Acts(Option<By>),
    /// The function that was called in the place of another returned, and who called it is to go on with that: [`Pages::call_in_place`].
    Gave,
    /// It calls this value, which stands in the scopes around a function that nobody made: `Pages::is_whose` says which function that is.
    Whose(Value),
    /// The page came to something that is not built, and goes on without it.
    Missed(&'static str),
    /// An agent of the page has had its turn while another does nothing ([`Pages::is_idle`]), which may have what comes until this moment of its
    /// clock: an answer, or something that a person does. The page goes on in any case.
    Turn(f64),
    /// HTML §8.1.7.3 Processing model, "update the rendering": a frame is over, for a driver that asked with [`Pages::frame`].
    Frame,
    /// No task runs, for a driver that asked with [`Pages::between`].
    Between,
    Done,
}

/// A request of the page.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Asked {
    pub id: u32,
    pub purpose: Use,
    /// Its record, whose texts say what of them is unknown.
    pub request: Ref<Request>,
}

/// Where a page goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Leaves {
    /// To what this request brings ([`Pages::sent`], [`Pages::parts`]), as [`Pages::aim`] says.
    To(Asked),
    /// The document of this number, as [`Sent::document`] has it, to its own address once more.
    Reload(u32),
    /// The same to the entry of the session history that is so many on, and of another document.
    Go(u32, i32),
}

/// What came of a request.
#[derive(Clone, Debug, PartialEq)]
pub enum Answer {
    /// What came over the network, whatever its status.
    Reply(Reply),
    Image(ImageFile),
    /// A file of sound or video that has a picture of so many pixels and so many seconds, or one that is none.
    Media(Option<Facts>),
    /// What came of what the page does to its caches.
    Kept(caches::Done),
    /// The same of its service workers.
    Served(service_workers::Done),
    /// The same of its databases.
    Databases(databases::Done),
    /// The same of its locks.
    Locks(locks::Done),
    /// So much its storage key keeps.
    Weighs(Weighs),
    /// The document of a frame is in another renderer, or one there is loaded.
    Elsewhere,
    /// Nothing, or not what was asked for.
    Failed,
    /// Nothing, since an address behind a redirect did not match these of [`Sent::guards`].
    Forbidden(Vec<u32>),
}

/// What a thread needs to run pages, nothing of any one of them.
pub struct Pages<'s> {
    pub store: &'s Store,
    pub interpreter: Interpreter<'s>,
    /// Whether a page rests at each write, and at each navigation to an address that holds something unknown.
    pub asks_writes: bool,
    /// Whether the text of an exception that nobody caught or canceled is printed.
    pub prints_errors: bool,
    /// Whether what a page does is noted for [`Pages::happened`].
    pub notes: bool,
    /// Whether a person has the page before them: what it asks them in a dialog waits for [`Pages::answers_dialog`].
    pub has_person: bool,
    /// Whether a document that a window goes to which a script of the page opened is asked for with [`Rest::Ask`] and comes there as that of a frame does. Else
    /// who runs the page has the window, and is told with [`Rest::Leaves`].
    pub has_tabs: bool,
    /// The codecs whose sound and pictures it is shown: what its elements and its questions go by.
    pub decodes: &'static [Family],
    /// Whether the page rests behind each frame of its documents, with [`Rest::Frame`].
    pub frame: bool,
    /// Has the page rest once as soon as none of its tasks runs and at least so many began, with [`Rest::Between`].
    pub between: Option<u32>,
    /// The names by which a script opens and closes the document: see `reopen`.
    names: [Name; 2],
    /// How much time has gone by outside, in milliseconds since 1970, for a page that a person has before them: no clock of its agents is
    /// ahead of it while one of them has something to do. None: see `workers`.
    pub now: Option<f64>,
    /// Has the page of a person rest once with [`Rest::Waits`], as soon as none of its tasks runs, for what came from outside, whatever is due:
    /// a page that always has something due hears of it all the same.
    pub heeds: bool,
    /// Until when the clock of the agent may pass that takes up its next task.
    limit: f64,
}

/// What the clock of a page shows first, in milliseconds since 1970: the 24th of December 2026.
///
/// Residual: it is to be the time of the visit, which who runs the page knows and a path keeps. The message that begins a document
/// brings it; until then `Pages::interpreter` can be given another, and every page is loaded on one day.
const START: f64 = 1_798_070_400_000.0;

/// The names of the sources that the message of this number is and the origin of who posts it.
pub fn message(number: u32) -> [String; 2] {
    [
        format!("message {number}"),
        format!("message {number} origin"),
    ]
}

impl<'s> Pages<'s> {
    pub fn new(store: &'s Store) -> Pages<'s> {
        let mut interpreter = Interpreter::new(store);
        interpreter.start = START;
        interpreter.later = Some(tasks::later);
        Pages {
            store,
            interpreter,
            asks_writes: false,
            prints_errors: false,
            notes: false,
            has_person: false,
            has_tabs: false,
            decodes: DECODED,
            frame: false,
            between: None,
            now: None,
            heeds: false,
            limit: f64::NEG_INFINITY,
            names: [reopen::OPENS, reopen::CLOSES].map(|name| store.name(name)),
        }
    }

    /// Gives the pages what their texts are measured with. Without it nothing in them has a size, and each says so.
    /// Has the images of `data:` and `blob:` addresses read so.
    pub fn reads_images_with(&mut self, reads: Box<ReadsImage>) {
        thread(&mut self.interpreter).images = Some(reads);
    }

    /// `member::lets_go` in this world.
    #[cfg(debug_assertions)]
    pub fn lets_go(&mut self, world: &mut World) {
        renderer_web::member::lets_go(&mut self.interpreter, &mut world.mem);
    }

    pub fn measures_with(&mut self, faces: Box<dyn Faces + Send>) {
        thread(&mut self.interpreter).faces = Some(faces);
    }

    /// Opens a page in an empty world.
    pub fn open(&mut self, world: &mut World, visit: &Visit<'_>) {
        let path = self.interpreter.path(&mut world.mem);
        renderer_web::open(&mut self.interpreter, &mut world.mem, visit);
        let top = frames::top(&self.interpreter, &world.mem);
        loading::begin(&mut self.interpreter, &mut world.mem, top);
        self.stands(world, path, top);
        if let Some(stands) = &visit.stands {
            shared_worker::stands(&mut self.interpreter, &mut world.mem, stands);
        }
        if let Some(runs) = visit.runs {
            service_workers::scope::stands(&mut self.interpreter, &mut world.mem, runs);
        }
    }

    /// Whether the document in this window has yet to hear that it goes, before the next one comes with [`Pages::joins`].
    pub fn is_retiring(&self, world: &World, window: u32) -> bool {
        let frame = others::find(&self.interpreter, &world.mem, window);
        frame.is_some_and(|frame| frames::is_retiring(&world.mem, frame))
    }

    /// Whether the page had a window of this number by now, or it is one that who runs the page gave the number.
    pub fn has_window(&self, world: &World, window: u32) -> bool {
        others::had(&self.interpreter, &world.mem, window)
    }

    /// See [`others::has_others`].
    pub fn has_others(&self, world: &World) -> bool {
        others::has_others(&self.interpreter, &world.mem)
    }

    /// See [`others::listens`].
    pub fn listens_to_others(&mut self, world: &mut World) -> bool {
        self.at_top(world, others::listens)
    }

    /// See [`others::posted_first`].
    pub fn posted_first(&self, world: &World, count: u32) -> Option<u32> {
        others::posted_first(&self.interpreter, &world.mem, count)
    }

    /// What tells the messages that the page posted behind so many, one after the other: see [`others::posted_first`].
    pub fn posted_behind(&self, world: &World, count: u32) -> Vec<u32> {
        let all = others::posting(&self.interpreter, &world.mem);
        let all = &world.mem.get(all).posted;
        let all = all.iter(&world.mem).skip(count as usize);
        all.map(|of| of.as_number().expect("a digest") as u32)
            .collect()
    }

    /// What the path that runs posted since this was asked last and that is not the visit's.
    pub fn takes_said(&mut self) -> Vec<Said> {
        std::mem::take(&mut thread(&mut self.interpreter).said)
    }

    /// See [`talk::all`].
    pub fn talks(&self, world: &World) -> Vec<Talk> {
        talk::all(&self.interpreter, &world.mem)
    }

    /// See [`talk::arrives`].
    pub fn hears_said(
        &mut self,
        world: &mut World,
        of: ([u32; 2], Event),
        given: (&str, &[u8], &str),
    ) -> bool {
        let is_there = self.at_top(world, |interpreter, mem| {
            talk::arrives(interpreter, mem, of, given)
        });
        self.waits_again(world);
        is_there
    }

    /// Another document of the page's origin comes into the window of the number `window`, whose container is in another renderer. `number`: see
    /// [`Sent::document`]. Its text comes as that of the first, with [`Pages::feed`], and a picture is there at once. Nothing where that window is
    /// gone.
    pub fn joins(&mut self, world: &mut World, [window, number]: [u32; 2], visit: &Visit<'_>) {
        self.at_top(world, |interpreter, mem| {
            if let Some(frame) = others::find(interpreter, mem, window) {
                visit::joins(interpreter, mem, (frame, number), visit);
            }
        });
        if loading::Comes::of(visit.kind) == Some(loading::Comes::Picture) {
            self.feed_all(world, number, visit, "");
        }
        self.waits_again(world);
    }

    /// The document that a javascript: address came to takes the place of the one of this frame, whose container is not here.
    fn renew(&mut self, world: &mut World, frame: Ref<Frame>, text: Value) {
        let path = Self::path(world);
        let is_alone = frames::roots(&self.interpreter, &world.mem) == [frame];
        javascript::renew(&mut self.interpreter, &mut world.mem, is_alone);
        if is_alone {
            self.stands(world, path, frame);
        }
        for text in [TextPiece::Text(text), TextPiece::End(Sizes::default())] {
            self.feeds(world, frame, text);
        }
        let restore = web(self.store).restore;
        self.begin(world, Runs::Jobs, restore, &operands([]));
    }

    /// The document of this number, 0 for the first and another for one of [`Pages::joins`], gets the next piece of its text, which is a parser's
    /// or, of a type that is no markup, what the browser puts into its own; or it had the last. A page whose parsers have read what
    /// there is rests with [`Rest::Waits`] until then. What comes behind a script's `document.open()`, or for a document that is gone, is nobody's.
    pub fn feed(&mut self, world: &mut World, number: u32, text: TextPiece<Value>) {
        self.interpreter.stand(&world.mem, Self::own_path(world));
        let mut all = frames::roots(&self.interpreter, &world.mem).into_iter();
        let frame = all.find(|frame| world.mem.get(*frame).shown == number);
        if let Some(frame) = frame {
            self.feeds(world, frame, text);
        }
        self.waits_again(world);
    }

    fn feeds(&mut self, world: &mut World, frame: Ref<Frame>, text: TextPiece<Value>) {
        let realm = world.mem.get(frame).realm;
        self.at(world, realm, |interpreter, mem| {
            let is_stopped = mem.get(frame).phase == stopping::DONE;
            if is_stopped || mem.get(tasks::of(interpreter, mem)).opened != Opened::No as u16 {
                return;
            }
            match text {
                TextPiece::Text(text) => loading::feed(interpreter, mem, frame, text),
                TextPiece::End(sizes) => {
                    loading::is_whole(interpreter, mem, sizes);
                    loading::close(interpreter, mem, frame);
                }
            }
        });
    }

    /// The same of all that the visit opened: its text, or its file where it is a picture.
    pub fn feed_visit(&mut self, world: &mut World, visit: &Visit<'_>, markup: &str) {
        self.feed_all(world, 0, visit, markup);
    }

    fn feed_all(&mut self, world: &mut World, number: u32, visit: &Visit<'_>, markup: &str) {
        let whole = if loading::Comes::of(visit.kind) == Some(loading::Comes::Picture) {
            let reply = Reply {
                body: visit.file[..].into(),
                ..Reply::default()
            };
            body::reply(&self.interpreter, &mut world.mem, &reply)
        } else {
            Value::name(self.store.name(markup).0)
        };
        self.feed(world, number, TextPiece::Text(whole));
        self.feed(world, number, TextPiece::End(visit.sizes));
    }

    /// The world is that of the page with the document of this frame.
    fn stands(&mut self, world: &mut World, path: Ref<Path>, top: Ref<Frame>) {
        let realm = world.mem.get(top).realm;
        let (page, new) = world.mem.make::<Page>(0);
        (new.path, new.realm) = (path, realm);
        (new.top, new.here, new.into) = (top, top, top);
        new.title = Value::name(Name::EMPTY.0);
        new.icon = Value::HOLE;
        world.set_anchor(page);
    }

    /// The first of the page's documents, or the last that there was.
    pub(crate) fn realm(world: &World) -> Ref<Realm> {
        let page = world.mem.get(world.anchor::<Page>());
        frames::realm_here(&world.mem, page.top).unwrap_or(page.realm)
    }

    pub(crate) fn document(world: &World) -> Ref<Node> {
        let window = window::of_realm(&world.mem, Self::realm(world));
        world.mem.get(window).document
    }

    /// Does this in the window of the page's own document, whichever one the page rests in.
    fn at_top<R>(
        &mut self,
        world: &mut World,
        run: impl FnOnce(&mut Interpreter<'s>, &mut Mem) -> R,
    ) -> R {
        let realm = Self::realm(world);
        self.at(world, realm, run)
    }

    fn at<R>(
        &mut self,
        world: &mut World,
        realm: Ref<Realm>,
        run: impl FnOnce(&mut Interpreter<'s>, &mut Mem) -> R,
    ) -> R {
        self.interpreter.stand(&world.mem, Self::own_path(world));
        let home = self.interpreter.realm;
        self.interpreter.enter_realm(&mut world.mem, realm);
        let result = run(&mut self.interpreter, &mut world.mem);
        self.interpreter.enter_realm(&mut world.mem, home);
        result
    }

    /// Whether this world can be parked as it rests. While a layout is at work it goes on until that ends: a park has no boxes in it, and one
    /// at each rest would have them begun for ever.
    pub fn may_park(world: &World) -> bool {
        !sheets::is_between(&world.mem)
    }

    /// What a park of this world is to have beside it: the styles that it was in, which its records do not say.
    pub fn beside(&mut self, world: &mut World) -> Beside {
        debug_assert!(
            Self::may_park(world),
            "a park waits for the end of the layout that has begun"
        );
        self.interpreter.stand(&world.mem, Self::path(world));
        sheets::beside(&mut self.interpreter, &mut world.mem)
    }

    /// The world of a park runs from here on, and what was beside it is there again.
    pub fn back(&mut self, world: &mut World, beside: &Beside) {
        self.interpreter.stand(&world.mem, Self::path(world));
        sheets::back(&mut self.interpreter, &mut world.mem, beside);
    }

    /// What the page's own agent runs next is of this frame. It is not given back: what only looks into a document or does something there for
    /// a moment goes by `at` or `frames::inside`.
    fn enter(&mut self, world: &mut World, frame: Ref<Frame>) {
        debug_assert!(
            self.interpreter.path == Self::own_path(world),
            "a worker's agent enters a document of its page"
        );
        let realm = world.mem.get(frame).realm;
        world.mem.edit(world.anchor::<Page>()).here = frame;
        self.interpreter.enter_realm(&mut world.mem, realm);
    }

    /// The frame whose parser goes on: that which a script writes into, or else the one whose turn it is.
    fn frame(world: &World) -> Ref<Frame> {
        let page = world.mem.get(world.anchor::<Page>());
        if world.stack.size() > 0 {
            page.into
        } else {
            page.here
        }
    }

    /// The same where the host's function on top of the stack is of a document's `write()` or `open()`.
    fn written_into(&mut self, world: &mut World) -> Ref<Frame> {
        let frame = frames::current(&self.interpreter, &world.mem);
        world.mem.edit(world.anchor::<Page>()).into = frame;
        frame
    }

    /// Lets so many milliseconds pass on the page's clock.
    pub fn pass(&mut self, world: &mut World, time: f64) {
        let path = Self::path(world);
        world.mem.edit(path).time += time;
    }

    /// Has a page that rests with [`Rest::Waits`] or [`Rest::Turn`] rest there once more when it goes on, instead of letting time pass.
    pub fn waits_again(&self, world: &mut World) {
        let page = world.anchor::<Page>();
        let page = world.mem.edit(page);
        (page.waited, page.turned) = (0, 0);
    }

    /// What the page asks for, as who sends it reads it.
    pub fn sent(&self, world: &World, asked: Asked) -> Sent {
        Sent::of(&self.interpreter, &world.mem, asked.request)
    }

    /// What a navigation says beside its request.
    pub fn aim(&self, world: &World, asked: Asked) -> Aim {
        Aim::of(self.store, &world.mem, asked.request)
    }

    /// What the page did since this was asked last, in its order: asked behind each run of a world with [`Pages::notes`], since it is
    /// kept outside of worlds.
    pub fn happened(&mut self, world: &mut World) -> Vec<Noted> {
        let mut all = std::mem::take(&mut thread(&mut self.interpreter).happened);
        // A title and an icon are those of the page's own document.
        let own = |what| Noted { document: 0, what };
        let (page, document) = (world.anchor::<Page>(), Self::document(world));
        let of = world.mem.get(page);
        let (before, icon) = (of.title, of.icon);
        let changes = Changes::count(&world.mem, document);
        let is_other = of.titled_at != changes;
        let is_new = || Self::is_head_new(&world.mem, document, of.titled_at);
        let looks = self.notes && (icon == Value::HOLE || is_other && is_new());
        let icon_of = |interpreter: &mut Interpreter<'s>, mem: &mut Mem| {
            // While the document is parsed its icons come one by one.
            tasks::is_parsed(interpreter, mem).then(|| links::icon(interpreter, mem, document))
        };
        if looks && let Some(now) = self.at_top(world, icon_of) {
            let told = (icon != Value::HOLE).then(|| text::whole(self.store, &world.mem, icon));
            if told.is_none_or(|told| told.to_string() != now) {
                world.mem.edit(page).icon = Value::name(self.store.name(&now).0);
                all.push(own(Happened::Icon(now)));
            }
        }
        if self.notes && is_other {
            world.mem.edit(page).titled_at = changes;
            let now = document::title_of(self.store, &mut world.mem, document);
            let [is, was] = [now, before].map(|v| text::whole(self.store, &world.mem, v));
            if is != was {
                world.mem.edit(page).title = now;
                all.push(own(Happened::Title(is.to_string())));
            }
        }
        all
    }

    /// Whether the head of the document, or what stands in it, may be another since that change.
    fn is_head_new(mem: &Mem, document: Ref<Node>, seen: u32) -> bool {
        let head = document::head(mem, document);
        let above = |r: &Ref<Node>| mem.get(*r).parent().some();
        let is_its = |r: Ref<Node>| {
            let is_top = r == document || above(&r) == Some(document);
            is_top || std::iter::successors(Some(r), above).any(|r| r == head)
        };
        let changed = Changes::since(mem, document, seen);
        changed.into_iter().any(is_its)
    }

    /// The types of the events that the page listens for since this was asked last, on whatever path.
    pub fn listens(&mut self) -> Vec<Name> {
        std::mem::take(&mut thread(&mut self.interpreter).listens)
    }

    /// Tells the page what changed outside of it.
    pub fn changed(&mut self, world: &mut World, what: &Changed<'_>) {
        self.at_top(world, |interpreter, mem| {
            visit::changed(interpreter, mem, what)
        });
        self.waits_again(world);
    }

    /// The person has answered the dialog of this number, by OK or not, with this in the field of a prompt. One that no script waits for any
    /// more is over.
    pub fn answers_dialog(&mut self, world: &mut World, number: u32, is_ok: bool, text: &str) {
        let page = world.anchor::<Page>();
        if let Some(dialog) = world.mem.get(page).dialog.some() {
            simple_dialog::answers(self.store, &mut world.mem, dialog, (number, is_ok, text));
        }
    }

    /// Another document takes its place: it hears that it is no longer seen, and then rests with [`Rest::Left`] for good.
    pub fn hides(&self, world: &mut World) {
        let page = world.anchor::<Page>();
        world.mem.edit(page).leaving = 1;
        self.waits_again(world);
    }

    /// A page of another origin posts a message to this one: that of the number `number`, whose data and whose sender's origin are the
    /// sources of these names (`message`). `origin`: one that it may have.
    pub fn post(&mut self, world: &mut World, number: u32, origin: &str) {
        let [data, from] = message(number);
        let given = [&data[..], &from, origin].map(|text| Value::name(self.store.name(text).0));
        let machine = web(self.store).message;
        self.at_top(world, |interpreter, mem| {
            tasks::queue(interpreter, mem, machine, given)
        });
        self.waits_again(world);
    }

    /// What the service worker that the page is there for has a listener for, of what a path has it hear by itself.
    pub fn serves(&mut self, world: &mut World) -> Vec<Made> {
        self.at_top(world, made::heard)
    }

    /// The worker hears one of these: that of this number, whose sources have the names of `made::sources`.
    pub fn makes(&mut self, world: &mut World, of: Made, number: u32) {
        self.at_top(world, |interpreter, mem| {
            made::makes(interpreter, mem, of, number)
        });
        self.waits_again(world);
    }

    /// Whether the page listens for messages of others, and one of them may have its window.
    pub fn hears_messages(&mut self, world: &mut World) -> bool {
        let kind = self.store.name("message");
        self.at_top(world, |interpreter, mem| {
            let own = frames::current(interpreter, mem);
            if frames::is_alone(mem, own) {
                return false;
            }
            let global = interpreter.intrinsic(mem, Intrinsic::Global);
            target::has(interpreter, mem, global, kind)
        })
    }

    /// The page, of which no script ran yet, is one that opens now: with other draws, and with these cookies. What `document.cookie` reads
    /// there. `Interpreter::skew` says when that is.
    pub fn begins_anew(&mut self, world: &mut World, seed: u64, cookies: &[&str]) -> String {
        let path = Pages::path(world);
        let of = world.mem.edit(path);
        (of.draws, of.secret) = (seed, [seed; 4]);
        self.at_top(world, |interpreter, mem| {
            cookie::anew(interpreter, mem, cookies)
        })
    }

    /// How many tasks and scripts of the parser began, all documents together, and how often one of a worker began or came to a stop.
    pub fn begun(&self, world: &World) -> u32 {
        world.mem.get(world.anchor::<Page>()).begun as u32
    }

    /// Whether the person sees something of the page's own document: HTML §8.1.7.3 has no rendering of one that is render-blocked.
    pub fn is_shown(&mut self, world: &mut World) -> bool {
        self.at_top(world, |interpreter, mem| {
            !tasks::is_render_blocked(interpreter, mem)
        })
    }

    /// Whether a frame is to come that shows what the person did last.
    pub fn is_awaited(&mut self, world: &mut World) -> bool {
        self.at_top(world, |interpreter, mem| {
            let all = frames::all(interpreter, mem).into_iter();
            let all = all.chain(frames::roots(interpreter, mem));
            let all = all.filter(|frame| !mem.get(*frame).realm.is_none());
            let all = Vec::from_iter(all);
            let is_its = |frame| {
                frames::inside(interpreter, mem, frame, |own, mem| {
                    pace::is_to_come(own, mem)
                })
            };
            all.into_iter().any(is_its)
        })
    }

    /// Whether the page's own document is there with all that it was loaded with.
    pub fn is_loaded(&self, world: &World) -> bool {
        let top = world.mem.get(world.anchor::<Page>()).top;
        world.mem.get(top).phase == Phase::Done as u32
    }

    /// Each window with a document of this renderer: its number, which is the first part of the place of what stands in it, and its realm.
    fn windows(&mut self, world: &mut World) -> Vec<(Ref<Frame>, u32, Ref<Realm>)> {
        let all = self.at_top(world, |interpreter, mem| {
            let own = frames::current(interpreter, mem);
            frames::shown_here(interpreter, mem, own)
        });
        let mem = &world.mem;
        let of = |frame| {
            let realm = frames::realm_here(mem, frame)?;
            Some((frame, mem.get(frame).number, realm))
        };
        all.into_iter().filter_map(of).collect()
    }

    /// The element at this place, and the realm of its document.
    fn at_place(&mut self, world: &mut World, place: &[u32]) -> Option<(Ref<Node>, Ref<Realm>)> {
        let (number, place) = place.split_first()?;
        let mut all = self.windows(world).into_iter();
        let (_, _, realm) = all.find(|of| of.1 == *number)?;
        let document = world.mem.get(window::of_realm(&world.mem, realm)).document;
        Some((person::at_place(&world.mem, document, place)?, realm))
    }

    /// Where an element stands: its place, and a selector for it. One in a frame has the selector of that before its own, and one in another window that word.
    fn placed(
        &self,
        world: &World,
        (frame, number): (Ref<Frame>, u32),
        r: Ref<Node>,
    ) -> (Vec<u32>, String) {
        let mem = &world.mem;
        let mut place = vec![number];
        place.extend(person::place(mem, r));
        let mut selectors = vec![person::selector(self.store, mem, r)];
        let mut at = frame;
        while let Some(element) = mem.get(at).element.some() {
            selectors.push(person::selector(self.store, mem, element));
            at = frames::above(mem, at).expect("a frame that is alive has a window around it");
        }
        if at != mem.get(world.anchor::<Page>()).top {
            selectors.push("window".to_owned());
        }
        selectors.reverse();
        (place, selectors.join(" >>> "))
    }

    /// The elements that a click of the person does something at: where each stands, a selector for it, and its kind.
    pub fn takes_clicks(&mut self, world: &mut World) -> Vec<(Vec<u32>, String, Name)> {
        let mut all = Vec::new();
        for (frame, number, realm) in self.windows(world) {
            let found = self.at(world, realm, person::takes_clicks);
            all.extend(found.into_iter().map(|r| {
                let (place, selector) = self.placed(world, (frame, number), r);
                (place, selector, person::kind(self.store, &world.mem, r))
            }));
        }
        all
    }

    /// The person clicks the element there, as [`Rest::Acts`] says once it is laid out. Whether one stands there.
    pub fn click(&mut self, world: &mut World, place: &[u32]) -> bool {
        let Some((r, realm)) = self.at_place(world, place) else {
            return false;
        };
        let machine = web(self.store).clicked;
        self.at(world, realm, |interpreter, mem| {
            tasks::queue_of_person(interpreter, mem, machine, [Value::object(r)])
        });
        world.mem.edit(world.anchor::<Page>()).acted = 1;
        self.waits_again(world);
        true
    }

    /// The fields that stand together and lack something a person gives, each with the name of the source that is, and the buttons that send
    /// them.
    pub fn takes_entries(&mut self, world: &mut World) -> Vec<Entries> {
        let mut numbers = HashMap::new();
        let mut groups = Vec::new();
        for (frame, number, realm) in self.windows(world) {
            let found = self.at(world, realm, |interpreter, mem| {
                filling::groups(interpreter, mem, &mut numbers)
            });
            groups.extend(found.into_iter().map(|group| ((frame, number), group)));
        }
        let of = |(at, group): (_, filling::Group)| Entries {
            kind: person::kind(self.store, &world.mem, group.fields[0].at),
            fields: { group.fields }
                .into_iter()
                .map(|field| {
                    let (place, selector) = self.placed(world, at, field.at);
                    FilledField {
                        place,
                        selector,
                        how: field.sort,
                        source: field.source,
                        offers: field.offers,
                    }
                })
                .collect(),
            buttons: { group.buttons }
                .into_iter()
                .map(|r| {
                    let (place, selector) = self.placed(world, at, r);
                    (place, selector, person::kind(self.store, &world.mem, r))
                })
                .collect(),
        };
        groups.into_iter().map(of).collect()
    }

    /// The person fills the fields there, each with what the source of this name says, and clicks the button there, as `click` does, or presses
    /// Enter. Whether they all stand there.
    pub fn fill<'a>(
        &mut self,
        world: &mut World,
        fields: impl Iterator<Item = (&'a [u32], Name)>,
        button: Option<&[u32]>,
    ) -> bool {
        let mut realm = Self::realm(world);
        let mut at = |place: &[u32]| {
            let (r, of) = self.at_place(world, place)?;
            // They stand together, so in one document.
            realm = of;
            Some(r)
        };
        let fields = fields.map(|(place, source)| Some((at(place)?, source)));
        let Some(fields) = fields.collect::<Option<Vec<_>>>() else {
            return false;
        };
        let button = match button.map(at) {
            Some(None) => return false,
            Some(Some(r)) => Value::object(r),
            None => Value::HOLE,
        };
        let machine = web(self.store).fills;
        self.at(world, realm, |interpreter, mem| {
            let fields = filling::given(mem, &fields);
            tasks::queue_of_person(interpreter, mem, machine, [fields, button])
        });
        world.mem.edit(world.anchor::<Page>()).acted = 1;
        self.waits_again(world);
        true
    }

    /// Calls a function of the page, of whose arguments, so many as it takes, the source of this name says what they are:
    /// `renderer_web::uncalled`. What the page was about to do waits until [`Pages::takes_aside`].
    ///
    /// `inside`: the code of a function that nobody made, which is called in the place of this one of the same text.
    pub fn call(&mut self, world: &mut World, of: &Closure, source: Name, inside: Option<u32>) {
        let this = inside.map_or(of.this, |code| Value::int(code as i32));
        let called = Closure {
            code: inside.unwrap_or(of.code),
            ..of.clone()
        };
        let machine = web(self.store).calls;
        let given = [
            Value::object(of.function),
            this,
            Value::name(source.0),
            Value::int(called.takes(self.store)),
        ];
        self.at_top(world, |interpreter, mem| {
            tasks::sets_aside(interpreter, mem);
            tasks::queue(interpreter, mem, machine, given)
        });
        self.waits_again(world);
    }

    /// The answer to `Rest::Whose`.
    pub fn is_whose(&mut self, world: &mut World, of: Option<&Closure>) {
        let of = of.map_or(Value::UNDEFINED, |of| {
            let own = List::default().extend(&mut world.mem, [Value::object(of.function), of.this]);
            Row::value(Row::of(&mut world.mem, own))
        });
        machine::answer(&mut world.stack, of);
    }

    /// The call that the page is about to do, where it rests because the code of the function is not made or was to be met.
    pub fn met(&self, world: &World) -> Option<Met> {
        closures::met(self.store, &world.mem, &world.stack)
    }

    /// Calls the function in the place of the one that the page is about to call, where that is not to construct. Its arguments are those of
    /// that call where they are, or have, functions of the page; what is data, and what it takes beyond them, the source says as for
    /// [`Pages::call`]. Where the page took the function from an object, and this one is a member of another under the same name, that object
    /// has the other's members from here on, for who looks at the rest of them later.
    pub fn call_in_place(&mut self, world: &mut World, of: &Closure, source: Name) -> bool {
        let Some(met) = self.met(world) else {
            return false;
        };
        let machine = web(self.store).calls_in_place;
        self.at_top(world, |interpreter, mem| {
            tasks::sets_aside(interpreter, mem);
        });
        self.interpreter.stand(&world.mem, Self::path(world));
        let mem = &mut world.mem;
        let held = Held::of(self.store, mem, of.this, Value::object(of.function));
        let into = met.held.zip(held).filter(|(a, b)| a.name == b.name);
        let mut this = met.this;
        match into {
            Some((held, other)) => self.interpreter.becomes(mem, held.object, other.object),
            None if this.as_object().is_some() => this = of.this,
            None => {}
        }
        let takes = of.takes(self.store).max(0) as usize;
        let given = (0..takes.max(met.given.len())).map(|at| {
            let given = met.given.get(at).copied();
            given.filter(|v| does(mem, *v)).unwrap_or(Value::HOLE)
        });
        let given: Vec<Value> = given.collect();
        let row = List::default().extend(mem, given);
        let row = Row::value(Row::of(mem, row));
        let given = [Value::object(of.function), this, Value::name(source.0), row];
        let (mem, stack) = (&mut world.mem, &mut world.stack);
        self.interpreter.exchanges(mem, stack, machine, given);
        self.waits_again(world);
        true
    }

    /// The page goes on with what it was about to do before such a call.
    pub fn takes_aside(&mut self, world: &mut World) {
        self.at_top(world, |interpreter, mem| {
            tasks::takes_up(interpreter, mem);
        });
        self.waits_again(world);
    }

    /// Whether nothing of what such a call led to waits for its turn in the page's own window.
    pub fn is_behind_call(&mut self, world: &mut World) -> bool {
        self.at_top(world, |interpreter, mem| {
            tasks::place(interpreter, mem).is_none()
        })
    }

    /// Whether the function that was called so gave a promise that is not settled.
    pub fn owes_result(&mut self, world: &mut World) -> bool {
        self.at_top(world, |interpreter, mem| tasks::is_owed(interpreter, mem))
    }

    /// Whether the last such call threw, once nothing runs.
    pub fn has_thrown(&mut self, world: &mut World) -> bool {
        self.at_top(world, |interpreter, mem| {
            tasks::has_given(interpreter, mem).is_none()
        })
    }

    /// Whether a link of the page's own document leads to this address: see [`links::lead_to`].
    pub fn links_to(&self, world: &World, to: &url::Url) -> bool {
        links::lead_to(self.store, &world.mem, Self::document(world), to)
    }

    /// The texts of what the page asks for, which say where their units came from.
    pub fn parts(&self, world: &World, asked: Asked) -> Parts {
        Parts::of(&world.mem, asked.request)
    }

    /// Answers the request `id`, whose document, where it is one of a frame, is `number` from then on ([`Sent::document`]), any from 1 on that no
    /// other has. One that nobody waits for any more is left as it is.
    pub fn answer(&mut self, world: &mut World, id: u32, number: u32, answer: Answer) {
        self.answer_with(world, (id, number), answer, None);
    }

    /// `load`: what the page may know of how it came. None for one that no server was asked for.
    pub fn answer_with(
        &mut self,
        world: &mut World,
        (id, number): (u32, u32),
        answer: Answer,
        load: Option<&Load>,
    ) {
        let path = self.path_of(world, id);
        self.interpreter.stand(&world.mem, path);
        let mem = &mut world.mem;
        // A frame that stays where it is without a 204 of a server is no load of a page's: Chrome 159.
        let is_none = |load: &Load| {
            load.status == 0 && matches!(&answer, Answer::Reply(reply) if reply.status == 204)
        };
        let load = load.filter(|load| !is_none(load));
        let row = load.and_then(|load| load_timing::answers(&mut self.interpreter, mem, id, load));
        let sizes = load.map(|load| load.sizes).unwrap_or_default();
        let is_reply = matches!(answer, Answer::Reply(_));
        let goes_on = is_reply && request::goes_on_by_head(&self.interpreter, mem, id);
        if let Some(row) = row.filter(|_| !goes_on) {
            load_timing::is_over(&mut self.interpreter, mem, (id, row), sizes);
        }
        if let Answer::Reply(Reply { violates, .. }) | Answer::Forbidden(violates) = &answer {
            request::violated(&mut self.interpreter, mem, id, violates);
        }
        if matches!(&answer, Answer::Reply(reply) if reply.is_apart) {
            request::is_apart(&self.interpreter, mem, id);
        }
        let referrer = match &answer {
            Answer::Reply(reply) => reply.referrer.clone(),
            _ => None,
        };
        let answer = match answer {
            Answer::Reply(reply) => {
                let reply = body::reply(&self.interpreter, mem, &reply);
                mem.edit(body::of(reply)).load = row.unwrap_or(Ref::NONE);
                reply
            }
            Answer::Failed | Answer::Forbidden(_) => Value::NULL,
            Answer::Image(file) => {
                let now = mem.get(path).time;
                request::image(mem, &file, now)
            }
            Answer::Media(facts) => request::media(mem, facts),
            Answer::Elsewhere => Value::TRUE,
            Answer::Kept(done) => {
                request::kept(&mut self.interpreter, mem, id, &done);
                return Pages::has_news(world);
            }
            Answer::Databases(done) => {
                request::database_did(&mut self.interpreter, mem, id, &done);
                return Pages::has_news(world);
            }
            Answer::Locks(done) => {
                request::lock_did(&mut self.interpreter, mem, id, &done);
                return Pages::has_news(world);
            }
            Answer::Weighs(of) => {
                request::weighed(&mut self.interpreter, mem, id, of);
                return Pages::has_news(world);
            }
            Answer::Served(done) => {
                request::served(&mut self.interpreter, mem, id, &done);
                return Pages::has_news(world);
            }
        };
        request::numbered(&self.interpreter, mem, id, number, referrer.as_deref());
        request::answer(&mut self.interpreter, mem, id, answer);
        if let Some(row) = row.filter(|_| goes_on) {
            load_timing::is_over_later(&mut self.interpreter, mem, (id, row), sizes);
        }
        Pages::has_news(world);
    }

    /// Something came for the page, so it may have a task before the one that it waited for.
    fn has_news(world: &mut World) {
        let page = world.anchor::<Page>();
        world.mem.edit(page).waited = 0;
    }

    /// This comes of the request `id`, which has more than one answer. One that the page let go of hears nothing.
    pub fn hears(&mut self, world: &mut World, id: u32, comes: &Comes) {
        self.hears_with(world, (id, 0), comes, None);
    }

    /// `number` and `load`: as for [`Pages::answer_with`]. Its sizes are those of what has come.
    pub fn hears_with(
        &mut self,
        world: &mut World,
        (id, number): (u32, u32),
        comes: &Comes,
        load: Option<&Load>,
    ) {
        let path = self.path_of(world, id);
        self.interpreter.stand(&world.mem, path);
        let mem = &mut world.mem;
        match (comes, load) {
            (Comes::Head(_), Some(load)) => {
                request::numbered(&self.interpreter, mem, id, number, None);
                load_timing::heads(&mut self.interpreter, mem, id, load);
            }
            (Comes::Ends(_) | Comes::Forbidden(_), Some(load)) => {
                load_timing::ends_answer(&mut self.interpreter, mem, id, load);
            }
            _ => {}
        }
        request::hears(&mut self.interpreter, &mut world.mem, id, comes);
        Pages::has_news(world);
    }

    /// What the page said on a socket ([`Sent::says`]) was heard, and its bytes are kept no longer.
    pub fn was_said(world: &mut World, asked: Asked) {
        request::is_said(&mut world.mem, asked.request);
    }

    /// Where the parser of a [`Rest::Write`] would stand behind this text. Only for a fork that nothing goes on with: scripts in
    /// the text do not run.
    pub fn place_behind(&mut self, world: &mut World, parser: Reads, text: Value) -> Behind {
        let parser = match parser {
            Reads::Nothing => unreachable!("no parser reads the text"),
            Reads::Html(parser) => parser,
            Reads::Xml(parser) => {
                Xml::feed(&mut world.mem, parser, text);
                while !matches!(
                    Xml::parse(self.store, &mut world.mem, parser, &mut Work::new(1 << 20)),
                    renderer_xml::Rest::Input | renderer_xml::Rest::Done
                ) {}
                return Behind::Xml(Xml::place(self.store, &world.mem, parser));
            }
        };
        Self::put(world, parser, text);
        let html = markup::html(&mut self.interpreter);
        loop {
            match html.parse(self.store, &mut world.mem, parser, &mut Work::new(1 << 20)) {
                renderer_html::Rest::Input | renderer_html::Rest::Done => break,
                renderer_html::Rest::Script(_) => Parser::script_ran(&mut world.mem, parser),
                renderer_html::Rest::Custom => {
                    let held = Parser::held(&world.mem, parser);
                    html.insert_held(self.store, &mut world.mem, parser, held);
                }

                renderer_html::Rest::Quantum | renderer_html::Rest::Full => {}
            }
        }
        Behind::Html(Parser::place(&world.mem, parser))
    }

    /// What a script writes goes to its insertion point, which one that a script made has at the end of the input.
    fn put(world: &mut World, parser: Ref<Parser>, text: Value) {
        if Parser::has_insertion_point(&world.mem, parser) {
            Parser::write(&mut world.mem, parser, text);
        } else {
            Parser::feed(&mut world.mem, parser, text);
        }
    }

    /// That of the agent whose stack the world stands on: the page, or a worker of it.
    pub fn path(world: &World) -> Ref<Path> {
        match world.stack.agent() {
            0 => Self::own_path(world),
            agent => world.mem.get(Self::worker(world, agent)).path,
        }
    }

    fn own_path(world: &World) -> Ref<Path> {
        world.mem.get(world.anchor::<Page>()).path
    }

    pub fn parser(world: &World) -> Ref<Parser> {
        world
            .mem
            .get(world.mem.get(world.anchor::<Page>()).top)
            .parser
    }

    /// What a sandbox forbids the document whose script rests, or the owner of the worker.
    pub fn sandbox(&self, world: &World) -> Flags {
        frames::flags(&self.interpreter, &world.mem)
    }

    /// How many exceptions were reported that no listener canceled.
    pub fn thrown(world: &World) -> u32 {
        let window = window::of_realm(&world.mem, Self::realm(world));
        world.mem.get(window).thrown
    }

    /// What scripts threw that nothing caught and no listener canceled since this was asked last, on whatever path.
    pub fn threw(&mut self) -> Vec<String> {
        std::mem::take(&mut thread(&mut self.interpreter).threw)
    }

    /// How many elements the looks for the largest paint and for shifts of the layout came to so far, on whatever path.
    pub fn looked(&mut self) -> usize {
        thread(&mut self.interpreter).looks.came_to
    }

    /// The same of targets of IntersectionObservers that were looked at.
    pub fn crossed(&mut self) -> usize {
        thread(&mut self.interpreter).looks.targets
    }

    /// Goes on until the page rests.
    pub fn run(&mut self, world: &mut World, work: &mut Work) -> Rest {
        self.interpreter.stand(&world.mem, Self::path(world));
        let of = thread(&mut self.interpreter);
        (of.prints_errors, of.notes) = (self.prints_errors, self.notes);
        (of.has_person, of.decodes) = (self.has_person, self.decodes);
        of.has_tabs = self.has_tabs;
        self.interpreter.real = self.now.unwrap_or(f64::NEG_INFINITY);
        loop {
            if let Some(missed) = thread(&mut self.interpreter).missed.pop() {
                return Rest::Missed(missed);
            }
            if let Some(asked) = tasks::untold(&self.interpreter, &mut world.mem) {
                let of = world.mem.get(asked);
                let purpose = of.purpose();
                let asked = Asked {
                    id: of.id,
                    purpose,
                    request: asked,
                };
                return match purpose {
                    Use::Navigation => Rest::Leaves(Leaves::To(asked)),
                    _ => Rest::Ask(asked),
                };
            }
            if let Some((document, delta)) = tasks::left(&self.interpreter, &mut world.mem) {
                return Rest::Leaves(match delta {
                    0 => Leaves::Reload(document),
                    delta => Leaves::Go(document, delta),
                });
            }
            let is_page = world.stack.agent() == 0 && !self.has_workers(world);
            let rest = match is_page {
                true => {
                    let page = world.mem.get(world.anchor::<Page>());
                    self.limit = match page.waited {
                        0 => f64::NEG_INFINITY,
                        _ => f64::INFINITY,
                    };
                    self.goes_on(world, work)
                }
                false => self.turns(world, work),
            };
            if let Some(rest) = rest {
                if matches!(rest, Rest::Waits { .. }) {
                    let page = world.anchor::<Page>();
                    world.mem.edit(page).waited = 1;
                }
                return rest;
            }
        }
    }

    /// The page's own agent goes on, or says why it does not.
    fn goes_on(&mut self, world: &mut World, work: &mut Work) -> Option<Rest> {
        let page = world.anchor::<Page>();
        if let Some(dialog) = world.mem.get(page).dialog.some() {
            if !world.mem.get(dialog).is_answered() {
                return Some(Rest::Waits {
                    requests: self.open_requests(world),
                    time: None,
                });
            }
            world.mem.edit(page).dialog = Ref::NONE;
            machine::answer(&mut world.stack, Value::handle::<{ tag::STATE }, _>(dialog));
        }
        if let Some(pauses) = world.mem.get(page).pauses.some() {
            if world.mem.get(pauses).answer == Value::HOLE {
                return Some(Rest::Waits {
                    requests: self.open_requests(world),
                    time: None,
                });
            }
            world.mem.edit(page).pauses = Ref::NONE;
            machine::answer(&mut world.stack, Value::UNDEFINED);
        }
        if world.mem.get(page).written != Value::HOLE {
            let page = world.mem.edit(page);
            let (into, text) = (page.into, std::mem::take(&mut page.written));
            let of = world.mem.get(into);
            // A parser that waits for a script reads nothing before it ran: the text stands ready, and the writer goes on.
            let (parser, is_blocked) = (of.parser, !of.blocks.is_none());
            world.mem.edit(world.anchor::<Page>()).parses = u8::from(!is_blocked);
            Self::put(world, parser, text);
            if is_blocked {
                machine::answer(&mut world.stack, Value::UNDEFINED);
            }
        }
        if world.mem.get(page).parses != 0 {
            match self.parse(world, work) {
                Went::Rest(rest) => Some(rest),
                Went::On => None,
                went => unreachable!("a script waits for what the parser reads: {went:?}"),
            }
        } else if world.stack.size() > 0 {
            self.script(world, work)
        } else {
            self.next(world, work)
        }
    }

    fn begin(
        &mut self,
        world: &mut World,
        runs: Runs,
        machine: Machine,
        given: &machine::Operands,
    ) {
        renderer_web::animation::begins(&self.interpreter, &mut world.mem);
        let page = world.anchor::<Page>();
        let web = web(self.store);
        let running = match machine {
            machine if machine == web.execute => given[2],
            machine if machine == web.loaded => given[0],
            _ => Value::HOLE,
        };
        let running = match running {
            Value::HOLE | Value::NULL => Ref::NONE,
            running => request::request(running),
        };
        let of = world.mem.edit(page);
        (of.runs, of.waited, of.running) = (runs as u16, 0, running);
        of.begun += 1;
        let path = of.path;
        if of.is_timed == 0 {
            let now = world.mem.get(path).time;
            let of = world.mem.edit(page);
            (of.is_timed, of.since) = (1, now);
        }
        self.interpreter
            .begin(&mut world.mem, &mut world.stack, path, machine, given);
    }

    /// Ends what is on the stack, for who comes to what is not built and wants the page to go on with the next.
    pub fn abandon(&mut self, world: &mut World) {
        self.interpreter.stand(&world.mem, Self::path(world));
        while world.stack.size() > 0 {
            world.stack.pop(&world.mem);
        }
        if world.stack.agent() != 0 {
            return Self::abandons(world);
        }
        let page = world.anchor::<Page>();
        let of = world.mem.edit(page);
        let (here, into, running) = (of.here, of.into, of.running);
        (of.parses, of.running, of.pauses) = (0, Ref::NONE, Ref::NONE);
        of.dialog = Ref::NONE;
        self.enter(world, here);
        for frame in [here, into] {
            // A script whose turn is next keeps its insertion point.
            let reads = Reads::of(&world.mem, frame);
            let waits = !world.mem.get(frame).ended.is_none();
            while !waits && reads.has_insertion_point(&world.mem) {
                reads.script_ran(&mut world.mem);
            }
        }
        let parser = world.mem.get(here).parser;
        script::abandoned(&self.interpreter, &mut world.mem, running);
        custom_elements::abandoned(&self.interpreter, &mut world.mem);
        if !parser.is_none()
            && let Some(held) = Parser::held(&world.mem, parser).some()
        {
            let html = markup::html(&mut self.interpreter);
            html.insert_held(self.store, &mut world.mem, parser, held);
        }
    }

    /// The task of this frame's window is over, which who watches the page hears of.
    fn task_over(&mut self, world: &mut World, frame: Ref<Frame>) {
        if world.mem.get(frame).realm.is_none() {
            return;
        }
        let page = world.mem.get(world.anchor::<Page>());
        let (since, path) = (page.since, page.path);
        let took = world.mem.get(path).time - since;
        let (interpreter, mem) = (&mut self.interpreter, &mut world.mem);
        let of = |mem: &Mem, frame: Ref<Frame>| mem.get(frame).realm;
        let realm = of(mem, frame);
        frames::within(interpreter, mem, realm, event_timing::task_over);
        if took < long_task::LONG {
            return;
        }
        let mut all = frames::roots(interpreter, mem);
        all.extend(frames::all(interpreter, mem));
        all.retain(|other| !of(mem, *other).is_none());
        for other in all {
            let realm = of(mem, other);
            frames::within(interpreter, mem, realm, |interpreter, mem| {
                long_task::tells(interpreter, mem, (since, took), [frame, other]);
            });
        }
    }

    /// Takes up what comes next, with nothing on the stack.
    fn next(&mut self, world: &mut World, work: &mut Work) -> Option<Rest> {
        tasks::catches_up(&self.interpreter, &mut world.mem);
        if std::mem::take(&mut thread(&mut self.interpreter).has_frame) && self.frame {
            return Some(Rest::Frame);
        }
        if self.between.is_some_and(|least| self.begun(world) >= least) {
            self.between = None;
            return Some(Rest::Between);
        }
        let page = world.anchor::<Page>();
        let here = world.mem.get(page).here;
        if std::mem::take(&mut world.mem.edit(page).is_timed) != 0 {
            self.task_over(world, here);
        }
        if let Some(ended) = world.mem.get(here).ended.some() {
            world.mem.edit(here).ended = Ref::NONE;
            self.enter(world, here);
            let went = self.prepare(world, ended);
            debug_assert_eq!(went, Went::On, "a script that ended is run or left out");
            return None;
        }
        let roots = frames::roots(&self.interpreter, &world.mem);
        // Nobody sees any of the page.
        let Some(top) = roots.first().copied() else {
            return Some(Rest::Done);
        };
        self.enter(world, top);
        let of = world.mem.edit(page);
        (of.top, of.realm) = (top, self.interpreter.realm);
        let leaving = std::mem::take(&mut world.mem.edit(page).leaving);
        if leaving != 0 {
            self.begin(world, Runs::Hides, web(self.store).hide, &operands([]));
            return None;
        }
        frames::sweep(&mut self.interpreter, &mut world.mem);
        picker::sweep(&mut self.interpreter, &mut world.mem);
        let mut all = roots;
        all.retain(|frame| frames::is_alive(&world.mem, *frame));
        all.extend(frames::all(&self.interpreter, &world.mem));
        // One without a realm is a window that nothing asked for.
        all.retain(|frame| !world.mem.get(*frame).realm.is_none());
        let is_first =
            |of: &mut Self, world: &mut World| of.first(world, &all).is_some_and(tasks::is_first);
        if std::mem::take(&mut world.mem.edit(page).acted) != 0 && is_first(self, world) {
            // It goes before what the documents that are still read have next.
            return self.task(world, &all, false);
        }
        let mut wants = false;
        for frame in &all {
            self.enter(world, *frame);
            match self.advance(world, work, *frame) {
                Went::On => return None,
                Went::Rest(rest) => return Some(rest),
                Went::Input => wants = true,
                Went::Waits => {}
            }
        }
        self.task(world, &all, wants)
    }

    /// A document goes on with its load, in its realm and with nothing on the stack.
    fn advance(&mut self, world: &mut World, work: &mut Work, frame: Ref<Frame>) -> Went {
        let of = world.mem.get(frame);
        let (phase, blocks, deferred) = (of.phase, of.blocks, of.deferred);
        let reads = Reads::of(&world.mem, frame);
        if reads == Reads::Nothing {
            return Went::Waits;
        }
        let all = tasks::of(&self.interpreter, &world.mem);
        let web = web(self.store);
        if phase == Phase::Parses as u32 {
            let of = world.mem.get(all);
            let halts = of.halts != 0 && of.blocking != 0;
            if blocks.is_none() && !halts {
                world.mem.edit(all).halts = 0;
                return self.parse(world, work);
            }
            if let Some(rest) = self.scout(world, work, reads) {
                return Went::Rest(rest);
            }
            if blocks.is_none() {
                return Went::Waits;
            }
            if world.mem.get(blocks).answer != Value::HOLE && world.mem.get(all).blocking == 0 {
                world.mem.edit(frame).blocks = Ref::NONE;
                reads.script_runs(&mut world.mem);
                self.execute(world, blocks, Runs::Script);
                return Went::On;
            }
        } else if phase == Phase::Deferred as u32 {
            match world.mem.get(all).deferred.get(&world.mem, deferred as u32) {
                Some(next) => {
                    let next = request::request(next);
                    let is_free = world.mem.get(all).blocking == 0;
                    if world.mem.get(next).answer != Value::HOLE && is_free {
                        world.mem.edit(frame).deferred = deferred + 1.0;
                        self.execute(world, next, Runs::Task);
                        return Went::On;
                    }
                }
                None => {
                    tasks::queue(&self.interpreter, &mut world.mem, web.content_loaded, []);
                    world.mem.edit(frame).phase = Phase::Loads as u32;
                }
            }
        }
        let is_free = |world: &World| !world.mem.get(all).delays_load();
        if world.mem.get(frame).phase == Phase::Loads as u32 && is_free(world) {
            tasks::looks(&mut self.interpreter, &mut world.mem);
            world.mem.edit(frame).phase = Phase::Shows as u32;
        }
        if world.mem.get(frame).phase == Phase::Shows as u32 && is_free(world) {
            let complete = Value::int(Ready::Complete as i32);
            tasks::queue(&self.interpreter, &mut world.mem, web.becomes, [complete]);
            world.mem.edit(frame).phase = Phase::Done as u32;
        }
        Went::Waits
    }

    fn open_requests(&self, world: &World) -> u32 {
        let site = window::site(&self.interpreter, &world.mem);
        world.mem.get(site).open
    }

    /// Begins the next task of all windows, or says that there is none now. `wants`: the page's parser has read what there is.
    fn task(&mut self, world: &mut World, all: &[Ref<Frame>], wants: bool) -> Option<Rest> {
        for frame in all {
            self.enter(world, *frame);
            rendering::wake(&mut self.interpreter, &mut world.mem);
        }
        let mut due = self.first(world, all);
        if self.heeds && !due.is_some_and(tasks::is_first) {
            self.heeds = false;
            return Some(Rest::Waits {
                requests: self.open_requests(world) + u32::from(wants),
                time: due.map(|due| due.max(0.0)),
            });
        }
        if self.now.is_some() {
            let mut turns = |of: &mut Self, is_idle| {
                all.iter().fold(false, |has_turn, frame| {
                    of.enter(world, *frame);
                    pace::has_turn(&of.interpreter, &mut world.mem, is_idle) || has_turn
                })
            };
            if !turns(self, false) && due.is_none_or(|due| due > 0.0) {
                turns(self, true);
            }
            due = self.first(world, all);
        }
        let now = world.mem.get(Self::path(world)).time;
        if due.is_none_or(|due| due > 0.0 && now + due > self.limit) {
            let requests = self.open_requests(world) + u32::from(wants);
            if due.is_none() && requests == 0 {
                return Some(Rest::Done);
            }
            return Some(Rest::Waits {
                requests,
                time: due,
            });
        }
        let next = tasks::next(&self.interpreter, &mut world.mem);
        let (machine, given) = next.expect("a task is due");
        let is_address = machine == web(self.store).javascript;
        let runs = if is_address {
            Runs::Address
        } else {
            Runs::Task
        };
        self.begin(world, runs, machine, &given);
        None
    }

    /// Enters the frame whose next task is the first of all, and says how many milliseconds from now it is due.
    fn first(&mut self, world: &mut World, all: &[Ref<Frame>]) -> Option<f64> {
        let mut first: Option<((f64, f64), Ref<Frame>)> = None;
        for frame in all {
            self.enter(world, *frame);
            let place = tasks::place(&self.interpreter, &mut world.mem);
            let is_before = |place| first.is_none_or(|(least, _)| place < least);
            if let Some(place) = place.filter(|place| is_before(*place)) {
                first = Some((place, *frame));
            }
        }
        let (_, frame) = first?;
        self.enter(world, frame);
        tasks::due(&self.interpreter, &mut world.mem)
    }

    fn execute(&mut self, world: &mut World, r: Ref<Request>, runs: Runs) {
        let of = world.mem.get(r);
        let given = [
            Value::object(of.element),
            of.answer,
            // One without an address is an inline one that waited for a style sheet.
            match of.address {
                Value::HOLE => Value::HOLE,
                _ => request::value(r),
            },
            Value::TRUE,
        ];
        self.begin(world, runs, web(self.store).execute, &operands(given));
    }

    /// The parser goes on, with the script that wrote on the stack if one did.
    fn parse(&mut self, world: &mut World, work: &mut Work) -> Went {
        let frame = Self::frame(world);
        let reads = Reads::of(&world.mem, frame);
        if let Some(rest) = self.scout(world, work, reads) {
            return Went::Rest(rest);
        }
        let html = markup::html(&mut self.interpreter);
        let rest = reads.parse(self.store, &mut world.mem, html, work);
        if let Reads::Xml(parser) = reads {
            let document = window::document(&self.interpreter, &world.mem);
            xml_markup::declares(&mut self.interpreter, &mut world.mem, document, parser);
        }
        let ended = svg_load::ended(&mut self.interpreter, &mut world.mem, reads, rest);
        let mut shown = None;
        for new in reads.take_made(&mut world.mem) {
            shown = element::made(&mut self.interpreter, &mut world.mem, new).or(shown);
        }
        // What markup violates a script did that writes it, or nobody.
        self.interpreter.place_of_step(&mut world.mem, &world.stack);
        if let Some(shown) = shown {
            let (machine, given) = (web(self.store).frame_loads, [frames::value(shown)]);
            if world.stack.size() == 0 {
                self.begin(world, Runs::Task, machine, &operands(given));
                return Went::On;
            }
            tasks::queue(&self.interpreter, &mut world.mem, machine, given);
        }
        if ended != Value::HOLE {
            let given = [ended, Value::boolean(world.stack.size() > 0)];
            self.between_markup(world, web(self.store).svg_loads, &operands(given));
            return Went::On;
        }
        match rest {
            renderer_html::Rest::Quantum => Went::Rest(Rest::Quantum),
            renderer_html::Rest::Full => Went::Rest(Rest::Full),
            renderer_html::Rest::Script(node) => self.prepare(world, node),
            renderer_html::Rest::Custom => {
                self.construct(world, reads);
                Went::On
            }
            renderer_html::Rest::Input if world.stack.size() > 0 => {
                // HTML §8.4.3 document.write(): all that was written is read, and the script goes on.
                self.go_back(world);
                Went::On
            }
            // Only a script writes more of it, or closes it.
            renderer_html::Rest::Input if self.opened(world) == Opened::Waits as u16 => Went::Waits,
            renderer_html::Rest::Input => Went::Input,
            // The script that closed it, or wrote the last of it, goes on.
            renderer_html::Rest::Done if world.stack.size() > 0 => {
                let all = tasks::of(&self.interpreter, &world.mem);
                world.mem.edit(all).opened = Opened::Read as u16;
                self.go_back(world);
                Went::On
            }
            renderer_html::Rest::Done => {
                world.mem.edit(frame).phase = Phase::Deferred as u32;
                let given = operands([Value::int(Ready::Interactive as i32)]);
                self.begin(world, Runs::Task, web(self.store).becomes, &given);
                Went::On
            }
        }
    }

    /// The parser that reads ahead goes first, and has what it finds asked for. None once it has read what there is.
    fn scout(&mut self, world: &mut World, work: &mut Work, reads: Reads) -> Option<Rest> {
        let parser = reads.html()?;
        let scout = Parser::scout(&world.mem, parser).some()?;
        loop {
            let html = markup::html(&mut self.interpreter);
            let rest = html.parse(self.store, &mut world.mem, scout, work);
            let made = Parser::take_made(&mut world.mem, scout);
            scan::found(&mut self.interpreter, &mut world.mem, made);
            match rest {
                renderer_html::Rest::Script(_) => Parser::script_ran(&mut world.mem, scout),
                renderer_html::Rest::Custom => unreachable!("nothing is defined for its document"),
                renderer_html::Rest::Quantum => return Some(Rest::Quantum),
                renderer_html::Rest::Full => return Some(Rest::Full),
                renderer_html::Rest::Input => return None,
                renderer_html::Rest::Done => {
                    scan::end(&self.interpreter, &mut world.mem, parser);
                    return None;
                }
            }
        }
    }

    /// The script that writes goes on.
    fn go_back(&mut self, world: &mut World) {
        let page = world.anchor::<Page>();
        world.mem.edit(page).parses = 0;
        machine::answer(&mut world.stack, Value::UNDEFINED);
    }

    fn opened(&self, world: &World) -> u16 {
        world
            .mem
            .get(tasks::of(&self.interpreter, &world.mem))
            .opened
    }

    /// HTML §8.4.1 "document open steps": the document is empty, and has a parser that waits for what scripts write. Nothing in a
    /// script that a parser runs, and nothing while the page is left.
    fn reopen(&mut self, world: &mut World) {
        let page = world.anchor::<Page>();
        let frame = self.written_into(world);
        let (parser, runs) = (world.mem.get(frame).parser, world.mem.get(page).runs);
        let is_left = [Runs::Hides, Runs::Left].iter();
        let is_left = is_left.map(|of| *of as u16).any(|of| of == runs);
        let by = self.interpreter.realm_before(&world.mem, &world.stack);
        let is_read = !parser.is_none() && Parser::has_insertion_point(&world.mem, parser);
        if is_left || is_read {
            return;
        }
        reopen::empty(&mut self.interpreter, &mut world.mem);
        if by != self.interpreter.realm {
            window::takes_address(&self.interpreter, &mut world.mem, by);
        }
        let document = window::document(&self.interpreter, &world.mem);
        let start = Start {
            document,
            scripting: node::runs_scripts(&world.mem, document),
            keeps_mode: false,
            shadow_roots: true,
            is_inert: false,
        };
        let parser = Parser::new(&mut world.mem, start);
        let of = world.mem.edit(frame);
        (of.parser, of.blocks, of.deferred) = (parser, Ref::NONE, 0.0);
        of.phase = Phase::Parses as u32;
        frames::is_opened(&mut world.mem, frame);
    }

    /// `document.close()` closes the input of the parser that a script made, or says how far the end came: see `reopen`.
    fn closes(&mut self, world: &mut World, how: Ended) {
        let page = world.anchor::<Page>();
        let frame = self.written_into(world);
        let of = world.mem.get(frame);
        let (parser, is_blocked) = (of.parser, !of.blocks.is_none());
        let phase = match how {
            Ended::Input => {
                Parser::close(&mut world.mem, parser);
                if is_blocked || Parser::has_insertion_point(&world.mem, parser) {
                    machine::answer(&mut world.stack, Value::UNDEFINED);
                } else {
                    world.mem.edit(page).parses = 1;
                }
                return;
            }
            Ended::Deferred => Phase::Deferred,
            Ended::Loads => Phase::Loads,
            Ended::Done => Phase::Done,
        };
        world.mem.edit(frame).phase = phase as u32;
        machine::answer(&mut world.stack, Value::UNDEFINED);
    }

    /// The parser met the end of a script element, whose text runs now, later or not at all. HTML §13.2.6.4.8 The "text" insertion
    /// mode: microtasks come first, unless a script writes it.
    fn prepare(&mut self, world: &mut World, node: Ref<Node>) -> Went {
        let page = world.anchor::<Page>();
        let frame = Self::frame(world);
        let reads = Reads::of(&world.mem, frame);
        let is_nested = world.stack.size() > 0;
        if !is_nested && self.interpreter.has_jobs(&world.mem) {
            world.mem.edit(frame).ended = node;
            self.begin(world, Runs::Jobs, web(self.store).checkpoint, &operands([]));
            return Went::On;
        }
        let prepared = script::prepare(
            &mut self.interpreter,
            &mut world.mem,
            node,
            Prepares::Parser,
        );
        self.interpreter.place_of_step(&mut world.mem, &world.stack);
        match prepared {
            Prepared::Nothing => reads.script_ran(&mut world.mem),
            // HTML §4.12.1.1: a script of the page's own markup waits for the style sheets before it.
            Prepared::Runs(source, of)
                if !is_nested && of != Value::NULL && self.waits_for_style(world) =>
            {
                reads.script_ran(&mut world.mem);
                let waits = script::waiting(&self.interpreter, &mut world.mem, node, source);
                world.mem.edit(frame).blocks = waits;
            }
            Prepared::Runs(source, of) => {
                let given = operands([Value::object(node), source, of, Value::boolean(!is_nested)]);
                let execute = web(self.store).execute;
                world.mem.edit(page).parses = 0;
                if is_nested {
                    let path = Self::path(world);
                    self.interpreter
                        .begin(&mut world.mem, &mut world.stack, path, execute, &given);
                } else {
                    self.begin(world, Runs::Script, execute, &given);
                }
            }
            Prepared::Blocks(request) => {
                reads.script_ran(&mut world.mem);
                world.mem.edit(frame).blocks = request;
                if is_nested {
                    self.go_back(world);
                }
            }
        }
        Went::On
    }

    /// The parser met an element that a script defined, whose constructor runs before it goes on.
    fn construct(&mut self, world: &mut World, reads: Reads) {
        let is_nested = world.stack.size() > 0;
        if is_nested && let Some(parser) = reads.html() {
            Parser::element_runs(&mut world.mem, parser);
        }
        let [parser, is_xml] = reads.value();
        let given = operands([parser, Value::boolean(is_nested), is_xml]);
        self.between_markup(world, web(self.store).parsed, &given);
    }

    /// Runs a machine that the parser waits for, which goes on behind it.
    fn between_markup(&mut self, world: &mut World, machine: Machine, given: &machine::Operands) {
        let page = world.anchor::<Page>();
        world.mem.edit(page).parses = 0;
        if world.stack.size() > 0 {
            let path = Self::path(world);
            self.interpreter
                .begin(&mut world.mem, &mut world.stack, path, machine, given);
        } else {
            self.begin(world, Runs::Custom, machine, given);
        }
    }

    fn waits_for_style(&self, world: &World) -> bool {
        let all = tasks::of(&self.interpreter, &world.mem);
        world.mem.get(all).blocking != 0
    }

    fn script(&mut self, world: &mut World, work: &mut Work) -> Option<Rest> {
        let path = Self::path(world);
        let rest = self
            .interpreter
            .run(&mut world.mem, &mut world.stack, path, work);
        let page = world.anchor::<Page>();
        match rest {
            interpret::Rest::Done(text)
                if world.mem.get(page).runs == Runs::Address as u16 && text != Value::UNDEFINED =>
            {
                let here = world.mem.get(page).here;
                if world.mem.get(here).element.is_none() {
                    self.renew(world, here, text);
                } else {
                    let (interpreter, mem) = (&mut self.interpreter, &mut world.mem);
                    let address = window::visited_value(interpreter, mem, "location.href");
                    frames::commit(interpreter, mem, here, address, text);
                }
                None
            }
            interpret::Rest::Done(_) if world.mem.get(page).runs == Runs::Left as u16 => {
                // Whatever is asked of it from here on, it stays so.
                self.begin(world, Runs::Left, web(self.store).checkpoint, &operands([]));
                Some(Rest::Left)
            }
            interpret::Rest::Done(_) => {
                // HTML §8.1.7.3: the jobs run behind each task.
                let runs = world.mem.get(page).runs;
                if runs == Runs::Hides as u16 {
                    self.begin(world, Runs::Left, web(self.store).checkpoint, &operands([]));
                    return None;
                }
                if runs == Runs::Address as u16 {
                    frames::stays(&mut self.interpreter, &mut world.mem);
                }
                let checkpoint = web(self.store).checkpoint;
                if runs == Runs::Task as u16 || runs == Runs::Address as u16 {
                    self.begin(world, Runs::Jobs, checkpoint, &operands([]));
                } else if runs == Runs::Script as u16 {
                    let here = world.mem.get(page).here;
                    Reads::of(&world.mem, here).script_ran(&mut world.mem);
                }
                None
            }
            interpret::Rest::Thrown(error) => {
                unreachable!("what a task throws is reported: {error:?}")
            }
            interpret::Rest::Host { call, .. } if call == self.names[0] => {
                self.reopen(world);
                machine::answer(&mut world.stack, Value::UNDEFINED);
                None
            }
            interpret::Rest::Host { call, value, .. }
                if call == self.names[1] && value != Value::HOLE =>
            {
                self.closes(world, Ended::of(value));
                None
            }
            interpret::Rest::Host {
                call,
                value: Value::HOLE,
                ..
            } if call == Name::WRITE || call == self.names[1] => {
                // What the script wrote had a script, which has run, or a custom element, which is made.
                let frame = self.written_into(world);
                let parser = world.mem.get(frame).parser;
                Parser::script_ran(&mut world.mem, parser);
                world.mem.edit(page).parses = 1;
                None
            }

            interpret::Rest::Host {
                call: Name::WRITE,
                value,
                ..
            } => {
                let frame = self.written_into(world);
                let takes = |pages: &Self, world: &World| {
                    Reads::of(&world.mem, frame).has_insertion_point(&world.mem)
                        || pages.opened(world) == Opened::Waits as u16
                };
                let all = tasks::of(&self.interpreter, &world.mem);
                if !takes(self, world) && world.mem.get(all).keeps == 0 {
                    self.reopen(world);
                }
                if !takes(self, world) {
                    machine::answer(&mut world.stack, Value::UNDEFINED);
                    return None;
                }
                let parser = world.mem.get(frame).parser;
                let written = example(&world.mem, value).filter(|v| text::is_text(*v));
                let text = written.expect("document.write() gives its arguments as one text");
                world.mem.edit(page).written = text;
                self.asks_writes.then_some(Rest::Write {
                    by: Gives::Write,
                    parser: Reads::Html(parser),
                    text,
                })
            }
            interpret::Rest::Host { call, value, .. } => {
                if let Some(request) = exchange::paused(self.store, call, value) {
                    world.mem.edit(page).pauses = request;
                    return None;
                }
                if let Some(dialog) = simple_dialog::opened(self.store, call, value) {
                    world.mem.edit(page).dialog = dialog;
                    return None;
                }
                if call == self.store.name(WHOSE) {
                    return Some(Rest::Whose(value));
                }
                machine::answer(&mut world.stack, Value::UNDEFINED);
                if uncalled::is_gave(self.store, call) {
                    return Some(Rest::Gave);
                }
                if let Some(by) = By::told(self.store, call, value) {
                    return Some(Rest::Acts(by));
                }
                if let Some(text) = history::asked(&world.mem, value) {
                    let member = call;
                    return self.asks_writes.then_some(Rest::Goes { member, text });
                }
                if let Some((by, parser, text)) = markup::asked(&world.mem, value) {
                    return self.asks_writes.then_some(Rest::Write { by, parser, text });
                }
                Some(Rest::Fired(value))
            }
            rest => Some(Rest::Script(rest)),
        }
    }
}

/// Whether the value is a function, or an ordinary object that has one as a member.
fn does(mem: &Mem, v: Value) -> bool {
    let is_function = |of: &Object| of.is(Class::Function) || of.is(Class::Bound);
    v.as_object().map(|r| mem.get(r)).is_some_and(|of| {
        let is_plain = of.is(Class::Ordinary);
        let mut members = of.values(mem).filter_map(Value::as_object);
        is_function(of) || is_plain && members.any(|r| is_function(mem.get(r)))
    })
}
