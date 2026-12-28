//! What a renderer was sent and has not read, which stands in the zone's memory. One of ours reads its channel whatever else it does
//! (docs/renderer-design.md §12), so what is kept for it ends somewhere.

use apiclient_messages::ToRenderer;
use std::collections::VecDeque;

/// How many bytes may stand there of what others led to, the person and the page's other renderers, and of all, which has the answers that the
/// renderer asked for itself. Placeholders: no real page was measured.
const OTHERS: usize = 256 << 20;
const ALL: usize = 1 << 30;

#[derive(Default)]
pub struct Unread {
    /// The bytes of each message that the channel has not taken whole, and whether another led to it.
    messages: VecDeque<(usize, bool)>,
    all: usize,
    others: usize,
}

impl Unread {
    /// So many messages are left behind this one, itself among them. Whether that is no more than there may be.
    pub fn has(&mut self, message: &ToRenderer, bytes: usize, left: usize) -> bool {
        let is_others = matches!(
            message,
            ToRenderer::Input { .. }
                | ToRenderer::Posted { .. }
                | ToRenderer::Stores { .. }
                | ToRenderer::Pasted { .. }
        );
        self.adds(bytes, is_others, left)
    }

    fn adds(&mut self, bytes: usize, is_others: bool, left: usize) -> bool {
        self.messages.push_back((bytes, is_others));
        let mut counts = |(bytes, is_others): (usize, bool), is_new: bool| {
            let to = |of: &mut usize| match is_new {
                true => *of += bytes,
                false => *of -= bytes,
            };
            to(&mut self.all);
            if is_others {
                to(&mut self.others);
            }
        };
        counts((bytes, is_others), true);
        while self.messages.len() > left {
            let read = self.messages.pop_front().expect("there are more than none");
            counts(read, false);
        }
        self.others <= OTHERS && self.all <= ALL
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_read_does_not_count() {
        let mut of = Unread::default();
        for _ in 0..10_000 {
            assert!(of.adds(1 << 20, true, 1));
        }
        assert!((2..=256).all(|left| of.adds(1 << 20, true, left)));
        assert!(of.adds(1 << 20, false, 257) && !of.adds(1, true, 258));
        assert!(of.adds(700 << 20, false, 3));
        assert!(!of.adds(400 << 20, false, 4));
        assert!(of.adds(1, true, 0) && (of.all, of.others) == (0, 0));
    }
}
