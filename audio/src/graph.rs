//! Web Audio API §2.6 "Rendering an Audio Graph": one quantum after another of what a context's nodes make, in blink's order and with its
//! rules of who is silent: audio_handler.cc, audio_node_input.cc and the handlers of the nodes that have no file of their own here.

use crate::analyser::{self, Analyser};
use crate::biquad::{self, Setting, Weights};
use crate::bus::{Bus, Channel, QUANTUM, Reading};
use crate::compressor::{Compressor, Settings};
use crate::convolver::{Convolver, Room};
use crate::delay::{Delay, Later};
use crate::iir;
use crate::oscillator;
use crate::panner::{self, Listener, Vector};
use crate::param::{Clock, Param};
use crate::script::Script;
use crate::shaper::{self, Oversample, Shaper};
use crate::source::{Player, Playing, Schedule, Sound};
use crate::state::State;
use crate::tools::Tools;
use crate::wave::Wave;
use math::pow;
use std::sync::Arc;

/// An output of a node, which is connected to an input or a parameter of another.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Link {
    pub node: usize,
    pub output: usize,
}

/// An AudioParam with what is connected to it.
#[derive(Clone, Debug)]
pub struct Control {
    pub param: Param,
    pub links: Vec<Link>,
}

/// `channelCountMode`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Counting {
    Max,
    ClampedMax,
    Explicit,
}

/// What a node is, with what it keeps from quantum to quantum. The parameters of each are the controls of its node, in the order named.
pub enum Kind<'a> {
    /// What is heard: its output is what came in.
    Destination,
    /// `positionX` to `positionZ`, `forwardX` to `forwardZ`, `upX` to `upZ`.
    Listener,
    /// `gain`.
    Gain,
    /// `delayTime`.
    Delay {
        longest: f64,
        delay: Delay,
    },
    /// `frequency`, `detune`, `Q`, `gain`.
    Biquad {
        kind: biquad::Kind,
        filters: Vec<biquad::Filter>,
        /// The weights of the last setting, and how long it goes on by these.
        last: Option<(Setting, Weights)>,
        tail: f64,
    },
    Iir {
        weights: iir::Weights,
        filters: Vec<iir::Filter>,
        tail: f64,
    },
    Shaper {
        curve: Vec<f32>,
        oversample: Oversample,
        shapers: Vec<Shaper>,
    },
    /// `threshold`, `knee`, `ratio`, `attack`, `release`.
    Compressor(Box<Compressor>),
    Convolver {
        room: Option<Arc<Room>>,
        convolver: Convolver,
    },
    /// `frequency`, `detune`.
    Oscillator {
        schedule: Schedule,
        wave: Arc<Wave>,
        at: f64,
    },
    /// `offset`.
    Constant(Schedule),
    /// `playbackRate`, `detune`.
    Player {
        player: Box<Player>,
        sound: Option<Sound<'a>>,
    },
    Analyser(Box<Analyser>),
    Merger,
    Splitter,
    /// `pan`.
    Stereo,
    /// `positionX` to `positionZ`, `orientationX` to `orientationZ`.
    Panner(panner::Setting),
    Script(Box<Script>),
}

pub struct Node<'a> {
    pub kind: Kind<'a>,
    /// For each input what is connected to it.
    pub inputs: Vec<Vec<Link>>,
    pub controls: Vec<Control>,
    pub count: usize,
    pub counting: Counting,
    pub reading: Reading,
    /// How many outputs it has, each with so many channels in the last quantum.
    pub outputs: Vec<usize>,
    /// Until when something came in, in seconds.
    pub heard: f64,
}

/// What a quantum has for a page.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Happens {
    /// The source with this number is over.
    Ends(usize),
    /// The script processor with this number has its buffers full.
    Fills(usize),
}

pub struct Graph<'a> {
    pub clock: Clock,
    pub nodes: Vec<Node<'a>>,
    /// What each output has.
    buses: Vec<Vec<Bus>>,
    /// Those that are rendered, each behind what it takes. Those with a cycle take what the last quantum had.
    order: Vec<usize>,
    listener: Option<usize>,
    /// Those whose outputs count for nothing: see `is_off`.
    off: Vec<bool>,
}

