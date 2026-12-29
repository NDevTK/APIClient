//! HTML §10.2.6.4 Shared workers and the SharedWorker interface. The worker is an agent as any other's (`worker`), found by its address, its name
//! and its options by whoever connects to it.
//!
//! On a visit it is the zone that finds it, for all pages of the storage key, and its agent is in a renderer of its own, which has nothing else:
//! `Happened::Connects` leads there, and `Visit::stands` begins it. A path that is no visit has it in its own world, with what its documents connect.
//!
//! Residual. Not covered: a creator that goes before the script came, while another document waits for the same worker. The next diff builds: the
//! request as one of the worker's own, with the creator as its client. Absence shows as: a worker of a path that is no visit and never runs.

use crate::channel;
use crate::event;
use crate::frames;
use crate::given::Given;
use crate::member::{Built, NEW, does, thread, web};
use crate::others::PortGoes;
use crate::platform;
use crate::request::{self, How, Request, Use};
use crate::root;
use crate::security_policy;
use crate::target::{self, OUTSIDE};
use crate::tasks;
use crate::visit::{self, Happened};
use crate::window;
use crate::worker::{self, Given4, Worker};
use crate::{blob, exception};
use renderer_heap::{List, Mem, Ref, Value, record};
use renderer_idl::{Home, global};
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, Next, Step};
use renderer_js::object::{ObjectValue, Row, tag};
use renderer_js::realm::{Intrinsic, Realm, realm_value};
use renderer_js::text;

record! {
    /// What a shared worker has beside any other.
    pub struct Shared = 175 {
        /// 1 for one that stands in a renderer of its own, whose clients the zone knows.
        stands: u16,
        /// Its options but `type`, as [`Options::packed`] has them.
        options: u32,
        /// What it is found by.
        address: Value,
        name: Value,
        /// Its clients: by turns the realm of one and its SharedWorker object.
        clients: List<Value>,
    }
}

/// `SharedWorkerOptions`, but the name and the type.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Options {
    /// The place in `request::CREDENTIALS`.
    pub credentials: u8,
    /// `sameSiteCookies`: whether it is `none`.
    pub is_without_same_site: bool,
    pub extended_lifetime: bool,
}

impl Options {
    fn packed(self) -> u32 {
        u32::from_le_bytes([
            self.credentials,
            self.is_without_same_site.into(),
            self.extended_lifetime.into(),
            0,
        ])
    }

    fn of(packed: u32) -> Options {
        let [credentials, is_without_same_site, extended_lifetime, _] = packed.to_le_bytes();
        Options {
            credentials,
            is_without_same_site: is_without_same_site != 0,
            extended_lifetime: extended_lifetime != 0,
        }
    }
}

/// What the constructor asks of the zone.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Connects {
    pub address: String,
    pub name: String,
    pub is_module: bool,
    pub options: Options,
    /// The port that the worker is to have.
    pub port: PortGoes,
    /// The policies of its document, where the worker has them: `security_policy::stated`.
    pub policies: Vec<(bool, String)>,
    /// The type and the bytes of a script that this renderer alone has: that of a `blob:` address.
    pub script: Option<(String, Vec<u8>)>,
}

/// What one that stands in a renderer of its own says of itself.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Does {
    /// Its script did not come, or was none.
    Fails,
    /// The script ended by an exception, of which its clients hear nothing where it is a SyntaxError. The worker goes on.
    Throws(Option<Thrown>),
    /// It closed itself.
    Closes,
}

/// What an ErrorEvent has of that, but the value.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Thrown {
    pub message: String,
    pub address: String,
    pub line: u32,
    pub column: u32,
}

/// The worker that stands in a renderer of its own, with nothing else but a document that no script sees.
#[derive(Clone, Copy, Debug)]
pub struct Stands<'a> {
    pub address: &'a str,
    pub name: &'a str,
    pub is_module: bool,
    pub options: Options,
    pub script: Option<(&'a str, &'a [u8])>,
}

pub const WORKER: &[Built] = &[
    does(NEW, make),
    does("port", |call| {
        let this = call.this.as_object().expect("checked by who calls");
        Ok(platform::state(call.mem, this))
    }),
];

/// §10.2.1.3 Shared workers and the SharedWorkerGlobalScope interface.
pub const GLOBAL: &[Built] = &[worker::NAME, worker::CLOSE];

