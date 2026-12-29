//! HTML §10 Web workers: a worker is an agent of its own in the world of its page. It has a realm whose global object is no window,
//! an event loop and a clock, and who runs the page gives it a stack (`renderer_page::workers`); the page's `Site` is its own too. What a shared one
//! has beside this is in `shared_worker`.

use crate::address::{self, Resolved};
use crate::body;
use crate::broadcast;
use crate::channel::{self, Kind};
use crate::event;
use crate::exception;
use crate::frames;
use crate::given::Given;
use crate::indexed_db;
use crate::locks;
use crate::member::{Built, NEW, does, steps, web};
use crate::module;
use crate::platform;
use crate::reporting;
use crate::request::{self, Client, Destination, How, Request, Use};
use crate::security_policy;
use crate::service_workers::{
    self,
    scope::{self, Service},
};
use crate::shared_worker::{self, Shared};
use crate::target::{self, OUTSIDE};
use crate::tasks;
use crate::visit::{self, Happened};
use crate::window;
use mime_sniff::MimeType;
use renderer_heap::{List, Mem, Ref, Value, record};
use renderer_idl::{Home, global};
use renderer_js::builtins::atomics::Waiter;
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, C, D, Machine, Next, OWN, Step};
use renderer_js::object::{Object, ObjectValue, Row, tag};
use renderer_js::realm::{Intrinsic, Realm};
use renderer_js::store::Store;
use renderer_js::text;
use renderer_js::unknown::Path;
use url::Url;

record! {
    pub struct Worker = 143 {
        /// A `State`.
        state: u16,
        /// That of its stack.
        pub number: u32,
        /// What of its page's path is its own: its clock, jobs and modules.
        pub path: Ref<Path>,
        pub realm: Ref<Realm>,
        /// The realm that made it, and the Worker object there, or a hole for a shared one.
        owner: Ref<Realm>,
        object: Value,
        /// What a shared one has beside this, or none.
        pub shared: Ref<Shared>,
        /// What a service worker has beside this, or none.
        pub service: Ref<Service>,
        /// The request for its script.
        request: Ref<Request>,
        /// The text of that, or what the graph of a module came to, from when it came until it runs.
        script: Value,
        /// The messages that came before a module ran: §10.2.4, the step "enable outside port's port message queue" is behind that.
        held: List<Value>,
        /// What listeners of `error` threw, until what they heard of is told: by turns a `Row` and a text, as `target::reported` has them.
        pub thrown_beside: List<Value>,
        /// The request that its script stands still for, or none: see `exchange::paused`.
        pub pauses: Ref<Request>,
        /// What it stands still for in `Atomics.wait`, or none.
        pub waits: Ref<Waiter>,
        /// How much work it did, by which it has its turns, and how much it had done as its task began.
        pub work: f64,
        pub began: f64,
        /// 1 while a task of it runs, behind which its jobs do.
        pub runs: u32,
        /// 1 for one whose type is `module`, and 2 once that ran.
        module: u16,
        /// 1 while what its own script threw is reported.
        pub throws: u16,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u16)]
enum State {
    /// Its script comes.
    Comes = 0,
    /// The scripts that its module imports do.
    Loads,
    Runs,
    /// "Closing flag": no further task of it runs.
    Closes,
    Ended,
    /// The same, and nobody hears any more what it said.
    Terminated,
}

pub fn value(r: Ref<Worker>) -> Value {
    Value::handle::<{ tag::STATE }, _>(r)
}

fn at(v: Value) -> Ref<Worker> {
    v.as_handle::<{ tag::STATE }, _>().expect("a worker")
}

/// That of a Worker object.
pub fn of(mem: &Mem, r: Ref<Object>) -> Ref<Worker> {
    at(platform::state(mem, r))
}

/// The workers of the page that have a stack, in the order of its number.
pub fn all(interpreter: &Interpreter<'_>, mem: &Mem) -> Vec<Ref<Worker>> {
    let workers = *mem.get(window::site(interpreter, mem)).workers;
    let workers = workers.iter(mem).filter(|v| *v != Value::HOLE);
    workers.map(at).collect()
}

