//! Web Audio API §1.31 The WaveShaperNode Interface: blink's wave_shaper_handler.cc, up_sampler.cc and down_sampler.cc.

use crate::bus::QUANTUM;
use crate::convolver::multiply;
use crate::state::State;
use crate::tools::Tools;
use math::{cos, sin};
use std::f64::consts::PI;

/// `oversample`: how many times as many samples the curve is laid over.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Oversample {
    #[default]
    None,
    Twice,
    FourTimes,
}

/// `kKernelSize` of the two samplers.
const UP: usize = 128;
const DOWN: usize = 256;

/// The filters of the samplers, which are the same for every node, and once they are asked for their spectra.
pub struct Kernels {
    up: Vec<f32>,
    /// Every second one of its weights, since the others are none, but for that in the middle.
    down: Vec<f32>,
    spectra: [Option<[Vec<f32>; 2]>; 2],
}

#[derive(Clone, Copy)]
enum Way {
    Up,
    Down,
}

fn window(x: f64) -> f64 {
    const ALPHA: f64 = 0.16;
    let (a0, a2) = (0.5 * (1.0 - ALPHA), 0.5 * ALPHA);
    let turn = 2.0 * PI;
    a0 - 0.5 * cos(turn * x) + a2 * cos(turn * 2.0 * x)
}

fn sinc(s: f64) -> f64 {
    if s == 0.0 { 1.0 } else { sin(s) / s }
}

impl Default for Kernels {
    fn default() -> Kernels {
        let up = |i: usize| {
            let i = i as f64;
            let s = PI * (i - (UP / 2) as f64 + 0.5);
            (sinc(s) * window((i + 0.5) / UP as f64)) as f32
        };
        let down = |i: usize| {
            let i = i as f64;
            let s = 0.5 * PI * (i - (DOWN / 2) as f64);
            (sinc(s) * 0.5 * window(i / DOWN as f64)) as f32
        };
        Kernels {
            up: (0..UP).map(up).collect(),
            down: (1..DOWN).step_by(2).map(down).collect(),
            spectra: [None, None],
        }
    }
}

/// `DirectConvolver`, over the samples that were before.
pub fn convolve(before: &mut Vec<f32>, kernel: &[f32], source: &[f32]) -> Vec<f32> {
    before.resize(kernel.len() - 1, 0.0);
    before.extend(source);
    let of = |i: usize| {
        let each = before[i..].iter().zip(kernel.iter().rev());
        each.fold(0.0, |sum, (sample, weight)| sum + weight * sample)
    };
    let out = (0..source.len()).map(of).collect();
    before.drain(..source.len());
    out
}

/// `SimpleFFTConvolver`, which has what the frames before add to these.
fn convolve_by_spectrum(
    before: &mut Vec<f32>,
    tools: &mut Tools,
    way: Way,
    source: &[f32],
) -> Vec<f32> {
    let size = source.len() * 2;
    let padded = |own: &[f32]| {
        let mut own = own.to_vec();
        own.resize(size, 0.0);
        own
    };
    if tools.kernels.spectra[way as usize].is_none() {
        let kernel = padded(tools.kernels.of(way));
        let spectrum = tools.fft(size).forward(&kernel);
        tools.kernels.spectra[way as usize] = Some(spectrum);
    }
    let [mut re, mut im] = tools.fft(size).forward(&padded(source));
    let [by_re, by_im] = tools.kernels.spectra[way as usize]
        .as_ref()
        .expect("made just now");
    multiply([&mut re, &mut im], (by_re, by_im));
    let mut out = tools.fft(size).inverse(&re, &im);
    before.resize(source.len(), 0.0);
    let after = out.split_off(source.len());
    out.iter_mut()
        .zip(&*before)
        .for_each(|(own, before)| *own += before);
    *before = after;
    out
}

/// What one sampler keeps: the samples that its filter goes over still, or what they add, and those that it gives as they are.
#[derive(Default)]
struct Sampler {
    before: Vec<f32>,
    waits: Vec<f32>,
}

impl Kernels {
    fn of(&self, way: Way) -> &[f32] {
        match way {
            Way::Up => &self.up,
            Way::Down => &self.down,
        }
    }
}

