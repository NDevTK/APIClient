//! §2.6 Rendering an Audio Graph: what of the path's records the crate `audio` is given for some quanta, and what it leaves there.
//!
//! A context without a page that hears it, by an AnalyserNode or a ScriptProcessorNode, renders nothing: its clock goes on, and its sources
//! end when they would. No device plays it.
//!
//! Residual. Not covered: `reduction` of a DynamicsCompressorNode in such a context, which stays 0; and an impulse response, whose
//! spectra are made in one piece. The next diffs build: the compressor as one more by which a page hears; and `Room::step` between two
//! steps of the machine. Absence shows as: a meter of a mastering tool that does not move, and a long step where a convolver gets a buffer
//! of minutes.

use super::node::{self, FRAMES, set, sort, unit};
use super::{
    Context, Dial, Made, Sound, Unit, buffer, keeps, kept, made, of, of_value, param, state,
};
use crate::event;
use crate::member::web;
use crate::platform;
use crate::{tasks, window};
use audio::analyser::Analyser;
use audio::bus::{Bus, QUANTUM};
use audio::compressor::Compressor;
use audio::convolver::{Convolver, Room};
use audio::delay::Delay;
use audio::graph::{Control, Graph, Happens, Kind, Link, Node};
use audio::iir;
use audio::panner::{Fades, Setting};
use audio::param::Clock;
use audio::script::Script;
use audio::shaper::Oversample;
use audio::source::{Loop, Player, Playing, Schedule};
use audio::state::State;
use audio::tools::Tools;
use audio::wave::{Making, Shape, Wave};
use renderer_base::hash::Seeded;
use renderer_heap::{Cells, List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, D, Machine, Next, OWN, Step};
use renderer_js::object::{Object, ObjectValue, Row};
use renderer_js::store::{Name, Store};
use std::collections::HashSet;
use std::sync::Arc;

/// How many units of work a quantum of one node is, about.
const COST: u64 = 16;
/// How much is rendered at once at least, and how many times what it costs to begin.
const PIECE: u64 = 1 << 16;
const SHARE: u64 = 4;

pub fn clock(of: &Context) -> Clock {
    Clock {
        frame: of.frame as u64,
        sample_rate: of.rate,
        quantum: QUANTUM,
    }
}

impl Context {
    /// Whether no page can hear what it renders.
    pub fn is_unheard(&self) -> bool {
        self.is_offline == 0 && self.ears.is_empty()
    }

    fn is_live(&self) -> bool {
        self.is_offline == 0 && self.state == state::RUNNING
    }
}

/// The frame that a context has come to by the page's clock: that which is rendered next.
fn due(interpreter: &Interpreter<'_>, mem: &Mem, of: &Context) -> f64 {
    if !of.is_live() {
        return of.frame;
    }
    let gone = (tasks::now(interpreter, mem) - of.begun) * of.rate / 1000.0;
    ((gone / FRAMES).floor() * FRAMES).max(of.frame)
}

/// `currentTime`.
pub fn time(interpreter: &Interpreter<'_>, mem: &Mem, context: Value) -> f64 {
    let of = mem.get(of_value::<Context>(mem, context));
    due(interpreter, mem, of) / of.rate
}

/// Has a context that runs come to where the page's clock is, before a member does what it does at its stage 0.
pub fn lags(s: &mut Step<'_, '_>, context: Value) -> Option<Next> {
    let of = s.mem.get(of_value::<Context>(s.mem, context));
    if s.stage() != 0 || due(s.interpreter, s.mem, of) <= of.frame {
        return None;
    }
    let machine = web(s.interpreter.store).render_audio;
    // The cell of `new.target`, which no member of these has.
    Some(s.run(machine, [context], D, 0))
}