/// The SharedWorker() constructor.
fn make(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let written = call.given(0);
    let own = window::origin(call.interpreter, call.mem);
    if text::whole(call.interpreter.store, call.mem, own).to_string() == "null" {
        let why = "Access to shared workers is denied to origin 'null'.";
        return Err(exception::throw(call, "SecurityError", why));
    }
    let address = worker::address_of(call, written)?;
    let is_third_party = root::is_cross_site(call.interpreter, call.mem);
    let mut options = Options {
        credentials: How::SAME_ORIGIN,
        is_without_same_site: is_third_party,
        extended_lifetime: false,
    };
    let (mut name, mut is_module) = (call.given(1), false);
    if !text::is_text(name) {
        let field = |i| call.given_field(1, i);
        let [credentials, of_name, kind, extended, same_site] = [0, 1, 2, 3, 4].map(field);
        name = of_name;
        (options.credentials, is_module) = worker::options(call, [credentials, kind]);
        options.extended_lifetime = extended == Value::TRUE;
        if same_site != Value::HOLE {
            let word = text::whole(call.interpreter.store, call.mem, same_site).to_string();
            options.is_without_same_site = word == "none";
            if is_third_party && !options.is_without_same_site {
                let why = "SharedWorkers in third-party contexts cannot request SameSite Strict or Lax cookies via the `sameSiteCookies: \"all\"` option.";
                return Err(exception::throw(call, "SecurityError", why));
            }
        }
    }
    let (interpreter, mem) = (&mut *call.interpreter, &mut *call.mem);
    let [outside, inside] = channel::pair(interpreter, mem);
    let port = Value::object(outside);
    let object = platform::make(interpreter, mem, Home::SharedWorker, port);
    let (own, me) = (interpreter.realm, Value::object(object));
    // Each of them asks, whether or not the worker is there.
    let how = How {
        mode: How::SAME_ORIGIN,
        ..How::FETCH
    };
    let request = Request::new(interpreter, mem, address, how);
    mem.edit(request).set_purpose(Use::Worker);
    security_policy::upgrade(interpreter, mem, request);
    if security_policy::blocks(interpreter, mem, request) {
        worker::is_missed(interpreter, mem, (own, me));
        return platform::made(call, object);
    }
    let address = mem.get(request).address;
    let given = Given4 {
        written,
        address,
        name,
        is_module,
        credentials: options.credentials,
    };
    if thread(interpreter).has_person {
        channel::is_of(mem, outside, me);
        let store = interpreter.store;
        let said = |mem: &Mem, v| text::whole(store, mem, v).to_string();
        let whole = said(mem, address);
        let script = match whole.starts_with("blob:") {
            true => blob::kept_at(interpreter, mem, &whole),
            false => None,
        };
        let policies = match whole.starts_with("http") {
            true => Vec::new(),
            false => security_policy::stated(interpreter, mem),
        };
        let connects = Connects {
            policies,
            address: whole,
            name: said(mem, name),
            is_module,
            options,
            port: channel::goes_alone(interpreter, mem, inside),
            script,
        };
        visit::happened(interpreter, mem, || Happened::Connects(connects));
        return platform::made(call, object);
    }
    let r = match find(interpreter, mem, &given, options) {
        Some(r) => {
            let of = mem.get(r);
            let is_like = Options::of(mem.get(of.shared).options) == options;
            if of.is_module() != is_module || !is_like {
                worker::is_missed(interpreter, mem, (own, me));
                return platform::made(call, object);
            }
            r
        }
        None => begins(interpreter, mem, &given, options),
    };
    let shared = mem.get(r).shared;
    let clients = std::mem::take(&mut mem.edit(shared).clients);
    let clients = clients.extend(mem, [realm_value(own), me]);
    mem.edit(shared).clients = clients;
    let realm = mem.get(r).realm;
    frames::within(interpreter, mem, realm, |interpreter, mem| {
        let port = channel::brings(interpreter, mem, inside);
        connects(interpreter, mem, port);
    });
    platform::made(call, object)
}