/// That of the stack of this number.
pub fn of_number(mem: &Mem, realm: Ref<Realm>, number: u32) -> Ref<Worker> {
    let site = mem.get(window::of_realm(mem, realm)).site;
    let found = mem.get(site).workers.get(mem, number - 1);
    at(found.expect("a worker has the stack"))
}

/// The one whose realm this is, if it is one's.
pub fn of_realm(mem: &Mem, realm: Ref<Realm>) -> Option<Ref<Worker>> {
    mem.get(window::of_realm(mem, realm)).worker.some()
}

/// The one that this request for a script is for.
pub fn for_whom(mem: &Mem, r: Ref<Request>) -> Ref<Worker> {
    at(mem.get(r).promise)
}

/// §10.2.4 "run a worker", step 12: what its script is to a server.
pub fn destination(mem: &Mem, r: Ref<Worker>) -> Destination {
    let of = mem.get(r);
    match (of.shared.is_none(), of.service.is_none()) {
        (_, false) => Destination::ServiceWorker,
        (false, _) => Destination::SharedWorker,
        _ => Destination::Worker,
    }
}

/// The realm that made it.
pub fn owner(mem: &Mem, r: Ref<Worker>) -> Ref<Realm> {
    mem.get(r).owner
}

/// Who asks for what the worker does.
pub fn client(store: &Store, mem: &Mem, r: Ref<Worker>) -> Client {
    let window = window::of_realm(mem, mem.get(r).realm);
    let is = |name, text: &str| {
        let held = window::held_by(mem, window, name);
        text::whole(store, mem, held).to_string() == text
    };
    match is("location.origin", "null") {
        true => Client::Data,
        false if is("location.protocol", "blob:") => Client::Blob,
        false => Client::Itself,
    }
}

impl Worker {
    /// Whether its script came and it has more to do than what stands on its stack.
    pub fn goes_on(&self) -> bool {
        [State::Loads as u16, State::Runs as u16].contains(&self.state)
    }

    /// Whether it ends behind the jobs of its task.
    pub fn closes(&self) -> bool {
        self.state == State::Closes as u16
    }

    /// Whether it is no more, or will not be behind its task.
    pub fn is_closing(&self) -> bool {
        self.state >= State::Closes as u16
    }

    pub fn is_module(&self) -> bool {
        self.module != 0
    }

    /// That for its script.
    pub fn request(&self) -> Ref<Request> {
        self.request
    }

    pub fn is_ended(&self) -> bool {
        self.state >= State::Ended as u16
    }
}

/// The realm in which what one side of the pair says is made, and the object there that hears it, or a hole where nobody does any more.
/// `is_owners`: it is the owner that speaks.
pub fn other_side(mem: &Mem, r: Ref<Worker>, is_owners: bool) -> (Ref<Realm>, Value) {
    let of = mem.get(r);
    match is_owners {
        _ if of.is_ended() => (of.owner, Value::HOLE),
        true => (of.realm, Value::object(mem.get(of.realm).global)),
        false => (of.owner, of.object),
    }
}

pub const WORKER: &[Built] = &[
    does(NEW, make),
    steps("postMessage", 1, |s| channel::post(s, Kind::Worker)),
    does("terminate", |call| {
        let this = call.this.as_object().expect("checked by who calls");
        let r = of(call.mem, this);
        ends(call.interpreter, call.mem, r);
        call.mem.edit(r).state = State::Terminated as u16;
        Ok(Value::UNDEFINED)
    }),
];

/// What a constructor of a worker was given: the address, as it was written and as it is, the name, and of its options these.
pub struct Given4 {
    pub written: Value,
    pub address: Value,
    pub name: Value,
    pub is_module: bool,
    /// The place in `request::CREDENTIALS`.
    pub credentials: u8,
}

