//! Streams §7 Queuing strategies.

use crate::given::Given;
use crate::member::{Built, NEW, does, web};
use crate::platform;
use renderer_dom::node::{constructor_home, prototype_home};
use renderer_heap::{Cells, List, Mem, Value};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Native, Role, Run, Stop, Tables};
use renderer_js::convert::Unary;
use renderer_js::machine::{A, B, C, D, Next, OWN, Step};
use renderer_js::object::{ObjectValue, Row};
use renderer_js::operate;
use renderer_js::realm::Realm;

/// What a constructor of a stream reads of its arguments, in the order of Chrome 159, which converts them itself: §4.2.4, §5.2.4 and
/// §6.2.4 with §7.4 ExtractHighWaterMark and ExtractSizeAlgorithm.
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum Of {
    Readable = 0,
    Writable,
    Transform,
}

/// The parts of what `settings` gives, a `Row`: holes for what is not there.
pub const START: u32 = 0;
/// Those that the names below say, in their order.
pub const FIRST: u32 = 1;
/// The high water mark and the size of each strategy, by turns.
pub const STRATEGIES: u32 = 4;
/// True for a stream of bytes, and its `autoAllocateChunkSize`.
pub const BYTES: u32 = 8;
pub const CHUNK: u32 = 9;
const CELLS: u32 = 10;