/// Has the page's clock look at a context again once one of its sources may be over, or a ScriptProcessorNode has its buffer full.
pub fn wakes(interpreter: &mut Interpreter<'_>, mem: &mut Mem, context: Value) {
    let r = of_value::<Context>(mem, context);
    let waiting = std::mem::replace(&mut mem.edit(r).task, Value::HOLE);
    tasks::cancel(mem, waiting, 0);
    let of = mem.get(r);
    if !of.is_live() {
        return;
    }
    let mut next: Option<f64> = None;
    let mut sooner = |at: f64| next = Some(next.map_or(at, |next| next.min(at)));
    for source in Vec::from_iter(of.started.iter(mem)) {
        let source = source.as_object().expect("a source");
        let schedule = node::playing(mem, source);
        let ends = match unit(mem, source).sort {
            sort::PLAYER => ends_at(mem, source, schedule),
            _ => schedule.stop,
        };
        if let Some(ends) = ends {
            // Never at once again, where it plays slower than was thought.
            sooner((ends * of.rate).max(of.frame) + 3.0 * FRAMES);
        }
    }
    for ear in Vec::from_iter(of.ears.iter(mem)) {
        let ear = ear.as_object().expect("a node");
        let own = unit(mem, ear);
        let is_fed = own
            .inputs
            .iter(mem)
            .any(|row| !mem.get(Row::at(row)).cells.is_empty());
        if own.sort == sort::SCRIPT && (is_fed || !own.leads.is_empty()) {
            let size = node::number(mem, ear, set::SIZE);
            sooner(((of.frame / size).floor() + 1.0) * size);
        }
    }
    let Some(next) = next else {
        return;
    };
    let (begun, rate) = (of.begun, of.rate);
    let delay = begun + next * 1000.0 / rate - tasks::now(interpreter, mem);
    let machine = web(interpreter.store).render_audio;
    let task = tasks::queue_later(interpreter, mem, machine, [context], delay.max(0.0) + 0.01);
    mem.edit(r).task = task;
}

/// When a buffer source is over, as far as its speed says it now.
fn ends_at(mem: &Mem, r: Ref<Object>, schedule: Schedule) -> Option<f64> {
    let is_loop = node::setting(mem, r, set::LOOP) == Value::TRUE;
    let said = node::setting(mem, r, set::DURATION).as_number();
    let sound = node::setting(mem, r, set::BUFFER).as_object();
    let whole = sound.map(|sound| {
        let of = mem.get(of::<Sound>(mem, sound));
        f64::from(of.length) / of.rate
    });
    let own = said
        .or(whole.filter(|_| !is_loop))
        .filter(|_| sound.is_some());
    let speed = param::read(mem, node::param_at(mem, r, 0)).value;
    let speed = f64::from(speed.abs()).max(1e-3);
    let ends = own.map(|own| schedule.start + own / speed);
    match (ends, schedule.stop) {
        (Some(ends), Some(stop)) => Some(ends.min(stop)),
        (ends, stop) => ends.or(stop),
    }
}

/// What the bytes of a node begin with, before those of its kind: until when it had input, and how many channels its output has.
pub fn head(state: &mut State<'_>) {
    let (mut heard, mut outputs) = (0.0, vec![1_usize]);
    state.double(&mut heard);
    state.all(&mut outputs, || 1, |own, state| state.size(own));
}

/// What they end with: one output of one silent channel.
pub fn silence(state: &mut State<'_>) {
    let mut bus = Bus::silent(1);
    bus.channels.iter_mut().for_each(|own| own.state(state));
}

/// The nodes that a graph has, each once: what is heard, what hears, and all that leads there.
fn reached(mem: &Mem, of: &Context) -> Vec<Ref<Object>> {
    let ends = [of.destination, of.listener].into_iter();
    let mut found: Vec<Ref<Object>> = ends.map(|v| v.as_object().expect("a node")).collect();
    found.extend(of.ears.iter(mem).filter_map(ObjectValue::as_object));
    let mut seen: HashSet<Ref<Object>, Seeded> = found.iter().copied().collect();
    let mut at = 0;
    while let Some(r) = found.get(at).copied() {
        at += 1;
        let own = unit(mem, r);
        let mut links: Vec<Value> = Vec::new();
        for row in own.inputs.iter(mem) {
            links.extend(mem.get(Row::at(row)).cells.iter(mem));
        }
        for dial in own.params.iter(mem) {
            links.extend(mem.get(of_value::<Dial>(mem, dial)).links.iter(mem));
        }
        for link in links.as_chunks::<2>().0 {
            let from = link[0].as_object().expect("a node");
            if seen.insert(from) {
                found.push(from);
            }
        }
    }
    found
}

