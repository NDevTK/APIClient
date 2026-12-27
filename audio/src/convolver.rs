//! Web Audio API §1.17 The ConvolverNode Interface: blink's reverb.cc and what it is made of. The first 64 frames of a response are laid over
//! the input as they are, and each longer part behind them by its spectrum.

use crate::bus::{Bus, QUANTUM};
use crate::shaper::convolve;
use crate::state::State;
use crate::tools::Tools;
use math::pow;
use std::ops::Range;

/// `kMinFFTSize` and `kMaxFftSize`.
const LEAST: usize = 128;
const MOST: usize = 8192;

/// A response, ready to be laid over an input: each channel's numbers, and what follows from them alone.
#[derive(Default)]
pub struct Room {
    channels: Vec<Vec<f32>>,
    /// Of each channel the spectra of its parts, the real numbers before the imaginary ones, as far as they are made.
    spectra: Vec<Vec<f32>>,
    /// How loud it is made. Chrome scales the spectra, and not the numbers that they are of: `ScaleFFT`.
    by: f32,
}

/// A part of a response behind the first: where it lies, and the size of its transform.
#[derive(Clone)]
struct Part {
    range: Range<usize>,
    size: usize,
}

/// The parts of a response of so many frames.
fn parts(length: usize) -> impl Iterator<Item = Part> {
    let of = move |range: Range<usize>, size: usize| {
        let range = range.start..range.end.min(length);
        (range.start < length).then_some(Part { range, size })
    };
    std::iter::successors(of(LEAST / 2..LEAST, LEAST), move |part| {
        let size = (part.size * 2).min(MOST);
        of(part.range.end..part.range.end + size / 2, size)
    })
}

/// `CalculateNormalizationScale`.
fn scale(channels: &[&[f32]], rate: f32) -> f32 {
    const LOUDNESS: f32 = -58.0 * 0.05;
    const LEAST: f32 = 0.000_125;
    let square = |samples: &[f32]| {
        // Eight sums, as Chrome's vectors have them.
        let mut sums = [0.0_f32; 8];
        let (eights, rest) = samples.as_chunks::<8>();
        for eight in eights {
            sums.iter_mut()
                .zip(eight)
                .for_each(|(sum, v)| *sum += v * v);
        }
        let (fours, rest) = rest.as_chunks::<4>();
        let mut last = [0.0_f32; 4];
        for four in fours {
            last.iter_mut().zip(four).for_each(|(sum, v)| *sum += v * v);
        }
        let sum = |all: &[f32]| all.iter().fold(0.0_f32, |sum, v| sum + v);
        let single = rest.iter().fold(0.0_f32, |sum, v| sum + v * v);
        0.0 + sum(&sums) + sum(&last) + single
    };
    let power = channels.iter().fold(0.0_f32, |sum, own| sum + square(own));
    let count = (channels.len() * channels[0].len()) as f32;
    let power = (power / count).sqrt();
    let power = if power.is_finite() {
        power.max(LEAST)
    } else {
        LEAST
    };
    let mut scale = 1.0 / power;
    scale *= pow(10.0, f64::from(LOUDNESS)) as f32;
    scale *= 44100.0 / rate;
    match channels.len() == 4 {
        true => scale * 0.5,
        false => scale,
    }
}

impl Room {
    /// Begins with what the page's buffer has. `is_even`: `normalize`.
    pub fn new(channels: &[&[f32]], rate: f32, is_even: bool) -> Room {
        Room {
            channels: channels.iter().map(|own| own.to_vec()).collect(),
            spectra: vec![Vec::new(); channels.len()],
            by: if is_even { scale(channels, rate) } else { 1.0 },
        }
    }

    pub fn length(&self) -> usize {
        self.channels[0].len()
    }

    pub fn count(&self) -> usize {
        self.channels.len()
    }

    /// Makes one more spectrum, or says that all are there.
    pub fn step(&mut self, tools: &mut Tools) -> bool {
        let sizes: usize = parts(self.length()).map(|part| part.size).sum();
        let next = self.spectra.iter().position(|own| own.len() < sizes);
        let Some(next) = next else {
            return true;
        };
        let own = &mut self.spectra[next];
        let mut at = 0;
        let part = parts(self.channels[next].len()).find(|part| {
            at += part.size;
            at > own.len()
        });
        let part = part.expect("one is still to be made");
        let mut padded = self.channels[next][part.range.clone()].to_vec();
        padded.resize(part.size, 0.0);
        let spectrum = tools.fft(part.size).forward(&padded);
        own.extend(spectrum.into_iter().flatten().map(|v| v * self.by));
        false
    }

