//! What a renderer was sent and has not read, which stands in the zone's memory. One of ours reads its channel whatever else it does
//! (docs/renderer-design.md §12), so one that reads nothing for long is ended. How much others have the zone say to it is no fault of its own.

use apiclient_messages::ToRenderer;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// How long nothing may go out to one that has more to read than a pipe holds.
const PATIENCE: Duration = Duration::from_secs(30);
const HELD: usize = 1 << 20;

/// How many bytes may stand there of the answers that it asked for itself. A placeholder: no real page was measured.
const OWN: usize = 1 << 30;

pub struct Unread {
    /// The bytes of each message that the channel has not taken whole, and whether it is of an answer.
    messages: VecDeque<(usize, bool)>,
    all: usize,
    own: usize,
    /// When it read last, or began to have something to read.
    since: Instant,
}

impl Default for Unread {
    fn default() -> Unread {
        Unread {
            messages: VecDeque::new(),
            all: 0,
            own: 0,
            since: Instant::now(),
        }
    }
}

impl Unread {
    /// It was sent this, which has so many bytes.
    pub fn adds(&mut self, message: &ToRenderer, bytes: usize, now: Instant) {
        let is_others = matches!(
            message,
            ToRenderer::Input { .. }
                | ToRenderer::Posted { .. }
                | ToRenderer::Stores { .. }
                | ToRenderer::Pasted { .. }
        );
        self.has((bytes, !is_others), now);
    }

    fn has(&mut self, (bytes, is_own): (usize, bool), now: Instant) {
        if self.messages.is_empty() {
            self.since = now;
        }
        self.messages.push_back((bytes, is_own));
        self.all += bytes;
        self.own += if is_own { bytes } else { 0 };
    }

    /// So many messages are left. Whether it reads, as far as it is known.
    pub fn is_read(&mut self, left: usize, now: Instant) -> bool {
        while self.messages.len() > left {
            let (bytes, is_own) = self.messages.pop_front().expect("there are more than none");
            self.all -= bytes;
            self.own -= if is_own { bytes } else { 0 };
            self.since = now;
        }
        let is_still = self.all > HELD && now.saturating_duration_since(self.since) > PATIENCE;
        !is_still && self.own <= OWN
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_that_reads_may_be_told_any_number_of_things() {
        let (mut of, start) = (Unread::default(), Instant::now());
        // Ten gigabytes of others' words stand there, and it reads one message in twenty seconds.
        for _ in 0..10_000 {
            of.has((1 << 20, false), start);
        }
        for at in 1..100 {
            let now = start + Duration::from_secs(20) * at;
            assert!(of.is_read(10_000 - at as usize, now), "message {at}");
        }
        let last = start + Duration::from_secs(20) * 99;
        assert!(of.is_read(9901, last + PATIENCE));
        assert!(!of.is_read(9901, last + PATIENCE + Duration::from_secs(1)));
    }

    #[test]
    fn one_that_has_read_all_begins_anew() {
        let (mut of, start) = (Unread::default(), Instant::now());
        of.has((2 << 20, false), start);
        assert!(of.is_read(0, start));
        let later = start + Duration::from_secs(500);
        of.has((2 << 20, false), later);
        assert!(of.is_read(1, later) && !of.is_read(1, later + PATIENCE * 2));
    }

    #[test]
    fn its_own_answers_have_an_end() {
        let (mut of, now) = (Unread::default(), Instant::now());
        of.has((OWN, true), now);
        assert!(of.is_read(1, now));
        of.has((1, true), now);
        assert!(!of.is_read(2, now) && of.is_read(1, now));
    }
}
