//! base::SingleThreadTaskRunner (base/task/single_thread_task_runner.h at 159.0.8154.112) as
//! base/test/test_mock_time_task_runner.cc runs one: tasks and delayed tasks on a tick clock its owner advances.
//! The stack reads no clock: the network process's loop advances it to the process's monotonic clock and runs
//! what is due (net_process's LoopClock), and a test drives it as TaskEnvironment's MOCK_TIME does.
//!
//! A task runs once its time to run, posting time plus delay, is reached; tasks due at one time run in posting
//! order (TemporalOrder). A cancelled task neither runs nor counts as pending.
//!
//! Not ported: TakePendingTasks, RunLoop's binding and the runner's own thread checks, which nothing here calls;
//! this runner is single-threaded by construction (Rc).

use std::cell::{Cell, RefCell};
use std::cmp::Ordering;
use std::collections::BinaryHeap;
use std::rc::Rc;

use super::location::Location;
use super::time::{TickClock, Time, TimeDelta, TimeTicks};

/// base::OnceClosure.
pub type OnceClosure = Box<dyn FnOnce()>;

/// A posted task's progress, shared with its DelayedTaskHandle.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum TaskState {
    Pending,
    Cancelled,
    Ran,
}

/// TaskObserver (base/task/task_observer.h), added to the runner as to CurrentThread: told of each task it runs,
/// by the task's posted_from, the PendingTask field these observers read.
pub trait TaskObserver {
    fn will_process_task(&self, posted_from: &Location, was_blocked_or_low_priority: bool);
    fn did_process_task(&self, posted_from: &Location);
}

/// TestOrderedPendingTask: a task, where it was posted from, its time to run and its posting ordinal.
struct PendingTask {
    posted_from: Location,
    time_to_run: TimeTicks,
    ordinal: u64,
    state: Rc<Cell<TaskState>>,
    task: OnceClosure,
}

/// The heap's order, reversed so the earliest time to run, then the lowest ordinal, is its top.
impl Ord for PendingTask {
    fn cmp(&self, other: &Self) -> Ordering {
        (other.time_to_run, other.ordinal).cmp(&(self.time_to_run, self.ordinal))
    }
}

impl PartialOrd for PendingTask {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for PendingTask {
    fn eq(&self, other: &Self) -> bool {
        self.ordinal == other.ordinal
    }
}

impl Eq for PendingTask {}

/// base::DelayedTaskHandle: a delayed task that can be cancelled. It is valid until the task runs or is
/// cancelled.
pub struct DelayedTaskHandle {
    state: Rc<Cell<TaskState>>,
}

impl DelayedTaskHandle {
    pub fn is_valid(&self) -> bool {
        self.state.get() == TaskState::Pending
    }

    /// CancelTask: the task will not run.
    pub fn cancel_task(&self) {
        debug_assert!(self.is_valid(), "a cancelled task is still pending");
        self.state.set(TaskState::Cancelled);
    }
}

pub struct SingleThreadTaskRunner {
    /// The wall clock, moved with the tick clock.
    now: Cell<Time>,
    now_ticks: Cell<TimeTicks>,
    next_task_ordinal: Cell<u64>,
    tasks: RefCell<BinaryHeap<PendingTask>>,
    task_observers: RefCell<Vec<Rc<dyn TaskObserver>>>,
}

impl SingleThreadTaskRunner {
    /// A runner whose clocks start at `start_time` and `start_ticks`.
    pub fn new(start_time: Time, start_ticks: TimeTicks) -> Rc<Self> {
        Rc::new(Self {
            now: Cell::new(start_time),
            now_ticks: Cell::new(start_ticks),
            next_task_ordinal: Cell::new(0),
            tasks: RefCell::new(BinaryHeap::new()),
            task_observers: RefCell::new(Vec::new()),
        })
    }

    /// NowTicks: the runner's tick clock, which is base::TimeTicks::Now for the code it runs.
    pub fn now_ticks(&self) -> TimeTicks {
        self.now_ticks.get()
    }

    /// Now: the runner's wall clock, which is base::Time::Now for the code it runs.
    pub fn now(&self) -> Time {
        self.now.get()
    }

    pub fn post_task(&self, from_here: Location, task: OnceClosure) {
        self.post_delayed_task(from_here, task, TimeDelta::default());
    }

