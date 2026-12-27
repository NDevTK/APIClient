//! The calendars: ECMA-402 Intl era and monthCode §1.1 "Calendar types".

mod moon;
mod tables;
mod years;

pub use years::{MonthCode, Year};

use crate::data::ALL;
use crate::zone::date;

/// ECMA-402 §11.2.3 Internal slots: how hours are counted.
pub const HOUR_CYCLES: [&str; 4] = ["h11", "h12", "h23", "h24"];

macro_rules! calendars {
    ($($name:ident = $id:literal, $texts:expr;)*) => {
        /// A calendar of UTS #35 Part 4 §2 "Calendar Elements".
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        pub enum Calendar { $($name,)* }

        impl Calendar {
            const ALL: &[Calendar] = &[$(Calendar::$name,)*];

            pub fn id(self) -> &'static str {
                match self { $(Calendar::$name => $id,)* }
            }

            /// What the names of its texts begin with, the first that has one being right, before those of the Gregorian calendar.
            pub fn texts(self) -> &'static [&'static str] {
                match self { $(Calendar::$name => &$texts,)* }
            }
        }
    };
}
calendars! {
    Iso = "iso8601", ["iso8601"];
    Gregorian = "gregory", [];
    Buddhist = "buddhist", ["buddhist", "generic"];
    Chinese = "chinese", ["chinese"];
    Coptic = "coptic", ["coptic", "generic"];
    Dangi = "dangi", ["dangi", "chinese"];
    Ethioaa = "ethioaa", ["ethiopic-amete-alem", "ethiopic", "generic"];
    Ethiopic = "ethiopic", ["ethiopic", "generic"];
    Hebrew = "hebrew", ["hebrew", "generic"];
    Indian = "indian", ["indian", "generic"];
    Islamic = "islamic", ["islamic", "generic"];
    IslamicCivil = "islamic-civil", ["islamic", "generic"];
    IslamicRgsa = "islamic-rgsa", ["islamic", "generic"];
    IslamicTbla = "islamic-tbla", ["islamic", "generic"];
    IslamicUmalqura = "islamic-umalqura", ["islamic", "generic"];
    Japanese = "japanese", ["japanese", "generic"];
    Persian = "persian", ["persian", "generic"];
    Roc = "roc", ["roc", "generic"];
}

/// A day of a calendar.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Day {
    /// The place of the era among the names.
    pub era: usize,
    pub year: i64,
    /// The common year that most of the year is in, where its number is one of sixty.
    pub common: i64,
    /// From 1 on. The two months of Adar are the sixth and the seventh, and one that is alone is the seventh.
    pub month: u32,
    /// Whether it is the leap month of the number, or in the Hebrew calendar whether the year has one.
    pub is_leap: bool,
    pub day: u32,
    /// Sunday is 0.
    pub weekday: usize,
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
    pub fn of(id: &str) -> Option<Calendar> {
        Calendar::ALL.iter().copied().find(|of| of.id() == id)
    }

    /// The day of a day since 1970, as ICU has it: Chrome's Intl goes by other tables for the moon than its Temporal, whose are in `years`.
    ///
    /// Residual: the years of the Hebrew calendar below zero go by its rule here, and in Chrome 159 some begin a day or two beside it. The diff
    /// that has them there reckons those as ICU does, with the remainders of C; until then such dates show another day.
    pub fn day(self, day: i64) -> Day {
        let weekday = (day + 4).rem_euclid(7) as usize;
        // ICU counts the days before 15 October 1582 as Julius' calendar does, but in the Gregorian one, which JavaScript has throughout.
        let is_old = day < -141_427 && !matches!(self, Calendar::Gregorian | Calendar::Iso);
        let of_common = |era: &dyn Fn((i64, u32, u32)) -> (usize, i64)| {
            let common = if is_old { julian(day) } else { date(day) };
            (era(common), common.1, false, common.2)
        };
        let ((era, year), month, is_leap, of_month) = match self {
            Calendar::Gregorian | Calendar::Iso => of_common(&|(common, ..)| match common {
                1.. => (1, common),
                _ => (0, 1 - common),
            }),
            Calendar::Buddhist => of_common(&|(common, ..)| (0, common + 543)),
            Calendar::Roc => of_common(&|(common, ..)| match common {
                1912.. => (1, common - 1911),
                _ => (0, 1912 - common),
            }),
            Calendar::Japanese => of_common(&|common| {
                let (era, before) = japanese(common);
                (era, common.0 - before)
            }),
            Calendar::Chinese | Calendar::Dangi => {
                let (common, month, is_leap, of_month) = moon::chinese(self, day);
                return Day {
                    era: 0,
                    year: (common - 4).rem_euclid(60) + 1,
                    common,
                    month,
                    is_leap,
                    day: of_month,
                    weekday,
                };
            }
            Calendar::Islamic | Calendar::IslamicRgsa => {
                let (year, month, of_month) = moon::islamic(day);
                ((0, year), month, false, of_month)
            }
            _ => {
                let (number, year) = self.year_of(day);
                let (month, of_month) = year.month_of((day - year.first) as u32);
                let (month, is_leap) = match self {
                    Calendar::Hebrew => (
                        month + u32::from(year.leap == 0 && month > 5),
                        year.leap != 0,
                    ),
                    _ => (month, false),
                };
                let of = match self {
                    Calendar::Coptic if number < 1 => (0, 1 - number),
                    Calendar::Ethiopic if number < 1 => (0, number + 5500),
                    Calendar::Coptic | Calendar::Ethiopic => (1, number),
                    _ => (0, number),
                };
                (of, month, is_leap, of_month)
            }
        };
        Day {
            era,
            year,
            common: year,
            month,
            is_leap,
            day: of_month,
            weekday,
        }
    }
}
