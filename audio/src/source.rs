//! Web Audio API §1.7 The AudioScheduledSourceNode Interface and §1.9 The AudioBufferSourceNode Interface: blink's
//! audio_scheduled_source_handler.cc and audio_buffer_source_handler.cc.

use crate::bus::{Bus, QUANTUM};
use crate::param::Clock;
use crate::state::State;
use math::pow;

#[derive(Clone, Copy)]
pub enum Rounds {
    Down,
    Near,
    Up,
}

/// `TimeToSampleFrame`: over a rate a thousand times as high, so that the time of a frame gives that frame.
pub fn frame_at(time: f64, rate: f64, rounds: Rounds) -> u64 {
    let frame = (time * rate * 1024.0).round() / 1024.0;
    (match rounds {
        Rounds::Down => frame.floor(),
        Rounds::Near => frame.round(),
        Rounds::Up => frame.ceil(),
    }) as u64
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Playing {
    #[default]
    Unscheduled,
    Scheduled,
    Plays,
    Finished,
}

/// When a source sounds.
#[derive(Clone, Copy, Default, Debug)]
pub struct Schedule {
    pub playing: Playing,
    pub start: f64,
    pub stop: Option<f64>,
}

/// Which frames of a quantum a source sounds in, and how much of a frame its beginning lies before the first.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Sounds {
    pub from: usize,
    pub count: usize,
    pub before: f64,
}

/// `kExtraStopFrames`: so many frames behind its end a source that nothing hears is over.
const EXTRA: f64 = 256.0;

impl Schedule {
    pub fn is_running(&self) -> bool {
        matches!(self.playing, Playing::Scheduled | Playing::Plays)
    }

    /// `UpdateSchedulingInfo`. None while it is silent in the whole quantum.
    pub fn sounds(&mut self, clock: Clock, out: &mut Bus) -> Option<Sounds> {
        let rate = clock.sample_rate;
        let begin = clock.frame;
        let end = begin + QUANTUM as u64;
        let first = frame_at(self.start, rate, Rounds::Up);
        let last = self.stop.map(|stop| frame_at(stop, rate, Rounds::Up));
        if last.is_some_and(|last| last <= begin) {
            self.playing = Playing::Finished;
        }
        if !self.is_running() || first >= end {
            return None;
        }
        let mut before = 0.0;
        if self.playing == Playing::Scheduled {
            self.playing = Playing::Plays;
            before = self.start * rate - first as f64;
        }
        let from = first.saturating_sub(begin) as usize;
        let mut count = QUANTUM - from;
        let mut silence = |range: std::ops::Range<usize>| {
            for own in &mut out.channels {
                own.write()[range.clone()].fill(0.0);
            }
        };
        silence(0..from);
        if let Some(last) = last.filter(|last| *last <= end) {
            let last = (last - begin) as usize;
            count = count.saturating_sub(QUANTUM - last);
            silence(last..QUANTUM);
            self.playing = Playing::Finished;
        }
        let sounds = Sounds {
            from,
            count,
            before,
        };
        (count > 0).then_some(sounds)
    }

    /// `HandleStoppableSourceNode`: whether one that nothing hears is over by now.
    pub fn is_past(&self, clock: Clock) -> bool {
        let is_over = |stop: f64| clock.time() >= stop + EXTRA / clock.sample_rate;
        self.is_running() && self.stop.is_some_and(is_over)
    }

    pub fn state(&mut self, state: &mut State<'_>) {
        const ALL: [Playing; 4] = [
            Playing::Unscheduled,
            Playing::Scheduled,
            Playing::Plays,
            Playing::Finished,
        ];
        let mut playing = self.playing as usize;
        state.size(&mut playing);
        self.playing = ALL[playing];
        state.double(&mut self.start);
        let mut stop = self.stop.unwrap_or(-1.0);
        state.double(&mut stop);
        self.stop = (stop >= 0.0).then_some(stop);
    }
}

/// Samples as a page's array holds them.
pub type Samples<'a> = &'a [[u8; 4]];

/// What a buffer source plays: a channel of it is empty where its bytes were transferred away.
#[derive(Clone)]
pub struct Sound<'a> {
    pub channels: Vec<Samples<'a>>,
    pub length: usize,
    pub rate: f32,
}

impl Sound<'_> {
    fn duration(&self) -> f64 {
        self.length as f64 / f64::from(self.rate)
    }
}

/// How the page has it play: `loop`, `loopStart` and `loopEnd`.
#[derive(Clone, Copy, Default, Debug)]
pub struct Loop {
    pub is_on: bool,
    pub start: f64,
    pub end: f64,
}

/// An AudioBufferSourceNode.
#[derive(Clone, Copy, Debug)]
pub struct Player {
    pub schedule: Schedule,
    pub again: Loop,
    /// For how many seconds of the buffer it plays, where the page said it.
    pub duration: Option<f64>,
    /// The frame that is next, between two where it is no whole number, and how many were played.
    at: f64,
    played: f64,
    /// The slowest that it was, by which one that nothing hears is over some time.
    slowest: f64,
}

