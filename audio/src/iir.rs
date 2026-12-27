//! Web Audio API §1.21 The IIRFilterNode Interface: blink's iir_filter.cc and iir_filter_handler.cc.

use crate::biquad::{Complex, flushed, over, times};
use crate::bus::QUANTUM;
use crate::state::State;
use math::{atan2, cos, hypot, sin};
use std::f64::consts::PI;

/// How many of the last inputs and outputs are kept, more than there may be coefficients.
const KEPT: usize = 32;

/// `feedforward` and `feedback`, the first of which is one.
#[derive(Clone, PartialEq, Debug)]
pub struct Weights {
    forward: Vec<f64>,
    back: Vec<f64>,
}

#[derive(Clone, Copy, Default)]
pub struct Filter {
    inputs: [f64; KEPT],
    outputs: [f64; KEPT],
    at: usize,
}

impl Weights {
    pub fn new(forward: &[f64], back: &[f64]) -> Weights {
        let first = back[0];
        let of = |all: &[f64]| all.iter().map(|v| v / first).collect();
        Weights {
            forward: of(forward),
            back: of(back),
        }
    }

    /// `GetFrequencyResponse` at one frequency.
    pub fn response(&self, frequency: f32, rate: f32) -> [f32; 2] {
        let place = (f64::from(frequency) / (0.5 * f64::from(rate))) as f32;
        if place < 0.0 || place > 1.0 {
            return [f32::NAN; 2];
        }
        let angle = -PI * f64::from(place);
        let z = [cos(angle), sin(angle)];
        let sum = |all: &[f64]| -> Complex {
            all.iter().rev().fold([0.0; 2], |sum, v| {
                let [re, im] = times(sum, z);
                [re + v, im]
            })
        };
        let [re, im] = over(sum(&self.forward), sum(&self.back));
        [hypot(re, im) as f32, atan2(im, re) as f32]
    }

    /// `TailTime`: for how many seconds it goes on behind its input, by what one sample alone leaves.
    pub fn tail(&self, rate: f32, is_stable: bool) -> f64 {
        const LONGEST: f64 = 10.0;
        const LEAST: f32 = 1.0 / 32768.0;
        if !is_stable {
            return LONGEST;
        }
        let rate = f64::from(rate);
        let count = (rate * LONGEST / QUANTUM as f64).ceil() as usize;
        let mut filter = Filter::default();
        let mut last = count - 1;
        let mut source = [0.0; QUANTUM];
        source[0] = 1.0;
        for i in 0..count {
            let mut out = [0.0; QUANTUM];
            filter.process(self, &source, &mut out);
            source[0] = 0.0;
            if i == 0 || out.iter().any(|v| v.abs() > LEAST) {
                last = i;
            }
        }
        ((last + 1) * QUANTUM) as f64 / rate
    }
}

impl Filter {
    pub fn process(
        &mut self,
        weights: &Weights,
        source: &[f32; QUANTUM],
        out: &mut [f32; QUANTUM],
    ) {
        let Weights { forward, back } = weights;
        for (out, source) in out.iter_mut().zip(source) {
            let source = f64::from(*source);
            let mut sum = forward[0] * source;
            for k in 1..forward.len().max(back.len()) {
                let at = (self.at + KEPT - k) % KEPT;
                if let Some(weight) = forward.get(k) {
                    sum += weight * self.inputs[at];
                }
                if let Some(weight) = back.get(k) {
                    sum -= weight * self.outputs[at];
                }
            }
            (self.inputs[self.at], self.outputs[self.at]) = (source, sum);
            self.at = (self.at + 1) % KEPT;
            *out = flushed(sum as f32);
        }
    }

    pub fn state(&mut self, state: &mut State<'_>) {
        let all = self.inputs.iter_mut().chain(&mut self.outputs);
        all.for_each(|v| state.double(v));
        state.size(&mut self.at);
    }
}

/// `IsFilterStable` of blink's iir_filter_node.cc: the Schur-Cohn test of the coefficients of the output.
pub fn is_stable(back: &[f64]) -> bool {
    let mut own: Vec<f64> = back.iter().map(|v| v / back[0]).collect();
    for n in (1..own.len()).rev() {
        let k = own[n];
        if k.abs() >= 1.0 {
            return false;
        }
        let work: Vec<f64> = own[..=n].iter().rev().copied().collect();
        let factor = 1.0 - k * k;
        for (own, other) in own.iter_mut().zip(work) {
            *own = (*own - k * other) / factor;
        }
    }
    true
}
