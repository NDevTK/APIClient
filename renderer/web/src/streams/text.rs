//! Encoding §7.6 Interface TextDecoderStream and §7.8 Interface TextEncoderStream: transform streams of the browser's own.

use super::readable::{self, handle};
use super::{Algorithm, Cx, Do, transform};
use crate::encoding;
use crate::member::{Built, NEW, does};
use crate::platform;
use renderer_heap::{List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::builtins::Call;
use renderer_js::machine::Step;
use renderer_js::object::{ObjectValue, Row};
use renderer_js::text;

/// The cell of a stream's `Row` that has the transform stream: behind those of a decoder, or behind the surrogate that an encoder
/// holds back.
const DECODES: u32 = encoding::CELLS;
const ENCODES: u32 = 1;

/// A transform stream whose algorithms are these, for the object whose `Row` this is.
fn make(s: &mut Step<'_, '_>, row: Value, [transform, flush]: [Algorithm; 2]) -> Value {
    let one = (1.0, Value::HOLE);
    let of = [transform.value(), flush.value(), row];
    let r = readable::at_once(s, |cx| {
        let start = cx.resolved();
        cx.new_transform(of, [one, (0.0, Value::HOLE)], start)
    });
    handle(r.0)
}

fn cells(call: &Call<'_, '_>) -> List<Value> {
    let this = call
        .this
        .as_object()
        .expect("`this` is checked before an algorithm runs");
    call.mem.get(Row::at(platform::state(call.mem, this))).cells
}

fn side(call: &Call<'_, '_>, cell: u32, i: usize) -> Value {
    let r = cells(call)
        .get(call.mem, cell)
        .expect("its transform stream");
    transform::sides(call.mem, transform::at(r))[i]
}

pub const DECODER: &[Built] = &[
    super::steps(NEW, 0, |s| {
        let made = super::with_call(s, encoding::decoder);
        let row = match made {
            Ok(cells) => Row::value(Row::of(s.mem, cells)),
            Err(stop) => return crate::member::next(stop),
        };
        let r = make(s, row, [Algorithm::Decode, Algorithm::DecodeEnd]);
        Row::push(s.mem, Row::at(row), r);
        let r = platform::make(s.interpreter, s.mem, Home::TextDecoderStream, row);
        super::made(s, r)
    }),
    does("encoding", |call| {
        Ok(encoding::name_of(call.store(), call.mem, cells(call)))
    }),
    does("fatal", |call| {
        Ok(cells(call)
            .get(call.mem, encoding::FATAL)
            .expect("a cell of its own"))
    }),
    does("ignoreBOM", |call| {
        Ok(cells(call)
            .get(call.mem, encoding::IGNORES_MARK)
            .expect("a cell of its own"))
    }),
    does("readable", |call| Ok(side(call, DECODES, 0))),
    does("writable", |call| Ok(side(call, DECODES, 1))),
];

pub const ENCODER: &[Built] = &[
    super::steps(NEW, 0, |s| {
        let row = Row::of(s.mem, List::default());
        Row::push(s.mem, row, Value::HOLE);
        let r = make(
            s,
            Row::value(row),
            [Algorithm::Encode, Algorithm::EncodeEnd],
        );
        Row::push(s.mem, row, r);
        let r = platform::make(
            s.interpreter,
            s.mem,
            Home::TextEncoderStream,
            Row::value(row),
        );
        super::made(s, r)
    }),
    does("encoding", |call| {
        Ok(Value::name(call.store().name("utf-8").0))
    }),
    does("readable", |call| Ok(side(call, ENCODES, 0))),
    does("writable", |call| Ok(side(call, ENCODES, 1))),
];

fn cell(mem: &Mem, row: Value, i: u32) -> Value {
    mem.get(Row::at(row))
        .cells
        .get(mem, i)
        .expect("a cell of its own")
}

impl Cx<'_, '_, '_> {
    /// "Decode and enqueue a chunk", and with a hole "flush and enqueue".
    pub fn decode(&mut self, row: Value, chunk: Value) {
        let r = cell(self.s.mem, row, DECODES);
        let state = self.s.mem.get(Row::at(row)).cells;
        if chunk != Value::HOLE
            && encoding::is_bytes(self.s.mem, chunk)
            && let Some(said) =
                encoding::decoded(self.s.interpreter.store, self.s.mem, state, chunk)
        {
            return self.then(Do::TransformEnqueue, [r, said]);
        }
        let given = match chunk {
            Value::HOLE => Vec::new(),
            chunk if encoding::is_bytes(self.s.mem, chunk) => encoding::bytes_of(self.s.mem, chunk),
            _ => {
                let error = self.type_error(
                    "The provided value is not of type '(ArrayBuffer or ArrayBufferView)'.",
                );
                return self.fail(error);
            }
        };
        self.s.work.charge(given.len() as u64);
        let units = encoding::go_on(
            self.s.interpreter.store,
            self.s.mem,
            state,
            given,
            chunk != Value::HOLE,
        );
        match units {
            Some(units) if units.is_empty() => {}
            Some(units) => {
                let text = text::of_units(self.s.mem, &units);
                self.then(Do::TransformEnqueue, [r, text]);
            }
            None => {
                let error = self.type_error("The encoded data is not valid.");
                self.fail(error);
            }
        }
    }

    /// "Encode and enqueue a chunk", whose text comes first.
    pub fn encode(&mut self, row: Value, chunk: Value) {
        self.then(Do::Text, [chunk]);
        self.then(Do::Encoded, [row]);
    }

    pub fn encoded(&mut self, row: Value) {
        let (given, false) = self.came else {
            return self.fail(self.came.0);
        };
        let r = cell(self.s.mem, row, ENCODES);
        let mut units = Vec::new();
        if let Some(held) = cell(self.s.mem, row, 0).as_int() {
            units.push(held as u16);
        }
        units.extend(text::units(self.s.interpreter.store, self.s.mem, given));
        let held = units
            .last()
            .copied()
            .filter(|unit| (0xD800..0xDC00).contains(unit));
        units.truncate(units.len() - usize::from(held.is_some()));
        let state = self.s.mem.get(Row::at(row)).cells;
        state.set(
            self.s.mem,
            0,
            held.map_or(Value::HOLE, |unit| Value::int(unit.into())),
        );
        let whole: String = char::decode_utf16(units)
            .map(|c| c.unwrap_or('\u{FFFD}'))
            .collect();
        self.s.work.charge(whole.len() as u64);
        self.put_bytes(r, whole.as_bytes());
    }

    /// "Encode and flush": half of a pair that nothing followed.
    pub fn encode_end(&mut self, row: Value) {
        if cell(self.s.mem, row, 0) != Value::HOLE {
            let r = cell(self.s.mem, row, ENCODES);
            self.put_bytes(r, "\u{FFFD}".as_bytes());
        }
    }

    fn put_bytes(&mut self, r: Value, bytes: &[u8]) {
        if !bytes.is_empty() {
            let array: Ref<_> = encoding::array(self.s.interpreter, self.s.mem, bytes);
            self.then(Do::TransformEnqueue, [r, Value::object(array)]);
        }
    }
}
