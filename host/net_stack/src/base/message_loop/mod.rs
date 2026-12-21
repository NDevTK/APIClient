//! Chromium base/message_loop: the IO pump the network process's stack runs on, one per OS.

pub mod loop_clock;
pub mod message_pump;
#[cfg(target_os = "linux")]
pub mod message_pump_epoll;
#[cfg(target_os = "macos")]
pub mod message_pump_kqueue;
#[cfg(windows)]
pub mod message_pump_win;
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub mod watchable_io_message_pump_posix;

/// base/message_loop/message_pump_for_io.h: MessagePumpForIO is this OS's IO pump, and WorkScheduler its
/// ScheduleWork from any thread; on Linux and macOS, FdWatchController its descriptor watch.
#[cfg(target_os = "linux")]
pub use message_pump_epoll::{
    FdWatchController, MessagePumpEpoll as MessagePumpForIo, WorkScheduler,
};
#[cfg(target_os = "macos")]
pub use message_pump_kqueue::{
    FdWatchController, MessagePumpKqueue as MessagePumpForIo, WorkScheduler,
};
#[cfg(windows)]
pub use message_pump_win::{MessagePumpForIo, WorkScheduler};
