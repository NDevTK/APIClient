//! The reads of the system's clipboard that documents ask for and that the person allows: one for a document at a time, and each no sooner than what
//! the last one brought was worth, so that a page that asks without end costs the browser a part of its time and no more.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use crate::solving::Root;

/// How many bytes of the clipboard a document is brought in a second, and how long the shortest read counts.
const RATE: f64 = 16e6;
const LEAST: Duration = Duration::from_millis(5);

#[derive(Default)]
pub struct ClipboardReads {
    /// Each document that wants it, by its page's number for the read, and whether that is under way.
    waits: BTreeMap<Root, (u32, bool)>,
    /// When a document may have the next one.
    rests: BTreeMap<Root, Instant>,
}

impl ClipboardReads {
    /// Whether the document has no other one that waits.
    pub fn wants(&mut self, root: Root, number: u32) -> bool {
        let is_free = !self.waits.contains_key(&root);
        if is_free {
            self.waits.insert(root, (number, false));
        }
        is_free
    }

    /// Those that begin now.
    pub fn begin(&mut self, now: Instant) -> Vec<Root> {
        self.rests.retain(|_, until| *until > now);
        let waits = self.waits.iter_mut();
        let due = waits.filter(|(root, (_, is_on))| !is_on && !self.rests.contains_key(root));
        due.map(|(root, (_, is_on))| {
            *is_on = true;
            *root
        })
        .collect()
    }

    pub fn next(&self) -> Option<Instant> {
        let waits = self.waits.iter().filter(|(_, (_, is_on))| !is_on);
        waits
            .filter_map(|(root, _)| self.rests.get(root).copied())
            .min()
    }

    /// One is there, with so many bytes: the document's number for it, if that waits for it still.
    pub fn is_there(&mut self, root: Root, bytes: usize, now: Instant) -> Option<u32> {
        let (number, _) = self.waits.remove(&root)?;
        let costs = Duration::from_secs_f64(bytes as f64 / RATE).max(LEAST);
        self.rests.insert(root, now + costs);
        Some(number)
    }

    pub fn is_gone(&mut self, root: Root) {
        self.waits.remove(&root);
        self.rests.remove(&root);
    }
}
