//! HTML §8.1.7 Event loops: the tasks of a window that wait for their turn, in the order of their time and among those of one time
//! in the order they were queued. A task is a machine and its operands. Who runs the page takes the next (`next`), lets it end,
//! and has the microtasks run behind it (`target::checkpoint`).
//!
//! Time is the path's own: it stands still while nothing asks for it, and goes on to the next task when no other is left.

use crate::animation;
use crate::document;
use crate::event;
use crate::fonts;
use crate::fragment::Why;
use crate::frames::{self, Frame};
use crate::given::Given;
use crate::import_map::ImportMap;
use crate::load_timing::{self, Part};
use crate::member::{Built, does, thread, web};
use crate::pace::Pace;
use crate::performance;
use crate::platform;
use crate::refresh;
use crate::rendering::{self, Frames};
use crate::reopen::Opened;
use crate::request::{self, Request, Use};
use crate::security_policy;
use crate::shown;
use crate::visit::{self, Happened};
use crate::vitals::Vitals;
use crate::window;
use crate::worker;
use renderer_dom::node::Node;
use renderer_heap::{List, Mem, Ref, Value, record};
use renderer_idl::Home;
use renderer_js::builtins::promise;
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, Machine, Next, OPERANDS, OWN, Operands, Step, operands};
use renderer_js::map::Map;
use renderer_js::object::{ObjectValue, Row, tag};
use renderer_js::realm::{Intrinsic, Realm};
use renderer_js::store::Store;
use renderer_js::text;

record! {
    /// A task, or the next turn of a timer.
    pub struct Task = 47 {
        /// HTML §8.7 Timers, the "timer nesting level", and the timer's number.
        nesting: u16,
        id: u32,
        /// When it is due, in the milliseconds of the path's clock, and its place among all tasks that were queued.
        due: f64,
        order: f64,
        /// What a timer that repeats waits between its turns, or less than 0.
        every: f64,
        /// The machine's number, or a hole for a timer that was cleared.
        machine: Value,
        given: Ref<Row>,
    }
}

record! {
    /// What waits in a window.
    pub struct Loop = 48 {
        /// The nesting level of the timer that runs, or 0.
        nesting: u16,
        /// How many documents of its frames wait, which delays the load event.
        pub frames_open: u32,
        /// When the window's time began, in milliseconds since 1970: see `leads`.
        start: f64,
        /// The last number of a timer, and that of an idle callback.
        last_timer: u32,
        last_idle: u32,
        /// `Task`s as a heap: none is before the one at half its place.
        waiting: List<Value>,
        /// The timers that have a turn to come, by their numbers, or none yet.
        timers: Ref<Map>,
        pub frames: Ref<Frames>,
        pub vitals: Ref<Vitals>,
        /// Once a call was made that nobody made, see `uncalled`: what it gave, a hole until it returned, and then what was in `waiting` before.
        called: Ref<Row>,
        /// The same of requestIdleCallback(), whose tasks have one turn.
        idles: Ref<Map>,
        /// HTML §3.1.3 "load timing info", as `load_timing` has it.
        pub times: Ref<Row>,
        /// HTML §8.1.3.3 "module map": the module scripts by their addresses, once there is one, and
        /// what `module::runs` notes of classic ones.
        pub modules: Ref<Map>,
        /// HTML §8.1.5.3 "import map", once there is one or a specifier was resolved.
        pub import_map: Ref<ImportMap>,
                        /// Those that were asked for ahead of their elements, and that none has taken yet: see `scan`.
        pub ahead: List<Value>,
        /// The document that is read ahead, and the address that its texts are relative to.
        pub scouted: Ref<Node>,
        pub scouted_base: Value,
        /// Where scripts go that ask for no address, as `leave` has them, and nobody was told yet.
        leaves: List<Value>,
        /// Those of `Use::Deferred` and of `Use::Ordered` whose script did not run yet.
        pub deferred: List<Value>,
        pub ordered: List<Value>,
        /// HTML §4.12.1.1 "currentScript object", or null.
        pub script: Value,
        /// How many scripts will run as soon as they can, and how many images wait, with the task that looks for more of them:
        /// what delays the load event.
        pub scripts: u32,
        pub images: u32,
        /// How many style sheets wait, which delays the load event, and for how many of them a script of the parser waits.
        pub sheets: u32,
        pub blocking: u32,
        /// HTML §3.1.6 "render-blocking element set": how many of those also stand before the body.
        rendering: u32,
        /// Whether a sheet that a script of the parser waits for stands in the body, for which the parser itself waits: see `sheets::halts`.
        pub halts: u16,
        /// The referrer policy that a meta element of the document that is read ahead stated, as `referrer` numbers them, or 0.
        pub scouted_policy: u8,
        /// Whether the timer that runs was set aside with what waited.
        is_aside: u8,
        /// The requests of sheets by their addresses, once there is one, and those of elements whose sheets import others: see `imports`.
        pub imports: Ref<Map>,
        pub importers: List<Value>,
        /// HTML §8.4.3 "ignore-destructive-writes counter".
        pub keeps: u32,
        /// HTML §3.1.3 "document readiness", a `Ready`.
                        pub ready: u16,
        /// Whether a script opened the document, an `Opened`.
        pub opened: u16,
        /// Whether its `load` or its `pageshow` is being fired, and whether a script opened it meanwhile: it fires none of them then, nor `load` at
        /// its frame, as Chrome 159's Document::open has it by its LoadEventProgress.
        fires_load: u32,
        pub skips_load: u32,

    }
}

