//! Chromium base/message_loop: the IO pump the network process's stack runs on, one per OS.

pub mod message_pump;
#[cfg(target_os = "linux")]
pub mod message_pump_epoll;
#[cfg(windows)]
pub mod message_pump_win;

/// base/message_loop/message_pump_for_io.h: MessagePumpForIO is this OS's IO pump, and WorkScheduler its
/// ScheduleWork from any thread.
#[cfg(target_os = "linux")]
pub use message_pump_epoll::{MessagePumpEpoll as MessagePumpForIo, WorkScheduler};
#[cfg(windows)]
pub use message_pump_win::{MessagePumpForIo, WorkScheduler};
