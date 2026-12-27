//! SMIL Animation 3 §3.6 The Timing Model: when each animation element of a page is active, as Blink's SVGSMILElement and SMILTimeContainer
//! find it. All of it is numbers: what is read of the page and told to it is `super`'s.

use super::time::Time;

/// From when to when an element is active: "current interval".
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Interval {
    pub begin: Time,
    pub end: Time,
}

impl Interval {
    pub const NONE: Interval = Interval {
        begin: Time::UNRESOLVED,
        end: Time::UNRESOLVED,
    };

    pub fn is_some(&self) -> bool {
        self.begin.is_finite()
    }

    pub fn has(&self, time: Time) -> bool {
        self.begin <= time && time < self.end
    }
}

/// What an instance time came from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Origin {
    Attribute,
    Script,
    /// Another element, an event of the page among them.
    Other,
}

/// "Instance time list", the first one first.
pub type Times = Vec<(Time, Origin)>;

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
#[repr(u8)]
pub enum State {
    #[default]
    Inactive,
    Active,
    Frozen,
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Restart {
    #[default]
    Always,
    WhenNotActive,
    Never,
}

/// What an element goes by that another one does. `is_begin`: whether it gives a time to begin, and not one to end.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Link {
    pub to: usize,
    pub is_begin: bool,
    pub by: By,
    pub offset: Time,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum By {
    Begin,
    End,
    Repeat(u32),
}

/// What the attributes say, each `UNRESOLVED` where nothing.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Said {
    pub duration: Time,
    pub repeat_duration: Time,
    /// Infinite for `indefinite`.
    pub repeat_count: Option<f64>,
    pub least: Time,
    pub most: Time,
    pub restart: Restart,
    pub freezes: bool,
    pub has_end: bool,
    /// `end` names something that may still come.
    pub has_open_end: bool,
}

#[derive(Clone, Debug)]
pub struct Element {
    /// The place of its container among them.
    pub of: usize,
    pub said: Said,
    pub begins: Times,
    pub ends: Times,
    pub interval: Interval,
    pub before: Interval,
    pub state: State,
    pub waits: bool,
    /// Something changed by which the interval may be another.
    pub is_stale: bool,
    pub is_new: bool,
    /// How often it had begun again when that was looked at last.
    pub repeat: u32,
    /// When it has its next turn.
    pub next: Time,
    /// Somebody hears of each time that it begins again.
    pub tells_repeats: bool,
    pub links: Vec<Link>,
}

/// SMILTimeContainer: the clock of an outermost `svg`.
#[derive(Clone, Copy, Debug)]
pub struct Clock {
    /// The time that its elements were brought to last.
    pub at: Time,
    pub is_started: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Event {
    End,
    Begin,
    Repeat,
}

/// How far an element is in one time through its values, and how many are behind it.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Progress {
    pub share: f64,
    pub repeat: u32,
}

impl Element {
    pub fn new(of: usize, said: Said) -> Element {
        Element {
            of,
            said,
            begins: Vec::new(),
            ends: Vec::new(),
            interval: Interval::NONE,
            before: Interval::NONE,
            state: State::Inactive,
            waits: true,
            is_stale: false,
            is_new: false,
            repeat: 0,
            next: Time::UNRESOLVED,
            tells_repeats: false,
            links: Vec::new(),
        }
    }

    /// "Simple duration".
    pub fn simple(&self) -> Time {
        self.said.duration.min(Time::INDEFINITE)
    }

    /// SVGSMILElement::RepeatingDuration.
    pub fn repeating(&self) -> Time {
        let simple = self.simple();
        let (count, most) = (self.said.repeat_count, self.said.repeat_duration);
        if !simple.is_some() || count.is_none() && most == Time::UNRESOLVED {
            return simple;
        }
        let counted = match count {
            Some(count) if count.is_finite() => Time((simple.0 as f64 * count) as i64),
            _ => Time::INDEFINITE,
        };
        most.min(Time::INDEFINITE).min(counted)
    }

