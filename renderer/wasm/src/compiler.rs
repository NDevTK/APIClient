//! WebAssembly §5.5 Modules: the sections of the binary format, each read and validated as it comes.

use crate::body::{
    Around, Body, Exceptions, MOST_FIXED, Scope, array_index, has_defaults, heap_type,
    struct_index, value_type,
};
use crate::defined::{Composite, Field, Storage, SubType, Types, WITHIN};
use crate::module::{Constant, Data, Element, Init, Items, Kind, Mode, Module};
use crate::reader::{Invalid, Reader, wrong};
use crate::types::{External, GlobalType, Heap, Limits, Signature, TableType, Type};
use renderer_base::Work;
use std::collections::HashMap;
use std::mem::take;
use std::sync::Arc;

/// What a step of a compiler comes to.
#[derive(Debug)]
pub enum Step {
    More,
    Done(Box<Module>),
    Wrong(Invalid),
}

/// The bytes of a module on the way to it: a machine that rests between two entries of a section and two instructions of a function.
pub struct Compiler {
    bytes: Arc<[u8]>,
    at: usize,
    stage: Stage,
    module: Module,
    /// The recursive group that is read: how many of its types are left, and those that were.
    group: Option<(u32, Vec<SubType>)>,
    /// The place of the last section among those that have an order, and what the data count section said.
    last: usize,
    data: Option<u32>,
    /// The functions of the module's own that have code already.
    compiled: usize,
    referred: Vec<bool>,
    exported: HashMap<String, (Kind, u32)>,
    body: Option<Box<Body>>,
    /// What the bodies so far have.
    exceptions: Option<Exceptions>,
}

#[derive(Clone, Copy, Debug)]
enum Stage {
    Head,
    /// The next section begins.
    Section,
    /// Inside the section of this number, which ends there, with so many entries left.
    Entries {
        id: u8,
        end: usize,
        left: u32,
    },
    Ended,
}

/// WebAssembly JavaScript Interface §8 "Implementation-defined Limits".
mod most {
    pub const MODULE: usize = 1 << 30;
    pub const TYPES: u32 = 1_000_000;
    pub const FUNCTIONS: u32 = 1_000_000;
    pub const IMPORTS: u32 = 1_000_000;
    pub const EXPORTS: u32 = 1_000_000;
    pub const GLOBALS: u32 = 1_000_000;
    pub const DATA: u32 = 100_000;
    pub const TAGS: u32 = 1_000_000;
    pub const ELEMENTS: u32 = 10_000_000;
    pub const TABLES: u32 = 100_000;
    pub const MEMORIES: u32 = 100_000;
    pub const TABLE: u64 = 10_000_000;
    pub const PAGES: u64 = 65_536;
    /// Of a memory with addresses of 64 bits.
    pub const WIDE_PAGES: u64 = 262_144;
    pub const BODY: usize = 7_654_321;
    pub const PARAMS: u32 = 1000;
    pub const RESULTS: u32 = 1000;
    pub const FIELDS: u32 = 10_000;
}

/// The sections that have an order, by their numbers.
const ORDER: [u8; 13] = [1, 2, 3, 4, 5, 13, 6, 7, 8, 9, 12, 10, 11];
const NAMES: [&str; 14] = [
    "Custom",
    "Type",
    "Import",
    "Function",
    "Table",
    "Memory",
    "Global",
    "Export",
    "Start",
    "Element",
    "Code",
    "Data",
    "DataCount",
    "Tag",
];

impl Compiler {
    pub fn new(bytes: Arc<[u8]>, defined: Arc<Types>) -> Compiler {
        Compiler {
            bytes,
            at: 0,
            stage: Stage::Head,
            module: Module {
                defined,
                ..Module::default()
            },
            group: None,
            last: 0,
            data: None,
            compiled: 0,
            referred: Vec::new(),
            exported: HashMap::new(),
            body: None,
            exceptions: None,
        }
    }

