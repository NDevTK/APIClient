//! The calendar and the columns of hours that a control for a date or a time drops down, as Blink's calendar_picker.js, month_picker.js,
//! time_picker.js and datetimelocal_picker.js have them: what a person sees of them, and what the keys and the pointer do there.

use super::Then as Does;
use super::slides::{Place, Seen, Slides};
use crate::moment;
use crate::visit::Keys;
use renderer_heap::{Ref, record};

/// Which control it is of.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Date,
    Week,
    Month,
    /// `datetime-local`.
    Both,
    Time,
}

impl Kind {
    const ALL: [Kind; 5] = [Kind::Date, Kind::Week, Kind::Month, Kind::Both, Kind::Time];

    pub fn named(kind: &str) -> Kind {
        match kind {
            "week" => Kind::Week,
            "month" => Kind::Month,
            "time" => Kind::Time,
            "datetime-local" => Kind::Both,
            _ => Kind::Date,
        }
    }
}

/// What has the focus, the columns behind the others.
pub mod part {
    pub const TITLE: u32 = 0;
    pub const PREVIOUS: u32 = 1;
    pub const NEXT: u32 = 2;
    pub const TABLE: u32 = 3;
    pub const CLEAR: u32 = 4;
    pub const TODAY: u32 = 5;
    pub const YEARS: u32 = 6;
    pub const COLUMNS: u32 = 7;
}

/// Nothing is selected, or nothing says an end.
const NONE: i32 = i32::MIN;
const DAY: f64 = 86_400_000.0;
/// Month 0 is January of 1970, and the calendar ends as Date does.
const FIRST_MONTH: i32 = -1969 * 12;
const LAST_MONTH: i32 = (275_760 - 1970) * 12 + 8;
const FIRST_DAY: i32 = -719_162;
const LAST_DAY: i32 = 100_000_000;

/// How high a row of days is and how many there are, a row of a year, the one of the year that is open, and a time.
const ROW: i32 = 28;
const ROWS: i32 = 6;
pub const YEAR: i32 = 25;
pub const OPEN_YEAR: i32 = 128;
const CELL: i32 = 36;
/// How high the columns of times are, and how many cells one has at least that goes around.
const COLUMN: i32 = 252;
const LOOPS: i32 = 10;

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

record! {
    /// How the picker stands.
    pub struct Dates = 166 {
        /// One of `Kind`.
        kind: u16,
        /// The part that has the focus.
        pub focus: u32,
        /// The month that is seen, and that of the list of years.
        month: i32,
        of_years: i32,
        /// The days, weeks or months since 1970 that are selected and that were at first: `NONE` for none.
        selected: i32,
        initial: i32,
        /// The first and the last that the control lets in.
        ends: [i32; 2],
        /// Whether the control had such a value, and whether the list of years takes the place of the days.
        had: u16,
        has_years: u16,
        /// The row that is open in that, and how far it is scrolled.
        open_year: i32,
        scrolled: i32,
        /// Of each column its kind, how many cells it has, its first value and how far one is from the next. No cells: no such column.
        pub kinds: [i32; 5],
        cells: [i32; 5],
        first: [i32; 5],
        step_of: [i32; 5],
        /// The cell that is selected and how far the column is scrolled.
        chosen: [i32; 5],
        down: [i32; 5],
        /// What the time was at first in the numbers of each column, and the cell that has it.
        exact: [i32; 5],
        start: [i32; 5],
        today: i32,
        /// How far the days are scrolled from the top of the month.
        slid: i32,
        /// The title has three letters of the month.
        is_short: u16,
        /// Whether it stands so at once by the last that was done to it.
        jumps: u16,
        /// HTML §4.10.5.3.8 "allowed value step" and "step base" of the control.
        step: f64,
        base: f64,
        /// How it comes to stand so.
        pub slides: Ref<Slides>,
    }
}

/// What the control says of itself.
pub struct Given<'a> {
    pub kind: &'a str,
    pub value: &'a str,
    pub ends: [Option<String>; 2],
    pub step: Option<(f64, f64)>,
    pub has_seconds: bool,
    pub has_millis: bool,
    /// Which of the fields has the focus, from 0 on, or none.
    pub field: Option<u32>,
    /// The time of the person's clock in milliseconds since 1970.
    pub now: f64,
}

/// The year of a day, its month from 0 on, and which day of that it is.
fn of_day(day: i32) -> (i32, i32, i32) {
    let (year, month, day) = moment::date(day.into());
    (year as i32, month as i32 - 1, day as i32)
}

fn first_of(month: i32) -> i32 {
    moment::days(
        year_of(month).into(),
        i64::from(month.rem_euclid(12)) + 1,
        1,
    ) as i32
}

fn month_of(day: i32) -> i32 {
    let (year, month, _) = of_day(day);
    (year - 1970) * 12 + month
}

/// The Monday of a week, whose number counts from the one that January 1 of 1970 is in, and the week that a day is in.
fn monday(week: i32) -> i32 {
    week * 7 - 3
}

fn week_of(day: i32) -> i32 {
    (day + 3).div_euclid(7)
}

fn year_of(month: i32) -> i32 {
    1970 + month.div_euclid(12)
}

/// The kinds of the columns.
const HOUR: i32 = 0;
const MINUTE: i32 = 1;
const SECOND: i32 = 2;
const MILLI: i32 = 3;
const HALF: i32 = 4;