/// The address that a worker is made of, whose origin is that of who makes it.
pub fn address_of(call: &mut Call<'_, '_>, given: Value) -> Result<Value, Stop> {
    let store: &Store = call.interpreter.store;
    let document = window::document(call.interpreter, call.mem);
    let Resolved::Is(address) = address::resolve(call.interpreter, call.mem, document, given)
    else {
        let given = text::whole(store, call.mem, given);
        let why = format!("'{given}' is not a valid URL.");
        return Err(exception::throw(call, "SyntaxError", &why));
    };
    let whole = text::whole(store, call.mem, address).to_string();
    let url = Url::parse(&whole, None).expect("an address that was resolved");
    let own = window::origin(call.interpreter, call.mem);
    let own = text::whole(store, call.mem, own).to_string();
    if !whole.starts_with("data:") && url.origin().to_string() != own {
        let why = format!("Script at '{whole}' cannot be accessed from origin '{own}'.");
        return Err(exception::throw(call, "SecurityError", &why));
    }
    Ok(address)
}

/// The words of `WorkerOptions`: the place of the credentials, and whether its type is `module`.
pub fn options(call: &Call<'_, '_>, [credentials, kind]: [Value; 2]) -> (u8, bool) {
    let is = |v, word: &str| text::whole(call.interpreter.store, call.mem, v).to_string() == word;
    let found = request::CREDENTIALS
        .iter()
        .position(|of| is(credentials, of));
    let found = found.expect("a word of the enumeration") as u8;
    (found, is(kind, "module"))
}

/// §10.2.6.3 The Worker() constructor.
fn make(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let written = call.given(0);
    let field = |i| call.given_field(1, i);
    let (said, name) = ([field(0), field(2)], field(1));
    let (credentials, is_module) = options(call, said);
    let address = address_of(call, written)?;
    let given = Given4 {
        written,
        address,
        name,
        is_module,
        credentials,
    };
    let (interpreter, mem) = (&mut *call.interpreter, &mut *call.mem);
    let r = begins(interpreter, mem, global::DEDICATED_WORKER, &given);
    let object = platform::make(interpreter, mem, Home::Worker, value(r));
    mem.edit(r).object = Value::object(object);
    let request = mem.get(r).request;
    request::ask(interpreter, mem, request);
    platform::made(call, object)
}

/// What of §10.2.4 "run a worker" comes before the script, whose request the caller asks: the worker of the realm that runs.
pub fn begins(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    kind: u8,
    given: &Given4,
) -> Ref<Worker> {
    let store: &Store = interpreter.store;
    let (r, _) = mem.make::<Worker>(0);
    let owner = interpreter.realm;
    let realm = interpreter.another_realm(mem, kind);
    let path = interpreter.another_agent(mem, realm);
    mem.edit(path).can_suspend = u32::from(kind != global::SERVICE_WORKER) as _;
    let new = mem.edit(r);
    (new.path, new.realm, new.owner) = (path, realm, owner);
    (new.object, new.shared, new.throws) = (Value::HOLE, Ref::NONE, 0);
    let above = window::window(interpreter, mem);
    let home = match kind {
        global::SHARED_WORKER => Home::SharedWorkerGlobalScope,
        global::SERVICE_WORKER => Home::ServiceWorkerGlobalScope,
        _ => Home::DedicatedWorkerGlobalScope,
    };
    frames::within(interpreter, mem, realm, |interpreter, mem| {
        window::begin_worker(
            interpreter,
            mem,
            above,
            (r, home),
            [given.name, given.address],
        );
    });
    let site = window::site(interpreter, mem);
    let workers = *mem.get(site).workers;
    let free = workers.iter(mem).position(|v| v == Value::HOLE);
    let number = free.unwrap_or(workers.len() as usize) as u32 + 1;
    match free {
        Some(_) => workers.set(mem, number - 1, value(r)),
        None => {
            let workers = std::mem::take(&mut mem.edit(site).workers).push(mem, value(r));
            mem.edit(site).workers = workers;
        }
    }
    let how = How {
        mode: How::SAME_ORIGIN,
        // Chrome 159 takes no notice of the word for a classic one, whose imports of others have none for another origin.
        credentials: match given.is_module {
            true => given.credentials,
            false => How::SAME_ORIGIN,
        },
        ..How::FETCH
    };
    let request = Request::new(interpreter, mem, given.address, how);
    request::keep_written(store, mem, request, given.written);
    let of = mem.edit(request);
    of.set_purpose(Use::Worker);
    of.promise = value(r);
    let new = mem.edit(r);
    (new.number, new.state) = (number, State::Comes as u16);
    (new.request, new.script) = (request, Value::HOLE);
    new.module = given.is_module.into();
    r
}

