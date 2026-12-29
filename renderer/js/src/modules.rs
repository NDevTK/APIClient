//! ECMAScript §16.2.1 Module Semantics: a page's modules, how they are linked and evaluated, and `import()`. The host makes a
//! module of each text that it loaded, says which modules its requests came to, and enters the first one.

use crate::assumed::Assumed;
use crate::interpret::{Interpreter, environment, environment_of};
use crate::machine::{self, A, B, C, D, Machine, Next, OWN, Step};
use crate::map::Map;
use crate::need;
use crate::object::{Class, Environment, Object, ObjectValue, Row, flag, function, tag};
use crate::property::{Key, Property};
use crate::realm::{Intrinsic, Realm, realm_value};
use crate::store::{Name, PLAIN};
use crate::text;
use crate::unknown::{self, Path, Question, as_unknown};
use renderer_content::code::{Compare, Form, cell};
use renderer_content::source::Source;
use renderer_content::tree::{Declared, Exported, Part, Request};
use renderer_heap::{List, Mem, Ref, Stack, Value, record};

record! {
    /// ECMAScript §16.2.1.6.1 Cyclic Module Records and §16.2.1.7 Source Text Module Records. One without code is a §16.2.1.8
    /// Synthetic Module Record, whose environment holds its `default`.
    pub struct Module = 33 {
        status: u16,
        /// The number of its code, or `NO_CODE`.
        code: u32,
        /// [[DFSAncestorIndex]], and the module's own index in that walk.
        ancestor: u32,
        index: u32,
        /// [[PendingAsyncDependencies]].
        pending: u32,
        gap: u32,
        /// [[AsyncEvaluationOrder]]: 0 where it is unset, and `DONE`.
        order: u64,
        /// Its address, for `import.meta`, and [[HostDefined]].
        script: Value,
        host: Value,
        /// See `Interpreter::root`.
        shown: Value,
        /// The frame of its body while it rests in front of the first statement.
        frame: Value,
        environment: Value,
        /// [[EvaluationError]], or a hole.
        error: Value,
        namespace: Value,
        /// What `import.meta` is, once it was asked for.
        meta: Value,
        /// The promise of [[TopLevelCapability]].
        promise: Value,
        /// [[LoadedModules]] in the order of its requests, and [[AsyncParentModules]].
        requests: Ref<Row>,
        parents: Ref<Row>,
        /// [[CycleRoot]].
        root: Ref<Module>,
    }
}

const NO_CODE: u32 = u32::MAX;
const DONE: u64 = u64::MAX;

const UNLINKED: u16 = 0;
const LINKING: u16 = 1;
const LINKED: u16 = 2;
const EVALUATING: u16 = 3;
const EVALUATING_ASYNC: u16 = 4;
const EVALUATED: u16 = 5;

fn handle(r: Ref<Module>) -> Value {
    Value::handle::<{ tag::STATE }, _>(r)
}

/// The environment that a script begins with, whichever of its functions this one is of.
pub(crate) fn outermost(mem: &Mem, mut at: Ref<Environment>) -> Ref<Environment> {
    while let Some(outer) = mem.get(at).outer.some() {
        at = outer;
    }
    at
}

/// The realm of the script whose function has this environment around it.
pub fn realm_of(mem: &Mem, inside: Ref<Environment>) -> Ref<Realm> {
    let realm = Environment::get(mem, outermost(mem, inside), 3);
    realm
        .as_handle::<{ tag::STATE }, _>()
        .expect("a script's realm")
}

fn module_of(v: Value) -> Ref<Module> {
    v.as_handle::<{ tag::STATE }, Module>()
        .expect("a cell that names a module")
}

/// ECMAScript §16.2.1.6.1's ResolvedBinding Records.
#[derive(Clone, Copy, PartialEq)]
enum Resolved {
    /// A cell of a module's environment.
    Binding(Ref<Module>, u32),
    Namespace(Ref<Module>),
}

/// What ResolveExport gives where there is no binding.
#[derive(Clone, Copy)]
enum Unresolved {
    Absent,
    /// Modules that take it from each other, and what the last of them is asked for as.
    Cycle(Name),
    Ambiguous,
}

impl<'s> Interpreter<'s> {
    /// A module of a text that the store read as one. `script`: its address, for `import.meta`. `host`: [[HostDefined]], which who loads
    /// what an `import()` in it asks for has back.
    pub fn new_module(&self, mem: &mut Mem, code: u32, script: Value, host: Value) -> Value {
        let count = self.store.source_of(code).0.tree.module.requests.len();
        let holes = List::default().extend(mem, (0..count).map(|_| Value::HOLE));
        let requests = Row::of(mem, holes);
        self.make_module(mem, code, [script, host], requests)
    }

    /// Has the stack of an error say this of the module in the place of its address: see `root`.
    pub fn show_module(&self, mem: &mut Mem, module: Value, shown: Value) {
        mem.edit(module_of(module)).shown = shown;
    }

    /// The synthetic module whose `default` is this value: §16.2.1.8.1 CreateDefaultExportSyntheticModule ( defaultExport ).
    pub fn new_value_module(&self, mem: &mut Mem, value: Value) -> Value {
        let requests = Row::of(mem, List::default());
        let made = self.make_module(mem, NO_CODE, [Value::UNDEFINED; 2], requests);
        let of = Environment::of(mem, Ref::NONE, 1);
        Environment::set(mem, of, 0, value);
        let module = mem.edit(module_of(made));
        module.environment = environment(of);
        module.status = EVALUATED;
        module.root = module_of(made);
        made
    }

    fn make_module(
        &self,
        mem: &mut Mem,
        code: u32,
        [script, host]: [Value; 2],
        requests: Ref<Row>,
    ) -> Value {
        let parents = Row::of(mem, List::default());
        let (r, new) = mem.make::<Module>(0);
        (new.code, new.script, new.host) = (code, script, host);
        new.shown = script;
        (new.requests, new.parents) = (requests, parents);
        for cell in [&mut new.frame, &mut new.environment, &mut new.error] {
            *cell = Value::HOLE;
        }
        for cell in [&mut new.namespace, &mut new.meta, &mut new.promise] {
            *cell = Value::HOLE;
        }
        handle(r)
    }

