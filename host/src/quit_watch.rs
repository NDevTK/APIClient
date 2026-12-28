//! The window's watch over the zone's thread from the moment the person asks to close the browser. The thread closes the window
//! once it hears of it; where it is held the window goes without it, as Chrome's does over a page that does not answer
//! (render_frame_host_impl.cc's kUnloadTimeout), and what is still to be saved goes on behind it.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use std::time::{Duration, Instant};

/// How long the thread may be held before the window goes.
const HELD: Duration = Duration::from_millis(500);
/// How often it is looked at.
const LOOK: Duration = Duration::from_millis(50);

/// Counted by the zone's thread as it goes to rest and as it goes to work: odd while it rests, waiting for whatever comes next.
#[derive(Default)]
pub struct Rests(AtomicU64);

impl Rests {
    /// `wait`, the zone's thread's own for whatever comes next.
    pub fn resting<T>(&self, wait: impl FnOnce() -> T) -> T {
        self.0.fetch_add(1, SeqCst);
        let came = wait();
        self.0.fetch_add(1, SeqCst);
        came
    }
}

/// That of one window.
pub struct QuitWatch {
    rests: Arc<Rests>,
    /// The window is closed, or is being closed.
    gone: AtomicBool,
    watched: AtomicBool,
    close: Box<dyn Fn() + Send + Sync>,
}

impl QuitWatch {
    pub fn new(rests: Arc<Rests>, close: impl Fn() + Send + Sync + 'static) -> Arc<QuitWatch> {
        Arc::new(QuitWatch {
            rests,
            gone: AtomicBool::new(false),
            watched: AtomicBool::new(false),
            close: Box::new(close),
        })
    }

    /// Closes the window, once.
    pub fn close(&self) {
        if !self.gone.swap(true, SeqCst) {
            (self.close)();
        }
    }

    /// The person keeps the browser: the watch ends.
    pub fn stays(&self) {
        self.watched.store(false, SeqCst);
    }

    /// The person asked to close the window: it goes once the zone's thread was held for HELD. The watch ends with it.
    pub fn watch(self: &Arc<QuitWatch>) {
        if self.watched.swap(true, SeqCst) {
            return;
        }
        let watch = self.clone();
        std::thread::Builder::new()
            .name("quit".to_owned())
            .spawn(move || {
                let mut last = (watch.rests.0.load(SeqCst), Instant::now());
                while watch.watched.load(SeqCst) && !watch.gone.load(SeqCst) {
                    std::thread::sleep(LOOK);
                    let turns = watch.rests.0.load(SeqCst);
                    if turns != last.0 || turns % 2 == 1 {
                        last = (turns, Instant::now());
                    } else if last.1.elapsed() >= HELD {
                        watch.close();
                    }
                }
            })
            .expect("the OS refused the quit's thread");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A thread that is held loses its window, one that rests or works in turns keeps it.
    #[test]
    fn a_held_zone_loses_its_window() {
        let closed = Arc::new(AtomicU64::new(0));
        let watch = |zone: fn(&QuitWatch)| {
            let (count, before) = (closed.clone(), closed.load(SeqCst));
            let w = QuitWatch::new(Arc::default(), move || {
                count.fetch_add(1, SeqCst);
            });
            w.watch();
            zone(&w);
            let gone = closed.load(SeqCst) > before;
            w.close();
            gone
        };
        assert!(!watch(|w| w.rests.resting(|| std::thread::sleep(3 * HELD))));
        assert!(!watch(|w| for _ in 0..15 {
            std::thread::sleep(2 * LOOK);
            w.rests.resting(|| {});
        }));
        assert!(watch(|_| std::thread::sleep(3 * HELD)));
        assert_eq!(closed.load(SeqCst), 3, "each window closes once");
    }
}