impl Loop {
    /// A script opens the document again.
    pub fn is_opened(&mut self) {
        (self.ready, self.opened) = (Ready::Loading as u16, Opened::Waits as u16);
        self.deferred = List::default();
        self.skips_load = self.fires_load;
    }

    /// A style sheet is asked for.
    pub fn sheet_begins(&mut self, purpose: Use) {
        self.sheets += 1;
        self.blocking += u32::from(purpose != Use::Style);
        self.rendering += u32::from(purpose == Use::RenderBlockingStyle);
    }

    /// It is there, or nobody waits for it any more.
    pub fn sheet_ends(&mut self, purpose: Use) {
        self.sheets -= 1;
        self.blocking -= u32::from(purpose != Use::Style);
        self.rendering -= u32::from(purpose == Use::RenderBlockingStyle);
    }

    /// HTML §13.2.7 step 8: whether something delays the load event.
    pub fn delays_load(&self) -> bool {
        self.scripts != 0 || self.images != 0 || self.sheets != 0 || self.frames_open != 0
    }
}

/// Milliseconds from one frame to the next, 60 times a second.
pub const FRAME: f64 = 1000.0 / 60.0;

/// HTML §3.1.3 "current document readiness".
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u32)]
pub enum Ready {
    Loading = 0,
    Interactive,
    Complete,
}

/// HTML §3.1.6 "render-blocked": no frame comes and nothing is shown.
///
/// Residual. Not covered: `blocking="render"` of a script or a style, and the time behind which Chrome shows a page all the same. The next
/// diff counts the first with the sheets. Absence shows as: a page that is seen before the script that it holds its picture up for.
pub fn is_render_blocked(interpreter: &Interpreter<'_>, mem: &Mem) -> bool {
    let of = mem.get(of(interpreter, mem));
    let is_before_body = || document::body(mem, window::document(interpreter, mem)).is_none();
    of.rendering != 0 || of.ready == Ready::Loading as u16 && is_before_body()
}

/// Whether the page's document has been read to its end.
pub fn is_parsed(interpreter: &Interpreter<'_>, mem: &mut Mem) -> bool {
    let all = of(interpreter, mem);
    mem.get(all).ready != Ready::Loading as u16
}

impl Ready {
    pub fn text(of: u32) -> &'static str {
        ["loading", "interactive", "complete"][of as usize]
    }
}

/// The loop of a new window, whose time begins now.
pub fn new(interpreter: &Interpreter<'_>, mem: &mut Mem) -> Ref<Loop> {
    let times = load_timing::new(interpreter.store, mem);
    let start = time(interpreter, mem);
    let (pace, _) = mem.make::<Pace>(0);
    let (frames, new) = mem.make::<Frames>(0);
    new.pace = pace;
    let (vitals, _) = mem.make::<Vitals>(0);
    let (r, new) = mem.make::<Loop>(0);
    (new.script, new.times, new.start) = (Value::NULL, times, start);
    new.scouted_base = Value::HOLE;
    (new.frames, new.vitals) = (frames, vitals);
    r
}

/// The time of a new window began so many milliseconds before now, with the navigation that led to its document.
pub fn leads(mem: &mut Mem, r: Ref<Loop>, lead: f64) {
    mem.edit(r).start -= lead;
}

/// The time of the window begins now.
pub fn starts(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Loop>) {
    mem.edit(r).start = time(interpreter, mem);
}

/// The window of this loop shows another document from now on, which is not loaded: nothing of the load of the one before counts.
pub fn begins_again(store: &Store, mem: &mut Mem, r: Ref<Loop>) {
    let times = load_timing::new(store, mem);
    let of = mem.edit(r);
    (of.times, of.ready, of.opened) = (times, Ready::Loading as u16, 0);
    (of.deferred, of.ordered) = (List::default(), List::default());
    (of.modules, of.import_map) = (Ref::NONE, Ref::NONE);
    let frames = of.frames;
    mem.edit(frames).images = Ref::NONE;
}

/// Milliseconds since the window's time began.
pub fn now(interpreter: &Interpreter<'_>, mem: &Mem) -> f64 {
    time(interpreter, mem) - origin(interpreter, mem)
}

/// What the person's clock shows, in milliseconds since 1970 where they are.
pub fn local(interpreter: &Interpreter<'_>, mem: &Mem) -> f64 {
    let now = time(interpreter, mem);
    now + interpreter.person.offset(now)
}

/// High Resolution Time §4 "time origin", in milliseconds since 1970.
pub fn origin(interpreter: &Interpreter<'_>, mem: &Mem) -> f64 {
    mem.get(of(interpreter, mem)).start
}

fn task(v: Value) -> Ref<Task> {
    v.as_handle::<{ tag::STATE }, _>().expect("a task")
}

pub fn of(interpreter: &Interpreter<'_>, mem: &Mem) -> Ref<Loop> {
    mem.get(window::window(interpreter, mem)).tasks
}

