//! The interpreter. It keeps nothing between two instructions but the frame: a rest writes where the function goes on
//! into it, and any world of the instance can be run from there, by any thread.

use crate::access::{
    Decided, above, compared, decide, imported, plain, takes_key, wants_primitive,
};
use crate::assumed::Assumed;
use crate::bigint;
use crate::builtins::intl::Formats;
use crate::call::{Args, Invoke, is_constructor, receive};
use crate::convert::Unary;
use crate::date::Person;
use crate::iterate::Taken;
use crate::machine::{self, Machine, Next, Operands, Step, operands};
use crate::map::Map;
use crate::object::{Class, Environment, Object, ObjectValue, Row, flag, function, tag};
use crate::operate::{self, Fault, Kind};
use crate::property::{
    Got, Key, Place, Put, array_elements, attributes_of, got, names_of, shape_of, share,
};
use crate::realm::{Intrinsic, Realm};
use crate::spot;
use crate::store::{ACCESSOR, CONFIGURABLE, DICTIONARY, HIDDEN, Name, ShapeId, Store, WRITABLE};
use crate::text;
use crate::unknown::{self, Path, Question, as_unknown};
use crate::ways::{Named, Ways};
use renderer_base::hash::Numbered;
use renderer_base::{Text, Work};
use renderer_content::code::{Code, Compare, Math, Op, Reg, SPREADS, cell};
use renderer_content::source::Entry;
use renderer_heap::{Cells, FRAME, List, Mem, Ref, Stack, Value};
use std::any::Any;
use std::cell::{Cell, RefCell};
use std::sync::Arc;

