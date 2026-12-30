//! What a renderer was sent and has not read, which stands in the zone's memory. One of ours reads its channel by a thread that does nothing else
//! (renderer_process/src/lib.rs, `listen`), so a page that computes for minutes reads all the same, and one that reads nothing for long is stopped
//! or lies. It is ended, or the person is asked: host/src/solving/silent.rs. How much others have the zone say to it is no fault of its own.

use apiclient_messages::ToRenderer;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// How long nothing may go out to one that has more to read than a pipe holds.
const PATIENCE: Duration = Duration::from_secs(30);
const HELD: usize = 1 << 20;
/// The most of it that counts from one look to the next: a machine that slept between them, whose clock may go on, or a host that was stopped
/// itself, did not see that nothing went out.
const LOOK: Duration = Duration::from_secs(1);

/// How many bytes may stand there of the answers that it asked for itself, and of all while it reads nothing. A placeholder: no real page was
/// measured.
const MOST: usize = 1 << 30;

/// How a renderer reads.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Reads {
    Well,
    /// Nothing for long, though there is much.
    Nothing,
    /// There is no room for more that it does not read.
    TooLittle,
}

pub struct Unread {
    /// The bytes of each message that the channel has not taken whole, and whether it is of an answer.
    messages: VecDeque<(usize, bool)>,
    all: usize,
    own: usize,
    /// For how long it was seen to read nothing, and when that was looked at last.
    still: Duration,
    looked: Instant,
}

impl Default for Unread {
    fn default() -> Unread {
        Unread {
            messages: VecDeque::new(),
            all: 0,
            own: 0,
            still: Duration::ZERO,
            looked: Instant::now(),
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
                | ToRenderer::Proposed { .. }
                | ToRenderer::Goes { .. }
                | ToRenderer::Stores { .. }
                | ToRenderer::Pasted { .. }
        );
        self.has((bytes, !is_others), now);
    }

    fn has(&mut self, (bytes, is_own): (usize, bool), now: Instant) {
        if self.messages.is_empty() {
            (self.still, self.looked) = (Duration::ZERO, now);
        }
        self.messages.push_back((bytes, is_own));
        self.all += bytes;
        self.own += if is_own { bytes } else { 0 };
    }

    /// So many messages are left.
    pub fn reads(&mut self, left: usize, now: Instant) -> Reads {
        let passed = now.saturating_duration_since(self.looked).min(LOOK);
        (self.still, self.looked) = (self.still + passed, now);
        while self.messages.len() > left {
            let (bytes, is_own) = self.messages.pop_front().expect("there are more than none");
            self.all -= bytes;
            self.own -= if is_own { bytes } else { 0 };
            self.still = Duration::ZERO;
        }
        let is_still = self.all > HELD && self.still > PATIENCE;
        match (is_still, self.own > MOST || is_still && self.all > MOST) {
            (_, true) => Reads::TooLittle,
            (true, false) => Reads::Nothing,
            (false, false) => Reads::Well,
        }
    }

    /// The person waits for it: what went by does not count.
    pub fn waits(&mut self) {
        self.still = Duration::ZERO;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECOND: Duration = Duration::from_secs(1);

    fn is_well(of: &mut Unread, left: usize, now: Instant) -> bool {
        of.reads(left, now) == Reads::Well
    }

    #[test]
    fn one_that_reads_may_be_told_any_number_of_things() {
        let (mut of, mut now) = (Unread::default(), Instant::now());
        // Ten gigabytes of others' words stand there, and it reads one message in twenty seconds.
        for _ in 0..10_000 {
            of.has((1 << 20, false), now);
        }
        let mut left = 10_000;
        for at in 1..2000 {
            now += SECOND;
            left -= usize::from(at % 20 == 0);
            assert!(is_well(&mut of, left, now), "second {at}");
        }
        let reads = (0..40).map(|at| is_well(&mut of, left, now + SECOND * at));
        assert_eq!(reads.filter(|reads| *reads).count(), 12);
    }

    #[test]
    fn a_night_is_no_time_in_which_nothing_was_read() {
        let (mut of, now) = (Unread::default(), Instant::now());
        of.has((2 << 20, false), now);
        let morning = now + SECOND * 30_000;
        assert!(is_well(&mut of, 1, now + SECOND) && is_well(&mut of, 1, morning));
        // One that has read all begins anew.
        assert!((0..29).all(|at| is_well(&mut of, 1, morning + SECOND * at)));
        assert!(is_well(&mut of, 0, morning + SECOND * 30));
        of.has((2 << 20, false), morning + SECOND * 90);
        assert!((90..121).all(|at| is_well(&mut of, 1, morning + SECOND * at)));
        let late = morning + SECOND * 121;
        assert_eq!(of.reads(1, late), Reads::Nothing);
        of.waits();
        assert!((0..31).all(|at| is_well(&mut of, 1, late + SECOND * at)));
        // There is no room for more meanwhile, whoever waits.
        of.has((MOST, false), late + SECOND * 31);
        assert_eq!(of.reads(2, late + SECOND * 31), Reads::TooLittle);
    }

    #[test]
    fn its_own_answers_have_an_end() {
        let (mut of, now) = (Unread::default(), Instant::now());
        of.has((MOST, true), now);
        assert!(is_well(&mut of, 1, now));
        of.has((1, true), now);
        assert!(!is_well(&mut of, 2, now) && is_well(&mut of, 1, now));
    }
}
