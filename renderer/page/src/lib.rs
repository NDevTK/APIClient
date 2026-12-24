//! A document that runs: its parser, its scripts and what waits for its turn, in one world. What a page is lies in the world's
//! records and on its stack, so it rests anywhere, a fork copies it and any thread goes on with it.
//!
//! `run` goes on until the page has to be told something: what a script it asked for holds, or that time passes.
#![forbid(unsafe_code)]

pub mod picture;
pub mod source;

use renderer_base::{Text, Work};
use renderer_dom::{Changes, Node};
use renderer_heap::{Heap, Kind, Ref, Value, World, record};
use renderer_html::{Parser, Place, Start};
use renderer_js::interpret::{self, Interpreter};
use renderer_js::machine::{self, Machine, operands};
use renderer_js::object::{ObjectValue, tag};
use renderer_js::realm::Intrinsic;
use renderer_js::store::{Name, Store};
use renderer_js::text;
use renderer_js::unknown::{Path, example};
pub use renderer_web::member::Faces;
use renderer_web::member::{thread, web};
pub use renderer_web::person::By;
use renderer_web::reopen::{Ended, Opened};
use renderer_web::request::{self, Request};
pub use renderer_web::request::{Aim, Destination, Filter, Parts, Reply, Sent, Use};
use renderer_web::script::{self, Prepared};
pub use renderer_web::storage::Kind as Area;
use renderer_web::tasks::{self, Ready};
pub use renderer_web::visit::{Browser, Changed, Entry, Happened, Hints, How, Visit, Window};
use renderer_web::{
    body, custom_elements, document, element, exchange, history, javascript, markup, person,
    rendering, reopen, scan, target, visit, window,
};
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
        /// How far the document is, a `Phase`.
        phase: u16,
        path: Ref<Path>,
        document: Ref<Node>,
        parser: Ref<Parser>,
        /// HTML §4.12.1.1 "pending parsing-blocking script", a `Request`.
                blocks: Ref<Request>,
        /// The script element whose end tag the parser met, while the microtasks before it run.
        ended: Ref<Node>,
                /// The request that the script on top of the stack stands still for.
        pauses: Ref<Request>,
        /// The request that the machine at the bottom of the stack ends.
        running: Ref<Request>,
        /// How many of the scripts for the end of the document had their turn.
        deferred: f64,
                /// The title that who runs the page was told, and the number of the document's change that was the last by then.
        title: Value,
        /// The address of the icon that it was told, or a hole.
        icon: Value,
                        titled_at: u32,
        /// What it does before another document takes its place, a `Leaving` whose turn is next, or 0.
        leaving: u32,
        /// The text a script writes, while the driver that asked for it looks, or a hole.
        written: Value,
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
    /// `unload::ask`, which gives whether the person is to be asked, and `unload::hide`.
    Asks,
    Hides,
    /// The jobs behind the latter.
    Left,
}

/// What a page does before another document takes its place.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u32)]
enum Leaving {
    Asks = 1,
    Hides,
}

/// HTML §13.2.7 The end, its steps.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u16)]
enum Phase {
    /// The parser has more to read.
    Parses = 0,
    /// The scripts for the end run.
    Deferred,
    /// DOMContentLoaded is queued, and the load event waits for what delays it.
    Loads,
    /// The load event is queued.
    Done,
}

/// A store of what pages name, with the interfaces of the web.
pub fn store() -> Store {
    Store::with(renderer_web::tables())
}

/// The records of this crate.
pub const KINDS: &[Kind] = &[Kind::of::<Page>()];

