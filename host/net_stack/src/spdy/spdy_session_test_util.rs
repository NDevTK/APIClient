//! Chromium net/spdy/spdy_session_test_util.cc at 159.0.8154.112: SpdySessionTestTaskObserver, which counts the
//! tasks run that were posted from one function of one file.

use std::cell::Cell;
use std::rc::Rc;

use crate::base::location::Location;
use crate::base::single_thread_task_runner::{SingleThreadTaskRunner, TaskObserver};

/// SpdySessionTestTaskObserver: observes the runner from construction until it is dropped.
pub struct SpdySessionTestTaskObserver {
    observer: Rc<dyn TaskObserver>,
    counter: Rc<Counter>,
    task_runner: Rc<SingleThreadTaskRunner>,
}

struct Counter {
    file_name: &'static str,
    function_name: &'static str,
    executed_count: Cell<u16>,
}

impl TaskObserver for Counter {
    fn will_process_task(&self, _posted_from: &Location, _was_blocked_or_low_priority: bool) {}

    fn did_process_task(&self, posted_from: &Location) {
        if posted_from.file_name().ends_with(self.file_name)
            && posted_from.function_name().ends_with(self.function_name)
        {
            self.executed_count.set(self.executed_count.get() + 1);
        }
    }
}

impl SpdySessionTestTaskObserver {
    /// Counts the tasks posted from `function_name` in a file whose name ends with `file_name`.
    pub fn new(
        task_runner: &Rc<SingleThreadTaskRunner>,
        file_name: &'static str,
        function_name: &'static str,
    ) -> Self {
        let counter = Rc::new(Counter {
            file_name,
            function_name,
            executed_count: Cell::new(0),
        });
        let observer: Rc<dyn TaskObserver> = counter.clone();
        task_runner.add_task_observer(observer.clone());
        Self {
            observer,
            counter,
            task_runner: task_runner.clone(),
        }
    }

    /// The number of times such a task ran.
    pub fn executed_count(&self) -> u16 {
        self.counter.executed_count.get()
    }
}

impl Drop for SpdySessionTestTaskObserver {
    fn drop(&mut self) {
        self.task_runner.remove_task_observer(&self.observer);
    }
}
