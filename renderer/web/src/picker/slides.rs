//! What moves in the calendar by itself, as Blink's calendar_picker.js has it: the days and the years slide to another place, a year opens and closes,
//! the thumb beside the years pulls them while it is held away from its place, and a button that is held turns the months. `Dates` says where all
//! that ends.

use renderer_heap::{List, Mem, Ref, Value, record};

use super::dates::{OPEN_YEAR, YEAR};

record! {
    /// Each moment is one of the document's clock, and 0 is none.
    pub struct Slides = 52 {
        gap: u16,
        /// The number of the task that is the next to look at it.
        number: u32,
        /// Where they come from, in pixels from the first there is, and since when.
        days: [f64; 2],
        years: [f64; 2],
        /// The same of the thumb, from the upper end of its bar. While it is held it is there, and has no moment.
        thumb: [f64; 2],
        /// How far it is from its place, from 1 at the upper end to -1, and when it pulls next.
        pull: [f64; 2],
        /// Which way the button turns that is held down, and when it does next.
        turn: [f64; 2],
        /// When the task is due.
        due: f64,
        /// The years that open or close: of each its row, how high it was, and since when.
        rows: List<Value>,
    }
}

/// How long a slide takes, and the way of the thumb back.
const SLIDE: f64 = 300.0;
const BACK: f64 = 100.0;
/// ScrubbyScrollBar.ScrollInterval, and how long a frame is.
const TICK: f64 = 16.0;
/// DefaultRepeatingClicksStartingThreshold and DefaultRepeatingClicksInterval.
const HELD: f64 = 600.0;
const AGAIN: f64 = 300.0;
/// ScrubbyScrollBar.ThumbMargin and ThumbHeight.
const MARGIN: f64 = 2.0;
const THUMB: f64 = 30.0;

/// Where the calendar stands or is to stand: how far down its days and its years are, in pixels from the first, and the row of the open year.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Place {
    pub days: i32,
    pub years: i32,
    pub open: i32,
}

/// What is seen of it at a moment. `rows`: how high each year is that opens or closes. `thumb`: where that is, unless it is at its place.
pub struct Seen {
    pub days: i32,
    pub years: i32,
    pub rows: Vec<(i32, f64)>,
    pub thumb: Option<f64>,
}

/// AnimationTimingFunction.EaseInOut.
fn ease(at: f64) -> f64 {
    let (first, second) = (at * 2.0, at * 2.0 - 2.0);
    match first < 1.0 {
        true => first * first * first / 2.0,
        false => second * second * second / 2.0 + 1.0,
    }
}

/// How far it is by `now`, or none where it is over.
fn part(since: f64, now: f64, long: f64) -> Option<f64> {
    let part = (now - since) / long;
    (since != 0.0 && part < 1.0).then_some(part.max(0.0))
}

fn slid([from, since]: [f64; 2], to: i32, now: f64) -> i32 {
    let to = f64::from(to);
    let part = part(since, now, SLIDE).unwrap_or(1.0);
    (from + (to - from) * part).floor() as i32
}

fn height_of(row: i32, open: i32) -> f64 {
    f64::from(if row == open { OPEN_YEAR } else { YEAR })
}

impl Slides {
    fn rows(&self, mem: &Mem) -> Vec<[f64; 3]> {
        let all: Vec<f64> = self.rows.iter(mem).filter_map(Value::as_number).collect();
        all.as_chunks().0.to_vec()
    }

    /// `to`: where it is to stand. `high`: how high the bar of the years is.
    pub fn seen(&self, mem: &Mem, to: Place, high: i32, now: f64) -> Seen {
        let rows = self.rows(mem).into_iter().filter_map(|[row, from, since]| {
            let part = part(since, now, SLIDE)?;
            let to = height_of(row as i32, to.open);
            Some((row as i32, from + (to - from) * ease(part)))
        });
        let [from, since] = self.thumb;
        let rest = (f64::from(high) - THUMB) / 2.0;
        let thumb = match self.pull[1] != 0.0 {
            true => Some(from),
            false => part(since, now, BACK).map(|part| from + (rest - from) * ease(part)),
        };
        Seen {
            days: slid(self.days, to.days, now),
            years: slid(self.years, to.years, now),
            rows: rows.collect(),
            thumb,
        }
    }

    fn is_moving(&self, mem: &Mem, now: f64) -> bool {
        let is_so = |since: f64| part(since, now, SLIDE).is_some();
        let is_back = self.pull[1] == 0.0 && part(self.thumb[1], now, BACK).is_some();
        is_back
            || is_so(self.days[1])
            || is_so(self.years[1])
            || self.rows(mem).iter().any(|row| is_so(row[2]))
    }

