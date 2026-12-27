//! §11 Time Zones: the zones that a text names, and what instant a local time of one is.

use crate::iso::{DAY, DateTime, MOST_INSTANT, SECOND, Time, valid_instant};
use crate::{Result, range};
use renderer_locale::zone::{self, Zone};

/// An available time zone with its identifier, which is the one that was asked for and not always the zone's own.
#[derive(Clone, Debug)]
pub struct TimeZone {
    pub id: String,
    zone: Zone,
    is_offset: bool,
}

/// The zone that a name stands for in the time zone database's file `backward`, where Intl keeps the name as one of its own.
fn primary(name: &str) -> &str {
    match name {
        "CST6CDT" => "America/Chicago",
        "EST5EDT" => "America/New_York",
        "MST7MDT" => "America/Denver",
        "PST8PDT" => "America/Los_Angeles",
        name => name,
    }
}

/// §13.7 GetTemporalDisambiguationOption: which instant a local time is that comes twice or never.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Disambiguation {
    Compatible,
    Earlier,
    Later,
    Reject,
}

/// §13.9 GetTemporalOffsetOption: what holds where a text's offset is not the zone's.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OffsetOption {
    Prefer,
    Use,
    Ignore,
    Reject,
}

/// §6.5.1 InterpretISODateTimeOffset, offsetBehaviour with matchBehaviour: what is known of the offset.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Offset {
    /// Nothing: the local time of the zone.
    Wall,
    /// That of `Z`.
    Exact,
    /// So many nanoseconds, or as many to the minute.
    Of(i64),
    About(i64),
}

impl TimeZone {
    /// A zone of the table, by any of its names in whatever letters.
    pub fn named(name: &str) -> Option<TimeZone> {
        Some(TimeZone {
            id: zone::identifier(name)?.to_owned(),
            zone: Zone::of(name)?,
            is_offset: false,
        })
    }

    /// §11.1.5 FormatOffsetTimeZoneIdentifier ( offsetMinutes ): the zone that is always as far from UTC.
    pub fn of_minutes(minutes: i32) -> TimeZone {
        let zone = Zone::fixed(minutes);
        TimeZone {
            id: zone.name.clone(),
            zone,
            is_offset: true,
        }
    }

    /// §11.1.15 TimeZoneEquals ( one, two ).
    pub fn is(&self, other: &TimeZone) -> bool {
        self.id == other.id
            || !self.is_offset
                && !other.is_offset
                && primary(&self.zone.name) == primary(&other.zone.name)
    }

    /// §11.1.9 GetOffsetNanosecondsFor ( timeZone, epochNs ).
    pub fn offset(&self, epoch: i128) -> i64 {
        let second = epoch.div_euclid(SECOND.into()) as i64;
        i64::from(self.zone.ahead(second)) * SECOND
    }

    /// §11.1.10 GetISODateTimeFor ( timeZone, epochNs ).
    pub fn local(&self, epoch: i128) -> DateTime {
        DateTime::of_epoch(epoch + i128::from(self.offset(epoch)))
    }

    /// The offsets a day before a local time and a day behind it: nothing changes twice within so short a time.
    fn around(&self, of: DateTime) -> [i64; 2] {
        let day = i128::from(DAY);
        [of.epoch() - day, of.epoch() + day].map(|epoch| self.offset(epoch))
    }

    /// §11.1.13 GetPossibleEpochNanoseconds ( timeZone, isoDateTime ), in their order.
    fn possible(&self, of: DateTime) -> Result<Vec<i128>> {
        let mut all: Vec<i128> = Vec::new();
        for offset in self.around(of) {
            let epoch = of.epoch() - i128::from(offset);
            if self.offset(epoch) == offset && !all.contains(&epoch) {
                all.push(epoch);
            }
        }
        all.sort_unstable();
        all.into_iter().map(valid_instant).collect()
    }

    /// §11.1.11 GetEpochNanosecondsFor ( timeZone, isoDateTime, disambiguation ).
    pub fn epoch(&self, of: DateTime, which: Disambiguation) -> Result<i128> {
        self.chosen(self.possible(of)?, of, which)
    }

    /// §11.1.12 DisambiguatePossibleEpochNanoseconds ( possibleEpochNs, timeZone, isoDateTime, disambiguation ).
    fn chosen(&self, all: Vec<i128>, of: DateTime, which: Disambiguation) -> Result<i128> {
        if let [one] = all[..] {
            return Ok(one);
        }
        if which == Disambiguation::Reject {
            return range("the local time comes twice or never in the time zone");
        }
        let is_later = which == Disambiguation::Later;
        if let (Some(first), Some(last)) = (all.first(), all.last()) {
            return Ok(if is_later { *last } else { *first });
        }
        // One that is skipped is counted with the offset before the change, or with the one behind it.
        let [before, after] = self.around(of);
        let offset = if which == Disambiguation::Earlier {
            after
        } else {
            before
        };
        valid_instant(of.epoch() - i128::from(offset))
    }

    /// §11.1.14 GetStartOfDay ( timeZone, isoDate ).
    pub fn start_of_day(&self, date: crate::iso::Date) -> Result<i128> {
        let midnight = date.at(Time::MIDNIGHT);
        if let Some(first) = self.possible(midnight)?.first() {
            return Ok(*first);
        }
        // The day begins with the change that skips its midnight.
        let before = midnight.epoch() - i128::from(DAY);
        let change = self.transition(before - i128::from(self.offset(before)), true);
        valid_instant(change.expect("a local time is skipped by a change"))
    }

    /// §6.5.1 InterpretISODateTimeOffset, of a time of the day.
    pub fn interpreted(
        &self,
        of: DateTime,
        offset: Offset,
        which: Disambiguation,
        option: OffsetOption,
    ) -> Result<i128> {
        let (given, is_about) = match offset {
            Offset::Wall => return self.epoch(of, which),
            Offset::Exact => return valid_instant(of.epoch()),
            Offset::Of(_) | Offset::About(_) if option == OffsetOption::Ignore => {
                return self.epoch(of, which);
            }
            Offset::Of(given) => (given, false),
            Offset::About(given) => (given, true),
        };
        if option == OffsetOption::Use {
            return valid_instant(of.epoch() - i128::from(given));
        }
        if of.date.days().abs() > 100_000_000 {
            return range("the date is outside of the range of Temporal");
        }
        let all = self.possible(of)?;
        let minute = i128::from(60 * SECOND);
        for candidate in &all {
            let own = of.epoch() - candidate;
            let is_near = || {
                let mode = crate::round::RoundingMode::HalfExpand;
                crate::round::round(own, minute, mode) == given.into()
            };
            if own == given.into() || is_about && is_near() {
                return Ok(*candidate);
            }
        }
        if option == OffsetOption::Reject {
            return range("the offset is none that the time zone has at the time");
        }
        self.chosen(all, of, which)
    }

    /// §11.1.3 GetNamedTimeZoneNextTransition ( timeZoneIdentifier, epochNanoseconds ), or §11.1.4, the one before.
    pub fn transition(&self, from: i128, is_next: bool) -> Option<i128> {
        let second = i128::from(SECOND);
        // One is strictly behind the instant, and one strictly before it.
        let from = match is_next {
            true => from.div_euclid(second),
            false => -(-from).div_euclid(second),
        };
        let change = self.zone.change(from as i64, is_next)?;
        Some(i128::from(change) * second).filter(|at| at.abs() <= MOST_INSTANT)
    }
}
