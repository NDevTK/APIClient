//! Web Audio API §1.29 The ScriptProcessorNode Interface: blink's script_processor_handler.cc. Two buffers take turns: while one is filled
//! and heard, the page has the other.

use crate::bus::{Bus, QUANTUM, Reading};
use crate::state::State;

#[derive(Default)]
pub struct Script {
    /// The frames of a buffer.
    size: usize,
    inputs: usize,
    outputs: usize,
    /// Of each of the two buffers its channels, one behind the other.
    given: [Vec<f32>; 2],
    made: [Vec<f32>; 2],
    turn: usize,
    at: usize,
    is_full: bool,
}

impl Script {
    pub fn new(size: usize, inputs: usize, outputs: usize) -> Script {
        let empty = |channels: usize| std::array::from_fn(|_| vec![0.0; size * channels]);
        Script {
            size,
            inputs,
            outputs,
            given: empty(inputs),
            made: empty(outputs),
            ..Script::default()
        }
    }

    pub fn outputs(&self) -> usize {
        self.outputs
    }

    /// A buffer is full, and nothing goes on before the page had it.
    pub fn is_full(&self) -> bool {
        self.is_full
    }

    /// The channels that came in, for the page's event.
    pub fn given(&self) -> impl Iterator<Item = &[f32]> {
        self.given[self.turn].chunks(self.size)
    }

    /// Those that the page is to fill, as they were.
    pub fn made(&mut self) -> impl Iterator<Item = &mut [f32]> {
        self.made[self.turn].chunks_mut(self.size)
    }

    /// The page had its event.
    pub fn turns(&mut self) {
        self.turn = 1 - self.turn;
        self.is_full = false;
    }

    pub fn process(&mut self, source: &Bus, out: &mut Bus) {
        let range = self.at..self.at + QUANTUM;
        if self.inputs > 0 {
            let mut own = Bus::silent(self.inputs);
            own.add(source, Reading::Speakers);
            let given = self.given[self.turn].chunks_mut(self.size);
            for (given, own) in given.zip(&own.channels) {
                given[range.clone()].copy_from_slice(own.read());
            }
        }
        let made = self.made[self.turn].chunks(self.size);
        for (made, out) in made.zip(&mut out.channels) {
            out.write().copy_from_slice(&made[range.clone()]);
        }
        self.at = range.end % self.size;
        self.is_full = self.at == 0;
    }

    pub fn state(&mut self, state: &mut State<'_>) {
        for own in [
            &mut self.size,
            &mut self.inputs,
            &mut self.outputs,
            &mut self.turn,
            &mut self.at,
        ] {
            state.size(own);
        }
        state.flag(&mut self.is_full);
        let all = self.given.iter_mut().chain(&mut self.made);
        all.for_each(|own| state.floats(own));
    }
}
