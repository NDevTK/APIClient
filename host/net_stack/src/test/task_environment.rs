//! base/test/task_environment.cc at 155.0.8059.84 with TimeSource::MOCK_TIME, over a SingleThreadTaskRunner and
//! the ThreadPool whose replies it runs. The clock moves only when the main thread has nothing due and no pool
//! task runs, to the next delayed task, as the environment's MockTimeDomain advances it.

use std::rc::Rc;

use crate::base::single_thread_task_runner::SingleThreadTaskRunner;
use crate::base::thread_pool::ThreadPool;
use crate::base::time::{Time, TimeDelta, TimeTicks};

pub struct TaskEnvironment {
    pub task_runner: Rc<SingleThreadTaskRunner>,
    pub pool: Rc<ThreadPool>,
}

impl Default for TaskEnvironment {
    fn default() -> Self {
        let task_runner = SingleThreadTaskRunner::new(Time::UNIX_EPOCH, TimeTicks::default());
        Self {
            pool: ThreadPool::new(task_runner.clone()),
            task_runner,
        }
    }
}

impl TaskEnvironment {
    /// Runs one task due now, after delivering what other threads posted; false when none is due.
    fn run_one_due_task(&self) -> bool {
        self.pool.deliver();
        if self.task_runner.next_pending_task_delay() > TimeDelta::default() {
            return false;
        }
        self.task_runner.process_next_n_tasks(Some(1));
        true
    }

    /// RunLoop::Run until `quit` holds after a task: tasks due now first; then, while a pool task runs, what it
    /// posts; then the clock moves to the next delayed task.
    pub fn run_until(&self, quit: impl Fn() -> bool) {
        while !quit() {
            if self.run_one_due_task() {
                continue;
            }
            if self.pool.has_task_in_flight() {
                self.pool.wait_for_posted(None);
                continue;
            }
            assert!(
                self.task_runner.has_pending_task(),
                "RunLoop::Run waits with no task and no pool task to end its wait"
            );
            self.task_runner.process_next_n_tasks(Some(1));
        }
    }

    /// RunUntilIdle: every task due now and every pool task, including what they post, without moving the clock.
    pub fn run_until_idle(&self) {
        loop {
            if self.run_one_due_task() {
                continue;
            }
            if !self.pool.has_task_in_flight() {
                // A task that finished after the last delivery may have posted.
                if !self.pool.wait_for_posted(Some(std::time::Duration::ZERO)) {
                    return;
                }
                continue;
            }
            self.pool.wait_for_posted(None);
        }
    }

    /// FastForwardBy: runs until idle, moving the clock to each delayed task due within `delta`, then moves it to
    /// `delta` past where it was.
    pub fn fast_forward_by(&self, delta: TimeDelta) {
        let end = self.task_runner.now_ticks() + delta;
        loop {
            self.run_until_idle();
            let next = self.task_runner.next_pending_task_delay();
            if next == TimeDelta::MAX || self.task_runner.now_ticks() + next > end {
                break;
            }
            self.task_runner.process_next_n_tasks(Some(1));
        }
        let now = self.task_runner.now_ticks();
        if end > now {
            self.task_runner.advance_tick_clock(end - now);
        }
    }

    /// FastForwardUntilNoTasksRemain: runs until idle, moving the clock to each delayed task in turn.
    pub fn fast_forward_until_no_tasks_remain(&self) {
        loop {
            self.run_until_idle();
            if !self.task_runner.has_pending_task() {
                return;
            }
            self.task_runner.process_next_n_tasks(Some(1));
        }
    }

    /// CurrentThread::IsIdleForTesting: no task is due now on the main thread.
    pub fn is_idle_for_testing(&self) -> bool {
        self.pool.deliver();
        self.task_runner.next_pending_task_delay() > TimeDelta::default()
    }
}