    /// What a module asks for, each to be answered before it is entered.
    pub fn requests_of(&self, mem: &Mem, module: Value) -> &'s [Request] {
        match mem.get(module_of(module)).code {
            NO_CODE => &[],
            code => &self.store.source_of(code).0.tree.module.requests,
        }
    }

    /// Whether the module, or a hole for one that is none, awaits something at its top level.
    pub fn awaits(&self, mem: &Mem, module: Value) -> bool {
        module != Value::HOLE && has_await(self, mem, module_of(module))
    }

    /// Says which module a request came to.
    pub fn answer_request(&self, mem: &mut Mem, module: Value, request: u32, with: Value) {
        let requests = mem.get(module_of(module)).requests;
        let list = *mem.get(requests).cells;
        assert!(request < list.len(), "a request of the module");
        list.set(mem, request, with);
    }

    /// Puts the machine on an empty stack that links and evaluates a module whose requests are all answered, those of the
    /// modules that they came to among them. Its result is the promise of the evaluation; a module that does not link throws.
    pub fn enter_module(
        &mut self,
        mem: &mut Mem,
        stack: &mut Stack,
        path: Ref<Path>,
        module: Value,
    ) {
        self.stand(mem, path);
        self.push_machine(mem, stack, Machine::RunModule, &machine::operands([module]));
    }

    /// The module that the host keeps under a name.
    pub fn kept_module(&self, mem: &Mem, path: Ref<Path>, name: Name) -> Option<Value> {
        let map = mem.get(path).modules.some()?;
        let entry = Map::get(self.store, mem, map, Value::name(name.0))?;
        Some(entry.value)
    }

    /// Keeps a module under a name that has none yet.
    pub fn keep_module(&self, mem: &mut Mem, path: Ref<Path>, name: Name, module: Value) {
        let map = match mem.get(path).modules.some() {
            Some(map) => map,
            None => {
                let map = Map::new(mem);
                mem.edit(path).modules = map;
                map
            }
        };
        debug_assert!(
            self.kept_module(mem, path, name).is_none(),
            "a name has one module"
        );
        Map::add(
            self.store,
            mem,
            map,
            Value::name(name.0),
            module,
            Value::HOLE,
        );
    }

    /// What the evaluation of a module came to: nothing while it goes on or was not begun, and what it threw.
    pub fn outcome(&self, mem: &Mem, module: Value) -> Option<Result<(), Value>> {
        let module = mem.get(module_of(module));
        if module.error != Value::HOLE {
            return Some(Err(module.error));
        }
        (module.status == EVALUATED).then_some(Ok(()))
    }

    /// Takes the first `import()` that waits for a module: §16.2.1.10 HostLoadImportedModule ( referrer, moduleRequest,
    /// hostDefined, payload ). Its specifier is a text, or an unknown whose example is one.
    pub fn take_import(&self, mem: &mut Mem, path: Ref<Path>) -> Option<Wanted> {
        let row = mem.get(path).imports.some()?;
        let list = *mem.get(row).cells;
        let mut wanted = (0..list.len().min(4)).filter_map(|i| list.get(mem, i));
        let [host, specifier, attributes, promise] = [(); 4].map(|()| wanted.next());
        let attributes = *mem.get(Row::at(attributes?)).cells;
        let wanted = Wanted {
            host: host?,
            specifier: specifier?,
            attributes: (0..attributes.len())
                .filter_map(|i| attributes.get(mem, i))
                .collect(),
            promise: promise?,
        };
        let left: Vec<Value> = (4..list.len()).filter_map(|i| list.get(mem, i)).collect();
        let left = List::default().extend(mem, left);
        mem.edit(row).cells = left;
        Some(wanted)
    }

    /// Puts the machine on an empty stack that ends an `import()`: §13.3.10.3 ContinueDynamicImport ( promiseCapability,
    /// moduleCompletion ), of a module as `enter_module` wants one, or of the error that loading it came to.
    pub fn enter_import(
        &mut self,
        mem: &mut Mem,
        stack: &mut Stack,
        path: Ref<Path>,
        promise: Value,
        loaded: Result<Value, Value>,
    ) {
        self.stand(mem, path);
        let given = match loaded {
            Ok(module) => [promise, module, Value::HOLE],
            Err(error) => [promise, Value::HOLE, error],
        };
        self.push_machine(mem, stack, Machine::EndImport, &machine::operands(given));
    }

    fn source(&self, mem: &Mem, module: Ref<Module>) -> Option<&'s Source> {
        let code = mem.get(module).code;
        (code != NO_CODE).then(|| self.store.source_of(code).0)
    }

    /// §16.2.1.7.2.2 ResolveExport ( exportName [ , resolveSet ] ) of a Source Text Module Record. What `export *` leads to is
    /// looked through as one row of places, since the binding that each of them gives has to be the same whichever comes first.
    fn resolve(&self, mem: &Mem, module: Ref<Module>, name: Name) -> Result<Resolved, Unresolved> {
        let mut seen = std::collections::HashSet::new();
        // With each place, what its module was asked for as by one that gives the name on.
        let mut places = vec![(module, name, None)];
        let mut found: Option<Resolved> = None;
        let mut why = Unresolved::Absent;
        while let Some((module, name, given)) = places.pop() {
            if !seen.insert((module, name)) {
                why = given.map_or(why, Unresolved::Cycle);
                continue;
            }
            let Some(source) = self.source(mem, module) else {
                if name == Name::DEFAULT {
                    merge(&mut found, Resolved::Binding(module, 0))?;
                }
                continue;
            };
            let of = &source.tree.module;
            if let Some(export) = source.export(name) {
                match self.follow(mem, module, export.what) {
                    Followed::Here(resolved) => merge(&mut found, resolved)?,
                    Followed::There(from, name, specifier) => {
                        places.push((from, name, Some(given.unwrap_or(specifier))));
                    }
                }
                continue;
            }
            // No `export *` gives a default.
            if name == Name::DEFAULT {
                continue;
            }
            let stars = of.exports.iter().filter(|export| export.name.is_none());
            for star in stars {
                let Exported::From { request, .. } = star.what else {
                    unreachable!("`export *` is of another module");
                };
                places.push((self.requested(mem, module, request), name, None));
            }
        }
        found.ok_or(why)
    }

    fn requested(&self, mem: &Mem, module: Ref<Module>, request: u32) -> Ref<Module> {
        let requests = *mem.get(mem.get(module).requests).cells;
        let of = requests.get(mem, request).filter(|v| *v != Value::HOLE);
        module_of(of.expect("a module is entered once its requests are answered"))
    }

    /// Where an export's entry leads: a binding of the module, or a name of another one.
    fn follow(&self, mem: &Mem, module: Ref<Module>, what: Exported) -> Followed {
        let source = self
            .source(mem, module)
            .expect("a module with exports has code");
        let (request, part) = match what {
            Exported::From { request, part } => (request, part),
            Exported::Local(name) => {
                let binding = local(source, name);
                let bound = &source.tree.bindings[binding as usize];
                if bound.declared != Declared::Import {
                    let index = source.plan.homes[binding as usize];
                    let index = index.expect("a module's own bindings live in its environment");
                    return Followed::Here(Resolved::Binding(module, index));
                }
                let imports = &source.tree.module.imports;
                let import = imports
                    .iter()
                    .find(|import| of_import(source, import.local) == binding);
                let import = import.expect("a binding of an import");
                (import.request, import.part)
            }
        };
        let of = self.requested(mem, module, request);
        match part {
            Part::Name(name) => {
                let request = &source.tree.module.requests[request as usize];
                Followed::There(of, name, request.specifier)
            }
            Part::Namespace => Followed::Here(Resolved::Namespace(of)),
        }
    }

    /// The names of §16.2.1.7.2.1 GetExportedNames ( [ exportStarSet ] ).
    fn exported_names(&self, mem: &Mem, module: Ref<Module>) -> Vec<Name> {
        let mut seen = std::collections::HashSet::new();
        let (mut known, mut names) = (std::collections::HashSet::new(), Vec::new());
        let mut modules = vec![module];
        while let Some(at) = modules.pop() {
            if !seen.insert(at) {
                continue;
            }
            let Some(source) = self.source(mem, at) else {
                if at == module {
                    names.push(Name::DEFAULT);
                }
                continue;
            };
            for export in &source.tree.module.exports {
                match (export.name, export.what) {
                    (Some(name), _) if name != Name::DEFAULT || at == module => {
                        if known.insert(name) {
                            names.push(name);
                        }
                    }
                    (Some(_), _) => {}
                    (None, Exported::From { request, .. }) => {
                        modules.push(self.requested(mem, at, request));
                    }
                    (None, Exported::Local(_)) => unreachable!("`export *` is of another module"),
                }
            }
        }
        names
    }

    /// §16.2.1.11 GetModuleNamespace ( module ) and §10.4.6.12 ModuleNamespaceCreate ( module, exports ).
    ///
    /// Residual: the names of a module are found in one step. The diff that makes a machine of it rests; until then a module of
    /// a hundred thousand exports takes one step to be named whole.
    fn namespace(&mut self, mem: &mut Mem, module: Ref<Module>) -> Value {
        let made = mem.get(module).namespace;
        if made != Value::HOLE {
            return made;
        }
        let store = self.store;
        let mut names = self.exported_names(mem, module);
        names.retain(|name| self.resolve(mem, module, *name).is_ok());
        names.sort_by(|a, b| store.text(*a).units().cmp(store.text(*b).units()));
        let map = Map::new(mem);
        for name in names {
            let resolved = self.resolve(mem, module, name);
            let Ok(resolved) = resolved else {
                unreachable!("only these were kept")
            };
            // An environment and the cell's place in it, or a module whose namespace it is.
            let (home, index) = match resolved {
                Resolved::Binding(of, index) => {
                    let environment = mem.get(of).environment;
                    (environment, Value::int(index as i32))
                }
                Resolved::Namespace(of) => (handle(of), Value::HOLE),
            };
            Map::add(store, mem, map, Value::name(name.0), home, index);
        }
        let map = Value::handle::<{ tag::STATE }, _>(map);
        let r = self.object_of(mem, Class::Namespace, Ref::NONE, &[map]);
        let tag = Value::name(store.name("Module").0);
        self.add(mem, r, Key::Name(Name::TO_STRING_TAG), tag, 0);
        mem.edit(r).raise(flag::FIXED);
        let made = Value::object(r);
        mem.edit(module).namespace = made;
        made
    }

    /// §10.4.6.5 [[GetOwnProperty]] ( P ) of a module's namespace, where the key is one of its exports: a binding that has no
    /// value yet is a property whose getter throws.
    pub fn exported(&mut self, mem: &mut Mem, r: Ref<Object>, name: Name) -> Option<Property> {
        let map = exports_of(mem, r);
        let entry = Map::get(self.store, mem, map, Value::name(name.0))?;
        let value = match entry.beside.as_int() {
            Some(index) => Environment::get(mem, environment_of(entry.value), index as u32),
            None => self.namespace(mem, module_of(entry.value)),
        };
        Some(Property::of_export(self, mem, name, value))
    }

    /// Whether a namespace's key is an export whose binding has no value yet: what §10.4.6.5 [[GetOwnProperty]] ( P ) throws for.
    pub fn is_early(&mut self, mem: &mut Mem, r: Ref<Object>, key: Key) -> bool {
        mem.get(r).is(Class::Namespace)
            && self.own(mem, r, key).is_some_and(|own| own.is_accessor())
    }

    /// Gives the cell of an import what it is bound to: a `Lexical` for a binding, or the namespace itself.
    fn bind_import(&mut self, mem: &mut Mem, module: Ref<Module>, index: usize) {
        let source = self.source(mem, module).expect("only code imports");
        let import = source.tree.module.imports[index];
        let from = self.requested(mem, module, import.request);
        let value = match import.part {
            Part::Namespace => self.namespace(mem, from),
            Part::Name(name) => match self.resolve(mem, from, name) {
                Ok(Resolved::Binding(of, index)) => {
                    let home = environment_of(mem.get(of).environment);
                    crate::access::Lexical::of(mem, home, index)
                }
                Ok(Resolved::Namespace(of)) => self.namespace(mem, of),
                Err(_) => unreachable!("it was resolved before the module was made"),
            },
        };
        let home = source.plan.homes[of_import(source, import.local) as usize];
        let own = environment_of(mem.get(module).environment);
        Environment::set(mem, own, home.expect("a module's own binding"), value);
    }

    /// The environment that every function of a text stands in at last: it has the [[HostDefined]] of the text, and of a module
    /// which it is. `shown`: what the stack of an error says that it comes from, a text, or a `Row` of the call that evaluated it, or one of
    /// a text and the line and the column there that it begins at, or undefined. The last cell is the realm of those functions.
    pub fn root(
        &self,
        mem: &mut Mem,
        host: Value,
        module: Value,
        shown: Value,
    ) -> Ref<Environment> {
        debug_assert!(shown != Value::HOLE, "what is not known is undefined");
        let r = Environment::of(mem, Ref::NONE, 4);
        Environment::set(mem, r, 0, host);
        Environment::set(mem, r, 1, module);
        Environment::set(mem, r, 2, shown);
        Environment::set(mem, r, 3, realm_value(self.realm));
        r
    }

    /// Where the text of a function comes from, as the stack of an error says it.
    pub fn shown_as(&self, mem: &Mem, function: Value) -> Value {
        Environment::get(mem, self.root_of(mem, function), 2)
    }

    fn root_of(&self, mem: &Mem, function: Value) -> Ref<Environment> {
        let function = function.as_object().expect("a frame names its function");
        outermost(
            mem,
            environment_of(mem.get(function).own_cell(function::ENVIRONMENT)),
        )
    }

    /// The [[HostDefined]] of the text of a function: §16.2.1.10's referrer.
    pub fn host_of(&self, mem: &Mem, function: Value) -> Value {
        Environment::get(mem, self.root_of(mem, function), 0)
    }

    /// §13.3.12.1 Runtime Semantics: Evaluation of `import.meta`, with HTML §8.1.6.7.3 HostGetImportMetaProperties's `url`
    /// and `resolve`.
    pub fn meta(&mut self, mem: &mut Mem, function: Value) -> Value {
        let module = module_of(Environment::get(mem, self.root_of(mem, function), 1));
        let made = mem.get(module).meta;
        if made != Value::HOLE {
            return made;
        }
        let script = mem.get(module).script;
        let meta = self.new_object(mem, Ref::NONE);
        let url = Key::Name(self.store.name("url"));
        self.define_own(mem, meta, url, script, PLAIN);
        if let Some(number) = self.store.tables.resolve {
            let resolve = Value::object(self.native(mem, number, script));
            let name = Key::Name(self.store.name("resolve"));
            self.define_own(mem, meta, name, resolve, PLAIN);
        }
        mem.edit(module).meta = Value::object(meta);
        Value::object(meta)
    }

    /// The SyntaxError of a name that another module does not give: §16.2.1.7.3.1 InitializeEnvironment ( ), steps 1 and 7.
    fn check_name(
        &mut self,
        mem: &mut Mem,
        module: Ref<Module>,
        request: u32,
        name: Name,
    ) -> Option<Value> {
        let from = self.requested(mem, module, request);
        let why = self.resolve(mem, from, name).err()?;
        let source = self.source(mem, module).expect("only code imports");
        let specifier = source.tree.module.requests[request as usize].specifier;
        let (specifier, name) = (self.store.text(specifier), self.store.text(name));
        let text = match why {
            Unresolved::Absent => format!(
                "The requested module '{specifier}' does not provide an export named '{name}'"
            ),
            Unresolved::Ambiguous => format!(
                "The requested module '{specifier}' contains conflicting star exports for name '{name}'"
            ),
            Unresolved::Cycle(at) => {
                let at = self.store.text(at);
                format!("Detected cycle while resolving name '{name}' in '{at}'")
            }
        };
        Some(self.error(mem, Intrinsic::SyntaxErrorPrototype, &text))
    }
}