/// Why the interpreter came back.
#[derive(Clone, Debug, PartialEq)]
pub enum Rest {
    /// The work given is done.
    Quantum,
    /// Enough was made for a trace.
    Full,
    /// The first frame returned.
    Done(Value),
    /// Nothing caught what was thrown.
    Thrown(Value),
    /// The instruction calls a function whose code of this number is to be made first: it runs again then. The path is
    /// charged nothing for it, as it paid for the whole text when it evaluated that.
    Missing(u32),
    /// The instruction asks what the path has not settled: it runs again once `Path::answer` said how the path goes on.
    /// `likely` is the answer the values' examples give.
    Fork {
        code: u32,
        at: u32,
        question: Question,
        likely: Option<bool>,
    },
    /// The path reads `source`, for a driver that asked for it with [`Interpreter::asks_sources`]. The read goes on with
    /// `example`, what the page itself would find there, if any, or with what [`machine::give`] puts in its place. `patterns`: a row of
    /// the patterns that its texts match, each with its flags behind it, or a hole where its name says them.
    Source {
        source: Name,
        example: Value,
        patterns: Value,
    },
    /// A native function that the host has is called with this value; or with a hole, where a script has ended that the host ran on
    /// top of it, and `threw` says whether by a throw that nothing caught. It returns what [`machine::answer`] says.
    Host {
        call: Name,
        value: Value,
        threw: bool,
    },
    /// The path evaluates a text: the driver has the store read it and gives the machine that rests its code's number, or why
    /// it is wrong, with [`crate::read`]. `given`: the text as the path has it.
    Read {
        text: Arc<Text>,
        entry: Entry,
        given: Value,
    },
    /// The path needs the program of this pattern of the store: the driver makes it with [`crate::pattern::make`].
    Pattern(u32),
    /// The path needs what is asked for outside of it, and what every world shares then. It goes on once that may have come.
    Outside,
    /// The path needs what this names and what is not built: it goes on no further.
    Gap(&'static str),
}

/// Why an instruction did nothing yet, so that it runs again.
enum Before {
    Question(Question),
    Missing(u32),
    Pattern(u32),
}

/// Why the frames on top of the stack stopped running.
pub enum Leave {
    Rest(Rest),
    /// Another frame stands on top.
    Frames,
    /// A machine is to run on these operands.
    Call(Machine, Operands),
    Invoke(Invoke),
    Throw(Value),
    /// The frame rests in the middle, as the instruction says.
    Suspend(Op),
}

/// What a property site met last: a thread's own, so that a path cannot tell whether it stood.
#[derive(Clone, Copy)]
struct Seen {
    shape: ShapeId,
    how: How,
    cell: u32,
    /// For a property of a prototype: the object's prototype, and the prototype's own if the property is there.
    first: Ref<Object>,
    first_shape: ShapeId,
    second: Ref<Object>,
    second_shape: ShapeId,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum How {
    Nothing,
    Own,
    First,
    Second,
    /// Of the global object, whose keys lie in a map: at the position `cell`.
    Entry,
    /// The key was added, which led to the shape in `first_shape`.
    Added,
}

/// How many shapes of values without a property say that a site asks any value for it.
///
/// A heuristic, counted on three apps that the solver is worked on with (Airflow, NocoDB, Open WebUI): docs/scheduler-policy.md has the counts.
const PROBED: usize = 4;
const NO_SHAPE: ShapeId = ShapeId(u32::MAX);
const UNSEEN: Seen = Seen {
    shape: NO_SHAPE,
    how: How::Nothing,
    cell: 0,
    first: Ref::NONE,
    first_shape: NO_SHAPE,
    second: Ref::NONE,
    second_shape: NO_SHAPE,
};

/// Runs a machine with a value as a task of the realm so many milliseconds later.
pub type Later = fn(&mut Interpreter<'_>, &mut Mem, Ref<Realm>, (Machine, Value), f64);

/// The interpreter of a thread: the store it reads and what it remembers of it.
pub struct Interpreter<'s> {
    pub store: &'s Store,
    seen: Vec<Seen>,
    /// The value in JSON of which the page called a member that is no function, as no JSON holds one: its place, for who takes this.
    pub no_function: Option<Ref<spot::Spot>>,
    /// The shapes of the first values of which each site read a property that they had not: see [`Interpreter::probes`].
    lacked: Vec<[ShapeId; PROBED]>,
    pub ways: Ways,
    pub(crate) named: Named,
    /// The shapes that new objects begin with: an object without keys, a function that constructs, an array, the
    /// `prototype` of a function, a method, a class, the result of an iterator, and a built-in.
    pub roots: [ShapeId; 8],
    /// Those of the path that runs, as long as it does.
    pub path: Ref<Path>,
    pub realm: Ref<Realm>,
    /// Whether that is another than the first of the path: see `enter_realm`.
    pub is_inner: bool,
    /// HTML §8.1.3.3 "incumbent realm", for a machine that is in the tables' `asks_caller`, while it runs.
    pub caller: Ref<Realm>,
    /// What a machine leaves here gets the place in the page's script that its step stands behind: see `trace::place_of_step`.
    pub wants_place: Cell<Ref<Row>>,
    /// What `print` was given.
    pub printed: Vec<String>,
    /// The codes of the functions that a run made since somebody took these, but for those that are known.
    pub made: RefCell<Vec<u32>>,
    pub known: Numbered<u32, ()>,
    /// What the tables' `thread` made.
    pub thread: Box<dyn Any + Send>,
    /// Whether a run rests at each read of a source.
    pub asks_sources: bool,
    /// Whose machine the page finds itself on.
    pub person: Person,
    /// The host's, or none where nobody has a clock.
    pub later: Option<Later>,
    pub formats: Formats,
    /// Where the instructions of WebAssembly have the registers of the frames that run: see `wasm::run`. Nothing stands in it between two steps.
    pub registers: Vec<u64>,
    /// What the clock of a new path shows, in milliseconds since 1970 in UTC.
    pub start: f64,
    /// How much later it is, by all that says a date, than the path's clock has it, in milliseconds: for a path that is made again at another
    /// time.
    pub skew: f64,
    /// Behind what no clock is, on the visit that a person has before them: the person's, as who runs the page told it last. Less than any time
    /// elsewhere.
    pub real: f64,
    /// What the draws of a new path begin with.
    pub seed: u64,
    /// What is left of the run's work while a built-in runs that takes one step: see `Interpreter::spend`.
    pub room: i64,
    /// Whether each built-in that may take one step runs as its machine all the same, by which a test compares the two.
    pub by_machines: bool,
    /// The function whose next call a run rests at, as at the first one of any: its number, or -1 for none.
    pub meets: i64,
}

/// The keys that a rest leaves out, in so many cells or in an array.
#[cold]
fn left_out(mem: &Mem, frame: &[Value; FRAME], at: (Reg, u8), work: &mut Work) -> Vec<Value> {
    let (keys, count) = at;
    if count != SPREADS {
        return frame[keys as usize..][..count as usize].to_vec();
    }
    let keys = elements_of(mem, frame[keys as usize]);
    work.charge(u64::from(keys.len() / 8));
    (0..keys.len()).filter_map(|i| keys.get(mem, i)).collect()
}

/// The realm's record. A call, or the compiler works out where that lies ahead of each stretch of instructions between two calls.
#[inline(never)]
fn of_realm(mem: &Mem, realm: Ref<Realm>) -> &Realm {
    mem.get(realm)
}

/// The elements of an array that only the code itself has.
fn elements_of(mem: &Mem, array: Value) -> Cells {
    let r = array.as_object().expect("an array that the code made");
    *mem.get(array_elements(mem.get(r))).list
}

/// How many jobs run before the list of them is made shorter.
const RAN: u64 = 1024;

impl<'s> Interpreter<'s> {
    pub fn new(store: &'s Store) -> Interpreter<'s> {
        let ordinary = ShapeId::root(0);
        let own = ShapeId::root(Class::Function.own());
        let named = store.grown(own, Name::LENGTH, CONFIGURABLE);
        let named = store.grown(named, Name::NAME, CONFIGURABLE);
        let native = ShapeId::root(Class::Native.own());
        let native = store.grown(native, Name::LENGTH, CONFIGURABLE);
        Interpreter {
            store,
            seen: Vec::new(),
            no_function: None,
            lacked: Vec::new(),
            roots: [
                ordinary,
                store.grown(named, Name::PROTOTYPE, WRITABLE),
                ShapeId::root(Class::Array.own()),
                store.grown(ordinary, Name::CONSTRUCTOR, HIDDEN),
                named,
                store.grown(named, Name::PROTOTYPE, 0),
                shape_of(store, ordinary, &[Name::VALUE, Name::DONE]),
                store.grown(native, Name::NAME, CONFIGURABLE),
            ],
            path: Ref::NONE,
            realm: Ref::NONE,
            is_inner: false,
            caller: Ref::NONE,
            wants_place: Cell::new(Ref::NONE),
            printed: Vec::new(),
            made: RefCell::default(),
            known: Numbered::default(),
            thread: (store.tables.thread)(store),
            asks_sources: false,
            person: Person::default(),
            later: None,
            formats: Formats::default(),
            registers: Vec::new(),
            start: 0.0,
            skew: 0.0,
            real: f64::NEG_INFINITY,
            seed: 0,
            meets: -1,
            room: 0,
            by_machines: false,
            ways: Ways::new(),
            named: Named::new(),
        }
    }

    /// A path that has run nothing, in a new realm.
    pub fn path(&mut self, mem: &mut Mem) -> Ref<Path> {
        let realm = self.make_realm(mem, false, 1);
        let (jobs, joining) = (Row::of(mem, List::default()), Row::of(mem, List::default()));
        let (path, new) = mem.make::<Path>(0);
        (new.realm, new.jobs, new.joining) = (realm, jobs, joining);
        (new.time, new.draws) = (self.start, self.seed);
        new.secret = [self.seed; 4];
        self.path = path;
        path
    }

    /// Another agent of the path that runs, whose realm this is, and which has jobs and modules of its own. Its clock shows what the
    /// path's does.
    ///
    /// ECMAScript §9.6 Agents. What is drawn at random in it follows from what the path draws next.
    pub fn another_agent(&mut self, mem: &mut Mem, realm: Ref<Realm>) -> Ref<Path> {
        let secret = [(); 4].map(|()| self.draw_secret(mem));
        let of = mem.get(self.path);
        let (time, is_plain) = (of.time, of.is_plain);
        let (jobs, joining) = (Row::of(mem, List::default()), Row::of(mem, List::default()));
        let (path, new) = mem.make::<Path>(0);
        (new.realm, new.jobs, new.joining) = (realm, jobs, joining);
        (new.time, new.is_plain) = (time, is_plain);
        (new.draws, new.secret) = (secret[0], secret);
        path
    }

    /// Gives the path a new realm in the place of the one it has, with none of the jobs, modules and joins of that.
    pub fn renew(&mut self, mem: &mut Mem) {
        let realm = self.make_realm(mem, false, 1);
        let (jobs, joining) = (Row::of(mem, List::default()), Row::of(mem, List::default()));
        let path = mem.edit(self.path);
        (path.realm, path.jobs, path.jobs_run, path.joining) = (realm, jobs, 0, joining);
        (path.modules, path.imports) = (Ref::NONE, Ref::NONE);
        (path.rejected, path.handled_late) = (Ref::NONE, Ref::NONE);
    }

    /// Charges the path for the making of a pattern the first time that it asks for it, whoever made it: a literal in a function that is
    /// called often is compiled once.
    pub fn pays_for(&self, mem: &mut Mem, id: u32, made: u64, work: &mut Work) {
        let known = mem.get(self.path).patterns.some();
        let patterns = known.unwrap_or_else(|| Map::new(mem));
        mem.edit(self.path).patterns = patterns;
        let id = Value::int(id as i32);
        if Map::find(self.store, mem, patterns, id).is_none() {
            Map::add(self.store, mem, patterns, id, Value::HOLE, Value::HOLE);
            work.charge(made);
        }
    }

    /// Lets go of what it keeps of where names were found.
    #[cfg(debug_assertions)]
    pub fn lets_go(&mut self) {
        (self.ways, self.named) = (Ways::new(), Named::new());
        self.seen.fill(UNSEEN);
    }

    /// Says which path the interpreter's own methods are about, before they are called from outside of a run.
    pub fn stand(&mut self, mem: &Mem, path: Ref<Path>) {
        (self.path, self.realm) = (path, mem.get(path).realm);
        self.is_inner = mem.get(self.realm).is_inner != 0;
        self.seen.resize(self.store.site_count(), UNSEEN);
        (self.lacked).resize(self.store.site_count(), [NO_SHAPE; PROBED]);
    }

    /// The site read a property of a value of this shape, which has it not.
    pub fn lacks_at(&mut self, site: usize, shape: ShapeId) {
        let of = &mut self.lacked[site];
        if !of.contains(&shape)
            && let Some(free) = of.iter_mut().find(|of| **of == NO_SHAPE)
        {
            *free = shape;
        }
    }

    /// Whether the site looks at any value for a mark that a library puts on its own, as `value.__v_isRef` does, and not for what a value of the
    /// page's has there. It says something of what a reply holds only where it is seldom left without an answer.
    pub fn probes(&self, site: usize) -> bool {
        self.lacked[site][PROBED - 1] != NO_SHAPE
    }

    /// The site that reads this name last before an instruction, if one of the few before it does.
    pub fn site_before(&self, code: u32, at: usize, name: Name) -> Option<usize> {
        const NEAR: usize = 16;
        let code = self.store.code(code);
        let near = code.ops[..at].iter().rev().take(NEAR);
        let mut sites = near.filter_map(|op| match op {
            Op::GetProperty { site, .. } => Some(*site),
            _ => None,
        });
        let site = sites.find(|site| code.sites[*site as usize].name == name)?;
        Some((code.first_site + site) as usize)
    }

    /// Sites this thread remembers something for.
    pub fn sites(&self) -> usize {
        self.seen.len()
    }

    /// The value of the global object's own property `name`, for who runs the script.
    pub fn global(&mut self, mem: &mut Mem, path: Ref<Path>, name: Name) -> Value {
        self.stand(mem, path);
        let global = mem.get(self.realm).global;
        self.get_now(mem, global, Key::of(self.store, name))
    }

    /// Puts the frame of the script `code` on an empty stack, where `run` finds it.
    pub fn enter(&mut self, mem: &mut Mem, stack: &mut Stack, path: Ref<Path>, code: u32) {
        self.enter_script(mem, stack, path, code, Value::UNDEFINED);
    }

    /// The same of a script that was loaded as this text says, which is its [[HostDefined]] too.
    pub fn enter_script(
        &mut self,
        mem: &mut Mem,
        stack: &mut Stack,
        path: Ref<Path>,
        code: u32,
        script: Value,
    ) {
        self.stand(mem, path);
        let root = self.root(mem, script, Value::HOLE, script);
        let function = self.closure(mem, code, root, renderer_content::code::Form::Plain);
        let global = Value::object(mem.get(self.realm).global);
        let code = self.store.code(code);
        self.push_function(mem, stack, code, function, global, Value::UNDEFINED, &[]);
    }

    /// Puts the machine on an empty stack.
    pub fn begin(
        &mut self,
        mem: &mut Mem,
        stack: &mut Stack,
        path: Ref<Path>,
        machine: Machine,
        given: &machine::Operands,
    ) {
        self.stand(mem, path);
        self.push_machine(mem, stack, machine, given);
    }

    /// Whether a microtask waits.
    pub fn has_jobs(&self, mem: &Mem) -> bool {
        let path = mem.get(self.path);
        mem.get(path.jobs).cells.len() > path.jobs_run as u32
    }

    /// The operands of `Machine::Job` for the path's next job, which is taken from its queue.
    pub fn next_job(&self, mem: &mut Mem) -> Option<machine::Operands> {
        let path = self.path;
        let (jobs, run) = (mem.get(path).jobs, mem.get(path).jobs_run);
        let list = *mem.get(jobs).cells;
        let Some(job) = list.get(mem, run as u32) else {
            mem.edit(jobs).cells = List::default();
            mem.edit(path).jobs_run = 0;
            return None;
        };
        list.set(mem, run as u32, Value::HOLE);
        let run = run + 1;
        // One that always has another job is never empty, so what ran is let go of now and then.
        let is_many = run >= RAN;
        mem.edit(path).jobs_run = if is_many { 0 } else { run };
        if is_many {
            let all = std::mem::take(&mut mem.edit(jobs).cells);
            let left = all.without_first(mem, run as u32);
            mem.edit(jobs).cells = left;
        }
        let cells = *mem.get(Row::at(job)).cells;
        let mut given = [Value::HOLE; machine::OPERANDS];
        for (i, cell) in given.iter_mut().enumerate() {
            *cell = cells.get(mem, i as u32).unwrap_or(Value::HOLE);
        }
        Some(given)
    }

    /// Puts the frame that runs the path's next job on an empty stack: whether there is one.
    pub fn enter_job(&mut self, mem: &mut Mem, stack: &mut Stack, path: Ref<Path>) -> bool {
        self.stand(mem, path);
        let Some(job) = self.next_job(mem) else {
            return false;
        };
        self.push_machine(mem, stack, Machine::Job, &job);
        true
    }

    /// ECMAScript §10.2.3 OrdinaryFunctionCreate and what the kinds of functions add to it.
    pub fn closure(
        &self,
        mem: &mut Mem,
        code: u32,
        outer: Ref<Environment>,
        form: renderer_content::code::Form,
    ) -> Ref<Object> {
        use renderer_content::code::Form;
        let (shape, above) = match form {
            Form::Normal => (1, None),
            Form::Plain => (4, None),
            Form::Generator => (1, Some(Intrinsic::GeneratorFunctionPrototype)),
            Form::Async => (4, Some(Intrinsic::AsyncFunctionPrototype)),
            Form::AsyncGenerator => (1, Some(Intrinsic::AsyncGeneratorFunctionPrototype)),
        };
        let above = match above {
            None => mem.get(self.realm).function_prototype,
            Some(above) => self.intrinsic(mem, above),
        };
        let shape = self.roots[shape];
        let (r, object) = Object::make(mem, Class::Function, shape, above, function::ROOM);
        object.set_own_cell(function::CODE, Value::int(code as i32));
        object.set_own_cell(function::ENVIRONMENT, environment(outer));
        if self.is_inner {
            object.raise(flag::INNER);
        } else if !self.known.contains_key(&code) {
            let mut made = self.made.borrow_mut();
            if made.last() != Some(&code) {
                made.push(code);
            }
        }
        r
    }

    /// `Interpreter::get` of a name, and what the site remembers of it.
    #[inline(never)]
    pub fn get_at(&mut self, mem: &mut Mem, from: Ref<Object>, name: Name, site: usize) -> Got {
        let shape = mem.get(from).shape();
        if let Some(got) = self.ways.find(self.store, mem, from, name) {
            if let Some(way) = self.ways.to_value(shape, name) {
                let [first, second, ..] = way.above;
                self.seen[site] = Seen {
                    shape,
                    how: [How::Own, How::First, How::Second][usize::from(way.climbs)],
                    cell: way.cell,
                    first: first.0,
                    first_shape: first.1,
                    second: second.0,
                    second_shape: second.1,
                };
            }
            return got;
        }
        let (mut at, mut depth) = (from, 0);
        let mut first = (Ref::NONE, NO_SHAPE);
        // An object whose keys lie in a map says nothing by its shape.
        let mut remembers = true;
        loop {
            let object = mem.get(at);
            if object.is(Class::Proxy) {
                return Got::Proxy(at);
            }
            let above = object.prototype;
            remembers &= object.shape() != DICTIONARY
                && !matches!(
                    object.class(),
                    Class::TypedArray | Class::Namespace | Class::NamedElement
                );
            if depth == 1 {
                first = (at, object.shape());
            }
            if object.class().is_exotic()
                && let Some(getter) =
                    (self.store.tables.exotic.reads)(self, mem, at, Key::Name(name))
            {
                return Got::Getter(getter);
            }
            if let Some(question) = self.asks_name(mem, at, Key::Name(name)) {
                return Got::Ask(question);
            }
            if let Some(property) = self.own(mem, at, Key::Name(name)) {
                if let Place::Cell(cell) | Place::Entry(_, cell) = property.place {
                    let found = Some((cell, property.is_accessor()));
                    self.ways.note(mem, (from, name), depth, found);
                }
                if let (Place::Entry(_, position), 0) = (property.place, depth) {
                    self.seen[site] = Seen {
                        how: How::Entry,
                        cell: position,
                        ..UNSEEN
                    };
                }
                if let (Place::Cell(cell), true) = (property.place, remembers)
                    && !property.is_accessor()
                {
                    let how = [How::Own, How::First, How::Second].get(depth).copied();
                    self.seen[site] = Seen {
                        shape,
                        how: how.unwrap_or(How::Nothing),
                        cell,
                        first: first.0,
                        first_shape: first.1,
                        second: at,
                        second_shape: mem.get(at).shape(),
                    };
                }
                return got(mem, property);
            }
            match above.some() {
                Some(above) => at = above,
                None => {
                    self.ways.note(mem, (from, name), depth, None);
                    return Got::Absent;
                }
            }
            depth += 1;
        }
    }

    /// The value of the object's own property that the site found when it had this shape.
    pub fn seen_own(&self, mem: &Mem, r: Ref<Object>, site: usize) -> Option<Value> {
        let (object, seen) = (mem.get(r), &self.seen[site]);
        if seen.how != How::Own || seen.shape != object.shape() {
            return None;
        }
        Some(object.at(mem, seen.cell)).filter(|v| *v != Value::HOLE)
    }

    /// The value of the global object's property `name` that the site found in the map of its keys.
    fn seen_entry(&self, mem: &Mem, global: Ref<Object>, name: Name, site: usize) -> Option<Value> {
        let map = names_of(mem, global);
        let entry = Map::entry(mem, map, self.seen[site].cell)?;
        let is_plain = attributes_of(entry.beside) & ACCESSOR == 0 && entry.value != Value::HOLE;
        // Another key has the place where the map was packed since, and one that is unknown may be this one.
        let is_its = entry.key == Value::name(name.0) && !mem.get(map).has_unknown_key();
        (is_its && is_plain).then_some(entry.value)
    }

    /// What the site of a global name remembers holds while the scripts' own declarations have this shape. So many that they have none may
    /// come to have the name with nothing to show for it.
    pub fn seen_beside(&mut self, site: usize, shape: ShapeId) {
        self.seen[site].first_shape = if shape == DICTIONARY { NO_SHAPE } else { shape };
    }

    /// `Interpreter::put` of a name, and what the site remembers of it.
    #[inline(never)]
    pub fn put_at(
        &mut self,
        mem: &mut Mem,
        r: Ref<Object>,
        name: Name,
        value: Value,
        site: usize,
    ) -> Put {
        let shape = mem.get(r).shape();
        let put = self.put_name(mem, r, name, value);
        if let Some(cell) = self.writes(mem.get(r), (name, shape), &put) {
            let now = mem.get(r).shape();
            let how = if now == shape { How::Own } else { How::Added };
            self.seen[site] = Seen {
                shape,
                how,
                cell,
                first_shape: now,
                ..UNSEEN
            };
        }
        put
    }

    /// The cell that a value of the name went into, where another object of the shape that this one had is written the same way.
    fn writes(&self, object: &Object, (name, shape): (Name, ShapeId), put: &Put) -> Option<u32> {
        let is_said = matches!(put, Put::Done)
            && shape != DICTIONARY
            && object.shape() != DICTIONARY
            && !object.is(Class::TypedArray)
            && name != Name::PROTO;
        let found = is_said.then(|| self.ways.own(self.store, object.shape(), name))?;
        let (cell, attributes) = found?;
        (attributes & (WRITABLE | ACCESSOR) == WRITABLE).then_some(cell)
    }

    /// `put` of a name into the object that is the receiver, by the way that another of its shape was written if there is one.
    pub fn put_name(&mut self, mem: &mut Mem, r: Ref<Object>, name: Name, value: Value) -> Put {
        let object = mem.get(r);
        let shape = object.shape();
        if let Some(write) = self.ways.find_write(object, name)
            && (write.becomes == shape || takes_key(mem, r))
        {
            Interpreter::write_cell(mem, r, (write.cell, write.becomes), value);
            return Put::Done;
        }
        let put = self.put(mem, r, Key::Name(name), value, Value::object(r));
        if let Some(cell) = self.writes(mem.get(r), (name, shape), &put) {
            self.ways.note_write(mem.get(r), (name, shape), cell);
        }
        put
    }

    /// Puts a value into a cell of the object, which has this shape from then on. Whether the value lies in the object itself.
    #[inline(always)]
    fn write_cell(
        mem: &mut Mem,
        r: Ref<Object>,
        (index, shape): (u32, ShapeId),
        value: Value,
    ) -> bool {
        let object = mem.edit(r);
        let is_near = match object.near_mut(index) {
            Some(cell) => {
                *cell = value;
                true
            }
            None => false,
        };
        if object.shape() != shape {
            object.reshape(shape);
        }
        if !is_near {
            Object::set_far(mem, r, index, value);
        }
        is_near
    }

    /// An Error of the realm with `text` as its message: ECMAScript §20.5.6 NativeError Object Structure.
    #[cold]
    pub fn error(&mut self, mem: &mut Mem, of: Intrinsic, text: &str) -> Value {
        let above = self.intrinsic(mem, of);
        let (r, _) = Object::make(mem, Class::Error, self.roots[0], above, 3);
        let message = Value::name(self.store.name(text).0);
        self.give_trace(mem, r, message);
        self.define_own(mem, r, Key::Name(Name::MESSAGE), message, HIDDEN);
        Value::object(r)
    }

    pub fn type_error(&mut self, mem: &mut Mem, text: &str) -> Value {
        self.error(mem, Intrinsic::TypeErrorPrototype, text)
    }

    pub fn range_error(&mut self, mem: &mut Mem, text: &str) -> Value {
        self.error(mem, Intrinsic::RangeErrorPrototype, text)
    }

    /// ECMAScript §7.1.19 ToPropertyKey ( argument ) of a primitive value.
    ///
    /// Residual: a long text is read in one step, since interning it is one act of the store. The diff that gives the
    /// store a reader of pieces makes a machine of it; until then a key of a million units takes one step.
    pub fn key(&self, mem: &Mem, v: Value) -> Key {
        if let Some(at @ 0..) = v.as_int() {
            return Key::Index(at as u32);
        }
        let known = match v.as_name() {
            Some(_) => Some(v),
            None => unknown::known(mem, v),
        };
        let Some(v) = known else {
            return Key::Open(v);
        };
        if let Some(name) = v.as_name() {
            return Key::of(self.store, Name(name));
        }
        if let Some(name) = v.as_symbol() {
            return Key::Name(Name(name));
        }
        if let Some(v) = v.as_number() {
            if v >= 0.0 && f64::from(v as u32) == v && v as u32 != u32::MAX {
                return Key::Index(v as u32);
            }
            return Key::Name(self.store.name(&crate::number::text(v)));
        }
        if text::is_text(v) {
            return self.named.key(self.store, mem, v);
        }
        Key::Name(match operate::kind(v) {
            Kind::Undefined => Name::UNDEFINED,
            Kind::Null => Name::NULL,
            Kind::Boolean(v) => {
                if v {
                    Name::TRUE
                } else {
                    Name::FALSE
                }
            }
            Kind::BigInt(r) => {
                return Key::of(
                    self.store,
                    self.store.name(&crate::bigint::text(mem, r, 10)),
                );
            }
            kind => unreachable!("{kind:?} is converted to a key before"),
        })
    }

    /// A symbol of the path's own: ECMAScript §20.4.1.1 Symbol ( [ description ] ), or a private name.
    pub fn new_symbol(&mut self, mem: &mut Mem, description: Option<Name>, private: bool) -> Value {
        use renderer_content::store::{Symbol, SymbolSort};
        let path = mem.edit(self.path);
        path.symbols += 1;
        let number = path.symbols;
        let sort = if private {
            SymbolSort::Private(Some(number))
        } else {
            SymbolSort::Made(number)
        };
        Value::name(self.store.symbol_of(Symbol { description, sort }).0)
    }

    /// Runs the world's frames until the work given is done, enough was made for a trace, or no frame is left.
    pub fn run(
        &mut self,
        mem: &mut Mem,
        stack: &mut Stack,
        path: Ref<Path>,
        work: &mut Work,
    ) -> Rest {
        self.stand(mem, path);
        let (mut invoke, mut suspended) = (None, None);
        loop {
            let leave = if let Some(call) = invoke.take() {
                match stack.is_deep() {
                    true => Leave::Throw(self.too_deep(mem)),
                    false => {
                        let leave = self.invoke(mem, stack, work, call);
                        if matches!(leave, Leave::Frames) && mem.full() {
                            return Rest::Full;
                        }
                        leave
                    }
                }
            } else if let Some(op) = suspended.take() {
                self.suspend(mem, stack, op)
            } else {
                let machine = stack.frame()[machine::cell::MACHINE as usize].as_int();
                let was_answered = mem.get(path).is_answered();
                let leave = match machine {
                    Some(machine) => self.drive(mem, stack, work, Machine::of(machine)),
                    None => self.execute(mem, stack, work),
                };
                debug_assert!(
                    !(was_answered && mem.get(path).is_answered())
                        || matches!(leave, Leave::Rest(Rest::Full | Rest::Quantum)),
                    "the step that asked has to ask again and take the answer: {machine:?}"
                );
                leave
            };
            match leave {
                Leave::Rest(rest) => return rest,
                Leave::Frames => {}
                Leave::Call(..) if stack.is_deep() => {
                    let error = self.too_deep(mem);
                    self.thrown_at(mem, stack, error);
                    if !self.unwind(mem, stack, error) {
                        return Rest::Thrown(error);
                    }
                }
                Leave::Call(machine, given) => self.push_machine(mem, stack, machine, &given),
                Leave::Invoke(call) => invoke = Some(call),
                Leave::Suspend(op) => suspended = Some(op),
                Leave::Throw(value) => {
                    self.thrown_at(mem, stack, value);
                    if !self.unwind(mem, stack, value) {
                        return Rest::Thrown(value);
                    }
                }
            }
        }
    }

    /// What a call throws where the stack is deep.
    #[cold]
    #[inline(never)]
    pub fn too_deep(&mut self, mem: &mut Mem) -> Value {
        let text = "Maximum call stack size exceeded";
        self.error_of_wasm(mem, Intrinsic::RangeErrorPrototype, text)
    }

    /// WebAssembly §4.2.13 "Exception Instances" are none of these: an error that no `catch_all` has, by whomever it is thrown again.
    pub fn error_of_wasm(&mut self, mem: &mut Mem, of: Intrinsic, text: &str) -> Value {
        let error = self.error(mem, of, text);
        let r = error.as_object().expect("just made");
        self.set_field(mem, r, Name::UNCAUGHT, Value::TRUE);
        error
    }

    /// ECMAScript §6.2.4 The Completion Record Specification Type: looks for the handler of a throw, frame by frame.
    /// Whether there is one, at which the running frame then goes on.
    #[cold]
    fn unwind(&self, mem: &mut Mem, stack: &mut Stack, value: Value) -> bool {
        loop {
            let frame = stack.frame();
            if frame[machine::cell::MACHINE as usize].as_int().is_none() {
                let code = self.store.code(running(mem, frame));
                let at = resting(frame) as u32 - 1;
                let handler = code.handlers.iter().find(|h| h.from <= at && at < h.to);
                if let Some(handler) = handler {
                    frame[handler.value as usize] = value;
                    frame[cell::PC as usize] = Value::int(handler.at as i32);
                    return true;
                }
            } else if let Some(stage) = frame[machine::cell::CATCH as usize].as_int() {
                frame[machine::cell::STAGE as usize] = Value::int(stage);
                frame[machine::cell::CATCH as usize] = value;
                return true;
            }
            let first = stack.at_first();
            stack.pop(mem);
            if first {
                return false;
            }
        }
    }

    /// The instructions of a function that has more of something than a frame has cells.
    #[cold]
    #[inline(never)]
    fn wide(&mut self, mem: &mut Mem, frame: &mut [Value; FRAME], op: Op, work: &mut Work) {
        match op {
            Op::Argument { to, array, index } => {
                let elements = elements_of(mem, frame[array as usize]);
                let v = elements.get(mem, index).unwrap_or(Value::UNDEFINED);
                frame[to as usize] = v;
            }
            Op::ArgumentsFrom { to, array, from } => {
                let elements = elements_of(mem, frame[array as usize]);
                work.charge(u64::from(elements.len() / 8));
                let left = (from..elements.len()).filter_map(|i| elements.get(mem, i));
                let left: Vec<Value> = left.collect();
                let list = List::default().extend(mem, left);
                frame[to as usize] = self.array(mem, list);
            }
            Op::Spill {
                from,
                count,
                value,
                to,
            } => {
                let value = frame[value as usize];
                let cells = &frame[from as usize..][..count as usize];
                let kept = List::default().extend(mem, cells.iter().copied());
                frame[from as usize] = Row::value(Row::of(mem, kept));
                frame[to as usize] = value;
            }
            Op::Unspill {
                from,
                count,
                value,
                to,
            } => {
                let value = frame[value as usize];
                let kept = *mem.get(Row::at(frame[from as usize])).cells;
                for i in 0..count {
                    let cell = kept.get(mem, u32::from(i));
                    frame[usize::from(from + i)] = cell.expect("a cell that was kept");
                }
                frame[to as usize] = value;
            }
            op => unreachable!("{op:?} is no such instruction"),
        }
    }

    /// Runs the machine on top of the stack until it returns, calls another or the work is done.
    fn drive(
        &mut self,
        mem: &mut Mem,
        stack: &mut Stack,
        work: &mut Work,
        machine: Machine,
    ) -> Leave {
        if self.store.tables.asks_caller.contains(&machine.number()) {
            self.caller = self.realm_before(mem, stack);
        }
        let value = loop {
            if work.is_done() {
                return Leave::Rest(Rest::Quantum);
            }
            if mem.full() {
                return Leave::Rest(Rest::Full);
            }
            let mut step = Step {
                interpreter: self,
                mem,
                frame: stack.cells(),
                work,
            };
            let next = machine.step(&mut step);
            if !self.wants_place.get().is_none() {
                self.place_of_step(mem, stack);
            }
            match next {
                Next::More => {}
                Next::Return(value) => break value,
                Next::Throw(value) => return Leave::Throw(value),
                Next::Call(machine, given) => return Leave::Call(machine, given),
                Next::Invoke(call) => return Leave::Invoke(call),
                Next::Tail(call) => {
                    if stack.at_first() {
                        // The first frame's result is the run's own, so something has to stand there for it.
                        self.begin_tail(mem, stack);
                    } else {
                        stack.pop(mem);
                    }
                    return Leave::Invoke(call);
                }
                Next::Become(machine, given) => {
                    if stack.at_first() {
                        self.begin_tail(mem, stack);
                    } else {
                        stack.pop(mem);
                    }
                    return Leave::Call(machine, given);
                }
                Next::Resume { frame, value, how } => {
                    if stack.at_first() {
                        self.begin_tail(mem, stack);
                    } else {
                        stack.pop(mem);
                    }
                    return self.resume(mem, stack, frame, value, how);
                }
                Next::Ask(question) => {
                    question.check(mem, machine);
                    match decide(self.store, mem, self.path, &question) {
                        // The step runs again; a unit of work is for that it was asked.
                        Decided::No | Decided::Yes => work.charge(1),
                        Decided::Not => {
                            let likely = question.likely(self.store, mem);
                            // A job that calls nobody stands nowhere.
                            let (code, at) = calls(mem, stack).next().unwrap_or((u32::MAX, 0));
                            return Leave::Rest(Rest::Fork {
                                code,
                                at,
                                question,
                                likely,
                            });
                        }
                    }
                }
                Next::Host { call, value, threw } => {
                    return Leave::Rest(Rest::Host { call, value, threw });
                }
                Next::Trace { of, below } => {
                    self.trace(mem, stack, of, below);
                    work.charge(1);
                }
                Next::Caller { into } => {
                    let call = self.caller(mem, stack);
                    let call = call.map_or(Value::UNDEFINED, |call| {
                        let cells = List::default().extend(mem, call.cells());
                        Row::value(Row::of(mem, cells))
                    });
                    stack.frame()[into] = call;
                }
                Next::Activation {
                    function,
                    asked,
                    into,
                } => stack.frame()[into] = self.activation(mem, stack, function, asked),
                Next::Wait { value, promise } => {
                    let frame = self.put_aside(mem, stack);
                    let given = operands([value, frame, promise]);
                    self.push_machine(mem, stack, Machine::Await, &given);
                    return Leave::Frames;
                }
                Next::NotIterable { of, into } => {
                    let text = self.not_iterable(mem, stack, of);
                    stack.frame()[into] = crate::text::of_str(mem, &text);
                }
                Next::Source {
                    source,
                    example,
                    patterns,
                } => {
                    return Leave::Rest(Rest::Source {
                        source,
                        example,
                        patterns,
                    });
                }
                Next::Read { text, entry, given } => {
                    return Leave::Rest(Rest::Read { text, entry, given });
                }
                Next::Pattern(id) => {
                    if self.store.pattern(id).made().is_none() {
                        return Leave::Rest(Rest::Pattern(id));
                    }
                }
                Next::Outside => return Leave::Rest(Rest::Outside),
                Next::Gap(gap) => return Leave::Rest(Rest::Gap(gap)),
            }
        };
        let first = stack.at_first();
        stack.pop(mem);
        if first {
            return Leave::Rest(Rest::Done(value));
        }
        self.deliver(mem, stack, value)
    }

    /// Makes the first frame one that returns what is called for it.
    #[cold]
    fn begin_tail(&self, mem: &mut Mem, stack: &mut Stack) {
        stack.pop(mem);
        self.push_machine(mem, stack, Machine::Constructed, &operands([Value::HOLE]));
        let frame = stack.frame();
        frame[machine::cell::INTO as usize] = Value::int(machine::OWN as i32);
    }

    /// Does what the function on top of the stack leaves for as `run` does it, as far as a function stands there again. Nothing then, or what `run`
    /// has to do.
    #[inline(never)]
    fn settles(
        &mut self,
        mem: &mut Mem,
        stack: &mut Stack,
        work: &mut Work,
        mut leave: Leave,
    ) -> Option<Leave> {
        loop {
            leave = match leave {
                Leave::Call(machine, given) if !stack.is_deep() => {
                    self.push_machine(mem, stack, machine, &given);
                    Leave::Frames
                }
                Leave::Invoke(call) if !stack.is_deep() => self.invoke(mem, stack, work, call),
                Leave::Frames => Leave::Frames,
                leave => return Some(leave),
            };
            while let Leave::Frames = leave {
                if mem.full() {
                    return Some(Leave::Rest(Rest::Full));
                }
                let machine = stack.frame()[machine::cell::MACHINE as usize].as_int();
                leave = self.drive(mem, stack, work, Machine::of(machine?));
            }
        }
    }

    /// Runs the function on top of the stack and those it calls, until something else has to be done.
    fn execute(&mut self, mem: &mut Mem, stack: &mut Stack, work: &mut Work) -> Leave {
        let mut realm = self.realm;
        let store = self.store;
        // Counted here and charged at the end, so that the count stays in a register of the machine.
        let mut begun = work.left();
        let mut left = begun;
        let mut code: &Code = store.code(running(mem, stack.frame()));
        let mut frame: &mut [Value; FRAME] = stack.frame();
        // The instructions from the next one on, and how many these were when the last ones were paid for: one has nothing to count by itself,
        // and each jump that is taken and each call pays for those before it.
        let mut next = code.ops[resting(frame)..].iter();
        let mut paid;

        // Why it rests, or what it rests before.
        let why = 'run: loop {
            // The place of the next instruction.
            macro_rules! pc {
                () => {
                    code.ops.len() - next.len()
                };
            }
            macro_rules! unpaid {
                () => {
                    (paid - next.len()) as i64
                };
            }
            macro_rules! pay {
                () => {{
                    left -= unpaid!();
                    paid = next.len();
                }};
            }
            // Pays for what ran, and goes on at a place of the code unless the work is done.
            macro_rules! goes_to {
                ($at:expr) => {{
                    left -= unpaid!();
                    next = code.ops[$at..].iter();
                    continue 'run;
                }};
            }
            macro_rules! rest {
                ($why:expr) => {
                    break 'run Ok(Leave::Rest($why))
                };
            }
            macro_rules! throw {
                ($value:expr) => {
                    break 'run Ok(Leave::Throw($value))
                };
            }
            // Goes on once another did this for the instruction.
            macro_rules! settle {
                ($leave:expr) => {{
                    frame[cell::PC as usize] = Value::int(pc!() as i32);
                    left -= unpaid!();
                    work.charge((begun - left) as u64);
                    let leave = $leave;
                    if let Some(leave) = self.settles(mem, stack, work, leave) {
                        return leave;
                    }
                    (realm, begun) = (self.realm, work.left());
                    (left, frame) = (begun, stack.frame());
                    code = store.code(running(mem, frame));
                    next = code.ops[resting(frame)..].iter();
                    continue 'run;
                }};
            }
            macro_rules! machine {
                ($machine:expr, $given:expr) => {
                    settle!(Leave::Call($machine, operands($given)))
                };
            }
            macro_rules! type_error {
                ($($text:tt)*) => { throw!(self.type_error(mem, &format!($($text)*))) };
            }
            /// Throws where a value can neither be called nor asks whether it can.
            macro_rules! callable {
                ($callee:expr, $constructs:expr) => {{
                    let (callee, op) = ($callee, (running(mem, frame), pc!() as u32 - 1));
                    if let Some(text) = self.refuses_call(mem, op, callee, $constructs) {
                        throw!(self.type_error(mem, &text));
                    }
                }};
            }
            // Does what charges the work itself, which is then no more of what is left.
            macro_rules! charged {
                ($does:expr) => {{
                    let before = work.left();
                    let done = $does;
                    let units = before - work.left();
                    (begun, left) = (begun - units, left - units);
                    done
                }};
            }
            macro_rules! jump {
                ($when:expr, $at:expr) => {
                    if $when {
                        goes_to!($at as usize);
                    }
                };
            }
            macro_rules! at {
                ($reg:expr) => {
                    frame[$reg as usize]
                };
            }
            // The answer to a question, or the end of the run at this instruction: see below the loop.
            macro_rules! answer {
                ($question:expr) => {{
                    let question = $question;
                    match decide(store, mem, self.path, &question) {
                        Decided::No => false,
                        Decided::Yes => true,
                        Decided::Not => break 'run Err(Before::Question(question)),
                    }
                }};
            }
            macro_rules! equal {
                ($a:expr, $b:expr) => {{
                    let (a, b) = ($a, $b);
                    match (a.as_number(), b.as_number()) {
                        (Some(a), Some(b)) => a == b,
                        _ if plain(a) && plain(b) => a == b,
                        _ => answer!(Question::Compare(Compare::StrictEqual, a, b)),
                    }
                }};
            }
            macro_rules! compares_to {
                ($compare:expr, $a:expr, $b:expr) => {{
                    let (compare, a, b) = ($compare, $a, $b);
                    match compared(store, mem, compare, a, b) {
                        Some(v) => v,
                        None => machine!(Machine::Compare, [a, b, Value::int(compare as i32)]),
                    }
                }};
            }
            macro_rules! compares {
                ($compare:expr, $a:expr, $b:expr) => {{
                    let (compare, a, b) = ($compare, $a, $b);
                    match (compare, Value::ints(a, b)) {
                        (Compare::StrictEqual, _) => equal!(a, b),
                        (Compare::Less, Some((a, b))) => a < b,
                        (Compare::LessEqual, Some((a, b))) => a <= b,
                        (Compare::Greater, Some((a, b))) => a > b,
                        (Compare::GreaterEqual, Some((a, b))) => a >= b,
                        _ => answer!(Question::Compare(compare, a, b)),
                    }
                }};
            }
            // After an instruction that made records.
            macro_rules! made {
                () => {
                    if mem.full() {
                        rest!(Rest::Full);
                    }
                };
            }
            // The result of what an instruction asked another function of the interpreter for, or why it leaves.
            macro_rules! done {
                ($result:expr) => {
                    match $result {
                        Ok(value) => value,
                        Err(leave) => break 'run Ok(leave),
                    }
                };
            }
            // The property of the object in a cell, into another one, and the next instruction.
            macro_rules! gets {
                ($to:expr, $object:expr, $site:expr) => {{
                    let (to, from, site) = ($to, at!($object), $site);
                    let slot = (code.first_site + site) as usize;
                    if let Some(r) = from.as_object() {
                        let object = mem.get(r);
                        let seen = &self.seen[slot];
                        if object.shape() == seen.shape {
                            let found = match seen.how {
                                How::Own => Some(object.at(mem, seen.cell)),
                                How::First if object.prototype == seen.first => {
                                    let first = mem.get(seen.first);
                                    if first.shape() == seen.first_shape {
                                        Some(first.at(mem, seen.cell))
                                    } else {
                                        None
                                    }
                                }
                                How::Second if object.prototype == seen.first => {
                                    let first = mem.get(seen.first);
                                    if first.shape() == seen.first_shape
                                        && first.prototype == seen.second
                                    {
                                        let second = mem.get(seen.second);
                                        if second.shape() == seen.second_shape {
                                            Some(second.at(mem, seen.cell))
                                        } else {
                                            None
                                        }
                                    } else {
                                        None
                                    }
                                }
                                _ => None,
                            };
                            if let Some(value) = found.filter(|v| *v != Value::HOLE) {
                                at!(to) = value;
                                continue;
                            }
                        }
                        if object.is(Class::Array) && code.sites[site as usize].name == Name::LENGTH
                        {
                            let elements = mem.get(array_elements(object));
                            if elements.spot.is_none() {
                                at!(to) = Value::number(f64::from(elements.length));
                                continue;
                            }
                        }
                    }
                    let name = code.sites[site as usize].name;
                    at!(to) = done!(self.property(mem, from, name, slot));
                    made!();
                }};
            }
            // An operator on values that its fast form does not take.
            macro_rules! math {
                ($math:expr, $a:expr, $b:expr) => {{
                    let (math, a, b) = ($math, $a, $b);
                    match self.math(mem, math, a, b) {
                        Ok(value) => value,
                        Err(Fault::Object) => {
                            machine!(Machine::Math, [a, b, Value::int(math as i32)])
                        }
                        Err(fault) => break 'run Ok(self.leave_with(mem, fault)),
                    }
                }};
            }
            macro_rules! unary {
                ($how:expr, $a:expr) => {{
                    let (how, a) = ($how, $a);
                    match self.unary(mem, how, a) {
                        Ok(value) => value,
                        Err(Fault::Object) => machine!(Machine::Unary, [a, Value::int(how as i32)]),
                        Err(fault) => break 'run Ok(self.leave_with(mem, fault)),
                    }
                }};
            }
            // The code of a function that is called, or the end of the run at this instruction until it is made.
            macro_rules! made_code {
                ($id:expr) => {{
                    let id = $id as u32;
                    // One that another thread made since this run began has sites this thread remembers nothing for yet.
                    let sites = self.seen.len();
                    let is_met = i64::from(id) == self.meets;
                    match store.made(id).filter(|code| code.last_site() <= sites && !is_met) {
                        Some(code) => code,
                        None => break 'run Err(Before::Missing(id)),
                    }
                }};
            }
            // Calls the function in the cell `from` in the way that takes any function.
            macro_rules! invoke {
                ($from:expr, $count:expr, $this:expr, $new_target:expr) => {{
                    let first = $from as usize + 2;
                    let arguments = Args::of_slice(mem, &frame[first..first + $count as usize]);
                    settle!(Leave::Invoke(Invoke {
                        callee: at!($from),
                        this: $this,
                        new_target: $new_target,
                        arguments,
                    }))
                }};
            }

            paid = next.len();
            if left <= 0 {
                rest!(Rest::Quantum);
            }
            // Up to the next jump that is taken, a call, or an instruction that costs more than itself: a turn ends at one of these, by the code
            // alone.
            loop {
                let op = next.next().expect("code ends with a return");
                match *op {
                    Op::Move { to, from } => at!(to) = at!(from),
                    Op::Int { to, value } => at!(to) = Value::int(value),
                    Op::Constant { to, index } => at!(to) = code.constants[index as usize],

                    Op::Add { to, a, b } => {
                        let (a, b) = (at!(a), at!(b));
                        at!(to) = match Value::ints(a, b).and_then(|(a, b)| a.checked_add(b)) {
                            Some(v) => Value::int(v),
                            None => match (a.as_number(), b.as_number()) {
                                (Some(a), Some(b)) => Value::number(a + b),
                                _ => {
                                    let other = |v| if v == a { b } else { a };
                                    let texts = [a, b].into_iter().filter(|v| {
                                        let other = unknown::example(mem, other(*v));
                                        as_unknown(*v).is_some() && other.is_some_and(text::is_text)
                                    });
                                    let mut asks =
                                        texts.filter_map(|v| spot::as_text(store, mem, v));
                                    if let Some(asks) = asks.next() {
                                        // The answer changes the example, and the sum is that of the examples.
                                        answer!(asks);
                                    }
                                    math!(Math::Add, a, b)
                                }
                            },
                        };
                    }
                    Op::Sub { to, a, b } => {
                        let (a, b) = (at!(a), at!(b));
                        at!(to) = match Value::ints(a, b).and_then(|(a, b)| a.checked_sub(b)) {
                            Some(v) => Value::int(v),
                            None => match (a.as_number(), b.as_number()) {
                                (Some(a), Some(b)) => Value::number(a - b),
                                _ => math!(Math::Sub, a, b),
                            },
                        };
                    }
                    Op::Mul { to, a, b } => {
                        let (a, b) = (at!(a), at!(b));
                        at!(to) = match (a.as_number(), b.as_number()) {
                            (Some(a), Some(b)) => Value::number(a * b),
                            _ => math!(Math::Mul, a, b),
                        };
                    }
                    Op::Math { math, to, a, b } => {
                        let (a, b) = (at!(a), at!(b));
                        at!(to) = match (Value::ints(a, b), math) {
                            (Some((a, b)), Math::And) => Value::int(a & b),
                            (Some((a, b)), Math::Or) => Value::int(a | b),
                            (Some((a, b)), Math::Xor) => Value::int(a ^ b),
                            _ => match (a.as_number(), b.as_number()) {
                                (Some(a), Some(b)) => operate::numbers(math, a, b),
                                _ => math!(math, a, b),
                            },
                        };
                    }
                    Op::AddInt { to, a, value } => {
                        let a = at!(a);
                        at!(to) = match a.as_int().and_then(|a| a.checked_add(value)) {
                            Some(v) => Value::int(v),
                            None => match a.as_number() {
                                Some(a) => Value::number(a + f64::from(value)),
                                None => math!(Math::Add, a, Value::int(value)),
                            },
                        };
                    }
                    Op::SubInt { to, a, value } => {
                        let a = at!(a);
                        at!(to) = match a.as_int().and_then(|a| a.checked_sub(value)) {
                            Some(v) => Value::int(v),
                            None => match a.as_number() {
                                Some(a) => Value::number(a - f64::from(value)),
                                None => math!(Math::Sub, a, Value::int(value)),
                            },
                        };
                    }
                    Op::MathInt { math, to, a, value } => {
                        let a = at!(a);
                        at!(to) = match (a.as_int(), math) {
                            (Some(a), Math::Or) => Value::int(a | value),
                            (Some(a), Math::And) => Value::int(a & value),
                            (Some(a), Math::Shr) if a >= 0 => {
                                Value::int(a.wrapping_shr(value as u32))
                            }
                            (Some(a), Math::Sar) => Value::int(a.wrapping_shr(value as u32)),
                            (Some(a), Math::Shl) => Value::int(a.wrapping_shl(value as u32)),
                            _ => match a.as_number() {
                                Some(a) => operate::numbers(math, a, f64::from(value)),
                                None => math!(math, a, Value::int(value)),
                            },
                        };
                    }
                    Op::Increase { to, a, by } => {
                        let a = at!(a);
                        at!(to) = match a.as_int().and_then(|a| a.checked_add(i32::from(by))) {
                            Some(v) => Value::int(v),
                            None => {
                                let a = match self.unary(mem, Unary::Numeric, a) {
                                    Ok(value) => value,
                                    Err(Fault::Object) => {
                                        let how = if by > 0 { Unary::Up } else { Unary::Down };
                                        machine!(Machine::Unary, [a, Value::int(how as i32)])
                                    }
                                    Err(fault) => break 'run Ok(self.leave_with(mem, fault)),
                                };
                                done!(self.increase(mem, a, by))
                            }
                        };
                    }
                    Op::Compare { compare, to, a, b } => {
                        at!(to) = compares_to!(compare, at!(a), at!(b));
                    }
                    Op::CompareConstant {
                        compare,
                        to,
                        a,
                        index,
                    } => {
                        at!(to) = compares_to!(compare, at!(a), code.constants[index as usize]);
                    }
                    Op::Not { to, a } => {
                        at!(to) = match at!(a) {
                            Value::TRUE => Value::FALSE,
                            Value::FALSE => Value::TRUE,
                            a => unknown::answer(store, mem, Question::Truth(a), true),
                        };
                    }
                    Op::Negate { to, a } => at!(to) = unary!(Unary::Negate, at!(a)),
                    Op::ToNumber { to, a } => {
                        let a = at!(a);
                        at!(to) = match a.as_number() {
                            Some(_) => a,
                            None => unary!(Unary::Number, a),
                        };
                    }
                    Op::ToNumeric { to, a } => {
                        let a = at!(a);
                        at!(to) = match a.as_number() {
                            Some(_) => a,
                            None => unary!(Unary::Numeric, a),
                        };
                    }
                    Op::BitNot { to, a } => at!(to) = unary!(Unary::BitNot, at!(a)),
                    Op::ToText { to, a } => {
                        if let Some(asks) = spot::as_text(store, mem, at!(a)) {
                            answer!(asks);
                        }
                        let a = at!(a);
                        at!(to) = if text::is_text(a) {
                            a
                        } else {
                            unary!(Unary::Text, a)
                        };
                    }
                    Op::ToKey { to, a } => {
                        let a = at!(a);
                        let is_key = a.as_name().is_some() || a.as_int().is_some();
                        at!(to) = if is_key { a } else { unary!(Unary::Key, a) };
                    }
                    Op::TypeOf { to, a } => {
                        at!(to) = unknown::type_of(mem, at!(a));
                    }
                    Op::In { to, a, b } => {
                        let (key, of) = (at!(a), at!(b));
                        match self.is_in(mem, key, of) {
                            Some(has) => at!(to) = Value::boolean(has),
                            None => machine!(Machine::In, [key, of]),
                        }
                    }
                    Op::InstanceOf { to, a, b } => {
                        pay!();
                        self.room = left;
                        match self.is_instance(mem, at!(a), at!(b)) {
                            Some(is) => (at!(to), left) = (Value::boolean(is), self.room),
                            None => machine!(Machine::InstanceOf, [at!(a), at!(b)]),
                        }
                        continue 'run;
                    }

                    Op::Jump { at } => jump!(true, at),
                    Op::JumpTrue { a, at } => {
                        let a = at!(a);
                        let truthy =
                            a == Value::TRUE || a != Value::FALSE && answer!(Question::Truth(a));
                        jump!(truthy, at);
                    }
                    Op::JumpFalse { a, at } => {
                        let a = at!(a);
                        let truthy =
                            a == Value::TRUE || a != Value::FALSE && answer!(Question::Truth(a));
                        jump!(!truthy, at);
                    }
                    Op::JumpLess { a, b, at } => {
                        let (a, b) = (at!(a), at!(b));
                        let less = match Value::ints(a, b) {
                            Some((a, b)) => a < b,
                            None => answer!(Question::Compare(Compare::Less, a, b)),
                        };
                        jump!(less, at);
                    }
                    Op::JumpNotLess { a, b, at } => {
                        let (a, b) = (at!(a), at!(b));
                        let less = match Value::ints(a, b) {
                            Some((a, b)) => a < b,
                            None => answer!(Question::Compare(Compare::Less, a, b)),
                        };
                        jump!(!less, at);
                    }
                    Op::JumpStrictEqual { a, b, at } => {
                        let equal = equal!(at!(a), at!(b));
                        jump!(equal, at);
                    }
                    Op::JumpNotStrictEqual { a, b, at } => {
                        let equal = equal!(at!(a), at!(b));
                        jump!(!equal, at);
                    }
                    Op::JumpNullish { a, at } => {
                        let a = at!(a);
                        let nullish = match as_unknown(a) {
                            None => a == Value::UNDEFINED || a == Value::NULL,
                            Some(_) => answer!(Question::Nullish(a)),
                        };
                        jump!(nullish, at);
                    }
                    Op::JumpIf { compare, a, b, at } => {
                        let (a, b) = (at!(a), at!(b));
                        let yes = answer!(Question::Compare(compare, a, b));
                        jump!(yes, at);
                    }
                    Op::JumpUnless { compare, a, b, at } => {
                        let (a, b) = (at!(a), at!(b));
                        let yes = answer!(Question::Compare(compare, a, b));
                        jump!(!yes, at);
                    }
                    Op::JumpIfConstant {
                        compare,
                        a,
                        index,
                        at,
                    } => {
                        let yes = compares!(compare, at!(a), code.constants[index as usize]);
                        jump!(yes, at);
                    }
                    Op::JumpUnlessConstant {
                        compare,
                        a,
                        index,
                        at,
                    } => {
                        let yes = compares!(compare, at!(a), code.constants[index as usize]);
                        jump!(!yes, at);
                    }

                    Op::Initialized { a, name } => {
                        if at!(a) == Value::HOLE {
                            let name = code.constants[name as usize];
                            throw!(self.early(mem, name));
                        }
                    }
                    Op::ConstantAssigned { using } => {
                        let kind = if using { "using" } else { "constant" };
                        type_error!("Assignment to {kind} variable.");
                    }
                    Op::OpenDisposal { to } => {
                        at!(to) = crate::builtins::dispose::capability(mem);
                        made!();
                    }
                    Op::Use { of, a, is_async } => {
                        machine!(
                            Machine::AddResource,
                            [at!(of), at!(a), Value::boolean(is_async)]
                        );
                    }
                    Op::Dispose { of, .. } => machine!(Machine::Dispose, [at!(of)]),
                    Op::DisposeThrew { of, a } => {
                        crate::builtins::dispose::threw(self, mem, at!(of), at!(a));
                        made!();
                    }
                    Op::NoReference { what } => {
                        let what = code.constants[what as usize];
                        let text = self
                            .store
                            .text(what.as_name().map(Name).expect("a message"))
                            .to_string();
                        throw!(self.error(mem, Intrinsic::ReferenceErrorPrototype, &text));
                    }
                    Op::GetGlobal { to, site } | Op::GetGlobalOrUndefined { to, site } => {
                        let r = of_realm(mem, realm).global;
                        let lexicals = mem.get(of_realm(mem, realm).lexicals);
                        let slot = (code.first_site + site) as usize;
                        let seen = &self.seen[slot];
                        let name = code.sites[site as usize].name;
                        let shape = mem.get(r).shape();
                        if lexicals.shape() == seen.first_shape {
                            let found = match seen.how {
                                How::Own if shape == seen.shape => {
                                    Some(mem.get(r).at(mem, seen.cell))
                                }
                                How::Entry if shape == DICTIONARY => {
                                    self.seen_entry(mem, r, name, slot)
                                }
                                _ => None,
                            };
                            if let Some(value) = found.filter(|v| *v != Value::HOLE) {
                                at!(to) = value;
                                continue;
                            }
                        }
                        let asks = matches!(op, Op::GetGlobalOrUndefined { .. });
                        at!(to) = done!(self.get_global(mem, name, slot, asks));
                        made!();
                    }
                    Op::HasName {
                        to,
                        object,
                        is_with,
                        site,
                    } => {
                        let name = code.sites[site as usize].name;
                        match at!(object) {
                            Value::HOLE => at!(to) = Value::FALSE,
                            object => {
                                let given = [object, Value::name(name.0), Value::boolean(is_with)];
                                machine!(Machine::HasName, given);
                            }
                        }
                    }
                    Op::DeclareName { object, site } => {
                        let name = code.sites[site as usize].name;
                        at!(object) = self.declare_name(mem, at!(object), name);
                        made!();
                    }
                    Op::ToObject { to, a } => match at!(a) {
                        v if v.as_object().is_some() => at!(to) = v,
                        v => machine!(Machine::ObjectOf, [v]),
                    },
                    Op::Eval {
                        to,
                        from,
                        count,
                        eval,
                    } => {
                        let callee = at!(from);
                        let itself = self.intrinsic(mem, Intrinsic::Eval);
                        if callee != Value::object(itself) {
                            callable!(callee, false);
                            if count == SPREADS {
                                let given = [callee, at!(from + 1), at!(from + 2)];
                                machine!(Machine::CallWith, given);
                            }
                            invoke!(from, count, at!(from + 1), Value::UNDEFINED);
                        }
                        let text = match count {
                            0 => Value::UNDEFINED,
                            SPREADS => {
                                let given = at!(from + 2).as_object().expect("an array of them");
                                let first = self.list_of(mem, given).get(mem, 0);
                                first.unwrap_or(Value::UNDEFINED)
                            }
                            _ => at!(from + 2),
                        };
                        let is_plain = !text::is_text(text) && as_unknown(text).is_none();
                        // An object may be a trusted script, whose text the host has.
                        if is_plain && text.as_object().is_none() {
                            at!(to) = text;
                            continue;
                        }
                        let id = running(mem, frame) as i32;
                        let (id, eval) = (Value::int(id), Value::int(eval as i32));
                        let given = [text, at!(cell::ENVIRONMENT), id, eval];
                        machine!(Machine::EvaluateHere, given);
                    }
                    Op::Global { to } => at!(to) = Value::object(of_realm(mem, realm).global),
                    Op::SetGlobal { value, site } => {
                        let name = code.sites[site as usize].name;
                        done!(self.set_global(mem, name, at!(value), code.strict));
                        made!();
                    }
                    Op::Share {
                        arguments,
                        parameter,
                        index,
                    } => {
                        let r = at!(arguments).as_object().expect("the arguments");
                        share(mem, r, at!(cell::ENVIRONMENT), parameter, index);
                        made!();
                    }
                    Op::Argument { .. }
                    | Op::ArgumentsFrom { .. }
                    | Op::Spill { .. }
                    | Op::Unspill { .. } => {
                        charged!(self.wide(mem, frame, *op, work));
                        made!();
                        goes_to!(pc!());
                    }
                    Op::BigInt { to, site } => {
                        let digits = code.sites[site as usize].name;
                        at!(to) = bigint::of_literal(store, mem, digits);
                        made!();
                    }
                    Op::DeclareGlobal {
                        site,
                        function,
                        stays,
                        asks,
                    } => {
                        let name = code.sites[site as usize].name;
                        done!(self.declare_global(mem, name, function, stays, asks));
                        made!();
                    }
                    Op::DeclareLexical {
                        site,
                        index,
                        constant,
                    } => {
                        let name = code.sites[site as usize].name;
                        let index = at!(index).as_int().expect("a cell's number") as u32;
                        let home = environment_of(at!(cell::ENVIRONMENT));
                        done!(self.declare_lexical(mem, name, home, index, constant));
                        made!();
                    }

                    Op::PushEnvironment { cells } => {
                        let outer = environment_of(at!(cell::ENVIRONMENT));
                        let new = Environment::of(mem, outer, cells as usize);
                        at!(cell::ENVIRONMENT) = environment(new);
                        made!();
                    }
                    Op::PopEnvironment => {
                        at!(cell::ENVIRONMENT) =
                            environment(mem.get(environment_of(at!(cell::ENVIRONMENT))).outer);
                    }
                    Op::CopyEnvironment => {
                        let old = environment_of(at!(cell::ENVIRONMENT));
                        at!(cell::ENVIRONMENT) = environment(Environment::copy(mem, old));
                        made!();
                    }
                    Op::GetCell { to, up, index } => {
                        let mut r = environment_of(at!(cell::ENVIRONMENT));
                        for _ in 0..up {
                            r = mem.get(r).outer;
                        }
                        let value = Environment::get(mem, r, index);
                        if value == Value::HOLE {
                            let name = self.name_at(running(mem, frame), pc!() as u32 - 1);
                            throw!(self.early(mem, name));
                        }
                        at!(to) = value;
                    }
                    Op::GetImport { to, up, index } => {
                        let mut r = environment_of(at!(cell::ENVIRONMENT));
                        for _ in 0..up {
                            r = mem.get(r).outer;
                        }
                        let value = imported(mem, Environment::get(mem, r, index));
                        if value == Value::HOLE {
                            let name = self.name_at(running(mem, frame), pc!() as u32 - 1);
                            throw!(self.early(mem, name));
                        }
                        at!(to) = value;
                    }
                    Op::GetCellOrHole { to, up, index } => {
                        let mut r = environment_of(at!(cell::ENVIRONMENT));
                        for _ in 0..up {
                            r = mem.get(r).outer;
                        }
                        at!(to) = Environment::get(mem, r, index);
                    }
                    Op::SetCell { value, up, index } | Op::InitCell { value, up, index } => {
                        let mut r = environment_of(at!(cell::ENVIRONMENT));
                        for _ in 0..up {
                            r = mem.get(r).outer;
                        }
                        let value = at!(value);
                        if matches!(op, Op::SetCell { .. })
                            && Environment::get(mem, r, index) == Value::HOLE
                        {
                            let name = self.name_at(running(mem, frame), pc!() as u32 - 1);
                            throw!(self.early(mem, name));
                        }
                        Environment::set(mem, r, index, value);
                    }

                    Op::GetProperty { to, object, site } => gets!(to, object, site),
                    Op::GetMethod { to, object, site } => {
                        at!(to + 1) = at!(object);
                        gets!(to, object, site);
                    }
                    Op::SetProperty {
                        object,
                        value,
                        site,
                    } => {
                        let (into, value) = (at!(object), at!(value));
                        let slot = (code.first_site + site) as usize;
                        if let Some(r) = into.as_object() {
                            let seen = self.seen[slot];
                            if mem.get(r).shape() == seen.shape
                                && (seen.how == How::Own || takes_key(mem, r))
                            {
                                let becomes = match seen.how {
                                    How::Added => seen.first_shape,
                                    _ => seen.shape,
                                };
                                let to = (seen.cell, becomes);
                                if !Interpreter::write_cell(mem, r, to, value) {
                                    made!();
                                }
                                continue;
                            }
                        }
                        let name = code.sites[site as usize].name;
                        done!(self.set_property(mem, into, name, value, slot, code.strict));
                        made!();
                    }
                    Op::GetItem { to, object, key } => {
                        let (from, key) = (at!(object), at!(key));
                        if let (Some(r), Some(index)) = (from.as_object(), key.as_int())
                            && mem.get(r).is(Class::Array)
                        {
                            let list = *mem.get(array_elements(mem.get(r))).list;
                            if let Some(v) = list.get(mem, index as u32)
                                && v != Value::HOLE
                            {
                                at!(to) = v;
                                continue;
                            }
                        }
                        at!(to) = done!(self.item(mem, from, key));
                        made!();
                    }
                    Op::SetItem { object, key, value } => {
                        let (into, key, value) = (at!(object), at!(key), at!(value));
                        if let (Some(r), Some(index)) = (into.as_object(), key.as_int())
                            && mem.get(r).is(Class::Array)
                        {
                            let elements = mem.get(array_elements(mem.get(r)));
                            let list = *elements.list;
                            if elements.lost == 0
                                && list
                                    .get(mem, index as u32)
                                    .is_some_and(|v| v != Value::HOLE)
                            {
                                list.set(mem, index as u32, value);
                                continue;
                            }
                        }
                        done!(self.set_item(mem, into, key, value, code.strict));
                        made!();
                    }
                    Op::Delete { to, object, key } => {
                        let (from, key) = (at!(object), at!(key));
                        if !self.deletes(mem, from, key) {
                            machine!(Machine::Delete, [from, key, Value::boolean(code.strict)]);
                        }
                        at!(to) = Value::TRUE;
                        made!();
                    }
                    Op::GetSuper {
                        home, key, this, ..
                    } => {
                        let above = above(mem, at!(home));
                        machine!(Machine::GetValue, [above, at!(key), at!(this)]);
                    }
                    Op::SetSuper {
                        home,
                        key,
                        value,
                        this,
                    } => {
                        let above = above(mem, at!(home));
                        let strict = Value::boolean(code.strict);
                        let given = [above, at!(key), at!(value), strict, at!(this)];
                        machine!(Machine::PutValue, given);
                    }
                    Op::PrivateName { to, name } => {
                        let name = code.constants[name as usize].as_name().map(Name);
                        at!(to) = self.new_symbol(mem, name, true);
                    }
                    Op::GetPrivate { to, object, key } => {
                        at!(to) = done!(self.get_private(mem, at!(object), at!(key)));
                    }
                    Op::SetPrivate { object, key, value } => {
                        done!(self.set_private(mem, at!(object), at!(key), at!(value)));
                    }
                    Op::HasPrivate { to, object, key } => {
                        at!(to) = done!(self.has_private(mem, at!(object), at!(key)));
                    }
                    Op::DefinePrivate {
                        object,
                        key,
                        value,
                        member,
                    } => {
                        done!(self.define_private(mem, at!(object), at!(key), at!(value), member));
                        made!();
                    }

                    Op::Object { to, from, literal } => {
                        let literal = &code.literals[literal as usize];
                        let slot = (code.first_site + literal.site) as usize;
                        let mut shape = self.seen[slot].shape;
                        if shape == NO_SHAPE {
                            shape = shape_of(store, self.roots[0], &literal.names);
                            self.seen[slot].shape = shape;
                        }
                        let count = literal.names.len();
                        let direct = count.min(28);
                        let prototype = of_realm(mem, realm).object_prototype;
                        let (r, object) =
                            Object::make(mem, Class::Ordinary, shape, prototype, direct.max(1));
                        let values = &frame[from as usize..from as usize + count];
                        object.fill(&values[..direct]);
                        for (i, value) in values.iter().enumerate().skip(direct) {
                            Object::set_cell(mem, r, i as u32, *value);
                        }
                        at!(to) = Value::object(r);
                        made!();
                    }
                    Op::Array { to, from, count } => {
                        let mut list = List::with_room(mem, u32::from(count).max(3));
                        for value in &frame[from as usize..from as usize + count as usize] {
                            list = list.push(mem, *value);
                        }
                        at!(to) = self.array(mem, list);
                        made!();
                    }
                    Op::Push { array, value } => {
                        let r = at!(array).as_object().expect("an array literal's array");
                        self.push(mem, r, at!(value));
                        made!();
                    }
                    Op::AppendAll { array, from } => {
                        machine!(Machine::AppendAll, [at!(array), at!(from)]);
                    }
                    Op::Define {
                        object,
                        key,
                        value,
                        member,
                    } => {
                        done!(self.define_member(mem, at!(object), at!(key), at!(value), member));
                        made!();
                    }
                    Op::SetPrototype { object, value } => {
                        let (r, value) = (at!(object).as_object(), at!(value));
                        if value == Value::NULL || value.as_object().is_some() {
                            let r = r.expect("a literal's object");
                            mem.edit(r).prototype = value.as_object().unwrap_or(Ref::NONE);
                        }
                    }
                    Op::CopyProperties { object, from } => {
                        let given = [at!(object), at!(from), Value::HOLE];
                        machine!(Machine::CopyProperties, given);
                    }
                    Op::CopyRest {
                        from, keys, count, ..
                    } => {
                        let keys = charged!(left_out(mem, frame, (keys, count), work));
                        let keys: Vec<Value> =
                            keys.iter().map(|v| self.key(mem, *v).kept()).collect();
                        let list = List::default().extend(mem, keys);
                        let left_out = Row::value(Row::of(mem, list));
                        let above = of_realm(mem, realm).object_prototype;
                        let target = Value::object(self.new_object(mem, above));
                        machine!(Machine::CopyProperties, [target, at!(from), left_out]);
                    }
                    Op::TakesApart { a } => {
                        let v = at!(a);
                        let nothing = v == Value::UNDEFINED
                            || v == Value::NULL
                            || as_unknown(v).is_some() && answer!(Question::Nullish(v));
                        if nothing {
                            let v = unknown::known(mem, v).unwrap_or(Value::UNDEFINED);
                            let text =
                                self.not_apart(mem, (running(mem, frame), pc!() as u32 - 1), v);
                            type_error!("{text}");
                        }
                    }
                    Op::Regexp { to, regexp } => {
                        // ECMAScript §13.2.7.3 Runtime Semantics: Evaluation of a regular expression literal.
                        let (source, _) = store.source_of(running(mem, frame));
                        let literal = &source.tree.regexps[regexp as usize];
                        let id = store.pattern_of(literal.pattern, literal.flags);
                        let Some(made) = store.pattern(id).made() else {
                            break 'run Err(Before::Pattern(id));
                        };
                        charged!(self.pays_for(mem, id, made.work, work));
                        let above = self.intrinsic(mem, Intrinsic::RegexpPrototype);
                        let pattern = Value::int(id as i32);
                        at!(to) = Value::object(self.regexp_under(mem, above, pattern));
                        made!();
                        goes_to!(pc!());
                    }
                    Op::TemplateObject { to, template } => {
                        at!(to) = self.template(mem, running(mem, frame), template);
                        made!();
                    }

                    Op::Iterate {
                        to,
                        from,
                        is_async,
                        itself,
                    } => {
                        let v = at!(from);
                        at!(to + 2) = Value::FALSE;
                        if itself && !is_async && self.iterates_itself(mem, v) {
                            at!(to) = v;
                            at!(to + 1) = Value::int(0);
                            goes_to!(pc!() + 1);
                        }
                        machine!(Machine::GetIterator, [v, Value::boolean(is_async)]);
                    }
                    Op::Step { to, iterator, .. } | Op::StepOr { to, iterator } => {
                        if at!(iterator + 2) == Value::TRUE {
                            // A pattern asks an iterator that is done no more.
                            at!(to) = Value::UNDEFINED;
                            continue;
                        }
                        let (of, next) = (at!(iterator), at!(iterator + 1));
                        // A count in the place of `next` says that the engine iterates the object itself.
                        let Some(taken) = next.as_number() else {
                            // While it runs a throw finds the iterator done.
                            at!(iterator + 2) = Value::TRUE;
                            machine!(Machine::StepIterator, [of, next]);
                        };
                        match self.take(mem, of, taken as u32) {
                            Taken::Value(v, next) => {
                                at!(to) = v;
                                at!(iterator + 1) = Value::number(f64::from(next));
                            }
                            Taken::Done => {
                                at!(iterator + 2) = Value::TRUE;
                                match *op {
                                    Op::Step { at, .. } => jump!(true, at),
                                    _ => at!(to) = Value::UNDEFINED,
                                }
                            }
                            Taken::Read(index) => {
                                let index = Value::number(f64::from(index));
                                at!(iterator + 1) = Value::number(taken + 1.0);
                                at!(iterator + 2) = Value::TRUE;
                                machine!(Machine::GetValue, [of, index]);
                            }
                        }
                        made!();
                    }
                    Op::IsObject { a } => {
                        if at!(a).as_object().is_none() {
                            if as_unknown(at!(a)).is_some() {
                                rest!(Rest::Gap("an iterator's result that is unknown"));
                            }
                            let v = self.show(mem, at!(a));
                            type_error!("Iterator result {v} is not an object");
                        }
                    }
                    Op::Done { a, at } => {
                        let done = done!(self.item(mem, at!(a), Value::name(Name::DONE.0)));
                        let done = answer!(Question::Truth(done));
                        jump!(done, at);
                    }
                    Op::Close { iterator, throws } => {
                        let itself = at!(iterator + 1).as_number().is_some();
                        if at!(iterator + 2) != Value::TRUE && !itself {
                            at!(iterator + 2) = Value::TRUE;
                            let given = [at!(iterator), Value::boolean(throws)];
                            machine!(Machine::CloseIterator, given);
                        }
                    }
                    Op::Enumerate { to, object } => {
                        at!(to + 1) = Value::int(0);
                        at!(to + 2) = at!(object);
                        machine!(Machine::Enumerate, [at!(object)]);
                    }
                    Op::NextKey { to, keys, at } => {
                        let list = *mem.get(Row::at(at!(keys))).cells;
                        let index = at!(keys + 1).as_int().expect("a count of keys");
                        let Some(kept) = list.get(mem, index as u32) else {
                            jump!(true, at);
                            continue;
                        };
                        at!(keys + 1) = Value::int(index + 1);
                        // One that was deleted before its turn is not visited: the next one is, by this instruction.
                        if self.still_has(mem, at!(keys + 2), kept) {
                            at!(to) = self.name_in(mem, at!(keys + 2), Key::from_kept(kept));
                        } else {
                            goes_to!(pc!() - 1);
                        }
                        made!();
                    }

                    Op::Closure { to, form, function } => {
                        let outer = environment_of(at!(cell::ENVIRONMENT));
                        at!(to) = Value::object(self.closure(mem, function, outer, form));
                        made!();
                    }
                    Op::SetHome { function, home } => {
                        let r = at!(function).as_object().expect("a method");
                        self.set_field(mem, r, Name::HOME_OBJECT, at!(home));
                    }
                    Op::SetName {
                        function,
                        key,
                        prefix,
                    } => {
                        let r = at!(function).as_object().expect("a function");
                        self.set_name(mem, r, at!(key), prefix);
                        made!();
                    }
                    Op::Heritage { a } => {
                        let v = at!(a);
                        if v != Value::NULL && !is_constructor(self, mem, v) {
                            if as_unknown(v).is_some() {
                                rest!(Rest::Gap("a class that extends an unknown"));
                            }
                            let v = self.show(mem, v);
                            type_error!("Class extends value {v} is not a constructor or null");
                        }
                    }
                    Op::Class { to, from, function } => {
                        let outer = environment_of(at!(cell::ENVIRONMENT));
                        let (parent, above) = (at!(from), at!(from + 1));
                        let made = done!(self.class(mem, function, outer, parent, above));
                        (at!(to), at!(to + 1)) = made;
                        made!();
                    }
                    Op::SetFields { class, function } => {
                        let r = at!(class).as_object().expect("a class");
                        self.set_field(mem, r, Name::FIELDS, at!(function));
                    }
                    Op::Fields { this, function } => {
                        let r = at!(function).as_object().expect("a class");
                        if let Some(fields) = self.field(mem, r, Name::FIELDS) {
                            break 'run Ok(Leave::Invoke(Invoke {
                                callee: fields,
                                this: at!(this),
                                new_target: Value::UNDEFINED,
                                arguments: Args::NONE,
                            }));
                        }
                    }
                    Op::SuperConstructor { to, function } => at!(to) = above(mem, at!(function)),
                    Op::Unbound { a } => {
                        if at!(a) != Value::HOLE {
                            let text = "Super constructor may only be called once";
                            throw!(self.error(mem, Intrinsic::ReferenceErrorPrototype, text));
                        }
                    }

                    Op::Call {
                        to,
                        from,
                        count,
                        is_bare,
                    } => {
                        if is_bare {
                            at!(from + 1) = Value::UNDEFINED;
                        }
                        let callee = at!(from);
                        let r = callee.as_object();
                        let object = r.map(|r| mem.get(r));
                        if let Some(object) = object.filter(|o| o.is(Class::Function)) {
                            let id = object.own_cell(function::CODE).as_int();
                            let outer = object.own_cell(function::ENVIRONMENT);
                            let called = made_code!(id.expect("a function has its code"));
                            if !called.plain || self.leaves_realm(mem, object) {
                                invoke!(from, count, at!(from + 1), Value::UNDEFINED);
                            }
                            at!(cell::PC) = Value::int(pc!() as i32);
                            if stack.is_at_end() {
                                frame = stack.frame();
                                invoke!(from, count, at!(from + 1), Value::UNDEFINED);
                            }
                            code = called;
                            let given = 2 + count.min(code.parameters) as usize;
                            let function = cell::FUNCTION as usize;
                            stack.push(
                                mem,
                                code.frame as usize,
                                Value::UNDEFINED,
                                from as usize,
                                given,
                                function,
                            );
                            frame = stack.frame();
                            at!(cell::ENVIRONMENT) = outer;
                            goes_to!(0);
                        }
                        if let (Some(r), Some(object)) = (r, object)
                            && object.is(Class::Native)
                            && self.store.tables.is_now(object)
                            && !self.leaves_realm(mem, object)
                        {
                            let first = from as usize + 1;
                            let given = &frame[first..first + 1 + count as usize];
                            let undefined = Value::UNDEFINED;
                            pay!();
                            self.room = left;
                            let made = self.run_native(mem, r, given[0], undefined, &given[1..]);
                            left = self.room;
                            if !self.wants_place.get().is_none() {
                                at!(cell::PC) = Value::int(pc!() as i32);
                                self.place_of_step(mem, stack);
                                frame = stack.frame();
                            }
                            match made {
                                Ok(Some(value)) => at!(to) = value,
                                Ok(None) => {
                                    let given = &frame[first + 1..][..count as usize];
                                    let (given, this) = (Args::of_slice(mem, given), at!(first));
                                    at!(cell::PC) = Value::int(pc!() as i32);
                                    let is_deep = stack.is_deep();
                                    frame = stack.frame();
                                    if is_deep || self.is_given(mem, this) {
                                        invoke!(from, count, this, undefined);
                                    }
                                    settle!({
                                        let mut buffer = Vec::new();
                                        let given = given.slice(mem, &mut buffer);
                                        self.push_native(mem, stack, r, this, undefined, given);
                                        Leave::Frames
                                    })
                                }
                                Err(stop) => break 'run Ok(stop.leave()),
                            }
                            made!();
                            continue 'run;
                        }
                        if object.is_none_or(|o| !o.is_callable()) {
                            callable!(callee, false);
                        }
                        invoke!(from, count, at!(from + 1), Value::UNDEFINED);
                    }
                    Op::New { from, count, .. } => {
                        let callee = at!(from);
                        let r = callee
                            .as_object()
                            .filter(|r| mem.get(*r).is(Class::Function));
                        let called = match r {
                            Some(r) => {
                                let id = mem.get(r).own_cell(function::CODE).as_int();
                                Some(made_code!(id.expect("a function has its code")))
                            }
                            None => None,
                        };
                        let quick =
                            called.filter(|code| code.constructs && code.simple && !code.derived);
                        let is_at_end = stack.is_at_end();
                        frame = stack.frame();
                        let quick = quick.filter(|_| {
                            !is_at_end && r.is_none_or(|r| !self.leaves_realm(mem, mem.get(r)))
                        });
                        let (Some(r), Some(called)) = (r, quick) else {
                            // Whether an unknown is one is seen as it is called.
                            callable!(callee, true);
                            invoke!(from, count, Value::HOLE, callee);
                        };
                        // ECMAScript §10.2.2 [[Construct]] ( argumentsList, newTarget ), step 5: OrdinaryCreateFromConstructor.
                        let prototype = match self.get(mem, r, Key::Name(Name::PROTOTYPE)) {
                            Got::Value(v) => v.as_object(),
                            Got::Absent => None,
                            _ => invoke!(from, count, Value::HOLE, callee),
                        };
                        let prototype =
                            prototype.unwrap_or_else(|| of_realm(mem, realm).object_prototype);
                        let room = called.this_room.max(2) as usize;
                        let (this, _) =
                            Object::make(mem, Class::Ordinary, self.roots[0], prototype, room);
                        at!(from + 1) = Value::object(this);
                        let outer = mem.get(r).own_cell(function::ENVIRONMENT);
                        at!(cell::PC) = Value::int(pc!() as i32);
                        left -= unpaid!();
                        code = called;
                        let given = 2 + count.min(code.parameters) as usize;
                        let function = cell::FUNCTION as usize;
                        stack.push(
                            mem,
                            code.frame as usize,
                            Value::UNDEFINED,
                            from as usize,
                            given,
                            function,
                        );
                        frame = stack.frame();
                        at!(cell::ENVIRONMENT) = outer;
                        next = code.ops.iter();
                        paid = next.len();
                        made!();
                        continue 'run;
                    }
                    Op::Construct { from, count, .. } => {
                        if !is_constructor(self, mem, at!(from)) {
                            let text = self.not_super(mem, running(mem, frame), at!(from));
                            type_error!("{text}");
                        }
                        invoke!(from, count, Value::HOLE, at!(from + 1));
                    }
                    Op::CallWith { from, .. } => {
                        callable!(at!(from), false);
                        machine!(Machine::CallWith, [at!(from), at!(from + 1), at!(from + 2)]);
                    }
                    Op::ConstructWith { from, .. } => {
                        // It is the call of a `new` where the new.target is what is called.
                        if at!(from) == at!(from + 1) {
                            callable!(at!(from), true);
                        } else if !is_constructor(self, mem, at!(from)) {
                            let text = self.not_super(mem, running(mem, frame), at!(from));
                            type_error!("{text}");
                        }
                        let given = [at!(from), at!(from + 1), at!(from + 2), Value::TRUE];
                        machine!(Machine::CallWith, given);
                    }
                    Op::Return { a } => {
                        let (value, this) = (at!(a), at!(cell::THIS));
                        let first = stack.at_first();
                        stack.pop(mem);
                        if first {
                            left -= unpaid!();
                            work.charge((begun - left) as u64);
                            return Leave::Rest(Rest::Done(value));
                        }
                        frame = stack.frame();
                        if at!(machine::cell::MACHINE).as_int().is_some() {
                            let into = at!(machine::cell::INTO).as_int();
                            frame[into.expect("a machine says where a result goes") as usize] =
                                value;
                            left -= unpaid!();
                            work.charge((begun - left) as u64);
                            return Leave::Frames;
                        }
                        code = store.code(running(mem, frame));
                        let mut at = resting(frame);
                        // The caller's instruction before the one it goes on at is the call, which says where the result goes.
                        match code.ops[at - 1] {
                            Op::Call { to, .. } => at!(to) = value,
                            // §10.2.2, step 10: only an object takes the place of the new one.
                            Op::New { to, .. } => {
                                at!(to) = if value.as_object().is_some() {
                                    value
                                } else {
                                    this
                                }
                            }
                            op => {
                                receive(&op, frame, value);
                                at = resting(frame);
                            }
                        }
                        goes_to!(at);
                    }
                    Op::ReturnDerived { a, this } => {
                        let (value, this) = (at!(a), at!(this));
                        if value.as_object().is_none() {
                            if value != Value::UNDEFINED {
                                type_error!(
                                    "Derived constructors may only return object or undefined"
                                );
                            }
                            if this == Value::HOLE {
                                throw!(self.early(mem, Value::name(Name::THIS.0)));
                            }
                            at!(a) = this;
                        }
                    }
                    Op::Throw { a } => throw!(at!(a)),
                    Op::SloppyThis => {
                        let this = at!(cell::THIS);
                        if this.as_object().is_none() {
                            let Some(this) = Assumed::This.of(mem, self.path, this) else {
                                rest!(Rest::Gap(Assumed::This.words()));
                            };
                            let global = of_realm(mem, realm).global;
                            let this = self.wrap(mem, this).unwrap_or(global);
                            at!(cell::THIS) = Value::object(this);
                            made!();
                        }
                    }
                    op @ (Op::Generate { .. }
                    | Op::Yield { .. }
                    | Op::YieldResult { .. }
                    | Op::Delegate { .. }
                    | Op::Begin { .. }
                    | Op::Await { .. }
                    | Op::Finish { .. }
                    | Op::Import { .. }
                    | Op::ImportMeta { .. }
                    | Op::Linked) => break 'run Ok(Leave::Suspend(op)),
                }
            }
        };
        let mut pc = code.ops.len() - next.len();
        left -= (paid - next.len()) as i64;
        let leave = why.unwrap_or_else(|before| {
            // The instruction runs again, and is charged then.
            let again = Leave::Rest(match before {
                Before::Missing(id) => Rest::Missing(id),
                Before::Pattern(id) => Rest::Pattern(id),
                Before::Question(question) => {
                    if question.known(mem).is_some() || wants_primitive(mem, question) {
                        // Nothing is unknown, or an object is to be converted first: a machine finds it, and the
                        // instruction has its result for its own.
                        let Question::Compare(compare, a, b) = question else {
                            unreachable!("only a comparison takes more than a step")
                        };
                        let given = [a, b, Value::int(compare as i32)];
                        return Leave::Call(Machine::Compare, operands(given));
                    }
                    Rest::Fork {
                        code: running(mem, frame),
                        at: pc as u32 - 1,
                        question,
                        likely: question.likely(store, mem),
                    }
                }
            });
            pc -= 1;
            left += 1;
            again
        });
        frame[cell::PC as usize] = Value::int(pc as i32);
        work.charge((begun - left) as u64);
        leave
    }
}