    pub fn step(&mut self, work: &mut Work) -> Step {
        while !work.is_done() {
            let at = self.at;
            if let Err(why) = self.next(work) {
                self.stage = Stage::Ended;
                return Step::Wrong(why);
            }
            if matches!(self.stage, Stage::Ended) {
                return Step::Done(Box::new(take(&mut self.module)));
            }
            work.charge((self.at - at) as u64 / 4 + 1);
        }
        Step::More
    }

    fn next(&mut self, work: &mut Work) -> Result<(), Invalid> {
        let bytes = self.bytes.clone();
        match self.stage {
            Stage::Ended => unreachable!("a compiler that ended is asked no more"),
            Stage::Head => self.head(&bytes),
            Stage::Section if self.at == bytes.len() => self.whole(),
            Stage::Section => self.section(&bytes),
            Stage::Entries { id, end, left } => {
                let imported = self.module.functions.len() - self.own_functions();
                if let Some(body) = &mut self.body {
                    let around = Around {
                        module: &self.module,
                        referred: &self.referred,
                        data: self.data,
                    };
                    let is_read = body.step(&bytes, &around, work);
                    if !is_read.map_err(|why| in_function(why, imported + self.compiled))? {
                        return Ok(());
                    }
                    let body = self.body.take().expect("just stepped");
                    self.exceptions = body.exceptions;
                    self.module.code.push(body.finish()?);
                    self.compiled += 1;
                    return Ok(());
                }
                if self.group.is_some() {
                    return self.sub_type(&mut Reader::new(&bytes, self.at, end));
                }
                if left == 0 {
                    return self.ends(id, end);
                }
                self.stage = Stage::Entries {
                    id,
                    end,
                    left: left - 1,
                };
                let mut reader = Reader::new(&bytes, self.at, end);
                self.entry(id, &mut reader)?;
                self.at = reader.at;
                Ok(())
            }
        }
    }

    fn own_functions(&self) -> usize {
        self.module.functions.len() - self.module.imported(Kind::Func)
    }

    fn head(&mut self, bytes: &[u8]) -> Result<(), Invalid> {
        if bytes.is_empty() {
            return wrong(0, "BufferSource argument is empty");
        }
        if bytes.len() > most::MODULE {
            return wrong(
                0,
                format!("buffer source exceeds maximum size of {}", most::MODULE),
            );
        }
        let spelled = |bytes: &[u8]| {
            let digits: Vec<String> = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
            digits.join(" ")
        };
        for (at, name, expected) in [(0, "magic word", *b"\0asm"), (4, "version", [1, 0, 0, 0])] {
            let Some(found) = bytes.get(at..at + 4) else {
                return wrong(at, "expected 4 bytes, fell off end");
            };
            if found != expected {
                let (expected, found) = (spelled(&expected), spelled(found));
                return wrong(at, format!("expected {name} {expected}, found {found}"));
            }
        }
        (self.at, self.stage) = (8, Stage::Section);
        Ok(())
    }

    /// §5.5.2 "Sections": the next one's number, its size and how many entries it has.
    fn section(&mut self, bytes: &[u8]) -> Result<(), Invalid> {
        let at = self.at;
        let mut reader = Reader::new(bytes, at, bytes.len());
        let id = reader.byte("section kind")?;
        let size = reader.number("section length")? as usize;
        if bytes.len() - reader.at < size {
            let left = bytes.len() - reader.at;
            let name = NAMES.get(usize::from(id)).unwrap_or(&"Unknown");
            return wrong(
                at,
                format!(
                    "section (code {id}, \"{name}\") extends past end of the module (length {size}, remaining bytes {left})"
                ),
            );
        }
        let end = reader.at + size;
        reader.end = end;
        if id == 0 {
            let name = reader.name("section name")?;
            self.module.custom.push((name, reader.at..end));
            self.at = end;
            return Ok(());
        }
        let Some(place) = ORDER.iter().position(|of| *of == id) else {
            return wrong(at, format!("unknown section code #0x{id:02x}"));
        };
        if place < self.last {
            let name = NAMES[id as usize];
            return wrong(reader.at, format!("unexpected section <{name}>"));
        }
        self.last = place + 1;
        let left = match id {
            1 => reader.count("types count", most::TYPES)?,
            2 => reader.count("imports count", most::IMPORTS)?,
            3 => reader.count("functions count", most::FUNCTIONS)?,
            4 => reader.count("table count", most::TABLES)?,
            5 => reader.count("memory count", most::MEMORIES)?,
            6 => reader.count("globals count", most::GLOBALS)?,
            7 => reader.count("exports count", most::EXPORTS)?,
            8 => 1,
            9 => reader.count("segment count", most::ELEMENTS)?,
            10 => {
                let count = reader.number("functions count")? as usize;
                let expected = self.own_functions();
                if count != expected {
                    return wrong(
                        reader.at,
                        format!("function body count {count} mismatch ({expected} expected)"),
                    );
                }
                count as u32
            }
            13 => reader.count("tag count", most::TAGS)?,
            11 => {
                let count = reader.count("data segments count", most::DATA)?;
                if self.data.is_some_and(|said| said != count) {
                    let said = self.data.expect("just seen");
                    return wrong(
                        reader.at,
                        format!(
                            "number of data segments ({count}) does not match declared ({said})"
                        ),
                    );
                }
                count
            }
            _ => {
                self.data = Some(reader.count("data segments count", most::DATA)?);
                0
            }
        };
        if id == 10 || id == 9 {
            self.referred.resize(self.module.functions.len(), false);
        }
        self.at = reader.at;
        self.stage = Stage::Entries { id, end, left };
        Ok(())
    }

