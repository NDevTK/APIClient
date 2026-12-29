//! HTML §4.13.4 The CustomElementRegistry interface, §4.13.5 Upgrades, §4.13.7 Custom element reactions, §3.2.3 HTML element constructors
//! and the part of DOM §4.9 "create an element" that runs a constructor. `renderer_dom::custom` has the records.
//!
//! A member with [CEReactions] has a queue of its own as long as it runs. One of a single step is looked at behind it, and only if
//! something waits does `react` run; a machine runs within `reacting`. Neither happens before a script asks for the registry or an
//! element has a shadow root.

use crate::exception;
use crate::given::{Given, GivenText};
use crate::loading::Reads;
use crate::member::{Built, does, next_type_error, steps, web};
use crate::platform;
use crate::tree::{self, PIECE};
use crate::window;
use renderer_content::store::Name;
use renderer_dom::custom::{
    self, Agent, CALLBACKS, CONNECTED, Definition, Reaction, Registry, State, Walk, flag,
};
use renderer_dom::interface::is_custom_name;
use renderer_dom::node::{self, Node, prototype_home};
use renderer_dom::{Attributes, QName, Tree, element_interface};
use renderer_heap::{List, Mem, Ref, Value};

use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop, promise};
use renderer_js::call::is_constructor;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, C, D, E, Machine, Next, OPERANDS, OWN, Operands, Step, operands};
use renderer_js::map::Map;
use renderer_js::need;
use renderer_js::object::{Object, ObjectValue, Row, tag};
use renderer_js::operate;
use renderer_js::property::{Got, Key};
use renderer_js::realm::Realm;
use renderer_js::store::Store;
use renderer_js::text;

pub const WINDOW: &[Built] = &[does("customElements", |call| {
    let document = window::document(call.interpreter, call.mem);
    let registry = node::customs(call.mem, document);
    let agent = call.mem.get(registry).agent;
    Agent::begins(call.mem, agent);
    let home = Home::CustomElementRegistry;
    let made = platform::same_of(call.interpreter, call.mem, document, "customElements", home);
    let r = made.as_object().expect("an object");
    platform::set(call.mem, r, home, custom::value(registry));
    Ok(made)
})];

pub const REGISTRY: &[Built] = &[
    steps("define", 6, define),
    does("get", |call| {
        let (of, name) = (this(call), call.name_of(0));
        let found = Registry::by_name(call.interpreter.store, call.mem, of, name);
        Ok(found.map_or(Value::UNDEFINED, |found| call.mem.get(found).constructor))
    }),
    does("getName", |call| {
        let found = Registry::by_constructor(call.mem, this(call), call.given(0));
        Ok(found.map_or(Value::NULL, |found| {
            Value::name(call.mem.get(found).name().0)
        }))
    }),
    does("whenDefined", when_defined),
    does("upgrade", |call| {
        let (of, root) = (this(call), call.given_node(0));
        let agent = call.mem.get(of).agent;
        Agent::walk(call.mem, agent, root, Walk::Upgraded, [Value::HOLE; 2]);
        Ok(Value::UNDEFINED)
    }),
];

/// The agent of a new page's windows.
pub fn agent(interpreter: &Interpreter<'_>, mem: &mut Mem) -> Ref<Agent> {
    let web = web(interpreter.store);
    let (jobs, react) = interpreter.microtask(mem, web.react);
    let (_, slots) = interpreter.microtask(mem, web.slots_change);
    Agent::new(mem, jobs, [react, slots])
}

/// Gives the document of a new window its registry.
pub fn begin(mem: &mut Mem, document: Ref<Node>, agent: Ref<Agent>) {
    let new = Registry::new(mem, agent);
    node::set_registry(mem, document, new, true);
}

fn this(call: &Call<'_, '_>) -> Ref<Registry> {
    of_object(call.mem, call.this_node())
}

fn of_object(mem: &Mem, r: Ref<Object>) -> Ref<Registry> {
    let registry = platform::state(mem, r).as_handle::<{ tag::STATE }, Registry>();
    registry.expect("the registry it was made for")
}

/// The agent of the window whose script runs, once something may react.
pub fn active(interpreter: &Interpreter<'_>, mem: &Mem) -> Option<Ref<Agent>> {
    let agent = custom::agent(mem, window::document(interpreter, mem))?;
    mem.get(agent).is_on().then_some(agent)
}

