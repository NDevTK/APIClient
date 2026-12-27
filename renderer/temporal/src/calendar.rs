//! §12 Calendars, with those of ECMA-402: "Intl era and monthCode Proposal" (tc39.es/proposal-intl-era-monthcode). Every calendar goes by the
//! same steps over its years, the ISO 8601 calendar too.

use crate::duration::Days;
use crate::iso::{Date, MOST_INSTANT, is_leap};
use crate::parse;
use crate::round::Unit;
use crate::zone::TimeZone;
use crate::{Overflow, Result, Wrong, range};
use renderer_locale::calendar::{self as calendars, MonthCode, Year};

macro_rules! calendars {
    ($($name:ident = $id:literal,)*) => {
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        #[repr(u8)]
        pub enum Calendar { $($name,)* }

        impl Calendar {
            pub const ALL: &[Calendar] = &[$(Calendar::$name,)*];

            pub fn id(self) -> &'static str {
                match self { $(Calendar::$name => $id,)* }
            }

            /// The one that has the years.
            fn of_years(self) -> calendars::Calendar {
                match self { $(Calendar::$name => calendars::Calendar::$name,)* }
            }
        }
    };
}
calendars! {
    Iso = "iso8601",
    Buddhist = "buddhist",
    Chinese = "chinese",
    Coptic = "coptic",
    Dangi = "dangi",
    Ethioaa = "ethioaa",
    Ethiopic = "ethiopic",
    Gregorian = "gregory",
    Hebrew = "hebrew",
    Indian = "indian",
    IslamicCivil = "islamic-civil",
    IslamicTbla = "islamic-tbla",
    IslamicUmalqura = "islamic-umalqura",
    Japanese = "japanese",
    Persian = "persian",
    Roc = "roc",
}

/// §12.3.2 Calendar Fields Records.
#[derive(Clone, Debug, Default)]
pub struct Fields {
    pub era: Option<String>,
    pub era_year: Option<i64>,
    pub year: Option<i64>,
    pub month: Option<i64>,
    pub code: Option<MonthCode>,
    pub day: Option<i64>,
    /// From the hour to the nanosecond.
    pub clock: [Option<i64>; 6],
    pub offset: Option<String>,
    pub zone: Option<TimeZone>,
}

/// §12.3.31 CalendarResolveFields ( calendar, fields, type ): what the fields are for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Date,
    YearMonth,
    MonthDay,
}

/// §12.3.1 Calendar Date Records, without what the ISO 8601 calendar alone has.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Shown {
    pub era: Option<(&'static str, i64)>,
    pub year: i64,
    pub month: u32,
    pub code: MonthCode,
    pub day: u32,
    pub day_of_year: u32,
    pub days_in_month: u32,
    pub days_in_year: u32,
    pub months_in_year: u32,
    pub is_leap: bool,
}

/// The years that a calendar may have a day in which Temporal reaches, and more.
const YEARS: i64 = 300_000;
const NO_YEAR: &str = "the year is outside of the range of Temporal";
const NO_DATE: &str = "the date is none of the calendar";
const NO_MONTH: &str = "the calendar has no such month";

/// The first days of the eras of Japan's, whose years are counted from the first one's.
const JAPANESE: [(&str, (i64, u32, u32)); 5] = [
    ("reiwa", (2019, 5, 1)),
    ("heisei", (1989, 1, 8)),
    ("showa", (1926, 12, 25)),
    ("taisho", (1912, 7, 30)),
    // It is said from the year on in which Japan took the months of this calendar.
    ("meiji", (1873, 1, 1)),
];
const MEIJI: i64 = 1868;

/// §12.2.2 CreateMonthCode ( monthNumber, isLeapMonth ).
pub fn month_code((number, is_leap): MonthCode) -> String {
    format!("M{number:02}{}", if is_leap { "L" } else { "" })
}

fn known_year(year: i64) -> Result<i64> {
    if year.abs() <= YEARS {
        return Ok(year);
    }
    range(NO_YEAR)
}

