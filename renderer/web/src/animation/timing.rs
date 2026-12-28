//! Web Animations §4.6 and §4.7: how far an effect is at a time of its animation. All of it is numbers.

use renderer_css::easing::Curve;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fill {
    /// `auto`, which is `none` for an effect with keyframes.
    Auto,
    None,
    Forwards,
    Backwards,
    Both,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Direction {
    Normal,
    Reverse,
    Alternate,
    AlternateReverse,
}

pub const FILLS: [(&str, Fill); 5] = [
    ("auto", Fill::Auto),
    ("none", Fill::None),
    ("forwards", Fill::Forwards),
    ("backwards", Fill::Backwards),
    ("both", Fill::Both),
];
pub const DIRECTIONS: [(&str, Direction); 4] = [
    ("normal", Direction::Normal),
    ("reverse", Direction::Reverse),
    ("alternate", Direction::Alternate),
    ("alternate-reverse", Direction::AlternateReverse),
];

/// Times in milliseconds. The easing function is asked for where a progress is: `At::progress`.
#[derive(Clone, Debug)]
pub struct Timing {
    pub delay: f64,
    pub end_delay: f64,
    pub fill: Fill,
    pub iteration_start: f64,
    pub iterations: f64,
    pub duration: f64,
    pub direction: Direction,
    /// web-animations-2 "at progress timeline boundary": what moves it can go no further, by which the end of it is still of it.
    pub is_at_limit: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    Idle,
    Before,
    Active,
    After,
}

/// How far an effect is.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct At {
    pub phase: Phase,
    /// §4.7.6 "directed progress". None where it has no effect.
    pub directed: Option<f64>,
    pub iteration: Option<f64>,
    /// The progress was asked at the end of a delay from below: css-easing-2 §2 "before flag".
    pub is_before: bool,
}

impl At {
    /// §4.7.7 "transformed progress".
    pub fn progress(&self, curve: impl FnOnce() -> Curve) -> Option<f64> {
        let directed = self.directed?;
        Some(curve().at(directed, self.is_before))
    }
}

impl Timing {
    /// §4.6.5.2 "active duration".
    pub fn active(&self) -> f64 {
        if self.duration == 0.0 || self.iterations == 0.0 {
            return 0.0;
        }
        self.duration * self.iterations
    }

    /// §4.6.5.3 "end time".
    pub fn end(&self) -> f64 {
        (self.delay + self.active() + self.end_delay).max(0.0)
    }

    /// §4.6.6 "phase" at a local time, which none is for an animation without a time.
    pub fn phase(&self, local: Option<f64>, is_backwards: bool) -> Phase {
        let Some(local) = local else {
            return Phase::Idle;
        };
        let begins = self.delay.min(self.end()).max(0.0);
        let ends = (self.delay + self.active()).min(self.end()).max(0.0);
        let is_over = !self.is_at_limit;
        match () {
            () if local < begins || is_backwards && local == begins && is_over => Phase::Before,
            () if local > ends || !is_backwards && local == ends && is_over => Phase::After,
            () => Phase::Active,
        }
    }

    /// §4.7.2 to §4.7.6: from the active time to the directed progress.
    pub fn at(&self, local: Option<f64>, is_backwards: bool) -> At {
        let phase = self.phase(local, is_backwards);
        let none = At {
            phase,
            directed: None,
            iteration: None,
            is_before: false,
        };
        let Some(local) = local else {
            return none;
        };
        let holds_before = matches!(self.fill, Fill::Backwards | Fill::Both);
        let holds_after = matches!(self.fill, Fill::Forwards | Fill::Both);
        let time = match phase {
            Phase::Before if holds_before => (local - self.delay).max(0.0),
            Phase::Active => local - self.delay,
            Phase::After if holds_after => (local - self.delay).min(self.active()).max(0.0),
            _ => return none,
        };
        // "Overall progress".
        let overall = match self.duration == 0.0 {
            true if phase == Phase::Before => 0.0,
            true => self.iterations,
            false => time / self.duration,
        } + self.iteration_start;
        // "Simple iteration progress".
        let simple = match overall.is_infinite() {
            true => self.iteration_start % 1.0,
            false => overall % 1.0,
        };
        let is_end = matches!(phase, Phase::Active | Phase::After)
            && time == self.active()
            && self.iterations != 0.0;
        let simple = if simple == 0.0 && is_end { 1.0 } else { simple };
        // "Current iteration".
        let iteration = match phase {
            Phase::After if self.iterations.is_infinite() => f64::INFINITY,
            _ if simple == 1.0 => overall.floor() - 1.0,
            _ => overall.floor(),
        };
        // "Directed progress".
        let is_forwards = self.is_forwards(iteration);
        let directed = if is_forwards { simple } else { 1.0 - simple };
        let is_before = match is_forwards {
            true => phase == Phase::Before,
            false => phase == Phase::After,
        };
        At {
            phase,
            directed: Some(directed),
            iteration: Some(iteration),
            is_before,
        }
    }

    /// Whether an iteration goes from its beginning to its end.
    pub fn is_forwards(&self, iteration: f64) -> bool {
        let is_odd = iteration.is_finite() && iteration % 2.0 == 1.0;
        match self.direction {
            Direction::Normal => true,
            Direction::Reverse => false,
            Direction::Alternate => !is_odd,
            Direction::AlternateReverse => is_odd,
        }
    }

    /// The next local time at which something of it changes that is told: its delay ends, it does, or an iteration that somebody
    /// hears of.
    pub fn next(&self, local: f64, is_told: bool) -> Option<f64> {
        let ends = self.delay + self.active();
        let begins = [self.delay, ends, self.end()];
        let mut next = begins.into_iter().filter(|at| *at > local);
        let own = next.next().filter(|at| at.is_finite());
        let is_active = local >= self.delay && local < ends && self.duration > 0.0;
        if !is_told || !is_active {
            return own;
        }
        let into = (local - self.delay) / self.duration + self.iteration_start;
        let turn = (into.floor() + 1.0 - self.iteration_start) * self.duration + self.delay;
        Some(own.map_or(turn, |own| own.min(turn)))
    }
}