/// §10.2.4 "run a worker", "onComplete": the script came, or none.
pub fn answered(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Request>) {
    let store: &Store = interpreter.store;
    let me = for_whom(mem, r);
    if mem.get(me).is_ended() {
        return;
    }
    let answer = mem.get(r).answer;
    let is_module = mem.get(me).module != 0;
    let text = match is_module {
        true if answer != Value::NULL => {
            let text = module::text_of(interpreter, mem, answer, module::Kind::Script);
            Some(text).filter(|text| *text != Value::NULL)
        }
        true => None,
        false => script_of(store, mem, r, answer),
    };
    let Some(text) = text else {
        return has_none(interpreter, mem, me);
    };
    let address = body::shown_address(store, mem, body::of(answer), mem.get(r).address);
    let (path, now) = (mem.get(me).path, mem.get(interpreter.path).time);
    let number = mem.get(r).number;
    let is_told = request::is_told(mem, r);
    frames::within(interpreter, mem, mem.get(me).realm, |interpreter, mem| {
        window::set_address(interpreter, mem, address);
        security_policy::of_reply(interpreter, mem, body::of(answer));
        reporting::of_reply(interpreter, mem, body::of(answer));
        let frame = frames::current(interpreter, mem);
        if is_told {
            mem.edit(frame).shown = number;
        }
        match is_module {
            true => module::load_worker(interpreter, mem, address, text, r),
            false => {
                let host = module::classic(interpreter, mem, r, body::of(answer));
                mem.edit(r).module = host;
            }
        }
    });
    let its = mem.edit(path);
    its.time = its.time.max(now);
    let of = mem.edit(me);
    (of.state, of.script) = match is_module {
        true => (State::Loads as u16, Value::HOLE),
        false => (State::Runs as u16, text),
    };
}

/// Whether the realm is that of a service worker.
pub fn is_service(mem: &Mem, realm: Ref<Realm>) -> bool {
    let of = of_realm(mem, realm);
    of.is_some_and(|of| !mem.get(of).service.is_none())
}

/// The same behind the graph of a module worker, whose request `r` is: its answer is what the graph came to.
pub fn loaded(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Request>) {
    let (me, answer) = (for_whom(mem, r), mem.get(r).answer);
    if mem.get(me).is_ended() {
        return;
    }
    // A graph with an error to rethrow runs nothing, and Chrome 159 says of it what it says of one that did not come.
    match module::parts(mem, answer) {
        Some([module, _]) if module != Value::HOLE => {
            let of = mem.edit(me);
            (of.state, of.script) = (State::Runs as u16, answer);
        }
        _ => has_none(interpreter, mem, me),
    }
}

/// "onComplete", step 1: there is nothing for the worker to run.
fn has_none(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Worker>) {
    let (owner, object) = (mem.get(r).owner, mem.get(r).object);
    if !mem.get(r).shared.is_none() {
        shared_worker::fails(interpreter, mem, r);
        return ends(interpreter, mem, r);
    }
    if !mem.get(r).service.is_none() {
        scope::fails(interpreter, mem, r);
        return ends(interpreter, mem, r);
    }
    ends(interpreter, mem, r);
    is_missed(interpreter, mem, (owner, object));
}

/// The task that fires `error` at an object of this realm that stands for a worker, whose script did not come.
pub fn is_missed(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    (owner, object): (Ref<Realm>, Value),
) {
    let machine = web(interpreter.store).dispatch;
    frames::within(interpreter, mem, owner, |interpreter, mem| {
        let flags = event::flag::CANCELABLE;
        let new = event::create(interpreter, mem, Home::Event, "error", flags, &[]);
        let given = [Value::object(new), object, Value::int(OUTSIDE)];
        tasks::queue(interpreter, mem, machine, given);
    });
}