impl Calendar {
    fn year(self, number: i64) -> Year {
        self.of_years().year(number)
    }

    /// The year that a day since 1970 is in, with its number.
    fn year_of(self, day: i64) -> (i64, Year) {
        self.of_years().year_of(day)
    }

    /// §12.1.1 CanonicalizeCalendar ( id ).
    pub fn of(id: &str) -> Result<Calendar> {
        let id = id.to_ascii_lowercase();
        let id = match id.as_str() {
            "islamicc" => "islamic-civil",
            "ethiopic-amete-alem" => "ethioaa",
            id => id,
        };
        let of = Calendar::ALL.iter().find(|of| of.id() == id);
        of.map_or_else(|| range("there is no such calendar"), |of| Ok(*of))
    }

    /// §12.3.10 ToTemporalCalendarIdentifier ( temporalCalendarLike ) of a text.
    pub fn named(text: &str) -> Result<Calendar> {
        Calendar::of(parse::calendar(text)?)
    }

    /// The calendar of an annotation, or of a text without one.
    pub fn annotated(id: Option<&str>) -> Result<Calendar> {
        id.map_or(Ok(Calendar::Iso), Calendar::of)
    }

    /// §4.1.1 CalendarSupportsEra ( calendar ) of the proposal.
    pub fn has_eras(self) -> bool {
        !matches!(self, Calendar::Iso | Calendar::Chinese | Calendar::Dangi)
    }

    /// Whether a year may have a leap month.
    fn is_lunisolar(self) -> bool {
        matches!(self, Calendar::Chinese | Calendar::Dangi | Calendar::Hebrew)
    }

    /// §4.1.4 IsValidMonthCodeForCalendar ( calendar, monthCode ) of the proposal.
    fn has_code(self, (number, is_leap): MonthCode) -> bool {
        match self {
            Calendar::Chinese | Calendar::Dangi => (1..=12).contains(&number),
            Calendar::Hebrew if is_leap => number == 5,
            Calendar::Coptic | Calendar::Ethiopic | Calendar::Ethioaa => {
                !is_leap && (1..=13).contains(&number)
            }
            _ => !is_leap && (1..=12).contains(&number),
        }
    }

    /// §4.1.6 ConstrainMonthCode ( calendar, arithmeticYear, monthCode, overflow ) of the proposal.
    fn constrained(self, year: &Year, code: MonthCode, overflow: Overflow) -> Result<MonthCode> {
        if year.has(code) {
            return Ok(code);
        }
        match (overflow, self) {
            (Overflow::Reject, _) => range("the year has no such leap month"),
            (_, Calendar::Hebrew) => Ok((6, false)),
            _ => Ok((code.0, false)),
        }
    }

    /// The year of an era's: §4.1.2 CanonicalizeEraInCalendar and §4.1.12 CalendarDateArithmeticYearForEraYear of the proposal.
    fn year_of_era(self, era: &str, year: i64) -> Option<i64> {
        let before = 1_i64.saturating_sub(year);
        Some(match (self, era) {
            (Calendar::Gregorian | Calendar::Japanese, "ce" | "ad") => year,
            (Calendar::Gregorian | Calendar::Japanese, "bce" | "bc") => before,
            (Calendar::Japanese, _) => {
                let of = JAPANESE.iter().find(|of| of.0 == era)?;
                let first = if of.0 == "meiji" { MEIJI } else { of.1.0 };
                year.saturating_add(first - 1)
            }
            (Calendar::Buddhist, "be")
            | (Calendar::Coptic | Calendar::Ethiopic | Calendar::Hebrew, "am")
            | (Calendar::Ethioaa, "aa")
            | (Calendar::Indian, "shaka")
            | (Calendar::Persian, "ap")
            | (Calendar::Roc, "roc")
            | (Calendar::IslamicCivil | Calendar::IslamicTbla | Calendar::IslamicUmalqura, "ah") => {
                year
            }
            (Calendar::Ethiopic, "aa") => year.saturating_sub(5500),
            (Calendar::Roc, "broc")
            | (Calendar::IslamicCivil | Calendar::IslamicTbla | Calendar::IslamicUmalqura, "bh") => {
                before
            }
            _ => return None,
        })
    }