    /// §3.3.4 Computing the active duration: when it ends that begins then.
    fn end_of(&self, begin: Time) -> Time {
        let mut end = Time::INDEFINITE;
        if !self.ends.is_empty() {
            match self.ends.iter().find(|(time, _)| *time > begin) {
                Some((next, _)) => end = *next,
                None if self.said.has_open_end || !self.said.has_end => {}
                None => return Time::UNRESOLVED,
            }
        }
        let said = &self.said;
        let is_bare = said.duration == Time::UNRESOLVED
            && said.repeat_duration == Time::UNRESOLVED
            && said.repeat_count.is_none();
        let length = match () {
            () if is_bare => end.less(begin),
            () if !end.is_finite() => self.repeating(),
            () => self.repeating().min(end.less(begin)),
        };
        let least = if said.least == Time::UNRESOLVED || said.least < Time::ZERO {
            Time::ZERO
        } else {
            said.least
        };
        let most = if said.most == Time::UNRESOLVED || said.most <= Time::ZERO {
            Time::INDEFINITE
        } else {
            said.most
        };
        let (least, most) = match least > most {
            true => (Time::ZERO, Time::INDEFINITE),
            false => (least, most),
        };
        begin.plus(length.max(least).min(most))
    }

    /// The interval that `after` is before and that ends behind `past`.
    fn resolve(&mut self, mut after: Time, past: Time) -> Interval {
        let is_first = self.waits;
        let mut from = 0;
        while let Some(at) = (from..self.begins.len()).find(|at| self.begins[*at].0 >= after) {
            let begin = self.begins[at].0;
            if !begin.is_finite() {
                break;
            }
            let end = self.end_of(begin);
            if end == Time::UNRESOLVED {
                break;
            }
            let own = Interval { begin, end };
            if end > past {
                return own;
            }
            if is_first && end > Time::ZERO {
                (self.interval, self.waits) = (own, false);
            }
            // One without a length is behind itself.
            (from, after) = (at + 1, end);
        }
        Interval::NONE
    }

    /// Whether another interval is looked for, and whether this one ends elsewhere now.
    fn restarts(&mut self, now: Time) -> (bool, bool) {
        let is_over = !self.interval.is_some() || self.interval.end <= now;
        match self.said.restart {
            Restart::Never if !self.waits => return (false, false),
            _ if is_over => return (true, false),
            Restart::Always => {}
            _ => return (false, false),
        }
        let next = self.begins.iter().find(|of| of.0 > self.interval.begin);
        match next {
            Some((next, _)) if *next < self.interval.end => {
                self.interval.end = *next;
                (self.interval.end <= now, true)
            }
            _ => (false, false),
        }
    }

    /// SVGSMILElement::UpdateInterval, and what those that go by it hear of its intervals.
    fn update(&mut self, now: Time, news: &mut Vec<News>) {
        if std::mem::take(&mut self.is_stale) && self.interval.is_some() {
            if now < self.interval.begin {
                self.interval = Interval::NONE;
            } else if now < self.interval.end {
                let end = self.end_of(self.interval.begin);
                if end == Time::UNRESOLVED {
                    self.interval = Interval::NONE;
                    self.waits |= !self.before.is_some();
                } else if end != self.interval.end {
                    self.interval.end = end;
                    news.push(News::Interval(self.interval));
                }
            }
        }
        let (goes_on, is_cut) = self.restarts(now);
        if is_cut {
            news.push(News::Interval(self.interval));
        }
        if !goes_on {
            return;
        }
        let after = match () {
            () if self.waits => Time::EARLIEST,
            () if self.interval.is_some() => self.interval.end,
            () if self.before.is_some() => self.before.end,
            () => Time::EARLIEST,
        };
        let next = self.resolve(after, now);
        if next == self.interval {
            return;
        }
        self.is_new = true;
        if self.interval.is_some() {
            self.before = self.interval;
        }
        self.interval = next;
        if !next.is_some() {
            return;
        }
        news.push(News::Interval(next));
        let before = self.before;
        if before.is_some() {
            for all in [&mut self.begins, &mut self.ends] {
                all.retain(|(time, from)| *from != Origin::Script || *time >= before.end);
            }
        }
    }