/// An `import()` that waits for its module.
pub struct Wanted {
    /// The [[HostDefined]] of the text that has it.
    pub host: Value,
    pub specifier: Value,
    /// Its attributes, each key before its value.
    pub attributes: Vec<Value>,
    /// What `enter_import` is given again.
    pub promise: Value,
}

enum Followed {
    Here(Resolved),
    /// The name of another module, and what that one is asked for as.
    There(Ref<Module>, Name, Name),
}

fn merge(found: &mut Option<Resolved>, resolved: Resolved) -> Result<(), Unresolved> {
    if found.is_some_and(|found| found != resolved) {
        return Err(Unresolved::Ambiguous);
    }
    *found = Some(resolved);
    Ok(())
}

/// The binding of a name at a module's top.
fn local(source: &Source, name: Name) -> u32 {
    source
        .module_binding(name)
        .expect("the parser has checked the names that are exported")
}

/// The binding that an import declares.
fn of_import(source: &Source, local: renderer_content::tree::At) -> u32 {
    source
        .tree
        .declared(local)
        .expect("an import declares a name")
}

pub fn exports_of(mem: &Mem, r: Ref<Object>) -> Ref<Map> {
    let own = mem.get(r).own_cell(0).as_handle::<{ tag::STATE }, Map>();
    own.expect("a namespace has its exports")
}