/// Time.granularityForColumn: how far one value of a column is from the next, and one that it has.
fn steps_of(kind: i32, (step, base): (f64, f64)) -> (i32, i32, i32) {
    let (unit, count, plain) = match kind {
        HOUR => (3_600_000.0, 12, 1),
        MINUTE => (60_000.0, 60, 1),
        SECOND => (1000.0, 60, 1),
        _ => (1.0, 1000, 100),
    };
    let whole = unit * f64::from(count);
    let step = if step % whole == 0.0 { whole } else { step };
    if step <= 0.0 || whole % step != 0.0 || step % unit != 0.0 {
        return (count, plain, 0);
    }
    let mut by = (step / unit) as i32;
    if kind == MILLI && by < 100 {
        let coarse = [100, 125, 200, 250, 500, 1000];
        by = coarse.into_iter().find(|of| of % by == 0).unwrap_or(by);
    }
    let base = (base / unit).floor().rem_euclid(f64::from(count)) as i32;
    (count, by, base)
}

impl Dates {
    fn kind(&self) -> Kind {
        Kind::ALL[usize::from(self.kind)]
    }

    pub fn begins(&mut self, given: &Given<'_>) {
        let kind = Kind::named(given.kind);
        self.kind = kind as u16;
        let now = (given.now / DAY).floor() as i32;
        self.today = now;
        let read = |text: &str| {
            let number = moment::read(given.kind, text)?;
            Some(match kind {
                Kind::Month => number as i32,
                Kind::Week => week_of((number / DAY) as i32),
                _ => (number / DAY).floor() as i32,
            })
        };
        let whole = match kind {
            Kind::Month => [FIRST_MONTH, LAST_MONTH],
            Kind::Week => [week_of(FIRST_DAY), week_of(LAST_DAY)],
            _ => [FIRST_DAY, LAST_DAY],
        };
        let said = [0, 1].map(|end: usize| given.ends[end].as_deref().and_then(read));
        self.ends = [0, 1].map(|end: usize| said[end].unwrap_or(whole[end]));
        let unit = match kind {
            Kind::Month => 1.0,
            Kind::Week => 7.0 * DAY,
            _ => DAY,
        };
        let base = if kind == Kind::Week { -3.0 * DAY } else { 0.0 };
        (self.step, self.base) = given.step.unwrap_or((unit, base));
        let value = read(given.value);
        self.had = u16::from(value.is_some_and(|value| self.is_valid(value)));
        let wanted = value.unwrap_or(self.of_day(now));
        self.selected = NONE;
        self.month = self.kept_month(match kind {
            Kind::Month => wanted,
            _ => month_of(self.middle(wanted)),
        });
        self.of_years = self.month;
        if kind != Kind::Time {
            self.selected = self
                .near(wanted, true)
                .or(self.near(wanted, false))
                .unwrap_or(NONE);
            self.selects(self.selected);
        }
        self.initial = self.selected;
        self.open_year = year_of(self.of_years) - 1;
        self.scrolls_to(self.open_year);
        self.focus = match kind {
            Kind::Month => part::YEARS,
            Kind::Time => part::COLUMNS,
            _ => part::TABLE,
        };
        if matches!(kind, Kind::Time | Kind::Both) {
            self.columns(given, given.step.unwrap_or((60_000.0, 0.0)));
        }
    }

    /// It takes the place of the suggestions, in a window that is so wide: MonthPopupButton looks for the room of its longest title before the window
    /// is as large as a calendar. In one that nobody saw yet every title fits.
    pub fn is_second(&mut self, wide: f64) {
        const ROOM: f64 = 102.0;
        let is_short = matches!(self.kind(), Kind::Date | Kind::Both) && wide > ROOM;
        self.is_short = is_short.into();
    }

    /// The TimeColumns.
    fn columns(&mut self, given: &Given<'_>, step: (f64, f64)) {
        let time = moment::read(given.kind, given.value).unwrap_or(given.now);
        let time = time.rem_euclid(DAY) as i32;
        let mut kinds = vec![HOUR, MINUTE];
        kinds.extend(given.has_seconds.then_some(SECOND));
        kinds.extend(given.has_millis.then_some(MILLI));
        kinds.push(HALF);
        self.kinds = [NONE; 5];
        for (at, kind) in kinds.iter().copied().enumerate() {
            let exact = match kind {
                HOUR => time / 3_600_000 % 12,
                MINUTE => time / 60_000 % 60,
                SECOND => time / 1000 % 60,
                MILLI => time % 1000,
                _ => time / 43_200_000,
            };
            self.kinds[at] = kind;
            self.exact[at] = exact;
            if kind == HALF {
                // The one that it is stands first.
                (self.cells[at], self.first[at], self.step_of[at]) = (2, exact, 1);
                continue;
            }
            let (count, by, base) = steps_of(kind, step);
            let up = |of: i32| -(-of).div_euclid(by) * by;
            let near = (f64::from(exact - base) / f64::from(by) + 0.5).floor() as i32 * by;
            let near = (base + near).rem_euclid(count);
            let first = (base + up(1 - base)).rem_euclid(count);
            (self.cells[at], self.first[at], self.step_of[at]) = (count / by, first, by);
            self.start[at] = (near - first).rem_euclid(count) / by;
            self.chosen[at] = self.start[at];
            self.down[at] = self.start[at] * CELL;
            self.holds(at);
        }
        let ahead = if self.kind() == Kind::Both { 3 } else { 0 };
        let field = given.field.and_then(|field| field.checked_sub(ahead));
        if let Some(field) = field.filter(|field| (*field as usize) < kinds.len()) {
            self.focus = part::COLUMNS + field;
        }
    }