fn is_number(v: f32, or: f32) -> f32 {
    if v.is_nan() { or } else { v }
}

/// Whether an output of a node that is off counts for nothing any more, so that who takes it has one channel less.
fn live<'b>(links: &'b [Link], off: &'b [bool]) -> impl Iterator<Item = Link> + 'b {
    links.iter().copied().filter(|link| !off[link.node])
}

/// What a control has of the other nodes while its own is rendered.
#[derive(Clone, Copy)]
struct Around<'b> {
    clock: Clock,
    buses: &'b [Vec<Bus>],
    off: &'b [bool],
}

impl Control {
    fn is_linked(&self, around: Around<'_>) -> bool {
        live(&self.links, around.off).next().is_some()
    }

    /// `HasSampleAccurateValues`.
    fn moves(&self, around: Around<'_>) -> bool {
        self.is_linked(around) || self.param.moves(around.clock)
    }

    fn is_moving(&self, around: Around<'_>) -> bool {
        self.param.is_audio_rate && self.moves(around)
    }

    fn sum(&self, around: Around<'_>, values: &mut [f32]) {
        if !self.is_linked(around) {
            return;
        }
        for link in live(&self.links, around.off) {
            let mut one = Bus::silent(1);
            one.add(&around.buses[link.node][link.output], Reading::Speakers);
            if !one.is_silent() {
                let both = values.iter_mut().zip(one.channels[0].read());
                both.for_each(|(value, own)| *value += own);
            }
        }
        for value in values {
            let own = is_number(*value, self.param.default);
            *value = own.max(self.param.least).min(self.param.most);
        }
    }

    /// `FinalValue`: one value for the quantum.
    fn last(&mut self, around: Around<'_>) -> f32 {
        let mut value = [self.param.steady(around.clock)];
        self.sum(around, &mut value);
        value[0]
    }

    /// `CalculateSampleAccurateValues`: a value for each frame.
    fn each(&mut self, around: Around<'_>) -> [f32; QUANTUM] {
        let mut values = [0.0; QUANTUM];
        if self.param.is_audio_rate {
            self.param.moving(around.clock, &mut values);
            self.sum(around, &mut values);
        } else {
            values.fill(self.last(around));
        }
        values
    }
}

fn all_last<const N: usize>(controls: &mut [Control], around: Around<'_>) -> [f32; N] {
    std::array::from_fn(|i| controls[i].last(around))
}

fn all_each<const N: usize>(controls: &mut [Control], around: Around<'_>) -> [[f32; QUANTUM]; N] {
    std::array::from_fn(|i| controls[i].each(around))
}

fn is_any_moving(controls: &[Control], around: Around<'_>) -> bool {
    let moves = controls.iter().any(|own| own.moves(around));
    moves && controls.iter().any(|own| own.param.is_audio_rate)
}

/// `CopyWithGainFrom`.
fn louder(from: &Bus, by: f32) -> Bus {
    if by == 0.0 || from.is_silent() {
        return Bus::silent(from.len());
    }
    let mut out = from.clone();
    if by != 1.0 {
        for own in &mut out.channels {
            own.write().iter_mut().for_each(|v| *v *= by);
        }
    }
    out
}