/// Links a module and evaluates it: §16.2.1.6.1.2 Link ( ) and §16.2.1.6.1.3 Evaluate ( ).
pub fn run(s: &mut Step<'_, '_>) -> Next {
    match s.stage() {
        0 => s.run(Machine::LinkModule, [s.at(A)], OWN, 1),
        _ => s.run_last(Machine::EvaluateModule, [s.at(A)]),
    }
}

/// §16.2.1.6.1.2 Link ( ). Every module that is reached and not linked yet is put in the order of InnerModuleLinking, then each is
/// checked, then each is run up to its first statement, where its functions are made, and at last the imports are bound, whose
/// modules all have an environment by then.
pub fn link(s: &mut Step<'_, '_>) -> Next {
    /// Pairs of a module and the request that is next, of those the walk stands in.
    const WALK: usize = OWN;
    const ORDER: usize = OWN + 1;
    const AT: usize = OWN + 2;
    const ITEM: usize = OWN + 3;
    const NOW: usize = OWN + 4;
    let next = |s: &mut Step<'_, '_>, stage| {
        let at = s.number(AT) + 1.0;
        s.set_number(AT, at);
        s.set(ITEM, Value::int(0));
        s.to(stage)
    };
    let module = |s: &Step<'_, '_>| {
        let order = *s.mem.get(s.row(ORDER)).cells;
        order.get(s.mem, s.number(AT) as u32).map(module_of)
    };
    match s.stage() {
        0 => {
            for cell in [WALK, ORDER] {
                let row = Row::of(s.mem, List::default());
                s.set(cell, Row::value(row));
            }
            s.set(AT, Value::int(0));
            s.set(ITEM, Value::int(0));
            let first = module_of(s.at(A));
            enter(s, WALK, first, LINKING);
            s.to(1)
        }
        1 => {
            let Some((of, request)) = leave(s, WALK) else {
                return s.to(2);
            };
            match requested(s.mem, of, request) {
                Some(other) => enter(s, WALK, other, LINKING),
                None => {
                    let row = s.row(ORDER);
                    Row::push(s.mem, row, handle(of));
                }
            }
            Next::More
        }
        // The names that a module gives on, and those that it takes.
        2 => {
            let Some(of) = module(s) else {
                s.set(AT, Value::int(0));
                return s.to(3);
            };
            let item = s.number(ITEM) as usize;
            let source = s.interpreter.source(s.mem, of).expect("a value is linked");
            let module = &source.tree.module;
            let exports = module.exports.len();
            let wanted = if item < exports {
                match (module.exports[item].name, module.exports[item].what) {
                    (
                        Some(_),
                        Exported::From {
                            request,
                            part: Part::Name(name),
                        },
                    ) => Some((request, name)),
                    _ => None,
                }
            } else {
                match module.imports.get(item - exports) {
                    None => return next(s, 2),
                    Some(import) => match import.part {
                        Part::Name(name) => Some((import.request, name)),
                        Part::Namespace => None,
                    },
                }
            };
            s.work.charge(1);
            s.set_number(ITEM, item as f64 + 1.0);
            let error = wanted
                .and_then(|(request, name)| s.interpreter.check_name(s.mem, of, request, name));
            match error {
                Some(error) => {
                    unlink(s, ORDER);
                    Next::Throw(error)
                }
                None => Next::More,
            }
        }
        3 => {
            let Some(of) = module(s) else {
                s.set(AT, Value::int(0));
                return s.to(5);
            };
            let module = s.mem.get(of);
            let (code, shown, host) = (module.code, module.shown, module.host);
            let root = s.interpreter.root(s.mem, host, handle(of), shown);
            let function = s.interpreter.closure(s.mem, code, root, Form::Plain);
            s.call(Value::object(function), Value::UNDEFINED, &[], NOW, 4)
        }
        4 => {
            let of = module(s).expect("the module that was run");
            let frame = s.at(NOW);
            let cells = *s.mem.get(Row::at(frame)).cells;
            let own = cells.get(s.mem, u32::from(cell::ENVIRONMENT) - 1);
            let edit = s.mem.edit(of);
            (edit.frame, edit.environment) = (frame, own.expect("a frame's environment"));
            next(s, 3)
        }
        _ => {
            let Some(of) = module(s) else {
                return Next::Return(Value::UNDEFINED);
            };
            let item = s.number(ITEM) as usize;
            let source = s.interpreter.source(s.mem, of).expect("a value is linked");
            if item == source.tree.module.imports.len() {
                s.mem.edit(of).status = LINKED;
                return next(s, 5);
            }
            s.work.charge(1);
            s.interpreter.bind_import(s.mem, of, item);
            s.set_number(ITEM, item as f64 + 1.0);
            Next::More
        }
    }
}

