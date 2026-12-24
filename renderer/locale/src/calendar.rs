//! The calendars whose years are counted from days of the sun: ECMA-402 Intl era and monthCode §1.1 "Calendar types".

use crate::data::ALL;
use crate::zone::date;

/// ECMA-402 §11.2.3 Internal slots: how hours are counted.
pub const HOUR_CYCLES: [&str; 4] = ["h11", "h12", "h23", "h24"];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Calendar {
    Gregorian,
    Buddhist,
    Japanese,
    Persian,
    Minguo,
}

/// A day of a calendar.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Day {
    /// The place of the era among the names.
    pub era: usize,
    pub year: i64,
    /// From 1 on.
    pub month: u32,
    pub day: u32,
    /// Sunday is 0.
    pub weekday: usize,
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

fn persian(day: i64) -> (i64, u32, u32) {
    let mut year = 1 + (33 * (day + 492_268) + 3).div_euclid(12_053);
    while persian_year(year + 1) <= day {
        year += 1;
    }
    while persian_year(year) > day {
        year -= 1;
    }
    let of_year = day - persian_year(year);
    let month = if of_year < 216 {
        of_year / 31
    } else {
        (of_year - 6) / 30
    };
    let first = if month < 7 {
        month * 31
    } else {
        month * 30 + 6
    };
    (year, month as u32 + 1, (of_year - first) as u32 + 1)
}

/// The year, the month and the day of a day since 1970 in the calendar of Julius.
fn julian(day: i64) -> (i64, u32, u32) {
    // Of years that begin in March, the first of them in the year 0.
    let days = day + 719_470;
    let year = (4 * days + 3).div_euclid(1461);
    let of_year = days - (1461 * year).div_euclid(4);
    let month = (5 * of_year + 2) / 153;
    let of_month = of_year - (153 * month + 2) / 5 + 1;
    let (year, month) = if month < 10 {
        (year, month + 3)
    } else {
        (year + 1, month - 9)
    };
    (year, month as u32, of_month as u32)
}

/// The era of Japan's of a day, and the common year before its first; days before all eras are counted from the first one's year.
fn japanese(day: (i64, u32, u32)) -> (usize, i64) {
    let mut eras = ALL
        .say("eras/japanese")
        .split('|')
        .enumerate()
        .map(|(i, start)| {
            let mut parts = start
                .split('-')
                .map(|part| part.parse::<i64>().expect("cldr.mjs writes numbers"));
            let mut next = || parts.next().expect("three numbers");
            (i, (next(), next() as u32, next() as u32))
        });
    let first = eras.next().expect("there are eras");
    let (era, start) = eras.take_while(|era| era.1 <= day).last().unwrap_or(first);
    (era, start.0 - 1)
}

impl Calendar {
    /// The calendar of a type of UTS #35 Part 4 §2 "Calendar Elements", where it is built.
    pub fn of(name: &str) -> Option<Calendar> {
        Some(match name {
            "gregory" => Calendar::Gregorian,
            "buddhist" => Calendar::Buddhist,
            "japanese" => Calendar::Japanese,
            "persian" => Calendar::Persian,
            "roc" => Calendar::Minguo,
            _ => return None,
        })
    }

    /// What the names of its texts begin with, before those that all calendars but the Gregorian one share.
    pub fn name(self) -> Option<&'static str> {
        match self {
            Calendar::Gregorian => None,
            Calendar::Buddhist => Some("buddhist"),
            Calendar::Japanese => Some("japanese"),
            Calendar::Persian => Some("persian"),
            Calendar::Minguo => Some("roc"),
        }
    }

    /// The day of a day since 1970.
    pub fn day(self, day: i64) -> Day {
        // ICU counts the days before 15 October 1582 as Julius' calendar does, but in the Gregorian one, which JavaScript has throughout.
        let is_old = day < -141_427 && !matches!(self, Calendar::Gregorian | Calendar::Persian);
        let (common, month, of_month) = if is_old { julian(day) } else { date(day) };
        let (era, year) = match self {
            Calendar::Gregorian if common < 1 => (0, 1 - common),
            Calendar::Gregorian => (1, common),
            Calendar::Buddhist => (0, common + 543),
            Calendar::Minguo if common < 1912 => (0, 1912 - common),
            Calendar::Minguo => (1, common - 1911),
            Calendar::Japanese => {
                let (era, before) = japanese((common, month, of_month));
                (era, common - before)
            }
            Calendar::Persian => (0, persian(day).0),
        };
        let (month, of_month) = match self {
            Calendar::Persian => (persian(day).1, persian(day).2),
            _ => (month, of_month),
        };
        Day {
            era,
            year,
            month,
            day: of_month,
            weekday: (day + 4).rem_euclid(7) as usize,
        }
    }
}
