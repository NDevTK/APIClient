//! The window's watch over the zone's thread from the moment the person asks to close the browser. The thread asks each page
//! whether it lets itself be unloaded, and a page may keep the browser open; a thread that is held, by an engine it waits for
//! in place, asks nothing. Then the window goes as Chrome's does over a page that does not answer
//! (render_frame_host_impl.cc's kUnloadTimeout), and what is still to be saved goes on behind it.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use std::time::{Duration, Instant};

use apiclient_sandbox::platform;

/// How long the thread may be held before the window goes.
const HELD: Duration = Duration::from_millis(500);
/// How often it is looked at.
const LOOK: Duration = Duration::from_millis(50);

pub struct QuitWatch {
    /// Counted by the zone's thread as it goes to rest and as it goes to work: odd while it rests, waiting for whatever
    /// comes next.
    turns: AtomicU64,
    /// The window is closed, or is being closed.
    gone: AtomicBool,
    /// It went because the zone's thread was held.
    held: AtomicBool,
    watched: AtomicBool,
    close: Box<dyn Fn() + Send + Sync>,
}

impl QuitWatch {
    pub fn new(close: impl Fn() + Send + Sync + 'static) -> Arc<QuitWatch> {
        Arc::new(QuitWatch {
            turns: AtomicU64::new(0),
            gone: AtomicBool::new(false),
            held: AtomicBool::new(false),
            watched: AtomicBool::new(false),
            close: Box::new(close),
        })
    }

    /// `wait`, the zone's thread's own for whatever comes next.
    pub fn resting<T>(&self, wait: impl FnOnce() -> T) -> T {
        self.turns.fetch_add(1, SeqCst);
        let came = wait();
        self.turns.fetch_add(1, SeqCst);
        came
    }

    /// Whether the window went while the zone's thread was held, so that no page keeps the browser open any more.
    pub fn is_held(&self) -> bool {
        self.held.load(SeqCst)
    }

    /// Closes the window, once.
    pub fn close(&self) {
        if !self.gone.swap(true, SeqCst) {
            (self.close)();
        }
    }

    /// The person asked to close the browser: the window goes once the zone's thread was held for HELD, and `wake` then
    /// has it look. The watch ends with the window, or where a page kept the browser open.
    pub fn watch(self: &Arc<QuitWatch>, wake: impl Fn() + Send + 'static) {
        if self.watched.swap(true, SeqCst) {
            return;
        }
        let watch = self.clone();
        std::thread::Builder::new()
            .name("quit".to_owned())
            .spawn(move || {
                let mut last = (watch.turns.load(SeqCst), Instant::now());
                while platform::closing() && !watch.gone.load(SeqCst) {
                    std::thread::sleep(LOOK);
                    let turns = watch.turns.load(SeqCst);
                    if turns != last.0 || turns % 2 == 1 {
                        last = (turns, Instant::now());
                    } else if last.1.elapsed() >= HELD {
                        watch.held.store(true, SeqCst);
                        watch.close();
                        wake();
                    }
                }
                watch.watched.store(false, SeqCst);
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
        platform::arm_stop_request();
        platform::raise_close_request();
        let closed = Arc::new(AtomicU64::new(0));
        let watch = |zone: fn(&QuitWatch)| {
            let count = closed.clone();
            let w = QuitWatch::new(move || {
                count.fetch_add(1, SeqCst);
            });
            w.watch(|| {});
            zone(&w);
            let gone = w.is_held();
            w.close();
            gone
        };
        assert!(!watch(|w| w.resting(|| std::thread::sleep(3 * HELD))));
        assert!(!watch(|w| for _ in 0..15 {
            std::thread::sleep(2 * LOOK);
            w.resting(|| {});
        }));
        assert!(watch(|_| std::thread::sleep(3 * HELD)));
        assert_eq!(closed.load(SeqCst), 3, "each window closes once");
    }
}