/// Whether the task at `a` of the heap comes before the one at `b`.
fn is_before(mem: &Mem, a: Value, b: Value) -> bool {
    let (a, b) = (mem.get(task(a)), mem.get(task(b)));
    (a.due, a.order) < (b.due, b.order)
}

fn push(mem: &mut Mem, r: Ref<Loop>, new: Value) {
    let waiting = std::mem::take(&mut mem.edit(r).waiting).push(mem, new);
    let mut at = waiting.len() - 1;
    while at > 0 {
        let above = (at - 1) / 2;
        let other = waiting.get(mem, above).expect("inside the heap");
        if !is_before(mem, new, other) {
            break;
        }
        waiting.set(mem, at, other);
        waiting.set(mem, above, new);
        at = above;
    }
    mem.edit(r).waiting = waiting;
}

fn pop(mem: &mut Mem, r: Ref<Loop>) -> Option<Value> {
    let waiting = *mem.get(r).waiting;
    let first = waiting.get(mem, 0)?;
    let count = waiting.len() - 1;
    let last = waiting.get(mem, count).expect("inside the heap");
    waiting.set(mem, 0, last);
    let waiting = std::mem::take(&mut mem.edit(r).waiting).cut(mem, count);
    let mut at = 0;
    loop {
        let below = [2 * at + 1, 2 * at + 2];
        let mut least = at;
        for place in below.into_iter().filter(|place| *place < count) {
            let get = |i| waiting.get(mem, i).expect("inside the heap");
            if is_before(mem, get(place), if least == at { last } else { get(least) }) {
                least = place;
            }
        }
        if least == at {
            break;
        }
        let other = waiting.get(mem, least).expect("inside the heap");
        waiting.set(mem, at, other);
        waiting.set(mem, least, last);
        at = least;
    }
    mem.edit(r).waiting = waiting;
    Some(first)
}

/// Has the path's clock show no less than the person's, where one has the page before them.
pub fn catches_up(interpreter: &Interpreter<'_>, mem: &mut Mem) {
    if time(interpreter, mem) < interpreter.real {
        mem.edit(interpreter.path).time = interpreter.real;
    }
}

/// What its clock shows, in milliseconds since 1970.
pub fn time(interpreter: &Interpreter<'_>, mem: &Mem) -> f64 {
    mem.get(interpreter.path).time
}

/// A task that is due now, by the clock of who queues it, and that is not queued before `release`.
pub fn hold<const N: usize>(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    machine: Machine,
    given: [Value; N],
) -> Value {
    let r = make(mem, machine, given);
    mem.edit(r).due = time(interpreter, mem);
    Value::handle::<{ tag::STATE }, _>(r)
}

/// Queues it behind what waits, no sooner than its receiver's clock shows.
pub fn release(interpreter: &Interpreter<'_>, mem: &mut Mem, held: Value) {
    let r = task(held);
    let delay = mem.get(r).due - time(interpreter, mem);
    wait(interpreter, mem, r, delay.max(0.0));
}

fn wait(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Task>, delay: f64) {
    wait_at(interpreter, mem, r, delay, 0.0);
}

/// What is added to the order of a task that comes behind all others of its time.
const LAST: f64 = 1e15;

fn wait_at(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Task>, delay: f64, behind: f64) {
    let all = of(interpreter, mem);
    let due = time(interpreter, mem) + delay;
    let site = window::site(interpreter, mem);
    let order = mem.get(site).order + 1.0;
    mem.edit(site).order = order;
    let order = order + behind;
    let new = mem.edit(r);
    (new.due, new.order) = (due, order);
    push(mem, all, Value::handle::<{ tag::STATE }, _>(r));
}

/// Where a task stands among those that are due at the same time: Prioritized Task Scheduling §2.4 "effective priority".
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Turn {
    Blocking,
    /// Behind those, and ahead of the others.
    Yields,
    Visible,
    Background,
}

/// Queues a task that has its turn by a priority.
pub fn queue_by<const N: usize>(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    machine: Machine,
    given: [Value; N],
    delay: f64,
    turn: Turn,
) {
    let r = make(mem, machine, given);
    let behind = match turn {
        Turn::Blocking => -LAST,
        Turn::Yields => -LAST / 2.0,
        Turn::Visible => 0.0,
        Turn::Background => LAST / 2.0,
    };
    wait_at(interpreter, mem, r, delay, behind);
}

/// Queues a task of what a person does, which has its turn before all others: HTML §8.1.7.1 has the task source of user interaction as the one
/// whose tasks a browser may take first, and Chrome does.
pub fn queue_of_person<const N: usize>(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    machine: Machine,
    given: [Value; N],
) -> Value {
    let r = make(mem, machine, given);
    wait_at(interpreter, mem, r, -LAST, -LAST);
    Value::handle::<{ tag::STATE }, _>(r)
}

/// Whether the next task is one of those, or ahead of the others in another way.
pub fn is_first(due: f64) -> bool {
    due < -LAST / 2.0
}

/// "Queue a global task", which runs the machine on these operands, and what stands for it: `cancel` takes it back.
pub fn queue<const N: usize>(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    machine: Machine,
    given: [Value; N],
) -> Value {
    queue_later(interpreter, mem, machine, given, 0.0)
}