/// `TimeToFloatingSampleFrame`: a frame, or a place between two.
fn place_at(time: f64, rate: f64) -> f64 {
    let place = time * rate;
    let near = place.round();
    match (place - near).abs() <= near.max(1.0) * (10.0 * f64::EPSILON) {
        true => near,
        false => place,
    }
}

/// `kMaxRate`.
const FASTEST: f64 = 1024.0;

/// Where it writes in a quantum.
struct Pen<'a, 'b> {
    out: &'a mut Bus,
    sound: &'a Sound<'b>,
    at: usize,
}

impl Default for Player {
    fn default() -> Player {
        Player {
            schedule: Schedule::default(),
            again: Loop::default(),
            duration: None,
            at: 0.0,
            played: 0.0,
            slowest: 1.0,
        }
    }
}

impl Player {
    /// `ClampGrainParameters`: begins so many seconds into the buffer, once it has one and was started. `is_plain`: it plays at its own
    /// speed as its parameters stand.
    pub fn begins(&mut self, sound: &Sound<'_>, offset: f64, is_plain: bool) {
        self.played = 0.0;
        let offset = offset.clamp(0.0, sound.duration());
        let rate = f64::from(sound.rate);
        self.at = match is_plain {
            true => frame_at(offset, rate, Rounds::Near) as f64,
            false => offset * rate,
        };
    }

    /// `UpdateEffectiveLoopPoints`.
    fn ends(&self, sound: &Sound<'_>) -> [f64; 2] {
        let whole = [0.0, sound.length as f64];
        if !self.again.is_on {
            return whole;
        }
        let (duration, rate) = (sound.duration(), f64::from(sound.rate));
        let start = self.again.start.clamp(0.0, duration);
        let end = match self.again.end == 0.0 {
            true => duration,
            false => self.again.end.clamp(0.0, duration),
        };
        let mut ends = whole;
        if start < end && start > 0.0 {
            ends[0] = place_at(start, rate);
        }
        if start < end && end < duration {
            ends[1] = place_at(end, rate);
        }
        if ends[0] < ends[1] { ends } else { whole }
    }

    /// `ComputePlaybackRate`.
    fn speed(&mut self, sound: &Sound<'_>, clock: Clock, [rate, detune]: [f32; 2]) -> f64 {
        let speed = f64::from(sound.rate) / clock.sample_rate * f64::from(rate);
        let speed = speed * pow(2.0, f64::from(detune / 1200.0));
        let speed = speed.clamp(-FASTEST, FASTEST);
        self.slowest = self.slowest.min(speed);
        speed
    }

    /// One quantum. `params`: what `playbackRate` and `detune` are in it, which is asked for only where it sounds.
    pub fn process(
        &mut self,
        sound: Option<&Sound<'_>>,
        clock: Clock,
        params: impl FnOnce() -> [f32; 2],
        out: &mut Bus,
    ) {
        let mut is_played = false;
        match sound {
            Some(sound) => {
                if let Some(sounds) = self.schedule.sounds(clock, out) {
                    let speed = self.speed(sound, clock, params());
                    is_played = self.render(sound, sounds, speed, out);
                }
            }
            None if self.schedule.playing != Playing::Unscheduled => {
                self.schedule.playing = Playing::Finished;
            }
            None => {}
        }
        if !is_played {
            *out = Bus::silent(out.len());
        }
    }

    /// `RenderFromBuffer`.
    fn render(&mut self, sound: &Sound<'_>, sounds: Sounds, speed: f64, out: &mut Bus) -> bool {
        let ends = self.ends(sound);
        let length = sound.length as f64;
        let whole = ends[1] - ends[0];
        if speed.abs() > whole {
            return false;
        }
        let mut pen = Pen {
            out,
            sound,
            at: sounds.from,
        };
        let is_on = self.again.is_on;
        let mut left = sounds.count;
        let skipped = (sounds.before * speed).abs();
        if speed >= 0.0 {
            if is_on && self.at >= ends[1] {
                self.at = ends[0].min(length - 1.0);
            }
            if sounds.before < 0.0 && speed != 0.0 {
                self.at += skipped;
                self.played += skipped;
            }
        } else {
            if is_on && self.at < ends[0] {
                self.at = ends[0];
            }
            if sounds.before < 0.0 {
                self.at -= skipped;
                self.played += skipped;
            }
            while left > 0 && self.at >= length {
                pen.put(|_| 0.0);
                self.at += speed;
                left -= 1;
            }
        }
        let mut stops = false;
        if let Some(duration) = self.duration {
            let rest = duration * f64::from(sound.rate) - self.played;
            if rest <= 0.0 {
                (left, stops) = (0, true);
            } else if speed != 0.0 {
                let frames = (rest / speed.abs()).ceil();
                if frames < left as f64 {
                    (left, stops) = (frames as usize, true);
                }
            }
        }
        let is_out = match speed >= 0.0 {
            true => self.at >= length,
            false => self.at < 0.0,
        };
        if !is_on && is_out {
            self.at = self.at.clamp(0.0, length);
            (left, stops) = (0, true);
        }
        let is_whole = [self.at, whole, ends[1]].iter().all(|v| *v == v.floor());
        match speed == 1.0 && is_whole {
            true => self.copy(&mut pen, ends, left),
            false => self.stretch(&mut pen, ends, speed, left),
        }
        if speed != 0.0 {
            self.played += (pen.at - sounds.from) as f64 * speed.abs();
        }
        if stops {
            pen.rest(sounds.from + sounds.count);
            self.schedule.playing = Playing::Finished;
        }
        true
    }

