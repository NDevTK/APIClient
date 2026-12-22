//! base/test/task_environment.cc at 159.0.8154.112 with TimeSource::MOCK_TIME, over a SingleThreadTaskRunner and
//! the ThreadPool whose replies it runs. The clock moves only when the main thread has nothing due and no pool
//! task runs, to the next delayed task, as the environment's MockTimeDomain advances it.

use std::cell::RefCell;
use std::rc::Rc;

use crate::base::single_thread_task_runner::SingleThreadTaskRunner;
use crate::base::thread_pool::ThreadPool;
use crate::base::time::{Time, TimeDelta, TimeTicks};

pub struct TaskEnvironment {
    pub task_runner: Rc<SingleThreadTaskRunner>,
    pub pool: Rc<ThreadPool>,
    /// Run once, after the next delivery that leaves no task due: what a test makes other threads do between the
    /// loop's delivery and its wait.
    after_delivery: RefCell<Option<Box<dyn FnOnce()>>>,
}

impl Default for TaskEnvironment {
    fn default() -> Self {
        let task_runner = SingleThreadTaskRunner::new(Time::UNIX_EPOCH, TimeTicks::default());
        Self {
            pool: ThreadPool::new(task_runner.clone()),
            task_runner,
            after_delivery: RefCell::default(),
        }
    }
}

impl TaskEnvironment {
    /// Runs one task due now, after delivering what other threads posted; false when none is due.
    fn run_one_due_task(&self) -> bool {
        self.pool.deliver();
        if self.task_runner.next_pending_task_delay() > TimeDelta::default() {
            if let Some(after_delivery) = self.after_delivery.take() {
                after_delivery();
            }
            return false;
        }
        self.task_runner.process_next_n_tasks(Some(1));
        true
    }

    /// RunLoop::Run until `quit` holds after a task: tasks due now first; then, while a pool task runs, what it
    /// posts; then the clock moves to the next delayed task.
    pub fn run_until(&self, quit: impl Fn() -> bool) {
        while !quit() {
            if self.run_one_due_task() || self.pool.wait_for_posted_while_task_in_flight() {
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
        while self.run_one_due_task() || self.pool.wait_for_posted_while_task_in_flight() {}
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

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::sync::mpsc;

    use super::*;
    use crate::from_here;

    /// Runs `run` over a pool task that finishes between the loop's delivery and its wait, with a delayed task
    /// pending; its reply must run, and before the clock moves.
    fn reply_posted_between_delivery_and_wait(run: impl Fn(&TaskEnvironment, &Cell<bool>)) {
        let env = TaskEnvironment::default();
        let (finish, finished) = mpsc::channel();
        let replied = Rc::new(Cell::new(false));
        let reply_ran = replied.clone();
        env.pool.post_task_and_reply_with_result(
            from_here!(),
            move || finished.recv().expect("the hook lets the task finish"),
            move |()| reply_ran.set(true),
        );
        env.task_runner.post_delayed_task(
            from_here!(),
            Box::new(|| {}),
            TimeDelta::from_seconds(1),
        );
        let pool = env.pool.clone();
        env.after_delivery.replace(Some(Box::new(move || {
            finish.send(()).expect("the task waits");
            assert!(pool.wait_for_posted(None), "the reply is queued");
        })));
        let start = env.task_runner.now_ticks();
        run(&env, &replied);
        assert!(replied.get());
        assert_eq!(env.task_runner.now_ticks(), start, "the clock moved");
    }

    #[test]
    fn run_until_takes_a_reply_posted_after_its_delivery() {
        reply_posted_between_delivery_and_wait(|env, replied| env.run_until(|| replied.get()));
    }

    #[test]
    fn run_until_idle_takes_a_reply_posted_after_its_delivery() {
        reply_posted_between_delivery_and_wait(|env, _| env.run_until_idle());
    }
}