/// The registry of that window.
fn registry(interpreter: &Interpreter<'_>, mem: &Mem) -> Ref<Registry> {
    node::customs(mem, window::document(interpreter, mem))
}

/// The document of a node takes part in what the window's agent sees to.
pub fn join(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Node>) {
    let document = mem.get(r).owner();
    if node::customs(mem, document).is_none() {
        let registry = node::customs(mem, window::document(interpreter, mem));
        node::set_registry(mem, document, registry, false);
    }
}

/// What ran was ended where it stood, so no member and no constructor runs.
pub fn abandoned(interpreter: &Interpreter<'_>, mem: &mut Mem) {
    if let Some(agent) = active(interpreter, mem) {
        Agent::abandon(mem, agent);
        let of = mem.edit(registry(interpreter, mem));
        (of.is_running, of.refuses_markup) = (0, 0);
    }
}

/// whenDefined ( name ).
fn when_defined(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let (of, name, store) = (this(call), call.name_of(0), call.interpreter.store);
    if !is_custom_name(store, name) {
        let why = not_a_name(store, name);
        return Err(exception::throw(call, "SyntaxError", &why));
    }
    if let Some(found) = Registry::by_name(store, call.mem, of, name) {
        let promise = call.interpreter.new_promise(call.mem);
        let given = [
            promise,
            call.mem.get(found).constructor,
            Value::FALSE,
            promise,
        ];
        return Err(Stop::Run(web(store).settled, operands(given)));
    }
    let (promises, name) = (call.mem.get(of).promises, Value::name(name.0));
    if let Some(known) = Map::get(store, call.mem, promises, name) {
        return Ok(known.value);
    }
    let new = call.interpreter.new_promise(call.mem);
    Map::add(store, call.mem, promises, name, new, Value::HOLE);
    Ok(new)
}

/// Settles the promise in `A` as `Machine::Settle` does with `B` and `C`, and gives `D`.
pub fn settled(s: &mut Step<'_, '_>) -> Next {
    if s.stage() == 0 {
        let given = [s.at(A), s.at(B), s.at(C)];
        return s.run(Machine::Settle, given, OWN, 1);
    }
    Next::Return(s.at(D))
}

fn not_a_name(store: &Store, name: Name) -> String {
    format!(
        "\"{}\" is not a valid custom element name",
        store.text(name)
    )
}