impl Sampler {
    /// Blink takes the shorter way for the sizes that the samplers next to the graph have.
    fn convolve(&mut self, tools: &mut Tools, way: Way, source: &[f32]) -> Vec<f32> {
        match source.len() <= UP {
            true => convolve(&mut self.before, tools.kernels.of(way), source),
            false => convolve_by_spectrum(&mut self.before, tools, way, source),
        }
    }

    fn up(&mut self, tools: &mut Tools, source: &[f32]) -> Vec<f32> {
        let between = self.convolve(tools, Way::Up, source);
        self.waits.resize(UP / 2, 0.0);
        self.waits.extend(source);
        let both = self.waits.iter().zip(&between);
        let out = both.flat_map(|(own, between)| [*own, *between]).collect();
        self.waits.drain(..source.len());
        out
    }

    fn down(&mut self, tools: &mut Tools, source: &[f32]) -> Vec<f32> {
        self.waits.resize(DOWN / 2, 0.0);
        self.waits.extend(source);
        let odd = self.waits[DOWN / 2 - 1..].iter().step_by(2);
        let odd: Vec<f32> = odd.copied().take(source.len() / 2).collect();
        let mut out = self.convolve(tools, Way::Down, &odd);
        let middle = self.waits.iter().step_by(2);
        out.iter_mut()
            .zip(middle)
            .for_each(|(out, own)| *out += 0.5 * own);
        self.waits.drain(..source.len());
        out
    }

    fn state(&mut self, state: &mut State<'_>) {
        state.floats(&mut self.before);
        state.floats(&mut self.waits);
    }
}

/// One channel. Its samplers: up, down, and up and down once more.
#[derive(Default)]
pub struct Shaper {
    samplers: [Sampler; 4],
}

/// `WaveShaperCurveValues`.
fn shape(curve: &[f32], v: f32) -> f32 {
    let last = curve.len() - 1;
    let place = ((v + 1.0) * (0.5 * last as f64) as f32).clamp(0.0, last as f32);
    let first = place as usize;
    let (own, next) = (curve[first], curve[(first + 1).min(last)]);
    (place - first as f32) * (next - own) + own
}

/// `TailTime`: a curve that makes something of nothing never ends.
pub fn tail(curve: &[f32]) -> f64 {
    let Some(last) = curve.len().checked_sub(1) else {
        return 0.0;
    };
    let place = 0.5 * last as f64;
    let part = place - place.floor();
    let of = |i: usize| f64::from(curve[i.min(last)]);
    let of = (1.0 - part) * of(place as usize) + part * of(place as usize + 1);
    if of == 0.0 { 0.0 } else { f64::INFINITY }
}

/// `LatencyTime`, in frames.
pub fn latency(oversample: Oversample) -> usize {
    let both = UP / 2 + DOWN / 4;
    match oversample {
        Oversample::None => 0,
        Oversample::Twice => both,
        Oversample::FourTimes => both + both / 2,
    }
}

impl Shaper {
    /// `SetOversample` has the samplers begin anew that are not asked any more.
    pub fn sets(&mut self, oversample: Oversample) {
        let kept = match oversample {
            Oversample::None => 0,
            Oversample::Twice => 2,
            Oversample::FourTimes => 4,
        };
        self.samplers[kept..].fill_with(Sampler::default);
    }

    pub fn process(
        &mut self,
        tools: &mut Tools,
        (curve, oversample): (&[f32], Oversample),
        source: &[f32; QUANTUM],
        out: &mut [f32; QUANTUM],
    ) {
        let over = |all: Vec<f32>| -> Vec<f32> { all.iter().map(|v| shape(curve, *v)).collect() };
        let [up, down, up_again, down_again] = &mut self.samplers;
        *out = match oversample {
            _ if curve.is_empty() => *source,
            Oversample::None => source.map(|v| shape(curve, v)),
            Oversample::Twice => {
                let all = over(up.up(tools, source));
                let out = down.down(tools, &all);
                out.try_into().expect("half as many")
            }
            Oversample::FourTimes => {
                let twice = up.up(tools, source);
                let all = over(up_again.up(tools, &twice));
                let twice = down_again.down(tools, &all);
                let out = down.down(tools, &twice);
                out.try_into().expect("a quarter as many")
            }
        };
    }

    pub fn state(&mut self, state: &mut State<'_>) {
        self.samplers.iter_mut().for_each(|own| own.state(state));
    }
}
