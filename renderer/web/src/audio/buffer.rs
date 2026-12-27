//! §1.4 The AudioBuffer Interface, as blink's audio_buffer.cc has it.

use super::{Sound, of, outside};
use crate::exception;
use crate::given::Given;
use crate::member::{Built, NEW, does};
use crate::platform;
use renderer_heap::{List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::bytes::{Bytes, Element, Window};
use renderer_js::interpret::Interpreter;
use renderer_js::object::{Object, ObjectValue, tag};

/// The most channels that anything has, and the rates that a buffer may have.
pub const CHANNELS: f64 = 32.0;
pub const RATES: [f64; 2] = [3000.0, 768_000.0];

pub const BUFFER: &[Built] = &[
    does(NEW, |call| {
        // `length`, `numberOfChannels` and `sampleRate`.
        let [count, length, rate] =
            [1, 0, 2].map(|i| call.given_field(0, i).as_number().expect("a number"));
        let r = new(call, [count, length, rate])?;
        platform::made(call, r)
    }),
    does("sampleRate", |call| Ok(Value::number(this(call).1.rate))),
    does("length", |call| {
        Ok(Value::number(this(call).1.length.into()))
    }),
    does("duration", |call| {
        let of = this(call).1;
        Ok(Value::number(f64::from(of.length) / of.rate))
    }),
    does("numberOfChannels", |call| {
        Ok(Value::number(this(call).1.channels.len().into()))
    }),
    does("getChannelData", |call| {
        let (index, of) = (call.number(0), this(call).1);
        let count = of.channels.len();
        if index >= f64::from(count) {
            let why = format!("channel index ({index}) exceeds number of channels ({count})");
            return Err(exception::throw(call, "IndexSizeError", &why));
        }
        Ok(of.channels.get(call.mem, index as u32).expect("a channel"))
    }),
    does("copyFromChannel", |call| copies(call, false)),
    does("copyToChannel", |call| copies(call, true)),
];

fn this<'a>(call: &'a Call<'_, '_>) -> (Ref<Object>, &'a Sound) {
    let r = call.this.as_object().expect("checked by who calls");
    (r, call.mem.get(of::<Sound>(call.mem, r)))
}

/// copyFromChannel ( destination, channelNumber, bufferOffset ) and copyToChannel ( source, channelNumber, bufferOffset ).
fn copies(call: &mut Call<'_, '_>, is_to: bool) -> Result<Value, Stop> {
    let (other, index, from) = (call.given(0), call.number(1), call.number(2));
    let of = this(call).1;
    let count = of.channels.len();
    if index >= f64::from(count) {
        let last = f64::from(count) - 1.0;
        let why = outside("channelNumber", index, [0.0, last], [true; 2]);
        return Err(exception::throw(call, "IndexSizeError", &why));
    }
    let own = of.channels.get(call.mem, index as u32).expect("a channel");
    let [own, other] = [own, other].map(|v| {
        let window = Window::of(call.mem, v.as_object().expect("an array"));
        (window, window.now(call.mem).unwrap_or(0))
    });
    if from >= f64::from(own.1) {
        return Ok(Value::UNDEFINED);
    }
    let from = from as u32;
    let count = (own.1 - from).min(other.1);
    let bytes = |mem: &Mem, window: Window| Bytes::at(mem, window.buffer);
    let own = (bytes(call.mem, own.0), own.0.offset + from * 4);
    let other = (bytes(call.mem, other.0), other.0.offset);
    let (source, into) = if is_to { (other, own) } else { (own, other) };
    Bytes::copy(call.mem, source.0, source.1, into.0, into.1, count * 4);
    Ok(Value::UNDEFINED)
}

/// A new buffer of so many channels, frames and frames a second, or why there is none.
pub fn new(call: &mut Call<'_, '_>, [count, length, rate]: [f64; 3]) -> Result<Ref<Object>, Stop> {
    let why = if !(1.0..=CHANNELS).contains(&count) {
        outside("number of channels", count, [1.0, CHANNELS], [true; 2])
    } else if !(RATES[0]..=RATES[1]).contains(&rate) {
        outside("sample rate", rate, RATES, [true; 2])
    } else if length == 0.0 {
        "The number of frames provided (0) is less than or equal to the minimum bound (0)."
            .to_owned()
    } else if length * count * 4.0 >= 2_147_483_648.0 {
        format!(
            "createBuffer({count}, {length}, {}) failed.",
            super::shown(rate)
        )
    } else {
        String::new()
    };
    if !why.is_empty() {
        return Err(exception::throw(call, "NotSupportedError", &why));
    }
    let count = count as u32;
    Ok(make(call.interpreter, call.mem, count, length as u32, rate))
}

/// A buffer of silence.
pub fn make(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    count: u32,
    length: u32,
    rate: f64,
) -> Ref<Object> {
    let mut channels = List::default();
    for _ in 0..count {
        let channel = interpreter.typed_array_of(mem, Element::Float32, length);
        channels = channels.push(mem, Value::object(channel));
    }
    let (r, new) = mem.make::<Sound>(0);
    (new.length, new.rate, new.channels) = (length, rate, channels);
    let state = Value::handle::<{ tag::STATE }, _>(r);
    platform::make(interpreter, mem, Home::AudioBuffer, state)
}

/// The samples of each channel as its array holds them, and none of one whose bytes were transferred away.
pub fn samples(mem: &Mem, r: Ref<Object>) -> Vec<Vec<[u8; 4]>> {
    let channels = *mem.get(of::<Sound>(mem, r)).channels;
    channels.iter(mem).map(|v| floats(mem, v)).collect()
}

/// The elements of a Float32Array.
pub fn floats(mem: &Mem, v: Value) -> Vec<[u8; 4]> {
    let window = Window::of(mem, v.as_object().expect("an array"));
    let (count, bytes) = (window.now(mem).unwrap_or(0), Bytes::at(mem, window.buffer));
    let read = |i: u32| Bytes::read(mem, bytes, window.offset + i * 4, 4) as u32;
    (0..count).map(|i| read(i).to_le_bytes()).collect()
}

/// Writes into a Float32Array from an element on, as far as it goes.
pub fn write(mem: &mut Mem, v: Value, from: u32, samples: &[f32]) {
    let window = Window::of(mem, v.as_object().expect("an array"));
    let count = window.now(mem).unwrap_or(0).saturating_sub(from);
    let bytes = Bytes::at(mem, window.buffer);
    for (i, sample) in samples.iter().take(count as usize).enumerate() {
        let at = window.offset + (from + i as u32) * 4;
        Bytes::write(mem, bytes, at, 4, sample.to_bits().into());
    }
}
