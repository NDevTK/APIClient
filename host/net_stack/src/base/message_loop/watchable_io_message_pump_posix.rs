//! Chromium base/message_loop/watchable_io_message_pump_posix.h at 159.0.8154.112: what a POSIX IO pump's
//! descriptor watch tells, and the modes it watches in. MessagePumpEpoll and MessagePumpKqueue implement it.

use std::os::fd::RawFd;

/// WatchableIOMessagePumpPosix::Mode.
pub const WATCH_READ: i32 = 1 << 0;
pub const WATCH_WRITE: i32 = 1 << 1;
pub const WATCH_READ_WRITE: i32 = WATCH_READ | WATCH_WRITE;

/// WatchableIOMessagePumpPosix::FdWatcher.
pub trait FdWatcher {
    fn on_file_can_read_without_blocking(&self, fd: RawFd);
    fn on_file_can_write_without_blocking(&self, fd: RawFd);
}
