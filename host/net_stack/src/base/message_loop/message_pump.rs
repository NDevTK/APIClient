//! Chromium base/message_loop/message_pump.h at 159.0.8154.112: the delegate every pump runs and the work
//! information it answers with.

use std::time::{Duration, Instant};

/// MessagePump::Delegate's part the pumps call.
pub trait Delegate {
    /// Runs the work that is ready, and says when the next is due.
    fn do_work(&self) -> NextWorkInfo;
    /// Called once no work is ready, before the pump waits.
    fn do_idle_work(&self);
}

/// NextWorkInfo's delayed_run_time: null (immediate), a time, or TimeTicks::Max (none).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DelayedRunTime {
    Immediate,
    At(Instant),
    Max,
}

/// MessagePump::Delegate::NextWorkInfo.
#[derive(Clone, Copy, Debug)]
pub struct NextWorkInfo {
    pub delayed_run_time: DelayedRunTime,
    pub recent_now: Instant,
}

impl NextWorkInfo {
    pub fn is_immediate(&self) -> bool {
        self.delayed_run_time == DelayedRunTime::Immediate
    }

    /// The delay until the next work, None for TimeDelta::Max.
    pub fn remaining_delay(&self) -> Option<Duration> {
        match self.delayed_run_time {
            DelayedRunTime::Immediate => panic!("an immediate NextWorkInfo has no delay"),
            DelayedRunTime::At(t) => Some(t.saturating_duration_since(self.recent_now)),
            DelayedRunTime::Max => None,
        }
    }
}