/// Takes a task back that did not run yet, and says which operand it had at this place. `None` for a hole, which is no task.
pub fn cancel(mem: &mut Mem, task: Value, place: u32) -> Option<Value> {
    let r = task.as_handle::<{ tag::STATE }, Task>()?;
    mem.edit(r).machine = Value::HOLE;
    mem.get(mem.get(r).given).cells.get(mem, place)
}

/// Takes all tasks of this machine back that wait in the window whose realm runs.
pub fn drops(interpreter: &Interpreter<'_>, mem: &mut Mem, machine: Machine) {
    let waiting = *mem.get(of(interpreter, mem)).waiting;
    let number = Value::int(machine.number());
    for r in Vec::from_iter(waiting.iter(mem)) {
        if mem.get(task(r)).machine == number {
            mem.edit(task(r)).machine = Value::HOLE;
        }
    }
}

/// A task of the realm, which may be another agent's, so many milliseconds from now by the clock of who queues it: `Interpreter::later`.
pub fn later(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    realm: Ref<Realm>,
    (machine, given): (Machine, Value),
    delay: f64,
) {
    let held = hold(interpreter, mem, machine, [given]);
    mem.edit(task(held)).due += delay;
    frames::within(interpreter, mem, realm, |interpreter, mem| {
        release(interpreter, mem, held);
    });
}

/// The same after so many milliseconds.
pub fn queue_later<const N: usize>(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    machine: Machine,
    given: [Value; N],
    delay: f64,
) -> Value {
    let r = make(mem, machine, given);
    wait(interpreter, mem, r, delay);
    Value::handle::<{ tag::STATE }, _>(r)
}

fn make<const N: usize>(mem: &mut Mem, machine: Machine, given: [Value; N]) -> Ref<Task> {
    let given = List::default().extend(mem, given);
    let given = Row::of(mem, given);
    let (r, new) = mem.make::<Task>(0);
    (new.machine, new.given, new.every) = (Value::int(machine.number()), given, -1.0);
    r
}

/// All that waits in the window waits until it is taken up again, whenever it is due. For a path on which something is done to the page that
/// nobody does, and which is there for what comes of that.
pub fn sets_aside(interpreter: &Interpreter<'_>, mem: &mut Mem) {
    let r = of(interpreter, mem);
    // Another such call may be what this one stands behind.
    takes_up(interpreter, mem);
    let waiting = std::mem::take(&mut mem.edit(r).waiting);
    let mut called = List::default().push(mem, Value::HOLE);
    for at in 0..waiting.len() {
        let task = waiting.get(mem, at).expect("inside the heap");
        called = called.push(mem, task);
    }
    let called = Row::of(mem, called);
    let all = mem.edit(r);
    all.called = called;
    all.is_aside = u8::from(all.nesting > 0);
}

pub fn takes_up(interpreter: &Interpreter<'_>, mem: &mut Mem) {
    let r = of(interpreter, mem);
    let row = mem.get(r).called;
    if row.is_none() {
        return;
    }
    let called = *mem.get(row).cells;
    for at in 1..called.len() {
        let task = called.get(mem, at).expect("inside the list");
        push(mem, r, task);
    }
    let called = std::mem::take(&mut mem.edit(row).cells).cut(mem, 1);
    mem.edit(row).cells = called;
}

/// Such a call gave this.
pub fn gave(interpreter: &Interpreter<'_>, mem: &mut Mem, v: Value) {
    let called = *mem.get(mem.get(of(interpreter, mem)).called).cells;
    called.set(mem, 0, v);
}

/// What it gave, if it did.
pub fn has_given(interpreter: &Interpreter<'_>, mem: &Mem) -> Option<Value> {
    let called = *mem.get(mem.get(of(interpreter, mem)).called).cells;
    called.get(mem, 0).filter(|v| *v != Value::HOLE)
}

/// Whether what it gave is a promise that is not settled.
pub fn is_owed(interpreter: &Interpreter<'_>, mem: &Mem) -> bool {
    let called = *mem.get(mem.get(of(interpreter, mem)).called).cells;
    let is_pending = |v| promise::is_promise(mem, v) && promise::is_pending(mem, v);
    called.get(mem, 0).is_some_and(is_pending)
}

/// When the next task is due, or none if none waits.
pub fn due(interpreter: &Interpreter<'_>, mem: &mut Mem) -> Option<f64> {
    place(interpreter, mem).map(|(due, _)| due - time(interpreter, mem))
}

/// When the next task is due by the path's clock, and where it stands among all of that time.
pub fn place(interpreter: &Interpreter<'_>, mem: &mut Mem) -> Option<(f64, f64)> {
    let r = of(interpreter, mem);
    loop {
        let first = task(mem.get(r).waiting.get(mem, 0)?);
        if mem.get(first).machine != Value::HOLE {
            return Some((mem.get(first).due, mem.get(first).order));
        }
        pop(mem, r);
    }
}