    /// The first frames of a channel, which are laid over the input as they are.
    fn first(&self, channel: usize) -> Vec<f32> {
        let own = self.channels[channel].iter().take(LEAST / 2);
        let mut first: Vec<f32> = own.map(|v| v * self.by).collect();
        first.resize(LEAST / 2, 0.0);
        first
    }

    pub fn state(&mut self, state: &mut State<'_>) {
        for all in [&mut self.channels, &mut self.spectra] {
            state.all(all, Vec::new, |own, state| state.floats(own));
        }
        state.float(&mut self.by);
    }
}

/// `FFTFrame::Multiply`.
pub fn multiply([re, im]: [&mut [f32]; 2], (by_re, by_im): (&[f32], &[f32])) {
    let ends = [re[0] * by_re[0], im[0] * by_im[0]];
    for k in 0..re.len() {
        let (a, b, c, d) = (re[k], im[k], by_re[k], by_im[k]);
        (re[k], im[k]) = (a * c - b * d, a * d + b * c);
    }
    [re[0], im[0]] = ends;
}

/// What a part of a response keeps of its input and its output: `ReverbConvolverStage` and `FFTConvolver`.
#[derive(Default)]
struct Stage {
    /// The input that waits, and which of it is next.
    waits: Vec<f32>,
    at: usize,
    /// How many frames came.
    count: u64,
    input: Vec<f32>,
    output: Vec<f32>,
    overlap: Vec<f32>,
    filled: usize,
}

/// One channel of a response over one channel of the input: `ReverbConvolver`.
#[derive(Default)]
struct Line {
    /// What the parts add to frames that come later, and which of these is next.
    sums: Vec<f32>,
    next: usize,
    before: Vec<f32>,
    stages: Vec<Stage>,
}

/// The state of a ConvolverNode.
#[derive(Default)]
pub struct Convolver {
    lines: Vec<Line>,
}

impl Stage {
    fn new(size: usize, waits: usize) -> Stage {
        Stage {
            waits: vec![0.0; waits],
            input: vec![0.0; size],
            output: vec![0.0; size],
            overlap: vec![0.0; size / 2],
            ..Stage::default()
        }
    }

    /// `FFTConvolver::Process`.
    fn convolve(&mut self, tools: &mut Tools, spectrum: &[f32], source: &[f32]) -> Vec<f32> {
        let size = self.input.len();
        let half = size / 2;
        let mut out = Vec::with_capacity(source.len());
        for own in source.chunks(half.min(QUANTUM)) {
            let to = self.filled + own.len();
            self.input[self.filled..to].copy_from_slice(own);
            out.extend(&self.output[self.filled..to]);
            self.filled = to % half;
            if self.filled != 0 {
                continue;
            }
            let [mut re, mut im] = tools.fft(size).forward(&self.input);
            multiply([&mut re, &mut im], spectrum.split_at(half));
            self.output = tools.fft(size).inverse(&re, &im);
            let overlap = self.output.split_off(half);
            let both = self.output.iter_mut().zip(&self.overlap);
            both.for_each(|(own, before)| *own += before);
            self.output.extend(&overlap);
            self.overlap = overlap;
        }
        out
    }

    fn state(&mut self, state: &mut State<'_>) {
        for all in [
            &mut self.waits,
            &mut self.input,
            &mut self.output,
            &mut self.overlap,
        ] {
            state.floats(all);
        }
        state.size(&mut self.at);
        state.count(&mut self.count);
        state.size(&mut self.filled);
    }
}

/// How long the input of the part at `offset` waits, and its output behind that. `number`: its place among all parts of all channels,
/// by which these wait for different times, so that not all of them have their transform in one quantum.
fn waits(part: &Part, number: usize) -> [usize; 2] {
    let half = part.size / 2;
    let whole = part.range.start - half.min(part.range.start);
    if whole == 0 {
        return [0; 2];
    }
    let before = number * QUANTUM % half.min(whole) / QUANTUM * QUANTUM;
    [before, whole - before]
}