    /// That which counts at a time: the one before where the next has not begun.
    pub fn interval_at(&self, now: Time) -> Interval {
        match self.interval.is_some() {
            true if self.before.is_some() && now < self.interval.begin => self.before,
            true => self.interval,
            false => self.before,
        }
    }

    fn state_in(&self, of: Interval, now: Time) -> State {
        match () {
            () if of.is_some() && of.has(now) => State::Active,
            () if !self.waits && self.said.freezes => State::Frozen,
            () => State::Inactive,
        }
    }

    /// SVGSMILElement::ComputeNextIntervalTime.
    fn turn_after(&self, now: Time, has_repeats: bool) -> Time {
        let mut next = Time::UNRESOLVED;
        if self.interval.is_some() {
            let Interval { begin, end } = self.interval;
            let simple = self.simple();
            if now < begin {
                next = begin;
            } else if now < end {
                next = end;
                if has_repeats && self.tells_repeats && simple.is_some() {
                    let into = now.0 - begin.0;
                    next = end.min(Time(now.0 + (simple.0 - into % simple.0)));
                }
            }
        }
        let begins = self.begins.iter().find(|(time, _)| *time > now);
        match begins {
            Some((time, _)) if time.is_finite() => next.min(*time),
            _ => next,
        }
    }

    /// SVGSMILElement::CalculateProgressState.
    pub fn progress(&self, now: Time) -> Progress {
        let simple = self.simple();
        let one = |share| Progress { share, repeat: 0 };
        if simple == Time::INDEFINITE {
            return one(0.0);
        }
        if !simple.is_some() {
            return one(1.0);
        }
        let own = self.interval_at(now);
        let into = now.less(own.begin);
        let all = self.repeating();
        let (count, rest) = if now >= own.end || into > all {
            let length = if now >= own.end {
                own.end.less(own.begin)
            } else {
                all
            };
            if !length.is_finite() {
                return one(0.0);
            }
            // At the end of a whole one it is at that end, and not at the beginning of another.
            match (length.0 / simple.0, length.0 % simple.0) {
                (count, 0) => (count - 1, simple.0),
                (count, rest) => (count, rest - 1),
            }
        } else {
            (into.0 / simple.0, into.0 % simple.0)
        };
        Progress {
            share: rest as f64 / simple.0 as f64,
            repeat: u32::try_from(count).unwrap_or(0),
        }
    }

    /// Whether it makes something of its target.
    pub fn contributes(&self, now: Time) -> bool {
        match self.state {
            State::Active => self.said.freezes || now <= self.interval.begin.plus(self.repeating()),
            State::Frozen => true,
            State::Inactive => false,
        }
    }

    /// Which of two that change the same goes over the other: the one that began later.
    pub fn began(&self, now: Time) -> Time {
        match self.state == State::Frozen && now < self.interval.begin {
            true => self.before.begin,
            false => self.interval.begin,
        }
    }

    fn put(&mut self, is_begin: bool, time: Time, origin: Origin) {
        let all = if is_begin {
            &mut self.begins
        } else {
            &mut self.ends
        };
        let at = all.partition_point(|of| of.0 < time);
        let mut same = all[at..].iter().take_while(|of| of.0 == time);
        if !same.any(|of| of.1 == origin) {
            all.insert(at, (time, origin));
        }
        self.is_stale = true;
    }
}

/// What is told to those that go by an element.
#[derive(Clone, Copy, Debug)]
enum News {
    Interval(Interval),
    Repeat(u32, Time),
}

/// All elements of a page with their clocks.
#[derive(Default)]
pub struct Timeline {
    pub clocks: Vec<Clock>,
    pub elements: Vec<Element>,
    /// What happened to which, in its order.
    pub events: Vec<(usize, Event)>,
}