fn links(mem: &Mem, all: &[Ref<Object>], cells: Cells<Value>) -> Vec<Link> {
    let cells: Vec<Value> = cells.iter(mem).collect();
    let link = |link: &[Value; 2]| {
        let from = link[0].as_object().expect("a node");
        let node = all.iter().position(|r| *r == from);
        Link {
            node: node.expect("it was reached"),
            output: link[1].as_number().expect("a number") as usize,
        }
    };
    cells.as_chunks::<2>().0.iter().map(link).collect()
}

/// The word that a node is set to.
fn word(store: &Store, v: Value) -> String {
    let name = Name(v.as_name().expect("a word"));
    store.text(name).to_string()
}

impl Made {
    /// The tables of an oscillator, which are made where nobody asked for them before.
    fn wave(&mut self, key: Vec<u32>, making: impl FnOnce() -> Making) -> Arc<Wave> {
        let new = || {
            let mut making = making();
            loop {
                if let Some(wave) = making.step() {
                    return Arc::new(wave);
                }
            }
        };
        self.waves.entry(key).or_insert_with(new).clone()
    }

    fn room(&mut self, channels: &[Vec<f32>], rate: f32, is_even: bool) -> Arc<Room> {
        let mut key = vec![rate.to_bits(), is_even.into(), channels.len() as u32];
        key.extend(channels.iter().flatten().map(|v| v.to_bits()));
        if let Some(room) = self.rooms.get(&key) {
            return room.clone();
        }
        let channels: Vec<&[f32]> = channels.iter().map(Vec::as_slice).collect();
        let mut room = Room::new(&channels, rate, is_even);
        while !room.step(&mut self.tools) {}
        let room = Arc::new(room);
        // One at a time is as many as pages have.
        self.rooms.clear();
        self.rooms.insert(key, room.clone());
        room
    }
}

/// The samples that sources of a graph play, by the place of each, and how many there are.
type Samples = Vec<Vec<Vec<[u8; 4]>>>;

fn sounds(mem: &Mem, all: &[Ref<Object>]) -> (Samples, u64) {
    let mut count = 0;
    let of = |r: &Ref<Object>| {
        let own = unit(mem, *r);
        let is_one = matches!(own.sort, sort::PLAYER | sort::CONVOLVER);
        let buffer = is_one.then(|| node::setting(mem, *r, set::BUFFER));
        let buffer = buffer.and_then(ObjectValue::as_object);
        let samples = buffer.map_or(Vec::new(), |buffer| buffer::samples(mem, buffer));
        count += samples.iter().map(Vec::len).sum::<usize>() as u64;
        samples
    };
    let samples = all.iter().map(of).collect();
    (samples, count)
}

