//! base::OneShotTimer (base/timer/timer.cc at 159.0.8154.112): runs a task once, a delay after Start, on the task
//! runner it is given, unless it is stopped or dropped first. The posted task reaches the timer through a Weak,
//! so a dropped timer's task does nothing, and the drop also cancels it.
//!
//! Not ported: FireNow, SetTaskRunner and a TickClock of the timer's own (its runner's clock is the one it
//! reads), and RepeatingTimer, RetainingOneShotTimer, DelayTimer, DeadlineTimer and MetronomeTimer, which
//! nothing here uses.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use super::location::Location;
use super::single_thread_task_runner::{DelayedTaskHandle, OnceClosure, SingleThreadTaskRunner};
use super::time::TimeDelta;

/// What the timer's posted task reaches: where Start was called, the user task, the delay and the posted task's
/// handle.
struct TimerState {
    task_runner: Rc<SingleThreadTaskRunner>,
    posted_from: Cell<Option<Location>>,
    delay: Cell<TimeDelta>,
    user_task: RefCell<Option<OnceClosure>>,
    delayed_task_handle: RefCell<Option<DelayedTaskHandle>>,
}

impl TimerState {
    fn is_running(&self) -> bool {
        self.delayed_task_handle
            .borrow()
            .as_ref()
            .is_some_and(DelayedTaskHandle::is_valid)
    }

    /// Stop: abandons the scheduled task and drops the user task (OnStop).
    fn stop(&self) {
        self.abandon_scheduled_task();
        self.user_task.replace(None);
    }

    fn abandon_scheduled_task(&self) {
        if let Some(handle) = self.delayed_task_handle.borrow_mut().take()
            && handle.is_valid()
        {
            handle.cancel_task();
        }
    }

    /// Reset: schedules the user task a delay from now, abandoning a task already scheduled.
    fn reset(self: &Rc<Self>) {
        assert!(
            self.user_task.borrow().is_some(),
            "a timer is reset with a user task"
        );
        self.abandon_scheduled_task();
        self.schedule_new_task(self.delay.get());
    }

    fn schedule_new_task(self: &Rc<Self>, delay: TimeDelta) {
        debug_assert!(!self.is_running(), "one task is scheduled at a time");
        let delay = delay.max(TimeDelta::default());
        let state: Weak<Self> = Rc::downgrade(self);
        let posted_from = self
            .posted_from
            .get()
            .expect("a started timer has its Location");
        let handle = self.task_runner.post_cancelable_delayed_task(
            posted_from,
            Box::new(move || {
                if let Some(state) = state.upgrade() {
                    state.on_scheduled_task_invoked();
                }
            }),
            delay,
        );
        self.delayed_task_handle.replace(Some(handle));
    }

    fn on_scheduled_task_invoked(&self) {
        debug_assert!(
            !self.is_running(),
            "the scheduled task's handle is spent when it runs"
        );
        self.run_user_task();
    }

    /// RunUserTask: the timer stops before its task runs, so the task may start it again.
    fn run_user_task(&self) {
        let task = self.user_task.replace(None);
        self.stop();
        task.expect("a scheduled timer holds its user task")();
    }
}

pub struct OneShotTimer {
    state: Rc<TimerState>,
}

impl OneShotTimer {
    pub fn new(task_runner: &Rc<SingleThreadTaskRunner>) -> Self {
        Self {
            state: Rc::new(TimerState {
                task_runner: task_runner.clone(),
                posted_from: Cell::new(None),
                delay: Cell::new(TimeDelta::default()),
                user_task: RefCell::new(None),
                delayed_task_handle: RefCell::new(None),
            }),
        }
    }

    /// IsRunning: a task is scheduled.
    pub fn is_running(&self) -> bool {
        self.state.is_running()
    }

    /// GetCurrentDelay: the delay of the last Start.
    pub fn get_current_delay(&self) -> TimeDelta {
        self.state.delay.get()
    }

    /// Start: runs `user_task` `delay` from now, replacing a task already scheduled; the task is posted from
    /// `posted_from`.
    pub fn start(&self, posted_from: Location, delay: TimeDelta, user_task: OnceClosure) {
        self.state.posted_from.set(Some(posted_from));
        self.state.user_task.replace(Some(user_task));
        self.state.delay.set(delay);
        self.state.reset();
    }

    /// Reset: runs the user task the timer holds its delay from now; the timer holds one.
    pub fn reset(&self) {
        self.state.reset();
    }

    pub fn stop(&self) {
        self.state.stop();
    }
}

impl Drop for OneShotTimer {
    fn drop(&mut self) {
        self.state.abandon_scheduled_task();
    }
}

