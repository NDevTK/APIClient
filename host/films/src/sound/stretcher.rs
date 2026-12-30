//! A sound that goes faster or slower and is as high as before: WSOLA, as Chromium's AudioRendererAlgorithm has it (media/filters/audio_renderer_algorithm.cc,
//! 159.0.8154.112). Pieces of 20 milliseconds are laid over each other by half, each taken from where it goes on best with the one before.

use std::collections::VecDeque;

use super::Pair;

/// Milliseconds of a piece, and of where it may be taken from.
const PIECE: usize = 20;
const SEARCH: usize = 30;
/// Of how many places one is tried first.
const COARSE: usize = 5;

pub struct Stretcher {
    speed: f64,
    /// Where the source is as its own first sample is heard.
    begins: f64,
    /// Half of a piece, and of where one is looked for, in samples.
    half: usize,
    reach: i64,
    /// How many pieces there are, and where the last of them was taken from.
    count: u64,
    last: i64,
    /// The second half of the last piece, which gets quieter.
    tail: Vec<Pair>,
    ready: VecDeque<Pair>,
    from: i64,
}

impl Stretcher {
    pub fn new(speed: f64, begins: f64, rate: u32) -> Stretcher {
        let half = (rate as usize * PIECE / 2000).max(8);
        Stretcher {
            speed,
            begins,
            half,
            reach: (rate as usize * SEARCH / 2000) as i64,
            count: 0,
            last: 0,
            tail: vec![[0.0; 2]; half],
            ready: VecDeque::new(),
            from: 0,
        }
    }

    /// The samples from this one of its own on, each of which is asked for once.
    pub fn reads(&mut self, from: i64, to: &mut [Pair], source: &mut dyn FnMut(i64, &mut [Pair])) {
        let ends = from + to.len() as i64;
        while self.from + (self.ready.len() as i64) < ends {
            self.lays(source);
        }
        for (at, to) in (from..).zip(to) {
            let own = usize::try_from(at - self.from).ok();
            *to = own
                .and_then(|own| self.ready.get(own))
                .copied()
                .unwrap_or_default();
        }
        let old = usize::try_from(from - self.from)
            .unwrap_or(0)
            .min(self.ready.len());
        self.ready.drain(..old);
        self.from += old as i64;
    }

    fn lays(&mut self, source: &mut dyn FnMut(i64, &mut [Pair])) {
        let size = 2 * self.half;
        let ideal = self.begins + self.count as f64 * self.half as f64 * self.speed;
        let ideal = ideal.round() as i64;
        // Where the last piece goes on.
        let next = self.last + self.half as i64;
        let place = match self.count {
            0 => ideal,
            _ if (next - ideal).abs() <= self.reach => next,
            _ => {
                let mut wanted = vec![Pair::default(); size];
                let mut around = vec![Pair::default(); size + 2 * self.reach as usize];
                let first = ideal - self.reach;
                // The earlier of the two first, since a source lets go of what is before.
                if next < first {
                    source(next, &mut wanted);
                    source(first, &mut around);
                } else {
                    source(first, &mut around);
                    source(next, &mut wanted);
                }
                first + nearest(&wanted, &around) as i64
            }
        };
        let mut piece = vec![Pair::default(); size];
        source(place, &mut piece);
        let window = |at: usize| {
            let angle = std::f64::consts::PI * (at as f64 + 0.5) / self.half as f64;
            (0.5 - 0.5 * math::cos(angle)) as f32
        };
        let (first, second) = piece.split_at(self.half);
        for (at, (own, tail)) in first.iter().zip(&self.tail).enumerate() {
            let by = if self.count == 0 { 1.0 } else { window(at) };
            self.ready
                .push_back([own[0] * by + tail[0], own[1] * by + tail[1]]);
        }
        for (at, (own, tail)) in second.iter().zip(&mut self.tail).enumerate() {
            *tail = own.map(|of| of * window(self.half + at));
        }
        (self.last, self.count) = (place, self.count + 1);
    }
}

/// Where in `around` it is most like `wanted`, by the angle between the two and not by how loud they are.
fn nearest(wanted: &[Pair], around: &[Pair]) -> usize {
    let like = |place: usize| {
        let (mut both, mut own) = (0.0f64, 1e-9f64);
        for (a, b) in wanted.iter().zip(&around[place..]) {
            both += f64::from(a[0] * b[0] + a[1] * b[1]);
            own += f64::from(b[0] * b[0] + b[1] * b[1]);
        }
        both / own.sqrt()
    };
    let last = around.len() - wanted.len();
    let best = |places: &mut dyn Iterator<Item = usize>| {
        let all = places.map(|place| (like(place), place));
        let more = |a: (f64, usize), b: (f64, usize)| if b.0 > a.0 { b } else { a };
        all.reduce(more).map_or(last / 2, |(_, place)| place)
    };
    let coarse = best(&mut (0..=last).step_by(COARSE));
    best(&mut (coarse.saturating_sub(COARSE - 1)..=(coarse + COARSE - 1).min(last)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How often a second it goes up through zero.
    fn height(all: &[Pair], rate: f64) -> f64 {
        let ups = all
            .windows(2)
            .filter(|of| of[0][0] < 0.0 && of[1][0] >= 0.0);
        ups.count() as f64 * rate / all.len() as f64
    }

    #[test]
    fn a_faster_sound_is_no_higher() {
        for speed in [0.5, 1.5, 2.0] {
            let mut stretcher = Stretcher::new(speed, 1000.0, 48000);
            let mut all = vec![Pair::default(); 48000];
            let mut furthest = 0;
            stretcher.reads(0, &mut all, &mut |from, to| {
                furthest = furthest.max(from);
                for (at, of) in (from..).zip(to) {
                    let wave = math::sin(at as f64 * 440.0 * std::f64::consts::TAU / 48000.0);
                    *of = [wave as f32 * 0.5; 2];
                }
            });
            assert!((height(&all, 48000.0) - 440.0).abs() < 6.0, "{speed}");
            assert!(
                (furthest as f64 - 1000.0 - speed * 48000.0).abs() < 2000.0,
                "{speed}"
            );
            let loud: f32 = all[1000..].iter().map(|of| of[0] * of[0]).sum();
            assert!((loud / 47000.0 - 0.125).abs() < 0.01, "{speed}: {loud}");
        }
    }
}