/// What a node is to the crate `audio`.
fn kind<'a>(
    (store, mem, own): (&Store, &Mem, &mut Made),
    r: Ref<Object>,
    rate: f32,
    samples: &'a [Vec<[u8; 4]>],
) -> Kind<'a> {
    let (setting, number) = (
        |at| node::setting(mem, r, at),
        |at| node::number(mem, r, at),
    );
    match unit(mem, r).sort {
        sort::DESTINATION => Kind::Destination,
        sort::LISTENER => Kind::Listener,
        sort::GAIN => Kind::Gain,
        sort::DELAY => {
            let longest = number(set::LONGEST);
            Kind::Delay {
                longest,
                delay: Delay::new(1, longest, rate),
            }
        }
        sort::BIQUAD => Kind::Biquad {
            kind: node::biquad_kind(store, setting(set::TYPE)),
            filters: Vec::new(),
            last: None,
            tail: 0.0,
        },
        sort::IIR => {
            let weights = node::iir_weights(mem, r);
            let back = *mem.get(Row::at(setting(set::BACK))).cells;
            let back: Vec<f64> = back.iter(mem).filter_map(Value::as_number).collect();
            Kind::Iir {
                tail: weights.tail(rate, iir::is_stable(&back)),
                weights,
                filters: Vec::new(),
            }
        }
        sort::SHAPER => Kind::Shaper {
            curve: match setting(set::CURVE) {
                Value::NULL => Vec::new(),
                curve => node::floats_of(mem, curve),
            },
            oversample: match &word(store, setting(set::OVERSAMPLE))[..] {
                "2x" => Oversample::Twice,
                "4x" => Oversample::FourTimes,
                _ => Oversample::None,
            },
            shapers: Vec::new(),
        },
        sort::COMPRESSOR => Kind::Compressor(Box::new(Compressor::new(rate))),
        sort::CONVOLVER => {
            let of = |own: &Vec<[u8; 4]>| own.iter().map(|v| f32::from_le_bytes(*v)).collect();
            let channels: Vec<Vec<f32>> = samples.iter().map(of).collect();
            let is_there = channels
                .first()
                .is_some_and(|own: &Vec<f32>| !own.is_empty());
            let is_even = setting(set::IS_EVEN) == Value::TRUE;
            let room = is_there.then(|| own.room(&channels, rate, is_even));
            let none = Room::new(&[&[0.0]], rate, false);
            Kind::Convolver {
                convolver: Convolver::new(room.as_deref().unwrap_or(&none)),
                room,
            }
        }
        sort::OSCILLATOR => Kind::Oscillator {
            schedule: Schedule::default(),
            wave: wave((store, mem, own), r, rate),
            at: 0.0,
        },
        sort::CONSTANT => Kind::Constant(Schedule::default()),
        sort::PLAYER => {
            let mut player = Player::default();
            player.again = Loop {
                is_on: setting(set::LOOP) == Value::TRUE,
                start: number(set::LOOP_START),
                end: number(set::LOOP_END),
            };
            player.duration = setting(set::DURATION).as_number();
            let sound = setting(set::BUFFER).as_object().map(|sound| {
                let of = mem.get(of::<Sound>(mem, sound));
                audio::source::Sound {
                    channels: samples.iter().map(Vec::as_slice).collect(),
                    length: of.length as usize,
                    rate: of.rate as f32,
                }
            });
            Kind::Player {
                player: Box::new(player),
                sound,
            }
        }
        sort::ANALYSER => {
            let size = number(set::SIZE) as usize;
            Kind::Analyser(Box::new(Analyser::new(size)))
        }
        sort::MERGER => Kind::Merger,
        sort::SPLITTER => Kind::Splitter,
        sort::STEREO => Kind::Stereo,
        sort::PANNER => Kind::Panner(Setting {
            fades: match &word(store, setting(set::DISTANCE))[..] {
                "linear" => Fades::Linear,
                "exponential" => Fades::Exponential,
                _ => Fades::Inverse,
            },
            near: number(set::NEAR),
            far: number(set::FAR),
            rolloff: number(set::ROLLOFF),
            cone: [set::INNER, set::OUTER, set::OUTER_GAIN].map(number),
        }),
        sort::SCRIPT => {
            let [size, ins, outs] = [set::SIZE, set::INS, set::OUTS].map(|at| number(at) as usize);
            Kind::Script(Box::new(Script::new(size, ins, outs)))
        }
        _ => unreachable!("a kind of node"),
    }
}

fn wave((store, mem, own): (&Store, &Mem, &mut Made), r: Ref<Object>, rate: f32) -> Arc<Wave> {
    let custom = node::setting(mem, r, set::WAVE).as_object();
    if let Some(custom) = custom {
        let cells = *mem.get(Row::at(platform::state(mem, custom))).cells;
        let part = |i| node::floats_of(mem, cells.get(mem, i).expect("a part"));
        let (real, imag) = (part(0), part(1));
        let is_kept = cells.get(mem, 2) == Some(Value::TRUE);
        let mut key = vec![rate.to_bits(), 4 + u32::from(is_kept)];
        key.extend(real.iter().chain(&imag).map(|v| v.to_bits()));
        return own.wave(key, || Making::new(rate, [&real, &imag], is_kept));
    }
    let (number, shape) = match &word(store, node::setting(mem, r, set::TYPE))[..] {
        "square" => (1, Shape::Square),
        "sawtooth" => (2, Shape::Sawtooth),
        "triangle" => (3, Shape::Triangle),
        _ => (0, Shape::Sine),
    };
    own.wave(vec![rate.to_bits(), number], || Making::of(rate, shape))
}

