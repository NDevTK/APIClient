//! Web Audio API: the contexts, their nodes and what a page writes and reads of them. The crate `audio` has the sound; here is the graph,
//! which is path state, and when a piece of it is rendered.
//!
//! Residual. Not covered: `audioWorklet` with its nodes, the sources and the destination of media elements and streams, `playbackStats` and
//! `setSinkId`. The next diffs build: a realm of its own for a worklet; the samples of a `player` as a source. Absence shows as: a page that
//! asks for `createMediaElementSource` and finds none.

pub mod buffer;
pub mod context;
pub mod node;
pub mod param;
pub mod render;

use crate::member::thread;
use crate::platform;
use audio::convolver::Room;
use audio::state::State;
use audio::tools::Tools;
use audio::wave::Wave;
use renderer_heap::{List, Mem, Record, Ref, Value, record};
use renderer_js::bytes::Bytes;
use renderer_js::interpret::Interpreter;
use renderer_js::object::{Object, ObjectValue, Row, tag};
use std::collections::BTreeMap;
use std::sync::Arc;

record! {
    /// What a BaseAudioContext keeps.
    pub struct Context = 132 {
        /// One of `state`.
        state: u16,
        is_offline: u32,
        /// The page called suspend(), and no start() of a source has it run again.
        is_held: u32,
        gap: u32,
        rate: f64,
        /// How many frames were rendered, or passed where nothing could hear them.
        frame: f64,
        destination: Value,
        listener: Value,
        /// The nodes by which a page hears what is rendered: each AnalyserNode and ScriptProcessorNode.
        ears: List<Value>,
        /// The sources that were started and are not over.
        started: List<Value>,
        /// Of an offline one: the frames that it renders, the AudioBuffer they go into, the promise of startRendering(), and by turns the
        /// frame and the promise of each suspend().
        length: f64,
        target: Value,
        promise: Value,
        halts: List<Value>,
        /// Of another: when by the page's clock its first frame would have been, had it run since, and the task that looks at it next.
        begun: f64,
        task: Value,
        /// The promises of resume() that wait for the person to do something with the page.
        waits: List<Value>,
    }
}

/// §1.1 AudioContextState.
pub mod state {
    pub const SUSPENDED: u16 = 0;
    pub const RUNNING: u16 = 1;
    pub const CLOSED: u16 = 2;
    pub const NAMES: [&str; 3] = ["suspended", "running", "closed"];
}

record! {
    /// What an AudioNode keeps, and the AudioListener as far as it is one.
    pub struct Unit = 133 {
        /// Its place in `node::SORTS`.
        sort: u16,
        count: u32,
        /// Places in `node::COUNTINGS` and `node::READINGS`.
        counting: u32,
        reading: u32,
        outputs: u32,
        gap: u32,
        context: Value,
        /// Its AudioParams.
        params: List<Value>,
        /// For each input a `Row`: by turns a node and the number of its output.
        inputs: List<Value>,
        /// Where its outputs lead, by three: an output, a node or an AudioParam, and the input there.
        leads: List<Value>,
        /// What it is set to beside its parameters: `node::set`.
        settings: Ref<Row>,
        /// What it keeps from quantum to quantum, once it was rendered or started.
        kept: Ref<Bytes>,
    }
}

record! {
    /// What an AudioParam keeps.
    pub struct Dial = 134 {
        /// Its `automationRate` stays as it is.
        is_fixed: u16,
        gap: u32,
        context: Value,
        /// Of its node and its own, as Chrome 159's messages say it.
        name: Value,
        /// By turns a node and the number of its output.
        links: List<Value>,
        kept: Ref<Bytes>,
    }
}

record! {
    /// What an AudioBuffer keeps.
    pub struct Sound = 135 {
        gap: u16,
        length: u32,
        rate: f64,
        /// A Float32Array for each channel.
        channels: List<Value>,
    }
}

/// What follows from numbers alone, kept to make it once.
#[derive(Default)]
pub struct Made {
    pub tools: Tools,
    /// By the rate and the shape, or the numbers of a PeriodicWave.
    waves: BTreeMap<Vec<u32>, Arc<Wave>>,
    /// The spectra of a convolver's buffer, by its samples.
    rooms: BTreeMap<Vec<u32>, Arc<Room>>,
}

fn made<'a>(interpreter: &'a mut Interpreter<'_>) -> &'a mut Made {
    &mut thread(interpreter).audio
}

/// The record of an object of one of these interfaces.
pub fn of<T: Record>(mem: &Mem, r: Ref<Object>) -> Ref<T> {
    let state = platform::state(mem, r).as_handle::<{ tag::STATE }, T>();
    state.expect("an object of the interface has its record")
}

pub fn of_value<T: Record>(mem: &Mem, v: Value) -> Ref<T> {
    of(mem, v.as_object().expect("an object"))
}

/// What `state` writes, as bytes of the path.
pub fn keeps(mem: &mut Mem, state: impl FnOnce(&mut State<'_>)) -> Ref<Bytes> {
    let mut out = Vec::new();
    state(&mut State::Out(&mut out));
    let count = out.len() as u32;
    out.resize(out.len().next_multiple_of(8), 0);
    let words = out.as_chunks::<8>().0.iter();
    let words = words.map(|word| u64::from_le_bytes(*word)).collect();
    Bytes::of_words(mem, count, words)
}

/// Reads what `keeps` wrote. Nothing where nothing was kept.
pub fn kept(mem: &Mem, bytes: Ref<Bytes>, state: impl FnOnce(&mut State<'_>)) {
    let Some(bytes) = bytes.some() else {
        return;
    };
    let words = mem.get(bytes).words();
    let all: Vec<u8> = words.iter(mem).flat_map(u64::to_le_bytes).collect();
    state(&mut State::In(&all));
}

/// How Chrome 159 says that a number is not in a range, whose ends belong to it or not.
pub fn outside(name: &str, v: f64, [from, to]: [f64; 2], [has_from, has_to]: [bool; 2]) -> String {
    let (open, close) = (
        if has_from { '[' } else { '(' },
        if has_to { ']' } else { ')' },
    );
    let [v, from, to] = [v, from, to].map(shown);
    format!("The {name} provided ({v}) is outside the range {open}{from}, {to}{close}.")
}

pub fn under(name: &str, v: f64, least: f64) -> String {
    let [v, least] = [v, least].map(shown);
    format!("The {name} provided ({v}) is less than the minimum bound ({least}).")
}

pub fn over(name: &str, v: f64, most: f64) -> String {
    let [v, most] = [v, most].map(shown);
    format!("The {name} provided ({v}) is greater than the maximum bound ({most}).")
}

/// A number with six digits at most, as `%g` of C has it.
pub fn shown(v: f64) -> String {
    if v == 0.0 || !v.is_finite() {
        return v.to_string();
    }
    let written = format!("{v:.5e}");
    let (digits, exponent) = written.split_once('e').expect("it has an exponent");
    let exponent: i32 = exponent.parse().expect("a number");
    let plain = |text: &str| match text.contains('.') {
        true => text.trim_end_matches('0').trim_end_matches('.').to_owned(),
        false => text.to_owned(),
    };
    if (-4..6).contains(&exponent) {
        return plain(&format!("{v:.*}", (5 - exponent) as usize));
    }
    let sign = if exponent < 0 { '-' } else { '+' };
    format!("{}e{sign}{:02}", plain(digits), exponent.abs())
}