/// define ( name, constructor, options ). What the page's getters throw is thrown on, with the registry free again.
fn define(s: &mut Step<'_, '_>) -> Next {
    /// The prototype, the callbacks that were read, and those attributes that the element observes.
    const PROTOTYPE: usize = OWN;
    const READ: usize = OWN + 1;
    const OBSERVED: usize = OWN + 2;
    const FLAGS: usize = OWN + 3;
    const GOT: usize = OWN + 4;
    const LOCAL: usize = OWN + 5;
    const HAS_PROTOTYPE: i32 = 1;
    const CALLBACK: i32 = 2;
    const HAS_CALLBACK: i32 = 3;
    const HAS_OBSERVED: i32 = 4;
    const OBSERVES: i32 = 5;
    const HAS_DISABLED: i32 = 6;
    const DISABLES: i32 = 7;
    const HAS_ASSOCIATED: i32 = 8;
    const DEFINES: i32 = 9;
    const FAILED: i32 = 10;
    const RESOLVED: i32 = 11;
    /// The callbacks that every element may have: the rest are for one that is associated with forms.
    const EVERY: u32 = 5;
    let store: &Store = s.interpreter.store;
    let of = of_object(s.mem, s.object(B));
    let constructor = s.given(1);
    let name = match s.given(0).as_name() {
        Some(name) => Name(name),
        None => store.intern(text::whole(store, s.mem, s.given(0))),
    };
    let member = |name: &str| Key::Name(store.name(name));
    let asks = |s: &mut Step<'_, '_>, name: &str, then| s.get(constructor, member(name), GOT, then);
    let texts = |s: &mut Step<'_, '_>, then| {
        let context = Value::int(web(store).context_of(store, s.mem, s.object(A)));
        let to = Value::int(renderer_idl::TEXTS.into());
        s.run(web(store).convert, [s.at(GOT), to, context], GOT, then)
    };
    match s.stage() {
        0 => {
            let refused = |s: &mut Step<'_, '_>, name, why: String| exception::next(s, name, &why);
            const NO: &str = "NotSupportedError";
            if !is_constructor(s.interpreter, s.mem, constructor) {
                return next_type_error(s, "constructor argument is not a constructor");
            }
            if !is_custom_name(store, name) {
                return refused(s, "SyntaxError", not_a_name(store, name));
            }
            let text = store.text(name);
            if Registry::by_name(store, s.mem, of, name).is_some() {
                let why = format!("the name \"{text}\" has already been used with this registry");
                return refused(s, NO, why);
            }
            if Registry::by_constructor(s.mem, of, constructor).is_some() {
                let why = "this constructor has already been used with this registry";
                return refused(s, NO, why.to_owned());
            }
            let extends = s.given_field(2, 0);
            let mut local = name;
            if extends != Value::HOLE {
                local = store.intern(text::whole(store, s.mem, extends));
                let text = store.text(local);
                if is_custom_name(store, local) {
                    let why = format!("\"{text}\" is a valid custom element name");
                    return refused(s, NO, why);
                }
                if element_interface(store, QName::html(local)) == Home::HTMLUnknownElement {
                    return refused(s, NO, format!("\"{text}\" is an HTMLUnknownElement"));
                }
            }
            if s.mem.get(of).is_running != 0 {
                let why = "an element definition is already being processed";
                return refused(s, NO, why.to_owned());
            }
            s.mem.edit(of).is_running = 1;
            s.set(LOCAL, Value::name(local.0));
            let read = Row::value(Row::of(s.mem, List::default()));
            s.set(READ, read);
            s.set_number(FLAGS, 0.0);
            s.catch_at(FAILED);
            s.get(
                constructor,
                Key::Name(Name::PROTOTYPE),
                PROTOTYPE,
                HAS_PROTOTYPE,
            )
        }
        HAS_PROTOTYPE => {
            if s.at(PROTOTYPE).as_object().is_none() {
                return next_type_error(s, "constructor prototype is not an object");
            }
            s.to(CALLBACK)
        }
        CALLBACK => {
            let read = *s.mem.get(s.row(READ)).cells;
            let is_associated = s.number(FLAGS) as u16 & flag::FORM_ASSOCIATED != 0;
            if read.len() == CALLBACKS.len() as u32 {
                return s.to(DEFINES);
            }
            if read.len() == EVERY && !is_associated {
                if read.get(s.mem, custom::ATTRIBUTE_CHANGED as u32) == Some(Value::HOLE) {
                    return asks(s, "disabledFeatures", HAS_DISABLED);
                }
                return asks(s, "observedAttributes", HAS_OBSERVED);
            }
            let key = member(CALLBACKS[read.len() as usize]);
            s.get(s.at(PROTOTYPE), key, GOT, HAS_CALLBACK)
        }
        HAS_CALLBACK => {
            let (got, read) = (s.at(GOT), s.row(READ));
            if got != Value::UNDEFINED && !operate::is_callable(s.mem, got) {
                let name = CALLBACKS[s.mem.get(read).cells.len() as usize];
                return next_type_error(s, &format!("\"{name}\" is not a function"));
            }
            let got = if got == Value::UNDEFINED {
                Value::HOLE
            } else {
                got
            };
            Row::push(s.mem, read, got);
            s.to(CALLBACK)
        }
        HAS_OBSERVED if s.at(GOT) != Value::UNDEFINED => texts(s, OBSERVES),
        HAS_OBSERVED => asks(s, "disabledFeatures", HAS_DISABLED),
        OBSERVES => {
            let observed = s.at(GOT);
            s.set(OBSERVED, observed);
            asks(s, "disabledFeatures", HAS_DISABLED)
        }
        HAS_DISABLED if s.at(GOT) != Value::UNDEFINED => texts(s, DISABLES),
        HAS_DISABLED => asks(s, "formAssociated", HAS_ASSOCIATED),
        DISABLES => {
            let mut flags = 0;
            for of in names(s, GOT) {
                match store.text(of).to_string().as_str() {
                    "internals" => flags |= flag::NO_INTERNALS,
                    "shadow" => flags |= flag::NO_SHADOW,
                    _ => {}
                }
            }
            s.set_number(FLAGS, f64::from(flags));
            asks(s, "formAssociated", HAS_ASSOCIATED)
        }
        HAS_ASSOCIATED => {
            if need!(s.truth(s.at(GOT))) {
                let flags = s.number(FLAGS) as u16 | flag::FORM_ASSOCIATED;
                s.set_number(FLAGS, flags.into());
                return s.to(CALLBACK);
            }
            s.to(DEFINES)
        }
        DEFINES => {
            s.catch_no_more();
            s.mem.edit(of).is_running = 0;
            let local = Name(s.at(LOCAL).as_name().expect("a name"));
            let new = Definition::new(s.mem, name, local, constructor);
            let observed = match s.at(OBSERVED) {
                Value::HOLE => List::default(),
                _ => {
                    let names = names(s, OBSERVED)
                        .into_iter()
                        .map(|name| Value::name(name.0));
                    let names: Vec<Value> = names.collect();
                    List::default().extend(s.mem, names)
                }
            };
            let read = *s.mem.get(s.row(READ)).cells;
            let mut callbacks = [Value::HOLE; CALLBACKS.len()];
            for (i, callback) in callbacks.iter_mut().enumerate() {
                *callback = read.get(s.mem, i as u32).unwrap_or(Value::HOLE);
            }
            let flags = s.number(FLAGS) as u16;
            let of_new = s.mem.edit(new);
            (of_new.flags, of_new.callbacks, of_new.observed) = (flags, callbacks, observed);
            Registry::add(store, s.mem, of, new);
            let document = window::document(s.interpreter, s.mem);
            let with = [custom::value(new), Value::HOLE];
            let agent = s.mem.get(of).agent;
            Agent::walk(s.mem, agent, document, Walk::Defined, with);
            let promises = s.mem.get(of).promises;
            let key = Value::name(name.0);
            let Some(place) = Map::find(store, s.mem, promises, key) else {
                return Next::Return(Value::UNDEFINED);
            };
            let waits = Map::entry(s.mem, promises, place);
            let waits = waits.expect("found just now").value;
            Map::remove(store, s.mem, promises, place);
            debug_assert!(
                promise::is_pending(s.mem, waits),
                "the promise of a name that nobody defined is pending"
            );
            s.run(
                Machine::Settle,
                [waits, constructor, Value::FALSE],
                GOT,
                RESOLVED,
            )
        }
        FAILED => {
            let error = s.caught();
            s.mem.edit(of).is_running = 0;
            Next::Throw(error)
        }
        _ => Next::Return(Value::UNDEFINED),
    }
}

