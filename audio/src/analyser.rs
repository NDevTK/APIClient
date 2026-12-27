//! Web Audio API §1.8 The AnalyserNode Interface: blink's realtime_analyser.cc.

use crate::bus::{Bus, QUANTUM, Reading};
use crate::compressor::to_decibels;
use crate::state::State;
use crate::tools::Tools;
use math::{cos, hypot};
use std::f64::consts::PI;

/// `kMaxFFTSize` and `kInputBufferSize`.
pub const MOST: usize = 32768;
const KEPT: usize = MOST * 2;

/// The last samples that came, mixed to one channel, and what was found of them.
pub struct Analyser {
    samples: Vec<f32>,
    at: usize,
    /// How loud each frequency was, half as many as go into one transform, and at which frame that was asked for.
    loud: Vec<f32>,
    asked: u64,
}

impl Analyser {
    pub fn new(size: usize) -> Analyser {
        Analyser {
            samples: vec![0.0; KEPT],
            at: 0,
            loud: vec![0.0; size / 2],
            asked: 0,
        }
    }

    /// `SetFftSize`, which begins anew where it is another one.
    pub fn resize(&mut self, size: usize) {
        if self.loud.len() != size / 2 {
            self.loud = vec![0.0; size / 2];
        }
    }

    pub fn write(&mut self, source: &Bus) {
        let mut one = Bus::silent(1);
        one.add(source, Reading::Speakers);
        self.samples[self.at..self.at + QUANTUM].copy_from_slice(one.channels[0].read());
        self.at = (self.at + QUANTUM) % KEPT;
    }

    /// The last samples, as many as go into one transform.
    pub fn time(&self) -> impl Iterator<Item = f32> {
        let size = self.loud.len() * 2;
        (0..size).map(move |i| self.samples[(self.at + KEPT - size + i) % KEPT])
    }

    /// How loud each frequency is, in decibels. It is found once for each quantum that something was asked in.
    pub fn decibels(&mut self, tools: &mut Tools, frame: u64, smooth: f64) -> Vec<f32> {
        if frame > self.asked {
            self.asked = frame;
            self.look(tools, smooth);
        }
        self.loud.iter().map(|v| to_decibels(*v)).collect()
    }

    /// `DoFFTAnalysis`.
    fn look(&mut self, tools: &mut Tools, smooth: f64) {
        const ALPHA: f64 = 0.16;
        let size = self.loud.len() * 2;
        let window = |i: usize| {
            let x = i as f64 / size as f64;
            let turn = 2.0 * PI;
            let first = 0.5 * (1.0 - ALPHA) - 0.5 * cos(turn * x);
            (first + 0.5 * ALPHA * cos(turn * 2.0 * x)) as f32
        };
        let shown: Vec<f32> = self
            .time()
            .enumerate()
            .map(|(i, v)| v * window(i))
            .collect();
        let [real, mut imag] = tools.fft(size).forward(&shown);
        imag[0] = 0.0;
        let scale = 1.0 / size as f64;
        for (own, (re, im)) in self.loud.iter_mut().zip(real.iter().zip(&imag)) {
            let now = hypot(f64::from(*re), f64::from(*im)) * scale;
            let new = (smooth * f64::from(*own) + (1.0 - smooth) * now) as f32;
            *own = if new.is_finite() { new } else { 0.0 };
        }
    }

    pub fn state(&mut self, state: &mut State<'_>) {
        state.floats(&mut self.samples);
        state.size(&mut self.at);
        state.floats(&mut self.loud);
        state.count(&mut self.asked);
    }
}
