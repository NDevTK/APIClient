//! §13.5 Units, and §13.27 to §13.30: rounding to a multiple.

use math::power_of_two;

/// §13.5 Units, from the largest on.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
#[repr(u8)]
pub enum Unit {
    Year,
    Month,
    Week,
    Day,
    Hour,
    Minute,
    Second,
    Millisecond,
    Microsecond,
    Nanosecond,
}

impl Unit {
    pub const ALL: [Unit; 10] = [
        Unit::Year,
        Unit::Month,
        Unit::Week,
        Unit::Day,
        Unit::Hour,
        Unit::Minute,
        Unit::Second,
        Unit::Millisecond,
        Unit::Microsecond,
        Unit::Nanosecond,
    ];
    pub const NAMES: [&'static str; 10] = [
        "year",
        "month",
        "week",
        "day",
        "hour",
        "minute",
        "second",
        "millisecond",
        "microsecond",
        "nanosecond",
    ];

    /// The unit of its name, or of its name for many.
    pub fn of(name: &str) -> Option<Unit> {
        let one = name.strip_suffix('s').unwrap_or(name);
        let at = Unit::NAMES.iter().position(|of| *of == one)?;
        Some(Unit::ALL[at])
    }

    /// The next one before it.
    pub fn larger(self) -> Unit {
        Unit::ALL[(self as usize).saturating_sub(1)]
    }

    /// §13.21 IsCalendarUnit ( unit ).
    pub fn is_calendar(self) -> bool {
        self <= Unit::Week
    }

    /// §13.22 TemporalUnitCategory ( unit ): whether it is a date's.
    pub fn is_date(self) -> bool {
        self <= Unit::Day
    }

    /// The length of a day's or a smaller one.
    pub fn nanoseconds(self) -> i64 {
        match self {
            Unit::Day => 86_400_000_000_000,
            Unit::Hour => 3_600_000_000_000,
            Unit::Minute => 60_000_000_000,
            Unit::Second => 1_000_000_000,
            Unit::Millisecond => 1_000_000,
            Unit::Microsecond => 1000,
            Unit::Nanosecond => 1,
            Unit::Year | Unit::Month | Unit::Week => unreachable!("its length is a calendar's"),
        }
    }

    /// §13.23 MaximumTemporalDurationRoundingIncrement ( unit ).
    pub fn most(self) -> Option<i64> {
        match self {
            Unit::Year | Unit::Month | Unit::Week | Unit::Day => None,
            Unit::Hour => Some(24),
            Unit::Minute | Unit::Second => Some(60),
            _ => Some(1000),
        }
    }
}

/// ECMA-402 §16.5.19 "Rounding Modes", in the order of the names below.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum RoundingMode {
    Ceil,
    Floor,
    Expand,
    Trunc,
    HalfCeil,
    HalfFloor,
    HalfExpand,
    HalfTrunc,
    HalfEven,
}

impl RoundingMode {
    pub const NAMES: [&'static str; 9] = [
        "ceil",
        "floor",
        "expand",
        "trunc",
        "halfCeil",
        "halfFloor",
        "halfExpand",
        "halfTrunc",
        "halfEven",
    ];

    pub fn of(name: &str) -> Option<RoundingMode> {
        use RoundingMode::{
            Ceil, Expand, Floor, HalfCeil, HalfEven, HalfExpand, HalfFloor, HalfTrunc, Trunc,
        };
        let all = [
            Ceil, Floor, Expand, Trunc, HalfCeil, HalfFloor, HalfExpand, HalfTrunc, HalfEven,
        ];
        let at = RoundingMode::NAMES.iter().position(|of| *of == name)?;
        Some(all[at])
    }

    /// §13.8 NegateRoundingMode ( roundingMode ).
    pub fn negated(self) -> RoundingMode {
        match self {
            RoundingMode::Ceil => RoundingMode::Floor,
            RoundingMode::Floor => RoundingMode::Ceil,
            RoundingMode::HalfCeil => RoundingMode::HalfFloor,
            RoundingMode::HalfFloor => RoundingMode::HalfCeil,
            other => other,
        }
    }

    /// §13.27 GetUnsignedRoundingMode ( roundingMode, sign ) with §13.28 ApplyUnsignedRoundingMode: whether a size between two steps goes
    /// away from zero. `half` is how the part behind the lower one compares with a half, and `is_odd` whether that one is odd.
    pub fn is_up(self, is_negative: bool, half: std::cmp::Ordering, is_odd: bool) -> bool {
        use std::cmp::Ordering::{Equal, Greater, Less};
        match self {
            RoundingMode::Expand => true,
            RoundingMode::Trunc => false,
            RoundingMode::Ceil => !is_negative,
            RoundingMode::Floor => is_negative,
            _ => match half {
                Less => false,
                Greater => true,
                Equal => match self {
                    RoundingMode::HalfExpand => true,
                    RoundingMode::HalfCeil => !is_negative,
                    RoundingMode::HalfFloor => is_negative,
                    RoundingMode::HalfEven => is_odd,
                    _ => false,
                },
            },
        }
    }
}

/// §13.29 RoundNumberToIncrement ( x, increment, roundingMode ).
pub fn round(x: i128, increment: i128, mode: RoundingMode) -> i128 {
    let size = x.abs();
    let (steps, part) = (size / increment, size % increment);
    let is_up = part != 0 && mode.is_up(x < 0, (part * 2).cmp(&increment), steps % 2 == 1);
    (steps + i128::from(is_up)) * increment * x.signum()
}

/// §13.30 RoundNumberToIncrementAsIfPositive ( x, increment, roundingMode ): the steps below and above are those of the numbers' order.
pub fn round_as_positive(x: i128, increment: i128, mode: RoundingMode) -> i128 {
    let (steps, part) = (x.div_euclid(increment), x.rem_euclid(increment));
    let is_odd = steps.rem_euclid(2) == 1;
    let is_up = part != 0 && mode.is_up(false, (part * 2).cmp(&increment), is_odd);
    (steps + i128::from(is_up)) * increment
}

/// The number nearest to a quotient, of two nearest the even one, as ECMAScript §6.1.6.1 The Number Type has it.
pub fn quotient(of: i128, by: i128) -> f64 {
    let is_negative = (of < 0) != (by < 0);
    let (of, by) = (of.unsigned_abs(), by.unsigned_abs());
    let (mut whole, mut rest) = (of / by, of % by);
    let mut halvings = 0;
    // Two bits behind those of a number, and one that says whether there is more.
    while whole < 1 << 55 && rest != 0 {
        (whole, rest) = (whole * 2, rest * 2);
        if rest >= by {
            (whole, rest) = (whole + 1, rest - by);
        }
        halvings += 1;
    }
    let value = (whole | u128::from(rest != 0)) as f64 * power_of_two(-halvings);
    if is_negative { -value } else { value }
}