/// `OscillatorHandler::Process`, once it is known which frames sound.
fn oscillate(
    (wave, at): (&Wave, &mut f64),
    controls: &mut [Control],
    around: Around<'_>,
    (from, count, before): (usize, usize, f64),
    out: &mut [f32; QUANTUM],
) {
    let half = (around.clock.sample_rate / 2.0) as f32;
    let within = |v: f32| is_number(v, half).clamp(-half, half);
    let [is_moved, is_detuned] = [0, 1].map(|i: usize| controls[i].is_moving(around));
    let mut start = from;
    let mut count = count;
    let mut frequency = 0.0;
    if !is_moved && !is_detuned {
        let [own, detune] = all_last(controls, around);
        frequency = within(own * oscillator::detuned(detune));
    }
    let step = f64::from(wave.rate_scale);
    if before > 0.0 {
        (start, count) = (start + 1, count - 1);
        *at += (1.0 - before) * f64::from(frequency) * step;
    } else if before < 0.0 {
        *at = -before * f64::from(frequency) * step;
    }
    let out = &mut out[start..start + count];
    if !is_moved && !is_detuned {
        *at = oscillator::steady(wave, frequency, *at, out);
        return;
    }
    let mut scale = wave.rate_scale;
    let mut steps = [1.0_f32; QUANTUM];
    if is_moved {
        steps = controls[0].each(around);
    } else {
        scale *= controls[0].last(around);
    }
    if is_detuned {
        let detune = controls[1].each(around);
        for (step, detune) in steps.iter_mut().zip(detune) {
            let by = detune * (1.0 / 1200.0) as f32;
            *step *= pow(2.0, f64::from(by)) as f32;
        }
    } else {
        scale *= oscillator::detuned(controls[1].last(around));
    }
    let steps = steps.map(|step| within(step) * scale);
    *at = oscillator::moving(wave, &steps[..count], *at, out);
}

impl<'a> Node<'a> {
    fn is_source(&self) -> bool {
        matches!(
            self.kind,
            Kind::Oscillator { .. } | Kind::Constant(_) | Kind::Player { .. }
        )
    }

    pub fn playing(&self) -> Option<Playing> {
        match &self.kind {
            Kind::Oscillator { schedule, .. } | Kind::Constant(schedule) => Some(schedule.playing),
            Kind::Player { player, .. } => Some(player.schedule.playing),
            _ => None,
        }
    }

    /// `TailTime` and `LatencyTime`: for how many seconds it goes on behind its input.
    fn tail(&self, rate: f64) -> f64 {
        match &self.kind {
            Kind::Delay { longest, .. } => *longest,
            Kind::Biquad { tail, .. } | Kind::Iir { tail, .. } => *tail,
            Kind::Shaper {
                curve, oversample, ..
            } => shaper::tail(curve) + shaper::latency(*oversample) as f64 / rate,
            Kind::Compressor(_) => Compressor::tail(rate as f32),
            Kind::Convolver { room, .. } => room
                .as_ref()
                .map_or(0.0, |room| room.length() as f64 / rate),
            Kind::Analyser(_) => analyser::MOST as f64 / rate,
            Kind::Script(_) => f64::INFINITY,
            _ => 0.0,
        }
    }

    /// `PropagatesSilence`.
    fn is_quiet(&self, clock: Clock) -> bool {
        match self.playing() {
            Some(playing) => !matches!(playing, Playing::Scheduled | Playing::Plays),
            None => self.heard + self.tail(clock.sample_rate) < clock.time(),
        }
    }

    /// How many channels each output has for these inputs.
    fn channels(&self, inputs: &[Bus]) -> usize {
        match &self.kind {
            Kind::Merger => self.inputs.len(),
            Kind::Compressor(_) | Kind::Stereo | Kind::Panner(_) => 2,
            Kind::Splitter | Kind::Oscillator { .. } | Kind::Constant(_) | Kind::Listener => 1,
            Kind::Convolver { room, .. } => Convolver::outputs(inputs[0].len(), room.as_deref()),
            Kind::Player { sound, .. } => sound.as_ref().map_or(1, |own| own.channels.len()),
            Kind::Script(script) => script.outputs(),
            _ => inputs[0].len(),
        }
    }

