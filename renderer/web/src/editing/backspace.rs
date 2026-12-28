//! How much of a text one step of a deletion takes: UTS #51's sequences are one for Backspace, as Blink's BackspaceStateMachine has them, and
//! of any other only the last character goes, by which a letter can lose its accent.

use renderer_layout::caret_flow::segments;
use unicode::character::is_pictographic;
use unicode::segment::Kind;

const JOINER: u32 = 0x200D;

fn is_selector(c: u32) -> bool {
    matches!(c, 0xFE00..=0xFE0F | 0x180B..=0x180D | 0x180F | 0xE0100..=0xE01EF)
}

fn is_modifier(c: u32) -> bool {
    (0x1F3FB..=0x1F3FF).contains(&c)
}

fn is_flag(c: u32) -> bool {
    (0x1F1E6..=0x1F1FF).contains(&c)
}

fn is_tag(c: u32) -> bool {
    (0xE0020..=0xE007E).contains(&c)
}

/// The characters before a place, the last first, and how many units each has.
struct Before<'a> {
    units: &'a [u16],
    taken: usize,
}

impl Before<'_> {
    /// The character before what is taken and `skip` units more.
    fn last(&self, skip: usize) -> Option<(u32, usize)> {
        let left = self.units.len().checked_sub(self.taken + skip)?;
        let last = *self.units[..left].last()?;
        let pair = left.checked_sub(2).map(|from| &self.units[from..left]);
        let whole = pair.and_then(|pair| char::decode_utf16(pair.iter().copied()).next()?.ok());
        Some(match whole.filter(|c| c.len_utf16() == 2) {
            Some(c) => (c.into(), 2),
            None => (last.into(), 1),
        })
    }

    /// Takes that character if it is such a one, and the variation selector behind it with it.
    fn takes(&mut self, is_one: impl Fn(u32) -> bool) -> bool {
        let selector = self.last(0).filter(|(c, _)| is_selector(*c));
        let skip = selector.map_or(0, |of| of.1);
        match self.last(skip).filter(|(c, _)| is_one(*c)) {
            Some((_, count)) => {
                self.taken += skip + count;
                true
            }
            None => false,
        }
    }

    /// An emoji, whose modifier may be taken already, and what is joined before it.
    fn takes_joined(&mut self) {
        while let Some((JOINER, count)) = self.last(0) {
            let taken = self.taken;
            self.taken += count;
            let has_modifier = self.takes(is_modifier);
            if !self.takes(is_pictographic) && !has_modifier {
                self.taken = taken;
                return;
            }
        }
    }
}

/// How many of the units before a place Backspace takes.
pub fn backspace(units: &[u16]) -> usize {
    let mut before = Before { units, taken: 0 };
    let Some((last, count)) = before.last(0) else {
        return 0;
    };
    before.taken = count;
    match last {
        0x0A => {
            before.taken += usize::from(matches!(before.last(0), Some((0x0D, _))));
        }
        _ if is_flag(last) => {
            let mut flags = 0;
            while matches!(before.last(flags * 2), Some((c, _)) if is_flag(c)) {
                flags += 1;
            }
            before.taken += flags % 2 * 2;
        }
        _ if is_modifier(last) => {
            if before.takes(is_pictographic) {
                before.takes_joined();
            }
        }
        _ if is_pictographic(last) => before.takes_joined(),
        _ if is_selector(last) => match before.last(0) {
            Some((c, count)) if is_pictographic(c) => {
                before.taken += count;
                before.takes_joined();
            }
            Some((c, count)) if !is_selector(c) => before.taken += count,
            _ => {}
        },
        0x20E3 => {
            before.takes(|c| matches!(c, 0x23 | 0x2A | 0x30..=0x39));
        }
        0xE007F => {
            while let Some((c, count)) = before.last(0)
                && is_tag(c)
            {
                before.taken += count;
            }
            before.takes(is_modifier);
            before.takes(is_pictographic);
        }
        _ => {}
    }
    before.taken
}

/// How many of the units behind a place Delete takes: a cluster of UAX #29.
pub fn delete(units: &[u16]) -> usize {
    // No cluster that is looked for among so many begins further on.
    let near = &units[..units.len().min(256)];
    let ends = segments(near, Kind::Grapheme);
    ends.get(1).map_or(0, |end| *end as usize)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sequence_goes_at_once_and_an_accent_alone() {
        let count = |text: &str| backspace(&text.encode_utf16().collect::<Vec<_>>());
        assert_eq!(count("e\u{301}"), 1);
        assert_eq!(count("x\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}"), 8);
        assert_eq!(count("\u{1F1E9}\u{1F1EA}\u{1F1EB}"), 2);
        assert_eq!(count("\u{1F1E9}\u{1F1EA}"), 4);
        assert_eq!(count("a1\u{FE0F}\u{20E3}"), 3);
        assert_eq!(count("a\u{1F44B}\u{1F3FD}"), 4);
        assert_eq!(count("a\u{2764}\u{FE0F}\u{200D}\u{1F525}"), 5);
        assert_eq!(count("a\r\n"), 2);
        assert_eq!(count("ab"), 1);
        assert_eq!(count(""), 0);
    }
}
