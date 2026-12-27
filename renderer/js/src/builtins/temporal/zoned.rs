//! §6 Temporal.ZonedDateTime Objects.

use super::dates::time_of;
use super::instants::duration;
use super::state::{Is, Kind};
use super::take::{
    Asked, Chosen, OF_DATE, OF_OFFSET, OF_TIME, Reads, Take, date_time_of, fields_of, resolved,
};
use super::{
    Answer, Group, class, construct, function, go, method, mode, on, precision, read, rounding,
    settings, show, value_of, whole,
};
use crate::builtins::Native;
use crate::builtins::intl::temporal::to_locale_text;
use crate::machine::{Next, Step};
use crate::store::Name;
use renderer_heap::Value;
use renderer_temporal::calendar::{self, Calendar};
use renderer_temporal::duration::Duration;
use renderer_temporal::iso::{DateTime, valid_instant};
use renderer_temporal::relative::{Origin, add_zoned, instants, round_instant, zoned};
use renderer_temporal::round::{RoundingMode, Unit, round};
use renderer_temporal::text::{self, Precision, Show, offset, offset_rounded};
use renderer_temporal::zone::{Disambiguation, Offset, OffsetOption, TimeZone};
use renderer_temporal::{Result, Wrong, parse};
use std::sync::Arc;

const HERE: Kind = Kind::Zoned;
const LIKE: Take = Take::Like(HERE);

struct Of {
    epoch: i128,
    zone: Arc<TimeZone>,
    calendar: Calendar,
}

impl Of {
    fn local(&self) -> DateTime {
        self.zone.local(self.epoch)
    }

    /// Another instant of the zone and the calendar.
    fn at(&self, epoch: i128) -> Answer {
        Is::Zoned(epoch, self.zone.clone(), self.calendar).into()
    }
}

fn of(this: &Is) -> Of {
    match this {
        Is::Zoned(epoch, zone, calendar) => Of {
            epoch: *epoch,
            zone: zone.clone(),
            calendar: *calendar,
        },
        _ => unreachable!("the receiver has a time zone"),
    }
}

fn given(s: &mut Step<'_, '_>, v: Value) -> Of {
    of(&s.instance(v).expect("it was made one"))
}

fn zone_of(s: &mut Step<'_, '_>, v: Value) -> Arc<TimeZone> {
    let name = Name(v.as_name().expect("the name of a time zone"));
    s.interpreter.zone(name)
}

/// A method without arguments.
fn plain(s: &mut Step<'_, '_>, member: &str, make: impl FnOnce(Of) -> Result<Answer>) -> Next {
    on(s, HERE, member, &[], |_, this, _| make(of(&this)))
}