    fn era_of(self, date: Date, year: i64) -> Option<(&'static str, i64)> {
        let two = |on: &'static str, before: &'static str| match year {
            1.. => (on, year),
            _ => (before, 1 - year),
        };
        Some(match self {
            Calendar::Iso | Calendar::Chinese | Calendar::Dangi => return None,
            Calendar::Gregorian => two("ce", "bce"),
            Calendar::Japanese => {
                let day = (date.year, date.month, date.day);
                match JAPANESE.iter().find(|of| of.1 <= day) {
                    Some(("meiji", _)) => ("meiji", year - MEIJI + 1),
                    Some((era, first)) => (era, year - first.0 + 1),
                    None => two("ce", "bce"),
                }
            }
            Calendar::Buddhist => ("be", year),
            Calendar::Coptic | Calendar::Hebrew => ("am", year),
            Calendar::Ethioaa => ("aa", year),
            Calendar::Ethiopic if year < 1 => ("aa", year + 5500),
            Calendar::Ethiopic => ("am", year),
            Calendar::Indian => ("shaka", year),
            Calendar::Persian => ("ap", year),
            Calendar::Roc => two("roc", "broc"),
            Calendar::IslamicCivil | Calendar::IslamicTbla | Calendar::IslamicUmalqura => {
                two("ah", "bh")
            }
        })
    }

    /// §12.3.26 CalendarISOToDate ( calendar, isoDate ).
    pub fn show(self, date: Date) -> Shown {
        let day = date.days();
        let (number, year) = self.year_of(day);
        let before = (day - year.first) as u32;
        let (month, of_month) = year.month_of(before);
        let days_in_year = year.days();
        Shown {
            era: self.era_of(date, number),
            year: number,
            month,
            code: year.code(month),
            day: of_month,
            day_of_year: before + 1,
            days_in_month: year.length(month),
            days_in_year,
            months_in_year: year.months(),
            is_leap: match self.is_lunisolar() {
                true => year.months() == 13,
                false => matches!(days_in_year, 355 | 366),
            },
        }
    }

    /// §13.42 ISODateToFields ( calendar, isoDate, type ).
    pub fn fields(self, date: Date, kind: Kind) -> Fields {
        let of = self.show(date);
        Fields {
            code: Some(of.code),
            day: (kind != Kind::YearMonth).then_some(of.day.into()),
            year: (kind != Kind::MonthDay).then_some(of.year),
            ..Fields::default()
        }
    }

    /// §12.3.5 CalendarMergeFields ( calendar, fields, additionalFields ), with §12.3.29 CalendarFieldKeysToIgnore.
    pub fn merged(self, of: Fields, more: Fields) -> Fields {
        let has_year = more.year.is_some() || more.era.is_some() || more.era_year.is_some();
        let has_month = more.month.is_some() || more.code.is_some();
        // A day of Japan's calendar may be in another era than the one that was.
        let is_other_era =
            has_year || self == Calendar::Japanese && (has_month || more.day.is_some());
        let keeps = |is_said: bool| !(is_said && self.has_eras());
        let mut clock = of.clock;
        for (into, more) in clock.iter_mut().zip(more.clock) {
            *into = more.or(*into);
        }
        Fields {
            era: more.era.or(of.era.filter(|_| keeps(is_other_era))),
            era_year: more
                .era_year
                .or(of.era_year.filter(|_| keeps(is_other_era))),
            year: more.year.or(of.year.filter(|_| keeps(has_year))),
            month: more.month.or(of.month.filter(|_| !has_month)),
            code: more.code.or(of.code.filter(|_| !has_month)),
            day: more.day.or(of.day),
            clock,
            offset: more.offset.or(of.offset),
            zone: more.zone.or(of.zone),
        }
    }