impl Line {
    fn new(length: usize, channel: usize) -> Line {
        let stage = |(i, part): (usize, Part)| {
            let [before, _] = waits(&part, channel + i + 1);
            Stage::new(part.size, before)
        };
        Line {
            sums: vec![0.0; length + QUANTUM],
            stages: parts(length).enumerate().map(stage).collect(),
            ..Line::default()
        }
    }

    fn add(&mut self, later: usize, own: &[f32]) {
        let size = self.sums.len();
        for (i, v) in own.iter().enumerate() {
            self.sums[(self.next + later + i) % size] += v;
        }
    }

    fn process(
        &mut self,
        (tools, room): (&mut Tools, &Room),
        channel: usize,
        source: &[f32; QUANTUM],
        out: &mut [f32; QUANTUM],
    ) {
        let own = channel.min(room.count() - 1);
        let first = convolve(&mut self.before, &room.first(own), source);
        self.add(0, &first);
        let mut stages = std::mem::take(&mut self.stages);
        let mut at = 0;
        for (i, (stage, part)) in stages.iter_mut().zip(parts(room.length())).enumerate() {
            let spectrum = &room.spectra[own][at..at + part.size];
            at += part.size;
            let [before, behind] = waits(&part, channel + i + 1);
            let place = stage.at..stage.at + QUANTUM;
            if stage.count >= before as u64 {
                let given = match before {
                    0 => source.to_vec(),
                    _ => stage.waits[place.clone()].to_vec(),
                };
                let made = stage.convolve(tools, spectrum, &given);
                self.add(behind, &made);
            }
            if before > 0 {
                stage.waits[place.clone()].copy_from_slice(source);
                stage.at = place.end % before;
            }
            stage.count += QUANTUM as u64;
        }
        self.stages = stages;
        let size = self.sums.len();
        for (i, out) in out.iter_mut().enumerate() {
            *out = std::mem::take(&mut self.sums[(self.next + i) % size]);
        }
        self.next = (self.next + QUANTUM) % size;
    }

    fn state(&mut self, state: &mut State<'_>) {
        state.floats(&mut self.sums);
        state.size(&mut self.next);
        state.floats(&mut self.before);
        state.all(&mut self.stages, Stage::default, Stage::state);
    }
}

impl Convolver {
    pub fn new(room: &Room) -> Convolver {
        let line = |channel| Line::new(room.length(), channel);
        Convolver {
            lines: (0..room.count().max(2)).map(line).collect(),
        }
    }

    /// `ComputeNumberOfOutputChannels`.
    pub fn outputs(inputs: usize, room: Option<&Room>) -> usize {
        inputs.max(room.map_or(1, Room::count)).clamp(1, 2)
    }

    /// `Reverb::Process`.
    pub fn process(&mut self, tools: &mut Tools, room: &Room, source: &Bus, out: &mut Bus) {
        let left = source.channels[0].read();
        let right = source.channels.get(1).map(|own| own.read());
        // For each line which channel goes in, and where it comes out.
        let ways: &[(bool, usize)] = match (right.is_some(), room.count(), out.len()) {
            (false, 1, 1) => &[(false, 0)],
            (true, 1 | 2, 2) => &[(false, 0), (true, 1)],
            (false, 2, 2) => &[(false, 0), (false, 1)],
            (true, 4, 2) => &[(false, 0), (false, 1), (true, 0), (true, 1)],
            (false, 4, 2) => &[(false, 0), (false, 1), (false, 0), (false, 1)],
            _ => &[],
        };
        *out = Bus::silent(out.len());
        for (channel, (line, (is_right, to))) in self.lines.iter_mut().zip(ways).enumerate() {
            let source = right.filter(|_| *is_right).unwrap_or(left);
            let mut own = [0.0; QUANTUM];
            line.process((tools, room), channel, source, &mut own);
            match out.channels[*to].is_silent() {
                true => *out.channels[*to].write() = own,
                false => {
                    let both = out.channels[*to].write().iter_mut().zip(&own);
                    both.for_each(|(out, own)| *out += own);
                }
            }
        }
    }

    pub fn state(&mut self, state: &mut State<'_>) {
        state.all(&mut self.lines, Line::default, Line::state);
    }
}