    /// A column that does not go around is scrolled no further than it goes.
    fn holds(&mut self, at: usize) {
        if self.cells[at] < LOOPS {
            let most = (self.cells[at] * CELL - COLUMN).max(0);
            self.down[at] = self.down[at].clamp(0, most);
        }
    }

    pub fn size(&self) -> [u32; 2] {
        let columns = self.kinds.iter().filter(|kind| **kind != NONE).count() as u32;
        let time = 4 + 56 * columns;
        match self.kind() {
            Kind::Date => [218, 281],
            Kind::Week => [266, 281],
            Kind::Month => [232, 182],
            Kind::Both => [220 + time, 282],
            Kind::Time => [time, 260],
        }
    }

    /// The range of the control that a day is in.
    fn of_day(&self, day: i32) -> i32 {
        match self.kind() {
            Kind::Month => month_of(day),
            Kind::Week => week_of(day),
            _ => day,
        }
    }

    /// The first day of a range and the last.
    fn days(&self, of: i32) -> [i32; 2] {
        match self.kind() {
            Kind::Month => [first_of(of), first_of(of + 1) - 1],
            Kind::Week => [monday(of), monday(of) + 6],
            _ => [of; 2],
        }
    }

    fn middle(&self, of: i32) -> i32 {
        let [first, last] = self.days(of);
        first + (last - first) / 2
    }

    /// Where a range begins as the steps of the control count, and how long one is.
    fn at(&self, of: i32) -> (f64, f64) {
        match self.kind() {
            Kind::Month => (of.into(), 1.0),
            Kind::Week => (f64::from(monday(of)) * DAY, 7.0 * DAY),
            _ => (f64::from(of) * DAY, DAY),
        }
    }

    fn is_out(&self, of: i32) -> bool {
        of < self.ends[0] || of > self.ends[1]
    }

    fn is_valid(&self, of: i32) -> bool {
        let (at, long) = self.at(of);
        let next = ((at - self.base) / self.step).ceil() * self.step + self.base;
        !self.is_out(of) && next < at + long
    }

    /// getNearestValidRangeLookingForward and its other: from this one on.
    fn near(&self, of: i32, is_on: bool) -> Option<i32> {
        let of = match is_on {
            true => of.max(self.ends[0]),
            false => of.min(self.ends[1]),
        };
        let (at, long) = self.at(of);
        let steps = |at: f64| (at - self.base) / self.step;
        let next = match is_on {
            true => steps(at).ceil(),
            false => steps(at + long - 1.0).floor(),
        };
        let next = next * self.step + self.base;
        let found = match self.kind() {
            Kind::Month => next as i32,
            Kind::Week => week_of((next / DAY).floor() as i32),
            _ => (next / DAY).floor() as i32,
        };
        Some(found).filter(|found| self.is_valid(*found))
    }

    /// Where it is to stand, by what was done to it.
    pub fn place(&self) -> Place {
        Place {
            days: Dates::top(self.month).div_euclid(7) * ROW + self.slid,
            years: self.scrolled,
            open: self.open_year,
        }
    }

    /// Whether the last that was done has it stand there at once.
    pub fn takes_jump(&mut self) -> bool {
        std::mem::take(&mut self.jumps) != 0
    }

    /// CalendarPicker.setCurrentMonth.
    fn goes_to(&mut self, month: i32) {
        let month = self.kept_month(month);
        if std::mem::replace(&mut self.month, month) != month {
            self.slid = 0;
        }
    }

    fn kept_month(&self, month: i32) -> i32 {
        let [first, last] = self.months();
        month.min(last).max(first)
    }

    /// The first and the last month that has a day of the control's range.
    fn months(&self) -> [i32; 2] {
        match self.kind() {
            Kind::Month => self.ends,
            _ => [
                month_of(self.days(self.ends[0])[0]),
                month_of(self.days(self.ends[1])[1].min(LAST_DAY)),
            ],
        }
    }

    /// The first day of the rows of a month.
    fn top(month: i32) -> i32 {
        let first = first_of(month);
        // A week begins on Sunday, and day 0 was a Thursday.
        first - (first + 4).rem_euclid(7)
    }

    /// CalendarPicker.setSelection: another month is seen where this one has no day of it, or that has all of it and this not.
    fn selects(&mut self, of: i32) {
        if of == NONE {
            return;
        }
        let [first, last] = self.days(of);
        let sees = |month: i32| {
            let top = Dates::top(month);
            [top, top + 7 * ROWS - 1]
        };
        let [from, to] = sees(self.month);
        let wanted = month_of(first);
        let [there, till] = sees(wanted);
        let is_away = from > last || to < first;
        // The end of the month itself and not that of its rows says here whether it has all.
        let end = first_of(wanted + 1) - 1;
        let row_end = end + 6 - (end - there).rem_euclid(7);
        let has_all = first >= there && last <= row_end.min(till);
        if is_away || (from < first || to > last) && has_all {
            self.goes_to(wanted);
        }
        if self.is_valid(of) {
            self.selected = of;
            self.of_years = month_of(self.middle(of));
        }
    }