/// Puts a module that the walk has not come to yet on top of it.
fn enter(s: &mut Step<'_, '_>, walk: usize, module: Ref<Module>, status: u16) {
    if s.mem.get(module).status + 1 == status {
        s.mem.edit(module).status = status;
        let row = s.row(walk);
        Row::push(s.mem, row, handle(module));
        Row::push(s.mem, row, Value::int(0));
    }
}

/// The module on top of a walk and its next request, which is counted; the module is gone from the walk behind its last one.
fn leave(s: &mut Step<'_, '_>, walk: usize) -> Option<(Ref<Module>, u32)> {
    let row = s.row(walk);
    let cells = *s.mem.get(row).cells;
    let top = cells.len().checked_sub(2)?;
    let module = module_of(cells.get(s.mem, top).expect("a module"));
    let request = cells.get(s.mem, top + 1).and_then(Value::as_int);
    let request = request.expect("the request that is next") as u32;
    s.work.charge(1);
    if requested(s.mem, module, request).is_none() {
        s.mem.edit(row).cells = std::mem::take(&mut s.mem.edit(row).cells).cut(s.mem, top);
    } else {
        cells.set(s.mem, top + 1, Value::int(request as i32 + 1));
    }
    Some((module, request))
}

fn requested(mem: &Mem, module: Ref<Module>, request: u32) -> Option<Ref<Module>> {
    let requests = *mem.get(mem.get(module).requests).cells;
    requests.get(mem, request).map(module_of)
}

/// §16.2.1.6.1.2 Link ( ), step 4: what was not linked may be asked again.
fn unlink(s: &mut Step<'_, '_>, order: usize) {
    let order = *s.mem.get(s.row(order)).cells;
    for i in 0..order.len() {
        let of = module_of(order.get(s.mem, i).expect("a module"));
        s.mem.edit(of).status = UNLINKED;
    }
}

