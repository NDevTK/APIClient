//! Web Audio API §4 "Channel Up-Mixing and Down-Mixing", for one render quantum: blink's audio_bus.cc and audio_channel.cc.

use crate::state::State;

/// The frames that a graph makes at once.
pub const QUANTUM: usize = 128;

/// The samples of one channel. While nothing was written since it was made silent, a sum of it takes what is added as it is.
#[derive(Clone, PartialEq, Debug)]
pub struct Channel {
    samples: [f32; QUANTUM],
    is_silent: bool,
}

/// What one connection carries in a quantum.
#[derive(Clone, PartialEq, Debug)]
pub struct Bus {
    pub channels: Vec<Channel>,
}

/// `ChannelInterpretation`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Reading {
    Speakers,
    Discrete,
}

impl Channel {
    pub const SILENT: Channel = Channel {
        samples: [0.0; QUANTUM],
        is_silent: true,
    };

    pub fn is_silent(&self) -> bool {
        self.is_silent
    }

    pub fn read(&self) -> &[f32; QUANTUM] {
        &self.samples
    }

    /// To be written, so that it is silent no longer.
    pub fn write(&mut self) -> &mut [f32; QUANTUM] {
        self.is_silent = false;
        &mut self.samples
    }

    pub fn state(&mut self, state: &mut State<'_>) {
        self.samples.iter_mut().for_each(|v| state.float(v));
        state.flag(&mut self.is_silent);
    }

    fn add(&mut self, from: &Channel) {
        match (from.is_silent, self.is_silent) {
            (true, _) => {}
            (false, true) => *self = from.clone(),
            (false, false) => sum(&from.samples, &mut self.samples),
        }
    }
}

fn sum(from: &[f32; QUANTUM], to: &mut [f32; QUANTUM]) {
    to.iter_mut().zip(from).for_each(|(to, from)| *to += from);
}

/// `Vsma`, which Chrome does without a fused step.
fn add_scaled(from: &[f32; QUANTUM], by: f32, to: &mut [f32; QUANTUM]) {
    to.iter_mut()
        .zip(from)
        .for_each(|(to, from)| *to += by * from);
}

impl Bus {
    pub fn silent(channels: usize) -> Bus {
        Bus {
            channels: vec![Channel::SILENT; channels],
        }
    }

    pub fn len(&self) -> usize {
        self.channels.len()
    }

    pub fn is_empty(&self) -> bool {
        self.channels.is_empty()
    }

    pub fn is_silent(&self) -> bool {
        self.channels.iter().all(Channel::is_silent)
    }

    pub fn add(&mut self, from: &Bus, reading: Reading) {
        if from.len() == self.len() || reading == Reading::Discrete {
            return self.add_each(from);
        }
        let half = 0.5_f32.sqrt();
        // For each channel here those that go into it, and how loud: none is as it is.
        let mix: &[&[(usize, Option<f32>)]] = match (from.len(), self.len()) {
            (1, 2 | 4) => {
                self.channels[0].add(&from.channels[0]);
                return self.channels[1].add(&from.channels[0]);
            }
            (1, 6) => return self.channels[2].add(&from.channels[0]),
            (2, 4 | 6) => return self.add_each(from),
            (4, 6) => {
                for (own, other) in [(0, 0), (1, 1), (4, 2), (5, 3)] {
                    self.channels[own].add(&from.channels[other]);
                }
                return;
            }
            (2, 1) => &[&[(0, Some(0.5)), (1, Some(0.5))]],
            (4, 1) => &[&[
                (0, Some(0.25)),
                (1, Some(0.25)),
                (2, Some(0.25)),
                (3, Some(0.25)),
            ]],
            (6, 1) => &[&[
                (0, Some(half)),
                (1, Some(half)),
                (2, None),
                (4, Some(0.5)),
                (5, Some(0.5)),
            ]],
            (4, 2) => &[
                &[(0, Some(0.5)), (2, Some(0.5))],
                &[(1, Some(0.5)), (3, Some(0.5))],
            ],
            (6, 2) => &[
                &[(0, None), (2, Some(half)), (4, Some(half))],
                &[(1, None), (2, Some(half)), (5, Some(half))],
            ],
            (6, 4) => &[&[(0, None), (2, Some(half))], &[(1, None), (2, Some(half))]],
            _ => return self.add_each(from),
        };
        for (own, parts) in self.channels.iter_mut().zip(mix) {
            for (other, by) in *parts {
                let from = &from.channels[*other].samples;
                match by {
                    Some(by) => add_scaled(from, *by, own.write()),
                    None => sum(from, own.write()),
                }
            }
        }
        if (from.len(), self.len()) == (6, 4) {
            self.channels[2].add(&from.channels[4]);
            self.channels[3].add(&from.channels[5]);
        }
    }

    fn add_each(&mut self, from: &Bus) {
        let both = self.channels.iter_mut().zip(&from.channels);
        both.for_each(|(own, other)| own.add(other));
    }
}
