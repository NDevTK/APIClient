//! The thread that has the sound of all films: it writes what is heard next into the memory that the zone reads (messages/src/sounds.rs), a little before its moment, and
//! again where a film stands, goes on or is more quiet after all.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use apiclient_messages::films::{Clock, Does, Film};
use apiclient_messages::sounds::{self, FRAMES, RATE};
use apiclient_sandbox::region::Region;

use sound::Pair;
use sound::resampler::Resampler;

use super::stretcher::Stretcher;
use super::track::Track;
use crate::strip::Held;

/// What it hears of a film.
pub enum Heard {
    Opens(Option<Held>),
    Does(Does),
    /// Its clock, and the time of the page as that was said.
    Goes(Clock, u32, Instant),
    Ends,
}

/// How much is written at once, and how far ahead of the page's clock, in milliseconds. What becomes another is so from `LEAD` on, which the zone does not read by then.
const BLOCK: usize = RATE as usize / 100;
const AHEAD: f64 = 200.0;
const LEAD: f64 = 20.0;

/// Speeds beyond which Chrome plays no sound.
const SPEEDS: std::ops::RangeInclusive<f64> = 0.0625..=16.0;

struct Playing {
    track: Track,
    /// What came of a file, of which more comes.
    file: Vec<u8>,
    clock: Option<Clock>,
    resampler: Resampler,
    /// Where it goes at another speed and is as high as before, with the pace of what it is made of.
    stretcher: Option<(Stretcher, u32)>,
    /// The moment that the first sample of that is heard at.
    first: u64,
    /// How loud its last sample was made, where it goes on from that.
    loud: Option<f32>,
}

impl Playing {
    fn new(file: Option<Held>) -> Playing {
        Playing {
            track: file.map_or_else(Track::default, Track::of_file),
            file: Vec::new(),
            clock: None,
            resampler: Resampler::new(1.0),
            stretcher: None,
            first: 0,
            loud: None,
        }
    }

    /// Whether it is heard from this time of the page on.
    fn is_heard(&self, now: f64) -> bool {
        let is_one = |of: &Clock| {
            let is_going = SPEEDS.contains(&f64::from(of.rate.0)) && of.loud.0 > 0.0;
            is_going && of.at(now) < of.end
        };
        !self.track.is_empty() && self.clock.as_ref().is_some_and(is_one)
    }

    /// Adds its sound of these moments.
    fn adds(&mut self, moment: u64, to: &mut [Pair; BLOCK]) {
        let time = moment as f64 * 1000.0 / f64::from(RATE);
        let samples = |millis: f64| millis * f64::from(RATE) / 1000.0;
        // Its clock may begin in a while.
        let is_one =
            |of: &Clock| self.is_heard(time) && samples(f64::from(of.since) - time) < BLOCK as f64;
        let Some(clock) = self.clock.filter(is_one) else {
            self.loud = None;
            return;
        };
        let speed = f64::from(clock.rate.0);
        // Not by the microsecond of `Clock::at`, so that each block goes on where the last one ended.
        let gone = (time - f64::from(clock.since)) / 1000.0;
        let place = clock.at as f64 / 1e6 + gone * speed;
        let Some(rate) = self.track.rate(place) else {
            return;
        };
        let pace = f64::from(rate) / f64::from(RATE);
        let mut own = [Pair::default(); BLOCK];
        let is_same = speed == 1.0 || clock.is_shifted;
        let step = if is_same { pace * speed } else { pace };
        if self.resampler.step() != step {
            self.resampler = Resampler::new(step);
        }
        let track = &mut self.track;
        if is_same {
            self.stretcher = None;
            let reads = |from, to: &mut [Pair]| track.reads(from, to);
            // Nothing is between samples of the same pace.
            let place = place * f64::from(rate);
            let place = if step == 1.0 { place.round() } else { place };
            self.resampler.makes((place, step), &mut own, reads);
        } else {
            // Its own first sample is that of the clock's beginning, or of now where it is behind that.
            let begins = |place: f64| Stretcher::new(speed, place * f64::from(rate), rate);
            let has_one = self.stretcher.as_ref().is_some_and(|of| of.1 == rate);
            if !has_one {
                self.stretcher = Some((begins(place), rate));
                self.first = moment;
            }
            let (stretcher, _) = self.stretcher.as_mut().expect("just made");
            let own_place = (moment - self.first) as f64 * pace;
            let reads = |from: i64, to: &mut [Pair]| {
                stretcher.reads(from, to, &mut |from, to| track.reads(from, to));
            };
            self.resampler.makes((own_place, step), &mut own, reads);
        }
        // It begins and ends where its clock does. Where it goes on it becomes as loud as it is to be within the block.
        let begins = samples(f64::from(clock.since) - time);
        let ends = clock
            .when(clock.end)
            .map_or(f64::INFINITY, |ends| samples(ends - time));
        let next = clock.loud.0.clamp(0.0, 1.0);
        let was = self.loud.unwrap_or(next);
        for (at, (to, own)) in to.iter_mut().zip(own).enumerate() {
            if !(begins..ends).contains(&(at as f64)) {
                continue;
            }
            let loud = was + (next - was) * (at + 1) as f32 / BLOCK as f32;
            *to = [to[0] + own[0] * loud, to[1] + own[1] * loud];
        }
        self.loud = Some(next);
    }
}