/// The task whose turn it is: its machine and the operands. The clock goes on to its time.
pub fn next(interpreter: &Interpreter<'_>, mem: &mut Mem) -> Option<(Machine, Operands)> {
    due(interpreter, mem)?;
    let r = of(interpreter, mem);
    let first = task(pop(mem, r).expect("a task waits"));
    let of = mem.get(first);
    let (machine, due, cells) = (of.machine, of.due, *mem.get(of.given).cells);
    let path = interpreter.path;
    let now = mem.get(path).time;
    mem.edit(path).time = now.max(due);
    let mut given = [Value::HOLE; OPERANDS];
    for (i, cell) in given.iter_mut().enumerate() {
        *cell = cells.get(mem, i as u32).unwrap_or(Value::HOLE);
    }
    let machine = machine.as_int().expect("a machine's number");
    Some((Machine::of(machine), given))
}

/// HTML §8.10 Animation frames, which a window has and a dedicated worker.
pub const FRAMES: &[Built] = &[
    does("requestAnimationFrame", |call| {
        let callback = call.given(0);
        let r = rendering::of(call.interpreter, call.mem);
        let id = call.mem.get(r).last + 1;
        let pair = [Value::number(f64::from(id)), callback];
        let frames = std::mem::take(&mut call.mem.edit(r).callbacks).extend(call.mem, pair);
        let all = call.mem.edit(r);
        (all.last, all.callbacks) = (id, frames);
        rendering::ask(call.interpreter, call.mem);
        Ok(Value::number(f64::from(id)))
    }),
    does("cancelAnimationFrame", |call| {
        let id = call.given(0);
        let frames = *call
            .mem
            .get(rendering::of(call.interpreter, call.mem))
            .callbacks;
        let found = (0..frames.len())
            .step_by(2)
            .find(|i| frames.get(call.mem, *i) == Some(id));
        if let Some(found) = found {
            frames.set(call.mem, found + 1, Value::HOLE);
        }
        Ok(Value::UNDEFINED)
    }),
];

pub const TIMERS: &[Built] = &[
    does("setTimeout", |call| start(call, false)),
    does("setInterval", |call| start(call, true)),
    does("clearTimeout", clear),
    does("clearInterval", clear),
    does("queueMicrotask", |call| {
        let callback = call.given(0);
        call.interpreter.queue_microtask(call.mem, callback);
        Ok(Value::UNDEFINED)
    }),
    does("reportError", |call| {
        let given = operands([call.given(0)]);
        Err(Stop::Run(web(call.interpreter.store).report, given))
    }),
    does("requestIdleCallback", |call| {
        let callback = call.given(0);
        let machine = web(call.interpreter.store).idle;
        let all = of(call.interpreter, call.mem);
        let own = call.mem.edit(all);
        own.last_idle += 1;
        let id = Value::number(own.last_idle.into());
        let r = make(call.mem, machine, [callback, id]);
        if call.mem.get(all).idles.is_none() {
            let new = Map::new(call.mem);
            call.mem.edit(all).idles = new;
        }
        let idles = call.mem.get(all).idles;
        let me = Value::handle::<{ tag::STATE }, _>(r);
        Map::add(call.interpreter.store, call.mem, idles, id, me, Value::HOLE);
        // Behind all that is due by now, since the time stands still until that is done.
        wait_at(call.interpreter, call.mem, r, 0.0, LAST);
        Ok(id)
    }),
    does("cancelIdleCallback", |call| {
        let idles = call.mem.get(of(call.interpreter, call.mem)).idles;
        if let Some(found) = numbered(call.interpreter, call.mem, idles, call.given(0)) {
            call.mem.edit(task(found)).machine = Value::HOLE;
        }
        Ok(Value::UNDEFINED)
    }),
];

/// Takes the one of this number out of these, if it is there.
fn numbered(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    all: Ref<Map>,
    id: Value,
) -> Option<Value> {
    let (all, store) = (all.some()?, interpreter.store);
    let at = Map::find(store, mem, all, Value::number(id.as_number()?))?;
    let found = Map::entry(mem, all, at)?.value;
    Map::remove(store, mem, all, at);
    Some(found)
}

/// requestIdleCallback §4.2 "invoke idle callbacks algorithm", for the one callback in `A`, whose number is in `B`.
pub fn idle(s: &mut Step<'_, '_>) -> Next {
    const GOT: usize = OWN;
    const THREW: i32 = 2;
    match s.stage() {
        0 => {
            let idles = s.mem.get(of(s.interpreter, s.mem)).idles;
            numbered(s.interpreter, s.mem, idles, s.at(B));
            let end = time(s.interpreter, s.mem) + 50.0;
            let next = due(s.interpreter, s.mem);
            let next = next.map(|next| time(s.interpreter, s.mem) + next);
            let end = Value::number(next.map_or(end, |next| next.min(end)));
            let deadline = platform::make(s.interpreter, s.mem, Home::IdleDeadline, end);
            s.catch_at(THREW);
            let callback = s.at(A);
            s.call(
                callback,
                Value::UNDEFINED,
                &[Value::object(deadline)],
                GOT,
                1,
            )
        }
        THREW => {
            let thrown = s.caught();
            s.run(web(s.interpreter.store).report, [thrown], GOT, 1)
        }
        _ => Next::Return(Value::UNDEFINED),
    }
}