/// A heap for pages, of so many bytes at most.
pub fn heap(ceiling: usize) -> Arc<Heap> {
    let kinds = [
        renderer_js::KINDS,
        renderer_dom::KINDS,
        renderer_html::KINDS,
        renderer_web::KINDS,
        KINDS,
    ];
    Heap::new(&kinds.concat(), ceiling)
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
    /// task for that time. They pass when the page goes on without an answer.
    Waits {
        requests: u32,
        time: Option<f64>,
    },
    /// A script gives a parser this text, for a driver that asked with [`Pages::asks_writes`]: `document.write()` that of the
    /// page, and the member of this name one of a fragment, whose scripts do not run. The parser stands where the text goes, and
    /// gets it when the page goes on.
    Write {
        sink: Name,
        parser: Ref<Parser>,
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
    /// The answer to [`Pages::asks_to_leave`]: whether the page wants the person to be asked before it goes.
    MayLeave(bool),
    /// The end of [`Pages::hides`].
    Left,
    /// The page called `alert` with this text, as the program of an attack does.
    Fired(Value),
    /// How the person does what [`Pages::click`] asked for, or none where nobody can click that element: it is clicked all the same.
    Acts(Option<By>),
    /// The page came to something that is not built, and goes on without it.
    Missed(&'static str),
    /// The parser has read what it has: more of the document goes to [`Parser::feed`], or [`Parser::close`]. It never comes again
    /// once a script opened the document, whose rest is for nobody then.
    Input,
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
    /// To its own address once more.
    Reload,
    /// To the entry of the session history that is so many on, and of another document.
    Go(i32),
}

/// What came of a request.
#[derive(Clone, Debug, PartialEq)]
pub enum Answer {
    /// What came over the network, whatever its status.
    Reply(Reply),
    /// An image of so many pixels.
    Image(u32, u32),
    /// Nothing, or not what was asked for.
    Failed,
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
    /// The names by which a script opens and closes the document: see `reopen`.
    names: [Name; 2],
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
        Pages {
            store,
            interpreter,
            asks_writes: false,
            prints_errors: false,
            notes: false,
            names: [reopen::OPENS, reopen::CLOSES].map(|name| store.name(name)),
        }
    }

    /// Gives the pages what their texts are measured with. Without it nothing in them has a size, and each says so.
    pub fn measures_with(&mut self, faces: Box<dyn Faces + Send>) {
        thread(&mut self.interpreter).faces = Some(faces);
    }

    /// Opens a page in an empty world.
    pub fn open(&mut self, world: &mut World, visit: &Visit<'_>) {
        let path = self.interpreter.path(&mut world.mem);
        let document = renderer_web::open(&mut self.interpreter, &mut world.mem, visit);
        self.load(world, path, document);
    }

    /// The document that a javascript: address came to takes the place of the page's.
    fn renew(&mut self, world: &mut World, text: Value) {
        let path = Self::path(world);
        let document = javascript::renew(&mut self.interpreter, &mut world.mem);
        self.load(world, path, document);
        // Half of a pair is no character of the bytes that the text goes by.
        let whole = text::whole(self.store, &world.mem, text);
        let sent = Text::from(&whole.to_string()[..]);
        let text = if sent == whole {
            text
        } else {
            Value::name(self.store.intern(sent).0)
        };
        let parser = Self::parser(world);
        Parser::feed(&mut world.mem, parser, text);
        Parser::close(&mut world.mem, parser);
        let restore = web(self.store).restore;
        self.begin(world, Runs::Jobs, restore, &operands([]));
    }

    /// Begins to load a document.
    fn load(&mut self, world: &mut World, path: Ref<Path>, document: Ref<Node>) {
        let start = Start {
            document,
            scripting: true,
            keeps_mode: false,
            shadow_roots: true,
        };
        let parser = Parser::new(&mut world.mem, start);
        scan::begin(&self.interpreter, &mut world.mem, parser, start);
        let (page, new) = world.mem.make::<Page>(0);
        (new.path, new.document, new.parser) = (path, document, parser);
        new.title = Value::name(Name::EMPTY.0);
        new.icon = Value::HOLE;
        world.set_anchor(page);
    }

    /// Lets so many milliseconds pass on the page's clock.
    pub fn pass(&mut self, world: &mut World, time: f64) {
        let path = Self::path(world);
        world.mem.edit(path).time += time;
    }

    /// Has a page that rests with [`Rest::Waits`] rest there once more when it goes on, instead of letting time pass.
    pub fn waits_again(&self, world: &mut World) {
        let page = world.anchor::<Page>();
        world.mem.edit(page).waited = 0;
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
    pub fn happened(&mut self, world: &mut World) -> Vec<Happened> {
        self.interpreter.stand(&world.mem, Self::path(world));
        let mut all = std::mem::take(&mut thread(&mut self.interpreter).happened);
        let page = world.anchor::<Page>();
        let of = world.mem.get(page);
        let (document, before, icon) = (of.document, of.title, of.icon);
        let changes = Changes::count(&world.mem, document);
        let is_other = of.titled_at != changes;
        // While the document is parsed its icons come one by one.
        if self.notes
            && (is_other || icon == Value::HOLE)
            && tasks::is_parsed(&self.interpreter, &mut world.mem)
        {
            let now = renderer_web::links::icon(&mut self.interpreter, &mut world.mem, document);
            let told = (icon != Value::HOLE).then(|| text::whole(self.store, &world.mem, icon));
            if told.is_none_or(|told| told.to_string() != now) {
                world.mem.edit(page).icon = Value::name(self.store.name(&now).0);
                all.push(Happened::Icon(now));
            }
        }
        if self.notes && is_other {
            world.mem.edit(page).titled_at = changes;
            let now = document::title_of(self.store, &mut world.mem, document);
            let [is, was] = [now, before].map(|v| text::whole(self.store, &world.mem, v));
            if is != was {
                world.mem.edit(page).title = now;
                all.push(Happened::Title(is.to_string()));
            }
        }
        all
    }

    /// The types of the events that the page listens for since this was asked last, on whatever path.
    pub fn listens(&mut self) -> Vec<Name> {
        std::mem::take(&mut thread(&mut self.interpreter).listens)
    }

    /// Tells the page what changed outside of it.
    pub fn changed(&mut self, world: &mut World, what: &Changed<'_>) {
        self.interpreter.stand(&world.mem, Self::path(world));
        visit::changed(&mut self.interpreter, &mut world.mem, what);
        self.waits_again(world);
    }

    /// Another document is to take the place of the page's: first of all else it is asked whether it wants the person to be asked,
    /// which [`Rest::MayLeave`] says. Whether they are asked, and what they said, is for who runs the page.
    pub fn asks_to_leave(&self, world: &mut World) {
        self.leaves(world, Leaving::Asks);
    }

    /// Another document takes its place: it hears that it is no longer seen, and then rests with [`Rest::Left`] for good.
    pub fn hides(&self, world: &mut World) {
        self.leaves(world, Leaving::Hides);
    }

    fn leaves(&self, world: &mut World, how: Leaving) {
        let page = world.anchor::<Page>();
        world.mem.edit(page).leaving = how as u32;
        self.waits_again(world);
    }

    /// Goes so many entries on in the session history, as who runs the page asks for it: a [`Rest::Leaves`] follows where that is
    /// the entry of another document, and nothing where there is none.
    pub fn go(&mut self, world: &mut World, delta: i32) {
        self.interpreter.stand(&world.mem, Self::path(world));
        history::go_on(&self.interpreter, &mut world.mem, delta.into());
        self.waits_again(world);
    }

    /// A page of another origin posts a message to this one: that of the number `number`, whose data and whose sender's origin are the
    /// sources of these names (`message`). `origin`: one that it may have.
    pub fn post(&mut self, world: &mut World, number: u32, origin: &str) {
        let [data, from] = message(number);
        let given = [&data[..], &from, origin].map(|text| Value::name(self.store.name(text).0));
        self.interpreter.stand(&world.mem, Self::path(world));
        let machine = web(self.store).message;
        tasks::queue(&self.interpreter, &mut world.mem, machine, given);
        self.waits_again(world);
    }

    /// Whether the page listens for messages of others.
    pub fn hears_messages(&mut self, world: &mut World) -> bool {
        self.interpreter.stand(&world.mem, Self::path(world));
        let global = self.interpreter.intrinsic(&world.mem, Intrinsic::Global);
        let kind = self.store.name("message");
        target::has(&mut self.interpreter, &mut world.mem, global, kind)
    }

    /// The elements that a click of the person does something at: where each stands, and a selector for it.
    pub fn takes_clicks(&mut self, world: &mut World) -> Vec<(Vec<u32>, String)> {
        self.interpreter.stand(&world.mem, Self::path(world));
        let all = person::takes_clicks(&mut self.interpreter, &mut world.mem);
        let of = |r| {
            let selector = person::selector(self.store, &world.mem, r);
            (person::place(&world.mem, r), selector)
        };
        all.into_iter().map(of).collect()
    }

    /// The addresses of frames that hold something unknown.
    pub fn framed(&mut self, world: &World) -> Vec<Value> {
        self.interpreter.stand(&world.mem, Self::path(world));
        person::framed(&self.interpreter, &world.mem)
    }

    /// The person clicks the element there, as [`Rest::Acts`] says once it is laid out. Whether one stands there.
    pub fn click(&mut self, world: &mut World, place: &[u32]) -> bool {
        self.interpreter.stand(&world.mem, Self::path(world));
        let document = window::document(&self.interpreter, &world.mem);
        let Some(r) = person::at_place(&world.mem, document, place) else {
            return false;
        };
        let machine = web(self.store).clicked;
        tasks::queue(
            &self.interpreter,
            &mut world.mem,
            machine,
            [Value::object(r)],
        );
        self.waits_again(world);
        true
    }

    /// The texts of what the page asks for, which say where their units came from.
    pub fn parts(&self, world: &World, asked: Asked) -> Parts {
        Parts::of(&world.mem, asked.request)
    }

    /// Answers the request of this number. One that nobody waits for any more is left as it is.
    pub fn answer(&mut self, world: &mut World, id: u32, answer: Answer) {
        self.interpreter.stand(&world.mem, Self::path(world));
        let mem = &mut world.mem;
        let answer = match answer {
            Answer::Reply(reply) => body::reply(&self.interpreter, mem, &reply),
            Answer::Failed => Value::NULL,
            Answer::Image(width, height) => request::size(mem, width, height),
        };
        request::answer(&mut self.interpreter, mem, id, answer);
        let page = world.anchor::<Page>();
        world.mem.edit(page).waited = 0;
    }

    /// Where the parser of a [`Rest::Write`] would stand behind this text. Only for a fork that nothing goes on with: scripts in
    /// the text do not run.
    pub fn place_behind(&mut self, world: &mut World, parser: Ref<Parser>, text: Value) -> Place {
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
        Parser::place(&world.mem, parser)
    }

    /// What a script writes goes to its insertion point, which one that a script made has at the end of the input.
    fn put(world: &mut World, parser: Ref<Parser>, text: Value) {
        if Parser::has_insertion_point(&world.mem, parser) {
            Parser::write(&mut world.mem, parser, text);
        } else {
            Parser::feed(&mut world.mem, parser, text);
        }
    }

    pub fn path(world: &World) -> Ref<Path> {
        world.mem.get(world.anchor::<Page>()).path
    }

    pub fn parser(world: &World) -> Ref<Parser> {
        world.mem.get(world.anchor::<Page>()).parser
    }

    /// How many exceptions were reported that no listener canceled.
    pub fn thrown(world: &World) -> u32 {
        let realm = world.mem.get(Self::path(world)).realm;
        world.mem.get(window::of_realm(&world.mem, realm)).thrown
    }

    /// What scripts threw that nothing caught and no listener canceled since this was asked last, on whatever path.
    pub fn threw(&mut self) -> Vec<String> {
        std::mem::take(&mut thread(&mut self.interpreter).threw)
    }

    /// Goes on until the page rests.
    pub fn run(&mut self, world: &mut World, work: &mut Work) -> Rest {
        self.interpreter.stand(&world.mem, Self::path(world));
        let of = thread(&mut self.interpreter);
        (of.prints_errors, of.notes) = (self.prints_errors, self.notes);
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
            if let Some(delta) = tasks::left(&self.interpreter, &mut world.mem) {
                return Rest::Leaves(match delta {
                    0 => Leaves::Reload,
                    delta => Leaves::Go(delta),
                });
            }
            let page = world.anchor::<Page>();
            if let Some(pauses) = world.mem.get(page).pauses.some() {
                if world.mem.get(pauses).answer == Value::HOLE {
                    let requests = world.mem.get(tasks::of(&self.interpreter, &world.mem)).open;
                    return Rest::Waits {
                        requests,
                        time: None,
                    };
                }
                world.mem.edit(page).pauses = Ref::NONE;
                machine::answer(&mut world.stack, Value::UNDEFINED);
            }
            if world.mem.get(page).written != Value::HOLE {
                let page = world.mem.edit(page);
                let (parser, text) = (page.parser, std::mem::take(&mut page.written));
                // A parser that waits for a script reads nothing before it ran: the text stands ready, and the writer goes on.
                let is_blocked = !page.blocks.is_none();
                page.parses = u8::from(!is_blocked);
                Self::put(world, parser, text);
                if is_blocked {
                    machine::answer(&mut world.stack, Value::UNDEFINED);
                }
            }
            let rest = if world.mem.get(page).parses != 0 {
                self.parse(world, work)
            } else if world.stack.size() > 0 {
                self.script(world, work)
            } else {
                self.next(world, work)
            };
            if let Some(rest) = rest {
                return rest;
            }
        }
    }

    fn begin(
        &mut self,
        world: &mut World,
        runs: Runs,
        machine: Machine,
        given: &machine::Operands,
    ) {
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
        let path = of.path;
        self.interpreter
            .begin(&mut world.mem, &mut world.stack, path, machine, given);
    }

    /// Ends what is on the stack, for who comes to what is not built and wants the page to go on with the next.
    pub fn abandon(&mut self, world: &mut World) {
        self.interpreter.stand(&world.mem, Self::path(world));
        while world.stack.size() > 0 {
            world.stack.pop(&world.mem);
        }
        let page = world.anchor::<Page>();
        let of = world.mem.edit(page);
        let (parser, running) = (of.parser, of.running);
        (of.parses, of.running, of.pauses) = (0, Ref::NONE, Ref::NONE);
        // A script whose turn is next keeps its insertion point.
        let waits = !world.mem.get(page).ended.is_none();
        while !waits && Parser::has_insertion_point(&world.mem, parser) {
            Parser::script_ran(&mut world.mem, parser);
        }
        script::abandoned(&self.interpreter, &mut world.mem, running);
        custom_elements::abandoned(&self.interpreter, &mut world.mem);
        if let Some(held) = Parser::held(&world.mem, parser).some() {
            let html = markup::html(&mut self.interpreter);
            html.insert_held(self.store, &mut world.mem, parser, held);
        }
    }

    /// Takes up what comes next, with nothing on the stack.
    fn next(&mut self, world: &mut World, work: &mut Work) -> Option<Rest> {
        let page = world.anchor::<Page>();
        if let Some(ended) = world.mem.get(page).ended.some() {
            world.mem.edit(page).ended = Ref::NONE;
            return self.prepare(world, ended);
        }
        let leaving = std::mem::take(&mut world.mem.edit(page).leaving);
        if leaving != 0 {
            let (runs, machine) = if leaving == Leaving::Asks as u32 {
                (Runs::Asks, web(self.store).ask_to_leave)
            } else {
                (Runs::Hides, web(self.store).hide)
            };
            self.begin(world, runs, machine, &operands([]));
            return None;
        }
        let of = world.mem.get(page);
        let (phase, blocks, parser, deferred) = (of.phase, of.blocks, of.parser, of.deferred);
        let all = tasks::of(&self.interpreter, &world.mem);
        let web = web(self.store);
        if phase == Phase::Parses as u16 {
            if blocks.is_none() {
                return self.parse(world, work);
            }
            if let Some(rest) = self.scout(world, work, parser) {
                return Some(rest);
            }
            if world.mem.get(blocks).answer != Value::HOLE && world.mem.get(all).blocking == 0 {
                world.mem.edit(page).blocks = Ref::NONE;
                Parser::script_runs(&mut world.mem, parser);
                self.execute(world, blocks, Runs::Script);
                return None;
            }
        } else if phase == Phase::Deferred as u16 {
            match world.mem.get(all).deferred.get(&world.mem, deferred as u32) {
                Some(next) => {
                    let next = request::request(next);
                    let is_free = world.mem.get(all).blocking == 0;
                    if world.mem.get(next).answer != Value::HOLE && is_free {
                        world.mem.edit(page).deferred = deferred + 1.0;
                        self.execute(world, next, Runs::Task);
                        return None;
                    }
                }
                None => {
                    tasks::queue(&self.interpreter, &mut world.mem, web.content_loaded, []);
                    world.mem.edit(page).phase = Phase::Loads as u16;
                }
            }
        }
        let is_free = !world.mem.get(all).delays_load();
        if world.mem.get(page).phase == Phase::Loads as u16 && is_free {
            let complete = Value::int(Ready::Complete as i32);
            tasks::queue(&self.interpreter, &mut world.mem, web.becomes, [complete]);
            world.mem.edit(page).phase = Phase::Done as u16;
        }
        self.task(world)
    }

    /// Begins the next task, or says that there is none now.
    fn task(&mut self, world: &mut World) -> Option<Rest> {
        let page = world.anchor::<Page>();
        rendering::wake(&self.interpreter, &mut world.mem);
        let due = tasks::due(&self.interpreter, &mut world.mem);
        let requests = world.mem.get(tasks::of(&self.interpreter, &world.mem)).open;
        if due.is_none_or(|due| due > 0.0) {
            if due.is_none() && requests == 0 {
                return Some(Rest::Done);
            }
            if due.is_none() || world.mem.get(page).waited == 0 {
                world.mem.edit(page).waited = 1;
                return Some(Rest::Waits {
                    requests,
                    time: due,
                });
            }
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
    fn parse(&mut self, world: &mut World, work: &mut Work) -> Option<Rest> {
        let parser = Self::parser(world);
        if let Some(rest) = self.scout(world, work, parser) {
            return Some(rest);
        }
        let html = markup::html(&mut self.interpreter);
        let rest = html.parse(self.store, &mut world.mem, parser, work);
        for new in Parser::take_made(&mut world.mem, parser) {
            element::made(&mut self.interpreter, &mut world.mem, new);
        }
        match rest {
            renderer_html::Rest::Quantum => Some(Rest::Quantum),
            renderer_html::Rest::Full => Some(Rest::Full),
            renderer_html::Rest::Script(node) => self.prepare(world, node),
            renderer_html::Rest::Custom => {
                self.construct(world, parser);
                None
            }
            renderer_html::Rest::Input if world.stack.size() > 0 => {
                // HTML §8.4.3 document.write(): all that was written is read, and the script goes on.
                self.go_back(world);
                None
            }
            // Only a script writes more of it, or closes it.
            renderer_html::Rest::Input if self.opened(world) == Opened::Waits as u16 => {
                self.task(world)
            }
            renderer_html::Rest::Input => {
                let due = tasks::due(&self.interpreter, &mut world.mem);
                if due.is_some_and(|due| due <= 0.0) {
                    return self.task(world);
                }
                Some(Rest::Input)
            }
            // The script that closed it, or wrote the last of it, goes on.
            renderer_html::Rest::Done if world.stack.size() > 0 => {
                let all = tasks::of(&self.interpreter, &world.mem);
                world.mem.edit(all).opened = Opened::Read as u16;
                self.go_back(world);
                None
            }
            renderer_html::Rest::Done => {
                let page = world.anchor::<Page>();
                world.mem.edit(page).phase = Phase::Deferred as u16;
                let given = operands([Value::int(Ready::Interactive as i32)]);
                self.begin(world, Runs::Task, web(self.store).becomes, &given);
                None
            }
        }
    }

    /// The parser that reads ahead goes first, and has what it finds asked for. None once it has read what there is.
    fn scout(&mut self, world: &mut World, work: &mut Work, parser: Ref<Parser>) -> Option<Rest> {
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
        let (parser, runs) = (world.mem.get(page).parser, world.mem.get(page).runs);
        let is_left = [Runs::Asks, Runs::Hides, Runs::Left].iter();
        let is_left = is_left.map(|of| *of as u16).any(|of| of == runs);
        if is_left || Parser::has_insertion_point(&world.mem, parser) {
            return;
        }
        reopen::empty(&mut self.interpreter, &mut world.mem);
        let start = Start {
            document: world.mem.get(page).document,
            scripting: true,
            keeps_mode: false,
            shadow_roots: true,
        };
        let parser = Parser::new(&mut world.mem, start);
        let of = world.mem.edit(page);
        (of.parser, of.blocks, of.deferred) = (parser, Ref::NONE, 0.0);
        of.phase = Phase::Parses as u16;
    }

    /// `document.close()` closes the input of the parser that a script made, or says how far the end came: see `reopen`.
    fn closes(&mut self, world: &mut World, how: Ended) {
        let page = world.anchor::<Page>();
        let of = world.mem.get(page);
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
        world.mem.edit(page).phase = phase as u16;
        machine::answer(&mut world.stack, Value::UNDEFINED);
    }

    /// The parser met the end of a script element, whose text runs now, later or not at all. HTML §13.2.6.4.8 The "text" insertion
    /// mode: microtasks come first, unless a script writes it.
    fn prepare(&mut self, world: &mut World, node: Ref<Node>) -> Option<Rest> {
        let page = world.anchor::<Page>();
        let parser = Self::parser(world);
        let is_nested = world.stack.size() > 0;
        if !is_nested && self.interpreter.has_jobs(&world.mem) {
            world.mem.edit(page).ended = node;
            self.begin(world, Runs::Jobs, web(self.store).checkpoint, &operands([]));
            return None;
        }
        match script::prepare(&mut self.interpreter, &mut world.mem, node, true) {
            Prepared::Nothing => Parser::script_ran(&mut world.mem, parser),
            // HTML §4.12.1.1: a script of the page's own markup waits for the style sheets before it.
            Prepared::Runs(source, of)
                if !is_nested && of != Value::NULL && self.waits_for_style(world) =>
            {
                Parser::script_ran(&mut world.mem, parser);
                world.mem.edit(page).blocks =
                    script::waiting(&self.interpreter, &mut world.mem, node, source);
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
                Parser::script_ran(&mut world.mem, parser);
                world.mem.edit(page).blocks = request;
                if is_nested {
                    self.go_back(world);
                }
            }
        }
        None
    }

    /// The parser met an element that a script defined, whose constructor runs before it goes on.
    fn construct(&mut self, world: &mut World, parser: Ref<Parser>) {
        let is_nested = world.stack.size() > 0;
        if is_nested {
            Parser::element_runs(&mut world.mem, parser);
        }
        let parser = Value::handle::<{ tag::STATE }, _>(parser);
        let given = operands([parser, Value::boolean(is_nested)]);
        let machine = web(self.store).parsed;
        let page = world.anchor::<Page>();
        world.mem.edit(page).parses = 0;
        if is_nested {
            let path = Self::path(world);
            self.interpreter
                .begin(&mut world.mem, &mut world.stack, path, machine, &given);
        } else {
            self.begin(world, Runs::Custom, machine, &given);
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
                self.renew(world, text);
                None
            }
            interpret::Rest::Done(asks) if world.mem.get(page).runs == Runs::Asks as u16 => {
                Some(Rest::MayLeave(asks == Value::TRUE))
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
                let checkpoint = web(self.store).checkpoint;
                if runs == Runs::Task as u16 || runs == Runs::Address as u16 {
                    self.begin(world, Runs::Jobs, checkpoint, &operands([]));
                } else if runs == Runs::Script as u16 {
                    let parser = Self::parser(world);
                    Parser::script_ran(&mut world.mem, parser);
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
                let parser = Self::parser(world);
                Parser::script_ran(&mut world.mem, parser);
                world.mem.edit(page).parses = 1;
                None
            }

            interpret::Rest::Host {
                call: Name::WRITE,
                value,
                ..
            } => {
                let takes = |pages: &Self, world: &World| {
                    Parser::has_insertion_point(&world.mem, Self::parser(world))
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
                let parser = Self::parser(world);
                let written = example(&world.mem, value).filter(|v| text::is_text(*v));
                let text = written.expect("document.write() gives its arguments as one text");
                world.mem.edit(page).written = text;
                self.asks_writes.then_some(Rest::Write {
                    sink: Name::WRITE,
                    parser,
                    text,
                })
            }
            interpret::Rest::Host { call, value, .. } => {
                if let Some(request) = exchange::paused(self.store, call, value) {
                    world.mem.edit(page).pauses = request;
                    return None;
                }
                machine::answer(&mut world.stack, Value::UNDEFINED);
                if let Some(by) = By::told(self.store, call, value) {
                    return Some(Rest::Acts(by));
                }
                if let Some(text) = history::asked(&world.mem, value) {
                    let member = call;
                    return self.asks_writes.then_some(Rest::Goes { member, text });
                }
                if let Some((parser, text)) = markup::asked(&world.mem, value) {
                    let sink = call;
                    return self
                        .asks_writes
                        .then_some(Rest::Write { sink, parser, text });
                }
                Some(Rest::Fired(value))
            }
            rest => Some(Rest::Script(rest)),
        }
    }
}
