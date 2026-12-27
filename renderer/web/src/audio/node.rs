//! §1.5 The AudioNode Interface and the nodes of §1.7 to §1.31: what each is made with, and what it refuses, as blink's *_node.cc and
//! *_handler.cc have it.

use super::buffer::{self, CHANNELS};
use super::{
    Context, Sound, Unit, keeps, kept, of, of_value, outside, over, param, render, shown, under,
};
use crate::exception;
use crate::given::Given;
use crate::member::{Built, NEW, attribute, does, steps, web};
use crate::platform;
use audio::biquad;
use audio::bus::{QUANTUM, Reading};
use audio::graph::{Counting, Happens};
use audio::iir;
use audio::param::Param;
use audio::source::{Player, Playing, Schedule};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, Next, Step};
use renderer_js::object::{Object, ObjectValue, Row, tag};
use renderer_js::store::{Name, Store};

/// The kinds of nodes: their places in `SORTS`.
pub mod sort {
    pub const DESTINATION: u16 = 0;
    pub const LISTENER: u16 = 1;
    pub const GAIN: u16 = 2;
    pub const DELAY: u16 = 3;
    pub const BIQUAD: u16 = 4;
    pub const IIR: u16 = 5;
    pub const SHAPER: u16 = 6;
    pub const COMPRESSOR: u16 = 7;
    pub const CONVOLVER: u16 = 8;
    pub const OSCILLATOR: u16 = 9;
    pub const CONSTANT: u16 = 10;
    pub const PLAYER: u16 = 11;
    pub const ANALYSER: u16 = 12;
    pub const MERGER: u16 = 13;
    pub const SPLITTER: u16 = 14;
    pub const STEREO: u16 = 15;
    pub const PANNER: u16 = 16;
    pub const SCRIPT: u16 = 17;
}