    /// CalendarPicker.ensureSelectionIsWithinCurrentMonth.
    fn comes_along(&mut self) {
        if self.selected == NONE {
            return;
        }
        let [first, last] = self.days(self.selected);
        let month = [first_of(self.month), first_of(self.month + 1) - 1];
        if first >= month[0] && last <= month[1] {
            return;
        }
        let same = match self.kind() {
            Kind::Week => {
                // As many weeks behind the first Monday of the month as it is behind the first day of its own.
                let nth = (first - first_of(month_of(first))) / 7;
                let week = week_of(month[0] + 6) + nth;
                if monday(week) > month[1] {
                    week - 1
                } else {
                    week
                }
            }
            _ => (month[0] + of_day(first).2 - 1).min(month[1]),
        };
        let found = if self.is_valid(same) {
            Some(same)
        } else {
            let (back, on) = (self.near(same, false), self.near(same, true));
            let is_in = |of: i32| {
                let [first, last] = self.days(of);
                first <= month[1] && last >= month[0]
            };
            match (back, on) {
                (Some(back), Some(on)) => {
                    let is_on = same > self.selected;
                    let [with, against] = if is_on { [on, back] } else { [back, on] };
                    Some(match (is_in(against), is_in(with)) {
                        (false, _) => with,
                        (_, false) => against,
                        _ if (same - on).abs() < (same - back).abs() => on,
                        _ => back,
                    })
                }
                (back, on) => back.or(on),
            }
        };
        if let Some(found) = found {
            self.selects(found);
        }
    }

    /// CalendarHeaderView.onNavigationButtonClick. The control hears of it with the click, and not of what a button does that is held.
    pub fn turns(&mut self, by: i32) {
        self.goes_to(self.month + by);
        self.comes_along();
    }

    /// ScrollView.setContentOffset, of the years.
    pub fn stands_at(&mut self, down: i32) {
        let [first, last] = self.months().map(|month| (year_of(month) - 1) * YEAR);
        let most = last + OPEN_YEAR - self.height_of_years();
        self.scrolled = down.max(first).min(most);
        self.jumps = 1;
    }

    /// Where the bar beside the years begins in the window.
    pub fn top_of_bar(&self) -> i32 {
        match self.kind() {
            Kind::Month => 12,
            _ => 45,
        }
    }

    /// YearListView.scrollView: to the top of this row.
    fn scrolls_to(&mut self, row: i32) {
        self.stands_at(row * YEAR);
        self.jumps = 0;
    }

    pub fn height_of_years(&self) -> i32 {
        match self.kind() {
            Kind::Month => OPEN_YEAR,
            _ => OPEN_YEAR - 1 + 4 * YEAR,
        }
    }

    fn opens_years(&mut self) {
        self.has_years = 1;
        self.focus = part::YEARS;
        self.open_year = year_of(self.month) - 1;
        self.scrolls_to(self.open_year);
        self.jumps = 1;
    }

    fn closes_years(&mut self) {
        (self.has_years, self.focus) = (0, part::TABLE);
    }

    fn picks_month(&mut self, month: i32) {
        self.goes_to(month);
        self.comes_along();
        self.jumps = 1;
        self.closes_years();
    }

    fn is_month(&self, month: i32) -> bool {
        let [first, last] = self.months();
        match self.kind() {
            Kind::Month => self.is_valid(month),
            _ => (first..=last).contains(&month),
        }
    }

    /// The value that the control gets of a time: Time.toString.
    fn time(&self) -> String {
        let all = self.kinds.iter().enumerate();
        let all = all.filter(|(_, kind)| **kind != NONE);
        let mut numbers = [0; 5];
        let mut has = [false; 5];
        for (at, kind) in all {
            numbers[*kind as usize] = self.number(at, self.chosen[at]);
            has[*kind as usize] = true;
        }
        let [hour, minute, second, milli, half] = numbers;
        let mut out = format!("{:02}:{minute:02}", hour % 12 + 12 * half);
        if has[SECOND as usize] {
            out += &format!(":{second:02}");
        }
        if has[MILLI as usize] {
            out += &format!(".{milli:03}");
        }
        out
    }

    /// What the control would get, or none where nothing is selected.
    fn value(&self) -> Option<String> {
        if self.kind() == Kind::Time {
            return Some(self.time());
        }
        self.says(self.selected)
    }

    fn says(&self, of: i32) -> Option<String> {
        let of = Some(of).filter(|of| *of != NONE)?;
        Some(match self.kind() {
            Kind::Month => moment::write("month", of.into()),
            Kind::Week => moment::write("week", f64::from(monday(of)) * DAY),
            Kind::Both => {
                let day = moment::write("date", f64::from(of) * DAY);
                format!("{day}T{}", self.time())
            }
            _ => moment::write("date", f64::from(of) * DAY),
        })
    }

    fn sets(&self) -> Does {
        self.value().map_or(Does::Draws, Does::Sets)
    }

    fn takes(&self) -> Does {
        self.value().map_or(Does::Closes, Does::Takes)
    }

    /// The number of a cell of a column.
    fn number(&self, at: usize, cell: i32) -> i32 {
        let count = match self.kinds[at] {
            HOUR => 12,
            MINUTE | SECOND => 60,
            MILLI => 1000,
            _ => 2,
        };
        if cell == self.start[at] {
            return self.exact[at];
        }
        (self.first[at] + cell * self.step_of[at]) % count
    }