    pub fn post_delayed_task(&self, from_here: Location, task: OnceClosure, delay: TimeDelta) {
        self.post(from_here, task, delay);
    }

    /// PostCancelableDelayedTask.
    pub fn post_cancelable_delayed_task(
        &self,
        from_here: Location,
        task: OnceClosure,
        delay: TimeDelta,
    ) -> DelayedTaskHandle {
        DelayedTaskHandle {
            state: self.post(from_here, task, delay),
        }
    }

    /// CurrentThread::AddTaskObserver.
    pub fn add_task_observer(&self, task_observer: Rc<dyn TaskObserver>) {
        self.task_observers.borrow_mut().push(task_observer);
    }

    /// CurrentThread::RemoveTaskObserver.
    pub fn remove_task_observer(&self, task_observer: &Rc<dyn TaskObserver>) {
        let mut observers = self.task_observers.borrow_mut();
        let index = observers
            .iter()
            .position(|o| Rc::ptr_eq(o, task_observer))
            .expect("a removed observer was added");
        observers.remove(index);
    }

    fn post(
        &self,
        from_here: Location,
        task: OnceClosure,
        delay: TimeDelta,
    ) -> Rc<Cell<TaskState>> {
        let ordinal = self.next_task_ordinal.get();
        self.next_task_ordinal.set(ordinal + 1);
        let state = Rc::new(Cell::new(TaskState::Pending));
        self.tasks.borrow_mut().push(PendingTask {
            posted_from: from_here,
            time_to_run: self.now_ticks() + delay,
            ordinal,
            state: state.clone(),
            task,
        });
        state
    }

    /// RunUntilIdle: runs every task due now, including those the tasks it runs post, without moving the
    /// clock.
    pub fn run_until_idle(&self) {
        self.process_tasks_no_later_than(TimeDelta::default(), None);
    }

    /// ProcessNextNTasks: runs the next `n` tasks, or all of them for None, each with the clock at its time to
    /// run. A cancelled task counts toward `n`, as Chrome's loop counts each task it dequeues.
    pub fn process_next_n_tasks(&self, n: Option<usize>) {
        self.process_tasks_no_later_than(TimeDelta::MAX, n);
    }

    /// FastForwardBy: runs every task due within `delta`, each with the clock at its time to run, then moves the
    /// clock to `delta` past where it was.
    pub fn fast_forward_by(&self, delta: TimeDelta) {
        debug_assert!(
            delta >= TimeDelta::default(),
            "fast-forward by {delta:?} goes back"
        );
        let original_now_ticks = self.now_ticks();
        self.process_tasks_no_later_than(delta, None);
        self.forward_clock_until_tick_time(original_now_ticks + delta);
    }

    /// FastForwardUntilNoTasksRemain.
    pub fn fast_forward_until_no_tasks_remain(&self) {
        self.process_tasks_no_later_than(TimeDelta::MAX, None);
    }

    /// AdvanceMockTickClock: moves the clock by `delta` and runs nothing.
    pub fn advance_tick_clock(&self, delta: TimeDelta) {
        debug_assert!(
            delta >= TimeDelta::default(),
            "advancing by {delta:?} goes back"
        );
        self.forward_clock_until_tick_time(self.now_ticks() + delta);
    }

    pub fn has_pending_task(&self) -> bool {
        self.get_pending_task_count() > 0
    }

    pub fn get_pending_task_count(&self) -> usize {
        self.tasks
            .borrow()
            .iter()
            .filter(|t| t.state.get() == TaskState::Pending)
            .count()
    }

    /// NextPendingTaskDelay: how long until the next task not cancelled is due, or TimeDelta::MAX when none
    /// is.
    pub fn next_pending_task_delay(&self) -> TimeDelta {
        self.tasks
            .borrow()
            .iter()
            .filter(|t| t.state.get() == TaskState::Pending)
            .map(|t| t.time_to_run)
            .min()
            .map_or(TimeDelta::MAX, |t| t - self.now_ticks())
    }