/// The calls of the page that the path stands in, the innermost first: the number of each one's code and the instruction that it runs.
/// The machines that run for them are none.
pub fn calls<'a>(mem: &'a Mem, stack: &'a Stack) -> impl Iterator<Item = (u32, u32)> + 'a {
    // A machine may stand on a call that ran none yet.
    going_on(mem, stack).map(|(code, next)| (code, next.saturating_sub(1)))
}

/// The same, with the instruction that each goes on with.
fn going_on<'a>(mem: &'a Mem, stack: &'a Stack) -> impl Iterator<Item = (u32, u32)> + 'a {
    let first = (stack.size() > 0).then(|| stack.running());
    let frames = std::iter::successors(first, |frame| stack.caller(mem, *frame));
    frames.filter_map(|frame| {
        let cell = |cell: Reg| stack.cell(mem, frame, cell as usize);
        if cell(machine::cell::MACHINE).as_int().is_some() {
            return None;
        }
        let resting = cell(cell::PC).as_int();
        let resting = resting.expect("a frame says where it goes on") as u32;
        Some((code_of(mem, cell(cell::FUNCTION)), resting))
    })
}

/// The place in the code that a path rests at with a question, or none outside of all scripts.
pub fn asks_at(mem: &Mem, stack: &Stack) -> Option<(u32, u32)> {
    let (code, next) = going_on(mem, stack).next()?;
    // An instruction that asks is run again, and one that a machine works for is behind it.
    let is_machine = is_asked_inside(mem, stack);
    Some((code, next.saturating_sub(is_machine.into())))
}