    /// `RenderSilenceAndFinish`.
    fn finish(&mut self, pen: &mut Pen<'_, '_>, left: usize) {
        pen.rest(pen.at + left);
        self.schedule.playing = Playing::Finished;
    }

    /// `ProcessFastPath`: the frames as they are.
    fn copy(&mut self, pen: &mut Pen<'_, '_>, ends: [f64; 2], mut left: usize) {
        let whole = (ends[1] - ends[0]) as usize;
        let end = ends[1] as usize;
        let mut at = self.at as usize;
        while left > 0 {
            let count = end.saturating_sub(at).min(left);
            for i in at..at + count {
                pen.put(|own| f32::from_le_bytes(own[i]));
            }
            at += count;
            left -= count;
            if whole == 0 {
                self.schedule.playing = Playing::Finished;
                break;
            }
            if at >= end {
                if !self.again.is_on {
                    self.finish(pen, left);
                    at = at.min(pen.sound.length);
                    break;
                }
                at = end - whole + (at - end) % whole;
            }
        }
        self.at = at as f64;
    }

    /// `ProcessInterpolatedPath`: between two frames, on the line from one to the other.
    fn stretch(&mut self, pen: &mut Pen<'_, '_>, ends: [f64; 2], speed: f64, count: usize) {
        let length = pen.sound.length;
        let whole = ends[1] - ends[0];
        let is_on = self.again.is_on;
        for i in 0..count {
            let first = self.at as usize;
            let part = self.at - first as f64;
            let mut next = first + 1;
            if is_on && (first as f64) < ends[1] && next as f64 >= ends[1] {
                next = (match whole {
                    whole if whole >= 1.0 => self.at + 1.0 - whole,
                    whole if whole > 0.0 => ends[0] + (self.at + 1.0 - ends[0]) % whole,
                    _ => ends[0],
                }) as usize;
            } else if next >= length {
                next = first;
            }
            let (first, next) = (first.min(length - 1), next.min(length - 1));
            pen.put(|own| {
                let of = |i: usize| f64::from(f32::from_le_bytes(own[i]));
                let sample = match first == next && first >= 1 {
                    true => of(first) + (of(first) - of(first - 1)) * part,
                    false => (1.0 - part) * of(first) + part * of(next),
                };
                sample.clamp(f64::from(f32::MIN), f64::from(f32::MAX)) as f32
            });
            self.at += speed;
            if whole <= 0.0 {
                self.schedule.playing = Playing::Finished;
                break;
            }
            let is_over = speed >= 0.0 && self.at >= ends[1];
            let is_under = speed < 0.0 && self.at < ends[0];
            if !is_on && (is_over || is_under) {
                self.finish(pen, count - i - 1);
                self.at = match is_over {
                    true => self.at.min(length as f64),
                    false => self.at.max(0.0),
                };
                break;
            }
            if is_over {
                self.at = ends[1] - whole + (self.at - ends[1]) % whole;
            } else if is_under {
                self.at = ends[0] + whole - (ends[0] - self.at) % whole;
            }
        }
    }

    /// `HandleStoppableSourceNode`: whether one that nothing hears is over by now.
    pub fn is_past(&self, sound: Option<&Sound<'_>>, clock: Clock) -> bool {
        let is_running = self.schedule.is_running();
        if self.schedule.stop.is_some_and(|stop| clock.time() > stop) {
            return is_running;
        }
        let is_finite = !self.again.is_on || self.duration.is_some();
        sound.is_some_and(|sound| {
            let duration = self.duration.unwrap_or_else(|| sound.duration());
            let stop = self.schedule.start + duration / self.slowest;
            let is_over = clock.time() > stop + EXTRA / clock.sample_rate;
            is_running && is_finite && self.slowest > 0.0 && is_over
        })
    }

    pub fn state(&mut self, state: &mut State<'_>) {
        self.schedule.state(state);
        for v in [&mut self.at, &mut self.played, &mut self.slowest] {
            state.double(v);
        }
    }
}

impl Pen<'_, '_> {
    /// Writes the next frame of each channel, of what the buffer has there.
    fn put(&mut self, of: impl Fn(Samples<'_>) -> f32) {
        for (own, source) in self.out.channels.iter_mut().zip(&self.sound.channels) {
            own.write()[self.at] = match source.is_empty() {
                true => 0.0,
                false => of(source),
            };
        }
        self.at += 1;
    }

    /// Silence up to a frame, which counts as nothing that was played.
    fn rest(&mut self, to: usize) {
        for own in &mut self.out.channels {
            own.write()[self.at..to].fill(0.0);
        }
    }
}
