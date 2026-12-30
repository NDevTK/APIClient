//! The threads that make and draw the pictures of all films of a page. What is asked for first is begun first, so that a picture that waits for the rows of another never waits
//! for one that nobody has begun (video/src/h264/frame.rs); drawing waits for nothing and goes before that.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

type Task = Box<dyn FnOnce() + Send>;

/// Those of `default` are none: who asks for something does it.
#[derive(Clone, Default)]
pub struct Crew(Option<Arc<Threads>>);

struct Threads {
    count: usize,
    tasks: Mutex<VecDeque<Task>>,
    has_one: Condvar,
}

fn locked<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Something of so many parts that several threads do.
struct Shared<F> {
    does: F,
    count: usize,
    next: AtomicUsize,
    done: Mutex<usize>,
    is_done: Condvar,
}

impl<F: Fn(usize)> Shared<F> {
    /// Does parts of it until each has somebody.
    fn helps(&self) {
        loop {
            let at = self.next.fetch_add(1, Ordering::Relaxed);
            if at >= self.count {
                return;
            }
            (self.does)(at);
            *locked(&self.done) += 1;
            self.is_done.notify_all();
        }
    }
}

impl Crew {
    /// One of so many threads, each of which is to run [`Crew::works`].
    pub fn new(count: usize) -> Crew {
        Crew(Some(Arc::new(Threads {
            count,
            tasks: Mutex::default(),
            has_one: Condvar::new(),
        })))
    }

    /// Does what is asked for, for ever.
    pub fn works(&self) -> ! {
        let threads = self.0.as_ref().expect("it is one of threads");
        loop {
            let mut tasks = locked(&threads.tasks);
            let task = loop {
                match tasks.pop_front() {
                    Some(task) => break task,
                    None => {
                        tasks =
                            (threads.has_one.wait(tasks)).unwrap_or_else(PoisonError::into_inner)
                    }
                }
            };
            drop(tasks);
            task();
        }
    }

    /// Has it done behind all that was asked for so.
    pub fn later(&self, task: impl FnOnce() + Send + 'static) {
        let Some(threads) = &self.0 else {
            return task();
        };
        locked(&threads.tasks).push_back(Box::new(task));
        threads.has_one.notify_one();
    }

    /// Does this for each number below `count`, and is back once all of it is done.
    pub fn all(&self, count: usize, does: impl Fn(usize) + Send + Sync + 'static) {
        let shared = Arc::new(Shared {
            does,
            count,
            next: AtomicUsize::new(0),
            done: Mutex::new(0),
            is_done: Condvar::new(),
        });
        if let Some(threads) = &self.0 {
            for _ in 1..count.min(threads.count + 1) {
                let shared = shared.clone();
                locked(&threads.tasks).push_front(Box::new(move || shared.helps()));
                threads.has_one.notify_one();
            }
        }
        shared.helps();
        let mut done = locked(&shared.done);
        while *done < count {
            done = (shared.is_done.wait(done)).unwrap_or_else(PoisonError::into_inner);
        }
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn crew(count: usize) -> Crew {
        let crew = Crew::new(count);
        for _ in 0..count {
            let own = crew.clone();
            std::thread::spawn(move || own.works());
        }
        crew
    }

    #[test]
    fn each_part_is_done_once() {
        for crew in [Crew::default(), crew(3)] {
            let sums: Arc<Vec<AtomicUsize>> =
                Arc::new((0..100).map(|_| AtomicUsize::new(0)).collect());
            let own = sums.clone();
            crew.all(100, move |at| _ = own[at].fetch_add(1, Ordering::Relaxed));
            assert!(sums.iter().all(|of| of.load(Ordering::Relaxed) == 1));
            let own = sums.clone();
            crew.later(move || _ = own[0].fetch_add(1, Ordering::Relaxed));
            while sums[0].load(Ordering::Relaxed) == 1 {
                std::thread::yield_now();
            }
        }
    }
}