/// requestIdleCallback §4.3 The IdleDeadline interface. A callback runs as soon as the page has nothing else to do, so no `timeout`
/// is ever over before.
pub const IDLE: &[Built] = &[
    does("timeRemaining", |call| {
        let this = call.this.as_object().expect("checked by who calls");
        let end = platform::state(call.mem, this).as_number().expect("a time");
        let left = end - call.interpreter.now(call.mem);
        Ok(Value::number(left.max(0.0)))
    }),
    does("didTimeout", |_| Ok(Value::FALSE)),
];

/// HTML §8.7 "timer initialization steps".
fn start(call: &mut Call<'_, '_>, repeats: bool) -> Result<Value, Stop> {
    let handler = call.given(0);
    if text::is_text(handler)
        && security_policy::blocks_eval(call.interpreter, call.mem, handler).is_some()
    {
        return Ok(Value::int(0));
    }
    let delay = call.given(1).as_number().expect("a number was made of it");
    let global = call.interpreter.intrinsic(call.mem, Intrinsic::Global);
    let rest: Vec<Value> = call.arguments.iter().skip(2).copied().collect();
    let rest = List::default().extend(call.mem, rest);
    let rest = Row::value(Row::of(call.mem, rest));
    let machine = web(call.interpreter.store).timer;
    let r = make(
        call.mem,
        machine,
        [Value::HOLE, handler, rest, Value::object(global)],
    );
    let me = Value::handle::<{ tag::STATE }, _>(r);
    let given = *call.mem.get(call.mem.get(r).given).cells;
    given.set(call.mem, 0, me);
    let all = of(call.interpreter, call.mem);
    if call.mem.get(all).timers.is_none() {
        let new = Map::new(call.mem);
        call.mem.edit(all).timers = new;
    }
    let own = call.mem.edit(all);
    own.last_timer += 1;
    let (id, nesting, timers) = (own.last_timer, own.nesting, own.timers);
    let store = call.interpreter.store;
    Map::add(
        store,
        call.mem,
        timers,
        Value::number(id.into()),
        me,
        Value::HOLE,
    );
    let delay = held(delay.max(0.0), nesting);
    let new = call.mem.edit(r);
    (new.id, new.nesting) = (id, nesting.saturating_add(1));
    new.every = if repeats { delay } else { -1.0 };
    let id = f64::from(new.id);
    wait(call.interpreter, call.mem, r, delay);
    Ok(Value::number(id))
}

/// What a timer waits that was set at this nesting level.
fn held(delay: f64, nesting: u16) -> f64 {
    if nesting > 5 { delay.max(4.0) } else { delay }
}

fn clear(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let timers = call.mem.get(of(call.interpreter, call.mem)).timers;
    if let Some(found) = numbered(call.interpreter, call.mem, timers, call.given(0)) {
        call.mem.edit(task(found)).machine = Value::HOLE;
    }
    Ok(Value::UNDEFINED)
}

/// A timer's turn: the timer, its handler, a `Row` of the arguments, and the window.
pub fn timer(s: &mut Step<'_, '_>) -> Next {
    const GOT: usize = OWN;
    const RETURNED: i32 = 1;
    const THREW: i32 = 2;
    let me = task(s.at(A));
    let all = of(s.interpreter, s.mem);
    match s.stage() {
        0 => {
            let nesting = s.mem.get(me).nesting;
            let running = s.mem.edit(all);
            (running.nesting, running.is_aside) = (nesting, 0);
            s.catch_at(THREW);
            let (handler, window) = (s.at(B), s.at(renderer_js::machine::D));
            if text::is_text(handler) {
                let given = [handler, Value::TRUE];
                return s.run(Machine::Evaluate, given, GOT, RETURNED);
            }
            let given = *s.mem.get(s.row(renderer_js::machine::C)).cells;
            let given: Vec<Value> = (0..given.len())
                .filter_map(|i| given.get(s.mem, i))
                .collect();
            s.call(handler, window, &given, GOT, RETURNED)
        }
        THREW => {
            let thrown = s.caught();
            s.run(web(s.interpreter.store).report, [thrown], GOT, RETURNED)
        }
        _ => {
            let running = s.mem.edit(all);
            running.nesting = 0;
            let is_aside = std::mem::take(&mut running.is_aside) != 0;
            let of = s.mem.get(me);
            let (id, every, nesting) = (of.id, of.every, of.nesting);
            if of.machine == Value::HOLE {
                return Next::Return(Value::UNDEFINED);
            }
            if every < 0.0 {
                let timers = s.mem.get(all).timers;
                numbered(s.interpreter, s.mem, timers, Value::number(id.into()));
                return Next::Return(Value::UNDEFINED);
            }
            if is_aside {
                let row = s.mem.get(all).called;
                Row::push(s.mem, row, s.at(A));
                return Next::Return(Value::UNDEFINED);
            }
            s.mem.edit(me).nesting = nesting.saturating_add(1);
            wait(s.interpreter, s.mem, me, held(every, nesting));
            Next::Return(Value::UNDEFINED)
        }
    }
}

