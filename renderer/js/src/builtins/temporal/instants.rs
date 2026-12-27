//! §8 Temporal.Instant Objects.

use super::state::{Is, Kind};
use super::take::{Reads, Take};
use super::{
    Answer, Group, class, construct, divides, function, go, method, mode, on, precision, read,
    settings, validated, value_of, whole,
};
use super::{UnitOption, unit};
use crate::builtins::Native;
use crate::builtins::intl::temporal::to_locale_text;
use crate::machine::{Next, Step};
use crate::store::Name;
use renderer_heap::Value;
use renderer_temporal::duration::Duration;
use renderer_temporal::iso::valid_instant;
use renderer_temporal::relative::{instants, round_instant};
use renderer_temporal::round::Unit;
use renderer_temporal::text::{Precision, offset_rounded};
use renderer_temporal::zone::TimeZone;
use renderer_temporal::{Result, Wrong};

const HERE: Kind = Kind::Instant;
const LIKE: Take = Take::Like(HERE);

pub const NATIVES: &[Native] = &[
    class(HERE, "Instant", 1, |s| {
        construct(s, HERE, &[Take::Nanoseconds], |s, got| {
            Ok(instant(s, got[0]))
        })
    }),
    function(HERE, "from", 1, |s| {
        go(s, None, &[LIKE], |_, got| Ok(Answer::Value(got[0])))
    }),
    function(HERE, "fromEpochMilliseconds", 1, |s| {
        go(s, None, &[Take::Milliseconds], |_, got| {
            Ok(Answer::Value(got[0]))
        })
    }),
    function(HERE, "fromEpochNanoseconds", 1, |s| {
        go(s, None, &[Take::Nanoseconds], |_, got| {
            Ok(Answer::Value(got[0]))
        })
    }),
    function(HERE, "compare", 2, |s| {
        go(s, None, &[LIKE, LIKE], |s, got| {
            let [one, two] = [epoch(s, got[0]), epoch(s, got[1])];
            Ok(Answer::Number(f64::from(one.cmp(&two) as i32)))
        })
    }),
    method(HERE, "add", 1, |s| add(s, "add", 1)),
    method(HERE, "subtract", 1, |s| add(s, "subtract", -1)),
    method(HERE, "until", 1, |s| difference(s, "until", false)),
    method(HERE, "since", 1, |s| difference(s, "since", true)),
    method(HERE, "round", 1, round),
    method(HERE, "equals", 1, |s| {
        on(s, HERE, "equals", &[LIKE], |s, this, got| {
            Ok(Answer::Truth(of(&this) == epoch(s, got[0])))
        })
    }),
    method(HERE, "toString", 0, |s| {
        let takes = [Take::Options(Reads::Instant, None)];
        on(s, HERE, "toString", &takes, |s, this, got| {
            let got = read(s, got[0]);
            let (precision, unit, increment) = precision(got[0], got[2])?;
            let rounded = round_instant(of(&this), increment, unit, mode(got[1]));
            let zone = got[3].as_name().map(|name| s.interpreter.zone(Name(name)));
            shown(valid_instant(rounded)?, zone.as_deref(), precision)
        })
    }),
    method(HERE, "toLocaleString", 0, |s| to_locale_text(s, HERE)),
    method(HERE, "toJSON", 0, |s| {
        on(s, HERE, "toJSON", &[], |_, this, _| {
            shown(of(&this), None, Precision::Auto)
        })
    }),
    method(HERE, "valueOf", 0, |s| value_of(s, HERE)),
    method(HERE, "toZonedDateTimeISO", 1, |s| {
        on(
            s,
            HERE,
            "toZonedDateTimeISO",
            &[Take::Zone],
            |s, this, got| {
                let zone = Name(got[0].as_name().expect("the name of a time zone"));
                let zone = s.interpreter.zone(zone);
                let calendar = renderer_temporal::calendar::Calendar::Iso;
                Ok(Is::Zoned(of(&this), zone, calendar).into())
            },
        )
    }),
];

fn of(this: &Is) -> i128 {
    match this {
        Is::Instant(epoch) => *epoch,
        _ => unreachable!("the receiver is an instant"),
    }
}

fn instant(s: &mut Step<'_, '_>, v: Value) -> Is {
    s.instance(v).expect("it was made one")
}

fn epoch(s: &mut Step<'_, '_>, v: Value) -> i128 {
    of(&instant(s, v))
}

/// §8.5.8 TemporalInstantToString ( instant, timeZone, precision ).
fn shown(epoch: i128, zone: Option<&TimeZone>, precision: Precision) -> Result<Answer> {
    let (offset, behind) = match zone {
        None => (0, "Z".to_owned()),
        Some(zone) => (zone.offset(epoch), offset_rounded(zone.offset(epoch))),
    };
    let at = renderer_temporal::iso::DateTime::of_epoch(epoch + i128::from(offset));
    Ok(Answer::Text(at.text(precision) + &behind))
}

/// The duration that an argument was made.
pub fn duration(s: &mut Step<'_, '_>, v: Value, sign: i32) -> Duration {
    match s.instance(v) {
        Some(Is::Duration(of)) if sign < 0 => of.negated(),
        Some(Is::Duration(of)) => of,
        _ => unreachable!("it was made one"),
    }
}

/// §8.5.10 AddDurationToInstant ( operation, instant, temporalDurationLike ).
fn add(s: &mut Step<'_, '_>, member: &str, sign: i32) -> Next {
    on(
        s,
        HERE,
        member,
        &[Take::Like(Kind::Duration)],
        |s, this, got| {
            let more = duration(s, got[0], sign);
            if more.largest().is_date() {
                return Err(Wrong::Range("An instant has no days to add to"));
            }
            Ok(Is::Instant(valid_instant(of(&this) + more.time())?).into())
        },
    )
}

/// §8.5.9 DifferenceTemporalInstant ( operation, instant, other, options ).
fn difference(s: &mut Step<'_, '_>, member: &str, is_since: bool) -> Next {
    const GROUP: Group = Group {
        dates: false,
        times: true,
        last: Unit::Nanosecond,
        smallest: Unit::Nanosecond,
        largest: Unit::Second,
    };
    let takes = [LIKE, Take::Options(Reads::Difference, None)];
    on(s, HERE, member, &takes, |s, this, got| {
        let settings = settings(got[1], s, &GROUP, is_since)?;
        let of = instants(of(&this), epoch(s, got[0]), &settings)?;
        let of = Duration::of_internal(of, settings.largest)?;
        Ok(Is::Duration(if is_since { of.negated() } else { of }).into())
    })
}

/// §8.3.9 Temporal.Instant.prototype.round ( roundTo ).
fn round(s: &mut Step<'_, '_>) -> Next {
    let takes = [Take::Options(
        Reads::Round,
        Some(super::take::Asked::SmallestRequired),
    )];
    on(s, HERE, "round", &takes, |s, this, got| {
        let got = read(s, got[0]);
        let increment = whole(got[0]);
        let unit = match unit(got[2]) {
            UnitOption::Auto => validated(UnitOption::Auto, (false, true))?,
            of => validated(of, (false, true))?,
        };
        let unit = unit.expect("it has to be given");
        divides(
            increment,
            Unit::Day.nanoseconds() / unit.nanoseconds(),
            true,
        )?;
        let epoch = round_instant(of(&this), increment, unit, mode(got[1]));
        Ok(Is::Instant(valid_instant(epoch)?).into())
    })
}