/// The graph as it stands.
fn graph<'a>(
    (store, mem, own): (&Store, &Mem, &mut Made),
    of: &Context,
    all: &[Ref<Object>],
    samples: &'a Samples,
) -> Graph<'a> {
    let rate = of.rate as f32;
    let nodes = all.iter().zip(samples).map(|(r, samples)| {
        let unit = unit(mem, *r);
        let inputs = unit.inputs.iter(mem);
        let inputs = inputs.map(|row| links(mem, all, *mem.get(Row::at(row)).cells));
        let controls = unit.params.iter(mem).map(|dial| {
            let r = dial.as_object().expect("a parameter");
            Control {
                param: param::read(mem, r),
                links: links(mem, all, *mem.get(super::of::<Dial>(mem, r)).links),
            }
        });
        let outputs = match unit.sort {
            sort::DESTINATION => 1,
            _ => unit.outputs as usize,
        };
        Node {
            inputs: inputs.collect(),
            controls: controls.collect(),
            kind: kind((store, mem, own), *r, rate, samples),
            count: unit.count as usize,
            counting: node::COUNTINGS[unit.counting as usize].1,
            reading: node::READINGS[unit.reading as usize].1,
            outputs: vec![1; outputs],
            heard: 0.0,
        }
    });
    let nodes = nodes.collect();
    let mut graph = Graph::new(clock(of), nodes);
    for (i, r) in all.iter().enumerate() {
        kept(mem, unit(mem, *r).kept, |state| graph.state(i, state));
    }
    graph
}

/// Has a context come to the frame it is to be at: that of the page's clock, the next where an offline one is suspended, or its end. `A`:
/// the context, and in `B` true where all is rendered and the page is to hear of it.
pub fn renders(s: &mut Step<'_, '_>) -> Next {
    const GOT: usize = OWN;
    /// The ScriptProcessorNode whose event is under way, and that.
    const NODE: usize = OWN + 1;
    const EVENT: usize = OWN + 2;
    const HEARD: i32 = 1;
    const DONE: i32 = 2;
    const TOLD: i32 = 3;
    let context = s.at(A);
    let r = of_value::<Context>(s.mem, context);
    match s.stage() {
        HEARD => {
            let (node, event) = (s.object(NODE), s.object(EVENT));
            takes(s.mem, node, event);
            let of = s.mem.edit(r);
            of.frame += if of.is_offline != 0 { FRAMES } else { 0.0 };
            return s.to(0);
        }
        DONE => {
            let buffer = s.mem.get(r).target;
            turns(s.interpreter, s.mem, context, state::CLOSED);
            let given = [("renderedBuffer", buffer)];
            let home = Home::OfflineAudioCompletionEvent;
            let new = event::create(s.interpreter, s.mem, home, "complete", 0, &given);
            let outside = Value::int(crate::target::OUTSIDE);
            let given = [Value::object(new), context, outside];
            return s.run(web(s.interpreter.store).dispatch, given, GOT, TOLD);
        }
        TOLD => return Next::Return(Value::UNDEFINED),
        _ if s.at(B) == Value::TRUE => {
            let of = s.mem.get(r);
            let given = [of.promise, of.target, Value::FALSE];
            return s.run(Machine::Settle, given, GOT, DONE);
        }
        _ => {}
    }
    let of = s.mem.get(r);
    if of.state != state::RUNNING {
        return Next::Return(Value::UNDEFINED);
    }
    let halt = of.halts.get(s.mem, 0).and_then(Value::as_number);
    let to = match of.is_offline != 0 {
        true => halt.unwrap_or(f64::MAX).min(of.length),
        false => due(s.interpreter, s.mem, of),
    };
    if of.frame >= to {
        if of.is_offline == 0 {
            wakes(s.interpreter, s.mem, context);
            return Next::Return(Value::UNDEFINED);
        }
        if halt.is_some_and(|halt| halt <= of.frame) && of.frame < of.length {
            let halts = *of.halts;
            let promise = halts.get(s.mem, 1).expect("each has its promise");
            let rest: Vec<Value> = halts.iter(s.mem).skip(2).collect();
            let rest = List::default().extend(s.mem, rest);
            s.mem.edit(r).halts = rest;
            turns(s.interpreter, s.mem, context, state::SUSPENDED);
            s.interpreter.fulfil(s.mem, promise, Value::UNDEFINED);
            return Next::Return(Value::UNDEFINED);
        }
        let machine = web(s.interpreter.store).render_audio;
        tasks::queue(s.interpreter, s.mem, machine, [context, Value::TRUE]);
        return Next::Return(Value::UNDEFINED);
    }
    if of.is_unheard() {
        s.mem.edit(r).frame = to;
        past(s, context, &[]);
        return Next::More;
    }
    let all = reached(s.mem, of);
    match piece(s, context, &all, to) {
        Some(node) => hears_script(s, context, node, (NODE, EVENT, GOT), HEARD),
        None => Next::More,
    }
}