/// What is read of an object: whose it is, its name, and the cell it goes to. A strategy comes first, since it is an argument.
enum Reads {
    Size(u32),
    Most(u32),
    /// What only a stream of bytes may have.
    Kind(&'static str),
    Algorithm(&'static str, u32),
}

const READABLE: &[Reads] = &[
    Reads::Size(0),
    Reads::Most(0),
    Reads::Kind("type"),
    Reads::Algorithm("pull", FIRST),
    Reads::Algorithm("cancel", FIRST + 1),
    Reads::Algorithm("start", START),
];
const WRITABLE: &[Reads] = &[
    Reads::Size(0),
    Reads::Most(0),
    Reads::Kind("type"),
    Reads::Algorithm("write", FIRST),
    Reads::Algorithm("close", FIRST + 1),
    Reads::Algorithm("abort", FIRST + 2),
    Reads::Algorithm("start", START),
];
/// Chrome 159 has no `cancel` of a transformer, which the standard has.
const TRANSFORM: &[Reads] = &[
    Reads::Size(0),
    Reads::Most(0),
    Reads::Size(1),
    Reads::Most(1),
    Reads::Kind("writableType"),
    Reads::Kind("readableType"),
    Reads::Algorithm("transform", FIRST),
    Reads::Algorithm("flush", FIRST + 1),
    Reads::Algorithm("start", START),
];

/// Reads the source, sink or transformer in `A`, a hole for none, for the constructor of the number in `B`, and the strategies in `C`
/// and `D`.
pub fn settings(s: &mut Step<'_, '_>) -> Next {
    const OUT: usize = OWN;
    const GOT: usize = OWN + 1;
    const AT: usize = OWN + 2;
    const READ: i32 = 1;
    const CAME: i32 = 2;
    const CONVERTED: i32 = 3;
    const FIELDS: i32 = 4;
    let (all, name, whose) = match s.at(B).as_int() {
        Some(0) => (READABLE, "ReadableStream", "underlyingSource"),
        Some(1) => (WRITABLE, "WritableStream", "underlyingSink"),
        _ => (TRANSFORM, "TransformStream", "transformer"),
    };
    let refused = |why: &str| format!("Failed to construct '{name}': {why}");
    if s.stage() == 0 {
        if [A, C, D].iter().any(|cell| s.at(*cell) == Value::NULL) {
            return s.type_error(&refused("Cannot convert undefined or null to object"));
        }
        let cells = List::default().extend(s.mem, [Value::HOLE; CELLS as usize]);
        let out = Row::value(Row::of(s.mem, cells));
        s.set(OUT, out);
        return s.give(AT, Value::int(0), READ);
    }
    let out = *s.mem.get(s.row(OUT)).cells;
    let at = s.at(AT).as_int().expect("a place") as usize;
    let Some(reads) = all.get(at) else {
        return Next::Return(s.at(OUT));
    };
    let (from, key) = match reads {
        Reads::Size(i) => (s.at(C + *i as usize), "size"),
        Reads::Most(i) => (s.at(C + *i as usize), "highWaterMark"),
        Reads::Kind(name) | Reads::Algorithm(name, _) => (s.at(A), *name),
    };
    let stage = s.stage();
    if stage == READ {
        if from == Value::HOLE || from == Value::UNDEFINED {
            return s.give(GOT, Value::UNDEFINED, CAME);
        }
        let key = s.interpreter.store.name(key);
        return s.get_name(from, key, GOT, CAME);
    }
    let got = s.at(GOT);
    if stage == FIELDS {
        // §4.2.3 UnderlyingSource, whose members come in the order of their names.
        let fields = *s.mem.get(Row::at(got)).cells;
        for (i, cell) in [(0, CHUNK), (1, FIRST + 1), (2, FIRST), (3, START)] {
            out.set(s.mem, cell, fields.get(s.mem, i).unwrap_or(Value::HOLE));
        }
        return Next::Return(s.at(OUT));
    }
    match reads {
        _ if got == Value::UNDEFINED => {}
        Reads::Size(i) => {
            if !operate::is_callable(s.mem, got) {
                return s.type_error(&refused(
                    "A queuing strategy's size property must be a function",
                ));
            }
            out.set(s.mem, STRATEGIES + i * 2 + 1, got);
        }
        Reads::Most(_) if stage == CAME => return s.convert(Unary::Number, GOT, CONVERTED),
        Reads::Most(i) => {
            let most = got.as_number().expect("it was made a number");
            if most.is_nan() || most < 0.0 {
                return s.range_error(&refused("A queuing strategy's highWaterMark property must be a nonnegative, non-NaN number"));
            }
            out.set(s.mem, STRATEGIES + i * 2, got);
        }
        Reads::Kind(_) if name == "ReadableStream" => {
            if stage == CAME {
                return s.convert(Unary::Text, GOT, CONVERTED);
            }
            if s.show(got) != "bytes" {
                return s.range_error(&refused("Invalid type is specified"));
            }
            if out.get(s.mem, STRATEGIES + 1) != Some(Value::HOLE) {
                return s.range_error(&refused(
                    "Cannot create byte stream with size() defined on the strategy",
                ));
            }
            out.set(s.mem, BYTES, Value::TRUE);
            let callee = Realm::home(
                s.mem,
                s.interpreter.realm,
                constructor_home(Home::ReadableStream),
            );
            let web = web(s.interpreter.store);
            let context = Value::int(web.context_of(s.interpreter.store, s.mem, callee));
            let to = Value::int(renderer_idl::UNDERLYING_SOURCE.into());
            return s.run(web.convert, [s.at(A), to, context], GOT, FIELDS);
        }
        Reads::Kind(kind) => {
            let what = if *kind == "type" {
                "type is"
            } else {
                &format!("{kind} was")
            };
            return s.range_error(&refused(&format!("Invalid {what} specified")));
        }
        Reads::Algorithm(name, cell) => {
            if !operate::is_callable(s.mem, got) {
                return s.type_error(&refused(&format!(
                    "{whose}.{name} must be a function or undefined"
                )));
            }
            out.set(s.mem, *cell, got);
        }
    }
    s.give(AT, Value::int(at as i32 + 1), READ)
}

/// A strategy of what `settings` gave: its high water mark, and its size or a hole for the one that is always 1.
pub fn strategy(mem: &Mem, settings: Cells<Value>, i: u32, otherwise: f64) -> (f64, Value) {
    let cell = |i| settings.get(mem, i).unwrap_or(Value::HOLE);
    let most = cell(STRATEGIES + i * 2).as_number();
    (most.unwrap_or(otherwise), cell(STRATEGIES + i * 2 + 1))
}

fn new(call: &mut Call<'_, '_>, home: Home) -> Result<Value, Stop> {
    let most = call.mem.get(Row::at(call.given(0))).cells.get(call.mem, 0);
    let r = platform::make(
        call.interpreter,
        call.mem,
        home,
        most.expect("it is required"),
    );
    platform::made(call, r)
}

fn most(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let this = call
        .this
        .as_object()
        .expect("`this` is checked before an algorithm runs");
    Ok(platform::state(call.mem, this))
}

pub const BYTE_LENGTH: &[Built] = &[
    does(NEW, |call| new(call, Home::ByteLengthQueuingStrategy)),
    does("highWaterMark", most),
    does("size", |call| Ok(size_of(call, true))),
];

pub const COUNT: &[Built] = &[
    does(NEW, |call| new(call, Home::CountQueuingStrategy)),
    does("highWaterMark", most),
    does("size", |call| Ok(size_of(call, false))),
];

/// §7.2.2 "Byte length queuing strategy size function" and §7.3.2 "count queuing strategy size function": one for each window, which
/// the prototype keeps.
fn size_of(call: &mut Call<'_, '_>, is_bytes: bool) -> Value {
    let home = if is_bytes {
        Home::ByteLengthQueuingStrategy
    } else {
        Home::CountQueuingStrategy
    };
    let above = Realm::home(call.mem, call.interpreter.realm, prototype_home(home));
    let key = platform::own_name(call.interpreter.store, "size function");
    if let Some(kept) = call.interpreter.own_name(call.mem, above, key) {
        return kept.value;
    }
    let number = web(call.interpreter.store).sizes[usize::from(is_bytes)];
    let made = call.interpreter.native(call.mem, number, Value::HOLE);
    platform::keep(call.interpreter, call.mem, above, key, Value::object(made));
    Value::object(made)
}

/// The numbers of the two functions, by whether they count bytes.
pub fn sizes(tables: &mut Tables) -> [u32; 2] {
    let one = |_: &mut Call<'_, '_>| Ok(Value::int(1));
    let runs = [(0, Run::Now(one)), (1, Run::Steps(1, byte_length))];
    runs.map(|(length, run)| {
        let number = tables.natives.len() as u32;
        tables
            .natives
            .push(Native::of(0, "size", length, run).role(Role::Later));
        number
    })
}

/// `size` of a ByteLengthQueuingStrategy: the `byteLength` of the chunk.
fn byte_length(s: &mut Step<'_, '_>) -> Next {
    use renderer_js::machine::native;
    const OWN: usize = native::OWN;
    if s.stage() == 1 {
        return Next::Return(s.at(OWN));
    }
    let name = s.interpreter.store.name("byteLength");
    s.get_name(s.at(native::A), name, OWN, 1)
}

/// Puts what `settings` gives for the constructor that runs into the cell.
pub fn read(s: &mut Step<'_, '_>, of: Of, into: usize, then: i32) -> Next {
    let settings = web(s.interpreter.store).settings;
    let given = [s.given(0), Value::int(of as i32), s.given(1), s.given(2)];
    s.run(settings, given, into, then)
}