/// A module script of the realm that runs is about to be asked for: its worker's owner does, as long as that did not run.
pub fn asks_for(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Request>) {
    let me = of_realm(mem, interpreter.realm).filter(|me| mem.get(*me).module == 1);
    if let Some(me) = me {
        let owner = window::of_realm(mem, mem.get(me).owner);
        let number = mem.get(mem.get(owner).frame).shown;
        request::is_of_owner(mem, r, number);
    }
}

/// A message comes to the worker whose realm runs.
pub fn hears(interpreter: &Interpreter<'_>, mem: &mut Mem, machine: Machine, given: [Value; 5]) {
    let r = of_realm(mem, interpreter.realm).expect("the target is a worker");
    if mem.get(r).module != 1 {
        tasks::queue(interpreter, mem, machine, given);
        return;
    }
    let held = tasks::hold(interpreter, mem, machine, given);
    let held = std::mem::take(&mut mem.edit(r).held).push(mem, held);
    mem.edit(r).held = held;
}

/// §8.1.4.2 "fetch a classic worker script" and "fetch a classic worker-imported script": the text of an answer, or none where it is no
/// script. Chrome 159 runs what a server of its own origin gives for a worker, whatever type it says.
fn script_of(store: &Store, mem: &mut Mem, r: Ref<Request>, answer: Value) -> Option<Value> {
    if answer == Value::NULL || !body::is_ok(mem, body::of(answer)) {
        return None;
    }
    let reply = body::of(answer);
    let address = text::whole(store, mem, mem.get(r).address).to_string();
    let kind = body::kind(store, mem, reply).and_then(|kind| MimeType::parse(&kind));
    // What the browser has itself may say nothing of its type.
    let is_script = kind.is_some_and(|kind| mime_sniff::javascript_essence(&kind.essence()))
        || !address.starts_with("http")
        || mem.get(r).purpose() == Use::Worker;
    // "UTF-8 decode", whatever its type says.
    is_script.then(|| body::decoded(store, mem, body::parts(mem, reply).2))
}

/// §10.2.4 "terminate a worker".
pub fn ends(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Worker>) {
    if let Some(realm) = stops(interpreter, mem, r) {
        is_left(interpreter, mem, realm);
    }
}

/// The same but for what its realm has, which is given where that did not end before.
fn stops(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Worker>) -> Option<Ref<Realm>> {
    if mem.get(r).is_ended() {
        return None;
    }
    if mem.get(r).closes() && !mem.get(r).shared.is_none() {
        shared_worker::is_closed(interpreter, mem, r);
    }
    let of = mem.edit(r);
    of.state = State::Ended as u16;
    let (realm, request, path) = (of.realm, of.request, of.path);
    if mem.get(r).shared.is_none() && mem.get(r).service.is_none() {
        frames::within(interpreter, mem, realm, |interpreter, mem| {
            visit::happened(interpreter, mem, || Happened::WorkerEnds);
        });
    }
    mem.edit(path).is_over = 1;
    request::cancel(interpreter, mem, request);
    Some(realm)
}

/// The document or the worker of this realm is no more. So nobody waits for what it asked for, and the workers go that it made, each with its own,
/// and the shared ones that it alone was connected to.
pub fn is_left(interpreter: &mut Interpreter<'_>, mem: &mut Mem, realm: Ref<Realm>) {
    let mut gone = vec![realm];
    while let Some(realm) = gone.pop() {
        frames::drop_requests(interpreter, mem, realm);
        service_workers::is_left(interpreter, mem, realm);
        broadcast::is_left(interpreter, mem, realm);
        indexed_db::open::is_left(interpreter, mem, realm);
        locks::is_left(interpreter, mem, realm);
        for r in all(interpreter, mem) {
            let of = mem.get(r);
            let is_over = match of.shared.some() {
                Some(shared) => shared_worker::is_left_by(mem, shared, realm),
                None => of.owner == realm,
            };
            if is_over {
                gone.extend(stops(interpreter, mem, r));
            }
        }
    }
}