#[cfg(test)]
mod tests {
    //! base/timer/timer_unittest.cc's OneShotTimer cases, with mock time, each once since this runner has no
    //! main thread type. NonRepeatIsRunning keeps its OneShotTimer half. Not ported: OneShotTimer_CustomTaskRunner
    //! and OneShotTimerWithTickClock (a timer reads its runner's clock), NonRepeatTaskEnvironmentDeath (a timer
    //! holds its runner), and the other timers' cases.

    use super::*;
    use crate::base::time::{Time, TimeTicks};

    const TEST_DELAY: TimeDelta = TimeDelta::from_seconds(10);
    const LONG_TEST_DELAY: TimeDelta = TimeDelta::from_seconds(10 * 60);

    fn task_environment() -> Rc<SingleThreadTaskRunner> {
        SingleThreadTaskRunner::new(Time::UNIX_EPOCH, TimeTicks::default())
    }

    /// Receiver: counts its calls.
    #[derive(Clone, Default)]
    struct Receiver(Rc<Cell<i32>>);

    impl Receiver {
        fn on_called(&self) -> OnceClosure {
            let count = self.0.clone();
            Box::new(move || count.set(count.get() + 1))
        }

        fn was_called(&self) -> bool {
            self.0.get() > 0
        }
    }

    #[test]
    fn one_shot_timers() {
        let task_environment = task_environment();
        let receiver = Receiver::default();
        let timer = OneShotTimer::new(&task_environment);
        timer.start(crate::from_here!(), TEST_DELAY, receiver.on_called());

        task_environment.fast_forward_by(TEST_DELAY);
        assert!(receiver.was_called());
        assert!(!timer.is_running());
    }

    #[test]
    fn one_shot_timers_cancel() {
        let task_environment = task_environment();
        let receiver = Receiver::default();
        let timer = Rc::new(RefCell::new(Some(OneShotTimer::new(&task_environment))));

        // DeleteSoon: this runs before the timer expires.
        let doomed = timer.clone();
        task_environment.post_task(
            crate::from_here!(),
            Box::new(move || drop(doomed.borrow_mut().take())),
        );

        timer
            .borrow()
            .as_ref()
            .expect("the timer lives until the task runs")
            .start(crate::from_here!(), TEST_DELAY, receiver.on_called());

        task_environment.fast_forward_by(TEST_DELAY);
        assert!(!receiver.was_called());
    }

    #[test]
    fn one_shot_self_deleting_timer() {
        let task_environment = task_environment();
        let receiver = Receiver::default();
        let timer = Rc::new(RefCell::new(Some(OneShotTimer::new(&task_environment))));

        let owned = timer.clone();
        let on_called = receiver.on_called();
        timer.borrow().as_ref().expect("the timer is alive").start(
            crate::from_here!(),
            TEST_DELAY,
            Box::new(move || {
                on_called();
                let timer = owned.borrow_mut().take().expect("the task owns the timer");
                assert!(!timer.is_running());
                drop(timer);
            }),
        );

        task_environment.fast_forward_by(TEST_DELAY);
        assert!(receiver.was_called());
    }

    #[test]
    fn non_repeat_is_running() {
        let task_environment = task_environment();
        let timer = OneShotTimer::new(&task_environment);
        assert!(!timer.is_running());
        timer.start(crate::from_here!(), TEST_DELAY, Box::new(|| {}));
        assert!(timer.is_running());
        timer.stop();
        assert!(!timer.is_running());
    }

    #[test]
    fn continuation_stop_start() {
        let task_environment = task_environment();
        let receiver1 = Receiver::default();
        let receiver2 = Receiver::default();
        let timer = OneShotTimer::new(&task_environment);
        timer.start(crate::from_here!(), TEST_DELAY, receiver1.on_called());
        timer.stop();
        timer.start(crate::from_here!(), LONG_TEST_DELAY, receiver2.on_called());
        task_environment.fast_forward_by(LONG_TEST_DELAY);
        assert!(!receiver1.was_called());
        assert!(receiver2.was_called());
    }

    #[test]
    fn continuation_reset() {
        let task_environment = task_environment();
        let receiver = Receiver::default();
        let timer = OneShotTimer::new(&task_environment);
        timer.start(crate::from_here!(), TEST_DELAY, receiver.on_called());
        timer.reset();
        task_environment.fast_forward_by(TEST_DELAY);
        assert!(receiver.was_called());
    }

    #[test]
    fn abandoned_task_is_cancelled() {
        let task_environment = task_environment();
        let timer = OneShotTimer::new(&task_environment);

        timer.start(crate::from_here!(), TEST_DELAY, Box::new(|| {}));
        assert_eq!(1, task_environment.get_pending_task_count());

        timer.stop();
        assert_eq!(0, task_environment.get_pending_task_count());
        assert!(!timer.is_running());
    }
}