/// Renders some quanta, and says which ScriptProcessorNode has something for the page.
fn piece(
    s: &mut Step<'_, '_>,
    context: Value,
    all: &[Ref<Object>],
    to: f64,
) -> Option<Ref<Object>> {
    let r = of_value::<Context>(s.mem, context);
    let store: &Store = s.interpreter.store;
    let mut own = std::mem::take(made(s.interpreter));
    let of = s.mem.get(r);
    let (samples, count) = sounds(s.mem, all);
    let mut graph = graph((store, s.mem, &mut own), of, all, &samples);
    let begins = count + 256 * all.len() as u64;
    let (from, target) = (of.frame, of.target.as_object());
    let mut out: Vec<Vec<f32>> = Vec::new();
    let mut spent = 0;
    let mut happened = Vec::new();
    while (graph.clock.frame as f64) < to && spent < PIECE.max(SHARE * begins) {
        happened.extend(graph.step(&mut own.tools));
        spent += COST * all.len() as u64;
        if target.is_some() {
            let heard = graph.heard();
            out.resize(heard.len(), Vec::new());
            for (out, own) in out.iter_mut().zip(&heard.channels) {
                out.extend(own.read());
            }
        }
        if happened.iter().any(|of| matches!(of, Happens::Fills(_))) {
            break;
        }
    }
    s.work.charge(begins + spent);
    let frame = graph.clock.frame as f64;
    for (i, node) in all.iter().enumerate() {
        let bytes = keeps(s.mem, |state| graph.state(i, state));
        let unit = of_unit(s.mem, *node);
        s.mem.edit(unit).kept = bytes;
        let params: Vec<Value> = s.mem.get(unit).params.iter(s.mem).collect();
        for (dial, control) in params.into_iter().zip(&mut graph.nodes[i].controls) {
            let dial = dial.as_object().expect("a parameter");
            param::write(s.mem, dial, &mut control.param);
        }
        if let Kind::Compressor(own) = &graph.nodes[i].kind {
            node::put(
                s.mem,
                *node,
                set::REDUCTION,
                Value::number(own.metering.into()),
            );
        }
    }
    drop(graph);
    *made(s.interpreter) = own;
    s.mem.edit(r).frame = frame;
    if let Some(target) = target {
        let channels: Vec<Value> = s
            .mem
            .get(super::of::<Sound>(s.mem, target))
            .channels
            .iter(s.mem)
            .collect();
        for (channel, out) in channels.into_iter().zip(&out) {
            buffer::write(s.mem, channel, from as u32, out);
        }
    }
    past(s, context, all);
    let fills = happened.iter().find(|of| matches!(of, Happens::Fills(_)));
    fills.map(|of| all[node::place(*of)])
}

fn of_unit(mem: &Mem, r: Ref<Object>) -> Ref<Unit> {
    super::of(mem, r)
}