impl Timeline {
    /// SVGSMILElement::InstanceListChanged, and what comes of it for others: a new time may give them one as well.
    pub fn changed(&mut self, at: usize) {
        let mut news = Vec::new();
        self.settle(at, &mut news);
        self.tell(news.into_iter().map(|news| (at, news)).collect());
    }

    /// Gives an element a time, by a script or an event.
    pub fn give(&mut self, at: usize, is_begin: bool, time: Time, origin: Origin) {
        self.elements[at].put(is_begin, time, origin);
        self.changed(at);
    }

    /// One that goes by another hears what that is doing.
    pub fn joins(&mut self, from: usize, to: usize) {
        let interval = self.elements[from].interval;
        if interval.is_some() && self.hears(from, to, News::Interval(interval)) {
            self.changed(to);
        }
    }

    fn settle(&mut self, at: usize, news: &mut Vec<News>) {
        let now = self.clocks[self.elements[at].of].at;
        let own = &mut self.elements[at];
        own.update(now, news);
        let before = now.less(Time::LEAST);
        if own.state == State::Active {
            own.state = own.state_in(own.interval_at(before), before);
        }
        // The one before may not have ended for those that hear of it.
        own.next = match own.before.is_some() && before < own.before.end {
            true => own.before.end,
            false => own.turn_after(before, true),
        };
    }

    /// Whether an element got a time by what another did.
    fn hears(&mut self, from: usize, to: usize, news: News) -> bool {
        let links = self.elements[from].links.clone();
        let mut has = false;
        for link in links.iter().filter(|link| link.to == to) {
            let time = match (news, link.by) {
                (News::Interval(of), By::Begin) => of.begin,
                (News::Interval(of), By::End) => of.end,
                (News::Repeat(count, time), By::Repeat(of)) if count == of => time,
                _ => continue,
            };
            let time = time.plus(link.offset);
            if time.is_finite() {
                self.elements[to].put(link.is_begin, time, Origin::Other);
                has = true;
            }
        }
        has
    }

    /// NotifyDependents: each that goes by one hears of it before the next one does. One whose own news these come from is not told again.
    fn tell(&mut self, news: Vec<(usize, News)>) {
        // Who is to hear what of whom, the first one last, with those that the news went through.
        let mut open: Vec<(usize, News, Vec<usize>, usize)> = Vec::new();
        let who = |elements: &[Element], from: usize, news: News, way: &[usize]| {
            let mut all: Vec<usize> = Vec::new();
            for link in &elements[from].links {
                if !all.contains(&link.to) {
                    all.push(link.to);
                }
            }
            let mut way = way.to_vec();
            way.push(from);
            let all = all.into_iter().rev();
            all.map(move |to| (from, news, way.clone(), to))
                .collect::<Vec<_>>()
        };
        for (from, news) in news.into_iter().rev() {
            open.extend(who(&self.elements, from, news, &[]));
        }
        while let Some((from, news, way, to)) = open.pop() {
            if !self.hears(from, to, news) || way.contains(&to) {
                continue;
            }
            let mut news = Vec::new();
            self.settle(to, &mut news);
            for news in news.into_iter().rev() {
                open.extend(who(&self.elements, to, news, &way));
            }
        }
    }