    /// `Process`.
    fn process(
        &mut self,
        inputs: Vec<Bus>,
        around: Around<'_>,
        listener: Option<&mut Node<'a>>,
        tools: &mut Tools,
        outputs: &mut [Bus],
    ) {
        let rate = around.clock.sample_rate as f32;
        let controls = &mut self.controls[..];
        match &mut self.kind {
            Kind::Listener => {}
            Kind::Destination => outputs[0] = inputs.into_iter().next().expect("it has one"),
            Kind::Gain => {
                if controls[0].is_moving(around) {
                    let gains = controls[0].each(around);
                    if inputs[0].is_silent() {
                        return;
                    }
                    let both = inputs[0].channels.iter().zip(&mut outputs[0].channels);
                    for (own, out) in both {
                        let out = out.write().iter_mut().zip(own.read().iter().zip(&gains));
                        out.for_each(|(out, (own, gain))| *out = own * gain);
                    }
                } else {
                    outputs[0] = louder(&inputs[0], controls[0].last(around));
                }
            }
            Kind::Delay { longest, delay } => {
                if delay.channels() != inputs[0].len() {
                    delay.mix(inputs[0].len(), self.reading);
                }
                let times;
                let later = match controls[0].param.is_audio_rate {
                    true => {
                        times = controls[0].each(around);
                        Later::Each(&times)
                    }
                    false => Later::By(controls[0].last(around)),
                };
                delay.process((*longest, rate), &later, &inputs[0], &mut outputs[0]);
            }
            Kind::Biquad {
                kind,
                filters,
                last,
                tail,
            } => {
                if filters.len() != inputs[0].len() {
                    *filters = vec![biquad::Filter::default(); inputs[0].len()];
                    *last = None;
                }
                let of = |[frequency, detune, q, gain]: [f32; 4]| Setting {
                    frequency,
                    detune,
                    q,
                    gain,
                };
                let mut weights = Vec::with_capacity(QUANTUM);
                if is_any_moving(controls, around) {
                    let all: [_; 4] = all_each(controls, around);
                    let is_one = |own: &[f32; QUANTUM]| own.iter().all(|v| *v == own[0]);
                    let count = if all.iter().all(is_one) { 1 } else { QUANTUM };
                    let at = |i: usize| of([0, 1, 2, 3].map(|k| all[k][i]));
                    weights.extend((0..count).map(|i| at(i).weights(*kind, rate)));
                } else {
                    let setting = of(all_last(controls, around));
                    let kept = last.filter(|(old, _)| *old == setting);
                    let own = kept.unwrap_or_else(|| (setting, setting.weights(*kind, rate)));
                    weights.push(own.1);
                    if kept.is_none() {
                        *tail = biquad::tail(own.1, rate);
                    }
                    *last = Some(own);
                }
                if weights.len() > 1 || last.is_none() {
                    let own = *weights.last().expect("one at least");
                    *tail = biquad::tail(own, rate);
                }
                let both = inputs[0].channels.iter().zip(&mut outputs[0].channels);
                for (filter, (own, out)) in filters.iter_mut().zip(both) {
                    filter.process(&weights, own.read(), out.write());
                }
            }
            Kind::Iir {
                weights, filters, ..
            } => {
                if filters.len() != inputs[0].len() {
                    *filters = vec![iir::Filter::default(); inputs[0].len()];
                }
                let both = inputs[0].channels.iter().zip(&mut outputs[0].channels);
                for (filter, (own, out)) in filters.iter_mut().zip(both) {
                    filter.process(weights, own.read(), out.write());
                }
            }
            Kind::Shaper {
                curve,
                oversample,
                shapers,
            } => {
                if shapers.len() != inputs[0].len() {
                    shapers.clear();
                    shapers.resize_with(inputs[0].len(), Shaper::default);
                }
                let both = inputs[0].channels.iter().zip(&mut outputs[0].channels);
                for (shaper, (own, out)) in shapers.iter_mut().zip(both) {
                    let how = (&curve[..], *oversample);
                    shaper.process(tools, how, own.read(), out.write());
                }
            }
            Kind::Compressor(compressor) => {
                let [threshold, knee, ratio, attack, release] = all_last(controls, around);
                let settings = Settings {
                    threshold,
                    knee,
                    ratio,
                    attack,
                    release,
                };
                let own = &inputs[0].channels;
                let source = [&own[0], own.last().expect("one")].map(|own| &own.read()[..]);
                let [left, right] = &mut outputs[0].channels[..] else {
                    unreachable!("it has two")
                };
                compressor.process(settings, source, [left.write(), right.write()]);
            }
            Kind::Convolver { room, convolver } => {
                if let Some(room) = room {
                    convolver.process(tools, room, &inputs[0], &mut outputs[0]);
                }
            }
            Kind::Oscillator { schedule, wave, at } => {
                if let Some(sounds) = schedule.sounds(around.clock, &mut outputs[0]) {
                    let sounds = (sounds.from, sounds.count, sounds.before);
                    let out = outputs[0].channels[0].write();
                    oscillate((wave, at), controls, around, sounds, out);
                } else {
                    outputs[0] = Bus::silent(1);
                }
            }
            Kind::Constant(schedule) => {
                let sounds = schedule.sounds(around.clock, &mut outputs[0]);
                let Some(sounds) = sounds else {
                    outputs[0] = Bus::silent(1);
                    return;
                };
                let range = sounds.from..sounds.from + sounds.count;
                if controls[0].is_moving(around) {
                    let all = controls[0].each(around);
                    let out = &mut outputs[0].channels[0].write()[range.clone()];
                    out.copy_from_slice(&all[range]);
                    return;
                }
                match controls[0].last(around) {
                    0.0 => outputs[0] = Bus::silent(1),
                    value => outputs[0].channels[0].write()[range].fill(value),
                }
            }
            Kind::Player { player, sound } => {
                let params = || all_last(controls, around);
                player.process(sound.as_ref(), around.clock, params, &mut outputs[0]);
            }
            Kind::Analyser(analyser) => {
                analyser.write(&inputs[0]);
                outputs[0] = inputs.into_iter().next().expect("it has one");
            }
            Kind::Merger => {
                let both = outputs[0].channels.iter_mut().zip(&inputs);
                both.for_each(|(out, own)| *out = own.channels[0].clone());
            }
            Kind::Splitter => {
                for (i, out) in outputs.iter_mut().enumerate() {
                    let own = inputs[0].channels.get(i);
                    out.channels[0] = own.cloned().unwrap_or(Channel::SILENT);
                }
            }
            Kind::Stereo => {
                if controls[0].is_moving(around) {
                    let pans = controls[0].each(around);
                    panner::each_to_side(&inputs[0], &pans, &mut outputs[0]);
                } else {
                    let by = controls[0].last(around);
                    panner::to_side(&inputs[0], by, &mut outputs[0]);
                }
            }
            Kind::Panner(setting) => {
                let listener = &mut listener.expect("a context has one").controls[..];
                let at = |own: &[f32]| -> [Vector; 2] {
                    [[own[0], own[1], own[2]], [own[3], own[4], own[5]]]
                };
                let of = |own: [f32; 6], other: [f32; 9]| {
                    let [place, faces] = at(&own);
                    let [here, forward] = at(&other);
                    let listener = Listener {
                        at: here,
                        forward,
                        up: [other[6], other[7], other[8]],
                    };
                    let gain = setting.gain(place, faces, here);
                    (panner::azimuth(place, listener), gain)
                };
                let is_moving = is_any_moving(controls, around) || is_any_moving(listener, around);
                let all: Vec<(f64, f32)> = match is_moving {
                    true => {
                        let own: [_; 6] = all_each(controls, around);
                        let other: [_; 9] = all_each(listener, around);
                        let at = |i: usize| of(own.map(|own| own[i]), other.map(|own| own[i]));
                        (0..QUANTUM).map(at).collect()
                    }
                    false => vec![of(all_last(controls, around), all_last(listener, around))],
                };
                panner::place(&inputs[0], &all, &mut outputs[0]);
            }
            Kind::Script(script) => script.process(&inputs[0], &mut outputs[0]),
        }
    }