/// The names in a sequence of texts.
fn names(s: &Step<'_, '_>, cell: usize) -> Vec<Name> {
    let (store, cells) = (s.interpreter.store, *s.mem.get(s.row(cell)).cells);
    let all = (0..cells.len()).filter_map(|i| cells.get(s.mem, i));
    all.map(|v| match v.as_name() {
        Some(name) => Name(name),
        None => store.intern(text::whole(store, s.mem, v)),
    })
    .collect()
}

/// What a member with [CEReactions] gave, with the reactions behind it that it made: `from` is where its queue begins.
pub fn behind(
    call: &mut Call<'_, '_>,
    agent: Ref<Agent>,
    from: u32,
    gave: Result<Value, Stop>,
) -> Result<Value, Stop> {
    let (value, threw) = match gave {
        Ok(value) => (value, Value::FALSE),
        Err(Stop::Throw(error)) => (error, Value::TRUE),
        Err(stop) => {
            let own = Agent::pop(call.mem, agent, from);
            debug_assert!(own.is_empty(), "nothing is done before it leaves");
            return Err(match stop {
                Stop::Run(machine, given) => within(call, machine, given),
                stop => stop,
            });
        }
    };
    if call.mem.get(agent).is_idle(from) {
        Agent::pop(call.mem, agent, from);
        return gave;
    }
    let given = operands([value, threw, Value::int(from as i32)]);
    Err(Stop::Run(web(call.interpreter.store).react, given))
}

/// The machine with a queue of its own.
pub fn within(call: &mut Call<'_, '_>, machine: Machine, given: Operands) -> Stop {
    let given = List::default().extend(call.mem, given);
    let given = Row::of(call.mem, given);
    let given = operands([Value::int(machine.number()), Row::value(given)]);
    Stop::Run(web(call.interpreter.store).reacting, given)
}