/// Its stack is empty and nobody asks for it: another worker may have the number.
pub fn is_gone(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Worker>) {
    let workers = *mem.get(window::site(interpreter, mem)).workers;
    workers.set(mem, mem.get(r).number - 1, Value::HOLE);
}

/// Its next task, and where on its clock: the script first.
pub fn next(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Worker>,
) -> Option<(Machine, [Value; 5])> {
    let script = std::mem::replace(&mut mem.edit(r).script, Value::HOLE);
    if script == Value::HOLE {
        return tasks::next(interpreter, mem);
    }
    let address = window::visited_value(interpreter, mem, "location.href");
    let host = mem.get(mem.get(r).request).module;
    let given = [script, address, Value::HOLE, host, Value::HOLE];
    Some((web(interpreter.store).worker_runs, given))
}

/// When that is due, by its clock, or none for one that has nothing to do.
pub fn due(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Worker>) -> Option<f64> {
    if !mem.get(r).goes_on() {
        return None;
    }
    if mem.get(r).script != Value::HOLE {
        return Some(mem.get(mem.get(r).path).time);
    }
    tasks::place(interpreter, mem).map(|(due, _)| due)
}

/// §8.1.4.4 "run a classic script", of the text in `A` at the address in `B`, or "run a module script" where `A` is one. `C`: whether what it
/// throws goes on, and is not reported. `D`: `module::classic` of it.
pub fn runs(s: &mut Step<'_, '_>) -> Next {
    const GOT: usize = OWN;
    const READ: i32 = 1;
    const THREW: i32 = 2;
    const RAN: i32 = 3;
    const OPENS: i32 = 4;
    let throws = s.at(C) == Value::TRUE;
    let report = web(s.interpreter.store).report;
    match s.stage() {
        0 if module::parts(s.mem, s.at(A)).is_some() => {
            s.run(web(s.interpreter.store).run_module, [s.at(A)], GOT, OPENS)
        }
        OPENS => {
            let r = of_realm(s.mem, s.interpreter.realm).expect("a worker runs");
            let of = s.mem.edit(r);
            of.module = 2;
            scope::is_run(s.interpreter, s.mem);
            let of = s.mem.edit(r);
            for held in Vec::from_iter(std::mem::take(&mut of.held).iter(s.mem)) {
                tasks::release(s.interpreter, s.mem, held);
            }
            Next::Return(Value::UNDEFINED)
        }
        0 => s.read_script(s.at(A), GOT, READ),
        READ => {
            let address = s.at(B);
            if throws && s.at(GOT).as_int().is_none() {
                // Why the text is wrong is told as the member's own error.
                let cells = *s.mem.get(s.row(GOT)).cells;
                let why = s.show(cells.get(s.mem, 0).expect("what is wrong"));
                let why =
                    format!("Failed to execute 'importScripts' on 'WorkerGlobalScope': {why}");
                let why = text::of_str(s.mem, &why);
                cells.set(s.mem, 0, why);
            }
            match s.script_read(GOT, s.at(D), address) {
                Ok(script) => {
                    if !throws {
                        s.catch_at(THREW);
                    }
                    let global = s.interpreter.intrinsic(s.mem, Intrinsic::Global);
                    s.call(Value::object(script), Value::object(global), &[], GOT, RAN)
                }
                Err(error) if throws => Next::Throw(error),
                Err(error) => {
                    scope::is_thrown(s.interpreter, s.mem);
                    if let Some(r) = shared_here(s.interpreter, s.mem) {
                        shared_worker::fails(s.interpreter, s.mem, r);
                    }
                    s.run(report, [error], GOT, RAN)
                }
            }
        }
        THREW => {
            let thrown = s.caught();
            is_thrown(s.interpreter, s.mem);
            s.run(report, [thrown], GOT, RAN)
        }
        _ => {
            if !throws {
                scope::is_run(s.interpreter, s.mem);
            }
            Next::Return(Value::UNDEFINED)
        }
    }
}

/// The shared worker whose realm runs, if it is one's.
fn shared_here(interpreter: &Interpreter<'_>, mem: &Mem) -> Option<Ref<Worker>> {
    of_realm(mem, interpreter.realm).filter(|r| !mem.get(*r).shared.is_none())
}