struct Mixer {
    memory: Arc<Region>,
    films: BTreeMap<Film, Playing>,
    /// A time of the page, and when that was.
    page: (u32, Instant),
    /// From which moment on there is sound in the memory, and up to which.
    from: u64,
    to: u64,
}

impl Mixer {
    fn now(&self) -> f64 {
        let (at, since) = self.page;
        f64::from(at) + since.elapsed().as_secs_f64() * 1000.0
    }

    fn says(&self) {
        let ends = [self.from, self.to].map(|of| (of as u32).to_ne_bytes());
        self.memory.write(sounds::AT, &ends);
    }

    fn hears(&mut self, film: Film, heard: Heard) {
        if let Heard::Opens(file) = heard {
            self.films.insert(film, Playing::new(file));
            return;
        }
        let Some(own) = self.films.get_mut(&film) else {
            return;
        };
        match heard {
            Heard::Opens(_) => unreachable!("just seen"),
            Heard::Does(Does::Part { bytes, is_last }) => {
                own.file.extend_from_slice(&bytes);
                if is_last {
                    own.track = Track::of_file(Box::new(std::mem::take(&mut own.file)));
                }
            }
            Heard::Does(does) => own.track.does(&does),
            Heard::Goes(clock, now, since) => {
                self.page = (now, since);
                own.clock = Some(clock);
                own.stretcher = None;
            }
            Heard::Ends => {
                self.films.remove(&film);
            }
        }
    }

    /// Writes from what the zone may have read on. When there is more to do, or none where nothing is heard until something is said.
    fn writes(&mut self, is_other: bool) -> Option<Duration> {
        let now = self.now();
        let first = sounds::moment(now + LEAD);
        if is_other {
            // What stood behind this is not so any more.
            self.to = self.to.min(first);
        }
        if self.to < first {
            (self.from, self.to) = (first, first);
        }
        self.says();
        while self.films.values().any(|of| of.is_heard(now)) {
            let millis = self.to as f64 * 1000.0 / f64::from(RATE);
            if millis >= now + AHEAD {
                return Some(Duration::from_secs_f64(
                    (millis - now - AHEAD / 2.0) / 1000.0,
                ));
            }
            let mut block = [Pair::default(); BLOCK];
            for film in self.films.values_mut() {
                film.adds(self.to, &mut block);
            }
            for (at, sample) in (self.to..).zip(&block) {
                let sample = sample.map(f32::to_ne_bytes);
                self.memory.write(sounds::place(at as u32), &sample);
            }
            self.to += BLOCK as u64;
            // Some of the memory is left between the oldest and the next, which the zone may read as it is written.
            self.from = self
                .from
                .max(self.to.saturating_sub((FRAMES - 2 * BLOCK) as u64));
            self.says();
        }
        None
    }
}

