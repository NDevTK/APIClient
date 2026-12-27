//! The years of each calendar: on which day one begins, and how long its months are. The tables, and what holds outside of them, are those
//! of Chrome 159, asked by tests/years.mjs, which says of every year in the range of Temporal that both agree.

use super::Calendar;
use super::tables::{CHINESE, DANGI, UMALQURA};
use crate::zone::days;

/// Intl era and monthCode §4.1.3 "Month Codes": the number, and whether it is the leap month behind that one.
pub type MonthCode = (u32, bool);

fn is_leap(year: i64) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

fn days_in_month(year: i64, month: u32) -> u32 {
    match month {
        2 => 28 + u32::from(is_leap(year)),
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Months that a year has at most.
const MOST: usize = 13;

/// A year of a calendar.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Year {
    /// Its first day, since 1970.
    pub first: i64,
    lengths: [u8; MOST],
    count: u8,
    /// Which month from 1 on is the leap month, or 0.
    pub leap: u8,
}

/// The years that the rule of 33 makes leap years and that are none, the year after each being one instead.
const PERSIAN_LATE: [i64; 78] = [
    1502, 1601, 1634, 1667, 1700, 1733, 1766, 1799, 1832, 1865, 1898, 1931, 1964, 1997, 2030, 2059,
    2063, 2096, 2129, 2158, 2162, 2191, 2195, 2224, 2228, 2257, 2261, 2290, 2294, 2323, 2327, 2356,
    2360, 2389, 2393, 2422, 2426, 2455, 2459, 2488, 2492, 2521, 2525, 2554, 2558, 2587, 2591, 2620,
    2624, 2653, 2657, 2686, 2690, 2719, 2723, 2748, 2752, 2756, 2781, 2785, 2789, 2818, 2822, 2847,
    2851, 2855, 2880, 2884, 2888, 2913, 2917, 2921, 2946, 2950, 2954, 2979, 2983, 2987,
];

/// The day since 1970 of the first of Farvardin.
fn persian_year(year: i64) -> i64 {
    let late = i64::from(PERSIAN_LATE.binary_search(&(year - 1)).is_ok());
    -492_268 + 365 * (year - 1) + (8 * year + 21).div_euclid(33) - late
}

/// The first year in the tables of the Chinese and the Korean calendar, and in that of Umm al-Qura.
const FIRST_OF_MOONS: i64 = 1900;
const FIRST_OF_UMALQURA: i64 = 1300;

impl Year {
    fn of(first: i64, lengths: &[u8], leap: u8) -> Year {
        let mut all = [0; MOST];
        all[..lengths.len()].copy_from_slice(lengths);
        Year {
            first,
            lengths: all,
            count: lengths.len() as u8,
            leap,
        }
    }

    pub fn months(&self) -> u32 {
        self.count.into()
    }

    /// The days of a month, which counts from 1.
    pub fn length(&self, month: u32) -> u32 {
        self.lengths[month as usize - 1].into()
    }

    pub fn days(&self) -> u32 {
        self.lengths.iter().map(|length| u32::from(*length)).sum()
    }

    /// The days before a month.
    pub fn before(&self, month: u32) -> u32 {
        let before = &self.lengths[..month as usize - 1];
        before.iter().map(|length| u32::from(*length)).sum()
    }

    /// The month and the day in it, both from 1 on, of a day that so many days of the year are before.
    pub fn month_of(&self, mut left: u32) -> (u32, u32) {
        let mut month = 1;
        while left >= self.length(month) {
            left -= self.length(month);
            month += 1;
        }
        (month, left + 1)
    }

    /// §4.1.5 YearContainsMonthCode.
    pub fn has(&self, (number, is_leap): MonthCode) -> bool {
        !is_leap || u32::from(self.leap) == number + 1
    }

    /// §4.1.7 MonthCodeToOrdinal, of one that the year has.
    pub fn ordinal(&self, (number, is_leap): MonthCode) -> u32 {
        let leap = u32::from(self.leap);
        number + u32::from(is_leap || leap != 0 && number >= leap)
    }

    pub fn code(&self, month: u32) -> MonthCode {
        let leap = u32::from(self.leap);
        let is_behind = leap != 0 && month >= leap;
        (month - u32::from(is_behind), month == leap)
    }
}

/// Years of twelve months that have 30 and 29 days in turn, but for the last one of a long year.
fn moons_in_turn(first: i64, is_long: bool) -> Year {
    let mut lengths = [30, 29, 30, 29, 30, 29, 30, 29, 30, 29, 30, 29];
    lengths[11] += u8::from(is_long);
    Year::of(first, &lengths, 0)
}

/// The days of the Hebrew calendar up to the first of Tishri of a year, before the two of its four postponements that look at the lengths
/// of years: Reingold and Dershowitz, "Calendrical Calculations", "The Hebrew Calendar".
fn hebrew_moon(year: i64) -> i64 {
    let months = (235 * year - 234).div_euclid(19);
    let parts = 12_084 + 13_753 * months;
    let day = 29 * months + parts.div_euclid(25_920);
    day + i64::from((3 * (day + 1)).rem_euclid(7) < 3)
}

fn hebrew_first(year: i64) -> i64 {
    const EPOCH: i64 = -2_092_590;
    let [before, now, next] = [year - 1, year, year + 1].map(hebrew_moon);
    let late = if next - now == 356 {
        2
    } else {
        i64::from(now - before == 382)
    };
    EPOCH + now + late
}

fn hebrew(year: i64) -> Year {
    let first = hebrew_first(year);
    let days = hebrew_first(year + 1) - first;
    let is_leap = days > 380;
    // Heshvan has a day more in the longest years, and Kislev one less in the shortest.
    let of_two = match days % 10 {
        3 => [29, 29],
        4 => [29, 30],
        _ => [30, 30],
    };
    let mut lengths = vec![30, of_two[0], of_two[1], 29, 30];
    if is_leap {
        lengths.push(30);
    }
    lengths.extend([29, 30, 29, 30, 29, 30, 29]);
    Year::of(first, &lengths, if is_leap { 6 } else { 0 })
}

/// A year in a table: a bit for each month of 30 days, from the first on, above these four bits for which month is the leap month, and then
/// how many days behind the first of January it begins.
fn in_table(of: u32, year: i64) -> Year {
    let leap = (of >> 13 & 15) as u8;
    let count = if leap == 0 { 12 } else { 13 };
    let lengths: Vec<u8> = (0..count).map(|i| 29 + (of >> i & 1) as u8).collect();
    Year::of(days(year, 1, 1) + i64::from(of >> 17), &lengths, leap)
}

/// The Chinese calendar by the mean sun and the mean moon, `ahead` milliseconds ahead of UTC: a month begins on the day of a new moon, the one
/// of the winter solstice is the eleventh, and one in which the sun comes to none of its twelve places is the leap month.
fn by_mean_moons(year: i64, ahead: i64) -> Year {
    const DAY: i64 = 86_400_000;
    /// The mean year of the Gregorian calendar, and the mean month of the year 2000.
    const SUN: i64 = 31_556_952_000;
    const MOON: i64 = 2_551_442_876;
    /// 1999-12-22 07:44 and 2000-01-06 18:14.
    const SOLSTICE: i64 = 945_848_640_000;
    const NEW_MOON: i64 = 947_182_440_000;
    // The last time on or before a day, of what comes back.
    let before = |day: i64, at: i64, every: i64| {
        let at = at + ahead;
        at + ((day + 1) * DAY - 1 - at).div_euclid(every) * every
    };
    let mut sun = before(days(year, 1, 1), SOLSTICE, SUN);
    let mut moon = before(sun.div_euclid(DAY), NEW_MOON, MOON);
    let (mut number, mut lengths, mut leap, mut first) = (10, Vec::with_capacity(MOST), 0, None);
    loop {
        let [now, next] = [moon, moon + MOON].map(|at| at.div_euclid(DAY));
        let is_leap = sun.div_euclid(DAY) >= next;
        if !is_leap {
            number = number % 12 + 1;
            sun += SUN / 12;
        }
        if number == 1 && !is_leap {
            if let Some(first) = first {
                return Year::of(first, &lengths, leap);
            }
            first = Some(now);
        }
        if first.is_some() {
            lengths.push((next - now) as u8);
            if is_leap {
                leap = lengths.len() as u8;
            }
        }
        moon += MOON;
    }
}

fn by_moons(table: &[u32], year: i64, now: i64) -> Year {
    if let Some(of) = usize::try_from(year - FIRST_OF_MOONS)
        .ok()
        .and_then(|at| table.get(at))
    {
        return in_table(*of, year);
    }
    // Before the tables both go by the time of Beijing's meridian.
    const BEIJING: i64 = 27_940_000;
    by_mean_moons(year, if year < FIRST_OF_MOONS { BEIJING } else { now })
}

fn islamic(year: i64, epoch: i64) -> Year {
    let first = |year: i64| epoch + 354 * (year - 1) + (3 + 11 * year).div_euclid(30);
    moons_in_turn(first(year), first(year + 1) - first(year) == 355)
}

const CIVIL: i64 = -492_148;

fn umalqura(year: i64) -> Year {
    let at = usize::try_from(year - FIRST_OF_UMALQURA).ok();
    let Some(at) = at.filter(|at| *at < UMALQURA.len()) else {
        return islamic(year, CIVIL);
    };
    let days = |of: u16| 29 * 12 + i64::from(of.count_ones());
    let first = islamic(FIRST_OF_UMALQURA - 1, CIVIL);
    let before: i64 = UMALQURA[..at].iter().map(|of| days(*of)).sum();
    let lengths: Vec<u8> = (0..12)
        .map(|i| 29 + (UMALQURA[at] >> i & 1) as u8)
        .collect();
    Year::of(first.first + i64::from(first.days()) + before, &lengths, 0)
}

/// Years of twelve months of 30 days, and five or six days behind them.
fn egyptian(year: i64, epoch: i64) -> Year {
    let mut lengths = [30; MOST];
    lengths[12] = if year.rem_euclid(4) == 3 { 6 } else { 5 };
    let first = epoch + 365 * (year - 1) + year.div_euclid(4);
    Year::of(first, &lengths, 0)
}

impl Calendar {
    /// The common year that begins in the first year of a calendar with the months of the Gregorian one, less one.
    fn since(self) -> i64 {
        match self {
            Calendar::Buddhist => -543,
            Calendar::Roc => 1911,
            _ => 0,
        }
    }

    pub fn year(self, year: i64) -> Year {
        match self {
            Calendar::Chinese => by_moons(&CHINESE, year, 8 * 3_600_000),
            Calendar::Dangi => by_moons(&DANGI, year, 9 * 3_600_000),
            Calendar::Coptic => egyptian(year, -615_558),
            Calendar::Ethiopic => egyptian(year, -716_367),
            Calendar::Ethioaa => egyptian(year, -2_725_242),
            Calendar::Hebrew => hebrew(year),
            Calendar::IslamicCivil => islamic(year, CIVIL),
            Calendar::IslamicTbla => islamic(year, CIVIL - 1),
            Calendar::IslamicUmalqura => umalqura(year),
            Calendar::Indian => {
                let leap = u8::from(is_leap(year + 78));
                let mut lengths = [30; 12];
                lengths[..6].fill(31);
                lengths[0] = 30 + leap;
                let first = days(year + 78, 3, 22) - i64::from(leap);
                Year::of(first, &lengths, 0)
            }
            Calendar::Persian => {
                let first = persian_year(year);
                let mut lengths = [30; 12];
                lengths[..6].fill(31);
                lengths[11] = (persian_year(year + 1) - first - 336) as u8;
                Year::of(first, &lengths, 0)
            }
            _ => {
                let year = year + self.since();
                let lengths = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12];
                let lengths = lengths.map(|month| days_in_month(year, month) as u8);
                Year::of(days(year, 1, 1), &lengths, 0)
            }
        }
    }

    /// The year that a day since 1970 is in, with its number.
    pub fn year_of(self, day: i64) -> (i64, Year) {
        // The mean lengths are so near that a year or two are all that is left to go.
        let (epoch, days, years) = match self {
            Calendar::Hebrew => (-2_092_590, 35_975_351, 98_496),
            Calendar::IslamicCivil | Calendar::IslamicTbla | Calendar::IslamicUmalqura => {
                (CIVIL, 10_631, 30)
            }
            Calendar::Coptic => (-615_558, 1461, 4),
            Calendar::Ethiopic => (-716_367, 1461, 4),
            Calendar::Ethioaa => (-2_725_242, 1461, 4),
            Calendar::Persian => (-492_268, 12_053, 33),
            Calendar::Indian => (-690_673, 146_097, 400),
            _ => (-719_162 + 146_097 * self.since() / 400, 146_097, 400),
        };
        let mut at = (day - epoch).div_euclid(days) * years
            + (day - epoch).rem_euclid(days) * years / days
            + 1;
        let mut year = self.year(at);
        while year.first > day {
            at -= 1;
            year = self.year(at);
        }
        loop {
            let next = self.year(at + 1);
            if next.first > day {
                return (at, year);
            }
            (at, year) = (at + 1, next);
        }
    }
}