/// §16.2.1.6.1.3 Evaluate ( ) with §16.2.1.6.1.3.1 InnerModuleEvaluation ( module, stack, index ), whose calls of itself are the
/// walk's.
pub fn evaluate(s: &mut Step<'_, '_>) -> Next {
    const WALK: usize = OWN;
    /// The standard's stack: the modules whose cycle is not whole yet.
    const OPEN: usize = OWN + 1;
    const INDEX: usize = OWN + 2;
    const NOW: usize = OWN + 3;
    const OF: usize = OWN + 4;
    match s.stage() {
        0 => {
            let mut first = module_of(s.at(A));
            if s.mem.get(first).status >= EVALUATING_ASYNC
                && let Some(root) = s.mem.get(first).root.some()
            {
                first = root;
                s.set(A, handle(root));
            }
            let promise = s.mem.get(first).promise;
            if promise != Value::HOLE {
                return Next::Return(promise);
            }
            let promise = s.interpreter.new_promise(s.mem);
            s.mem.edit(first).promise = promise;
            for cell in [WALK, OPEN] {
                let row = Row::of(s.mem, List::default());
                s.set(cell, Row::value(row));
            }
            s.set(INDEX, Value::int(0));
            s.catch_at(9);
            if s.mem.get(first).error != Value::HOLE {
                return Next::Throw(s.mem.get(first).error);
            }
            if s.mem.get(first).status == LINKED {
                begin(s, [WALK, OPEN, INDEX], first);
            }
            s.to(1)
        }
        // The next request of the module on top.
        1 => {
            let Some((of, request)) = leave(s, WALK) else {
                let first = module_of(s.at(A));
                if s.mem.get(first).status == EVALUATED {
                    let promise = s.mem.get(first).promise;
                    let given = [promise, Value::UNDEFINED, Value::FALSE];
                    return s.run(Machine::Settle, given, NOW, 8);
                }
                return s.to(8);
            };
            s.set(OF, handle(of));
            let Some(other) = requested(s.mem, of, request) else {
                return s.to(3);
            };
            if s.mem.get(other).status == LINKED {
                begin(s, [WALK, OPEN, INDEX], other);
                // What it comes to is looked at where the walk is back.
                let row = s.row(WALK);
                let cells = *s.mem.get(row).cells;
                let at = cells.len() - 3;
                cells.set(s.mem, at, Value::int(request as i32));
                return Next::More;
            }
            if s.mem.get(other).status == EVALUATING {
                let ancestor = s.mem.get(other).ancestor.min(s.mem.get(of).ancestor);
                s.mem.edit(of).ancestor = ancestor;
            }
            // One that is still evaluating is none's but the walk's.
            let root = s.mem.get(other).root.some().unwrap_or(other);
            for r in [other, root] {
                if s.mem.get(r).error != Value::HOLE {
                    return Next::Throw(s.mem.get(r).error);
                }
            }
            if !matches!(s.mem.get(root).order, 0 | DONE) {
                s.mem.edit(of).pending += 1;
                let parents = s.mem.get(root).parents;
                Row::push(s.mem, parents, handle(of));
            }
            Next::More
        }
        // Its requests are evaluated: the module itself.
        3 => {
            let of = module_of(s.at(OF));
            let waits = s.mem.get(of).pending > 0;
            if waits || has_await(s.interpreter, s.mem, of) {
                let path = s.mem.edit(s.interpreter.path);
                path.evaluated += 1;
                let order = path.evaluated;
                s.mem.edit(of).order = order;
                if waits {
                    return s.to(4);
                }
                return s.run(Machine::RunAsyncModule, [s.at(OF)], NOW, 4);
            }
            execute(s, of, NOW, 4)
        }
        // §16.2.1.6.1.3.1, step 16: a cycle whose first module this is, is whole.
        4 => {
            let of = module_of(s.at(OF));
            let is_first = s.mem.get(of).ancestor == s.mem.get(of).index;
            s.to(if is_first { 5 } else { 1 })
        }
        5 => {
            let of = module_of(s.at(OF));
            let row = s.row(OPEN);
            let cells = *s.mem.get(row).cells;
            let last = cells.len() - 1;
            let done = module_of(cells.get(s.mem, last).expect("the module is open"));
            s.mem.edit(row).cells = std::mem::take(&mut s.mem.edit(row).cells).cut(s.mem, last);
            s.work.charge(1);
            let edit = s.mem.edit(done);
            edit.status = if edit.order == 0 {
                EVALUATED
            } else {
                EVALUATING_ASYNC
            };
            edit.root = of;
            s.to(if done == of { 1 } else { 5 })
        }
        8 => {
            let first = module_of(s.at(A));
            Next::Return(s.mem.get(first).promise)
        }
        // Step 9 of Evaluate: the modules that are open have failed.
        _ => {
            let error = s.caught();
            let open = *s.mem.get(s.row(OPEN)).cells;
            for i in 0..open.len() {
                let of = module_of(open.get(s.mem, i).expect("a module"));
                let of = s.mem.edit(of);
                (of.status, of.error) = (EVALUATED, error);
            }
            let first = module_of(s.at(A));
            let promise = s.mem.get(first).promise;
            s.interpreter.reject(s.mem, promise, error);
            Next::Return(promise)
        }
    }
}

/// Steps 5 to 10 of InnerModuleEvaluation: the module is evaluating, and its requests come next.
fn begin(s: &mut Step<'_, '_>, cells: [usize; 3], module: Ref<Module>) {
    let [walk, open, index] = cells;
    enter(s, walk, module, EVALUATING);
    let row = s.row(open);
    Row::push(s.mem, row, handle(module));
    let at = s.number(index);
    s.set_number(index, at + 1.0);
    let edit = s.mem.edit(module);
    (edit.index, edit.ancestor, edit.pending) = (at as u32, at as u32, 0);
}

fn has_await(interpreter: &Interpreter<'_>, mem: &Mem, module: Ref<Module>) -> bool {
    let source = interpreter.source(mem, module);
    source.is_some_and(|source| source.tree.module.top_level_await)
}

/// §16.2.1.7.3.2 ExecuteModule ( [ capability ] ): its body, from the first statement on.
fn execute(s: &mut Step<'_, '_>, module: Ref<Module>, into: usize, then: i32) -> Next {
    let frame = std::mem::replace(&mut s.mem.edit(module).frame, Value::HOLE);
    s.run(Machine::ResumeModule, [frame], into, then)
}