    fn ends(&mut self, id: u8, end: usize) -> Result<(), Invalid> {
        if self.at != end {
            let name = NAMES[id as usize];
            return wrong(
                self.at,
                format!("section was shorter than expected size ({name})"),
            );
        }
        self.stage = Stage::Section;
        Ok(())
    }

    /// The module's bytes are all read.
    fn whole(&mut self) -> Result<(), Invalid> {
        let expected = self.own_functions();
        if self.compiled != expected {
            return wrong(
                self.at,
                format!("function count is {expected}, but code section is absent"),
            );
        }
        if self
            .data
            .is_some_and(|said| said as usize != self.module.data.len())
        {
            return wrong(
                self.at,
                "data segments count does not match the data section",
            );
        }
        self.stage = Stage::Ended;
        Ok(())
    }

    fn entry(&mut self, id: u8, reader: &mut Reader<'_>) -> Result<(), Invalid> {
        let at = reader.at;
        match id {
            1 => {
                // A type that stands alone is a group of itself.
                let mut count = 1;
                if reader.bytes.get(at).filter(|_| at < reader.end) == Some(&0x4E) {
                    reader.byte("type kind")?;
                    count = reader.count("recursive group size", most::TYPES)?;
                }
                if self.module.types.len() + count as usize > most::TYPES as usize {
                    return wrong(
                        at,
                        format!("type count exceeds the limit ({})", most::TYPES),
                    );
                }
                self.group = Some((count, Vec::new()));
                if count == 0 {
                    self.group = None;
                }
            }
            2 => self.import(reader)?,
            3 => {
                let index = self.signature(reader)?;
                self.module.functions.push(index);
            }
            4 => {
                let (mut of, mut has_init) = (reader.at, false);
                if reader.bytes.get(of..of + 2) == Some(&[0x40, 0x00]) && of + 2 <= reader.end {
                    (reader.at, has_init) = (of + 2, true);
                    of = reader.at;
                }
                debug_assert!(of == reader.at, "the type stands there");
                let kind = table_type(reader, self.module.scope())?;
                let init = has_init.then(|| self.init(reader, kind.of)).transpose()?;
                if init.is_none() && !kind.of.has_default() {
                    let name = self.module.name(kind.of);
                    return wrong(
                        at,
                        format!("table of non-defaultable type {name} needs initial value"),
                    );
                }
                self.module.tables.push((kind, init));
            }
            5 => {
                let limits = memory_type(reader)?;
                self.module.memories.push(limits);
            }
            6 => {
                let kind = global_type(reader, self.module.scope())?;
                let init = self.init(reader, kind.of)?;
                self.module.globals.push(kind);
                self.module.inits.push(init);
            }
            7 => self.export(reader)?,
            13 => {
                let index = self.tag(reader)?;
                self.module.tags.push(index);
            }
            8 => {
                let index = reader.number("start index")?;
                let Some(_) = self.module.functions.get(index as usize) else {
                    return wrong(at, format!("function index {index} out of bounds"));
                };
                let kind = self.module.signature(index);
                if !kind.params.is_empty() || !kind.results.is_empty() {
                    return wrong(
                        at,
                        "invalid start function: non-zero parameter or return count",
                    );
                }
                self.module.start = Some(index);
            }
            9 => self.element(reader)?,
            10 => {
                let size = reader.number("body size")? as usize;
                if size > most::BODY {
                    return wrong(
                        at,
                        format!("size {size} > maximum function size {}", most::BODY),
                    );
                }
                let begins = reader.at;
                reader.take(size)?;
                let index = self.module.imported(Kind::Func) + self.compiled;
                let kind = self.module.signature(index as u32);
                let code = (begins, reader.at);
                let body = Body::new(reader.bytes, code, (kind, &self.module), self.exceptions);
                self.body = Some(Box::new(body.map_err(|why| in_function(why, index))?));
            }
            11 => self.datum(reader)?,
            _ => unreachable!("the data count section has no entries"),
        }
        Ok(())
    }

