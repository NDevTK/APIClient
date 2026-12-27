//! Web Audio API §1.6 The AudioParam Interface: its timeline of events and the values that they give, as blink's audio_param_handler.cc
//! computes them.

use crate::compressor::smoothing;
use crate::state::State;
use math::{exp, pow};

/// How many time constants a target is approached for, and how near that is.
const CONSTANTS: f64 = 10.0;
const NEAR: f32 = 4.539_993e-5;

#[derive(Clone, PartialEq, Debug)]
pub enum Kind {
    Set,
    /// With the value from which it goes where nothing is before it, and the time of the call.
    Linear {
        from: f32,
        called: f64,
    },
    Exponential {
        from: f32,
        called: f64,
    },
    Target {
        constant: f64,
    },
    Curve {
        duration: f64,
        points: Vec<f32>,
        per_second: f64,
        end: f32,
    },
    /// Where a curve ends.
    CurveEnd,
    /// The value is held from here, of the ramp that was cancelled: whether that was exponential, its value and its time. `is_known`: the
    /// value of the event is what it had come to.
    Hold {
        ramp: Option<(bool, f32, f64)>,
        is_known: bool,
    },
}

#[derive(Clone, PartialEq, Debug)]
pub struct Event {
    pub kind: Kind,
    pub value: f32,
    pub time: f64,
    /// It was made since the last quantum.
    pub is_new: bool,
}

/// The clock of the context: the first frame that is not rendered, and what a quantum is.
#[derive(Clone, Copy, Debug)]
pub struct Clock {
    pub frame: u64,
    pub sample_rate: f64,
    pub quantum: usize,
}

impl Clock {
    pub fn time(self) -> f64 {
        self.frame as f64 / self.sample_rate
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Param {
    pub events: Vec<Event>,
    /// `[[current value]]`, without what is connected to it.
    pub value: f32,
    pub least: f32,
    pub most: f32,
    pub default: f32,
    pub is_audio_rate: bool,
}

fn linear(t: f64, (value1, time1): (f32, f64), (value2, time2): (f32, f64)) -> f32 {
    (f64::from(value1) + f64::from(value2 - value1) * (t - time1) / (time2 - time1)) as f32
}

fn exponential(t: f64, (value1, time1): (f32, f64), (value2, time2): (f32, f64)) -> f32 {
    if value1 == 0.0 || value1.is_sign_negative() != value2.is_sign_negative() {
        return value1;
    }
    let part = (t - time1) / (time2 - time1);
    (f64::from(value1) * pow(f64::from(value2 / value1), part)) as f32
}

/// The value that a curve has at a time.
pub fn on_curve(t: f64, start: f64, duration: f64, points: &[f32]) -> f32 {
    let last = points.len() - 1;
    let index = last as f64 / duration * (t - start);
    let k = (index as usize).min(last);
    let (c0, c1) = (points[k], points[(k + 1).min(last)]);
    c0 + (c1 - c0) * (index - k as f64).min(1.0) as f32
}

/// `HasSetTargetConverged`.
fn is_there(value: f32, target: f32, now: f64, start: f64, constant: f64) -> bool {
    if now > start + CONSTANTS * constant {
        return true;
    }
    match target == 0.0 {
        true => value.abs() < NEAR,
        false => (target - value).abs() < NEAR * value.abs(),
    }
}

impl Event {
    pub fn new(kind: Kind, value: f32, time: f64) -> Event {
        Event {
            kind,
            value,
            time,
            is_new: true,
        }
    }

    pub fn curve(points: Vec<f32>, time: f64, duration: f64) -> Event {
        let end = *points.last().expect("two points at least");
        let per_second = (points.len() - 1) as f64 / duration;
        let kind = Kind::Curve {
            duration,
            points,
            per_second,
            end,
        };
        Event::new(kind, 0.0, time)
    }

    /// Whether it is one that another may stand in the middle of.
    fn is_mark(&self) -> bool {
        matches!(self.kind, Kind::CurveEnd | Kind::Hold { .. })
    }

    fn is_ramp(&self) -> bool {
        matches!(self.kind, Kind::Linear { .. } | Kind::Exponential { .. })
    }
}

/// `IsEventCurrent`: whether the event still says something at this frame.
fn is_current(event: &Event, next: Option<&Event>, frame: u64, rate: f64) -> bool {
    let Some(next) = next else {
        return true;
    };
    let frame = frame as f64;
    if next.time * rate >= frame {
        return true;
    }
    let own = event.time * rate;
    let sets = matches!(event.kind, Kind::Set | Kind::CurveEnd);
    sets && own <= frame && frame < own + 1.0
}

/// Where the values of a range are written, and how far that is.
struct Pen<'a> {
    values: &'a mut [f32],
    at: usize,
    frame: u64,
    value: f32,
}

impl Pen<'_> {
    fn fill(&mut self, to: usize, value: f32) {
        self.values[self.at..to].fill(value);
        self.at = to;
    }
}