/// Runs the machine whose number is in `A` on the operands in the `Row` in `B`, with a queue of its own.
pub fn reacting(s: &mut Step<'_, '_>) -> Next {
    const GOT: usize = OWN;
    const FROM: usize = OWN + 1;
    const GAVE: i32 = 1;
    const THREW: i32 = 2;
    match s.stage() {
        0 => {
            let agent = active(s.interpreter, s.mem).expect("asked before it ran");
            let from = Agent::push(s.mem, agent);
            s.set(FROM, Value::int(from as i32));
            s.catch_at(THREW);
            let machine = Machine::of(s.at(A).as_int().expect("a machine's number"));
            let cells = *s.mem.get(s.row(B)).cells;
            let mut given = [Value::HOLE; OPERANDS];
            for (i, cell) in given.iter_mut().enumerate() {
                *cell = cells.get(s.mem, i as u32).expect("all operands");
            }
            s.run(machine, given, GOT, GAVE)
        }
        stage => {
            let threw = Value::boolean(stage == THREW);
            let value = if stage == THREW {
                s.caught()
            } else {
                s.at(GOT)
            };
            let react = web(s.interpreter.store).react;
            s.run_last(react, [value, threw, s.at(FROM)])
        }
    }
}

/// The walks that wait are done before the machine goes on that ran this.
pub fn walks(s: &mut Step<'_, '_>) -> Next {
    let agent = active(s.interpreter, s.mem).expect("only one that is there has walks");
    s.work.charge(PIECE as u64);
    if Agent::go_on(s.interpreter.store, s.mem, agent, PIECE) {
        return Next::Return(Value::UNDEFINED);
    }
    Next::More
}

/// "Invoke custom element reactions" in the queue that begins at `C`, or in the backup queue where that is a hole. Then it gives `A`,
/// or throws it if `B` is true.
pub fn react(s: &mut Step<'_, '_>) -> Next {
    const QUEUE: usize = OWN;
    const PLACE: usize = OWN + 1;
    const GOT: usize = OWN + 2;
    const NEXT: i32 = 1;
    const THREW: i32 = 2;
    let store: &Store = s.interpreter.store;
    let agent = active(s.interpreter, s.mem).expect("a reaction is of its element's agent");
    match s.stage() {
        0 => {
            s.work.charge(1);
            if !s.mem.get(agent).has_walks() || Agent::go_on(store, s.mem, agent, PIECE) {
                let queue = match s.at(C).as_int() {
                    Some(from) => Agent::pop(s.mem, agent, from as u32),
                    None => Agent::take_backup(s.mem, agent),
                };
                let queue = Row::value(Row::of(s.mem, queue));
                s.set(QUEUE, queue);
                s.set_number(PLACE, 0.0);
                return s.to(NEXT);
            }
            s.work.charge(PIECE as u64);
            Next::More
        }
        NEXT => {
            let place = s.number(PLACE);
            let Some(of) = s.mem.get(s.row(QUEUE)).cells.get(s.mem, place as u32) else {
                if s.at(C) == Value::HOLE {
                    Agent::backup_is_done(s.mem, agent);
                    return Next::Return(Value::UNDEFINED);
                }
                return if s.at(B) == Value::TRUE {
                    Next::Throw(s.at(A))
                } else {
                    Next::Return(s.at(A))
                };
            };
            let element = node::of_value(of);
            s.catch_at(THREW);
            match custom::take_reaction(s.mem, element) {
                None => {
                    s.set_number(PLACE, place + 1.0);
                    Next::More
                }
                Some(Reaction::Upgrade(definition)) => {
                    let given = [custom::value(definition), of];
                    s.run(web(store).upgrade, given, GOT, NEXT)
                }
                Some(Reaction::Callback(row)) => {
                    let cells = *s.mem.get(row).cells;
                    let all = (0..cells.len()).filter_map(|i| cells.get(s.mem, i));
                    let all: Vec<Value> = all.collect();
                    s.call(all[0], of, &all[1..], GOT, NEXT)
                }
            }
        }
        _ => {
            let error = s.caught();
            s.run(web(store).report, [error], GOT, NEXT)
        }
    }
}

