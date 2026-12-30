//! What one process lets the system's device hear: the sound that stands in its memory at the moments that the device comes to. The clock of the device is not that of the page, so
//! that each sample of it is a little more or less than one of the page's, and where the two are far apart it goes there at once.

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use super::State;
use apiclient_messages::sounds::{self, FRAMES, RATE};
use apiclient_sandbox::region::Region;
use sound::Pair;
use sound::resampler::Resampler;

/// How far a moment may be from the page's own, in samples: up to the first nothing is done, and from the second on it is that of the page at once.
const NEAR: f64 = RATE as f64 * 0.002;
const FAR: f64 = RATE as f64 * 0.03;
/// By how much a sample may be longer or shorter, in between: less than anybody hears.
const LEAN: f64 = 0.001;

/// A moment as the memory has it, modulo 2^32.
fn of(moment: i64) -> u32 {
    moment.rem_euclid(1 << 32) as u32
}

/// Which moments have sound in a memory.
struct There {
    begins: u32,
    count: u32,
}

impl There {
    fn of(memory: &Region) -> There {
        let mut ends = [[0; 4]; 2];
        memory.read(sounds::AT, &mut ends);
        let [begins, ends] = ends.map(u32::from_ne_bytes);
        let count = ends.wrapping_sub(begins);
        // What stands there is the word of the process, which may say more than there is room for.
        let count = if count as usize > FRAMES { 0 } else { count };
        There { begins, count }
    }

    fn has(&self, moment: i64) -> bool {
        of(moment).wrapping_sub(self.begins) < self.count
    }
}

pub struct Source {
    id: u64,
    memory: Arc<Region>,
    /// When the page's clock began.
    began: Instant,
    /// The moment that comes next.
    next: Option<f64>,
    resampler: Option<(u32, Resampler)>,
    state: Arc<State>,
    /// When something of it was heard last.
    loud: Option<Instant>,
}

/// How loud something has to be for a person to hear it, and how long it counts as heard, as Chromium's AudioStreamMonitor has it.
const LEAST: f32 = 1.0 / 4096.0;
const HOLD: Duration = Duration::from_secs(2);

impl Source {
    pub fn new(id: u64, memory: Arc<Region>, began: Instant, state: Arc<State>) -> Source {
        Source {
            id,
            memory,
            began,
            next: None,
            resampler: None,
            state,
            loud: None,
        }
    }

    /// Whether it is heard now and was not before, or the other way round, which its state says from now on. `now`: none where nothing is heard at all.
    pub fn is_other(&mut self, now: Option<Instant>) -> bool {
        let is_near = |(loud, now): (Instant, Instant)| now.saturating_duration_since(loud) < HOLD;
        let is_loud = self.loud.zip(now).is_some_and(is_near);
        self.state.is_loud.swap(is_loud, Ordering::Relaxed) != is_loud
    }

    pub fn id(&self) -> u64 {
        self.id
    }

    /// The moment of the page's clock then.
    fn moment(&self, at: Instant) -> f64 {
        at.saturating_duration_since(self.began).as_secs_f64() * f64::from(RATE)
    }

    /// Whether anything is to be heard of it then.
    pub fn has_some(&self, at: Instant) -> bool {
        There::of(&self.memory).has(self.moment(at) as i64)
    }

