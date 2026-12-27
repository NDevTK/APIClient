//! The sun and the moon as ICU reckons them, and the calendars that Intl has go by them: `CalendarAstronomer`, `ChineseCalendar`,
//! `DangiCalendar` and `IslamicCalendar` of ICU 78, whose astronomy is that of Duffett-Smith, "Practical Astronomy with Your Calculator".
//! Temporal's calendars are others: `years`.

use super::Calendar;
use crate::zone::{date, days};
use math::{atan, atan2, cos, sin, tan};
use std::f64::consts::PI;

const DAY: f64 = 86_400_000.0;
const HOUR: f64 = 3_600_000.0;
const SYNODIC_MONTH: f64 = 29.530588853;
const TROPICAL_YEAR: f64 = 365.242191;
/// 1970-01-01 as a Julian day, and the day that the places of the sun and the moon are known for.
const UNIX: f64 = 2_440_587.5;
const EPOCH: f64 = 2_447_891.5;

const fn radians(degrees: f64) -> f64 {
    degrees * PI / 180.0
}

const SUN_ETA: f64 = radians(279.403303);
const SUN_OMEGA: f64 = radians(282.768422);
const SUN_ECCENTRICITY: f64 = 0.016713;
const MOON_LONGITUDE: f64 = radians(318.351648);
const MOON_PERIGEE: f64 = radians(36.340410);
const MOON_NODE: f64 = radians(318.510107);
const MOON_INCLINATION: f64 = radians(5.145366);

/// An angle from zero on, and one from minus a half turn on.
fn positive(angle: f64) -> f64 {
    angle - 2.0 * PI * (angle / (2.0 * PI)).floor()
}

fn signed(angle: f64) -> f64 {
    positive(angle + PI) - PI
}

/// The sun's longitude at a time in milliseconds since 1970, and its mean anomaly.
fn sun(time: f64) -> (f64, f64) {
    let day = time / DAY + UNIX - EPOCH;
    let angle = positive(2.0 * PI / TROPICAL_YEAR * day);
    let anomaly = positive(angle + SUN_ETA - SUN_OMEGA);
    // Kepler's equation by Newton's method.
    let mut e = anomaly;
    loop {
        let delta = e - SUN_ECCENTRICITY * sin(e) - anomaly;
        e -= delta / (1.0 - SUN_ECCENTRICITY * cos(e));
        if delta.abs() <= 1e-5 {
            break;
        }
    }
    let ratio = (1.0 + SUN_ECCENTRICITY) / (1.0 - SUN_ECCENTRICITY);
    let anomalous = 2.0 * atan(tan(e / 2.0) * ratio.sqrt());
    (positive(anomalous + SUN_OMEGA), anomaly)
}

/// How far the moon is ahead of the sun, which is zero when it is new.
fn moon_age(time: f64) -> f64 {
    let (sun, sun_anomaly) = sun(time);
    let day = time / DAY + UNIX - EPOCH;
    let mean = positive(radians(13.1763966) * day + MOON_LONGITUDE);
    let anomaly = positive(mean - radians(0.1114041) * day - MOON_PERIGEE);
    let evection = radians(1.2739) * sin(2.0 * (mean - sun) - anomaly);
    let annual = radians(0.1858) * sin(sun_anomaly);
    let third = radians(0.3700) * sin(sun_anomaly);
    let anomaly = anomaly + (evection - annual - third);
    let center = radians(6.2886) * sin(anomaly);
    let fourth = radians(0.2140) * sin(2.0 * anomaly);
    let longitude = mean + evection + center - annual + fourth;
    let longitude = longitude + radians(0.6583) * sin(2.0 * (longitude - sun));
    let node = positive(MOON_NODE - radians(0.0529539) * day) - radians(0.16) * sin(sun_anomaly);
    let y = sin(longitude - node);
    let x = cos(longitude - node);
    let on_ecliptic = atan2(y * cos(MOON_INCLINATION), x) + node;
    positive(on_ecliptic - sun)
}

/// `timeOfAngle`: the next time, or the last one before, at which an angle that comes round in so many days is the one that is looked for.
fn time_of(angle: impl Fn(f64) -> f64, from: f64, wanted: f64, period: f64, is_next: bool) -> f64 {
    const MINUTE: f64 = 60_000.0;
    let mut from = from;
    'again: loop {
        let mut last = angle(from);
        let turn = if is_next { 0.0 } else { -2.0 * PI };
        let mut step = (positive(wanted - last) + turn) * (period * DAY) / (2.0 * PI);
        let mut last_step = step;
        let mut time = from + step.ceil();
        loop {
            let now = angle(time);
            let factor = (step / signed(now - last)).abs();
            step = signed(wanted - now) * factor;
            if step.abs() > last_step.abs() {
                // It goes away from what it looks for, and begins an eighth of the period on.
                let on = (period * DAY / 8.0).ceil();
                from += if is_next { on } else { -on };
                continue 'again;
            }
            (last_step, last) = (step, now);
            time += step.ceil();
            if step.abs() <= MINUTE {
                return time;
            }
        }
    }
}

