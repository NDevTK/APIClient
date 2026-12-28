//! The modules of WebAssembly as contents: found by their bytes, and each compiled once.

use crate::store::{Name, Store};
use renderer_base::{Shelf, Text, Work};
use renderer_wasm::{Compiler, Given, Invalid, Kind, Module, Options, Step, Types};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

/// What a compiler came to.
pub struct Made {
    pub module: Result<Compiled, Invalid>,
    /// What it took, which each path is charged that asks for the module, whoever made it.
    pub work: u64,
}

pub struct Compiled {
    pub module: Module,
    /// How many of its functions are imported.
    pub imported: u32,
    /// Whether any of its functions catches exceptions.
    pub catches: bool,
    /// Of each import what the engine gives, by the module's options.
    pub given: Vec<Option<Given>>,
}

struct Entry {
    bytes: Name,
    options: Options,
    /// Until it is made.
    compiler: Mutex<Option<(Compiler, u64)>>,
    made: OnceLock<Made>,
}

#[derive(Default)]
pub struct Modules {
    all: Shelf<Entry>,
    index: Mutex<HashMap<(Name, Name), u32>>,
    pub types: Arc<Types>,
}

/// The options as a name, by which a module is found: whether it has builtins, and behind that and a sign the module of its constants.
pub fn options_named(builtins: bool, constants: Option<&str>) -> String {
    let builtins = if builtins { "b" } else { "-" };
    constants.map_or(builtins.to_owned(), |from| format!("{builtins}:{from}"))
}

fn options_of(name: &str) -> Options {
    Options {
        builtins: name.starts_with('b'),
        constants: name.split_once(':').map(|(_, from)| from.to_owned()),
    }
}

fn held<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Store {
    /// The number of the module that these bytes are, which are a text of them, compiled with such options.
    pub fn module_of(&self, bytes: Name, options: Name) -> u32 {
        let mut index = held(&self.wasm.index);
        let next = u32::try_from(index.len()).expect("2^32 modules");
        *index.entry((bytes, options)).or_insert_with(|| {
            let entry = Entry {
                bytes,
                options: options_of(&self.text(options).to_string()),
                compiler: Mutex::default(),
                made: OnceLock::new(),
            };
            self.wasm.all.put(next, entry);
            next
        })
    }

    /// The bytes of a module.
    pub fn module_bytes(&self, id: u32) -> &[u8] {
        match self.text(self.wasm.all.get(id).bytes) {
            Text::Latin1(bytes) => bytes,
            Text::Units(_) => unreachable!("a module's bytes are bytes"),
        }
    }

    /// The module, once it is made.
    pub fn module(&self, id: u32) -> Option<&Made> {
        self.wasm.all.get(id).made.get()
    }

    /// The module of an instance, which is valid.
    pub fn compiled(&self, id: u32) -> &Compiled {
        let made = self.module(id).and_then(|made| made.module.as_ref().ok());
        made.expect("an instance is of a module that was made")
    }

    /// Goes on with its making for so much work, which no path is charged for. Whether it is made.
    pub(super) fn compiles(&self, id: u32, units: u32) -> bool {
        let entry = self.wasm.all.get(id);
        let mut compiler = held(&entry.compiler);
        if entry.made.get().is_some() {
            return true;
        }
        let (compiler, charged) = compiler.get_or_insert_with(|| {
            let Text::Latin1(bytes) = self.text(entry.bytes) else {
                unreachable!("a module's bytes are bytes")
            };
            (Compiler::new(bytes.clone(), self.wasm.types.clone()), 0)
        });
        let mut work = Work::new(units);
        let step = compiler.step(&mut work);
        *charged += work.charged();
        let module = match step {
            Step::More => return false,
            Step::Done(module) => module.given(&entry.options).map(|given| Compiled {
                catches: module.code.iter().any(|code| !code.handlers.is_empty()),
                imported: module.imported(Kind::Func) as u32,
                module: *module,
                given,
            }),
            Step::Wrong(why) => Err(why),
        };
        let made = Made {
            module,
            work: *charged,
        };
        assert!(
            entry.made.set(made).is_ok(),
            "who makes it holds the compiler"
        );
        true
    }
}