    /// §12.3.31 CalendarResolveFields ( calendar, fields, type ), and §4.1.24 NonISOResolveFields of the proposal.
    fn resolve(self, of: &mut Fields, kind: Kind) -> Result<()> {
        let missing = |why| Err(Wrong::Type(why));
        let is_iso = self == Calendar::Iso;
        let needs_year = match is_iso {
            true => kind != Kind::MonthDay,
            false => kind != Kind::MonthDay || of.code.is_none() || of.month.is_some(),
        };
        let has_era = self.has_eras() && of.era.is_some() && of.era_year.is_some();
        if needs_year && of.year.is_none() && !has_era {
            return missing("the year is missing");
        }
        if self.has_eras() && of.era.is_some() != of.era_year.is_some() {
            return missing("an era and its year come together");
        }
        if kind != Kind::YearMonth && of.day.is_none() {
            return missing("the day is missing");
        }
        if of.month.is_none() && of.code.is_none() {
            return missing("the month is missing");
        }
        if let (true, Some(era), Some(year)) = (self.has_eras(), &of.era, of.era_year) {
            let Some(year) = self.year_of_era(era, year) else {
                return range("the calendar has no such era");
            };
            if of.year.is_some_and(|other| other != year) {
                return range("the year is not that of the era");
            }
            of.year = Some(year);
        }
        (of.era, of.era_year) = (None, None);
        let Some(code) = of.code else {
            return Ok(());
        };
        if !self.has_code(code) {
            return range(NO_MONTH);
        }
        let month = match of.year {
            _ if is_iso => code.0,
            None => return Ok(()),
            Some(year) => {
                let year = self.year(known_year(year)?);
                year.ordinal(self.constrained(&year, code, Overflow::Constrain)?)
            }
        };
        if of.month.is_some_and(|other| other != month.into()) {
            return range("the month is not that of its code");
        }
        of.month = Some(month.into());
        Ok(())
    }

    /// The month and the day in a year, as they are or the nearest that it has.
    fn regulated(self, year: &Year, of: &Fields, overflow: Overflow) -> Result<(u32, u32)> {
        let (month, day) = (
            of.month.expect("the fields are resolved"),
            of.day.expect("the fields are resolved"),
        );
        let near = month.clamp(1, year.months().into()) as u32;
        let near_day = day.clamp(1, year.length(near).into()) as u32;
        let is_there = (i64::from(near), i64::from(near_day)) == (month, day);
        if overflow == Overflow::Reject && !is_there {
            return range(NO_DATE);
        }
        if let Some(code) = of.code {
            self.constrained(year, code, overflow)?;
        }
        Ok((near, near_day))
    }

    /// §12.3.22 CalendarDateToISO ( calendar, fields, overflow ).
    fn to_iso(self, of: &Fields, overflow: Overflow) -> Result<Date> {
        let year = known_year(of.year.expect("the fields are resolved"))?;
        let year = self.year(year);
        let (month, day) = self.regulated(&year, of, overflow)?;
        let days = year.first + i64::from(year.before(month) + day - 1);
        Ok(Date::of_days(days))
    }

    /// §12.3.12 CalendarDateFromFields ( calendar, fields, overflow ).
    pub fn date(self, mut of: Fields, overflow: Overflow) -> Result<Date> {
        self.resolve(&mut of, Kind::Date)?;
        self.to_iso(&of, overflow)?.checked()
    }

    /// §12.3.13 CalendarYearMonthFromFields ( calendar, fields, overflow ).
    pub fn year_month(self, mut of: Fields, overflow: Overflow) -> Result<Date> {
        of.day = Some(1);
        self.resolve(&mut of, Kind::YearMonth)?;
        let date = self.to_iso(&of, overflow)?;
        if date.is_month_within() {
            return Ok(date);
        }
        range("the month is outside of the range of Temporal")
    }