/// HTML §8.10 "run the animation frame callbacks".
pub fn callbacks(s: &mut Step<'_, '_>) -> Next {
    /// The callbacks that had asked when the frame began, how many had their turn, and what they are given.
    const ALL: usize = OWN;
    const DONE: usize = OWN + 1;
    const NOW: usize = OWN + 2;
    const GOT: usize = OWN + 3;
    const TURN: i32 = 1;
    const THREW: i32 = 2;
    const RETURNED: i32 = 3;
    match s.stage() {
        0 => {
            let r = rendering::of(s.interpreter, s.mem);
            let now = match worker::of_realm(s.mem, s.interpreter.realm) {
                Some(_) => {
                    rendering::has_come(s.mem, r);
                    performance::now(s.interpreter, s.mem)
                }
                None => animation::told(s.interpreter, s.mem),
            };
            let frames = std::mem::take(&mut s.mem.edit(r).callbacks);
            let all = Row::value(Row::of(s.mem, frames));
            s.set(ALL, all);
            s.set_number(DONE, 0.0);
            s.set_number(NOW, now);
            s.to(TURN)
        }
        TURN => {
            s.catch_no_more();
            let (all, done) = (*s.mem.get(s.row(ALL)).cells, s.number(DONE) as u32);
            let Some(callback) = all.get(s.mem, 2 * done + 1) else {
                return Next::Return(Value::UNDEFINED);
            };
            s.set_number(DONE, f64::from(done + 1));
            if callback == Value::HOLE {
                return Next::More;
            }
            s.catch_at(THREW);
            let now = s.at(NOW);
            s.call(callback, Value::UNDEFINED, &[now], GOT, RETURNED)
        }
        THREW => {
            let thrown = s.caught();
            s.run(web(s.interpreter.store).report, [thrown], GOT, RETURNED)
        }
        _ => {
            s.catch_no_more();
            s.run(web(s.interpreter.store).checkpoint, [], GOT, TURN)
        }
    }
}

/// "Fire an event" of the type at the target in `A`: the type in `B`. A task of its own.
pub fn fire(s: &mut Step<'_, '_>) -> Next {
    let kind = s.at(B).as_name().expect("a type is a name");
    let kind = s
        .interpreter
        .store
        .text(renderer_js::store::Name(kind))
        .to_string();
    let new = event::create(s.interpreter, s.mem, Home::Event, &kind, 0, &[]);
    let outside = Value::int(crate::target::OUTSIDE);
    let given = [Value::object(new), s.at(A), outside];
    s.run_last(web(s.interpreter.store).dispatch, given)
}

/// HTML §7.4.6 "completely loaded": the load event was fired.
pub fn is_loaded(interpreter: &Interpreter<'_>, mem: &Mem) -> bool {
    load_timing::time(interpreter, mem, Part::LOAD[1]).is_some()
}

/// The page goes so many entries on in the session history, to one of another document, or loads its own again where it is none.
/// A frame's own document is loaded by the one around it, and where it goes to another is for who has the person before them alone: see
/// `history::is_joint`.
pub fn leave(interpreter: &mut Interpreter<'_>, mem: &mut Mem, delta: i32) {
    let mut own = frames::current(interpreter, mem);
    if !frames::is_top(interpreter, mem) {
        if delta == 0 {
            return frames::reload(interpreter, mem);
        }
        if !thread(interpreter).notes {
            return;
        }
        while let Some(around) = frames::above(mem, own) {
            own = around;
        }
    }
    let r = mem.get(window::of_realm(mem, mem.get(own).realm)).tasks;
    let leaves = std::mem::take(&mut mem.edit(r).leaves).push(mem, Value::int(delta));
    mem.edit(r).leaves = leaves;
}

/// The first of those that nobody was told of, which now is, with the number of its document.
pub fn left(interpreter: &Interpreter<'_>, mem: &mut Mem) -> Option<(u32, i32)> {
    let mut all = frames::roots(interpreter, mem).into_iter();
    let found = all.find_map(|frame| {
        let Frame { realm, shown, .. } = *mem.get(frame);
        let r = mem.get(window::of_realm(mem, realm)).tasks;
        Some((shown, r, mem.get(r).leaves.get(mem, 0)?))
    });
    let (document, r, first) = found?;
    let leaves = *mem.get(r).leaves;
    let rest: Vec<Value> = (1..leaves.len())
        .filter_map(|i| leaves.get(mem, i))
        .collect();
    let rest = List::default().extend(mem, rest);
    mem.edit(r).leaves = rest;
    Some((document, first.as_int()?))
}

/// The next request that nobody was told of, which now is.
pub fn untold(interpreter: &Interpreter<'_>, mem: &mut Mem) -> Option<Ref<Request>> {
    let r = window::site(interpreter, mem);
    loop {
        let told = mem.get(r).told;
        let next = request::request(mem.get(r).requests.get(mem, told)?);
        mem.edit(r).told = told + 1;
        if request::is_told(mem, next) {
            return Some(next);
        }
    }
}

