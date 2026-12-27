//! §4 Temporal.PlainTime Objects.

use super::instants::duration;
use super::state::{Is, Kind};
use super::take::{Asked, Chosen, OF_TIME, Reads, Take, fields_of, overflow, resolved};
use super::{
    Answer, Group, class, construct, function, go, method, mode, on, precision, read, rounding,
    settings, value_of, whole,
};
use crate::builtins::Native;
use crate::builtins::intl::temporal::to_locale_text;
use crate::machine::{Next, Step};
use renderer_heap::Value;
use renderer_temporal::Overflow;
use renderer_temporal::duration::{Days, Duration, Internal, round_time};
use renderer_temporal::iso::Time;
use renderer_temporal::round::Unit;
use renderer_temporal::text::Precision;

const HERE: Kind = Kind::Time;
const LIKE: Take = Take::Like(HERE);
const OVERFLOW: Take = Take::Options(Reads::Overflow, None);

pub const NATIVES: &[Native] = &[
    class(HERE, "PlainTime", 0, |s| {
        construct(s, HERE, &[Take::Whole(Some(0)); 6], |_, got| {
            let clock = std::array::from_fn(|i| whole(got[i]));
            Ok(Is::Time(Time::regulated(clock, Overflow::Reject)?))
        })
    }),
    function(HERE, "from", 1, |s| {
        go(s, None, &[Take::From(HERE), OVERFLOW], |s, got| {
            let chosen = Chosen {
                overflow: overflow(read(s, got[1])[0]),
                ..Chosen::default()
            };
            Ok(resolved(s, HERE, got[0], &chosen)?.into())
        })
    }),
    function(HERE, "compare", 2, |s| {
        go(s, None, &[LIKE, LIKE], |s, got| {
            let [one, two] = [given(s, got[0]), given(s, got[1])];
            Ok(Answer::Number(f64::from(one.cmp(&two) as i32)))
        })
    }),
    method(HERE, "add", 1, |s| add(s, "add", 1)),
    method(HERE, "subtract", 1, |s| add(s, "subtract", -1)),
    method(HERE, "with", 1, |s| {
        on(
            s,
            HERE,
            "with",
            &[Take::Partial(OF_TIME), OVERFLOW],
            |s, this, got| {
                let (more, _) = fields_of(s, got[0]);
                let mut clock = of(&this).clock();
                for (own, more) in clock.iter_mut().zip(more.clock) {
                    *own = more.unwrap_or(*own);
                }
                Ok(Is::Time(Time::regulated(clock, overflow(read(s, got[1])[0]))?).into())
            },
        )
    }),
    method(HERE, "until", 1, |s| difference(s, "until", false)),
    method(HERE, "since", 1, |s| difference(s, "since", true)),
    method(HERE, "round", 1, |s| {
        let takes = [Take::Options(Reads::Round, Some(Asked::SmallestRequired))];
        on(s, HERE, "round", &takes, |s, this, got| {
            let (unit, increment, mode) = rounding(s, got[0], false)?;
            Ok(Is::Time(of(&this).rounded(increment, unit, mode).1).into())
        })
    }),
    method(HERE, "equals", 1, |s| {
        on(s, HERE, "equals", &[LIKE], |s, this, got| {
            Ok(Answer::Truth(of(&this) == given(s, got[0])))
        })
    }),
    method(HERE, "toString", 0, |s| {
        let takes = [Take::Options(Reads::Time, None)];
        on(s, HERE, "toString", &takes, |s, this, got| {
            let got = read(s, got[0]);
            let (precision, unit, increment) = precision(got[0], got[2])?;
            let (_, time) = of(&this).rounded(increment, unit, mode(got[1]));
            Ok(Answer::Text(time.text(precision)))
        })
    }),
    method(HERE, "toLocaleString", 0, |s| to_locale_text(s, HERE)),
    method(HERE, "toJSON", 0, |s| {
        on(s, HERE, "toJSON", &[], |_, this, _| {
            Ok(Answer::Text(of(&this).text(Precision::Auto)))
        })
    }),
    method(HERE, "valueOf", 0, |s| value_of(s, HERE)),
];

fn of(this: &Is) -> Time {
    match this {
        Is::Time(time) => *time,
        _ => unreachable!("the receiver is a time"),
    }
}

fn given(s: &mut Step<'_, '_>, v: Value) -> Time {
    of(&s.instance(v).expect("it was made one"))
}

/// §4.5.18 AddDurationToTime ( operation, temporalTime, temporalDurationLike ).
fn add(s: &mut Step<'_, '_>, member: &str, sign: i32) -> Next {
    on(
        s,
        HERE,
        member,
        &[Take::Like(Kind::Duration)],
        |s, this, got| {
            let more = duration(s, got[0], sign);
            Ok(Is::Time(of(&this).plus(more.time()).1).into())
        },
    )
}

/// §4.5.17 DifferenceTemporalPlainTime ( operation, temporalTime, other, options ).
fn difference(s: &mut Step<'_, '_>, member: &str, is_since: bool) -> Next {
    const GROUP: Group = Group {
        dates: false,
        times: true,
        last: Unit::Nanosecond,
        smallest: Unit::Nanosecond,
        largest: Unit::Hour,
    };
    let takes = [LIKE, Take::Options(Reads::Difference, None)];
    on(s, HERE, member, &takes, |s, this, got| {
        let settings = settings(got[1], s, &GROUP, is_since)?;
        let time = i128::from(given(s, got[0]).0 - of(&this).0);
        let time = round_time(time, settings.increment, settings.smallest, settings.mode)?;
        let date = Days::default();
        let of = Duration::of_internal(Internal { date, time }, settings.largest)?;
        Ok(Is::Duration(if is_since { of.negated() } else { of }).into())
    })
}