/// §1.7: fires `ended` at each source that is over by now, be it by what was rendered, of those in `all`, or by the clock.
fn past(s: &mut Step<'_, '_>, context: Value, all: &[Ref<Object>]) {
    let r = of_value::<Context>(s.mem, context);
    let started: Vec<Value> = s.mem.get(r).started.iter(s.mem).collect();
    let clock = clock(s.mem.get(r));
    let mut stay = Vec::new();
    for v in started.iter().copied() {
        let source = v.as_object().expect("a source");
        let schedule = node::playing(s.mem, source);
        let is_over = match all.contains(&source) {
            true => schedule.playing == Playing::Finished,
            false if unit(s.mem, source).sort == sort::PLAYER => {
                let ends = ends_at(s.mem, source, schedule);
                ends.is_some_and(|ends| clock.time() > ends + 2.0 * FRAMES / clock.sample_rate)
            }
            false => schedule.is_past(clock),
        };
        if !is_over {
            stay.push(v);
            continue;
        }
        let over = Schedule {
            playing: Playing::Finished,
            ..schedule
        };
        node::writes(s.mem, source, over);
        let kind = Value::name(s.interpreter.store.name("ended").0);
        let fire = web(s.interpreter.store).fire;
        tasks::queue(s.interpreter, s.mem, fire, [v, kind]);
    }
    if stay.len() != started.len() {
        let stay = List::default().extend(s.mem, stay);
        s.mem.edit(r).started = stay;
    }
}

/// A context is in another state, which its `statechange` tells in a task.
pub fn turns(interpreter: &mut Interpreter<'_>, mem: &mut Mem, context: Value, to: u16) {
    let r = of_value::<Context>(mem, context);
    if mem.get(r).state == to || mem.get(r).state == state::CLOSED {
        return;
    }
    mem.edit(r).state = to;
    let kind = Value::name(interpreter.store.name("statechange").0);
    let fire = web(interpreter.store).fire;
    tasks::queue(interpreter, mem, fire, [context, kind]);
}

/// What a script processor keeps, read or written.
fn with_script<R>(
    mem: &mut Mem,
    r: Ref<Object>,
    is_changed: bool,
    run: impl FnOnce(&mut Script) -> R,
) -> R {
    let numbers = [set::SIZE, set::INS, set::OUTS].map(|at| node::number(mem, r, at) as usize);
    let mut script = Script::new(numbers[0], numbers[1], numbers[2]);
    let (mut heard, mut outputs, mut rest) = (0.0, Vec::new(), Vec::new());
    kept(mem, unit(mem, r).kept, |state| {
        state.double(&mut heard);
        state.all(&mut outputs, || 1_usize, |own, state| state.size(own));
        script.state(state);
        state.rest(&mut rest);
    });
    let result = run(&mut script);
    if is_changed {
        let bytes = keeps(mem, |state| {
            state.double(&mut heard);
            state.all(&mut outputs, || 1_usize, |own, state| state.size(own));
            script.state(state);
            state.rest(&mut rest);
        });
        let unit = of_unit(mem, r);
        mem.edit(unit).kept = bytes;
    }
    result
}

/// §1.12 The AudioProcessingEvent Interface: the page hears what came in, and writes what goes out.
fn hears_script(
    s: &mut Step<'_, '_>,
    context: Value,
    node: Ref<Object>,
    (at, to, into): (usize, usize, usize),
    then: i32,
) -> Next {
    let (given, made) = with_script(s.mem, node, false, |script| {
        let given: Vec<Vec<f32>> = script.given().map(<[f32]>::to_vec).collect();
        let made: Vec<Vec<f32>> = script.made().map(|own| own.to_vec()).collect();
        (given, made)
    });
    let size = node::number(s.mem, node, set::SIZE);
    // Blink's thread waits for the page in the middle of the quantum.
    let r = of_value::<Context>(s.mem, context);
    let of = s.mem.edit(r);
    let (rate, frame) = (of.rate, of.frame - FRAMES);
    if of.is_offline != 0 {
        of.frame = frame;
    }
    let buffers = [given, made].map(|all| {
        let count = all.len() as u32;
        let new = buffer::make(s.interpreter, s.mem, count, size as u32, rate);
        let channels: Vec<Value> = s
            .mem
            .get(super::of::<Sound>(s.mem, new))
            .channels
            .iter(s.mem)
            .collect();
        for (channel, own) in channels.into_iter().zip(all) {
            buffer::write(s.mem, channel, 0, &own);
        }
        Value::object(new)
    });
    let given = [
        ("playbackTime", Value::number((frame + size) / rate)),
        ("inputBuffer", buffers[0]),
        ("outputBuffer", buffers[1]),
    ];
    let home = Home::AudioProcessingEvent;
    let new = event::create(s.interpreter, s.mem, home, "audioprocess", 0, &given);
    s.set(at, Value::object(node));
    s.set(to, Value::object(new));
    let outside = Value::int(crate::target::OUTSIDE);
    let given = [Value::object(new), Value::object(node), outside];
    s.run(web(s.interpreter.store).dispatch, given, into, then)
}