/// §4.13.5 "upgrade an element": the definition in `A` and the element in `B`.
pub fn upgrade(s: &mut Step<'_, '_>) -> Next {
    const GOT: usize = OWN;
    const CONSTRUCTED: i32 = 1;
    const FAILED: i32 = 2;
    let store: &Store = s.interpreter.store;
    let (definition, element) = (custom::definition_at(s.at(A)), s.object(B));
    if s.stage() == 0 {
        if custom::state(s.mem, element) != State::Plain {
            return Next::Return(Value::UNDEFINED);
        }
        let agent = active(s.interpreter, s.mem).expect("the definition's");
        custom::set_state(s.mem, element, State::Failed, definition);
        custom::attributes_stand(store, s.mem, agent, element);
        if tree::is_connected(s.mem, element) {
            custom::calls(s.mem, agent, element, CONNECTED, &[]);
        }
        let building = std::mem::take(&mut s.mem.edit(definition).building)
            .push(s.mem, Value::object(element));
        s.mem.edit(definition).building = building;
        s.catch_at(FAILED);
        if s.mem.get(definition).flags & flag::NO_SHADOW != 0
            && !node::shadow(s.mem, element).is_none()
        {
            let why = "The element has a shadow root, which its definition disables.";
            let why = exception::object(s.interpreter, s.mem, "NotSupportedError", why);
            return Next::Throw(Value::object(why));
        }
        custom::set_state(s.mem, element, State::Precustomized, definition);
        let constructor = s.mem.get(definition).constructor;
        return s.construct(constructor, &[], GOT, CONSTRUCTED);
    }
    let building = *s.mem.get(definition).building;
    let building =
        std::mem::take(&mut s.mem.edit(definition).building).cut(s.mem, building.len() - 1);
    s.mem.edit(definition).building = building;
    let error = if s.stage() == FAILED {
        s.caught()
    } else if s.at(GOT) != Value::object(element) {
        let why = "custom element constructors must call super() first and must not return a different object";
        s.interpreter.type_error(s.mem, why)
    } else {
        custom::set_state(s.mem, element, State::Custom, definition);
        return Next::Return(Value::UNDEFINED);
    };
    s.catch_no_more();
    custom::set_state(s.mem, element, State::Failed, Ref::NONE);
    custom::forget_reactions(s.mem, element);
    Next::Throw(error)
}

/// §3.2.3 HTML element constructors: `new` of a class that extends the interface `home`, or of the interface itself.
pub fn construct(call: &mut Call<'_, '_>, home: Home) -> Result<Value, Stop> {
    let store: &Store = call.interpreter.store;
    let illegal = |call: &mut Call<'_, '_>, why: &str| {
        let of = home.interface().name;
        call.type_error(&format!(
            "Failed to construct '{of}': Illegal constructor{why}"
        ))
    };
    let target = call.new_target;
    let found = active(call.interpreter, call.mem)
        .filter(|_| target != Value::object(call.callee))
        .and_then(|_| {
            let registry = registry(call.interpreter, call.mem);
            Registry::by_constructor(call.mem, registry, target)
        });
    let Some(definition) = found else {
        return Err(illegal(call, ""));
    };
    let of = call.mem.get(definition);
    if of.name() == of.local() {
        if home != Home::HTMLElement {
            let why = ": autonomous custom elements must extend HTMLElement";
            return Err(illegal(call, why));
        }
    } else if element_interface(store, QName::html(of.local())) != home {
        let why = ": localName does not match the HTML element interface";
        return Err(illegal(call, why));
    }
    let class = target.as_object().expect("new.target is an object");
    match call
        .interpreter
        .get(call.mem, class, Key::Name(Name::PROTOTYPE))
    {
        Got::Value(prototype) => made(call.interpreter, call.mem, definition, home, prototype)
            .map_err(|why| call.type_error(&why)),
        Got::Absent => made(
            call.interpreter,
            call.mem,
            definition,
            home,
            Value::UNDEFINED,
        )
        .map_err(|why| call.type_error(&why)),
        _ => {
            let given = [target, custom::value(definition), Value::int(home as i32)];
            Err(Stop::Run(web(store).construct, operands(given)))
        }
    }
}

/// `construct` where the page's code gives the `prototype` of the class in `A`.
pub fn construct_with(s: &mut Step<'_, '_>) -> Next {
    if s.stage() == 0 {
        return s.get(s.at(A), Key::Name(Name::PROTOTYPE), OWN, 1);
    }
    let home = Home::number(s.at(C).as_int().expect("an interface") as usize);
    let (definition, prototype) = (custom::definition_at(s.at(B)), s.at(OWN));
    match made(s.interpreter, s.mem, definition, home, prototype) {
        Ok(made) => Next::Return(made),
        Err(why) => s.type_error(&why),
    }
}