impl Event {
    /// The numbers of a kind come behind that of the kind.
    fn state(&mut self, state: &mut State<'_>) {
        let mut number = match self.kind {
            Kind::Set => 0,
            Kind::Linear { .. } => 1,
            Kind::Exponential { .. } => 2,
            Kind::Target { .. } => 3,
            Kind::Curve { .. } => 4,
            Kind::CurveEnd => 5,
            Kind::Hold { .. } => 6,
        };
        let was = number;
        state.size(&mut number);
        if number != was {
            let (from, called) = (0.0, 0.0);
            self.kind = match number {
                1 => Kind::Linear { from, called },
                2 => Kind::Exponential { from, called },
                3 => Kind::Target { constant: 0.0 },
                4 => Kind::Curve {
                    duration: 0.0,
                    points: Vec::new(),
                    per_second: 0.0,
                    end: 0.0,
                },
                5 => Kind::CurveEnd,
                _ => Kind::Hold {
                    ramp: None,
                    is_known: false,
                },
            };
        }
        state.float(&mut self.value);
        state.double(&mut self.time);
        state.flag(&mut self.is_new);
        match &mut self.kind {
            Kind::Set | Kind::CurveEnd => {}
            Kind::Linear { from, called } | Kind::Exponential { from, called } => {
                state.float(from);
                state.double(called);
            }
            Kind::Target { constant } => state.double(constant),
            Kind::Curve {
                duration,
                points,
                per_second,
                end,
            } => {
                state.double(duration);
                state.floats(points);
                state.double(per_second);
                state.float(end);
            }
            Kind::Hold { ramp, is_known } => {
                state.flag(is_known);
                let mut is_there = ramp.is_some();
                state.flag(&mut is_there);
                if is_there {
                    let (is_exponential, value, time) = ramp.get_or_insert_default();
                    state.flag(is_exponential);
                    state.float(value);
                    state.double(time);
                }
            }
        }
    }
}

impl Param {
    pub fn state(&mut self, state: &mut State<'_>) {
        let numbers = [
            &mut self.value,
            &mut self.least,
            &mut self.most,
            &mut self.default,
        ];
        numbers.into_iter().for_each(|own| state.float(own));
        state.flag(&mut self.is_audio_rate);
        let new = || Event::new(Kind::Set, 0.0, 0.0);
        state.all(&mut self.events, new, |own, state| own.state(state));
    }

    pub fn new(default: f32, [least, most]: [f32; 2], is_audio_rate: bool) -> Param {
        Param {
            events: Vec::new(),
            value: default,
            least,
            most,
            default,
            is_audio_rate,
        }
    }

    pub fn set(&mut self, value: f32) {
        self.value = value.clamp(self.least, self.most);
    }

    /// Drops the events that nothing asks for any more, but for the last.
    fn forget(&mut self, count: usize) {
        let count = count.min(self.events.len().saturating_sub(1));
        self.events.drain(..count);
    }

