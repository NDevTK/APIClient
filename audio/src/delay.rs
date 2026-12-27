//! Web Audio API §1.18 The DelayNode Interface: blink's delay.cc, delay_sse2.cc and delay_handler.cc.

use crate::bus::{Bus, Channel, QUANTUM, Reading};
use crate::source::{Rounds, frame_at};
use crate::state::State;

/// What went into each channel, as far back as the longest delay. All are written at one place.
#[derive(Default)]
pub struct Delay {
    lines: Vec<Vec<f32>>,
    at: usize,
}

/// How much later than its input the output is, in seconds: one time for the whole quantum, or one for each frame.
pub enum Later<'a> {
    By(f32),
    Each(&'a [f32; QUANTUM]),
}

fn write(line: &mut [f32], at: usize, source: &[f32; QUANTUM]) {
    let first = QUANTUM.min(line.len() - at);
    line[at..at + first].copy_from_slice(&source[..first]);
    line[..QUANTUM - first].copy_from_slice(&source[first..]);
}

/// `ProcessKRate`.
fn steady(line: &[f32], at: usize, frames: f64, out: &mut [f32; QUANTUM]) {
    let size = line.len();
    let place = (at + size) as f64 - frames;
    let place = match place >= size as f64 {
        true => place - size as f64,
        false => place,
    };
    let from = place as usize;
    let part = (place - from as f64) as f32;
    let read = |at: usize| line[at % size];
    for (i, out) in out.iter_mut().enumerate() {
        let own = read(from + i);
        *out = match part == 0.0 {
            true => own,
            false => own + part * (read(from + i + 1) - own),
        };
    }
}

/// `ProcessARateVector`, which reckons in single floats.
fn moving(line: &[f32], at: usize, rate: f32, times: &[f32; QUANTUM], out: &mut [f32; QUANTUM]) {
    let size = line.len();
    let whole = size as f32;
    for (i, (out, time)) in out.iter_mut().zip(times).enumerate() {
        let frames = if *time > 0.0 { *time } else { 0.0 } * rate;
        let place = ((at + i) % size) as f32 + (whole - frames);
        let place = if place >= whole { place - whole } else { place };
        let first = match place as usize {
            at if at >= size => at - size,
            at => at,
        };
        let part = place - first as f32;
        let own = line[first];
        *out = own + part * (line[(first + 1) % size] - own);
    }
}

impl Delay {
    pub fn new(channels: usize, longest: f64, rate: f32) -> Delay {
        let size = QUANTUM + frame_at(longest, f64::from(rate), Rounds::Up) as usize;
        Delay {
            lines: vec![vec![0.0; size]; channels],
            at: 0,
        }
    }

    pub fn channels(&self) -> usize {
        self.lines.len()
    }

    /// The input has another number of channels: what is on the way is mixed to these.
    pub fn mix(&mut self, channels: usize, reading: Reading) {
        let size = self.lines[0].len();
        let mut new = vec![vec![0.0; size]; channels];
        for start in (0..size).step_by(QUANTUM) {
            let end = size.min(start + QUANTUM);
            let mut from = Bus::silent(self.lines.len());
            for (own, line) in from.channels.iter_mut().zip(&self.lines) {
                own.write()[..end - start].copy_from_slice(&line[start..end]);
            }
            let mut to = Bus::silent(channels);
            to.add(&from, reading);
            for (own, line) in to.channels.iter().zip(&mut new) {
                line[start..end].copy_from_slice(&own.read()[..end - start]);
            }
        }
        self.lines = new;
    }

    /// One quantum. The longest delay is in seconds.
    pub fn process(
        &mut self,
        (longest, rate): (f64, f32),
        later: &Later<'_>,
        source: &Bus,
        out: &mut Bus,
    ) {
        let both = source.channels.iter().zip(&mut out.channels);
        for (line, (source, out)) in self.lines.iter_mut().zip(both) {
            write(line, self.at, source.read());
            match later {
                Later::By(time) => {
                    // `SetDelayTime` keeps frames, of which `DelayTime` makes seconds again.
                    let rate = f64::from(rate);
                    let seconds = (f64::from(*time) * rate / rate).clamp(0.0, longest);
                    steady(line, self.at, seconds * rate, out.write());
                }
                Later::Each(times) => moving(line, self.at, rate, times, out.write()),
            }
        }
        let size = self.lines.first().map_or(1, Vec::len);
        self.at = (self.at + QUANTUM) % size;
    }

    pub fn state(&mut self, state: &mut State<'_>) {
        state.size(&mut self.at);
        state.all(&mut self.lines, Vec::new, |line, state| state.floats(line));
    }
}

/// The channels of a node that has one state for each.
pub fn each<'a>(
    source: &'a Bus,
    out: &'a mut Bus,
) -> impl Iterator<Item = (&'a Channel, &'a mut Channel)> {
    source.channels.iter().zip(&mut out.channels)
}