/// An AudioParam that nodes of a kind have: its name, its value, the least and the most, and whether it has one for each frame. A bound that
/// is infinite here is half the rate of the context.
type Dialed = (&'static str, f32, f32, f32, bool);

struct Sort {
    home: Home,
    /// As Chrome 159 begins the names of its parameters.
    name: &'static str,
    params: &'static [Dialed],
    inputs: u32,
    outputs: u32,
}

const ALL: f32 = f32::MAX;
const HALF: f32 = f32::INFINITY;
/// 1200 log2 of the greatest float.
const DETUNE: Dialed = ("detune", 0.0, -153_600.0, 153_600.0, true);

const fn plain(name: &'static str, value: f32) -> Dialed {
    (name, value, -ALL, ALL, true)
}

const fn sort_of(
    home: Home,
    name: &'static str,
    params: &'static [Dialed],
    inputs: u32,
    outputs: u32,
) -> Sort {
    Sort {
        home,
        name,
        params,
        inputs,
        outputs,
    }
}

/// By the numbers of `sort`. What depends on the arguments stands in the node.
static SORTS: [Sort; 18] = [
    sort_of(Home::AudioDestinationNode, "", &[], 1, 0),
    sort_of(
        Home::AudioListener,
        "AudioListener",
        &[
            plain("positionX", 0.0),
            plain("positionY", 0.0),
            plain("positionZ", 0.0),
            plain("forwardX", 0.0),
            plain("forwardY", 0.0),
            plain("forwardZ", -1.0),
            plain("upX", 0.0),
            plain("upY", 1.0),
            plain("upZ", 0.0),
        ],
        0,
        0,
    ),
    sort_of(Home::GainNode, "Gain", &[plain("gain", 1.0)], 1, 1),
    sort_of(
        Home::DelayNode,
        "Delay",
        &[("delayTime", 0.0, 0.0, 1.0, true)],
        1,
        1,
    ),
    sort_of(
        Home::BiquadFilterNode,
        "BiquadFilter",
        &[
            ("frequency", 350.0, 0.0, HALF, true),
            DETUNE,
            plain("Q", 1.0),
            // 40 log10 of the greatest float.
            ("gain", 0.0, -ALL, 1_541.273_7, true),
        ],
        1,
        1,
    ),
    sort_of(Home::IIRFilterNode, "", &[], 1, 1),
    sort_of(Home::WaveShaperNode, "", &[], 1, 1),
    sort_of(
        Home::DynamicsCompressorNode,
        "DynamicsCompressor",
        &[
            ("threshold", -24.0, -100.0, 0.0, false),
            ("knee", 30.0, 0.0, 40.0, false),
            ("ratio", 12.0, 1.0, 20.0, false),
            ("attack", 0.003, 0.0, 1.0, false),
            ("release", 0.25, 0.0, 1.0, false),
        ],
        1,
        1,
    ),
    sort_of(Home::ConvolverNode, "", &[], 1, 1),
    sort_of(
        Home::OscillatorNode,
        "Oscillator",
        &[("frequency", 440.0, -HALF, HALF, true), DETUNE],
        0,
        1,
    ),
    sort_of(
        Home::ConstantSourceNode,
        "ConstantSource",
        &[plain("offset", 1.0)],
        0,
        1,
    ),
    sort_of(
        Home::AudioBufferSourceNode,
        "AudioBufferSource",
        &[
            ("playbackRate", 1.0, -ALL, ALL, false),
            ("detune", 0.0, -ALL, ALL, false),
        ],
        0,
        1,
    ),
    sort_of(Home::AnalyserNode, "", &[], 1, 1),
    sort_of(Home::ChannelMergerNode, "", &[], 6, 1),
    sort_of(Home::ChannelSplitterNode, "", &[], 1, 6),
    sort_of(
        Home::StereoPannerNode,
        "StereoPanner",
        &[("pan", 0.0, -1.0, 1.0, true)],
        1,
        1,
    ),
    sort_of(
        Home::PannerNode,
        "Panner",
        &[
            plain("positionX", 0.0),
            plain("positionY", 0.0),
            plain("positionZ", 0.0),
            plain("orientationX", 1.0),
            plain("orientationY", 0.0),
            plain("orientationZ", 0.0),
        ],
        1,
        1,
    ),
    sort_of(Home::ScriptProcessorNode, "", &[], 1, 1),
];

pub const COUNTINGS: [(&str, Counting); 3] = [
    ("max", Counting::Max),
    ("clamped-max", Counting::ClampedMax),
    ("explicit", Counting::Explicit),
];
pub const READINGS: [(&str, Reading); 2] = [
    ("speakers", Reading::Speakers),
    ("discrete", Reading::Discrete),
];
const MAX: u32 = 0;
const CLAMPED: u32 = 1;
const EXPLICIT: u32 = 2;
const DISCRETE: u32 = 1;

/// What nodes are set to beside their parameters: the places in `Unit::settings`.
pub mod set {
    /// A delay's longest.
    pub const LONGEST: u32 = 0;
    /// The `type` of a filter and of an oscillator, and that one's PeriodicWave or a hole.
    pub const TYPE: u32 = 0;
    pub const WAVE: u32 = 1;
    /// The coefficients of an IIRFilterNode, two `Row`s.
    pub const FORWARD: u32 = 0;
    pub const BACK: u32 = 1;
    /// A `Row` of the shaper's samples, or null.
    pub const CURVE: u32 = 0;
    pub const OVERSAMPLE: u32 = 1;
    pub const REDUCTION: u32 = 0;
    /// The buffer of a convolver and of a source, or null.
    pub const BUFFER: u32 = 0;
    pub const NORMALIZE: u32 = 1;
    /// Whether the convolver took its buffer as it was normalized then.
    pub const IS_EVEN: u32 = 2;
    /// Whether the source had one, and the others of it. `OFFSET` and `DURATION` are holes before it was started, or for none.
    pub const HAD: u32 = 1;
    pub const LOOP: u32 = 2;
    pub const LOOP_START: u32 = 3;
    pub const LOOP_END: u32 = 4;
    pub const OFFSET: u32 = 5;
    pub const DURATION: u32 = 6;
    /// Of an analyser.
    pub const SIZE: u32 = 0;
    pub const LEAST: u32 = 1;
    pub const MOST: u32 = 2;
    pub const SMOOTH: u32 = 3;
    /// Of a panner.
    pub const MODEL: u32 = 0;
    pub const DISTANCE: u32 = 1;
    pub const NEAR: u32 = 2;
    pub const FAR: u32 = 3;
    pub const ROLLOFF: u32 = 4;
    pub const INNER: u32 = 5;
    pub const OUTER: u32 = 6;
    pub const OUTER_GAIN: u32 = 7;
    /// Of a ScriptProcessorNode, `SIZE` the first.
    pub const INS: u32 = 1;
    pub const OUTS: u32 = 2;
}

pub fn unit(mem: &Mem, r: Ref<Object>) -> &Unit {
    mem.get(of::<Unit>(mem, r))
}

fn edit(mem: &mut Mem, r: Ref<Object>) -> &mut Unit {
    let of = of::<Unit>(mem, r);
    mem.edit(of)
}

pub fn setting(mem: &Mem, r: Ref<Object>, at: u32) -> Value {
    let cells = *mem.get(unit(mem, r).settings).cells;
    cells.get(mem, at).expect("a setting of the kind")
}

pub fn put(mem: &mut Mem, r: Ref<Object>, at: u32, v: Value) {
    let cells = *mem.get(unit(mem, r).settings).cells;
    cells.set(mem, at, v);
}

pub fn number(mem: &Mem, r: Ref<Object>, at: u32) -> f64 {
    setting(mem, r, at).as_number().expect("a number")
}

/// How many inputs and outputs a node of a kind has where its arguments do not say it, and how it counts its channels.
struct Shape {
    ways: [u32; 2],
    count: u32,
    counting: u32,
    reading: u32,
}

impl Shape {
    fn of(sort: u16) -> Shape {
        let of = &SORTS[usize::from(sort)];
        let (count, counting) = match sort {
            sort::COMPRESSOR | sort::CONVOLVER | sort::STEREO | sort::PANNER => (2, CLAMPED),
            sort::MERGER => (1, EXPLICIT),
            sort::DESTINATION | sort::SPLITTER => (2, EXPLICIT),
            _ => (2, MAX),
        };
        Shape {
            ways: [of.inputs, of.outputs],
            count,
            counting,
            reading: 0,
        }
    }
}

/// A new node of a context.
fn make(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    context: Value,
    (sort, shape): (u16, &Shape),
    settings: &[Value],
) -> Ref<Object> {
    let of = &SORTS[usize::from(sort)];
    let rate = mem.get(of_value::<Context>(mem, context)).rate as f32;
    let mut params = List::default();
    for (name, value, least, most, is_audio_rate) in of.params {
        let bound = |v: f32| match v.is_infinite() {
            true => (rate / 2.0).copysign(v),
            false => v,
        };
        let most = match sort {
            sort::DELAY => settings[0].as_number().expect("the longest") as f32,
            _ => bound(*most),
        };
        let own = Param::new(*value, [bound(*least), most], *is_audio_rate);
        let whole = format!("{}.{name}", of.name);
        let r = param::make(interpreter, mem, context, &whole, (own, !is_audio_rate));
        params = params.push(mem, Value::object(r));
    }
    let settings = List::default().extend(mem, settings.iter().copied());
    let settings = Row::of(mem, settings);
    let mut inputs = List::default();
    for _ in 0..shape.ways[0] {
        let input = Row::value(Row::of(mem, List::default()));
        inputs = inputs.push(mem, input);
    }
    let (r, new) = mem.make::<Unit>(0);
    (new.sort, new.context, new.params) = (sort, context, params);
    (new.count, new.counting, new.reading) = (shape.count, shape.counting, shape.reading);
    (new.inputs, new.outputs, new.settings) = (inputs, shape.ways[1], settings);
    let state = Value::handle::<{ tag::STATE }, _>(r);
    let new = platform::make(interpreter, mem, of.home, state);
    if matches!(sort, sort::ANALYSER | sort::SCRIPT) {
        let context = of_value::<Context>(mem, context);
        let ears = std::mem::take(&mut mem.edit(context).ears).push(mem, Value::object(new));
        mem.edit(context).ears = ears;
    }
    new
}

/// The destination of a context for so many channels, and the listener.
pub fn ends(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    context: Value,
    count: u32,
) -> [Ref<Object>; 2] {
    let shape = Shape {
        count,
        ..Shape::of(sort::DESTINATION)
    };
    let destination = make(interpreter, mem, context, (sort::DESTINATION, &shape), &[]);
    let shape = Shape::of(sort::LISTENER);
    let listener = make(interpreter, mem, context, (sort::LISTENER, &shape), &[]);
    [destination, listener]
}

type Made = Result<Ref<Object>, Stop>;

/// `name`: of a DOMException, or empty for a RangeError.
fn refuse(call: &mut Call<'_, '_>, name: &str, why: &str) -> Stop {
    if !name.is_empty() {
        return exception::throw(call, name, why);
    }
    let store: &Store = call.interpreter.store;
    let context = web(store).context_of(store, call.mem, call.callee);
    call.range_error(&web(store).refusal(context, why))
}

fn is_word(call: &Call<'_, '_>, v: Value, word: &str) -> bool {
    v == Value::name(call.interpreter.store.name(word).0)
}

fn word(call: &Call<'_, '_>, word: &str) -> Value {
    Value::name(call.interpreter.store.name(word).0)
}

/// What a node does with a count of channels, or with how they are counted or read. The three are `HandleChannelOptions` of a dictionary, whose
/// first members they are.
fn sets_count(call: &mut Call<'_, '_>, r: Ref<Object>, count: f64) -> Result<(), Stop> {
    let of = unit(call.mem, r);
    let (sort, outputs, own) = (of.sort, of.outputs, of.count);
    let context = call.mem.get(of_value::<Context>(call.mem, of.context));
    let is_other = count != f64::from(own);
    let two = || outside("channelCount", count, [1.0, 2.0], [true; 2]);
    let why = match sort {
        sort::MERGER if count != 1.0 => (
            "InvalidStateError",
            "ChannelMerger: channelCount cannot be changed from 1".to_owned(),
        ),
        sort::SPLITTER if count != f64::from(outputs) => (
            "InvalidStateError",
            format!("ChannelSplitter: channelCount cannot be changed from {outputs}"),
        ),
        sort::CONVOLVER if is_other && !(1.0..=2.0).contains(&count) => {
            ("NotSupportedError", two())
        }
        sort::COMPRESSOR | sort::PANNER | sort::STEREO if !(1.0..=2.0).contains(&count) => {
            ("NotSupportedError", two())
        }
        sort::DESTINATION if context.is_offline != 0 && is_other => (
            "InvalidStateError",
            format!("cannot change channel count from {own} to {count}"),
        ),
        sort::DESTINATION if context.is_offline == 0 && count == 0.0 => (
            "NotSupportedError",
            "The channel count cannot be set to 0.".to_owned(),
        ),
        sort::DESTINATION if context.is_offline == 0 && count > 2.0 => (
            "IndexSizeError",
            outside("channel count", count, [1.0, 2.0], [true; 2]),
        ),
        _ if !(1.0..=CHANNELS).contains(&count) => (
            "NotSupportedError",
            outside("channel count", count, [1.0, CHANNELS], [true; 2]),
        ),
        _ => {
            edit(call.mem, r).count = count as u32;
            return Ok(());
        }
    };
    Err(refuse(call, why.0, &why.1))
}

fn sets_counting(call: &mut Call<'_, '_>, r: Ref<Object>, v: Value) -> Result<(), Stop> {
    let found = COUNTINGS
        .iter()
        .position(|(name, _)| is_word(call, v, name));
    let counting = found.expect("converted to one") as u32;
    let why = match unit(call.mem, r).sort {
        sort::MERGER if counting != EXPLICIT => (
            "InvalidStateError",
            "ChannelMerger: channelCountMode cannot be changed from 'explicit'",
        ),
        sort::SPLITTER if counting != EXPLICIT => (
            "InvalidStateError",
            "ChannelSplitter: channelCountMode cannot be changed from 'explicit'",
        ),
        sort::CONVOLVER if counting == MAX => (
            "NotSupportedError",
            "ConvolverNode: channelCountMode cannot be changed to 'max'",
        ),
        sort::COMPRESSOR if counting == MAX => (
            "NotSupportedError",
            "The provided value 'max' is not an allowed value for ChannelCountMode",
        ),
        sort::PANNER if counting == MAX => ("NotSupportedError", "Panner: 'max' is not allowed"),
        sort::STEREO if counting == MAX => {
            ("NotSupportedError", "StereoPanner: 'max' is not allowed")
        }
        _ => {
            edit(call.mem, r).counting = counting;
            return Ok(());
        }
    };
    Err(refuse(call, why.0, why.1))
}

fn sets_reading(call: &mut Call<'_, '_>, r: Ref<Object>, v: Value) -> Result<(), Stop> {
    let found = READINGS.iter().position(|(name, _)| is_word(call, v, name));
    let reading = found.expect("converted to one") as u32;
    if unit(call.mem, r).sort == sort::SPLITTER && reading != DISCRETE {
        let why = "ChannelSplitter: channelInterpretation cannot be changed from 'discrete'";
        return Err(refuse(call, "InvalidStateError", why));
    }
    edit(call.mem, r).reading = reading;
    Ok(())
}

/// How many members of the options every node's dictionary has first.
const OWN: u32 = 3;

/// What a constructor or a create method is given: the context, and where the options are.
struct With {
    context: Value,
    options: Option<usize>,
}

impl With {
    fn new(call: &Call<'_, '_>) -> With {
        With {
            context: call.given(0),
            options: Some(1),
        }
    }

    fn by(call: &Call<'_, '_>) -> With {
        With {
            context: call.this,
            options: None,
        }
    }

    /// The member at this place behind the three of all, a hole for one that was not given.
    fn get(&self, call: &Call<'_, '_>, at: u32) -> Value {
        let options = self.options;
        options.map_or(Value::HOLE, |options| call.given_field(options, OWN + at))
    }

    fn number(&self, call: &Call<'_, '_>, at: u32, or: f64) -> f64 {
        self.get(call, at).as_number().unwrap_or(or)
    }

    fn make(&self, call: &mut Call<'_, '_>, sort: u16, settings: &[Value]) -> Made {
        self.shaped(call, (sort, &Shape::of(sort)), settings)
    }

    fn shaped(&self, call: &mut Call<'_, '_>, of: (u16, &Shape), settings: &[Value]) -> Made {
        let r = make(call.interpreter, call.mem, self.context, of, settings);
        let Some(options) = self.options else {
            return Ok(r);
        };
        let [count, counting, reading] = [0, 1, 2].map(|i| call.given_field(options, i));
        if let Some(count) = count.as_number() {
            sets_count(call, r, count)?;
        }
        if counting != Value::HOLE {
            sets_counting(call, r, counting)?;
        }
        if reading != Value::HOLE {
            sets_reading(call, r, reading)?;
        }
        platform::made(call, r)?;
        Ok(r)
    }

    /// Gives the parameters what the options say, each at its place behind the three.
    fn dials(&self, call: &mut Call<'_, '_>, r: Ref<Object>, places: &[u32]) {
        for (i, place) in places.iter().enumerate() {
            if let Some(v) = self.get(call, *place).as_number() {
                sets_dial(call.mem, param_at(call.mem, r, i as u32), v);
            }
        }
    }
}

/// Writes the value of a parameter, which is no event of its timeline.
fn sets_dial(mem: &mut Mem, dial: Ref<Object>, v: f64) {
    let mut own = param::read(mem, dial);
    own.set(v as f32);
    param::write(mem, dial, &mut own);
}

pub fn param_at(mem: &Mem, r: Ref<Object>, at: u32) -> Ref<Object> {
    let of = unit(mem, r).params.get(mem, at);
    of.and_then(ObjectValue::as_object).expect("its parameter")
}

fn gain(call: &mut Call<'_, '_>, with: With) -> Made {
    let r = with.make(call, sort::GAIN, &[])?;
    with.dials(call, r, &[0]);
    Ok(r)
}

fn delay(call: &mut Call<'_, '_>, with: With) -> Made {
    const MOST: f64 = 180.0;
    let longest = match with.options {
        Some(_) => with.number(call, 1, 1.0),
        None => call.number(0),
    };
    if longest <= 0.0 || longest >= MOST {
        let why = outside("max delay time", longest, [0.0, MOST], [false; 2]);
        return Err(refuse(call, "NotSupportedError", &why));
    }
    let r = with.make(call, sort::DELAY, &[Value::number(longest)])?;
    with.dials(call, r, &[0]);
    Ok(r)
}

/// The places of the members are those of BiquadFilterOptions by name: `Q`, `detune`, `frequency`, `gain` and `type`.
fn biquad(call: &mut Call<'_, '_>, with: With) -> Made {
    let kind = match with.get(call, 4) {
        Value::HOLE => word(call, "lowpass"),
        kind => kind,
    };
    let r = with.make(call, sort::BIQUAD, &[kind])?;
    with.dials(call, r, &[2, 1, 0, 3]);
    Ok(r)
}

fn iir(call: &mut Call<'_, '_>, with: With) -> Made {
    const MOST: f64 = 20.0;
    let [forward, back] = match with.options {
        Some(_) => [1, 0].map(|i| with.get(call, i)),
        None => [0, 1].map(|i| call.given(i)),
    };
    let numbers = |v: Value| -> Vec<f64> {
        let cells = *call.mem.get(Row::at(v)).cells;
        cells
            .iter(call.mem)
            .map(|v| v.as_number().expect("a number"))
            .collect()
    };
    let (ahead, behind) = (numbers(forward), numbers(back));
    for (name, all) in [("feedback", &behind), ("feedforward", &ahead)] {
        let count = all.len() as f64;
        if !(1.0..=MOST).contains(&count) {
            let name = format!("number of {name} coefficients");
            let why = outside(&name, count, [1.0, MOST], [true; 2]);
            return Err(refuse(call, "NotSupportedError", &why));
        }
    }
    if behind[0] == 0.0 {
        let why = "First feedback coefficient cannot be zero.";
        return Err(refuse(call, "InvalidStateError", why));
    }
    if ahead.iter().all(|v| *v == 0.0) {
        let why = "At least one feedforward coefficient must be non-zero.";
        return Err(refuse(call, "InvalidStateError", why));
    }
    with.make(call, sort::IIR, &[forward, back])
}

fn shaper(call: &mut Call<'_, '_>, with: With) -> Made {
    let oversample = match with.get(call, 1) {
        Value::HOLE => word(call, "none"),
        oversample => oversample,
    };
    let r = with.make(call, sort::SHAPER, &[Value::NULL, oversample])?;
    let curve = with.get(call, 0);
    if curve != Value::HOLE {
        sets_curve(call, r, curve)?;
    }
    Ok(r)
}

/// `curve`: a `Row` of the numbers of a sequence, a Float32Array or null.
fn sets_curve(call: &mut Call<'_, '_>, r: Ref<Object>, v: Value) -> Result<(), Stop> {
    let curve = match v.as_object() {
        Some(_) => {
            let all = buffer::floats(call.mem, v).into_iter();
            let all: Vec<Value> = all
                .map(|v| Value::number(f32::from_le_bytes(v).into()))
                .collect();
            let all = List::default().extend(call.mem, all);
            Row::value(Row::of(call.mem, all))
        }
        None => v,
    };
    if curve != Value::NULL {
        let count = call.mem.get(Row::at(curve)).cells.len();
        if count < 2 {
            let why = under("curve length", count.into(), 2.0);
            return Err(refuse(call, "InvalidAccessError", &why));
        }
    }
    put(call.mem, r, set::CURVE, curve);
    Ok(())
}

/// The places are those of DynamicsCompressorOptions: `attack`, `knee`, `ratio`, `release` and `threshold`.
fn compressor(call: &mut Call<'_, '_>, with: With) -> Made {
    let r = with.make(call, sort::COMPRESSOR, &[Value::int(0)])?;
    with.dials(call, r, &[4, 1, 2, 0, 3]);
    Ok(r)
}

fn convolver(call: &mut Call<'_, '_>, with: With) -> Made {
    // `buffer` and `disableNormalization`.
    let is_even = Value::boolean(with.get(call, 1) != Value::TRUE);
    let r = with.make(call, sort::CONVOLVER, &[Value::NULL, is_even, Value::TRUE])?;
    let buffer = with.get(call, 0);
    if buffer != Value::HOLE {
        sets_room(call, r, buffer)?;
    }
    Ok(r)
}

fn sets_room(call: &mut Call<'_, '_>, r: Ref<Object>, v: Value) -> Result<(), Stop> {
    if v != Value::NULL {
        let sound = call.mem.get(of_value::<Sound>(call.mem, v));
        let context = of_value::<Context>(call.mem, unit(call.mem, r).context);
        let (own, rate) = (sound.rate, call.mem.get(context).rate);
        let count = sound.channels.len();
        if own != rate {
            let [own, rate] = [own, rate].map(shown);
            let why = format!(
                "The buffer sample rate of {own} does not match the context rate of {rate} Hz."
            );
            return Err(refuse(call, "NotSupportedError", &why));
        }
        if !matches!(count, 1 | 2 | 4) {
            let why = format!("The buffer must have 1, 2, or 4 channels, not {count}");
            return Err(refuse(call, "NotSupportedError", &why));
        }
    }
    let is_even = setting(call.mem, r, set::NORMALIZE);
    put(call.mem, r, set::BUFFER, v);
    put(call.mem, r, set::IS_EVEN, is_even);
    edit(call.mem, r).kept = Ref::NONE;
    Ok(())
}

/// The places are those of OscillatorOptions: `detune`, `frequency`, `periodicWave` and `type`.
fn oscillator(call: &mut Call<'_, '_>, with: With) -> Made {
    let (kind, wave) = (with.get(call, 3), with.get(call, 2));
    if is_word(call, kind, "custom") && wave == Value::HOLE {
        let why = "A PeriodicWave must be specified if the type is set to \"custom\"";
        return Err(refuse(call, "InvalidStateError", why));
    }
    let kind = match (wave, kind) {
        (Value::HOLE, Value::HOLE) => word(call, "sine"),
        (Value::HOLE, kind) => kind,
        _ => word(call, "custom"),
    };
    let r = with.make(call, sort::OSCILLATOR, &[kind, wave])?;
    with.dials(call, r, &[1, 0]);
    Ok(r)
}

fn constant(call: &mut Call<'_, '_>, with: With) -> Made {
    // ConstantSourceOptions is no AudioNodeOptions.
    let plain = With {
        context: with.context,
        options: None,
    };
    let r = plain.make(call, sort::CONSTANT, &[])?;
    let Some(options) = with.options else {
        return Ok(r);
    };
    platform::made(call, r)?;
    if let Some(v) = call.given_field(options, 0).as_number() {
        sets_dial(call.mem, param_at(call.mem, r, 0), v);
    }
    Ok(r)
}

/// AudioBufferSourceOptions is no AudioNodeOptions: `buffer`, `detune`, `loop`, `loopEnd`, `loopStart` and `playbackRate`.
fn player(call: &mut Call<'_, '_>, with: With) -> Made {
    let get = |call: &Call<'_, '_>, at| {
        with.options
            .map_or(Value::HOLE, |i| call.given_field(i, at))
    };
    let or = |v: Value, or: Value| if v == Value::HOLE { or } else { v };
    let zero = Value::int(0);
    let settings = [
        Value::NULL,
        Value::FALSE,
        or(get(call, 2), Value::FALSE),
        or(get(call, 4), zero),
        or(get(call, 3), zero),
        Value::HOLE,
        Value::HOLE,
    ];
    let shape = Shape::of(sort::PLAYER);
    let r = make(
        call.interpreter,
        call.mem,
        with.context,
        (sort::PLAYER, &shape),
        &settings,
    );
    if with.options.is_some() {
        platform::made(call, r)?;
    }
    let buffer = get(call, 0);
    if buffer != Value::HOLE {
        sets_buffer(call, r, buffer)?;
    }
    for (place, at) in [(0, 5), (1, 1)] {
        if let Some(v) = get(call, at).as_number() {
            sets_dial(call.mem, param_at(call.mem, r, place), v);
        }
    }
    Ok(r)
}

fn sets_buffer(call: &mut Call<'_, '_>, r: Ref<Object>, v: Value) -> Result<(), Stop> {
    if v != Value::NULL && setting(call.mem, r, set::HAD) == Value::TRUE {
        let why =
            "Cannot set buffer to non-null after it has been already been set to a non-null buffer";
        return Err(refuse(call, "InvalidStateError", why));
    }
    if v != Value::NULL {
        put(call.mem, r, set::HAD, Value::TRUE);
    }
    put(call.mem, r, set::BUFFER, v);
    let mut player = read_player(call.mem, r);
    player.schedule = playing(call.mem, r);
    begins(call.mem, r, &mut player);
    write_player(call.mem, r, player);
    let context = unit(call.mem, r).context;
    render::wakes(call.interpreter, call.mem, context);
    Ok(())
}

/// Places a source that was started, and has a buffer, where the page said in it.
fn begins(mem: &mut Mem, r: Ref<Object>, player: &mut Player) {
    let (offset, v) = (setting(mem, r, set::OFFSET), setting(mem, r, set::BUFFER));
    let (Some(offset), Some(sound)) = (offset.as_number(), v.as_object()) else {
        return;
    };
    let of = mem.get(of::<Sound>(mem, sound));
    let sound = audio::source::Sound {
        channels: Vec::new(),
        length: of.length as usize,
        rate: of.rate as f32,
    };
    let [rate, detune] = [0, 1].map(|i| param::read(mem, param_at(mem, r, i)).value);
    let is_plain = rate == 1.0 && detune == 0.0;
    player.begins(&sound, offset, is_plain);
}

/// The places are those of AnalyserOptions: `fftSize`, `maxDecibels`, `minDecibels` and `smoothingTimeConstant`.
fn analyser(call: &mut Call<'_, '_>, with: With) -> Made {
    let settings = [2048.0, -100.0, -30.0, 0.8].map(Value::number);
    let r = with.make(call, sort::ANALYSER, &settings)?;
    if with.options.is_some() {
        let [size, most, least, smooth] = [(0, 2048.0), (1, -30.0), (2, -100.0), (3, 0.8)]
            .map(|(i, or)| with.number(call, i, or));
        sets_size(call, r, size)?;
        if least >= most {
            let [most, least] = [most, least].map(shown);
            let why = format!(
                "maxDecibels ({most}) must be greater than or equal to minDecibels ({least})."
            );
            return Err(refuse(call, "IndexSizeError", &why));
        }
        put(call.mem, r, set::LEAST, Value::number(least));
        put(call.mem, r, set::MOST, Value::number(most));
        sets_smooth(call, r, smooth)?;
    }
    Ok(r)
}

fn sets_size(call: &mut Call<'_, '_>, r: Ref<Object>, size: f64) -> Result<(), Stop> {
    let why = if !(32.0..=32768.0).contains(&size) {
        outside("FFT size", size, [32.0, 32768.0], [true; 2])
    } else if !(size as u32).is_power_of_two() {
        format!("The value provided ({size}) is not a power of two.")
    } else {
        put(call.mem, r, set::SIZE, Value::number(size));
        return Ok(());
    };
    Err(refuse(call, "IndexSizeError", &why))
}

fn sets_smooth(call: &mut Call<'_, '_>, r: Ref<Object>, v: f64) -> Result<(), Stop> {
    if !(0.0..=1.0).contains(&v) {
        let why = outside("smoothing value", v, [0.0, 1.0], [true; 2]);
        return Err(refuse(call, "IndexSizeError", &why));
    }
    put(call.mem, r, set::SMOOTH, Value::number(v));
    Ok(())
}

fn ways(call: &mut Call<'_, '_>, with: With, sort: u16) -> Made {
    let count = match with.options {
        Some(_) => with.number(call, 0, 6.0),
        None => call.number(0),
    };
    if !(1.0..=CHANNELS).contains(&count) {
        let name = match sort {
            sort::MERGER => "number of inputs",
            _ => "number of outputs",
        };
        let why = outside(name, count, [1.0, CHANNELS], [true; 2]);
        return Err(refuse(call, "IndexSizeError", &why));
    }
    let mut shape = Shape::of(sort);
    if sort == sort::MERGER {
        shape.ways[0] = count as u32;
    } else {
        (shape.ways[1], shape.count, shape.reading) = (count as u32, count as u32, DISCRETE);
    }
    with.shaped(call, (sort, &shape), &[])
}

fn stereo(call: &mut Call<'_, '_>, with: With) -> Made {
    let r = with.make(call, sort::STEREO, &[])?;
    with.dials(call, r, &[0]);
    Ok(r)
}

/// The places are those of the members of PannerOptions by name.
fn panner(call: &mut Call<'_, '_>, with: With) -> Made {
    let [model, distance] =
        [(8, "equalpower"), (3, "inverse")].map(|(i, or)| match with.get(call, i) {
            Value::HOLE => word(call, or),
            v => v,
        });
    let numbers = [1.0, 10000.0, 1.0, 360.0, 360.0, 0.0].map(Value::number);
    let settings = [&[model, distance][..], &numbers].concat();
    let r = with.make(call, sort::PANNER, &settings)?;
    if with.options.is_some() {
        for (at, place) in [
            (set::NEAR, 12),
            (set::FAR, 4),
            (set::ROLLOFF, 13),
            (set::INNER, 0),
            (set::OUTER, 1),
            (set::OUTER_GAIN, 2),
        ] {
            if let Some(v) = with.get(call, place).as_number() {
                sets_place(call, r, at, v)?;
            }
        }
        with.dials(call, r, &[9, 10, 11, 5, 6, 7]);
    }
    Ok(r)
}

fn sets_place(call: &mut Call<'_, '_>, r: Ref<Object>, at: u32, v: f64) -> Result<(), Stop> {
    let why = match at {
        set::NEAR if v < 0.0 => under("refDistance", v, 0.0),
        set::FAR if v <= 0.0 => under("maxDistance", v, 0.0),
        set::ROLLOFF if v < 0.0 => under("rolloffFactor", v, 0.0),
        set::OUTER_GAIN if !(0.0..=1.0).contains(&v) => {
            let why = outside("coneOuterGain", v, [0.0, 1.0], [true; 2]);
            return Err(refuse(call, "InvalidStateError", &why));
        }
        _ => {
            put(call.mem, r, at, Value::number(v));
            return Ok(());
        }
    };
    Err(refuse(call, "", &why))
}

/// createScriptProcessor ( bufferSize, numberOfInputChannels, numberOfOutputChannels ).
fn script(call: &mut Call<'_, '_>) -> Made {
    let [size, ins, outs] = [0, 1, 2].map(|i| call.number(i));
    let why = if ins == 0.0 && outs == 0.0 {
        "number of input channels and output channels cannot both be zero.".to_owned()
    } else if ins > CHANNELS {
        format!("number of input channels ({ins}) exceeds maximum ({CHANNELS}).")
    } else if outs > CHANNELS {
        format!("number of output channels ({outs}) exceeds maximum ({CHANNELS}).")
    } else if size != 0.0 && !((256.0..=16384.0).contains(&size) && (size as u32).is_power_of_two())
    {
        format!("buffer size ({size}) must be 0 or a power of two between 256 and 16384.")
    } else {
        String::new()
    };
    if !why.is_empty() {
        return Err(refuse(call, "IndexSizeError", &why));
    }
    let context = call.mem.get(of_value::<Context>(call.mem, call.this));
    let own = if context.is_offline != 0 {
        256.0
    } else {
        2048.0
    };
    let size = if size == 0.0 { own } else { size };
    let shape = Shape {
        count: ins as u32,
        counting: EXPLICIT,
        ..Shape::of(sort::SCRIPT)
    };
    let settings = [size, ins, outs].map(Value::number);
    With::by(call).shaped(call, (sort::SCRIPT, &shape), &settings)
}

/// A constructor whose arguments are a context and the options.
macro_rules! new {
    ($make:expr) => {
        does(NEW, |call| {
            let with = With::new(call);
            $make(call, with).map(Value::object)
        })
    };
}

/// A method of the context.
macro_rules! by {
    ($name:literal, $make:expr) => {
        does($name, |call| {
            let with = With::by(call);
            $make(call, with).map(Value::object)
        })
    };
}

/// The factory methods of a BaseAudioContext.
pub const FACTORIES: &[Built] = &[
    by!("createGain", gain),
    by!("createDelay", delay),
    by!("createBiquadFilter", biquad),
    by!("createIIRFilter", iir),
    by!("createWaveShaper", shaper),
    by!("createDynamicsCompressor", compressor),
    by!("createConvolver", convolver),
    by!("createOscillator", oscillator),
    by!("createConstantSource", constant),
    by!("createBufferSource", player),
    by!("createAnalyser", analyser),
    by!("createChannelMerger", |call: &mut Call<'_, '_>, with| ways(
        call,
        with,
        sort::MERGER
    )),
    by!("createChannelSplitter", |call: &mut Call<'_, '_>, with| {
        ways(call, with, sort::SPLITTER)
    }),
    by!("createStereoPanner", stereo),
    by!("createPanner", panner),
    does("createScriptProcessor", |call| {
        script(call).map(Value::object)
    }),
];

fn this_of(call: &Call<'_, '_>) -> Ref<Object> {
    call.this.as_object().expect("checked by who calls")
}

/// An attribute that is one of the parameters.
macro_rules! dial {
    ($name:literal, $at:literal) => {
        does($name, |call| {
            Ok(Value::object(param_at(call.mem, this_of(call), $at)))
        })
    };
}

/// An attribute that is a setting, which `$sets` writes.
macro_rules! told {
    ($name:literal, $at:expr, $sets:expr) => {
        attribute(
            $name,
            |call| Ok(setting(call.mem, this_of(call), $at)),
            |call| {
                let (this, v) = (this_of(call), call.given(0));
                let sets: fn(&mut Call<'_, '_>, Ref<Object>, Value) -> Result<(), Stop> = $sets;
                sets(call, this, v)?;
                Ok(Value::UNDEFINED)
            },
        )
    };
}

fn of_number(v: Value) -> f64 {
    v.as_number().expect("a number")
}

pub const GAIN: &[Built] = &[new!(gain), dial!("gain", 0)];
pub const DELAY: &[Built] = &[new!(delay), dial!("delayTime", 0)];
pub const BIQUAD: &[Built] = &[
    new!(biquad),
    dial!("frequency", 0),
    dial!("detune", 1),
    dial!("Q", 2),
    dial!("gain", 3),
    told!("type", set::TYPE, |call, r, v| {
        put(call.mem, r, set::TYPE, v);
        Ok(())
    }),
    does("getFrequencyResponse", |call| {
        let this = this_of(call);
        let rate = context_of(call.mem, this).rate as f32;
        let [frequency, detune, q, gain] =
            [0, 1, 2, 3].map(|i| param::read(call.mem, param_at(call.mem, this, i)).value);
        let own = biquad::Setting {
            frequency,
            detune,
            q,
            gain,
        };
        let kind = biquad_kind(call.interpreter.store, setting(call.mem, this, set::TYPE));
        let weights = own.weights(kind, rate);
        responds(call, |frequency| biquad::response(weights, frequency, rate))
    }),
];
pub const IIR: &[Built] = &[
    new!(iir),
    does("getFrequencyResponse", |call| {
        let this = this_of(call);
        let rate = context_of(call.mem, this).rate as f32;
        let weights = iir_weights(call.mem, this);
        responds(call, |frequency| weights.response(frequency, rate))
    }),
];
pub const SHAPER: &[Built] = &[
    new!(shaper),
    attribute(
        "curve",
        |call| {
            let curve = setting(call.mem, this_of(call), set::CURVE);
            if curve == Value::NULL {
                return Ok(Value::NULL);
            }
            let all: Vec<f32> = floats_of(call.mem, curve);
            let element = renderer_js::bytes::Element::Float32;
            let r = call
                .interpreter
                .typed_array_of(call.mem, element, all.len() as u32);
            buffer::write(call.mem, Value::object(r), 0, &all);
            Ok(Value::object(r))
        },
        |call| {
            let (this, v) = (this_of(call), call.given(0));
            sets_curve(call, this, v)?;
            Ok(Value::UNDEFINED)
        },
    ),
    told!("oversample", set::OVERSAMPLE, |call, r, v| {
        put(call.mem, r, set::OVERSAMPLE, v);
        Ok(())
    }),
];
pub const COMPRESSOR: &[Built] = &[
    new!(compressor),
    dial!("threshold", 0),
    dial!("knee", 1),
    dial!("ratio", 2),
    dial!("attack", 3),
    dial!("release", 4),
    does("reduction", |call| {
        Ok(setting(call.mem, this_of(call), set::REDUCTION))
    }),
];
pub const CONVOLVER: &[Built] = &[
    new!(convolver),
    told!("buffer", set::BUFFER, sets_room),
    told!("normalize", set::NORMALIZE, |call, r, v| {
        put(call.mem, r, set::NORMALIZE, v);
        Ok(())
    }),
];
pub const OSCILLATOR: &[Built] = &[
    new!(oscillator),
    dial!("frequency", 0),
    dial!("detune", 1),
    told!("type", set::TYPE, |call, r, v| {
        if is_word(call, v, "custom") {
            let why = "'type' cannot be set directly to 'custom'.  Use setPeriodicWave() to create a custom Oscillator type.";
            return Err(refuse(call, "InvalidStateError", why));
        }
        put(call.mem, r, set::TYPE, v);
        put(call.mem, r, set::WAVE, Value::HOLE);
        Ok(())
    }),
    does("setPeriodicWave", |call| {
        let (this, wave) = (this_of(call), call.given(0));
        let custom = word(call, "custom");
        put(call.mem, this, set::TYPE, custom);
        put(call.mem, this, set::WAVE, wave);
        Ok(Value::UNDEFINED)
    }),
];
pub const CONSTANT: &[Built] = &[new!(constant), dial!("offset", 0)];
pub const PLAYER: &[Built] = &[
    new!(player),
    dial!("playbackRate", 0),
    dial!("detune", 1),
    told!("buffer", set::BUFFER, sets_buffer),
    told!("loop", set::LOOP, |call, r, v| loops(call, r, set::LOOP, v)),
    told!("loopStart", set::LOOP_START, |call, r, v| loops(
        call,
        r,
        set::LOOP_START,
        v
    )),
    told!("loopEnd", set::LOOP_END, |call, r, v| loops(
        call,
        r,
        set::LOOP_END,
        v
    )),
    steps("start", 1, starts),
];

fn loops(call: &mut Call<'_, '_>, r: Ref<Object>, at: u32, v: Value) -> Result<(), Stop> {
    put(call.mem, r, at, v);
    let context = unit(call.mem, r).context;
    render::wakes(call.interpreter, call.mem, context);
    Ok(())
}

pub const ANALYSER: &[Built] = &[
    new!(analyser),
    told!("fftSize", set::SIZE, |call, r, v| sets_size(
        call,
        r,
        of_number(v)
    )),
    does("frequencyBinCount", |call| {
        Ok(Value::number(
            number(call.mem, this_of(call), set::SIZE) / 2.0,
        ))
    }),
    told!("minDecibels", set::LEAST, |call, r, v| {
        let most = number(call.mem, r, set::MOST);
        if of_number(v) >= most {
            let why = over("minDecibels", of_number(v), most);
            return Err(refuse(call, "IndexSizeError", &why));
        }
        put(call.mem, r, set::LEAST, v);
        Ok(())
    }),
    told!("maxDecibels", set::MOST, |call, r, v| {
        let least = number(call.mem, r, set::LEAST);
        if of_number(v) <= least {
            let why = under("maxDecibels", of_number(v), least);
            return Err(refuse(call, "IndexSizeError", &why));
        }
        put(call.mem, r, set::MOST, v);
        Ok(())
    }),
    told!("smoothingTimeConstant", set::SMOOTH, |call, r, v| {
        sets_smooth(call, r, of_number(v))
    }),
    steps("getFloatFrequencyData", 1, |s| {
        render::hears(s, render::Hears::Loud)
    }),
    steps("getByteFrequencyData", 1, |s| {
        render::hears(s, render::Hears::LoudBytes)
    }),
    steps("getFloatTimeDomainData", 1, |s| {
        render::hears(s, render::Hears::Wave)
    }),
    steps("getByteTimeDomainData", 1, |s| {
        render::hears(s, render::Hears::WaveBytes)
    }),
];
pub const MERGER: &[Built] = &[new!(|call: &mut Call<'_, '_>, with| ways(
    call,
    with,
    sort::MERGER
))];
pub const SPLITTER: &[Built] = &[new!(|call: &mut Call<'_, '_>, with| ways(
    call,
    with,
    sort::SPLITTER
))];
pub const STEREO: &[Built] = &[new!(stereo), dial!("pan", 0)];

/// setPosition ( x, y, z ), setOrientation ( … ) and what is like them, which write the values of parameters from one on.
fn places(call: &mut Call<'_, '_>, from: u32) -> Result<Value, Stop> {
    let this = this_of(call);
    for i in 0..call.arguments.len() as u32 {
        let v = call.number(i as usize);
        sets_dial(call.mem, param_at(call.mem, this, from + i), v);
    }
    Ok(Value::UNDEFINED)
}

macro_rules! place {
    ($name:literal, $at:expr) => {
        told!($name, $at, |call, r, v| sets_place(
            call,
            r,
            $at,
            of_number(v)
        ))
    };
}

pub const PANNER: &[Built] = &[
    new!(panner),
    dial!("positionX", 0),
    dial!("positionY", 1),
    dial!("positionZ", 2),
    dial!("orientationX", 3),
    dial!("orientationY", 4),
    dial!("orientationZ", 5),
    told!("panningModel", set::MODEL, |call, r, v| {
        put(call.mem, r, set::MODEL, v);
        Ok(())
    }),
    told!("distanceModel", set::DISTANCE, |call, r, v| {
        put(call.mem, r, set::DISTANCE, v);
        Ok(())
    }),
    place!("refDistance", set::NEAR),
    place!("maxDistance", set::FAR),
    place!("rolloffFactor", set::ROLLOFF),
    place!("coneInnerAngle", set::INNER),
    place!("coneOuterAngle", set::OUTER),
    place!("coneOuterGain", set::OUTER_GAIN),
    does("setPosition", |call| places(call, 0)),
    does("setOrientation", |call| places(call, 3)),
];
pub const LISTENER: &[Built] = &[
    dial!("positionX", 0),
    dial!("positionY", 1),
    dial!("positionZ", 2),
    dial!("forwardX", 3),
    dial!("forwardY", 4),
    dial!("forwardZ", 5),
    dial!("upX", 6),
    dial!("upY", 7),
    dial!("upZ", 8),
    does("setPosition", |call| places(call, 0)),
    does("setOrientation", |call| places(call, 3)),
];
pub const SCRIPT: &[Built] = &[does("bufferSize", |call| {
    Ok(setting(call.mem, this_of(call), set::SIZE))
})];
pub const DESTINATION: &[Built] = &[does("maxChannelCount", |call| {
    let of = unit(call.mem, this_of(call));
    let is_offline = call
        .mem
        .get(of_value::<Context>(call.mem, of.context))
        .is_offline
        != 0;
    Ok(Value::number(if is_offline {
        of.count.into()
    } else {
        2.0
    }))
})];

pub fn context_of(mem: &Mem, r: Ref<Object>) -> &Context {
    mem.get(of_value::<Context>(mem, unit(mem, r).context))
}

pub fn floats_of(mem: &Mem, row: Value) -> Vec<f32> {
    let cells = *mem.get(Row::at(row)).cells;
    let cells = cells.iter(mem);
    cells
        .map(|v| v.as_number().expect("a number") as f32)
        .collect()
}

pub fn iir_weights(mem: &Mem, r: Ref<Object>) -> iir::Weights {
    let [forward, back] = [set::FORWARD, set::BACK].map(|at| {
        let cells = *mem.get(Row::at(setting(mem, r, at))).cells;
        let cells = cells.iter(mem);
        cells
            .map(|v| v.as_number().expect("a number"))
            .collect::<Vec<f64>>()
    });
    iir::Weights::new(&forward, &back)
}

pub fn biquad_kind(store: &Store, v: Value) -> biquad::Kind {
    use biquad::Kind::*;
    let name = Name(v.as_name().expect("a word"));
    match &store.text(name).to_string()[..] {
        "lowpass" => Lowpass,
        "highpass" => Highpass,
        "bandpass" => Bandpass,
        "lowshelf" => Lowshelf,
        "highshelf" => Highshelf,
        "peaking" => Peaking,
        "notch" => Notch,
        _ => Allpass,
    }
}

/// getFrequencyResponse ( frequencyHz, magResponse, phaseResponse ).
fn responds(call: &mut Call<'_, '_>, of: impl Fn(f32) -> [f32; 2]) -> Result<Value, Stop> {
    let given = [0, 1, 2].map(|i| call.given(i));
    let all = given.map(|v| buffer::floats(call.mem, v));
    let count = all[0].len() as f64;
    for (name, own) in [
        ("magResponse length", &all[1]),
        ("phaseResponse length", &all[2]),
    ] {
        if own.len() as f64 != count {
            let why = outside(name, own.len() as f64, [count, count], [true; 2]);
            return Err(refuse(call, "InvalidAccessError", &why));
        }
    }
    let found: Vec<[f32; 2]> = all[0].iter().map(|v| of(f32::from_le_bytes(*v))).collect();
    for i in 0..2 {
        let own: Vec<f32> = found.iter().map(|both| both[i]).collect();
        buffer::write(call.mem, given[i + 1], 0, &own);
    }
    Ok(Value::UNDEFINED)
}

/// §1.7 The AudioScheduledSourceNode Interface.
pub const SOURCE: &[Built] = &[steps("start", 1, starts), steps("stop", 1, stops)];

fn read_player(mem: &Mem, r: Ref<Object>) -> Player {
    let mut player = Player::default();
    let bytes = unit(mem, r).kept;
    kept(mem, bytes, |state| {
        render::head(state);
        player.state(state);
    });
    player
}

fn write_player(mem: &mut Mem, r: Ref<Object>, mut player: Player) {
    let bytes = keeps(mem, |state| {
        render::head(state);
        player.state(state);
        render::silence(state);
    });
    edit(mem, r).kept = bytes;
}

/// The schedule of a source.
pub fn playing(mem: &Mem, r: Ref<Object>) -> Schedule {
    let mut schedule = Schedule::default();
    let bytes = unit(mem, r).kept;
    kept(mem, bytes, |state| {
        render::head(state);
        schedule.state(state);
    });
    schedule
}

/// start ( when ), and start ( when, offset, duration ) of an AudioBufferSourceNode.
fn starts(s: &mut Step<'_, '_>) -> Next {
    let this = s.object(B);
    let context = unit(s.mem, this).context;
    if let Some(next) = render::lags(s, context) {
        return next;
    }
    render::is_started(s.interpreter, s.mem, context);
    if playing(s.mem, this).playing != Playing::Unscheduled {
        return exception::next(s, "InvalidStateError", "cannot call start more than once.");
    }
    let [when, offset, duration] = [0, 1, 2].map(|i| s.given(i));
    for (name, v) in [
        ("start time", when),
        ("offset", offset),
        ("duration", duration),
    ] {
        if v.as_number().is_some_and(|v| v < 0.0) {
            return is_early(s, name, v);
        }
    }
    let now = render::clock(s.mem.get(of_value::<Context>(s.mem, context))).time();
    let schedule = Schedule {
        playing: Playing::Scheduled,
        start: when.as_number().unwrap_or(0.0).max(now),
        stop: None,
    };
    if unit(s.mem, this).sort == sort::PLAYER {
        put(
            s.mem,
            this,
            set::OFFSET,
            Value::number(offset.as_number().unwrap_or(0.0)),
        );
        put(s.mem, this, set::DURATION, duration);
        let mut player = read_player(s.mem, this);
        player.schedule = schedule;
        begins(s.mem, this, &mut player);
        write_player(s.mem, this, player);
    } else {
        writes(s.mem, this, schedule);
    }
    let of = of_value::<Context>(s.mem, context);
    let started = std::mem::take(&mut s.mem.edit(of).started).push(s.mem, Value::object(this));
    s.mem.edit(of).started = started;
    render::wakes(s.interpreter, s.mem, context);
    Next::Return(Value::UNDEFINED)
}

fn is_early(s: &mut Step<'_, '_>, name: &str, v: Value) -> Next {
    let store = s.interpreter.store;
    let context = web(store).context_of(store, s.mem, s.object(A));
    let why = under(name, of_number(v), 0.0);
    s.range_error(&web(store).refusal(context, &why))
}

fn stops(s: &mut Step<'_, '_>) -> Next {
    let this = s.object(B);
    let context = unit(s.mem, this).context;
    if let Some(next) = render::lags(s, context) {
        return next;
    }
    let mut schedule = playing(s.mem, this);
    if schedule.playing == Playing::Unscheduled {
        let why = "cannot call stop without calling start first.";
        return exception::next(s, "InvalidStateError", why);
    }
    let when = s.given(0);
    if of_number(when) < 0.0 {
        return is_early(s, "stop time", when);
    }
    schedule.stop = Some(of_number(when));
    writes(s.mem, this, schedule);
    render::wakes(s.interpreter, s.mem, context);
    Next::Return(Value::UNDEFINED)
}

/// Writes the schedule where the bytes of the node have it: behind their head, the first of a source.
pub fn writes(mem: &mut Mem, r: Ref<Object>, schedule: Schedule) {
    if unit(mem, r).sort == sort::PLAYER {
        let mut player = read_player(mem, r);
        player.schedule = schedule;
        return write_player(mem, r, player);
    }
    let (mut own, mut at, mut schedule) = (Schedule::default(), 0.0, schedule);
    let is_phased = unit(mem, r).sort == sort::OSCILLATOR;
    let bytes = unit(mem, r).kept;
    kept(mem, bytes, |state| {
        render::head(state);
        own.state(state);
        if is_phased {
            state.double(&mut at);
        }
    });
    let bytes = keeps(mem, |state| {
        render::head(state);
        schedule.state(state);
        if is_phased {
            state.double(&mut at);
        }
        render::silence(state);
    });
    edit(mem, r).kept = bytes;
}

/// The members of an AudioNode.
pub const NODE: &[Built] = &[
    does("context", |call| Ok(unit(call.mem, this_of(call)).context)),
    does("numberOfInputs", |call| {
        Ok(Value::number(
            unit(call.mem, this_of(call)).inputs.len().into(),
        ))
    }),
    does("numberOfOutputs", |call| {
        Ok(Value::number(unit(call.mem, this_of(call)).outputs.into()))
    }),
    attribute(
        "channelCount",
        |call| Ok(Value::number(unit(call.mem, this_of(call)).count.into())),
        |call| {
            let (this, count) = (this_of(call), call.number(0));
            sets_count(call, this, count)?;
            Ok(Value::UNDEFINED)
        },
    ),
    attribute(
        "channelCountMode",
        |call| {
            let counting = unit(call.mem, this_of(call)).counting;
            Ok(word(call, COUNTINGS[counting as usize].0))
        },
        |call| {
            let (this, v) = (this_of(call), call.given(0));
            sets_counting(call, this, v)?;
            Ok(Value::UNDEFINED)
        },
    ),
    attribute(
        "channelInterpretation",
        |call| {
            let reading = unit(call.mem, this_of(call)).reading;
            Ok(word(call, READINGS[reading as usize].0))
        },
        |call| {
            let (this, v) = (this_of(call), call.given(0));
            sets_reading(call, this, v)?;
            Ok(Value::UNDEFINED)
        },
    ),
    steps("connect", 1, connects),
    steps("disconnect", 1, disconnects),
];

/// What `connect` and `disconnect` lead to: a node, or an AudioParam.
fn is_param(s: &Step<'_, '_>, r: Ref<Object>) -> bool {
    platform::implements(s.interpreter.store, s.mem, r, Home::AudioParam)
}

fn context_at(s: &Step<'_, '_>, r: Ref<Object>) -> Value {
    match is_param(s, r) {
        true => s.mem.get(of::<super::Dial>(s.mem, r)).context,
        false => unit(s.mem, r).context,
    }
}

fn links(
    s: &mut Step<'_, '_>,
    to: Ref<Object>,
    input: u32,
    how: impl Fn(&mut Mem, List<Value>) -> List<Value>,
) {
    if is_param(s, to) {
        let dial = of::<super::Dial>(s.mem, to);
        let links = std::mem::take(&mut s.mem.edit(dial).links);
        let links = how(s.mem, links);
        s.mem.edit(dial).links = links;
        return;
    }
    let row = unit(s.mem, to).inputs.get(s.mem, input);
    let row = Row::at(row.expect("an input"));
    let links = std::mem::take(&mut s.mem.edit(row).cells);
    let links = how(s.mem, links);
    s.mem.edit(row).cells = links;
}

/// connect ( destinationNode, output, input ) and connect ( destinationParam, output ).
fn connects(s: &mut Step<'_, '_>) -> Next {
    let (this, to) = (
        s.object(B),
        s.given(0).as_object().expect("a node or a parameter"),
    );
    let context = unit(s.mem, this).context;
    let is_param = is_param(s, to);
    let [output, input] = [1, 2].map(|i| s.given(i).as_number().unwrap_or(0.0));
    let outputs = f64::from(unit(s.mem, this).outputs);
    if output >= outputs {
        let why = format!("output index ({output}) exceeds number of outputs ({outputs}).");
        return exception::next(s, "IndexSizeError", &why);
    }
    if !is_param && input >= f64::from(unit(s.mem, to).inputs.len()) {
        let count = unit(s.mem, to).inputs.len();
        let why = format!("input index ({input}) exceeds number of inputs ({count}).");
        return exception::next(s, "IndexSizeError", &why);
    }
    if context != context_at(s, to) {
        let what = if is_param { "AudioParam" } else { "AudioNode" };
        let why = format!("cannot connect to an {what} belonging to a different audio context.");
        return exception::next(s, "InvalidAccessError", &why);
    }
    let is_mute = unit(s.mem, this).sort == sort::SCRIPT && number(s.mem, this, set::OUTS) == 0.0;
    if is_mute && !is_param {
        let why =
            "cannot connect a ScriptProcessorNode with 0 output channels to any destination node.";
        return exception::next(s, "InvalidAccessError", why);
    }
    if let Some(next) = render::lags(s, context) {
        return next;
    }
    let (output, input) = (Value::number(output), Value::number(input));
    let leads = *unit(s.mem, this).leads;
    let old: Vec<Value> = leads.iter(s.mem).collect();
    let new = [output, Value::object(to), input];
    if old.as_chunks::<3>().0.iter().all(|lead| *lead != new) {
        let leads = std::mem::take(&mut edit(s.mem, this).leads).extend(s.mem, new);
        edit(s.mem, this).leads = leads;
        let at = input.as_number().expect("a number") as u32;
        let own = [Value::object(this), output];
        links(s, to, at, |mem, links| links.extend(mem, own));
        render::wakes(s.interpreter, s.mem, context);
    }
    Next::Return(if is_param {
        Value::UNDEFINED
    } else {
        Value::object(to)
    })
}

/// disconnect ( ), and with an output, a destination, or a destination, an output and an input.
fn disconnects(s: &mut Step<'_, '_>) -> Next {
    let this = s.object(B);
    let context = unit(s.mem, this).context;
    let (first, to) = (s.given(0), s.given(0).as_object());
    let output = if to.is_some() { s.given(1) } else { first };
    let output = output.as_number();
    let input = s.given(2).as_number().filter(|_| to.is_some());
    let is_param = to.is_some_and(|to| is_param(s, to));
    if let Some(to) = to
        && context != context_at(s, to)
    {
        let of = match (is_param, output) {
            (true, None) => "an AudioParam belonging to a different audio context",
            (true, Some(_)) => "an AudioParam belonging to a different BaseAudioContext",
            _ => "an AudioNode belonging to a different audio context",
        };
        let why = format!("cannot disconnect from {of}.");
        return exception::next(s, "InvalidAccessError", &why);
    }
    let outputs = f64::from(unit(s.mem, this).outputs);
    let inputs = to.filter(|_| !is_param);
    let inputs = inputs.map_or(0.0, |to| f64::from(unit(s.mem, to).inputs.len()));
    for (name, v, count) in [
        ("output index", output, outputs),
        ("input index", input, inputs),
    ] {
        if let Some(v) = v.filter(|v| *v >= count) {
            let why = outside(name, v, [0.0, count - 1.0], [true; 2]);
            return exception::next(s, "IndexSizeError", &why);
        }
    }
    if let Some(next) = render::lags(s, context) {
        return next;
    }
    let leads: Vec<Value> = unit(s.mem, this).leads.iter(s.mem).collect();
    let is_it = |lead: &&[Value; 3]| {
        output.is_none_or(|output| lead[0] == Value::number(output))
            && to.is_none_or(|to| lead[1] == Value::object(to))
            && input.is_none_or(|input| lead[2] == Value::number(input))
    };
    let (gone, stay): (Vec<&[Value; 3]>, Vec<&[Value; 3]>) =
        leads.as_chunks::<3>().0.iter().partition(is_it);
    if gone.is_empty() && to.is_some() {
        let why = match (is_param, output, input) {
            (false, None, _) => "the given destination is not connected.".to_owned(),
            (false, Some(output), None) => {
                format!("output ({output}) is not connected to the given destination.")
            }
            (false, Some(output), Some(input)) => {
                format!(
                    "output ({output}) is not connected to the input ({input}) of the destination."
                )
            }
            (true, None, _) => "the given AudioParam is not connected.".to_owned(),
            (true, Some(output), _) => format!(
                "specified destination AudioParam and node output ({output}) are not connected."
            ),
        };
        return exception::next(s, "InvalidAccessError", &why);
    }
    let stay: Vec<Value> = stay.into_iter().flatten().copied().collect();
    let stay = List::default().extend(s.mem, stay);
    edit(s.mem, this).leads = stay;
    for [output, to, input] in gone {
        let own = [Value::object(this), *output];
        let to = to.as_object().expect("a node or a parameter");
        let at = input.as_number().expect("a number") as u32;
        links(s, to, at, |mem, links| {
            let all: Vec<Value> = links.iter(mem).collect();
            let rest = all.as_chunks::<2>().0.iter().filter(|link| **link != own);
            let rest: Vec<Value> = rest.flatten().copied().collect();
            List::default().extend(mem, rest)
        });
    }
    render::wakes(s.interpreter, s.mem, context);
    Next::Return(Value::UNDEFINED)
}

/// What a quantum of a node had for the page, by its place among those that were rendered.
pub fn place(happens: Happens) -> usize {
    match happens {
        Happens::Ends(at) | Happens::Fills(at) => at,
    }
}

/// So many frames as a quantum has, as a number.
pub const FRAMES: f64 = QUANTUM as f64;
