//! A loop's task runner on the real clock, as base/task/sequence_manager/thread_controller_with_message_pump_impl.cc
//! at 159.0.8154.112 runs a thread's tasks under its pump: each DoWork moves the runner's clocks to now and runs every
//! task then due, and the next due time bounds the pump's wait. What runs on it, a connection's timers or a DNS
//! retry, is live-network behaviour no flow replays.

use std::rc::Rc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use super::message_pump::{DelayedRunTime, NextWorkInfo};
use crate::base::single_thread_task_runner::SingleThreadTaskRunner;
use crate::base::time::{Time, TimeDelta, TimeTicks};

pub struct LoopClock {
    pub task_runner: Rc<SingleThreadTaskRunner>,
    start: Instant,
}

impl Default for LoopClock {
    fn default() -> Self {
        Self::new()
    }
}

impl LoopClock {
    pub fn new() -> Self {
        let since_epoch = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("the clock is after 1970");
        Self {
            task_runner: SingleThreadTaskRunner::new(
                Time::from_milliseconds_since_unix_epoch(
                    i64::try_from(since_epoch.as_millis())
                        .expect("milliseconds since 1970 fit an i64"),
                ),
                TimeTicks::default(),
            ),
            start: Instant::now(),
        }
    }

    /// Runs the tasks due at `now`, the clocks moved there first.
    pub fn run_due_tasks(&self, now: Instant) {
        let ticks = TimeTicks::from_microseconds(
            i64::try_from((now - self.start).as_micros()).expect("a process's uptime fits"),
        );
        self.task_runner
            .advance_tick_clock(ticks - self.task_runner.now_ticks());
        self.task_runner.run_until_idle();
    }

    /// What a DoWork answers when it has run everything due: the wait until the next task is.
    pub fn next_work_info(&self) -> NextWorkInfo {
        let recent_now = Instant::now();
        let delay = self.task_runner.next_pending_task_delay();
        let delayed_run_time = if delay == TimeDelta::MAX {
            DelayedRunTime::Max
        } else {
            match u64::try_from(delay.in_microseconds()) {
                Ok(us) if us > 0 => DelayedRunTime::At(recent_now + Duration::from_micros(us)),
                _ => DelayedRunTime::Immediate,
            }
        };
        NextWorkInfo {
            delayed_run_time,
            recent_now,
        }
    }
}
