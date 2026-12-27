//! The threads that draw: the one that is told what to draw, and others that take a part of it. What they are given is cut the same way
//! however many there are, and each piece is a place of its own in the shared memory, so a frame does not depend on who drew what.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};

/// How many there are at most, as Chromium has for its raster.
const MOST: usize = 4;

/// How many a machine with so many processors has: one is the page's.
pub fn count(processors: usize) -> usize {
    processors.saturating_sub(1).clamp(1, MOST)
}

/// Pieces of one work, which are taken in their order.
struct Job {
    does: Box<dyn Fn(usize) + Send + Sync>,
    count: usize,
    next: AtomicUsize,
    /// The pieces that are not done, of which the last is told.
    left: AtomicUsize,
    done: Sender<()>,
}

impl Job {
    fn work(&self) {
        loop {
            // What a piece needs was written before the job was sent, and its end is told over a channel.
            let piece = self.next.fetch_add(1, Ordering::Relaxed);
            if piece >= self.count {
                return;
            }
            (self.does)(piece);
            // Whoever waits is woken once.
            if self.left.fetch_sub(1, Ordering::AcqRel) == 1 {
                let _ = self.done.send(());
            }
        }
    }
}

pub struct Hands(Vec<Sender<Arc<Job>>>);

impl Hands {
    /// With so many threads beside the one that asks, each of which runs one of the functions.
    pub fn new(others: usize) -> (Hands, Vec<impl FnOnce() + Send + 'static>) {
        let run = |from: Receiver<Arc<Job>>| move || from.iter().for_each(|job| job.work());
        let (hands, threads) = (0..others)
            .map(|_| channel())
            .unzip::<_, _, Vec<_>, Vec<_>>();
        (Hands(hands), threads.into_iter().map(run).collect())
    }

    pub fn count(&self) -> usize {
        self.0.len() + 1
    }

    /// Has all pieces of a work done.
    pub fn all(&self, count: usize, does: impl Fn(usize) + Send + Sync + 'static) {
        let (done, is_done) = channel();
        let job = Arc::new(Job {
            does: Box::new(does),
            count,
            next: AtomicUsize::new(0),
            left: AtomicUsize::new(count),
            done,
        });
        for hand in self.0.iter().take(count.saturating_sub(1)) {
            hand.send(job.clone())
                .expect("a thread that draws ends last");
        }
        job.work();
        if count > 0 {
            is_done.recv().expect("the job is held here");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[test]
    fn each_piece_is_done_once() {
        assert_eq!([1, 2, 4, 64].map(count), [1, 1, 3, 4]);
        for others in [0, 1, 3] {
            let (hands, threads) = Hands::new(others);
            threads
                .into_iter()
                .for_each(|run| drop(std::thread::spawn(run)));
            for count in [0, 1, 2, 50] {
                let seen = Arc::new(Mutex::new(vec![0; count]));
                let own = seen.clone();
                hands.all(count, move |piece| own.lock().unwrap()[piece] += 1);
                assert_eq!(*seen.lock().unwrap(), vec![1; count]);
            }
        }
    }
}