    /// What it keeps from quantum to quantum, in or out. What a page may set in between is no part of it.
    pub fn state(&mut self, state: &mut State<'_>) {
        state.double(&mut self.heard);
        state.all(&mut self.outputs, || 1, |own, state| state.size(own));
        match &mut self.kind {
            Kind::Delay { delay, .. } => delay.state(state),
            Kind::Biquad {
                filters,
                last,
                tail,
                ..
            } => {
                state.all(filters, biquad::Filter::default, |own, state| {
                    own.state(state);
                });
                let mut is_there = last.is_some();
                state.flag(&mut is_there);
                if is_there {
                    let (setting, weights) = last.get_or_insert_with(|| {
                        let none = Setting {
                            frequency: 0.0,
                            detune: 0.0,
                            q: 0.0,
                            gain: 0.0,
                        };
                        (none, Weights::default())
                    });
                    state.float(&mut setting.frequency);
                    state.float(&mut setting.detune);
                    state.float(&mut setting.q);
                    state.float(&mut setting.gain);
                    weights.iter_mut().for_each(|v| state.double(v));
                }
                state.double(tail);
            }
            Kind::Iir { filters, .. } => {
                state.all(filters, iir::Filter::default, |own, state| own.state(state));
            }
            Kind::Shaper { shapers, .. } => {
                state.all(shapers, Shaper::default, |own, state| own.state(state));
            }
            Kind::Compressor(compressor) => compressor.state(state),
            Kind::Convolver { convolver, .. } => convolver.state(state),
            Kind::Oscillator { schedule, at, .. } => {
                schedule.state(state);
                state.double(at);
            }
            Kind::Constant(schedule) => schedule.state(state),
            Kind::Player { player, .. } => player.state(state),
            Kind::Analyser(analyser) => analyser.state(state),
            Kind::Script(script) => script.state(state),
            Kind::Destination
            | Kind::Listener
            | Kind::Gain
            | Kind::Merger
            | Kind::Splitter
            | Kind::Stereo
            | Kind::Panner(_) => {}
        }
    }
}