    fn of(&self, clock: usize) -> impl Iterator<Item = usize> + '_ {
        let all = self.elements.iter().enumerate();
        all.filter(move |(_, of)| of.of == clock).map(|(at, _)| at)
    }

    /// The first turn that an element of a clock has.
    pub fn next(&self, clock: usize) -> Time {
        let all = self.of(clock).map(|at| self.elements[at].next);
        all.min().unwrap_or(Time::UNRESOLVED)
    }

    /// SMILTimeContainer::UpdateIntervals: all that have a turn by now.
    fn turns(&mut self, clock: usize, is_sought: bool) {
        let now = self.clocks[clock].at;
        while let Some(at) = self.of(clock).min_by_key(|at| self.elements[*at].next)
            && self.elements[at].next <= now
        {
            let own = &mut self.elements[at];
            let mut news = Vec::new();
            own.update(now, &mut news);
            self.tell(news.into_iter().map(|news| (at, news)).collect());
            let own = &mut self.elements[at];
            let was_active = own.state == State::Active;
            own.state = own.state_in(own.interval, now);
            let is_active = own.state == State::Active;
            let is_again = std::mem::take(&mut own.is_new)
                && own.before.is_some()
                && own.before.end == own.interval.begin;
            let mut events = Vec::new();
            if was_active && !is_active || is_again {
                events.push(Event::End);
            }
            let mut news = Vec::new();
            if own.contributes(now) {
                if !was_active && is_active || is_again {
                    events.push(Event::Begin);
                    own.waits = false;
                }
                let repeat = own.progress(now).repeat;
                if !is_sought {
                    if repeat != own.repeat && repeat > 0 {
                        events.push(Event::Repeat);
                        news.push((at, News::Repeat(repeat, now)));
                    }
                    own.repeat = repeat;
                }
            }
            own.next = own.turn_after(now, !is_sought);
            if !is_sought {
                self.events
                    .extend(events.into_iter().map(|event| (at, event)));
            }
            self.tell(news);
        }
    }

    /// Brings a clock forwards to a time.
    pub fn advance(&mut self, clock: usize, to: Time) {
        self.turns(clock, false);
        loop {
            let next = self.next(clock);
            if self.clocks[clock].at >= to {
                return;
            }
            self.clocks[clock].at = next.min(to).max(self.clocks[clock].at);
            if next > to {
                return;
            }
            self.turns(clock, false);
        }
    }

    /// SMILTimeContainer::Start: a clock begins to run from a time.
    pub fn start(&mut self, clock: usize, to: Time) {
        self.clocks[clock].is_started = true;
        self.goes(clock, to, true);
    }

    /// SMILTimeContainer::SetElapsed: a script puts a clock elsewhere. Nobody hears of what is between, but whether each is active then.
    pub fn seek(&mut self, clock: usize, to: Time) {
        self.goes(clock, to, false);
    }

    fn goes(&mut self, clock: usize, to: Time, is_first: bool) {
        let from = self.clocks[clock].at;
        let all: Vec<usize> = self.of(clock).collect();
        let was: Vec<Interval> = all
            .iter()
            .map(|at| {
                let own = &self.elements[*at];
                Some(own.interval_at(from))
                    .filter(|of| !is_first && of.is_some() && of.has(from))
                    .unwrap_or(Interval::NONE)
            })
            .collect();
        if to < from {
            for at in &all {
                let own = &mut self.elements[*at];
                (own.interval, own.before) = (Interval::NONE, Interval::NONE);
                (own.state, own.waits, own.repeat) = (State::Inactive, true, 0);
                own.next = Time::EARLIEST;
            }
            self.clocks[clock].at = Time::ZERO;
        }
        self.turns(clock, true);
        while self.clocks[clock].at < to {
            let next = self.next(clock);
            self.clocks[clock].at = next.min(to).max(self.clocks[clock].at);
            if next > to {
                break;
            }
            self.turns(clock, true);
        }
        for (at, was) in all.into_iter().zip(was) {
            let own = &mut self.elements[at];
            own.next = own.turn_after(to, true);
            let is_active = own.state == State::Active;
            if was.is_some() && !(is_active && own.interval == was) {
                self.events.push((at, Event::End));
            }
            if is_active && !(was.is_some() && own.interval == was) {
                self.events.push((at, Event::Begin));
            }
        }
    }

    /// An element comes to its clock: AddedToTimeContainer.
    pub fn enters(&mut self, at: usize) {
        let clock = self.clocks[self.elements[at].of];
        let own = &mut self.elements[at];
        let mut news = Vec::new();
        own.update(clock.at, &mut news);
        let before = clock.at.less(Time::LEAST);
        own.state = own.state_in(own.interval, before);
        own.next = own.turn_after(before, true);
        if own.state != State::Inactive {
            own.waits = false;
        }
        if own.state == State::Active && clock.is_started {
            self.events.push((at, Event::Begin));
        }
        self.tell(news.into_iter().map(|news| (at, news)).collect());
    }
}
