//! Which text a question was about, where the text sought is a part of it or it is a part of the text sought.

use renderer_base::Text;

/// What stands between the text sought and the string of a question.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Stage {
    /// The text with these before and behind it.
    Around(Text, Text),
    Cut(Cut),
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

    pub(crate) fn length(&self, of: u32) -> u32 {
        let begin = self
            .skip
            .max(self.last.map_or(0, |last| of.saturating_sub(last)));
        let end = self
            .first
            .unwrap_or(u32::MAX)
            .min(of.saturating_sub(self.drop));
        end.saturating_sub(begin)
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
/// A cut that counts from the end knows it only where no earlier one ends at a place counted from the start.
pub(crate) fn reach(stages: &[Stage]) -> Option<u32> {
    let (mut reach, mut cut, mut known) = (None, 0_u32, true);
    for stage in stages {
        let Stage::Cut(stage) = stage else { continue };
        if stage.asks_end() {
            assert!(
                known,
                "a cut counted from an end that is not known: see is_counted"
            );
            let asks = stage.last.unwrap_or(0).max(stage.drop);
            reach = reach.max(Some(cut.saturating_add(asks)));
        }
        cut = cut.saturating_add(stage.skip).saturating_add(stage.drop);
        known &= stage.first.is_none();
    }
    reach
}

/// Whether a search can count these stages: none counts from the end of a text that an earlier one ends by its start.
pub fn is_counted(stages: &[Stage]) -> bool {
    let mut cuts = stages.iter().filter_map(|stage| match stage {
        Stage::Cut(cut) => Some(cut),
        Stage::Around(..) => None,
    });
    cuts.by_ref().find(|cut| cut.first.is_some());
    !cuts.any(Cut::asks_end)
}
