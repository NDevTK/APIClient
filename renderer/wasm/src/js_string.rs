//! WebAssembly JavaScript Interface §5.7 "Builtins": the functions of `wasm:js-string` that a module may import without anybody giving them,
//! and texts that it names as constants.

use crate::defined::{Composite, Field, Storage, SubType};
use crate::reader::Invalid;
use crate::{External, GlobalType, Heap, Module, Signature, Type, Types};

/// The set's name, which stands behind `wasm:` in a module.
pub const SET: &str = "js-string";
const MODULE: &str = "wasm:js-string";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Builtin {
    Cast,
    Test,
    FromCharCodeArray,
    IntoCharCodeArray,
    FromCharCode,
    FromCodePoint,
    CharCodeAt,
    CodePointAt,
    Length,
    Concat,
    Substring,
    Equals,
    Compare,
}

/// Each with the types of its parameters and its result: a text or anything, a text for sure, an integer, an array of units.
const ALL: [(Builtin, &str, &str, char); 13] = [
    (Builtin::Cast, "cast", "e", 't'),
    (Builtin::Test, "test", "e", 'i'),
    (Builtin::FromCharCodeArray, "fromCharCodeArray", "aii", 't'),
    (Builtin::IntoCharCodeArray, "intoCharCodeArray", "eai", 'i'),
    (Builtin::FromCharCode, "fromCharCode", "i", 't'),
    (Builtin::FromCodePoint, "fromCodePoint", "i", 't'),
    (Builtin::CharCodeAt, "charCodeAt", "ei", 'i'),
    (Builtin::CodePointAt, "codePointAt", "ei", 'i'),
    (Builtin::Length, "length", "e", 'i'),
    (Builtin::Concat, "concat", "ee", 't'),
    (Builtin::Substring, "substring", "eii", 't'),
    (Builtin::Equals, "equals", "ee", 'i'),
    (Builtin::Compare, "compare", "ee", 'i'),
];

/// What the options of a module say of its imports.
#[derive(Clone, Debug, Default)]
pub struct Options {
    /// The functions are builtins.
    pub builtins: bool,
    /// The module whose imports are the texts of their names.
    pub constants: Option<String>,
}

/// What an import is that the engine gives.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Given {
    Builtin(Builtin),
    /// The text of its name.
    Constant,
}

impl Builtin {
    pub fn of(number: u16) -> Builtin {
        ALL[usize::from(number)].0
    }

    /// The number of its type in the store.
    fn signature(self, types: &Types) -> u32 {
        let units = types.group(vec![SubType {
            is_final: true,
            above: None,
            kind: Composite::Array(Field {
                of: Storage::I16,
                is_mutable: true,
            }),
        }]);
        let of = |code| match code {
            'e' => Type::EXTERN,
            't' => Type::Ref(Heap::Extern, false),
            'a' => Type::Ref(Heap::Of(units), true),
            _ => Type::I32,
        };
        let (.., params, result) = ALL[self as usize];
        types.of_signature(&Signature {
            params: params.chars().map(of).collect(),
            results: [of(result)].into(),
        })
    }
}

impl Module {
    /// §5.1 "validate builtins and imported string constants for a module": of each import what the engine gives for it, if it does.
    pub fn given(&self, options: &Options) -> Result<Vec<Option<Given>>, Invalid> {
        let imports = self.imports.iter().enumerate();
        let given = imports.map(|(i, (from, name, of))| {
            let wrong = |why| Invalid {
                at: self.import_places[i] as usize,
                why,
                is_given: true,
            };
            if options.constants.as_ref() == Some(from) {
                let is = |of: &GlobalType| !of.is_mutable && of.of.is(Type::EXTERN, &self.defined);
                return match of {
                    External::Global(of) if is(of) => Ok(Some(Given::Constant)),
                    _ => Err(wrong(format!(
                        "String constant import #{i} \"{name}\" must be an immutable global subtyping externref"
                    ))),
                };
            }
            let (true, External::Func(index)) = (options.builtins && from == MODULE, of) else {
                return Ok(None);
            };
            let Some((builtin, ..)) = ALL.iter().find(|(_, of, ..)| of == name) else {
                return Ok(None);
            };
            if self.types[*index as usize] != builtin.signature(&self.defined) {
                return Err(wrong(format!(
                    "Imported builtin function \"{from}\" \"{name}\" has incorrect signature"
                )));
            }
            Ok(Some(Given::Builtin(*builtin)))
        });
        given.collect()
    }
}