    /// `InsertEvent`, or the event that it would be in the middle of or that would be in its own.
    pub fn insert(&mut self, event: Event, clock: Clock) -> Result<(), Event> {
        let events = &self.events;
        let is_past = |i: &usize| {
            let next = events.get(i + 1);
            !is_current(&events[*i], next, clock.frame, clock.sample_rate)
        };
        let past = (0..events.len()).take_while(is_past).count();
        self.forget(past);
        if self.events.is_empty() {
            if let Kind::Linear { from, .. } | Kind::Exponential { from, .. } = event.kind {
                self.events.push(Event::new(Kind::Set, from, clock.time()));
            } else {
                self.events.push(event);
                return Ok(());
            }
        }
        let at = self.events.partition_point(|of| of.time <= event.time);
        let last = at.min(self.events.len() - 1);
        for old in self.events[..=last]
            .iter()
            .rev()
            .filter(|_| !event.is_mark())
        {
            if old.is_mark() {
                continue;
            }
            let is_in = match (&event.kind, &old.kind) {
                (
                    Kind::Curve { duration, .. },
                    Kind::Curve {
                        duration: other, ..
                    },
                ) => event.time < old.time + other && old.time < event.time + duration,
                (Kind::Curve { duration, .. }, _) => {
                    old.time > event.time && old.time < event.time + duration
                }
                (_, Kind::Curve { duration, .. }) => {
                    event.time >= old.time && event.time < old.time + duration
                }
                _ => false,
            };
            if is_in {
                return Err(old.clone());
            }
            if old.time < event.time {
                break;
            }
        }
        self.events.insert(at, event);
        Ok(())
    }

    /// `cancelScheduledValues`.
    pub fn cancel(&mut self, time: f64) {
        let is_first = |event: &Event| {
            event.time >= time
                || matches!(event.kind, Kind::Curve { duration, .. } if event.time + duration > time)
        };
        if let Some(first) = self.events.iter().position(is_first) {
            self.events.truncate(first);
        }
    }

    /// `cancelAndHoldAtTime`.
    pub fn hold(&mut self, time: f64, clock: Clock) {
        let after = self.events.partition_point(|event| event.time <= time);
        let before = after.checked_sub(1);
        let goes_on = |i: &usize| {
            let kind = &self.events[*i].kind;
            matches!(kind, Kind::Target { .. } | Kind::Curve { .. })
        };
        let mut from = match before.filter(goes_on) {
            Some(before) => before,
            None if after == self.events.len() => return,
            None => after,
        };
        let event = &self.events[from];
        let hold = |ramp| {
            let is_known = false;
            Event::new(Kind::Hold { ramp, is_known }, 0.0, time)
        };
        let mut new = Vec::new();
        match &event.kind {
            Kind::Linear { .. } => new.push(hold(Some((false, event.value, event.time)))),
            Kind::Exponential { .. } => new.push(hold(Some((true, event.value, event.time)))),
            Kind::Target { .. } if event.time < time => {
                from += 1;
                new.push(hold(None));
            }
            Kind::Curve {
                duration,
                points,
                per_second,
                ..
            } if event.time < time => {
                if time > event.time + duration {
                    from += 1;
                } else {
                    let end = on_curve(time, event.time, *duration, points);
                    let duration = time - event.time;
                    let kind = Kind::Curve {
                        duration,
                        points: points.clone(),
                        per_second: *per_second,
                        end,
                    };
                    new.push(Event::new(kind, event.value, event.time));
                    new.push(Event::new(Kind::Set, end, event.time + duration));
                }
            }
            _ => {}
        }
        self.events.truncate(from);
        for event in new {
            // What it could be in the middle of was just taken away.
            let _ = self.insert(event, clock);
        }
    }

    /// `HasSampleAccurateValues`, but for what is connected to it: whether the quantum has more than one value.
    pub fn moves(&self, clock: Clock) -> bool {
        let Some(first) = self.events.first() else {
            return false;
        };
        let now = clock.time();
        let end = (clock.frame + clock.quantum as u64) as f64 / clock.sample_rate;
        let waits = matches!(
            first.kind,
            Kind::Target { .. } | Kind::Set | Kind::Curve { .. }
        );
        if first.time > end && waits {
            return false;
        }
        if self.events.len() >= 2 {
            return true;
        }
        match &first.kind {
            Kind::Target { .. } => first.time <= end,
            Kind::Curve { duration, .. } => first.time <= now && now < first.time + duration,
            _ => first.time >= now,
        }
    }

