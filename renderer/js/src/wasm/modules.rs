//! The modules of WebAssembly as contents: found by their bytes, and each compiled once.

use crate::store::{Name, Store};
use renderer_base::{Shelf, Text, Work};
use renderer_wasm::{Compiler, Invalid, Kind, Module, Signature, Step};
use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};

/// What a compiler came to.
pub struct Made {
    pub module: Result<Compiled, Invalid>,
    /// What it took, which each path is charged that asks for the module, whoever made it.
    pub work: u64,
}

pub struct Compiled {
    pub module: Module,
    /// The number in the store of each of its types: two of them are one where their signatures are.
    pub signatures: Box<[u32]>,
    /// How many of its functions are imported.
    pub imported: u32,
    /// Whether any of its functions catches exceptions.
    pub catches: bool,
}

struct Entry {
    bytes: Name,
    /// Until it is made.
    compiler: Mutex<Option<(Compiler, u64)>>,
    made: OnceLock<Made>,
}

#[derive(Default)]
pub struct Modules {
    all: Shelf<Entry>,
    index: Mutex<HashMap<Name, u32>>,
    signatures: Mutex<HashMap<Signature, u32>>,
    by_number: Shelf<Signature>,
}

fn held<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Modules {
    /// The number of a signature.
    pub fn signature(&self, of: &Signature) -> u32 {
        let mut all = held(&self.signatures);
        let next = u32::try_from(all.len()).expect("2^32 signatures");
        *all.entry(of.clone()).or_insert_with(|| {
            self.by_number.put(next, of.clone());
            next
        })
    }

    pub fn signature_of(&self, number: u32) -> &Signature {
        self.by_number.get(number)
    }
}

impl Store {
    /// The number of the module that these bytes are, which are a text of them.
    pub fn module_of(&self, bytes: Name) -> u32 {
        let mut index = held(&self.wasm.index);
        let next = u32::try_from(index.len()).expect("2^32 modules");
        *index.entry(bytes).or_insert_with(|| {
            let entry = Entry {
                bytes,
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
            (Compiler::new(bytes.clone()), 0)
        });
        let mut work = Work::new(units);
        let step = compiler.step(&mut work);
        *charged += work.charged();
        let module = match step {
            Step::More => return false,
            Step::Done(module) => {
                let signatures = module.types.iter().map(|of| self.wasm.signature(of));
                Ok(Compiled {
                    catches: module.code.iter().any(|code| !code.handlers.is_empty()),
                    signatures: signatures.collect(),
                    imported: module.imported(Kind::Func) as u32,
                    module: *module,
                })
            }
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