/// The element that the constructor gives: a new one, or the one that is upgraded.
fn made(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    definition: Ref<Definition>,
    home: Home,
    prototype: Value,
) -> Result<Value, String> {
    let prototype = prototype.as_object();
    let prototype =
        prototype.unwrap_or_else(|| Realm::home(mem, interpreter.realm, prototype_home(home)));
    let building = *mem.get(definition).building;
    let Some(last) = building.len().checked_sub(1) else {
        let (document, of) = (window::document(interpreter, mem), mem.get(definition));
        let (name, is) = (QName::html(of.local()), of.is());
        let new = node::element(interpreter.store, mem, document, name, Ref::NONE, 0);
        custom::set_state(mem, new, State::Custom, definition);
        custom::set_is(mem, new, is);
        mem.edit(new).prototype = prototype;
        return Ok(Value::object(new));
    };
    let element = building.get(mem, last).expect("inside the list");
    let Some(r) = element.as_object() else {
        let of = home.interface().name;
        return Err(format!(
            "Failed to construct '{of}': This instance is already constructed"
        ));
    };
    mem.edit(r).prototype = prototype;
    building.set(mem, last, Value::HOLE);
    Ok(element)
}

/// DOM §4.9 "create an element" of a definition with "synchronousCustomElements": the definition in `A`, the document in `B`, the name in
/// `C`, the is value in `D`, and in `E` the context of the member that asks, or a hole where the page's own markup does.
pub fn create(s: &mut Step<'_, '_>) -> Next {
    const GOT: usize = OWN;
    const CONSTRUCTED: i32 = 1;
    const FAILED: i32 = 2;
    const UPGRADED: i32 = 3;
    const SPOILED: i32 = 4;
    let store: &Store = s.interpreter.store;
    let (definition, document) = (custom::definition_at(s.at(A)), s.object(B));
    let name = QName::of_value(s.at(C)).expect("a name");
    let element = |s: &mut Step<'_, '_>| {
        let is = s.at(D);
        let new = node::element(store, s.mem, document, name, Ref::NONE, 0);
        if is != Value::HOLE {
            custom::set_is(s.mem, new, is);
        }
        new
    };
    let says = |s: &Step<'_, '_>, why: &str| match s.at(E).as_int() {
        Some(context) => web(store).refusal(context, why),
        None => why.to_owned(),
    };
    match s.stage() {
        0 => {
            let of = s.mem.get(definition);
            let (is_own, constructor) = (of.name() == of.local(), of.constructor);
            if is_own {
                s.catch_at(FAILED);
                return s.construct(constructor, &[], GOT, CONSTRUCTED);
            }
            let new = Value::object(element(s));
            s.set(D, new);
            s.catch_at(SPOILED);
            s.run(web(store).upgrade, [s.at(A), new], GOT, UPGRADED)
        }
        CONSTRUCTED => {
            let new = s.at(GOT).as_object();
            let is_one = |r: &Ref<Node>| platform::implements(store, s.mem, *r, Home::HTMLElement);
            let Some(new) = new.filter(is_one) else {
                return s.type_error(&says(s, "The result must implement HTMLElement interface"));
            };
            let of = s.mem.get(new);
            let wrong = if Attributes::len(s.mem, node::attributes(s.mem, new)) != 0 {
                "The result must not have attributes"
            } else if !of.first().is_none() {
                "The result must not have children"
            } else if !of.parent().is_none() {
                "The result must not have a parent"
            } else if of.owner() != document {
                "The result must be in the same document"
            } else if of.name().local_name(store) != name.local_name(store) {
                "The result must have the same localName"
            } else {
                node::set_prefix(s.mem, new, name.apart(store).1);
                return Next::Return(Value::object(new));
            };
            let why = says(s, wrong);
            let why = exception::object(s.interpreter, s.mem, "NotSupportedError", &why);
            Next::Throw(Value::object(why))
        }
        FAILED => {
            let error = s.caught();
            let new = element(s);
            let unknown = prototype_home(Home::HTMLUnknownElement);
            let prototype = Realm::home(s.mem, s.interpreter.realm, unknown);
            s.mem.edit(new).prototype = prototype;
            custom::set_state(s.mem, new, State::Failed, Ref::NONE);
            s.set(D, Value::object(new));
            s.run(web(store).report, [error], GOT, UPGRADED)
        }
        SPOILED => {
            let error = s.caught();
            s.run(web(store).report, [error], GOT, UPGRADED)
        }
        _ => Next::Return(s.at(D)),
    }
}

