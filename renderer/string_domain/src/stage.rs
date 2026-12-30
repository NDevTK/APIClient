//! Which text a question was about, where the text sought is a part of it or it is a part of the text sought.

use crate::capture::Capture;
use renderer_base::Text;

/// What stands between the text sought and the string of a question.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Stage {
    /// The text with these before and behind it.
    Around(Text, Text),
    Cut(Cut),
    Split(Split),
    /// What a group of a match holds that is looked for from the text's beginning on. A text without the match, or where the group takes no part, has no
    /// answer to anything.
    Capture(Capture),
    /// The text that this one spells with escapes: `renderer_base::decode`. A text that spells none has no answer to anything.
    Decode {
        plus: bool,
    },
    /// The text in capitals, or in small letters. Of letters past ASCII a search proves nothing.
    Case {
        upper: bool,
    },
}

/// The unit in the case, where it is an ASCII letter.
pub(crate) fn in_case(unit: u16, upper: bool) -> u16 {
    match u8::try_from(unit) {
        Ok(unit) if upper => unit.to_ascii_uppercase().into(),
        Ok(unit) => unit.to_ascii_lowercase().into(),
        Err(_) => unit,
    }
}

/// The units of a text between two places counted by the units in it that are this one. The places are numbered: 0 is the start,
/// 2n - 1 stands before the n-th such unit and 2n behind it. A text with fewer such units ends before the place.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Split {
    pub unit: u16,
    pub from: u32,
    /// `None` for the text's end.
    pub to: Option<u32>,
}

impl Split {
    /// Whether a unit is inside that has `count` of the units before it.
    pub(crate) fn has(&self, count: u32, unit: u16) -> bool {
        let place = 2 * u64::from(count) + u64::from(unit == self.unit);
        place >= self.from.into() && self.to.is_none_or(|to| place < to.into())
    }

    /// From this count on, one more changes nothing.
    pub(crate) fn most(&self) -> u32 {
        self.from.max(self.to.unwrap_or(0)).div_ceil(2)
    }
}

/// The units of a text that lie inside each of these places. Every text has such a part, if an empty one.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Cut {
    /// Not the first units, so many.
    pub skip: u32,
    /// Only the last units, so many.
    pub last: Option<u32>,
    /// Only the first units, so many.
    pub first: Option<u32>,
    /// Not the last units, so many.
    pub drop: u32,
}

impl Cut {
    /// Whether it counts from the text's end.
    fn asks_end(&self) -> bool {
        self.last.is_some() || self.drop > 0
    }

    /// How long the part of a text is that is so long; `None` for longer than any stage asks.
    pub(crate) fn length(&self, of: Option<u32>) -> Option<u32> {
        let Some(of) = of else {
            // It ends where it is counted from the start, and nothing of that is among the last units.
            let first = self.first?;
            return Some(self.last.map_or(first.saturating_sub(self.skip), |_| 0));
        };
        let begin = self
            .skip
            .max(self.last.map_or(0, |last| of.saturating_sub(last)));
        let end = self
            .first
            .unwrap_or(u32::MAX)
            .min(of.saturating_sub(self.drop));
        Some(end.saturating_sub(begin))
    }

    /// How many units are left of the part, from one on that is inside and has `count` before it, itself included.
    pub(crate) fn left(&self, count: u32, left: Option<u32>) -> Option<u32> {
        let by_end = left.map(|left| left - self.drop);
        let by_start = self.first.map(|first| first - count);
        match (by_end, by_start) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (left, None) | (None, left) => left,
        }
    }

    /// Whether a unit is inside that has `count` before it and with which `left` are left; `None` for more than any place asks.
    pub(crate) fn has(&self, count: u32, left: Option<u32>) -> bool {
        count >= self.skip
            && self.first.is_none_or(|first| count < first)
            && self
                .last
                .is_none_or(|last| left.is_some_and(|left| left <= last))
            && left.is_none_or(|left| left > self.drop)
    }

    /// From this count on, one more changes nothing.
    pub(crate) fn most(&self) -> u32 {
        self.skip.max(self.first.unwrap_or(0))
    }
}

/// How many units have to be left at least, for every stage to take them for more than it asks. `None` where no stage counts
/// from an end.
///
/// So many are more than each count from an end that a cut asks, and more than the units up to the end that an earlier cut has
/// at a place counted from the start: that place is then the end, whatever else the text holds.
pub(crate) fn reach(stages: &[Stage]) -> Option<u32> {
    let cuts = stages.iter().filter_map(|stage| match stage {
        Stage::Cut(cut) => Some(cut),
        Stage::Around(..)
        | Stage::Split(_)
        | Stage::Capture(_)
        | Stage::Decode { .. }
        | Stage::Case { .. } => None,
    });
    let cuts: Vec<&Cut> = cuts.collect();
    let last = cuts.iter().rposition(|cut| cut.asks_end())?;
    let (mut reach, mut before) = (0, 0_u32);
    for cut in &cuts[..=last] {
        let asks = cut.last.unwrap_or(0).max(cut.drop);
        let asks = asks.saturating_add(cut.first.unwrap_or(0));
        reach = reach.max(before.saturating_add(asks));
        before = before.saturating_add(cut.skip).saturating_add(cut.drop);
    }
    Some(reach)
}

/// Whether a search can count these stages. None counts from the end of a text that a split or a match ends or that was decoded, or counts
/// so in units that were put before what a split left: how long that is, no count says.
pub fn is_counted(stages: &[Stage]) -> bool {
    let mut left = false;
    let mut unknown = false;
    for stage in stages {
        match stage {
            Stage::Split(split) => (left, unknown) = (true, unknown || split.to.is_some()),
            Stage::Capture(_) => (left, unknown) = (true, true),
            Stage::Decode { .. } => unknown = true,
            Stage::Around(before, _) => unknown |= left && !before.is_empty(),
            Stage::Cut(cut) if unknown && cut.asks_end() => return false,
            Stage::Cut(_) | Stage::Case { .. } => {}
        }
    }
    true
}