    /// §5.3.8 "Recursive Types", the next of the group.
    fn sub_type(&mut self, reader: &mut Reader<'_>) -> Result<(), Invalid> {
        let (left, mut group) = self.group.take().expect("one is read");
        let (first, place) = (self.module.types.len(), group.len());
        let scope = Scope {
            numbers: &self.module.types,
            group: left + place as u32,
        };
        let begins = reader.at;
        let mut form = reader.byte("type kind")?;
        let (is_final, mut above) = (form != 0x50, None);
        if form == 0x50 || form == 0x4F {
            let count = reader.count("supertype count", 1)?;
            if count == 1 {
                let index = reader.number("supertype")?;
                if index as usize >= first + place {
                    let own = first + place;
                    let why = format!("type {own}: invalid supertype {index}");
                    return wrong(reader.at, why);
                }
                above = Some(index);
            }
            form = reader.byte("type kind")?;
        }
        let kind = match form {
            0x60 => {
                let mut row = |what, most| -> Result<Arc<[Type]>, Invalid> {
                    let count = reader.count(what, most)?;
                    (0..count).map(|_| value_type(reader, scope)).collect()
                };
                let params = row("param count", most::PARAMS)?;
                let results = row("return count", most::RESULTS)?;
                Composite::Func(Signature { params, results })
            }
            0x5F => {
                let count = reader.count("field count", most::FIELDS)?;
                let fields = (0..count).map(|_| field(reader, scope));
                Composite::Struct(fields.collect::<Result<_, _>>()?)
            }
            0x5E => Composite::Array(field(reader, scope)?),
            _ => {
                let why = format!("unknown type form: {form}, expected 0x60, 0x5f, or 0x5e");
                return wrong(begins, why);
            }
        };
        group.push(SubType {
            is_final,
            above: above.map(|index| scope.number(index).expect("looked at above")),
            kind,
        });
        self.at = reader.at;
        if left > 1 {
            self.group = Some((left - 1, group));
            return Ok(());
        }
        let count = group.len();
        let above: Vec<Option<u32>> = group.iter().map(|of| of.above).collect();
        let number = self.module.defined.group(group);
        self.module.types.extend(number..number + count as u32);
        for (i, above) in above.into_iter().enumerate() {
            let Some(above) = above else { continue };
            let over = match above.checked_sub(WITHIN) {
                Some(place) => first + place as usize,
                None => {
                    let mut all = self.module.types.iter();
                    all.position(|of| *of == above).expect("a type of this one")
                }
            };
            let is = self
                .module
                .defined
                .is_valid(number + i as u32, (first + i, over));
            is.or_else(|why| wrong(reader.at, why))?;
        }
        Ok(())
    }