    /// `ValueForContextTime`: the one value of a quantum.
    pub fn steady(&mut self, clock: Clock) -> f32 {
        let is_begun = self
            .events
            .first()
            .is_some_and(|event| clock.time() >= event.time);
        if is_begun {
            let mut value = [0.0];
            let control = clock.sample_rate / clock.quantum as f64;
            self.range(clock, control, &mut value);
            self.set(value[0]);
        }
        self.value
    }

    /// `CalculateTimelineValues`: the value of each frame.
    pub fn moving(&mut self, clock: Clock, values: &mut [f32]) {
        self.range(clock, clock.sample_rate, values);
        self.set(*values.last().expect("a frame"));
    }

    fn range(&mut self, clock: Clock, control: f64, values: &mut [f32]) {
        self.values(clock, control, values);
        for value in values {
            *value = value.min(self.most).max(self.least);
        }
    }

    /// `ValuesForFrameRangeImpl`.
    fn values(&mut self, clock: Clock, control: f64, values: &mut [f32]) {
        let (start, rate) = (clock.frame, clock.sample_rate);
        let end = start + values.len() as u64;
        let first = self.events.first().map(|event| event.time);
        let Some(first) = first.filter(|first| end as f64 / rate > *first) else {
            return values.fill(self.value);
        };
        self.clamp(clock.time());
        if self.is_past(clock) {
            return values.fill(self.value);
        }
        let mut pen = Pen {
            values,
            at: 0,
            frame: start,
            value: self.value,
        };
        // After the clamp the first may be another.
        let first = first.max(self.events[0].time);
        if first > start as f64 / rate {
            let to = (first * rate).ceil().min(end as f64) as u64 - start;
            let to = (to as usize).min(pen.values.len());
            pen.fill(to, self.value);
            pen.frame += to as u64;
        }
        let mut past = 0;
        for i in 0..self.events.len() {
            if pen.at == pen.values.len() {
                break;
            }
            if !is_current(&self.events[i], self.events.get(i + 1), pen.frame, rate) {
                past += 1;
                continue;
            }
            self.follow(i, &mut pen, rate, control);
            let (value2, time2, ramp) = self.ahead(i, end as f64 / rate + 1.0);
            let event = &self.events[i];
            let limit = match end as f64 > time2 * rate {
                true => (time2 * rate).ceil() as u64,
                false => end,
            };
            let to = (limit.saturating_sub(start) as usize).min(pen.values.len());
            let to = to.max(pen.at);
            let from = (event.value, event.time);
            match (ramp, &event.kind) {
                (Some(false), _) => ramp_linear(&mut pen, to, from, (value2, time2), rate),
                (Some(true), _) => ramp_exponential(&mut pen, to, from, (value2, time2), rate),
                (None, Kind::Target { constant }) => {
                    approach(&mut pen, (to, limit), from, *constant, (rate, control));
                }
                (None, Kind::Curve { .. }) => trace(&mut pen, event, (start, end), to, rate),
                (None, Kind::Hold { is_known, .. }) => {
                    let frame = event.time * rate;
                    let now = pen.frame as f64;
                    if *is_known {
                        pen.value = event.value;
                    } else if i > 0
                        && frame <= now
                        && now < frame + 1.0
                        && let Kind::Target { constant } = self.events[i - 1].kind
                    {
                        let by = smoothing(f64::from(constant as f32), control) as f32;
                        pen.value += (self.events[i - 1].value - pen.value) * by;
                    }
                    let value = pen.value;
                    pen.fill(to, value);
                    pen.frame = limit;
                }
                _ => {
                    pen.value = event.value;
                    pen.fill(to, event.value);
                    pen.frame = limit;
                }
            }
        }
        let (to, value) = (pen.values.len(), pen.value);
        pen.fill(to, value);
        if past > 0 {
            self.forget(past);
        }
    }

    /// `ClampNewEventsToCurrentTime`.
    fn clamp(&mut self, now: f64) {
        let mut is_other = false;
        for event in &mut self.events {
            let is_curve = matches!(event.kind, Kind::Curve { .. } | Kind::CurveEnd);
            if std::mem::take(&mut event.is_new) && !is_curve && event.time < now {
                event.time = now;
                is_other = true;
            }
        }
        if is_other {
            self.events.sort_by(|a, b| a.time.total_cmp(&b.time));
        }
    }