    /// §12.3.14 CalendarMonthDayFromFields ( calendar, fields, overflow ).
    pub fn month_day(self, mut of: Fields, overflow: Overflow) -> Result<Date> {
        self.resolve(&mut of, Kind::MonthDay)?;
        if self == Calendar::Iso {
            // Any year says how long its February is.
            of.year = Some(
                of.year
                    .map_or(1972, |year| if is_leap(year) { 1972 } else { 1970 }),
            );
            let date = self.to_iso(&of, overflow)?;
            return Ok(Date::new(1972, date.month, date.day));
        }
        self.reference(&of, overflow)
    }

    /// §4.1.21 NonISOMonthDayToISOReferenceDate ( calendar, fields, overflow ) of the proposal.
    fn reference(self, of: &Fields, overflow: Overflow) -> Result<Date> {
        let day = of.day.expect("the fields are resolved");
        let (code, most) = match of.year {
            Some(number) => {
                let year = self.year(known_year(number)?);
                let last = Date::of_days(year.first + i64::from(year.days()) - 1);
                if !last.is_within() && !Date::of_days(year.first).is_within() {
                    return range(NO_YEAR);
                }
                let (month, _) = self.regulated(&year, of, overflow)?;
                let code = match of.code {
                    Some(code) => self.constrained(&year, code, overflow)?,
                    None => year.code(month),
                };
                (code, year.length(month))
            }
            None => (of.code.expect("the fields are resolved"), 0),
        };
        let [before, after] = [(1900, 1972), (1973, 2035)].map(|(from, to)| {
            let first = Date::new(from, 1, 1).days();
            (first, Date::new(to, 12, 31).days())
        });
        let years = |(from, to): (i64, i64)| self.year_of(from).0..=self.year_of(to).0;
        let most = match (most, self) {
            (0, Calendar::Chinese | Calendar::Dangi) => 30,
            (0, _) => {
                let all = years((before.0, after.1)).map(|year| self.year(year));
                let all = all.filter(|year| year.has(code));
                let all = all.map(|year| year.length(year.ordinal(code)));
                all.max().expect("each month is in some year")
            }
            (most, _) => most,
        };
        let near = day.clamp(1, most.into());
        if overflow == Overflow::Reject && near != day {
            return range(NO_DATE);
        }
        let day = near as u32;
        // The last such day of the first years, or else the first one of the others.
        let find = |code: MonthCode| {
            let on = |year: i64, (from, to): (i64, i64)| {
                let year = self.year(year);
                let month = year.has(code).then(|| year.ordinal(code))?;
                let is_there = day <= year.length(month);
                let at = year.first + i64::from(year.before(month) + day - 1);
                (is_there && (from..=to).contains(&at)).then_some(at)
            };
            let first = years(before).rev().find_map(|year| on(year, before));
            first.or_else(|| years(after).find_map(|year| on(year, after)))
        };
        let found = match (find(code), overflow) {
            (Some(at), _) => at,
            (None, Overflow::Reject) => return range(NO_DATE),
            (None, _) => find((code.0, false)).expect("each month has thirty days in some year"),
        };
        Ok(Date::of_days(found))
    }

    /// The months between the first days of two years: a mean month is so near to them that the nearest number is theirs.
    fn months_between(first: &Year, second: &Year) -> i64 {
        ((second.first - first.first) as f64 / 29.530_588_853).round() as i64
    }

    /// §4.1.16 BalanceNonISODate ( calendar, arithmeticYear, ordinalMonth, day ) of the proposal, for a month.
    fn plus_months(self, number: i64, month: u32, more: i64) -> Result<(Year, u32)> {
        let from = self.year(number);
        let ahead = i64::from(month) - 1 + more;
        if !self.is_lunisolar() {
            let count = i64::from(from.months());
            let year = known_year(number + ahead.div_euclid(count))?;
            return Ok((self.year(year), ahead.rem_euclid(count) as u32 + 1));
        }
        if ahead.abs() > YEARS * 13 {
            return range(NO_YEAR);
        }
        // The middle of the month is in its year.
        let middle = from.first + ((ahead as f64 + 0.5) * 29.530_588_853) as i64;
        let (year, to) = self.year_of(middle);
        known_year(year)?;
        let month = ahead - Calendar::months_between(&from, &to);
        debug_assert!(
            (0..to.months().into()).contains(&month),
            "month {month} is one of its year"
        );
        Ok((to, month as u32 + 1))
    }

