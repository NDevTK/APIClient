//! §2 The Temporal.Now Object.

use super::state::Is;
use super::take::Take;
use super::{Answer, CELLS, go};
use crate::builtins::{Native, steps};
use crate::machine::{Next, Step};
use crate::realm::Intrinsic::TemporalNow;
use crate::store::Name;
use renderer_heap::Value;
use renderer_temporal::calendar::Calendar;
use renderer_temporal::iso::MOST_INSTANT;
use renderer_temporal::zone::TimeZone;
use std::sync::Arc;

pub const NATIVES: &[Native] = &[
    steps(TemporalNow, "timeZoneId", 0, CELLS, |s| {
        go(s, None, &[], |s, _| {
            let own = s.interpreter.person.zone.name.clone();
            Ok(Answer::Text(own))
        })
    }),
    steps(TemporalNow, "instant", 0, CELLS, |s| {
        go(s, None, &[], |s, _| Ok(Is::Instant(epoch(s)).into()))
    }),
    steps(TemporalNow, "plainDateTimeISO", 0, CELLS, |s| {
        here(s, |epoch, zone| {
            Is::DateTime(zone.local(epoch), Calendar::Iso)
        })
    }),
    steps(TemporalNow, "zonedDateTimeISO", 0, CELLS, |s| {
        here(s, |epoch, zone| Is::Zoned(epoch, zone, Calendar::Iso))
    }),
    steps(TemporalNow, "plainDateISO", 0, CELLS, |s| {
        here(s, |epoch, zone| {
            Is::Date(zone.local(epoch).date, Calendar::Iso)
        })
    }),
    steps(TemporalNow, "plainTimeISO", 0, CELLS, |s| {
        here(s, |epoch, zone| Is::Time(zone.local(epoch).time))
    }),
];

/// §2.3.3 SystemUTCEpochNanoseconds ( ), of the path's clock.
fn epoch(s: &mut Step<'_, '_>) -> i128 {
    let milliseconds = s.interpreter.clock(s.mem);
    // Chrome's clock has microseconds.
    let of = i128::from((milliseconds * 1000.0) as i64) * 1000;
    of.clamp(-MOST_INSTANT, MOST_INSTANT)
}

/// §2.3.4 SystemDateTime ( temporalTimeZoneLike ), and what is taken of it.
fn here(s: &mut Step<'_, '_>, make: fn(i128, Arc<TimeZone>) -> Is) -> Next {
    go(s, None, &[Take::ZoneOrOwn], |s, got| {
        let zone = Name(got[0].as_name().expect("the name of a time zone"));
        let zone = s.interpreter.zone(zone);
        Ok(make(epoch(s), zone).into())
    })
}

/// §14.9.1 Date.prototype.toTemporalInstant ( ) of a time value.
pub fn of_date(s: &mut Step<'_, '_>, milliseconds: f64) -> Value {
    let epoch = milliseconds as i128 * 1_000_000;
    Is::Instant(epoch).object(s.interpreter, s.mem)
}