/// Whether both are of the same address, name and `sameSiteCookies`: that finds one, and what else differs refuses who asks.
fn find(
    interpreter: &Interpreter<'_>,
    mem: &Mem,
    given: &Given4,
    options: Options,
) -> Option<Ref<Worker>> {
    let is_same = |a, b| {
        let whole = |v| text::whole(interpreter.store, mem, v);
        whole(a) == whole(b)
    };
    let is_it = |r: &Ref<Worker>| {
        let of = mem.get(*r);
        let Some(shared) = of.shared.some().filter(|_| !of.is_closing()) else {
            return false;
        };
        let shared = mem.get(shared);
        Options::of(shared.options).is_without_same_site == options.is_without_same_site
            && is_same(shared.address, given.address)
            && is_same(shared.name, given.name)
    };
    worker::all(interpreter, mem).into_iter().find(is_it)
}

fn begins(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    given: &Given4,
    options: Options,
) -> Ref<Worker> {
    let r = worker::begins(interpreter, mem, global::SHARED_WORKER, given);
    let (shared, new) = mem.make::<Shared>(0);
    (new.options, new.address, new.name) = (options.packed(), given.address, given.name);
    mem.edit(r).shared = shared;
    let request = mem.get(r).request();
    // Its policy was asked before.
    request::send(interpreter, mem, request, false);
    r
}

/// The document that opens is there for this worker alone.
pub fn stands(interpreter: &mut Interpreter<'_>, mem: &mut Mem, of: &Stands<'_>) {
    let store = interpreter.store;
    let [address, name] = [of.address, of.name].map(|of| Value::name(store.name(of).0));
    if let Some((kind, bytes)) = of.script {
        blob::stands_at(interpreter, mem, of.address, (kind, bytes));
    }
    let given = Given4 {
        written: address,
        address,
        name,
        is_module: of.is_module,
        credentials: of.options.credentials,
    };
    let r = begins(interpreter, mem, &given, of.options);
    let shared = mem.get(r).shared;
    mem.edit(shared).stands = 1;
}

/// A client of another renderer connects to that one by the port of this number.
pub fn is_connected(interpreter: &mut Interpreter<'_>, mem: &mut Mem, number: u32) {
    let all = worker::all(interpreter, mem).into_iter();
    let mut all = all.filter(|r| !mem.get(*r).shared.is_none() && !mem.get(*r).is_closing());
    let Some(r) = all.next() else {
        return;
    };
    let realm = mem.get(r).realm;
    frames::within(interpreter, mem, realm, |interpreter, mem| {
        let port = channel::arrives(interpreter, mem, number);
        connects(interpreter, mem, port);
    });
}

/// The last steps of "run a worker" for a client: the task that fires `connect` at the global object of the realm that runs, once its script ran.
fn connects(interpreter: &Interpreter<'_>, mem: &mut Mem, port: Value) {
    let machine = web(interpreter.store).worker_connects;
    let given = [port, Value::HOLE, Value::HOLE, Value::HOLE, Value::HOLE];
    worker::hears(interpreter, mem, machine, given);
}

/// That task, with the port in `A`. Its `data` is null in Chrome 159, and the empty text in the standard.
pub fn connected(s: &mut Step<'_, '_>) -> Next {
    let port = s.at(A);
    let ports = List::default().push(s.mem, port);
    let ports = Row::value(Row::of(s.mem, ports));
    let given = [("ports", ports), ("source", port)];
    let home = Home::MessageEvent;
    let new = event::create(s.interpreter, s.mem, home, "connect", 0, &given);
    let global = Value::object(s.interpreter.intrinsic(s.mem, Intrinsic::Global));
    let given = [Value::object(new), global, Value::int(OUTSIDE)];
    s.run_last(web(s.interpreter.store).dispatch, given)
}

/// The script of the worker did not come, or is none: each client that it has by now hears `error`.
pub fn fails(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Worker>) {
    says(interpreter, mem, r, |_, _| Does::Fails);
    fails_for(interpreter, mem, r);
}

fn fails_for(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Worker>) {
    for (realm, object) in clients(mem, r) {
        worker::is_missed(interpreter, mem, (realm, object));
    }
}