pub fn resume(s: &mut Step<'_, '_>) -> Next {
    Next::Resume {
        frame: s.at(A),
        value: Value::UNDEFINED,
        how: crate::generator::NEXT,
    }
}

/// §16.2.1.6.1.3.2 ExecuteAsyncModule ( module ). The promise is the one that its body, an asynchronous function, gives.
pub fn run_async(s: &mut Step<'_, '_>) -> Next {
    match s.stage() {
        0 => {
            let of = module_of(s.at(A));
            execute(s, of, OWN, 1)
        }
        _ => {
            let module = s.at(A);
            let done = ["module fulfilled", "module rejected"];
            let [fulfilled, rejected] = done.map(|name| s.interpreter.loose(s.mem, name, module));
            let reaction = [
                Value::int(crate::builtins::promise::Reaction::Then as i32),
                Value::UNDEFINED,
                fulfilled,
                rejected,
            ];
            s.interpreter.react(s.mem, s.frame[OWN], &reaction);
            Next::Return(Value::UNDEFINED)
        }
    }
}

/// §16.2.1.6.1.3.4 AsyncModuleExecutionFulfilled ( module ), as a machine: the module.
pub fn fulfilled(s: &mut Step<'_, '_>) -> Next {
    /// The modules that can run now, in the order in which they began to wait.
    const READY: usize = OWN;
    const AT: usize = OWN + 1;
    const NOW: usize = OWN + 2;
    let ready = |s: &Step<'_, '_>| {
        let ready = *s.mem.get(s.row(READY)).cells;
        ready.get(s.mem, s.number(AT) as u32).map(module_of)
    };
    match s.stage() {
        0 => {
            let of = module_of(s.at(A));
            if s.mem.get(of).status == EVALUATED {
                return Next::Return(Value::UNDEFINED);
            }
            s.set(AT, Value::int(0));
            let list = available(s, of);
            let list = List::default().extend(s.mem, list.into_iter().map(handle));
            let row = Row::of(s.mem, list);
            s.set(READY, Row::value(row));
            finish(s, of, NOW, 1)
        }
        1 => {
            let Some(of) = ready(s) else {
                return Next::Return(Value::UNDEFINED);
            };
            if s.mem.get(of).status == EVALUATED {
                return s.to(4);
            }
            if has_await(s.interpreter, s.mem, of) {
                return s.run(Machine::RunAsyncModule, [handle(of)], NOW, 4);
            }
            s.catch_at(3);
            execute(s, of, NOW, 2)
        }
        2 => {
            s.catch_no_more();
            let of = ready(s).expect("the module that ran");
            finish(s, of, NOW, 4)
        }
        3 => {
            let error = s.caught();
            let of = ready(s).expect("the module that ran");
            s.run(Machine::FailModule, [handle(of), error], NOW, 4)
        }
        _ => {
            let at = s.number(AT) + 1.0;
            s.set_number(AT, at);
            s.to(1)
        }
    }
}

/// The module is evaluated, and so is what waits for its promise.
fn finish(s: &mut Step<'_, '_>, module: Ref<Module>, into: usize, then: i32) -> Next {
    let edit = s.mem.edit(module);
    (edit.order, edit.status) = (DONE, EVALUATED);
    let promise = edit.promise;
    if promise == Value::HOLE {
        return s.to(then);
    }
    let given = [promise, Value::UNDEFINED, Value::FALSE];
    s.run(Machine::Settle, given, into, then)
}

/// §16.2.1.6.1.3.3 GatherAvailableAncestors ( module, execList ), sorted as its caller wants them.
fn available(s: &mut Step<'_, '_>, module: Ref<Module>) -> Vec<Ref<Module>> {
    let (mut ready, mut walk) = (Vec::new(), vec![module]);
    while let Some(of) = walk.pop() {
        let parents = *s.mem.get(s.mem.get(of).parents).cells;
        for i in 0..parents.len() {
            s.work.charge(1);
            let parent = module_of(parents.get(s.mem, i).expect("a module"));
            let root = s.mem.get(parent).root;
            if s.mem.get(parent).pending == 0 || s.mem.get(root).error != Value::HOLE {
                continue;
            }
            s.mem.edit(parent).pending -= 1;
            if s.mem.get(parent).pending == 0 {
                ready.push(parent);
                if !has_await(s.interpreter, s.mem, parent) {
                    walk.push(parent);
                }
            }
        }
    }
    ready.sort_by_key(|of| s.mem.get(*of).order);
    ready
}

/// §16.2.1.6.1.3.5 AsyncModuleExecutionRejected ( module, error ), as a machine: the module and the error. Its calls of itself
/// are in a `Row`, the next one last.
pub fn failed(s: &mut Step<'_, '_>) -> Next {
    const WALK: usize = OWN;
    if s.stage() == 0 {
        let list = List::default().extend(s.mem, [s.frame[A]]);
        let row = Row::of(s.mem, list);
        s.set(WALK, Row::value(row));
        return s.to(1);
    }
    let row = s.row(WALK);
    let cells = *s.mem.get(row).cells;
    let Some(last) = cells.len().checked_sub(1) else {
        return Next::Return(Value::UNDEFINED);
    };
    let of = module_of(cells.get(s.mem, last).expect("a module"));
    s.mem.edit(row).cells = std::mem::take(&mut s.mem.edit(row).cells).cut(s.mem, last);
    s.work.charge(1);
    if s.mem.get(of).status == EVALUATED {
        return Next::More;
    }
    let error = s.at(B);
    let edit = s.mem.edit(of);
    (edit.error, edit.status, edit.order) = (error, EVALUATED, DONE);
    let promise = edit.promise;
    if promise != Value::HOLE {
        s.interpreter.reject(s.mem, promise, error);
    }
    let parents = *s.mem.get(s.mem.get(of).parents).cells;
    for i in (0..parents.len()).rev() {
        let parent = parents.get(s.mem, i).expect("a module");
        Row::push(s.mem, row, parent);
    }
    Next::More
}