/// Makes the element for createElement() and createElementNS(), whose argument `options` is the last.
pub fn created(call: &mut Call<'_, '_>, name: QName, options: usize) -> Result<Value, Stop> {
    let (store, document) = (call.interpreter.store, call.this_node());
    // A text says what other browsers took it for once, and says nothing in Chrome 159.
    let is = match call.given(options).as_handle::<{ tag::STATE }, Row>() {
        Some(_) => call.given_field(options, 1),
        None => Value::HOLE,
    };
    let is = match is {
        Value::HOLE => is,
        _ => Value::name(store.intern(text::whole(store, call.mem, is)).0),
    };
    if let Some(found) = custom::definition(store, call.mem, document, name, is) {
        let context = web(store).context_of(store, call.mem, call.callee);
        let given = [
            custom::value(found),
            Value::object(document),
            name.value(),
            is,
            Value::int(context),
        ];
        return Err(Stop::Run(web(store).create, given));
    }
    let new = node::element(store, call.mem, document, name, Ref::NONE, 0);
    if is != Value::HOLE {
        custom::set_is(call.mem, new, is);
    }
    Ok(Value::object(new))
}

/// HTML §13.2.6.1 "create an element for a token" of a custom element, and its insertion: the parser in `A` waits with an element of
/// the name, in whose place the one goes that the constructor makes. `B` is whether a script writes what is read, and `C` whether the
/// parser is one of XML.
pub fn parsed(s: &mut Step<'_, '_>) -> Next {
    const NEW: usize = OWN;
    const FROM: usize = OWN + 1;
    const GOT: usize = OWN + 2;
    const CHECKED: i32 = 1;
    const MADE: i32 = 2;
    const CHANGED: i32 = 3;
    const INSERTED: i32 = 4;

    let store: &Store = s.interpreter.store;
    let parser = Reads::of_value([s.at(A), s.at(C)]);
    let held = parser.held(s.mem);
    let is_written = s.at(B) == Value::TRUE;
    let agent = active(s.interpreter, s.mem).expect("the parser asked it");
    let registry = |s: &Step<'_, '_>| node::customs(s.mem, s.mem.get(held).owner());
    let begins = |s: &mut Step<'_, '_>| {
        let from = Agent::push(s.mem, agent);
        s.set(FROM, Value::int(from as i32));
    };
    let ends = |s: &mut Step<'_, '_>, then| {
        let given = [Value::UNDEFINED, Value::FALSE, s.at(FROM)];
        s.run(web(store).react, given, GOT, then)
    };
    match s.stage() {
        0 => {
            let registry = registry(s);
            s.mem.edit(registry).refuses_markup += 1;
            if is_written {
                return s.to(CHECKED);
            }
            s.run(web(store).checkpoint, [], GOT, CHECKED)
        }
        CHECKED => {
            begins(s);
            let name = node::written(store, s.mem, held);
            let is = custom::is(s.mem, held);
            let document = s.mem.get(held).owner();
            let found = custom::definition(store, s.mem, document, name, is);
            let given = [
                custom::value(found.expect("a definition stays")),
                Value::object(document),
                name.value(),
                is,
                if is_written {
                    Value::int(web(store).context_by_name(Home::Document, "write"))
                } else {
                    Value::HOLE
                },
            ];
            s.run(web(store).create, given, NEW, MADE)
        }
        MADE => {
            let new = s.object(NEW);
            let all = node::attributes(s.mem, held);
            for i in 0..Attributes::len(s.mem, all) {
                let (name, value) = Attributes::get(s.mem, all, i).expect("inside the list");
                crate::element::change_of(s.interpreter, s.mem, new, name, Some(value));
            }
            ends(s, CHANGED)
        }
        CHANGED => {
            let registry = registry(s);
            s.mem.edit(registry).refuses_markup -= 1;
            begins(s);
            let new = s.object(NEW);
            parser.insert_held(s.interpreter, s.mem, new);
            if custom::state(s.mem, new) == State::Custom && tree::is_connected(s.mem, new) {
                custom::calls(s.mem, agent, new, CONNECTED, &[]);
            }
            ends(s, INSERTED)
        }
        _ => Next::Return(Value::UNDEFINED),
    }
}