    /// The day that years and months lead to, as it is or the nearest one of its month.
    fn plus(self, of: &Shown, years: i64, months: i64, overflow: Overflow) -> Result<i64> {
        let number = known_year(of.year + years)?;
        let year = self.year(number);
        let month = year.ordinal(self.constrained(&year, of.code, overflow)?);
        let (year, month) = self.plus_months(number, month, months)?;
        let day = of.day.min(year.length(month));
        if overflow == Overflow::Reject && day != of.day {
            return range(NO_DATE);
        }
        Ok(year.first + i64::from(year.before(month) + day - 1))
    }

    /// §12.3.7 CalendarDateAdd ( calendar, isoDate, duration, overflow ), and §4.1.18 NonISODateAdd of the proposal.
    pub fn add(self, date: Date, more: Days, overflow: Overflow) -> Result<Date> {
        let day = match more {
            Days {
                years: 0,
                months: 0,
                ..
            } => date.days(),
            _ => self.plus(&self.show(date), more.years, more.months, overflow)?,
        };
        let day = day + 7 * more.weeks + more.days;
        if i128::from(day.abs()) > MOST_INSTANT / i128::from(crate::iso::DAY) + 1 {
            return range("the date is outside of the range of Temporal");
        }
        Date::of_days(day).checked()
    }

    /// §12.3.9 CalendarDateUntil ( calendar, one, two, largestUnit ), and §4.1.19 NonISODateUntil of the proposal, whose loops look for the
    /// last number that does not go past the other date.
    pub fn until(self, one: Date, two: Date, largest: Unit) -> Days {
        let sign = (two.days() - one.days()).signum();
        let mut all = Days::default();
        let mut from = one.days();
        if sign != 0 && largest <= Unit::Month {
            let (of, target) = (self.show(one), self.show(two));
            // §4.1.17 NonISODateSurpasses, for years and months.
            let passes = |years: i64, months: i64| {
                let number = of.year + years;
                let by_code =
                    (number, of.code, of.day).cmp(&(target.year, target.code, target.day));
                if by_code as i64 * sign > 0 {
                    return true;
                }
                let year = self.year(number);
                let code = self.constrained(&year, of.code, Overflow::Constrain);
                let month = year.ordinal(code.expect("it is constrained"));
                let to = self.plus_months(number, month, months);
                let Ok((to, month)) = to else {
                    return true;
                };
                let by_month = (to.first, month, of.day).cmp(&(
                    two.days() - i64::from(target.day_of_year) + 1,
                    target.month,
                    target.day,
                ));
                by_month as i64 * sign > 0
            };
            if largest == Unit::Year {
                all.years = target.year - of.year;
                while all.years != 0 && passes(all.years, 0) {
                    all.years -= sign;
                }
            }
            let number = of.year + all.years;
            let year = self.year(number);
            let code = self.constrained(&year, of.code, Overflow::Constrain);
            let month = year.ordinal(code.expect("it is constrained"));
            let between = match self.is_lunisolar() {
                true => Calendar::months_between(&year, &self.year(target.year)),
                false => (target.year - number) * i64::from(year.months()),
            };
            let months = between + i64::from(target.month) - i64::from(month);
            all.months = if months * sign > 0 { months } else { 0 };
            while all.months != 0 && passes(all.years, all.months) {
                all.months -= sign;
            }
            let to = self.plus(&of, all.years, all.months, Overflow::Constrain);
            from = to.expect("it is on the way to a date in the range");
        }
        all.days = two.days() - from;
        if largest == Unit::Week {
            (all.weeks, all.days) = (all.days / 7, all.days % 7);
        }
        all
    }
}