/// The script ended by an exception that no listener of the worker handled: each client that it has by now hears of it, which Chrome 159 has of what the
/// script itself throws alone. Of a SyntaxError it has them hear what they do of a script that is none, whoever threw it. `parts` is what
/// `target::reported` has.
pub fn throws(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Worker>, parts: Ref<Row>) {
    let cells = *mem.get(parts).cells;
    let part = |mem: &Mem, i| cells.get(mem, i).expect("each member");
    let message = text::whole(interpreter.store, mem, part(mem, 0)).to_string();
    if message.starts_with("Uncaught SyntaxError") {
        says(interpreter, mem, r, |_, _| Does::Throws(None));
        return fails_for(interpreter, mem, r);
    }
    says(interpreter, mem, r, |interpreter, mem| {
        let said = |i| text::whole(interpreter.store, mem, part(mem, i)).to_string();
        let count = |i| part(mem, i).as_number().unwrap_or(0.0) as u32;
        Does::Throws(Some(Thrown {
            message,
            address: said(1),
            line: count(2),
            column: count(3),
        }))
    });
    // The value itself stays with the worker.
    let said = [0, 1, 2, 3].map(|i| part(mem, i));
    for of in clients(mem, r) {
        is_told(interpreter, mem, of, said);
    }
}

/// The task that tells a SharedWorker of this realm so.
fn is_told(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    (realm, object): (Ref<Realm>, Value),
    said: [Value; 4],
) {
    let parts = List::default().extend(mem, said.into_iter().chain([Value::NULL]));
    let parts = Row::value(Row::of(mem, parts));
    let machine = web(interpreter.store).worker_threw;
    frames::within(interpreter, mem, realm, |interpreter, mem| {
        tasks::queue(interpreter, mem, machine, [parts, object]);
    });
}

/// That task: the ErrorEvent of `A`, at the object in `B`. No window hears of one that nobody handles.
pub fn threw(s: &mut Step<'_, '_>) -> Next {
    let given = [target::error_event(s), s.at(B), Value::int(OUTSIDE)];
    s.run_last(web(s.interpreter.store).dispatch, given)
}

/// The worker that the port of this number leads to did not run, or its script threw this.
pub fn is_failed(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    number: u32,
    thrown: Option<&Thrown>,
) {
    let Some(of) = channel::worker_of(interpreter, mem, number) else {
        return;
    };
    let Some(thrown) = thrown else {
        return worker::is_missed(interpreter, mem, of);
    };
    let [message, address] = [&thrown.message, &thrown.address].map(|of| text::of_str(mem, of));
    let [line, column] = [thrown.line, thrown.column].map(|of| Value::number(of.into()));
    is_told(interpreter, mem, of, [message, address, line, column]);
}

/// The realms and the SharedWorker objects of those that are connected.
fn clients(mem: &Mem, r: Ref<Worker>) -> Vec<(Ref<Realm>, Value)> {
    let clients = Vec::from_iter(mem.get(mem.get(r).shared).clients.iter(mem));
    let clients = clients.as_chunks::<2>().0.iter();
    clients
        .map(|[realm, object]| (realm_at(*realm), *object))
        .collect()
}

fn realm_at(v: Value) -> Ref<Realm> {
    let realm = v.as_handle::<{ tag::STATE }, _>();
    realm.expect("a client's realm")
}

/// It closed itself.
pub fn is_closed(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Worker>) {
    says(interpreter, mem, r, |_, _| Does::Closes);
}

/// Tells who runs the page, of one that stands for others than its documents.
fn says(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Worker>,
    what: impl FnOnce(&Interpreter<'_>, &Mem) -> Does,
) {
    if mem.get(mem.get(r).shared).stands == 0 {
        return;
    }
    let does = what(interpreter, mem);
    let owner = worker::owner(mem, r);
    frames::within(interpreter, mem, owner, |interpreter, mem| {
        visit::happened(interpreter, mem, || Happened::Worker(does));
    });
}

/// What the document of this realm connected is gone with it. Whether the worker has no client left, and had one.
pub fn is_left_by(mem: &mut Mem, r: Ref<Shared>, realm: Ref<Realm>) -> bool {
    let clients = Vec::from_iter(mem.get(r).clients.iter(mem));
    let gone = realm_value(realm);
    let pairs = clients.as_chunks::<2>().0.iter();
    let rest = pairs.filter(|[of, _]| *of != gone).flatten().copied();
    let rest = Vec::from_iter(rest);
    let is_over = rest.is_empty() && !clients.is_empty();
    if rest.len() != clients.len() {
        let rest = List::default().extend(mem, rest);
        mem.edit(r).clients = rest;
    }
    is_over
}