pub const NATIVES: &[Native] = &[
    class(HERE, "ZonedDateTime", 2, |s| {
        let takes = [Take::Nanoseconds, Take::ZoneName, Take::CalendarName];
        construct(s, HERE, &takes, |s, got| {
            let Some(Is::Instant(epoch)) = s.instance(got[0]) else {
                unreachable!("the nanoseconds are an instant");
            };
            let calendar = Calendar::ALL[whole(got[2]) as usize];
            Ok(Is::Zoned(epoch, zone_of(s, got[1]), calendar))
        })
    }),
    function(HERE, "from", 1, |s| {
        let takes = [Take::From(HERE), Take::Options(Reads::Zoned, None)];
        go(s, None, &takes, |s, got| {
            let chosen = Chosen::of(&read(s, got[1]));
            Ok(resolved(s, HERE, got[0], &chosen)?.into())
        })
    }),
    function(HERE, "compare", 2, |s| {
        go(s, None, &[LIKE, LIKE], |s, got| {
            let [one, two] = [given(s, got[0]).epoch, given(s, got[1]).epoch];
            Ok(Answer::Number(f64::from(one.cmp(&two) as i32)))
        })
    }),
    method(HERE, "with", 1, with),
    method(HERE, "withPlainTime", 0, |s| {
        on(
            s,
            HERE,
            "withPlainTime",
            &[Take::TimeOrNone],
            |s, this, got| {
                let this = of(&this);
                let date = this.local().date;
                let epoch = match time_of(s, got[0]) {
                    None => this.zone.start_of_day(date)?,
                    Some(time) => {
                        let which = Disambiguation::Compatible;
                        this.zone.epoch(date.at(time), which)?
                    }
                };
                Ok(this.at(epoch))
            },
        )
    }),
    method(HERE, "withTimeZone", 1, |s| {
        on(s, HERE, "withTimeZone", &[Take::Zone], |s, this, got| {
            let this = of(&this);
            Ok(Is::Zoned(this.epoch, zone_of(s, got[0]), this.calendar).into())
        })
    }),
    method(HERE, "withCalendar", 1, |s| {
        on(
            s,
            HERE,
            "withCalendar",
            &[Take::Calendar],
            |_, this, got| {
                let this = of(&this);
                let calendar = Calendar::ALL[whole(got[0]) as usize];
                Ok(Is::Zoned(this.epoch, this.zone, calendar).into())
            },
        )
    }),
    method(HERE, "add", 1, |s| add(s, "add", 1)),
    method(HERE, "subtract", 1, |s| add(s, "subtract", -1)),
    method(HERE, "until", 1, |s| difference(s, "until", false)),
    method(HERE, "since", 1, |s| difference(s, "since", true)),
    method(HERE, "round", 1, |s| {
        let takes = [Take::Options(Reads::Round, Some(Asked::SmallestRequired))];
        on(s, HERE, "round", &takes, |s, this, got| {
            let rounding = rounding(s, got[0], true)?;
            let this = of(&this);
            Ok(this.at(rounded(&this, rounding)?))
        })
    }),
    method(HERE, "equals", 1, |s| {
        on(s, HERE, "equals", &[LIKE], |s, this, got| {
            let (one, two) = (of(&this), given(s, got[0]));
            let is_same = one.epoch == two.epoch && one.zone.is(&two.zone);
            Ok(Answer::Truth(is_same && one.calendar == two.calendar))
        })
    }),
    method(HERE, "toString", 0, |s| {
        let takes = [Take::Options(Reads::ZonedText, None)];
        on(s, HERE, "toString", &takes, |s, this, got| {
            let got = read(s, got[0]);
            let (precision, unit, increment) = precision(got[1], got[4])?;
            let this = of(&this);
            let epoch = round_instant(this.epoch, increment, unit, mode(got[3]));
            let shows = [show(got[2]), show(got[5]), show(got[0])];
            Ok(shown(&this, valid_instant(epoch)?, precision, shows))
        })
    }),
    method(HERE, "toLocaleString", 0, |s| to_locale_text(s, HERE)),
    method(HERE, "toJSON", 0, |s| {
        plain(s, "toJSON", |this| {
            Ok(shown(&this, this.epoch, Precision::Auto, [Show::Auto; 3]))
        })
    }),
    method(HERE, "valueOf", 0, |s| value_of(s, HERE)),
    method(HERE, "startOfDay", 0, |s| {
        plain(s, "startOfDay", |this| {
            Ok(this.at(this.zone.start_of_day(this.local().date)?))
        })
    }),
    method(HERE, "getTimeZoneTransition", 1, |s| {
        let takes = [Take::Options(Reads::Direction, Some(Asked::Direction))];
        on(s, HERE, "getTimeZoneTransition", &takes, |s, this, got| {
            let is_next = read(s, got[0])[0] == Value::int(0);
            let this = of(&this);
            Ok(match this.zone.transition(this.epoch, is_next) {
                Some(epoch) => this.at(epoch),
                None => Answer::Value(Value::NULL),
            })
        })
    }),
    method(HERE, "toInstant", 0, |s| {
        plain(s, "toInstant", |this| Ok(Is::Instant(this.epoch).into()))
    }),
    method(HERE, "toPlainDate", 0, |s| {
        plain(s, "toPlainDate", |this| {
            Ok(Is::Date(this.local().date, this.calendar).into())
        })
    }),
    method(HERE, "toPlainTime", 0, |s| {
        plain(s, "toPlainTime", |this| {
            Ok(Is::Time(this.local().time).into())
        })
    }),
    method(HERE, "toPlainDateTime", 0, |s| {
        plain(s, "toPlainDateTime", |this| {
            Ok(Is::DateTime(this.local(), this.calendar).into())
        })
    }),
];

/// §6.5.4 TemporalZonedDateTimeToString, with how much is said of the offset, the zone and the calendar.
fn shown(this: &Of, epoch: i128, precision: Precision, shows: [Show; 3]) -> Answer {
    let [of_offset, of_zone, of_calendar] = shows;
    let offset = match of_offset {
        Show::Never => String::new(),
        _ => offset_rounded(this.zone.offset(epoch)),
    };
    Answer::Text(
        this.zone.local(epoch).text(precision)
            + &offset
            + &text::zone(&this.zone.id, of_zone)
            + &text::calendar(this.calendar.id(), of_calendar),
    )
}