    fn text(&self, at: usize, cell: i32) -> String {
        let number = self.number(at, cell);
        match self.kinds[at] {
            HOUR => format!("{:02}", (number + 11) % 12 + 1),
            MILLI => format!("{number:03}"),
            HALF => ["AM", "PM"][number as usize].to_owned(),
            _ => format!("{number:02}"),
        }
    }

    /// Where the top of a cell is seen, of a column that goes around from one before the first that is seen on.
    fn top_of(&self, at: usize, cell: i32) -> i32 {
        let top = cell * CELL - self.down[at];
        match self.cells[at] >= LOOPS {
            true => (top + CELL).rem_euclid(self.cells[at] * CELL) - CELL,
            false => top,
        }
    }

    /// A key that goes to the columns.
    fn column_key(&mut self, at: usize, key: &str) -> bool {
        let count = self.cells[at];
        let order = |of: &Dates, cell: i32| match of.kinds[at] {
            HALF => of.number(at, cell),
            _ => of.text(at, cell).parse().unwrap_or(0),
        };
        match key {
            "ArrowUp" | "ArrowDown" => {
                let by = if key == "ArrowUp" { -1 } else { 1 };
                // As in Chrome 159 the first of a column that is not scrolled is not reached from below.
                if by < 0 && self.chosen[at] == 1 && self.down[at] == 0 && count < LOOPS {
                    return true;
                }
                self.chosen[at] = (self.chosen[at] + by).rem_euclid(count);
                // scrollIntoViewIfNeeded.
                let top = self.top_of(at, self.chosen[at]);
                self.down[at] += top.min(0) + (top + CELL - COLUMN).max(0);
            }
            "Home" | "End" => {
                let all = 0..count;
                let found = match key {
                    "Home" => all.min_by_key(|cell| order(self, *cell)),
                    _ => all.max_by_key(|cell| order(self, *cell)),
                };
                self.chosen[at] = found.expect("a column has cells");
                self.down[at] = self.chosen[at] * CELL;
            }
            _ => return false,
        }
        self.holds(at);
        true
    }

    /// Whether the selection or the time is another than as it was opened, and that is what it is from now on.
    fn goes_back(&mut self) -> bool {
        let time = |of: &Dates| (of.chosen, of.selected);
        let old = time(self);
        self.selected = self.initial;
        self.chosen = self.start;
        for at in 0..5 {
            if self.kinds[at] != NONE && self.kinds[at] != HALF {
                self.down[at] = self.start[at] * CELL;
                self.holds(at);
            }
        }
        if self.selected != NONE {
            self.selects(self.selected);
        }
        if self.kind() == Kind::Month {
            self.open_year = year_of(self.of_years) - 1;
            self.scrolls_to(self.open_year);
        }
        old != time(self)
    }

    /// Where Tab goes to, or none where nothing else may have the focus.
    pub fn next_part(&self, is_on: bool) -> u32 {
        let mut all = match (self.kind(), self.has_years != 0) {
            (Kind::Time, _) => Vec::new(),
            (Kind::Month, _) => vec![part::YEARS, part::CLEAR, part::TODAY],
            (_, true) => vec![part::YEARS],
            _ => vec![
                part::TITLE,
                part::PREVIOUS,
                part::NEXT,
                part::TABLE,
                part::CLEAR,
                part::TODAY,
            ],
        };
        all.retain(|part| !self.is_off(*part));
        let columns = self.kinds.iter().filter(|kind| **kind != NONE).count() as u32;
        all.extend((0..columns).map(|at| part::COLUMNS + at));
        let own = all.iter().position(|part| *part == self.focus).unwrap_or(0);
        let next = if is_on { own + 1 } else { own + all.len() - 1 };
        all[next % all.len()]
    }

    /// Whether a button does nothing.
    fn is_off(&self, part: u32) -> bool {
        let [first, last] = self.months();
        match part {
            part::PREVIOUS => self.month <= first,
            part::NEXT => self.month >= last,
            part::TODAY => {
                let today = self.of_day(self.today);
                match self.kind() {
                    Kind::Month => !self.is_valid(today),
                    _ => self.is_out(today),
                }
            }
            _ => false,
        }
    }

    /// A key goes down.
    pub fn key(&mut self, key: &str, keys: Keys) -> Does {
        let (kind, focus) = (self.kind(), self.focus);
        let is_button = matches!(
            focus,
            part::TITLE | part::PREVIOUS | part::NEXT | part::CLEAR | part::TODAY
        );
        if key == "Tab" {
            self.focus = self.next_part(!keys.shift);
            return Does::Draws;
        }
        if is_button && matches!(key, "Enter" | " ") {
            return self.presses(focus);
        }
        if focus == part::YEARS {
            if self.year_key(key) {
                return if kind == Kind::Month {
                    self.sets()
                } else {
                    Does::Draws
                };
            }
            match key {
                "Enter" if kind != Kind::Month => {
                    self.picks_month(self.of_years);
                    return self.sets();
                }
                "Escape" if kind != Kind::Month => {
                    self.closes_years();
                    return Does::Draws;
                }
                _ => {}
            }
        }
        if focus == part::TABLE && self.table_key(key) {
            return self.sets();
        }
        if let Some(at) = focus.checked_sub(part::COLUMNS) {
            let columns = self.kinds.iter().filter(|kind| **kind != NONE).count() as u32;
            match key {
                "ArrowLeft" if at > 0 => self.focus -= 1,
                "ArrowRight" if at + 1 < columns => self.focus += 1,
                "ArrowLeft" | "ArrowRight" => {}
                _ if self.column_key(at as usize, key) => {}
                _ => return self.ends(key),
            }
            let is_to_side = matches!(key, "ArrowLeft" | "ArrowRight");
            return if is_to_side { Does::Draws } else { self.sets() };
        }
        self.ends(key)
    }