/// A month of the Chinese calendar or the Korean one, by the time of a meridian.
#[derive(Clone, Copy)]
struct Meridian(Calendar);

/// Days between two new moons that are next to each other, less some.
const GAP: i64 = 25;

fn months_between(from: i64, to: i64) -> i64 {
    ((to - from) as f64 / SYNODIC_MONTH).round() as i64
}

impl Meridian {
    fn ahead(self, time: f64) -> f64 {
        let year = |year: i64| ((year - 1970) * 365) as f64 * DAY;
        match self.0 {
            Calendar::Dangi if time >= year(1912) => 9.0 * HOUR,
            Calendar::Dangi if (year(1897)..year(1898)).contains(&time) => 7.0 * HOUR,
            _ => 8.0 * HOUR,
        }
    }

    fn time(self, day: i64) -> f64 {
        let time = day as f64 * DAY;
        time - self.ahead(time)
    }

    fn day(self, time: f64) -> i64 {
        ((time + self.ahead(time)) / DAY).floor() as i64
    }

    fn winter_solstice(self, year: i64) -> i64 {
        let from = self.time(days(year, 12, 1));
        self.day(time_of(
            |time| sun(time).0,
            from,
            1.5 * PI,
            TROPICAL_YEAR,
            true,
        ))
    }

    fn new_moon(self, near: i64, is_next: bool) -> i64 {
        self.day(time_of(
            moon_age,
            self.time(near),
            0.0,
            SYNODIC_MONTH,
            is_next,
        ))
    }

    /// Whether the sun comes to none of the twelve middle places in the month of a new moon.
    fn is_without_term(self, moon: i64) -> bool {
        let term = |day: i64| ((6.0 * sun(self.time(day)).0 / PI) as i64 + 2) % 12;
        term(moon) == term(self.new_moon(moon + GAP, true))
    }

    fn has_leap_between(self, first: i64, mut last: i64) -> bool {
        while last >= first {
            if self.is_without_term(last) {
                return true;
            }
            last = self.new_moon(last - GAP, false);
        }
        false
    }
}

/// The common year that most of a year of the calendar is in, the month and whether it is the leap month of that number, and the day.
pub fn chinese(calendar: Calendar, day: i64) -> (i64, u32, bool, u32) {
    let of = Meridian(calendar);
    let (year, common_month, _) = date(day);
    let mut before = of.winter_solstice(year);
    let after = if day < before {
        let after = before;
        before = of.winter_solstice(year - 1);
        after
    } else {
        of.winter_solstice(year + 1)
    };
    let first = of.new_moon(before + 1, true);
    let last = of.new_moon(after + 1, false);
    let this = of.new_moon(day + 1, false);
    let has_leap = months_between(first, last) == 12;
    let mut month = months_between(first, this);
    if has_leap && of.has_leap_between(first, this) {
        month -= 1;
    }
    if month < 1 {
        month += 12;
    }
    let is_leap = has_leap
        && of.is_without_term(this)
        && !of.has_leap_between(first, of.new_moon(this - GAP, false));
    let year = if month < 11 || common_month >= 7 {
        year
    } else {
        year - 1
    };
    (year, month as u32, is_leap, (day - this) as u32 + 1)
}

/// The first day of a month since the first of the calendar, by the first evening on which the moon may be seen.
fn islamic_month(month: i64) -> i64 {
    const HIJRA: i64 = -492_148;
    let age = |day: i64| signed(moon_age(day as f64 * DAY));
    let mut day = HIJRA + (month as f64 * SYNODIC_MONTH).floor() as i64;
    if age(day) >= 0.0 {
        while age(day) >= 0.0 {
            day -= 1;
        }
    } else {
        while age(day) < 0.0 {
            day += 1;
        }
    }
    day + 1
}

/// The year, the month and the day of the calendar of Islam by the moon.
pub fn islamic(day: i64) -> (i64, u32, u32) {
    let mut month = ((day + 492_148) as f64 / SYNODIC_MONTH).floor() as i64 + 1;
    let mut first = islamic_month(month);
    while first > day {
        month -= 1;
        first = islamic_month(month);
    }
    let year = month.div_euclid(12) + 1;
    (
        year,
        month.rem_euclid(12) as u32 + 1,
        (day - first) as u32 + 1,
    )
}