/// HTML §13.2.7 The end, one step of it at a time: what `A` says, a `Ready`. The document gets readiness and its events. `B`: true where
/// a script waits below, whose jobs wait for it.
pub fn becomes(s: &mut Step<'_, '_>) -> Next {
    const GOT: usize = OWN;
    const SHOWN: i32 = 4;
    const SVGS: i32 = 5;
    const DONE: i32 = 6;
    let (ready, document) = (
        s.at(A).as_int().expect("a readiness") as u32,
        window::document(s.interpreter, s.mem),
    );
    let all = of(s.interpreter, s.mem);
    let send =
        |s: &mut Step<'_, '_>, home, kind, flags, given: &[(&str, Value)], target, how, then| {
            let new = event::create(s.interpreter, s.mem, home, kind, flags, given);
            let is_nested = s.at(B) == Value::TRUE;
            let outside = if is_nested { 0 } else { crate::target::OUTSIDE };
            let how = Value::int(outside | how);
            let dispatch = web(s.interpreter.store).dispatch;
            s.run(dispatch, [Value::object(new), target, how], GOT, then)
        };
    let global = Value::object(s.interpreter.intrinsic(s.mem, Intrinsic::Global));
    let is_complete = ready == Ready::Complete as u32;
    match s.stage() {
        0 => {
            s.mem.edit(all).ready = ready as u16;
            let part = if is_complete {
                Part::COMPLETE
            } else {
                Part::INTERACTIVE
            };
            load_timing::came(s.interpreter, s.mem, part);
            let target = Value::object(document);
            let then = if is_complete { SVGS } else { 1 };
            send(s, Home::Event, "readystatechange", 0, &[], target, 0, then)
        }
        SVGS => {
            let loads = web(s.interpreter.store).svg_loads;
            s.run(loads, [Value::HOLE, s.at(B)], GOT, 1)
        }
        1 if is_complete && s.mem.get(all).skips_load != 0 => s.to(DONE),
        1 if is_complete => {
            s.mem.edit(all).fires_load = 1;
            load_timing::came(s.interpreter, s.mem, Part::LOAD[0]);
            let overrides = crate::target::OVERRIDES;
            send(s, Home::Event, "load", 0, &[], global, overrides, 2)
        }
        // HTML §4.8.5 "iframe load event steps", which the standard queues and Chrome 159 has here.
        2 if frames::container(s.interpreter, s.mem).is_some() => {
            let frame = frames::container(s.interpreter, s.mem).expect("asked just now");
            s.run(Machine::InRealm, frame, GOT, 3)
        }
        2 | 3 => {
            load_timing::came(s.interpreter, s.mem, Part::LOAD[1]);
            performance::is_loaded(s.interpreter, s.mem);
            if frames::is_top(s.interpreter, s.mem) {
                visit::happened(s.interpreter, s.mem, || Happened::Loaded);
            }
            let given = [("persisted", Value::FALSE)];
            let flags = event::flag::BUBBLES | event::flag::CANCELABLE;
            let home = Home::PageTransitionEvent;
            let overrides = crate::target::OVERRIDES;
            send(s, home, "pageshow", flags, &given, global, overrides, SHOWN)
        }
        _ => {
            if s.stage() == SHOWN {
                s.mem.edit(all).fires_load = 0;
            }
            if is_complete {
                refresh::loaded(s.interpreter, s.mem);
                fonts::document_loaded(s.interpreter, s.mem);
            }
            Next::Return(Value::UNDEFINED)
        }
    }
}

/// Has the styles of a document that was read to its end ask for what they name, before its load event: in Chrome 159 Document::FinishedParsing
/// has it styled.
pub fn looks(interpreter: &mut Interpreter<'_>, mem: &mut Mem) {
    if shown::may_ask(interpreter, mem) {
        let all = of(interpreter, mem);
        mem.edit(all).images += 1;
        queue(interpreter, mem, web(interpreter.store).shows, []);
    }
}

pub fn shows(s: &mut Step<'_, '_>) -> Next {
    if let Err(next) = shown::frame(s) {
        return next;
    }
    let all = of(s.interpreter, s.mem);
    s.mem.edit(all).images -= 1;
    Next::Return(Value::UNDEFINED)
}

/// The task that fires DOMContentLoaded. `A`: as `B` of `becomes`.
pub fn content_loaded(s: &mut Step<'_, '_>) -> Next {
    if s.stage() == 1 {
        load_timing::came(s.interpreter, s.mem, Part::LOADED[1]);
        if frames::is_top(s.interpreter, s.mem) {
            visit::happened(s.interpreter, s.mem, || Happened::ContentLoaded);
        }
        crate::service_workers::is_loaded(s.interpreter, s.mem);
        let given = [
            Value::HOLE,
            Value::int(crate::target::OUTSIDE),
            Value::int(Why::Loads as i32),
        ];
        return s.run_last(web(s.interpreter.store).applied, given);
    }
    load_timing::came(s.interpreter, s.mem, Part::LOADED[0]);
    let document = Value::object(window::document(s.interpreter, s.mem));
    let (home, bubbles) = (Home::Event, event::flag::BUBBLES);
    let kind = "DOMContentLoaded";
    let new = event::create(s.interpreter, s.mem, home, kind, bubbles, &[]);
    let is_nested = s.at(A) == Value::TRUE;
    let outside = if is_nested { 0 } else { crate::target::OUTSIDE };
    let outside = Value::int(outside);
    let dispatch = web(s.interpreter.store).dispatch;
    s.run(dispatch, [Value::object(new), document, outside], OWN, 1)
}