    /// Of the constant instructions those that make structures, arrays and small integers.
    fn aggregate(
        &self,
        reader: &mut Reader<'_>,
        stack: &mut Vec<Type>,
    ) -> Result<(Type, Constant), Invalid> {
        let at = reader.at - 1;
        let (module, types) = (&self.module, &self.module.defined);
        let mut takes = |wants: &[Type]| {
            let is = |want: &Type| stack.pop().is_some_and(|found| module.is(found, *want));
            match wants.iter().rev().all(is) {
                true => Ok(()),
                false => wrong(at, "type error in constant expression"),
            }
        };
        let of = |number| Type::Ref(Heap::Of(number), false);
        let any = Type::Ref(Heap::Any, true);
        Ok(match reader.number("prefixed opcode index")? {
            0 => {
                let (_, number) = struct_index(reader, module)?;
                let fields = types.fields(number).map(|(field, _)| field.of.unpacked());
                takes(&fields.collect::<Vec<_>>())?;
                (of(number), Constant::Struct(number))
            }
            1 => {
                let (index, number) = struct_index(reader, module)?;
                has_defaults(at, module, (index, number))?;
                (of(number), Constant::StructOfDefaults(number))
            }
            6 => {
                let (_, number) = array_index(reader, module)?;
                takes(&[types.element(number).of.unpacked(), Type::I32])?;
                (of(number), Constant::Array(number))
            }
            7 => {
                let (index, number) = array_index(reader, module)?;
                has_defaults(at, module, (index, number))?;
                takes(&[Type::I32])?;
                (of(number), Constant::ArrayOfDefaults(number))
            }
            8 => {
                let (_, number) = array_index(reader, module)?;
                let count = reader.count("array.new_fixed length", MOST_FIXED)?;
                takes(&vec![types.element(number).of.unpacked(); count as usize])?;
                (of(number), Constant::ArrayOf(number, count))
            }
            28 => {
                takes(&[Type::I32])?;
                (Type::Ref(Heap::I31, false), Constant::Small)
            }
            back @ (26 | 27) => {
                let found = stack.pop();
                let (from, into) = match back {
                    26 => (Type::EXTERN, Heap::Any),
                    _ => (any, Heap::Extern),
                };
                let Some(Type::Ref(_, null)) = found.filter(|found| module.is(*found, from)) else {
                    return wrong(at, "type error in constant expression");
                };
                (Type::Ref(into, null), Constant::Internal)
            }
            other => {
                let why = format!("opcode 0xfb{other:02x} is not allowed in constant expressions");
                return wrong(at, why);
            }
        })
    }

    fn signature(&self, reader: &mut Reader<'_>) -> Result<u32, Invalid> {
        let at = reader.at;
        let index = reader.number("signature index")?;
        match self.module.defines(index) {
            Some((_, Composite::Func(_))) => Ok(index),
            _ => {
                let count = self.module.types.len();
                wrong(at, format!("no signature at index {index} ({count} types)"))
            }
        }
    }

    /// §5.5.16 "Tag Section": an exception's attribute and the type of its values.
    fn tag(&self, reader: &mut Reader<'_>) -> Result<u32, Invalid> {
        let at = reader.at;
        let attribute = reader.byte("tag attribute")?;
        if attribute != 0 {
            return wrong(at, format!("exception attribute {attribute} not supported"));
        }
        let at = reader.at;
        let index = self.signature(reader)?;
        let number = self.module.types[index as usize];
        if !self.module.defined.signature(number).results.is_empty() {
            return wrong(at, format!("tag signature {index} has non-void return"));
        }
        Ok(index)
    }

    fn import(&mut self, reader: &mut Reader<'_>) -> Result<(), Invalid> {
        self.module.import_places.push(reader.at as u32);
        let from = reader.name("module name")?;
        let name = reader.name("field name")?;
        let at = reader.at;
        let of = match reader.byte("kind")? {
            0 => {
                let index = self.signature(reader)?;
                self.module.functions.push(index);
                External::Func(index)
            }
            1 => {
                let kind = table_type(reader, self.module.scope())?;
                self.module.tables.push((kind, None));
                External::Table(kind)
            }
            2 => {
                let limits = memory_type(reader)?;
                self.module.memories.push(limits);
                External::Memory(limits)
            }
            3 => {
                let kind = global_type(reader, self.module.scope())?;
                self.module.globals.push(kind);
                External::Global(kind)
            }
            4 => {
                let index = self.tag(reader)?;
                self.module.tags.push(index);
                External::Tag(index)
            }
            code => return wrong(at, format!("unknown import desc code 0x{code:02x}")),
        };
        self.module.imports.push((from, name, of));
        Ok(())
    }