/// Takes what the page wrote, which is heard while the next buffer fills.
fn takes(mem: &mut Mem, node: Ref<Object>, event: Ref<Object>) {
    let out = event::member(mem, event, Home::AudioProcessingEvent, "outputBuffer");
    let out = out.as_object().expect("the event was made with one");
    let samples = buffer::samples(mem, out);
    with_script(mem, node, true, |script| {
        for (to, own) in script.made().zip(samples) {
            let both = to.iter_mut().zip(own);
            both.for_each(|(to, own)| *to = f32::from_le_bytes(own));
        }
        script.turns();
    });
}

/// What a page asks an AnalyserNode for.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Hears {
    Wave,
    WaveBytes,
    Loud,
    LoudBytes,
}

/// getFloatTimeDomainData ( array ) and the three like it.
pub fn hears(s: &mut Step<'_, '_>, what: Hears) -> Next {
    let this = s.object(renderer_js::machine::B);
    let context = unit(s.mem, this).context;
    if let Some(next) = lags(s, context) {
        return next;
    }
    let row = Row::at(s.at(renderer_js::machine::C));
    let array = s.mem.get(row).cells.get(s.mem, 0).expect("the array");
    let [size, least, most, smooth] =
        [set::SIZE, set::LEAST, set::MOST, set::SMOOTH].map(|at| node::number(s.mem, this, at));
    let mut analyser = Analyser::new(size as usize);
    let (mut heard, mut outputs, mut rest) = (0.0, Vec::new(), Vec::new());
    let bytes = unit(s.mem, this).kept;
    kept(s.mem, bytes, |state| {
        state.double(&mut heard);
        state.all(&mut outputs, || 1_usize, |own, state| state.size(own));
        analyser.state(state);
        state.rest(&mut rest);
    });
    analyser.resize(size as usize);
    let frame = s.mem.get(of_value::<Context>(s.mem, context)).frame as u64;
    s.work.charge(size as u64);
    let values: Vec<f32> = match what {
        Hears::Wave | Hears::WaveBytes => analyser.time().collect(),
        Hears::Loud | Hears::LoudBytes => {
            let tools: &mut Tools = &mut made(s.interpreter).tools;
            let values = analyser.decibels(tools, frame, smooth);
            if !bytes.is_none() {
                let bytes = keeps(s.mem, |state| {
                    state.double(&mut heard);
                    state.all(&mut outputs, || 1_usize, |own, state| state.size(own));
                    analyser.state(state);
                    state.rest(&mut rest);
                });
                let unit = of_unit(s.mem, this);
                s.mem.edit(unit).kept = bytes;
            }
            values
        }
    };
    let scale = 255.0 / (most - least);
    let byte = |v: f32| match what {
        Hears::WaveBytes => (128.0 * (v + 1.0)).clamp(0.0, 255.0) as u8,
        _ => (scale * (f64::from(v) - least)).clamp(0.0, 255.0) as u8,
    };
    if matches!(what, Hears::Wave | Hears::Loud) {
        buffer::write(s.mem, array, 0, &values);
        return Next::Return(Value::UNDEFINED);
    }
    let window = renderer_js::bytes::Window::of(s.mem, array.as_object().expect("an array"));
    let count = window.now(s.mem).unwrap_or(0) as usize;
    for (i, v) in values.into_iter().take(count).enumerate() {
        window.write(s.mem, i as u32, Value::int(byte(v).into()));
    }
    Next::Return(Value::UNDEFINED)
}

/// A source was started: Chrome 159 has a context that waits for the person run by it, once they did something with the page.
pub fn is_started(interpreter: &mut Interpreter<'_>, mem: &mut Mem, context: Value) {
    let of = mem.get(of_value::<Context>(mem, context));
    let is_waiting = of.is_offline == 0 && of.state == state::SUSPENDED && of.is_held == 0;
    if is_waiting && window::is_touched(interpreter, mem) {
        super::context::runs(interpreter, mem, context, Value::HOLE);
    }
}