    /// CalendarPicker.onBodyKeyDown, and that of the other pickers.
    fn ends(&mut self, key: &str) -> Does {
        match key {
            "Enter" => self.takes(),
            "Escape" if !self.goes_back() => Does::Closes,
            "Escape" if self.had == 0 => Does::Sets(String::new()),
            "Escape" => self.sets(),
            _ => Does::Nothing,
        }
    }

    /// CalendarPicker.onCalendarTableKeyDown. Whether it is a key of the table's.
    fn table_key(&mut self, key: &str) -> bool {
        const KEYS: [&str; 8] = [
            "ArrowUp",
            "ArrowDown",
            "ArrowLeft",
            "ArrowRight",
            "PageUp",
            "PageDown",
            "Home",
            "End",
        ];
        if !KEYS.contains(&key) || self.selected == NONE {
            return false;
        }
        let of = self.selected;
        let row = if self.kind() == Kind::Week { 1 } else { 7 };
        let (to, is_on) = match key {
            "PageUp" | "PageDown" => {
                let by = if key == "PageUp" { -1 } else { 1 };
                // Chrome 159 holds the number of the month against the milliseconds of `min`, so with one in our days neither key turns it.
                if f64::from(self.month + by) >= self.at(self.ends[0]).0 {
                    self.turns(by);
                }
                return true;
            }
            "ArrowLeft" => (of - 1, false),
            "ArrowUp" => (of - row, false),
            "ArrowRight" => (of + 1, true),
            "ArrowDown" => (of + row, true),
            _ => self.end_of_month(key == "End"),
        };
        if let Some(to) = self.near(to, is_on) {
            self.selects(to);
        }
        true
    }

    /// nextHome and nextEnd: the first of the month or the last, and of the next where it is that already.
    fn end_of_month(&self, is_on: bool) -> (i32, bool) {
        let of = self.selected;
        if self.kind() == Kind::Week {
            let [first, last] = self.days(of);
            let found = match is_on {
                true => first_of(month_of(last + 1) + 1) - 1,
                false => first_of(month_of(first - 1)),
            };
            return (week_of(found), is_on);
        }
        let end = |month: i32| match is_on {
            false => first_of(month),
            true => first_of(month + 1) - 1,
        };
        let month = month_of(self.days(of)[usize::from(is_on)]);
        let own = end(month);
        let next = if own == of {
            end(month + if is_on { 1 } else { -1 })
        } else {
            own
        };
        (next, is_on)
    }

    /// YearListView.onKeyDown.
    fn year_key(&mut self, key: &str) -> bool {
        let of = self.of_years;
        let (to, is_on) = match key {
            "ArrowLeft" => (of - 1, false),
            "ArrowRight" => (of + 1, true),
            "ArrowUp" => (of - 4, false),
            "ArrowDown" => (of + 4, true),
            "PageUp" => (of - 12, false),
            "PageDown" => (of + 12, true),
            "Home" => ((of - 1).div_euclid(12) * 12, false),
            "End" => ((of + 1).div_euclid(12) * 12 + 11, true),
            _ => return false,
        };
        let found = match self.kind() {
            Kind::Month if self.selected == NONE => return false,
            Kind::Month => self.near(to, is_on),
            _ => {
                let [first, last] = self.months();
                Some(to.max(first).min(last))
            }
        };
        if let Some(month) = found {
            self.of_years = month;
            if self.kind() == Kind::Month {
                self.selected = month;
            }
            self.open_year = year_of(month) - 1;
            self.scrolls_to(self.open_year);
        }
        true
    }

    /// A click on a button.
    fn presses(&mut self, part: u32) -> Does {
        if self.is_off(part) {
            return Does::Nothing;
        }
        self.focus = part;
        match part {
            part::TITLE => {
                self.opens_years();
                Does::Draws
            }
            part::PREVIOUS | part::NEXT => {
                self.turns(if part == part::PREVIOUS { -1 } else { 1 });
                self.sets()
            }
            part::CLEAR => Does::Takes(String::new()),
            _ => {
                self.selects(self.of_day(self.today));
                match self.kind() {
                    Kind::Both => self.sets(),
                    _ => self.takes(),
                }
            }
        }
    }

    /// The button of the pointer went down on what has this name.
    pub fn goes_down(&mut self, on: &str) -> Does {
        let (what, number) = parted(on);
        let focus = match what {
            "part" if !self.is_off(number as u32) => number as u32,
            "day" | "table" => part::TABLE,
            "year" | "month" => part::YEARS,
            "cell" => part::COLUMNS + number as u32 / 1000,
            _ => return Does::Nothing,
        };
        match std::mem::replace(&mut self.focus, focus) == focus {
            true => Does::Nothing,
            false => Does::Draws,
        }
    }