    /// `HandleAllEventsInThePast`.
    fn is_past(&mut self, clock: Clock) -> bool {
        let last = self.events.last().expect("there is one");
        let now = clock.time();
        if last.time + 1.5 * clock.quantum as f64 / clock.sample_rate >= now {
            return false;
        }
        if let Kind::Target { constant } = last.kind {
            if !is_there(self.value, last.value, now, last.time, constant) {
                return false;
            }
            self.value = last.value;
        }
        self.forget(self.events.len());
        true
    }

    /// `ProcessSetTargetFollowedByRamp`: a ramp behind a target begins where that has come to.
    fn follow(&mut self, i: usize, pen: &mut Pen<'_>, rate: f64, control: f64) {
        let is_followed = self.events.get(i + 1).is_some_and(Event::is_ramp);
        let event = &mut self.events[i];
        let Kind::Target { constant } = event.kind else {
            return;
        };
        if !is_followed {
            return;
        }
        let now = pen.frame as f64 / rate;
        if (2.0 * rate * event.time - (2 * pen.frame) as f64 + 1.0).abs() <= 1.0 {
            let part = exp(-(now - event.time) / constant);
            let away = f64::from(pen.value - event.value);
            pen.value = (f64::from(event.value) + away * part) as f32;
        } else {
            pen.value += (event.value - pen.value) * smoothing(constant, control) as f32;
        }
        *event = Event {
            is_new: false,
            ..Event::new(Kind::Set, pen.value, now)
        };
    }

    /// `HandleCancelValues`: the value and the time that an event goes to, and whether by a ramp and an exponential one.
    fn ahead(&mut self, i: usize, none: f64) -> (f32, f64, Option<bool>) {
        let (event, rest) = self.events[i..].split_first_mut().expect("the event");
        let own = (event.value, event.time);
        let Some(next) = rest.first_mut() else {
            return (event.value, none, None);
        };
        let ramp = match next.kind {
            Kind::Linear { .. } => Some(false),
            Kind::Exponential { .. } => Some(true),
            _ => None,
        };
        let starts = !matches!(event.kind, Kind::Curve { .. } | Kind::Target { .. });
        if let Kind::Hold {
            ramp: Some((is_exponential, value, time)),
            is_known,
        } = &mut next.kind
            && starts
        {
            if !std::mem::replace(is_known, true) {
                let of = if *is_exponential { exponential } else { linear };
                next.value = of(next.time, own, (*value, *time));
            }
            return (next.value, next.time, Some(*is_exponential));
        }
        (next.value, next.time, ramp)
    }
}

/// `ProcessLinearRamp`.
fn ramp_linear(
    pen: &mut Pen<'_>,
    to: usize,
    (value1, time1): (f32, f64),
    (value2, time2): (f32, f64),
    rate: f64,
) {
    let long = time2 - time1;
    let k = match long <= f64::from(f32::MIN_POSITIVE) {
        true => 0.0,
        false => (1.0 / long) as f32,
    };
    let by = value2 - value1;
    if to > pen.at {
        let step = (1.0 / rate) as f32;
        let begins = (pen.frame as f64 / rate - time1) as f32;
        let mut four = [0.0, 1.0, 2.0, 3.0].map(|i: f32| (step * i + begins) * (k * by) + value1);
        let more = (4.0 / rate * f64::from(k) * f64::from(by)) as f32;
        let (whole, _) = pen.values[pen.at..to].as_chunks_mut::<4>();
        for out in &mut *whole {
            *out = four;
            four = four.map(|v| v + more);
        }
        let count = whole.len() * 4;
        pen.at += count;
        pen.frame += count as u64;
    }
    if pen.at >= 1 {
        pen.value = pen.values[pen.at - 1];
    }
    while pen.at < to {
        let x = ((pen.frame as f64 / rate - time1) * f64::from(k)) as f32;
        pen.value = value1 + x * by;
        pen.values[pen.at] = pen.value;
        pen.at += 1;
        pen.frame += 1;
    }
}

