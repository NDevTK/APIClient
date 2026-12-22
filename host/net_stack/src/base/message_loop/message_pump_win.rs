//! Chromium base/message_loop/message_pump_win.cc's MessagePumpForIO at 159.0.8154.112, the IO pump Chrome's
//! network service runs on Windows: one I/O completion port, which ScheduleWork posts an internal packet to from
//! any thread, and which takes the completions of the handles registered with RegisterIOHandler. Run alternates
//! its delegate's DoWork with waits whose timeout is the delegate's next delayed run time (GetSleepTimeoutMs).
//!
//! A watched object's signal reaches this thread through the same port (post_signal, object_watcher.rs's
//! DoneWaiting), where Chrome posts a task to the sequence: the stack's task runner is single-threaded, and the
//! port is the thread-safe queue this thread already waits on. A signal whose watch was stopped is dropped, as
//! the task's invalidated WeakPtr drops it.
//!
//! Not ported: RegisterJobObject, whose job notifications the network process does not take; the wakeup counter
//! and the delegate's work-item, native-work and BeforeWait hooks, which feed tracing and metrics; and a nested
//! Run, which only RunLoop's nesting makes.

use std::cell::{Cell, RefCell, UnsafeCell};
use std::collections::BTreeMap;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::rc::{Rc, Weak};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use windows_sys::Win32::Foundation::{ERROR_SUCCESS, GetLastError, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::IO::{
    CreateIoCompletionPort, GetQueuedCompletionStatus, OVERLAPPED, PostQueuedCompletionStatus,
};
use windows_sys::Win32::System::Threading::INFINITE;

use super::message_pump::{DelayedRunTime, Delegate, NextWorkInfo};

/// The completion key of ScheduleWork's internal packet, which no registered handler's is (they count from
/// FIRST_HANDLER_KEY).
const WAKE_KEY: usize = 0;
/// The completion key of a watched object's signal, whose packet's overlapped pointer carries the watch's serial.
const SIGNAL_KEY: usize = 1;
const FIRST_HANDLER_KEY: usize = 2;

/// MessagePumpForIO::IOHandler: told each completion of an operation on a handle registered with it.
pub trait IoHandler {
    /// OnIOCompleted: the operation whose OVERLAPPED is `context` ended, having moved `bytes_transfered` bytes,
    /// with `error` (ERROR_SUCCESS on success).
    fn on_io_completed(&self, context: *mut OVERLAPPED, bytes_transfered: u32, error: u32);
}

/// MessagePumpForIO::IOContext: the OVERLAPPED of one operation, zeroed, at a fixed address for its life.
pub struct IoContext(Box<UnsafeCell<OVERLAPPED>>);

impl Default for IoContext {
    fn default() -> Self {
        // SAFETY: an all-zero OVERLAPPED is its documented initial state.
        IoContext(Box::new(UnsafeCell::new(unsafe { std::mem::zeroed() })))
    }
}

impl IoContext {
    /// GetOverlapped: the pointer an overlapped call takes and its completion names.
    pub fn overlapped(&self) -> *mut OVERLAPPED {
        self.0.get()
    }
}

/// What a watched object's signal runs on this thread (object_watcher.rs's Signal).
pub trait SignalTarget {
    fn on_signal(&self);
}

/// The port as other threads hold it: ScheduleWork, and a watched object's signal.
struct Port {
    handle: OwnedHandle,
    /// native_msg_scheduled_: an internal packet is queued and not yet taken.
    native_msg_scheduled: AtomicBool,
}

impl Port {
    fn raw(&self) -> HANDLE {
        self.handle.as_raw_handle() as HANDLE
    }
}

/// ScheduleWork from any thread: at most one internal packet queued at a time.
#[derive(Clone)]
pub struct WorkScheduler(Arc<Port>);

impl WorkScheduler {
    pub fn schedule_work(&self) {
        let port = &self.0;
        if port
            .native_msg_scheduled
            .compare_exchange(false, true, Ordering::Relaxed, Ordering::Relaxed)
            .is_err()
        {
            return;
        }
        // SAFETY: a live completion port; the packet carries no OVERLAPPED.
        let ok = unsafe { PostQueuedCompletionStatus(port.raw(), 0, WAKE_KEY, std::ptr::null()) };
        if ok == 0 {
            // As Chrome's: the post failed, so a later ScheduleWork tries again.
            port.native_msg_scheduled.store(false, Ordering::Relaxed);
        }
    }
}

/// A watched object's signal from any thread: one packet naming the watch's serial.
#[derive(Clone)]
pub struct SignalPoster(Arc<Port>);

impl SignalPoster {
    pub fn post_signal(&self, serial: u64) {
        let serial = usize::try_from(serial).expect("a watch serial fits a pointer");
        // SAFETY: a live completion port. The OVERLAPPED pointer is the serial, which the pump reads back as an
        // integer and never dereferences.
        let ok = unsafe {
            PostQueuedCompletionStatus(self.0.raw(), 0, SIGNAL_KEY, serial as *const OVERLAPPED)
        };
        assert!(
            ok != 0,
            "PostQueuedCompletionStatus of a watch's signal: {}",
            std::io::Error::last_os_error()
        );
    }
}

/// IOItem: one dequeued completion packet.
struct IoItem {
    key: usize,
    overlapped: *mut OVERLAPPED,
    bytes_transfered: u32,
    error: u32,
}

pub struct MessagePumpForIo {
    port: Arc<Port>,
    handlers: RefCell<BTreeMap<usize, Weak<dyn IoHandler>>>,
    next_handler_key: Cell<usize>,
    /// The watches whose signal may still arrive, by serial.
    signal_targets: RefCell<BTreeMap<u64, Weak<dyn SignalTarget>>>,
    next_serial: Cell<u64>,
    /// RunState's should_quit while Run runs, None outside it.
    should_quit: Cell<Option<bool>>,
}

impl MessagePumpForIo {
    pub fn new() -> Rc<Self> {
        // SAFETY: a new port with no file; one concurrent thread, as Chrome's.
        let port =
            unsafe { CreateIoCompletionPort(INVALID_HANDLE_VALUE, std::ptr::null_mut(), 0, 1) };
        assert!(
            !port.is_null(),
            "CreateIoCompletionPort: {}",
            std::io::Error::last_os_error()
        );
        // SAFETY: a new handle this pump owns.
        let handle = unsafe { OwnedHandle::from_raw_handle(port) };
        Rc::new(Self {
            port: Arc::new(Port {
                handle,
                native_msg_scheduled: AtomicBool::new(false),
            }),
            handlers: RefCell::default(),
            next_handler_key: Cell::new(FIRST_HANDLER_KEY),
            signal_targets: RefCell::default(),
            next_serial: Cell::new(1),
            should_quit: Cell::new(None),
        })
    }

    pub fn work_scheduler(&self) -> WorkScheduler {
        WorkScheduler(self.port.clone())
    }

    pub fn signal_poster(&self) -> SignalPoster {
        SignalPoster(self.port.clone())
    }

    /// RegisterIOHandler: the completions of `file_handle`'s overlapped operations reach `handler`, which outlives
    /// every operation it starts. False where the OS refused the association.
    ///
    /// # Safety
    /// `file_handle` is a handle the caller holds open.
    pub unsafe fn register_io_handler(
        &self,
        file_handle: HANDLE,
        handler: Weak<dyn IoHandler>,
    ) -> bool {
        let key = self.next_handler_key.get();
        // SAFETY: the caller holds `file_handle` open, and the port is this pump's.
        let port = unsafe { CreateIoCompletionPort(file_handle, self.port.raw(), key, 1) };
        if port.is_null() {
            return false;
        }
        self.next_handler_key.set(key + 1);
        self.handlers.borrow_mut().insert(key, handler);
        true
    }

    /// A new watch's serial, whose signal reaches `target` until it is removed.
    pub fn add_signal_target(&self, target: Weak<dyn SignalTarget>) -> u64 {
        let serial = self.next_serial.get();
        self.next_serial.set(serial + 1);
        self.signal_targets.borrow_mut().insert(serial, target);
        serial
    }

    /// The watch `serial` stopped: a signal of it still queued is dropped.
    pub fn remove_signal_target(&self, serial: u64) {
        let removed = self.signal_targets.borrow_mut().remove(&serial);
        assert!(
            removed.is_some(),
            "watch {serial} was added and not yet removed"
        );
    }

    /// Run: DoWork, a completion ready now, DoIdleWork when neither had work, then a wait until the next delayed
    /// work (DoRunLoop), until Quit.
    pub fn run(&self, delegate: &dyn Delegate) {
        assert!(
            self.should_quit.get().is_none(),
            "Run is not nested in this port"
        );
        self.should_quit.set(Some(false));
        let quit = || self.should_quit.get() == Some(true);
        loop {
            let next_work_info = delegate.do_work();
            let mut more_work_is_plausible = next_work_info.is_immediate();
            if quit() {
                break;
            }
            more_work_is_plausible |= self.wait_for_io_completion(0);
            if quit() {
                break;
            }
            if more_work_is_plausible {
                continue;
            }
            delegate.do_idle_work();
            if quit() {
                break;
            }
            self.wait_for_io_completion(get_sleep_timeout_ms(&next_work_info));
            if quit() {
                break;
            }
        }
        self.should_quit.set(None);
    }

    /// Quit: Run returns once the work in progress ends.
    pub fn quit(&self) {
        debug_assert!(
            self.should_quit.get().is_some(),
            "Quit() called outside of Run()"
        );
        self.should_quit.set(Some(true));
    }

    /// WaitForIOCompletion: waits up to `timeout` milliseconds (INFINITE: no limit) for one packet and handles
    /// it. Whether one arrived. Run's own step; the crate's tests call it to take one wait.
    pub(crate) fn wait_for_io_completion(&self, timeout: u32) -> bool {
        let Some(item) = self.get_io_item(timeout) else {
            return false;
        };
        if self.process_internal_io_item(&item) {
            return true;
        }
        if item.key == SIGNAL_KEY {
            let serial = item.overlapped as usize as u64;
            let target = self.signal_targets.borrow().get(&serial).cloned();
            if let Some(target) = target.and_then(|t| t.upgrade()) {
                target.on_signal();
            }
            return true;
        }
        let handler = self
            .handlers
            .borrow()
            .get(&item.key)
            .and_then(Weak::upgrade)
            .unwrap_or_else(|| {
                panic!(
                    "completion key {} names a live registered handler",
                    item.key
                )
            });
        handler.on_io_completed(item.overlapped, item.bytes_transfered, item.error);
        true
    }

    /// GetIOItem: the next packet, or None once `timeout` passed with none.
    fn get_io_item(&self, timeout: u32) -> Option<IoItem> {
        let mut bytes_transfered = 0u32;
        let mut key = 0usize;
        let mut overlapped: *mut OVERLAPPED = std::ptr::null_mut();
        // SAFETY: a live port and three writable outputs.
        let ok = unsafe {
            GetQueuedCompletionStatus(
                self.port.raw(),
                &mut bytes_transfered,
                &mut key,
                &mut overlapped,
                timeout,
            )
        };
        let error = if ok != 0 {
            ERROR_SUCCESS
        } else {
            if overlapped.is_null() {
                // Nothing in the queue, or the internal packet's (null OVERLAPPED) can never fail.
                return None;
            }
            // A packet for a failed operation: the last error is that operation's.
            // SAFETY: reads this thread's last error.
            unsafe { GetLastError() }
        };
        Some(IoItem {
            key,
            overlapped,
            bytes_transfered,
            error,
        })
    }

    /// ProcessInternalIOItem: ScheduleWork's packet, which leaves the work to DoWork.
    fn process_internal_io_item(&self, item: &IoItem) -> bool {
        if item.key == WAKE_KEY && item.overlapped.is_null() {
            debug_assert!(item.bytes_transfered == 0);
            self.port
                .native_msg_scheduled
                .store(false, Ordering::Relaxed);
            return true;
        }
        false
    }
}

/// GetSleepTimeoutMs: the milliseconds until `next_work_info`'s delayed run time, rounded up and clamped to a
/// DWORD, or INFINITE for none.
fn get_sleep_timeout_ms(next_work_info: &NextWorkInfo) -> u32 {
    match next_work_info.delayed_run_time {
        DelayedRunTime::Immediate => panic!("a pump with immediate work does not sleep"),
        DelayedRunTime::Max => INFINITE,
        DelayedRunTime::At(t) => {
            let delay: Duration = t.saturating_duration_since(next_work_info.recent_now);
            u32::try_from(delay.as_nanos().div_ceil(1_000_000)).unwrap_or(u32::MAX)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::time::Instant;

    #[test]
    #[should_panic(expected = "Quit() called outside of Run()")]
    fn quit_outside_of_run() {
        MessagePumpForIo::new().quit();
    }

    /// MessagePumpTest's QuitStopsWork on the IO pump: DoWork's Quit ends Run before any wait or idle work.
    #[test]
    fn quit_stops_work() {
        struct QuitOnce<'a> {
            pump: &'a MessagePumpForIo,
            calls: Cell<u32>,
        }
        impl Delegate for QuitOnce<'_> {
            fn do_work(&self) -> NextWorkInfo {
                self.calls.set(self.calls.get() + 1);
                self.pump.quit();
                NextWorkInfo {
                    delayed_run_time: DelayedRunTime::Immediate,
                    recent_now: Instant::now(),
                }
            }
            fn do_idle_work(&self) {
                unreachable!("Quit ends Run before idle work");
            }
        }
        let pump = MessagePumpForIo::new();
        let delegate = QuitOnce {
            pump: &pump,
            calls: Cell::new(0),
        };
        pump.run(&delegate);
        assert_eq!(delegate.calls.get(), 1);
    }

    /// ScheduleWork from another thread wakes a Run that waits with no delayed work, once.
    #[test]
    fn schedule_work_wakes_a_waiting_run() {
        struct Twice<'a> {
            pump: &'a MessagePumpForIo,
            scheduler: WorkScheduler,
            calls: Cell<u32>,
        }
        impl Delegate for Twice<'_> {
            fn do_work(&self) -> NextWorkInfo {
                self.calls.set(self.calls.get() + 1);
                match self.calls.get() {
                    1 => {
                        let s = self.scheduler.clone();
                        std::thread::spawn(move || s.schedule_work());
                    }
                    _ => self.pump.quit(),
                }
                NextWorkInfo {
                    delayed_run_time: DelayedRunTime::Max,
                    recent_now: Instant::now(),
                }
            }
            fn do_idle_work(&self) {}
        }
        let pump = MessagePumpForIo::new();
        let delegate = Twice {
            pump: &pump,
            scheduler: pump.work_scheduler(),
            calls: Cell::new(0),
        };
        pump.run(&delegate);
        assert_eq!(delegate.calls.get(), 2);
        assert!(!pump.wait_for_io_completion(0), "the wake was taken");
    }

    /// Two ScheduleWork calls before the pump takes the first queue one packet (native_msg_scheduled_).
    #[test]
    fn schedule_work_queues_one_packet() {
        let pump = MessagePumpForIo::new();
        let scheduler = pump.work_scheduler();
        scheduler.schedule_work();
        scheduler.schedule_work();
        assert!(pump.wait_for_io_completion(0));
        assert!(!pump.wait_for_io_completion(0), "one packet was queued");
    }

    /// A delayed run time bounds the wait: DoWork runs again with nothing ready, until it is reached. A wait may end
    /// before it, since the port's timeout counts system ticks, and the pump then waits for what is left.
    #[test]
    fn delayed_run_time_bounds_the_wait() {
        struct Delayed<'a> {
            pump: &'a MessagePumpForIo,
            due: Cell<Option<Instant>>,
        }
        impl Delegate for Delayed<'_> {
            fn do_work(&self) -> NextWorkInfo {
                let now = Instant::now();
                match self.due.get() {
                    None => self.due.set(Some(now + Duration::from_millis(5))),
                    Some(due) if now < due => {}
                    Some(_) => self.pump.quit(),
                }
                NextWorkInfo {
                    delayed_run_time: DelayedRunTime::At(self.due.get().expect("set above")),
                    recent_now: now,
                }
            }
            fn do_idle_work(&self) {}
        }
        let pump = MessagePumpForIo::new();
        pump.run(&Delayed {
            pump: &pump,
            due: Cell::new(None),
        });
    }

    /// GetSleepTimeoutMs rounds a partial millisecond up and reads TimeTicks::Max as INFINITE.
    #[test]
    fn sleep_timeout_rounds_up() {
        let now = Instant::now();
        let info = |delayed_run_time| NextWorkInfo {
            delayed_run_time,
            recent_now: now,
        };
        assert_eq!(get_sleep_timeout_ms(&info(DelayedRunTime::Max)), INFINITE);
        assert_eq!(
            get_sleep_timeout_ms(&info(DelayedRunTime::At(now + Duration::from_micros(1)))),
            1
        );
        assert_eq!(get_sleep_timeout_ms(&info(DelayedRunTime::At(now))), 0);
    }

    /// A signal reaches its target while its watch stands, and is dropped once the watch was removed.
    #[test]
    fn a_signal_reaches_its_target_until_removed() {
        struct Count(Cell<u32>);
        impl SignalTarget for Count {
            fn on_signal(&self) {
                self.0.set(self.0.get() + 1);
            }
        }
        let pump = MessagePumpForIo::new();
        let target: Rc<Count> = Rc::new(Count(Cell::new(0)));
        let weak: Weak<dyn SignalTarget> = Rc::downgrade(&target) as _;
        let serial = pump.add_signal_target(weak);
        let poster = pump.signal_poster();
        std::thread::spawn(move || poster.post_signal(serial))
            .join()
            .expect("the posting thread ends");
        assert!(pump.wait_for_io_completion(INFINITE));
        assert_eq!(target.0.get(), 1);
        pump.signal_poster().post_signal(serial);
        pump.remove_signal_target(serial);
        assert!(pump.wait_for_io_completion(INFINITE));
        assert_eq!(target.0.get(), 1, "a stopped watch's signal is dropped");
    }

    /// RegisterIOHandler: an overlapped read on a registered pipe end completes on the handler, with its
    /// OVERLAPPED and byte count.
    #[test]
    fn a_registered_handle_completes_on_its_handler() {
        use windows_sys::Win32::Foundation::{ERROR_IO_PENDING, GENERIC_WRITE};
        use windows_sys::Win32::Storage::FileSystem::{
            CreateFileW, FILE_FLAG_OVERLAPPED, OPEN_EXISTING, PIPE_ACCESS_INBOUND, ReadFile,
        };
        use windows_sys::Win32::System::Pipes::{CreateNamedPipeW, PIPE_TYPE_BYTE, PIPE_WAIT};

        struct Read {
            context: IoContext,
            done: Cell<Option<(u32, u32)>>,
        }
        impl IoHandler for Read {
            fn on_io_completed(&self, context: *mut OVERLAPPED, bytes: u32, error: u32) {
                assert_eq!(context, self.context.overlapped());
                self.done.set(Some((bytes, error)));
            }
        }
        let name: Vec<u16> = format!(r"\\.\pipe\apiclient-pump-{}", std::process::id())
            .encode_utf16()
            .chain(Some(0))
            .collect();
        // SAFETY: a NUL-terminated name and no security attributes.
        let server = unsafe {
            CreateNamedPipeW(
                name.as_ptr(),
                PIPE_ACCESS_INBOUND | FILE_FLAG_OVERLAPPED,
                PIPE_TYPE_BYTE | PIPE_WAIT,
                1,
                64,
                64,
                0,
                std::ptr::null(),
            )
        };
        assert!(
            server != INVALID_HANDLE_VALUE,
            "CreateNamedPipeW: {}",
            std::io::Error::last_os_error()
        );
        // SAFETY: a new handle this test owns.
        let server = unsafe { OwnedHandle::from_raw_handle(server) };
        // SAFETY: a NUL-terminated name of the pipe made above.
        let client = unsafe {
            CreateFileW(
                name.as_ptr(),
                GENERIC_WRITE,
                0,
                std::ptr::null(),
                OPEN_EXISTING,
                0,
                std::ptr::null_mut(),
            )
        };
        assert!(
            client != INVALID_HANDLE_VALUE,
            "CreateFileW: {}",
            std::io::Error::last_os_error()
        );
        // SAFETY: a new handle this test owns.
        let client = unsafe { OwnedHandle::from_raw_handle(client) };

        let pump = MessagePumpForIo::new();
        let handler = Rc::new(Read {
            context: IoContext::default(),
            done: Cell::new(None),
        });
        let weak: Weak<dyn IoHandler> = Rc::downgrade(&handler) as _;
        // SAFETY: `server` is open for the test's length.
        assert!(unsafe { pump.register_io_handler(server.as_raw_handle() as HANDLE, weak) });
        let mut buf = [0u8; 8];
        // SAFETY: `buf` and the context's OVERLAPPED outlive the operation, which completes below.
        let ok = unsafe {
            ReadFile(
                server.as_raw_handle() as HANDLE,
                buf.as_mut_ptr(),
                8,
                std::ptr::null_mut(),
                handler.context.overlapped(),
            )
        };
        // SAFETY: reads this thread's last error.
        assert!(ok != 0 || unsafe { GetLastError() } == ERROR_IO_PENDING);
        std::fs::File::from(client)
            .write_all(b"abc")
            .expect("the client writes");
        assert!(pump.wait_for_io_completion(INFINITE));
        assert_eq!(handler.done.get(), Some((3, ERROR_SUCCESS)));
        assert_eq!(&buf[..3], b"abc");
    }
}