    fn export(&mut self, reader: &mut Reader<'_>) -> Result<(), Invalid> {
        let begins = reader.at;
        let name = reader.name("field name")?;
        let at = reader.at;
        let code = reader.byte("kind")?;
        let index = reader.number("item index")?;
        let module = &self.module;
        let (kind, count) = match code {
            0 => (Kind::Func, module.functions.len()),
            1 => (Kind::Table, module.tables.len()),
            2 => (Kind::Memory, module.memories.len()),
            3 => (Kind::Global, module.globals.len()),
            4 => (Kind::Tag, module.tags.len()),
            _ => return wrong(at, format!("invalid export kind 0x{code:02x}")),
        };
        if index as usize >= count {
            return wrong(
                at + 1,
                format!(
                    "{} index {index} out of bounds ({count} entries)",
                    kind.name()
                ),
            );
        }
        if kind == Kind::Func {
            self.refers(index);
        }
        if let Some((other, at)) = self.exported.insert(name.clone(), (kind, index)) {
            // V8 names the place behind the length of the name.
            let digits = (name.len().max(1).ilog2() / 7 + 1) as usize;
            let (other, kind) = (other.name(), kind.name());
            let why = format!("Duplicate export name '{name}' for {other} {at} and {kind} {index}");
            return wrong(begins + digits, why);
        }
        self.module.exports.push((name, kind, index));
        Ok(())
    }

    fn refers(&mut self, function: u32) {
        let place = function as usize;
        if self.referred.len() <= place {
            self.referred.resize(place + 1, false);
        }
        self.referred[place] = true;
    }

    fn function(&mut self, reader: &mut Reader<'_>) -> Result<u32, Invalid> {
        let at = reader.at;
        let index = reader.number("function index")?;
        if index as usize >= self.module.functions.len() {
            return wrong(at, format!("function index {index} out of bounds"));
        }
        self.refers(index);
        Ok(index)
    }

    /// §5.5.12 "Element Section", whose first number has a bit for passive or declarative, one for a table that is named and one for
    /// expressions.
    fn element(&mut self, reader: &mut Reader<'_>) -> Result<(), Invalid> {
        let at = reader.at;
        let form = reader.number("flag")?;
        if form > 7 {
            return wrong(at, format!("illegal flag value {form}"));
        }
        let [is_passive, names, has_inits] = [1, 2, 4].map(|bit| form & bit != 0);
        let mut into = None;
        let mode = match (is_passive, names) {
            (true, false) => Mode::Passive,
            (true, true) => Mode::Declarative,
            (false, _) => {
                let at = reader.at;
                let table = if names {
                    reader.number("table index")?
                } else {
                    0
                };
                let Some((kind, _)) = self.module.tables.get(table as usize) else {
                    return wrong(at, format!("out of bounds table index {table}"));
                };
                into = Some(kind.of);
                let address = kind.limits.address();
                Mode::Active(table, self.init(reader, address)?)
            }
        };
        let says = is_passive || names;
        let of = match (says, has_inits) {
            (false, false) => Type::Ref(Heap::Func, false),
            (false, true) => Type::FUNC,
            (true, true) => value_type(reader, self.module.scope())?,
            (true, false) => {
                let at = reader.at;
                match reader.byte("element kind")? {
                    0 => Type::Ref(Heap::Func, false),
                    code => {
                        return wrong(at, format!("illegal element kind 0x{code:x}. Must be 0x00"));
                    }
                }
            }
        };
        if !of.is_reference() || into.is_some_and(|into| !self.module.is(of, into)) {
            return wrong(at, "Element segment of a type that its table does not have");
        }
        let count = reader.count("number of elements", most::TABLE as u32)?;
        let items = if has_inits {
            let inits = (0..count).map(|_| self.init(reader, of));
            Items::Inits(inits.collect::<Result<_, _>>()?)
        } else {
            let functions = (0..count).map(|_| self.function(reader));
            Items::Functions(functions.collect::<Result<_, _>>()?)
        };
        self.module.elements.push(Element { of, mode, items });
        Ok(())
    }