/// Whether a path that rests with a question does so inside a built-in, and not at an instruction of the page's code.
pub fn is_asked_inside(mem: &Mem, stack: &Stack) -> bool {
    let is_there = stack.size() > 0;
    is_there
        && (stack.cell(mem, stack.running(), machine::cell::MACHINE as usize))
            .as_int()
            .is_some()
}

/// Where a function's frame goes on.
#[inline(always)]
pub fn resting(frame: &[Value; FRAME]) -> usize {
    frame[cell::PC as usize]
        .as_int()
        .expect("a frame says where it goes on") as usize
}

/// The number of the running function's code.
#[inline(always)]
pub fn running(mem: &Mem, frame: &[Value; FRAME]) -> u32 {
    code_of(mem, frame[cell::FUNCTION as usize])
}

/// The number of a function's code.
#[inline(always)]
fn code_of(mem: &Mem, function: Value) -> u32 {
    let r = function.as_object().expect("a frame names its function");
    let id = mem.get(r).own_cell(function::CODE).as_int();
    id.expect("a function has its code") as u32
}

#[inline(always)]
pub fn environment(r: Ref<Environment>) -> Value {
    Value::handle::<{ tag::ENVIRONMENT }, _>(r)
}

#[inline(always)]
pub fn environment_of(v: Value) -> Ref<Environment> {
    v.as_handle::<{ tag::ENVIRONMENT }, _>()
        .expect("a frame names its environment")
}