    /// ProcessTasksNoLaterThan: runs, in order, every task due within `max_delta` of the clock at the call, up to
    /// `limit` dequeued tasks. The heap is not borrowed while a task runs, so a task may post.
    fn process_tasks_no_later_than(&self, max_delta: TimeDelta, limit: Option<usize>) {
        debug_assert!(max_delta >= TimeDelta::default());
        let original_now_ticks = self.now_ticks();
        let mut dequeued = 0;
        while limit.is_none_or(|limit| dequeued < limit) {
            dequeued += 1;
            let next = {
                let mut tasks = self.tasks.borrow_mut();
                match tasks.peek() {
                    Some(top) if top.time_to_run - original_now_ticks <= max_delta => tasks.pop(),
                    _ => None,
                }
            };
            let Some(task) = next else { break };
            if task.state.get() == TaskState::Cancelled {
                continue;
            }
            debug_assert_eq!(task.state.get(), TaskState::Pending, "a task runs once");
            // A task posted with a negative delay is due before the clock; the clock does not go back.
            self.forward_clock_until_tick_time(task.time_to_run);
            task.state.set(TaskState::Ran);
            let observers = self.task_observers.borrow().clone();
            for observer in &observers {
                observer.will_process_task(&task.posted_from, false);
            }
            (task.task)();
            for observer in &observers {
                observer.did_process_task(&task.posted_from);
            }
        }
    }

    /// ForwardClocksUntilTickTime: both clocks move by the same amount.
    fn forward_clock_until_tick_time(&self, later_ticks: TimeTicks) {
        if later_ticks > self.now_ticks() {
            self.now
                .set(self.now.get() + (later_ticks - self.now_ticks()));
            self.now_ticks.set(later_ticks);
        }
    }
}

/// The runner's tick clock is base::TimeTicks::Now for the code it runs.
impl TickClock for SingleThreadTaskRunner {
    fn now_ticks(&self) -> TimeTicks {
        self.now_ticks.get()
    }
}

#[cfg(test)]
mod tests {
    //! base/test/test_mock_time_task_runner_unittest.cc. Basic runs the standalone type alone, since this runner
    //! binds to no thread; CancelPendingTask and ProcessNextNTasks cancel through the task's handle, as
    //! CancelableOnceClosure's Cancel does. Not ported: DefaultUnbound, RunLoopDriveableWhenBound,
    //! AvoidCaptureWhenBound and RunLoopQuitFromIdle (thread binding and RunLoop), and TakePendingTasks.

    use super::*;

    fn counter_task(counter: &Rc<Cell<i32>>, add: i32) -> OnceClosure {
        let counter = counter.clone();
        Box::new(move || counter.set(counter.get() + add))
    }

    fn runner() -> Rc<SingleThreadTaskRunner> {
        SingleThreadTaskRunner::new(Time::UNIX_EPOCH, TimeTicks::default())
    }

    #[test]
    fn basic() {
        let mock_time_task_runner = runner();
        let counter = Rc::new(Cell::new(0));
        mock_time_task_runner.post_task(crate::from_here!(), counter_task(&counter, 1));
        mock_time_task_runner.post_task(crate::from_here!(), counter_task(&counter, 32));
        mock_time_task_runner.post_delayed_task(
            crate::from_here!(),
            counter_task(&counter, 256),
            TimeDelta::from_seconds(3),
        );
        mock_time_task_runner.post_delayed_task(
            crate::from_here!(),
            counter_task(&counter, 64),
            TimeDelta::from_seconds(1),
        );
        mock_time_task_runner.post_delayed_task(
            crate::from_here!(),
            counter_task(&counter, 1024),
            TimeDelta::from_seconds(20 * 60),
        );
        mock_time_task_runner.post_delayed_task(
            crate::from_here!(),
            counter_task(&counter, 4096),
            TimeDelta::from_days(20),
        );

        let mut expected_value = 0;
        assert_eq!(expected_value, counter.get());
        mock_time_task_runner.run_until_idle();
        expected_value += 1;
        expected_value += 32;
        assert_eq!(expected_value, counter.get());

        mock_time_task_runner.run_until_idle();
        assert_eq!(expected_value, counter.get());

        mock_time_task_runner.fast_forward_by(TimeDelta::from_seconds(1));
        expected_value += 64;
        assert_eq!(expected_value, counter.get());

        mock_time_task_runner.fast_forward_by(TimeDelta::from_seconds(5));
        expected_value += 256;
        assert_eq!(expected_value, counter.get());

        mock_time_task_runner.fast_forward_until_no_tasks_remain();
        expected_value += 1024;
        expected_value += 4096;
        assert_eq!(expected_value, counter.get());
    }