/// `ProcessExponentialRamp`.
fn ramp_exponential(
    pen: &mut Pen<'_>,
    to: usize,
    (value1, time1): (f32, f64),
    (value2, time2): (f32, f64),
    rate: f64,
) {
    if value1 * value2 <= 0.0 || time1 >= time2 {
        pen.value = value1;
        return pen.fill(to, value1);
    }
    let long = time2 - time1;
    let by = pow(f64::from(value2 / value1), 1.0 / (long * rate));
    let part = (pen.frame as f64 / rate - time1) / long;
    let start = f64::from(value1) * pow(f64::from(value2) / f64::from(value1), part);
    pen.value = start as f32;
    let mut sum = f64::from(pen.value);
    while pen.at < to {
        pen.value = sum as f32;
        sum *= by;
        pen.values[pen.at] = pen.value;
        pen.at += 1;
        pen.frame += 1;
    }
    if pen.frame as f64 > time2 * rate - 0.5 {
        pen.value = value2;
    }
}

/// `ProcessSetTarget`.
fn approach(
    pen: &mut Pen<'_>,
    (to, limit): (usize, u64),
    (target, start): (f32, f64),
    constant: f64,
    (rate, control): (f64, f64),
) {
    let constant = f64::from(constant as f32);
    let by = smoothing(constant, control) as f32;
    let (first, now) = (start * rate, pen.frame as f64);
    if first <= now && now < first + 1.0 {
        let part = exp(-(now / rate - start) / constant);
        pen.value = (f64::from(target) + f64::from(pen.value - target) * part) as f32;
    } else {
        pen.value += (target - pen.value) * by;
    }
    if is_there(pen.value, target, now / rate, start, constant) {
        pen.frame += (to - pen.at) as u64;
        return pen.fill(to, target);
    }
    let c = by;
    let steps = [
        0.0,
        c,
        c * (2.0 - c),
        c * ((c - 3.0) * c + 3.0),
        c * (c * ((4.0 - c) * c - 6.0) + 4.0),
    ];
    let (fours, rest) = pen.values[pen.at..to].as_chunks_mut::<4>();
    for out in fours {
        let away = target - pen.value;
        *out = std::array::from_fn(|i| pen.value + away * steps[i]);
        pen.value += away * steps[4];
    }
    for out in rest {
        *out = pen.value;
        pen.value += (target - pen.value) * by;
    }
    pen.at = to;
    if to >= 1 {
        pen.value = pen.values[to - 1];
    }
    pen.frame = limit;
}

/// `ProcessSetValueCurve`.
fn trace(pen: &mut Pen<'_>, event: &Event, (start, end): (u64, u64), next: usize, rate: f64) {
    let Kind::Curve {
        duration,
        points,
        per_second,
        end: last,
    } = &event.kind
    else {
        unreachable!("a curve is traced");
    };
    let per_frame = per_second / rate;
    let ends = (rate * (event.time + duration)).ceil();
    let ends = if end as f64 > ends { ends as u64 } else { end };
    let to = (ends.saturating_sub(start) as usize).min(next);
    let mut index = 0.0;
    if event.time < pen.frame as f64 / rate {
        index = per_frame * (pen.frame as f64 - event.time * rate);
    }
    pen.value = *last;
    let most = points.len() - 1;
    let mut k = 0;
    while to > pen.at && to - pen.at >= 4 {
        for i in 0..4 {
            let at = index as f32 + (k + i) as f32 * per_frame as f32;
            let first = at.min(most as f32) as usize;
            let second = (at + 1.0).min(most as f32) as usize;
            let part = (at - first as f32).min(1.0);
            pen.values[pen.at + i] = points[first] + (points[second] - points[first]) * part;
        }
        pen.at += 4;
        k += 4;
    }
    if pen.at >= 1 {
        pen.value = pen.values[pen.at - 1];
    }
    while pen.at < to {
        let at = index + k as f64 * per_frame;
        let first = (at as usize).min(most);
        let (c0, c1) = (points[first], points[(first + 1).min(most)]);
        let part = (at - first as f64).min(1.0);
        pen.value = (f64::from(c0) + f64::from(c1 - c0) * part) as f32;
        pen.values[pen.at] = pen.value;
        pen.at += 1;
        k += 1;
    }
    if pen.at < next {
        pen.value = *last;
        pen.fill(next, *last);
    }
    pen.frame += next as u64;
}