/// §6.3.31 Temporal.ZonedDateTime.prototype.with ( temporalZonedDateTimeLike [ , options ] ).
fn with(s: &mut Step<'_, '_>) -> Next {
    let takes = [
        Take::Partial(OF_DATE | OF_TIME | OF_OFFSET),
        Take::Options(Reads::ZonedWith, None),
    ];
    on(s, HERE, "with", &takes, |s, this, got| {
        let this = of(&this);
        let (more, calendar) = fields_of(s, got[0]);
        let chosen = Chosen::of(&read(s, got[1]));
        let at = this.local();
        let mut own = calendar.fields(at.date, calendar::Kind::Date);
        own.clock = at.time.clock().map(Some);
        own.offset = Some(offset(this.zone.offset(this.epoch)));
        let fields = calendar.merged(own, more);
        let given = fields.offset.as_deref().and_then(parse::offset);
        let (given, _) = given.expect("it was read as one");
        let at = date_time_of(calendar, fields, chosen.overflow)?;
        let offset = Offset::Of(given);
        let epoch = this
            .zone
            .interpreted(at, offset, chosen.disambiguation, chosen.offset)?;
        Ok(this.at(epoch))
    })
}

/// §6.5.10 AddDurationToZonedDateTime ( operation, zonedDateTime, temporalDurationLike, options ).
fn add(s: &mut Step<'_, '_>, member: &str, sign: i32) -> Next {
    let takes = [
        Take::Like(Kind::Duration),
        Take::Options(Reads::Overflow, None),
    ];
    on(s, HERE, member, &takes, |s, this, got| {
        let more = duration(s, got[0], sign).internal();
        let overflow = super::take::overflow(read(s, got[1])[0]);
        let this = of(&this);
        let epoch = add_zoned(this.epoch, &this.zone, this.calendar, more, overflow)?;
        Ok(this.at(epoch))
    })
}

/// §6.5.9 DifferenceTemporalZonedDateTime ( operation, zonedDateTime, other, options ).
fn difference(s: &mut Step<'_, '_>, member: &str, is_since: bool) -> Next {
    const GROUP: Group = Group {
        dates: true,
        times: true,
        last: Unit::Nanosecond,
        smallest: Unit::Nanosecond,
        largest: Unit::Hour,
    };
    let takes = [LIKE, Take::Options(Reads::Difference, None)];
    on(s, HERE, member, &takes, |s, this, got| {
        let (one, two) = (of(&this), given(s, got[0]));
        if one.calendar != two.calendar {
            return Err(Wrong::Range("The calendars are not the same"));
        }
        let settings = settings(got[1], s, &GROUP, is_since)?;
        let made = if !settings.largest.is_date() {
            let of = instants(one.epoch, two.epoch, &settings)?;
            Duration::of_internal(of, settings.largest)?
        } else if !one.zone.is(&two.zone) {
            return Err(Wrong::Range("The time zones are not the same"));
        } else if one.epoch == two.epoch {
            Duration::default()
        } else {
            let origin = Origin::zoned(one.epoch, &one.zone, one.calendar);
            Duration::of_internal(zoned(&origin, two.epoch, &settings)?, Unit::Hour)?
        };
        Ok(Is::Duration(if is_since { made.negated() } else { made }).into())
    })
}

/// §6.3.39 Temporal.ZonedDateTime.prototype.round ( roundTo ).
fn rounded(this: &Of, (unit, increment, mode): (Unit, i64, RoundingMode)) -> Result<i128> {
    if unit == Unit::Nanosecond && increment == 1 {
        return Ok(this.epoch);
    }
    let at = this.local();
    if unit == Unit::Day {
        let from = this.zone.start_of_day(at.date)?;
        let to = this.zone.start_of_day(at.date.plus(1))?;
        // Where the clocks go back over midnight, the end of the day comes behind the start of the next one.
        let gone = (this.epoch - from).min(to - from - 1);
        return valid_instant(from + round(gone, to - from, mode));
    }
    let offset = Offset::Of(this.zone.offset(this.epoch));
    this.zone.interpreted(
        at.rounded(increment, unit, mode),
        offset,
        Disambiguation::Compatible,
        OffsetOption::Prefer,
    )
}