impl<'a> Graph<'a> {
    /// The first node is the destination.
    pub fn new(clock: Clock, nodes: Vec<Node<'a>>) -> Graph<'a> {
        let silent = |node: &Node<'_>| node.outputs.iter().map(|own| Bus::silent(*own)).collect();
        let listener = nodes
            .iter()
            .position(|node| matches!(node.kind, Kind::Listener));
        let mut graph = Graph {
            clock,
            buses: nodes.iter().map(silent).collect(),
            off: vec![false; nodes.len()],
            order: Vec::new(),
            nodes,
            listener,
        };
        graph.sort();
        graph
    }

    /// Which nodes are asked, from the destination on, and behind it those that work without being heard.
    fn sort(&mut self) {
        let mut seen = vec![false; self.nodes.len()];
        let is_fed = |node: &Node<'_>| node.inputs.iter().any(|links| !links.is_empty());
        let is_own = |node: &&Node<'_>| matches!(node.kind, Kind::Analyser(_) | Kind::Script(_));
        let alone = self.nodes.iter().enumerate();
        let alone = alone.filter(|(_, node)| is_own(node) && is_fed(node));
        let roots: Vec<usize> = std::iter::once(0).chain(alone.map(|(i, _)| i)).collect();
        for root in roots {
            if std::mem::replace(&mut seen[root], true) {
                continue;
            }
            // Each with how many of what it takes were looked at.
            let mut open = vec![(root, 0)];
            while let Some((at, next)) = open.last_mut() {
                let node = &self.nodes[*at];
                let is_placed = matches!(node.kind, Kind::Panner(_));
                let links = node.inputs.iter().flatten();
                let links = links.chain(node.controls.iter().flat_map(|own| &own.links));
                let listener = self.listener.filter(|_| is_placed);
                let mut all = links.map(|link| link.node).chain(listener);
                let Some(found) = all.nth(*next) else {
                    self.order.push(*at);
                    open.pop();
                    continue;
                };
                *next += 1;
                if !std::mem::replace(&mut seen[found], true) {
                    open.push((found, 0));
                }
            }
        }
    }

    /// Whether the outputs of a node are disabled: it is a source that is over, or all that it took is disabled and it has nothing left.
    fn is_off(&self, at: usize) -> bool {
        let node = &self.nodes[at];
        if node.is_source() {
            return node.playing() == Some(Playing::Finished);
        }
        let mut links = node.inputs.iter().flatten().peekable();
        links.peek().is_some()
            && links.all(|link| self.off[link.node])
            && (node.tail(self.clock.sample_rate) == 0.0 || node.is_quiet(self.clock))
    }

    /// `AudioNodeInput::Pull`.
    fn take(&self, node: &Node<'_>, input: usize) -> Bus {
        let links = &node.inputs[input];
        let all = || live(links, &self.off).map(|link| &self.buses[link.node][link.output]);
        let most = all().map(Bus::len).max().unwrap_or(1);
        let count = match node.counting {
            Counting::Max => most,
            Counting::ClampedMax => most.min(node.count),
            Counting::Explicit => node.count,
        };
        let mut sum = Bus::silent(count);
        all().for_each(|own| sum.add(own, node.reading));
        sum
    }

    /// Renders one quantum, and says what happened in it. What is heard is `heard()`.
    pub fn step(&mut self, tools: &mut Tools) -> Vec<Happens> {
        let mut happens = Vec::new();
        for i in 0..self.order.len() {
            let at = self.order[i];
            self.off[at] = self.is_off(at);
        }
        let order = std::mem::take(&mut self.order);
        for at in &order {
            let at = *at;
            if self.off[at] && self.nodes[at].is_source() {
                self.buses[at] = vec![Bus::silent(self.nodes[at].outputs[0])];
                continue;
            }
            let own = &self.nodes[at];
            let inputs: Vec<Bus> = (0..own.inputs.len()).map(|i| self.take(own, i)).collect();
            let channels = own.channels(&inputs);
            let count = own.outputs.len();
            let is_silent = inputs.iter().all(Bus::is_silent);
            let was = own.playing();
            let mut outputs = vec![Bus::silent(channels); count];
            // Taken out while it is rendered, since it may take what it had itself.
            let mut node = std::mem::replace(&mut self.nodes[at], Node::none());
            let listener = self
                .listener
                .filter(|_| matches!(node.kind, Kind::Panner(_)));
            let around = Around {
                clock: self.clock,
                buses: &self.buses,
                off: &self.off,
            };
            if is_silent && node.is_quiet(self.clock) {
                if !node.is_source() {
                    node.controls.iter_mut().for_each(|own| {
                        own.each(around);
                    });
                }
            } else {
                let listener = listener.map(|at| &mut self.nodes[at]);
                node.process(inputs, around, listener, tools, &mut outputs);
            }
            if !is_silent {
                let behind = self.clock.frame + QUANTUM as u64;
                node.heard = behind as f64 / self.clock.sample_rate;
            }
            node.outputs.fill(channels);
            if was != node.playing() && node.playing() == Some(Playing::Finished) {
                happens.push(Happens::Ends(at));
            }
            if matches!(&node.kind, Kind::Script(script) if script.is_full()) {
                happens.push(Happens::Fills(at));
            }
            self.nodes[at] = node;
            self.buses[at] = outputs;
        }
        self.order = order;
        self.clock.frame += QUANTUM as u64;
        happens
    }

    /// What came to the destination in the last quantum.
    pub fn heard(&self) -> &Bus {
        &self.buses[0][0]
    }

    /// What one of its nodes keeps, with its outputs of the last quantum, which a cycle takes in the next.
    pub fn state(&mut self, at: usize, state: &mut State<'_>) {
        let (node, buses) = (&mut self.nodes[at], &mut self.buses[at]);
        node.state(state);
        for (channels, bus) in node.outputs.iter().zip(buses) {
            if bus.len() != *channels {
                *bus = Bus::silent(*channels);
            }
            bus.channels.iter_mut().for_each(|own| own.state(state));
        }
    }
}

impl Node<'_> {
    fn none() -> Node<'static> {
        Node {
            kind: Kind::Listener,
            inputs: Vec::new(),
            controls: Vec::new(),
            count: 1,
            counting: Counting::Max,
            reading: Reading::Speakers,
            outputs: Vec::new(),
            heard: 0.0,
        }
    }
}