/// Runs it until nobody tells it anything any more.
pub fn mixes(from: &Receiver<(Film, Heard)>, memory: Arc<Region>) {
    let mut mixer = Mixer {
        memory,
        films: BTreeMap::new(),
        page: (0, Instant::now()),
        from: 0,
        to: 0,
    };
    let mut until: Option<Instant> = None;
    loop {
        let first = match until {
            None => from.recv().map_err(|_| RecvTimeoutError::Disconnected),
            Some(until) => from.recv_timeout(until.saturating_duration_since(Instant::now())),
        };
        let first = match first {
            Ok(first) => Some(first),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => return,
        };
        let mut is_other = false;
        for (film, heard) in first.into_iter().chain(from.try_iter()) {
            // What a page adds to a film is behind what stands there already.
            is_other |= matches!(heard, Heard::Goes(..) | Heard::Ends);
            mixer.hears(film, heard);
        }
        until = mixer.writes(is_other).map(|more| Instant::now() + more);
    }
}

#[cfg(test)]
mod tests {
    use super::super::track::tests::SOUND;
    use super::*;
    use apiclient_messages::picture::Number;

    fn clock(at: u64, rate: f32, loud: f32) -> Clock {
        Clock {
            since: 0,
            at,
            end: 600_000,
            rate: Number(rate),
            loud: Number(loud),
            is_shifted: false,
        }
    }

    /// How loud the memory is over so many blocks from a moment on.
    fn heard(mixer: &Mixer, from: u64, blocks: u64) -> f32 {
        let mut sum = 0.0;
        for at in from..from + blocks * BLOCK as u64 {
            let mut sample = [[0; 4]; 2];
            if (mixer.from..mixer.to).contains(&at) {
                mixer.memory.read(sounds::place(at as u32), &mut sample);
            }
            sum += sample
                .map(f32::from_ne_bytes)
                .map(|of| of * of)
                .iter()
                .sum::<f32>();
        }
        sum
    }

    #[test]
    fn what_goes_on_is_heard_and_what_stands_is_not() {
        let mut mixer = Mixer {
            memory: Arc::new(Region::new(sounds::MEMORY)),
            films: BTreeMap::new(),
            page: (0, Instant::now()),
            from: 0,
            to: 0,
        };
        let film = Film(1);
        mixer.hears(film, Heard::Opens(Some(Box::new(SOUND))));
        assert!(mixer.writes(true).is_none(), "it stands");
        let now = Instant::now();
        mixer.hears(film, Heard::Goes(clock(100_000, 1.0, 1.0), 0, now));
        assert!(mixer.writes(true).is_some());
        let (from, to) = (mixer.from, mixer.to);
        assert!(to - from >= 17 * BLOCK as u64 && to < 15_000, "{from} {to}");
        let loud = heard(&mixer, from, 15);
        assert!(loud > 1.0, "{loud}");
        mixer.hears(film, Heard::Goes(clock(100_000, 1.0, 0.5), 0, now));
        mixer.writes(true);
        let less = heard(&mixer, mixer.to - 12 * BLOCK as u64, 12);
        let was = less / heard(&mixer, mixer.from, 15);
        assert!(was > 0.0 && less < 0.6 * loud, "{less} of {loud}");
        for speed in [2.0, 0.5] {
            mixer.hears(film, Heard::Goes(clock(100_000, speed, 1.0), 0, now));
            assert!(mixer.writes(true).is_some());
            assert!(
                heard(&mixer, mixer.to - 10 * BLOCK as u64, 10) > 1.0,
                "{speed}"
            );
        }
        mixer.hears(film, Heard::Goes(clock(100_000, 0.0, 1.0), 0, now));
        assert!(mixer.writes(true).is_none());
        assert!(mixer.to <= sounds::moment(mixer.now() + LEAD));
    }
}