    /// §5.5.14 "Data Section".
    fn datum(&mut self, reader: &mut Reader<'_>) -> Result<(), Invalid> {
        let at = reader.at;
        let form = reader.number("flag")?;
        let mode = match form {
            1 => Mode::Passive,
            0 | 2 => {
                let memory = if form == 2 {
                    reader.number("memory index")?
                } else {
                    0
                };
                if memory as usize >= self.module.memories.len() {
                    let count = self.module.memories.len();
                    return wrong(
                        at,
                        format!(
                            "invalid memory index {memory} for data section (having {count} memor{})",
                            if count == 1 { "y" } else { "ies" }
                        ),
                    );
                }
                let address = self.module.memories[memory as usize].address();
                Mode::Active(memory, self.init(reader, address)?)
            }
            _ => return wrong(at, format!("illegal flag value {form}")),
        };
        let size = reader.number("source size")? as usize;
        let begins = reader.at;
        reader.take(size)?;
        self.module.data.push(Data {
            mode,
            bytes: begins..reader.at,
        });
        Ok(())
    }

    /// §3.4.13 "Expressions", a constant one that gives a value of the type.
    fn init(&mut self, reader: &mut Reader<'_>, expected: Type) -> Result<Init, Invalid> {
        let (mut all, mut stack) = (Vec::new(), Vec::new());
        let begins = reader.at;
        loop {
            let at = reader.at;
            let byte = reader.byte("opcode")?;
            let (of, constant) = match byte {
                0x0B => break,
                0x41 => (Type::I32, Constant::Number((reader.i32()? as u32).into())),
                0x42 => (Type::I64, Constant::Number(reader.i64()? as u64)),
                0x43 => (Type::F32, Constant::Number(reader.f32()?.into())),
                0x44 => (Type::F64, Constant::Number(reader.f64()?)),
                0xFD if reader.number("prefixed opcode index")? == 12 => {
                    (Type::V128, Constant::Vector(reader.f64()?, reader.f64()?))
                }
                0x23 => {
                    let index = reader.number("global index")?;
                    let Some(global) = self.module.globals.get(index as usize) else {
                        return wrong(at, format!("Invalid global index: {index}"));
                    };
                    if global.is_mutable {
                        return wrong(at, "mutable globals cannot be used in constant expressions");
                    }
                    (global.of, Constant::Global(index))
                }
                0xD0 => {
                    let heap = heap_type(reader, self.module.scope())?;
                    (Type::Ref(heap, true), Constant::Null)
                }
                0xD2 => {
                    let index = self.function(reader)?;
                    let of = Type::Ref(Heap::Of(self.module.type_of(index)), false);
                    (of, Constant::Function(index))
                }
                0xFB => self.aggregate(reader, &mut stack)?,
                0x6A | 0x6B | 0x6C | 0x7C | 0x7D | 0x7E => {
                    let of = if byte < 0x70 { Type::I32 } else { Type::I64 };
                    let operands = [stack.pop(), stack.pop()];
                    if operands != [Some(of); 2] {
                        return wrong(at, "type error in constant expression");
                    }
                    let constant = match byte {
                        0x6A => Constant::Add32,
                        0x6B => Constant::Sub32,
                        0x6C => Constant::Mul32,
                        0x7C => Constant::Add64,
                        0x7D => Constant::Sub64,
                        _ => Constant::Mul64,
                    };
                    (of, constant)
                }
                _ => {
                    return wrong(
                        at,
                        format!("opcode 0x{byte:x} is not allowed in constant expressions"),
                    );
                }
            };
            stack.push(of);
            all.push(constant);
        }
        match stack[..] {
            [found] if self.module.is(found, expected) => Ok(all.into()),
            [found] => wrong(
                begins,
                format!(
                    "type error in constant expression[0] (expected {}, got {})",
                    self.module.name(expected),
                    self.module.name(found)
                ),
            ),
            _ => {
                let count = stack.len();
                wrong(
                    begins,
                    format!(
                        "expected 1 elements on the stack for constant expression, found {count}"
                    ),
                )
            }
        }
    }
}