    /// The pointer is so far down in the bar of the years, which is so high, with its button down: _setThumbPositionFromEventPosition.
    pub fn pulls(&mut self, down: i32, high: i32, now: f64) {
        let most = f64::from(high) - THUMB - 2.0 * MARGIN;
        let at = (f64::from(down) - THUMB / 2.0).max(MARGIN).min(most);
        self.thumb = [at, 0.0];
        let next = if self.is_pulled() {
            self.pull[1]
        } else {
            now + TICK
        };
        self.pull = [1.0 - (at - MARGIN) / (most - MARGIN) * 2.0, next];
    }

    pub fn is_pulled(&self) -> bool {
        self.pull[1] != 0.0
    }

    /// onScrollTimer: how far the years are by the pulls that were due, from there.
    pub fn pulled(&mut self, mut at: i32, now: f64) -> i32 {
        while self.is_pulled() && self.pull[1] <= now {
            let by = self.pull[0] * self.pull[0] * 10.0;
            let by = if self.pull[0] > 0.0 { -by } else { by };
            at = (f64::from(at) + by).floor() as i32;
            self.pull[1] += TICK;
        }
        at
    }

    /// A button went down that turns the months this way.
    pub fn holds(&mut self, by: i32, now: f64) {
        self.turn = [by.into(), now + HELD];
    }

    /// Which way that turns them now, if it is time.
    pub fn turns(&mut self, now: f64) -> Option<i32> {
        let [by, at] = self.turn;
        if at == 0.0 || at > now {
            return None;
        }
        self.turn[1] = now + AGAIN;
        Some(by as i32)
    }

    /// The button of the pointer is up.
    pub fn ends(&mut self, now: f64) -> bool {
        let was = std::mem::take(&mut self.pull);
        self.turn = [0.0; 2];
        if was[1] != 0.0 {
            self.thumb = [self.thumb[0].round(), now];
        }
        was[1] != 0.0
    }

    /// The number of the task that is to look at it next, and in how long, where the one that is to is too late or none is.
    fn next(&mut self, is_moving: bool, now: f64) -> Option<(u32, f64)> {
        let frame = is_moving.then_some(now + TICK);
        let all = [self.pull[1], self.turn[1]].into_iter();
        let all = all.filter(|at| *at != 0.0).chain(frame);
        let next = all.min_by(f64::total_cmp)?;
        if self.due != 0.0 && self.due <= next {
            return None;
        }
        self.number += 1;
        self.due = next;
        Some((self.number, (next - now).max(0.0)))
    }
}

/// What is to look at it next: see `Slides::next`.
pub fn next(mem: &mut Mem, r: Ref<Slides>, now: f64) -> Option<(u32, f64)> {
    let is_moving = mem.get(r).is_moving(mem, now);
    mem.edit(r).next(is_moving, now)
}

/// The task of this number is there. Whether it is the one that was to come.
pub fn comes(mem: &mut Mem, r: Ref<Slides>, number: u32) -> bool {
    let is_it = mem.get(r).number == number;
    if is_it {
        mem.edit(r).due = 0.0;
    }
    is_it
}

/// The calendar is to stand at another place than before. `jumps`: it does so at once.
pub fn follows(mem: &mut Mem, r: Ref<Slides>, [was, to]: [Place; 2], (jumps, now): (bool, f64)) {
    if was == to {
        return;
    }
    let begins = |old: [f64; 2], was: i32, to: i32| match (was == to, jumps) {
        (true, _) => old,
        (_, true) => [0.0; 2],
        _ => [slid(old, was, now).into(), now],
    };
    let own = mem.get(r);
    let (days, years) = (
        begins(own.days, was.days, to.days),
        begins(own.years, was.years, to.years),
    );
    let mut rows = own.rows(mem);
    if was.open != to.open {
        rows.retain(|row| part(row[2], now, SLIDE).is_some());
        for row in [was.open, to.open] {
            let there = rows.iter().position(|of| of[0] == f64::from(row));
            let from = there.map_or(height_of(row, was.open), |at| {
                let [_, from, since] = rows.remove(at);
                let part = part(since, now, SLIDE).expect("the others are gone");
                from + (height_of(row, was.open) - from) * ease(part)
            });
            rows.push([row.into(), from, now]);
        }
        if jumps {
            rows.clear();
        }
        let rows = rows.into_iter().flatten().map(Value::number);
        let rows = List::default().extend(mem, rows.collect::<Vec<_>>());
        mem.edit(r).rows = rows;
    }
    let own = mem.edit(r);
    (own.days, own.years) = (days, years);
}