/// §13.3.10.2 EvaluateImportCall ( specifierExpression [ , optionsExpression ] ): what the call's own text was loaded as, the
/// specifier and the options. The promise is the result; the host takes the rest from the path.
pub fn import(s: &mut Step<'_, '_>) -> Next {
    const PROMISE: usize = OWN;
    const NOW: usize = OWN + 1;
    const KEYS: usize = OWN + 2;
    const AT: usize = OWN + 3;
    const ATTRIBUTES: usize = OWN + 4;
    match s.stage() {
        0 => {
            let promise = s.interpreter.new_promise(s.mem);
            s.set(PROMISE, promise);
            let row = Row::of(s.mem, List::default());
            s.set(ATTRIBUTES, Row::value(row));
            s.set(AT, Value::int(0));
            s.catch_at(9);
            s.text_of(B, 1)
        }
        1 => {
            let specifier = s.at(B);
            if unknown::known(s.mem, specifier).is_none() {
                let Some(at_hand) = unknown::example(s.mem, specifier) else {
                    return Next::Gap("a module whose specifier has no example");
                };
                // Which module it is follows from the whole of the text. It stays as it is, for the address made of it says what of it
                // is unknown.
                //
                // Residual: a path that is given another specifier loads nothing. The diff that has the solver propose one that the
                // page's own tables name loads that; until then such a path ends here by name.
                let is_it = Question::Compare(Compare::StrictEqual, specifier, at_hand);
                if !need!(s.ask_whether(is_it)) {
                    return Next::Gap("a module of another specifier than the one at hand");
                }
            }
            need!(s.take_examples(&[C], Assumed::Imported));
            match s.at(C) {
                Value::UNDEFINED => s.to(8),
                v if v.as_object().is_none() => {
                    s.type_error("The second argument to import() must be an object")
                }
                v => s.get_name(v, Name::WITH, NOW, 2),
            }
        }
        2 | 4 if as_unknown(s.at(NOW)).is_some() => {
            let known = need!(s.assume(s.at(NOW), Assumed::Imported));
            let stage = s.stage();
            s.give(NOW, known, stage)
        }
        2 if s.at(NOW) == Value::UNDEFINED => s.to(8),
        2 if s.at(NOW).as_object().is_none() => s.type_error("The 'with' option must be an object"),
        2 => {
            s.set(D, s.frame[NOW]);
            let which = crate::keys::TEXTS | crate::keys::VISIBLE;
            s.run(Machine::Keys, [s.at(D), Value::int(which.into())], KEYS, 3)
        }
        3 => {
            let keys = *s.mem.get(s.row(KEYS)).cells;
            match keys.get(s.mem, s.number(AT) as u32) {
                Some(key) => s.get(s.at(D), Key::from_kept(key), NOW, 4),
                None => s.to(8),
            }
        }
        4 => {
            if !text::is_text(s.at(NOW)) {
                return s.type_error("Import attribute value must be a string");
            }
            let keys = *s.mem.get(s.row(KEYS)).cells;
            let at = s.number(AT);
            let key = Key::from_kept(keys.get(s.mem, at as u32).expect("just read"));
            let key = key.value(s.mem);
            let (row, value) = (s.row(ATTRIBUTES), s.at(NOW));
            Row::push(s.mem, row, key);
            Row::push(s.mem, row, value);
            s.set_number(AT, at + 1.0);
            s.to(3)
        }
        8 => {
            let path = s.interpreter.path;
            let row = match s.mem.get(path).imports.some() {
                Some(row) => row,
                None => {
                    let row = Row::of(s.mem, List::default());
                    s.mem.edit(path).imports = row;
                    row
                }
            };
            for cell in [A, B, ATTRIBUTES, PROMISE] {
                let v = s.at(cell);
                Row::push(s.mem, row, v);
            }
            Next::Return(s.at(PROMISE))
        }
        // IfAbruptRejectPromise ( value, capability ).
        _ => {
            let error = s.caught();
            let promise = s.at(PROMISE);
            s.interpreter.reject(s.mem, promise, error);
            Next::Return(promise)
        }
    }
}

/// §13.3.10.3 ContinueDynamicImport ( promiseCapability, moduleCompletion ): the promise, the module, or the error that loading it
/// came to.
pub fn end_import(s: &mut Step<'_, '_>) -> Next {
    const NOW: usize = OWN;
    let promise = s.at(A);
    match s.stage() {
        0 if s.at(B) == Value::HOLE => {
            let error = s.at(C);
            s.interpreter.reject(s.mem, promise, error);
            Next::Return(Value::UNDEFINED)
        }
        0 => {
            s.catch_at(9);
            s.run(Machine::RunModule, [s.at(B)], NOW, 1)
        }
        1 => {
            s.catch_no_more();
            let given = [promise, s.at(B)];
            let list = List::default().extend(s.mem, given);
            let row = Row::of(s.mem, list);
            let own = Row::value(row);
            let done = ["import fulfilled", "import rejected"];
            let [fulfilled, rejected] = done.map(|name| s.interpreter.loose(s.mem, name, own));
            let reaction = [
                Value::int(crate::builtins::promise::Reaction::Then as i32),
                Value::UNDEFINED,
                fulfilled,
                rejected,
            ];
            s.interpreter.react(s.mem, s.frame[NOW], &reaction);
            Next::Return(Value::UNDEFINED)
        }
        _ => {
            let error = s.caught();
            s.interpreter.reject(s.mem, promise, error);
            Next::Return(Value::UNDEFINED)
        }
    }
}

/// What an `import()` waited for came to: a `Row` of its promise and the module, and the error or a hole.
pub fn settle_import(s: &mut Step<'_, '_>) -> Next {
    let of = *s.mem.get(s.row(A)).cells;
    let [promise, module] = [0, 1].map(|i| of.get(s.mem, i).expect("both of them"));
    if s.at(B) != Value::HOLE {
        let error = s.at(B);
        s.interpreter.reject(s.mem, promise, error);
        return Next::Return(Value::UNDEFINED);
    }
    let namespace = s.interpreter.namespace(s.mem, module_of(module));
    s.run_last(Machine::Settle, [promise, namespace, Value::FALSE])
}