/// What is wrong in the body of a function, as V8 says it.
fn in_function(why: Invalid, index: usize) -> Invalid {
    Invalid {
        at: why.at,
        why: format!("Compiling function #{index} failed: {}", why.why),
    }
}

/// §5.3.9 Limits, with the flag of the threads proposal for a memory. `most`: the greatest that may be stated, by whether it is wide.
fn limits(reader: &mut Reader<'_>, what: &str, most: [u64; 2]) -> Result<Limits, Invalid> {
    let at = reader.at;
    let form = reader.byte("limits flags")?;
    let unit = match (what, form) {
        ("memory", 2 | 6) => return wrong(at, "shared memory must have a maximum defined"),
        ("memory", _) => "pages",
        (_, 2 | 3 | 6 | 7) => return wrong(at, "invalid table limits flags"),
        _ => "elements",
    };
    if form > 7 {
        return wrong(at, format!("invalid {what} limits flags 0x{form:x}"));
    }
    let is_wide = form & 4 != 0;
    let most = most[usize::from(is_wide)];
    let size = |reader: &mut Reader<'_>, what: &str| match is_wide {
        true => reader.long(what),
        false => reader.number(what).map(u64::from),
    };
    let at = reader.at;
    let least = size(reader, "initial size")?;
    if least > most {
        return wrong(
            at,
            format!(
                "initial {what} size ({least} {unit}) is larger than implementation limit ({most} {unit})"
            ),
        );
    }
    let at = reader.at;
    let stated = (form & 1 != 0).then(|| size(reader, "maximum size"));
    let stated = stated.transpose()?;
    if let Some(stated) = stated.filter(|stated| what == "memory" && *stated > most) {
        return wrong(
            at,
            format!(
                "maximum memory size ({stated} pages) is larger than implementation limit ({most} pages)"
            ),
        );
    }
    if let Some(stated) = stated.filter(|stated| *stated < least) {
        return wrong(
            at,
            format!("maximum {what} size ({stated} {unit}) is less than initial ({least} {unit})"),
        );
    }
    Ok(Limits {
        least,
        most: stated,
        is_wide,
        is_shared: form & 2 != 0,
    })
}

fn table_type(reader: &mut Reader<'_>, scope: Scope<'_>) -> Result<TableType, Invalid> {
    let at = reader.at;
    let of = value_type(reader, scope)?;
    if !of.is_reference() {
        return wrong(at, "Only reference types can be used as table types");
    }
    let limits = limits(reader, "table", [most::TABLE; 2])?;
    Ok(TableType { of, limits })
}

fn memory_type(reader: &mut Reader<'_>) -> Result<Limits, Invalid> {
    limits(reader, "memory", [most::PAGES, most::WIDE_PAGES])
}

/// §5.3.6 "Composite Types", a field of a structure or an array.
fn field(reader: &mut Reader<'_>, scope: Scope<'_>) -> Result<Field, Invalid> {
    let packed = match reader.bytes.get(reader.at).filter(|_| !reader.is_at_end()) {
        Some(0x78) => Some(Storage::I8),
        Some(0x77) => Some(Storage::I16),
        _ => None,
    };
    let of = match packed {
        Some(of) => {
            reader.byte("value type")?;
            of
        }
        None => Storage::Value(value_type(reader, scope)?),
    };
    Ok(Field {
        of,
        is_mutable: mutability(reader)?,
    })
}

fn mutability(reader: &mut Reader<'_>) -> Result<bool, Invalid> {
    let at = reader.at;
    match reader.byte("mutability")? {
        form @ (0 | 1) => Ok(form == 1),
        form => wrong(at, format!("invalid mutability bit bitmap: {form}")),
    }
}

fn global_type(reader: &mut Reader<'_>, scope: Scope<'_>) -> Result<GlobalType, Invalid> {
    let of = value_type(reader, scope)?;
    Ok(GlobalType {
        of,
        is_mutable: mutability(reader)?,
    })
}