    #[test]
    fn cancel_pending_task() {
        let task_runner = runner();
        let task1 = task_runner.post_cancelable_delayed_task(
            crate::from_here!(),
            Box::new(|| {}),
            TimeDelta::from_seconds(1),
        );
        assert!(task_runner.has_pending_task());
        assert_eq!(1, task_runner.get_pending_task_count());
        assert_eq!(
            TimeDelta::from_seconds(1),
            task_runner.next_pending_task_delay()
        );
        task1.cancel_task();
        assert!(!task_runner.has_pending_task());

        let task2 = task_runner.post_cancelable_delayed_task(
            crate::from_here!(),
            Box::new(|| {}),
            TimeDelta::from_seconds(1),
        );
        task2.cancel_task();
        assert_eq!(0, task_runner.get_pending_task_count());

        let task3 = task_runner.post_cancelable_delayed_task(
            crate::from_here!(),
            Box::new(|| {}),
            TimeDelta::from_seconds(1),
        );
        task3.cancel_task();
        assert_eq!(TimeDelta::MAX, task_runner.next_pending_task_delay());
    }

    #[test]
    fn no_fast_forward_to_cancelled_task() {
        let task_runner = runner();
        let start_time = task_runner.now_ticks();
        let task = task_runner.post_cancelable_delayed_task(
            crate::from_here!(),
            Box::new(|| {}),
            TimeDelta::from_seconds(1),
        );
        assert_eq!(
            TimeDelta::from_seconds(1),
            task_runner.next_pending_task_delay()
        );
        task.cancel_task();
        task_runner.fast_forward_until_no_tasks_remain();
        assert_eq!(start_time, task_runner.now_ticks());
    }

    #[test]
    fn advance_mock_tick_clock_does_not_run_tasks() {
        let task_runner = runner();
        let start_time = task_runner.now_ticks();
        task_runner.post_task(crate::from_here!(), Box::new(|| panic!("a task ran")));
        task_runner.post_delayed_task(
            crate::from_here!(),
            Box::new(|| panic!("a task ran")),
            TimeDelta::from_seconds(1),
        );

        task_runner.advance_tick_clock(TimeDelta::from_seconds(3));
        assert_eq!(
            start_time + TimeDelta::from_seconds(3),
            task_runner.now_ticks()
        );
        assert_eq!(2, task_runner.get_pending_task_count());
    }

    #[test]
    fn process_next_n_tasks() {
        let mock_time_task_runner = runner();
        let counter = Rc::new(Cell::new(0));

        mock_time_task_runner.post_task(crate::from_here!(), counter_task(&counter, 1));
        mock_time_task_runner.post_task(crate::from_here!(), counter_task(&counter, 32));

        let task1 = mock_time_task_runner.post_cancelable_delayed_task(
            crate::from_here!(),
            counter_task(&counter, 16),
            TimeDelta::default(),
        );

        mock_time_task_runner.post_delayed_task(
            crate::from_here!(),
            counter_task(&counter, 256),
            TimeDelta::from_seconds(3),
        );
        mock_time_task_runner.post_delayed_task(
            crate::from_here!(),
            counter_task(&counter, 64),
            TimeDelta::from_seconds(1),
        );
        mock_time_task_runner.post_delayed_task(
            crate::from_here!(),
            counter_task(&counter, 1024),
            TimeDelta::from_seconds(20 * 60),
        );
        mock_time_task_runner.post_delayed_task(
            crate::from_here!(),
            counter_task(&counter, 4096),
            TimeDelta::from_days(20),
        );
        task1.cancel_task();

        let mut expected_value = 0;
        assert_eq!(expected_value, counter.get());
        mock_time_task_runner.process_next_n_tasks(Some(0));
        assert_eq!(expected_value, counter.get());

        mock_time_task_runner.process_next_n_tasks(Some(2));
        expected_value += 1;
        expected_value += 32;
        assert_eq!(expected_value, counter.get());

        // The next task was cancelled, so the counter does not change.
        mock_time_task_runner.process_next_n_tasks(Some(1));
        assert_eq!(expected_value, counter.get());

        mock_time_task_runner.process_next_n_tasks(Some(1));
        expected_value += 64;
        assert_eq!(expected_value, counter.get());

        mock_time_task_runner.process_next_n_tasks(None);
        expected_value += 256;
        expected_value += 1024;
        expected_value += 4096;
        assert_eq!(expected_value, counter.get());
    }
}