    /// The same of a click.
    pub fn clicks(&mut self, on: &str) -> Does {
        let (what, number) = parted(on);
        match what {
            "part" => self.presses(number as u32),
            "day" => {
                let of = self.of_day(number);
                if !self.is_valid(of) {
                    return Does::Nothing;
                }
                self.selects(of);
                match self.kind() {
                    Kind::Both => self.sets(),
                    _ => self.takes(),
                }
            }
            "year" if number != self.open_year => {
                self.open_year = number;
                self.scrolls_to(number);
                match self.kind() {
                    Kind::Both => self.sets(),
                    _ => Does::Draws,
                }
            }
            "month" if !self.is_month(number) => Does::Nothing,
            "month" if self.kind() == Kind::Month => {
                self.selected = number;
                self.takes()
            }
            "month" => {
                self.picks_month(number);
                self.sets()
            }
            "cell" => {
                let (at, cell) = (number / 1000, number % 1000);
                self.chosen[at as usize] = cell;
                self.sets()
            }
            _ if self.kind() == Kind::Time => self.sets(),
            _ => Does::Nothing,
        }
    }

    /// A turn of the wheel over what has this name, by so many pixels: ScrollView.onMouseWheel.
    pub fn wheel(&mut self, on: &str, by: f64) -> Does {
        let (what, number) = parted(on);
        match what {
            "cell" => {
                // Chrome's stands between two cells for a second, and goes back to the one above then.
                let at = number as usize / 1000;
                self.down[at] = (self.down[at] + by as i32).div_euclid(CELL) * CELL;
                self.holds(at);
            }
            "day" | "table" => {
                self.slid += (by / 30.0) as i32;
                self.jumps = 1;
            }
            "year" | "month" | "years" => {
                self.stands_at(self.scrolled + (by / 30.0) as i32);
            }
            _ => return Does::Nothing,
        }
        Does::Draws
    }
}

/// What of the picker an element is by its `data-on`, and which one.
pub fn parted(on: &str) -> (&str, i32) {
    let (what, number) = on.split_once(' ').unwrap_or((on, "0"));
    (what, number.parse().unwrap_or(0))
}

/// Which way the button of this name turns the months.
pub fn way(on: &str) -> Option<i32> {
    match parted(on) {
        ("part", number) if number as u32 == part::PREVIOUS => Some(-1),
        ("part", number) if number as u32 == part::NEXT => Some(1),
        _ => None,
    }
}

/// What its document is written of.
impl Dates {
    fn button(&self, part: u32, class: &str, inside: &str) -> String {
        let is_off = if self.is_off(part) || part == part::TITLE && self.has_years != 0 {
            " disabled"
        } else {
            ""
        };
        format!(
            "<button class=\"{class}\" id=p{part} data-on=\"part {part}\"{is_off}>{inside}</button>"
        )
    }

    fn header(&self) -> String {
        let name = MONTHS[self.month.rem_euclid(12) as usize];
        let name = if self.is_short != 0 { &name[..3] } else { name };
        let title = format!(
            "<span>{name} {}</span><span class=triangle><svg width=7 height=5><polygon points='0,1 7,1 3.5,5'/></svg></span>",
            year_of(self.month)
        );
        let arrow = |path: &str| {
            format!(
                "<svg width=16 height=16 viewBox='0 0 16 16' fill=none><path d='{path}'/></svg>"
            )
        };
        let up = arrow(
            "M14.6484 8.10156L8.5 1.95312V16H7.5V1.95312L1.35156 8.10156L0.648438 7.39844L8 0.046875L15.3516 7.39844L14.6484 8.10156Z",
        );
        let down = arrow(
            "M15.3516 8.60156L8 15.9531L0.648438 8.60156L1.35156 7.89844L7.5 14.0469V0H8.5V14.0469L14.6484 7.89844L15.3516 8.60156Z",
        );
        let hides = if self.has_years != 0 { " away" } else { "" };
        format!(
            "<div class=header><div class=title>{}</div>{}{}</div>",
            self.button(part::TITLE, "title-button", &title),
            self.button(part::PREVIOUS, &format!("turn{hides}"), &up),
            self.button(part::NEXT, &format!("turn{hides}"), &down),
        )
    }

    /// CalendarTableView with its header and the two buttons below.
    fn table(&self, seen: &Seen) -> String {
        let is_week = self.kind() == Kind::Week;
        let mut out = String::from("<div class=table id=p3 tabindex=0 data-on=table>");
        out += "<div class=names>";
        if is_week {
            out += "<div class=week-name>Week</div>";
        }
        for name in ["S", "M", "T", "W", "T", "F", "S"] {
            out += &format!("<div class=day-name>{name}</div>");
        }
        out += "</div><div class=rows>";
        // A week begins on Sunday, and day 0 was a Thursday.
        let top = seen.days.div_euclid(ROW) * 7 + 3;
        let by = seen.days.rem_euclid(ROW);
        let has = self.selected != NONE;
        let [first, last] = if has {
            self.days(self.selected)
        } else {
            [NONE; 2]
        };
        let says = |is: bool, class: &'static str| if is { class } else { "" };
        for row in 0..ROWS + i32::from(by != 0) {
            let from = top + row * 7;
            out += &format!("<div class=row style='top: {}px'>", row * ROW - by);
            if is_week {
                let week = week_of(from + 3);
                let number = moment::write("week", f64::from(monday(week)) * DAY);
                let number = number.rsplit('W').next().unwrap_or_default();
                let number = number.trim_start_matches('0');
                out += &format!(
                    "<div class='week{}{}' data-on='day {}'>{number}</div>",
                    says(has && week == self.selected, " selected"),
                    says(!self.is_valid(week), " disabled"),
                    monday(week),
                );
            }
            for day in from..from + 7 {
                out += &format!(
                    "<div class='day{}{}{}{}' data-on='day {day}'>{}</div>",
                    says(month_of(day) == self.month, " current"),
                    says(day == self.today, " today"),
                    says(has && (first..=last).contains(&day), " selected"),
                    says(!self.is_valid(self.of_day(day)), " disabled"),
                    of_day(day).2,
                );
            }
            out += "</div>";
        }
        let today = if is_week { "This week" } else { "Today" };
        out + "</div>"
            + &self.button(part::CLEAR, "below clear", "Clear")
            + &self.button(part::TODAY, "below", today)
            + "</div>"
    }