    /// Adds what is heard from this time on, by a device of so many samples a second. Whether that is anything.
    pub fn adds(&mut self, at: Instant, rate: u32, to: &mut [Pair]) -> bool {
        let own = self.moment(at);
        let pace = f64::from(RATE) / f64::from(rate);
        let next = self.next.unwrap_or(own);
        let apart = own - next;
        let (from, step) = match apart.abs() {
            0.0..NEAR => (next, pace),
            NEAR..FAR => (next, pace * (1.0 + LEAN * apart.signum())),
            _ => (own.floor(), pace),
        };
        self.next = Some(from + step * to.len() as f64);
        let there = There::of(&self.memory);
        let has = |moment: i64| there.has(moment);
        if self.state.is_silent.load(Ordering::Relaxed) {
            self.loud = None;
            return false;
        }
        let last = self.next.expect("just set") as i64;
        if !has(from as i64) && !has(last) {
            return false;
        }
        if self.resampler.as_ref().map(|(of, _)| *of) != Some(rate) {
            self.resampler = Some((rate, Resampler::new(pace)));
        }
        let (_, resampler) = self.resampler.as_ref().expect("just made");
        let memory = &self.memory;
        let reads = |from: i64, samples: &mut [Pair]| {
            for (moment, sample) in (from..).zip(samples) {
                if has(moment) {
                    let mut bytes = [[0; 4]; 2];
                    memory.read(sounds::place(of(moment)), &mut bytes);
                    *sample = bytes.map(f32::from_ne_bytes);
                }
            }
        };
        let mut own = vec![Pair::default(); to.len()];
        resampler.makes((from, step), &mut own, reads);
        if own.as_flattened().iter().any(|of| of.abs() > LEAST) {
            self.loud = Some(Instant::now());
        }
        for (to, own) in to.iter_mut().zip(own) {
            *to = [to[0] + own[0], to[1] + own[1]];
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    /// A memory with a sound from a moment on whose samples say which moments they are.
    fn memory(from: u32, count: u32) -> Arc<Region> {
        let memory = Region::new(sounds::MEMORY);
        for at in 0..count {
            let moment = from.wrapping_add(at);
            let sample = [at as f32 / 1e5, 0.0].map(f32::to_ne_bytes);
            memory.write(sounds::place(moment), &sample);
        }
        let ends = [from, from.wrapping_add(count)].map(u32::to_ne_bytes);
        memory.write(sounds::AT, &ends);
        Arc::new(memory)
    }

    #[test]
    fn a_device_hears_what_stands_at_its_moment() {
        let began = Instant::now();
        let mut source = Source::new(1, memory(48_000, 20_000), began, Arc::default());
        let second = began + Duration::from_secs(1);
        let mut to = vec![Pair::default(); 480];
        assert!(!source.adds(began, 48_000, &mut to), "that is too early");
        assert!(source.adds(second, 48_000, &mut to));
        for (at, own) in to.iter().enumerate() {
            assert!((own[0] - at as f32 / 1e5).abs() < 1e-6, "{at}: {own:?}");
        }
        // Behind that comes what is behind it, though the device is a millisecond late.
        let mut to = vec![Pair::default(); 480];
        source.adds(second + Duration::from_millis(11), 48_000, &mut to);
        assert!((to[0][0] - 480.0 / 1e5).abs() < 1e-6, "{:?}", to[0]);
        // One that is ten late hears each a little sooner, and one that is a hundred late is there at once.
        source.adds(second + Duration::from_millis(30), 48_000, &mut to);
        let next = source.next.expect("it has begun");
        assert!((next - 49_440.0 - 0.48).abs() < 0.01, "{next}");
        let mut to = vec![Pair::default(); 480];
        source.adds(second + Duration::from_millis(130), 48_000, &mut to);
        assert!((to[0][0] - 6240.0 / 1e5).abs() < 1e-4, "{:?}", to[0]);
        assert!(!source.adds(second + Duration::from_secs(9), 48_000, &mut to));
    }

    #[test]
    fn one_that_is_silenced_is_not_heard() {
        let (began, state) = (Instant::now(), Arc::<State>::default());
        let mut source = Source::new(1, memory(48_000, 20_000), began, state.clone());
        let mut to = vec![Pair::default(); 480];
        let second = began + Duration::from_secs(1);
        assert!(source.adds(second, 48_000, &mut to) && source.is_other(Some(Instant::now())));
        assert!(state.is_loud.load(Ordering::Relaxed) && !source.is_other(Some(Instant::now())));
        state.is_silent.store(true, Ordering::Relaxed);
        let mut to = vec![Pair::default(); 480];
        assert!(!source.adds(second + Duration::from_millis(10), 48_000, &mut to));
        assert!(to == [[0.0; 2]; 480] && source.is_other(Some(Instant::now())));
        assert!(!state.is_loud.load(Ordering::Relaxed));
    }

    #[test]
    fn the_moments_begin_again() {
        // A page of a day and an hour: 2^32 of them are 24.9 hours.
        let first = (1u64 << 32) - 100;
        let long = Duration::from_secs_f64(first as f64 / f64::from(RATE));
        let began = Instant::now();
        let mut source = Source::new(1, memory(first as u32, 20_000), began, Arc::default());
        let mut to = vec![Pair::default(); 480];
        assert!(source.adds(began + long, 48_000, &mut to));
        let apart = to[400][0] - to[0][0];
        assert!((apart - 400.0 / 1e5).abs() < 1e-5, "{apart}");
    }
}