/// The script that the worker whose realm runs begins with ended by an exception, which is reported now.
pub fn is_thrown(interpreter: &Interpreter<'_>, mem: &mut Mem) {
    if let Some(r) = shared_here(interpreter, mem) {
        mem.edit(r).throws = 1;
    }
    scope::is_thrown(interpreter, mem);
}

/// The worker whose realm runs, where who made it or connects to it hears of what is reported there now.
pub fn who_tells(interpreter: &Interpreter<'_>, mem: &Mem) -> Option<Ref<Worker>> {
    let is_heard = |r: &Ref<Worker>| {
        let of = mem.get(*r);
        of.shared.is_none() || of.throws != 0
    };
    of_realm(mem, interpreter.realm).filter(is_heard)
}

fn is_silent(mem: &Mem, object: Ref<Object>) -> bool {
    mem.get(of(mem, object)).state == State::Terminated as u16
}

/// The task that brings a message of the worker to the Worker object in `A`, as `channel::deliver` does. "Terminate a worker" empties the queue
/// of these.
pub fn says(s: &mut Step<'_, '_>) -> Next {
    if is_silent(s.mem, s.object(A)) {
        return Next::Return(Value::UNDEFINED);
    }
    channel::deliver(s)
}

/// §8.1.4.6 "report an exception", step 7: what the worker whose realm runs did not handle is told to its Worker object. `parts` and `known`
/// are what `target::reported` has.
pub fn fails(interpreter: &mut Interpreter<'_>, mem: &mut Mem, parts: Ref<Row>, known: Value) {
    let r = of_realm(mem, interpreter.realm).expect("a worker's realm runs");
    if !mem.get(r).shared.is_none() {
        return shared_worker::throws(interpreter, mem, r, parts);
    }
    // Nobody made a service worker who would hear of it.
    if !mem.get(r).service.is_none() {
        return;
    }
    let (owner, object) = (mem.get(r).owner, mem.get(r).object);
    let machine = web(interpreter.store).worker_failed;
    // The value itself stays with the worker.
    let said = Vec::from_iter(mem.get(parts).cells.iter(mem).take(4));
    let said = said.into_iter().chain([Value::NULL]);
    let parts = List::default().extend(mem, said);
    let parts = Row::value(Row::of(mem, parts));
    frames::within(interpreter, mem, owner, |interpreter, mem| {
        tasks::queue(interpreter, mem, machine, [parts, known, object]);
    });
}

/// The task that brings that to the Worker object in `C`; unhandled there it is one of the realm that has it.
pub fn failed(s: &mut Step<'_, '_>) -> Next {
    const GOT: usize = OWN;
    if s.stage() != 0 {
        if s.at(GOT) == Value::TRUE {
            let given = [s.at(A), s.at(B)];
            return s.run_last(web(s.interpreter.store).reported, given);
        }
        return Next::Return(Value::UNDEFINED);
    }
    if is_silent(s.mem, s.object(C)) {
        return Next::Return(Value::UNDEFINED);
    }
    let given = [target::error_event(s), s.at(C), Value::int(OUTSIDE)];
    s.run(web(s.interpreter.store).dispatch, given, GOT, 1)
}

/// §10.2.1.1 The WorkerGlobalScope common interface. What it has of the mixins that a Window has too is the window's: `member::built`.
pub const GLOBAL: &[Built] = &[
    does("self", |call| {
        let global = call.interpreter.intrinsic(call.mem, Intrinsic::Global);
        Ok(Value::object(global))
    }),
    does("location", |call| {
        let window = window::window(call.interpreter, call.mem);
        Ok(call.mem.get(window).location)
    }),
    does("navigator", |call| {
        platform::same(call, "navigator", Home::WorkerNavigator)
    }),
    steps("importScripts", 4, imports),
];

/// §10.2.1.2 Dedicated workers and the DedicatedWorkerGlobalScope interface.
pub const DEDICATED: &[Built] = &[
    steps("postMessage", 1, |s| channel::post(s, Kind::Global)),
    NAME,
    CLOSE,
];