    /// YearListView.
    fn years(&self, seen: &Seen) -> String {
        let height = self.height_of_years();
        let mut out = format!(
            "<div class=years id=p6 tabindex=0 data-on=years style='height: {height}px'><div class=list>"
        );
        let high = |row: i32| {
            let moving = seen.rows.iter().find(|(of, _)| *of == row);
            let still = if row == self.open_year {
                OPEN_YEAR
            } else {
                YEAR
            };
            moving.map_or(f64::from(still), |(_, high)| *high)
        };
        let plain = f64::from(YEAR);
        // Those that are higher than a year is, and how much that is up to a row.
        let mut higher: Vec<i32> = seen.rows.iter().map(|(row, _)| *row).collect();
        higher.extend((!higher.contains(&self.open_year)).then_some(self.open_year));
        let more = |row: i32| {
            let above = higher.iter().filter(|of| **of < row);
            above.map(|of| high(*of) - plain).sum::<f64>()
        };
        let most = higher.len() as i32 * (OPEN_YEAR / YEAR);
        let mut row = (seen.years / YEAR - most).max(0);
        loop {
            let top = f64::from(row * YEAR - seen.years) + more(row);
            if top >= f64::from(height) {
                break;
            }
            let high = high(row);
            if top + high > 0.0 {
                let months = match high > plain {
                    true => self.months_of(row + 1),
                    false => String::new(),
                };
                out += &format!(
                    "<div class=year data-on='year {row}' style='top: {top}px; height: {high}px'><div class=label>{}</div>{months}</div>",
                    row + 1
                );
            }
            row += 1;
        }
        let thumb = seen.thumb.unwrap_or(f64::from((height - 29) / 2));
        out + &format!(
            "</div><div class=bar data-on=bar style='height: {height}px'><div class=thumb style='top: {thumb}px'></div></div></div>"
        )
    }

    fn months_of(&self, year: i32) -> String {
        let mut out = String::new();
        for (at, name) in MONTHS.iter().enumerate() {
            let month = (year - 1970) * 12 + at as i32;
            if at % 4 == 0 {
                out += "<div class=buttons>";
            }
            let mut class = String::from("month");
            for (is, name) in [
                (month == self.of_years, " selected"),
                (month == month_of(self.today), " today"),
                (!self.is_month(month), " disabled"),
            ] {
                class += if is { name } else { "" };
            }
            out += &format!(
                "<div class='{class}' data-on='month {month}'>{}</div>",
                &name[..3]
            );
            if at % 4 == 3 {
                out += "</div>";
            }
        }
        out
    }

    fn times(&self) -> String {
        let mut out = String::from("<div class=times>");
        for at in 0..5 {
            if self.kinds[at] == NONE {
                continue;
            }
            let part = part::COLUMNS + at as u32;
            out += &format!("<div class=column id=p{part} tabindex=0>");
            for cell in 0..self.cells[at] {
                let top = self.top_of(at, cell);
                if top + CELL <= 0 || top >= COLUMN {
                    continue;
                }
                let class = if cell == self.chosen[at] {
                    "cell selected"
                } else {
                    "cell"
                };
                let on = at as i32 * 1000 + cell;
                out += &format!(
                    "<div class='{class}' data-on='cell {on}' style='top: {top}px'>{}</div>",
                    self.text(at, cell)
                );
            }
            out += "</div>";
        }
        out + "</div>"
    }

    /// What the body of its document has.
    pub fn markup(&self, seen: &Seen) -> String {
        let calendar = |of: &Dates| {
            let below = if of.has_years != 0 {
                of.years(seen)
            } else {
                of.table(seen)
            };
            let class = if of.kind() == Kind::Week {
                "calendar week-picker"
            } else {
                "calendar"
            };
            format!("<div class='{class}'>{}{below}</div>", of.header())
        };
        match self.kind() {
            Kind::Time => format!("<div class=time>{}</div>", self.times()),
            Kind::Both => format!(
                "<div class=both>{}<div class=time>{}</div></div>",
                calendar(self),
                self.times()
            ),
            Kind::Month => format!(
                "<div class=only-months>{}{}{}</div>",
                self.years(seen),
                self.button(part::CLEAR, "below clear", "Clear"),
                self.button(part::TODAY, "below", "This month")
            ),
            _ => calendar(self),
        }
    }
}

/// Blink's picker_common.css, calendar_picker.css and time_picker.css.
pub const SHEET: &str = include_str!("dates.css");