pub const NAME: Built = does("name", |call| {
    let (interpreter, mem) = (&*call.interpreter, &*call.mem);
    Ok(window::visited_value(interpreter, mem, "window.name"))
});

pub const CLOSE: Built = does("close", |call| {
    let window = window::window(call.interpreter, call.mem);
    let r = call.mem.get(window).worker;
    if call.mem.get(r).goes_on() {
        call.mem.edit(r).state = State::Closes as u16;
    }
    Ok(Value::UNDEFINED)
});

/// §10.3.1 Importing scripts and libraries: each is asked for at once, and run in its turn.
fn imports(s: &mut Step<'_, '_>) -> Next {
    /// A `Row` of the requests, and how many of them ran.
    const ALL: usize = OWN;
    const RAN: usize = OWN + 1;
    const GOT: usize = OWN + 2;
    const NEXT: i32 = 1;
    const CAME: i32 = 2;
    /// What a script threw that is of another origin, of which no more is told than of one that did not come.
    const THREW: i32 = 3;
    let store: &Store = s.interpreter.store;
    if s.stage() == 0 {
        let me = of_realm(s.mem, s.interpreter.realm).expect("it is a worker's");
        if s.mem.get(me).module != 0 {
            let why = "Module scripts don't support importScripts().";
            let context = web(store).context_of(store, s.mem, s.object(A));
            let why = web(store).refusal(context, why);
            return Next::Throw(s.interpreter.type_error(s.mem, &why));
        }
        let given = *s.mem.get(s.row(C)).cells;
        let document = window::document(s.interpreter, s.mem);
        let mut all = List::default();
        for given in Vec::from_iter(given.iter(s.mem)) {
            let found = address::resolve(s.interpreter, s.mem, document, given);
            let Resolved::Is(address) = found else {
                let why = format!("The URL '{}' is invalid.", s.show(given));
                return exception::next(s, "SyntaxError", &why);
            };
            let how = How {
                mode: How::NO_CORS,
                credentials: 2,
                ..How::FETCH
            };
            let r = Request::new(s.interpreter, s.mem, address, how);
            request::keep_written(store, s.mem, r, given);
            s.mem.edit(r).set_purpose(Use::Imported);
            all = all.push(s.mem, request::value(r));
        }
        for r in Vec::from_iter(all.iter(s.mem)) {
            request::ask(s.interpreter, s.mem, request::request(r));
        }
        let all = Row::value(Row::of(s.mem, all));
        s.set(ALL, all);
        s.set_number(RAN, 0.0);
        return s.to(NEXT);
    }
    let fails = |s: &mut Step<'_, '_>, r: Ref<Request>| {
        let address = s.show(s.mem.get(r).address);
        let why = format!("The script at '{address}' failed to load.");
        exception::next(s, "NetworkError", &why)
    };
    s.catch_no_more();
    let ran = s.number(RAN) as u32;
    if s.stage() == THREW {
        let ran = s.mem.get(s.row(ALL)).cells.get(s.mem, ran - 1);
        return fails(s, request::request(ran.expect("one that ran")));
    }
    let Some(r) = s.mem.get(s.row(ALL)).cells.get(s.mem, ran) else {
        return Next::Return(Value::UNDEFINED);
    };
    let r = request::request(r);
    if s.stage() == NEXT && s.mem.get(r).answer == Value::HOLE {
        let given = crate::exchange::pauses(store, r);
        return s.run(Machine::Host, given, GOT, CAME);
    }
    let answer = s.mem.get(r).answer;
    let Some(text) = script_of(store, s.mem, r, answer) else {
        return fails(s, r);
    };
    s.set_number(RAN, f64::from(ran) + 1.0);
    let address = s.mem.get(r).address;
    let machine = web(store).worker_runs;
    let host = module::classic(s.interpreter, s.mem, r, body::of(answer));
    if module::is_muted(s.mem, host) {
        s.catch_at(THREW);
    }
    s.run(machine, [text, address, Value::TRUE, host], GOT, NEXT)
}
