//! Chromium base/message_loop/message_pump_kqueue.cc at 159.0.8154.112, the IO pump Chrome's network service runs
//! on macOS: one kqueue over the descriptors its watchers registered (EVFILT_READ and EVFILT_WRITE, EV_ONESHOT
//! for a one-shot watch), a Mach receive right that ScheduleWork sends an empty message to from any thread
//! (EVFILT_MACHPORT receiving it inside kevent64), and one EVFILT_TIMER for the delegate's next delayed run time.
//! Run alternates a non-blocking kevent64 and DoWork, then DoIdleWork and a blocking kevent64.
//!
//! Not ported: WatchMachReceivePort, whose Mach ports the network process does not watch; kTimerSlackMac's timer
//! leeway and kAlignWakeUps, both FEATURE_DISABLED_BY_DEFAULT in base/task/task_features.cc at the tag; the
//! autorelease pool, which only Objective-C code fills; the wakeup counter and the delegate's work-item,
//! native-work and BeforeWait hooks, which feed tracing and metrics; and a nested Run.

use std::cell::{Cell, RefCell, UnsafeCell};
use std::collections::BTreeMap;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::rc::{Rc, Weak};
use std::sync::Arc;
use std::time::Instant;

use super::message_pump::{DelayedRunTime, Delegate, NextWorkInfo};
pub use super::watchable_io_message_pump_posix::{
    FdWatcher, WATCH_READ, WATCH_READ_WRITE, WATCH_WRITE,
};

/// <mach/port.h>'s MACH_PORT_RIGHT_RECEIVE.
const MACH_PORT_RIGHT_RECEIVE: u32 = 1;
/// <mach/message.h>'s MACH_MSG_TYPE_MAKE_SEND_ONCE; MACH_MSGH_BITS_REMOTE(bits) is `bits` under a mask it fits.
const MACH_MSG_TYPE_MAKE_SEND_ONCE: u32 = 21;
/// <mach/message.h>'s MACH_SEND_MSG and MACH_RCV_MSG.
const MACH_SEND_MSG: i32 = 0x0000_0001;
const MACH_RCV_MSG: u32 = 0x0000_0002;
/// <mach/message.h>'s MACH_SEND_NO_BUFFER and MACH_MSG_IPC_SPACE.
const MACH_SEND_NO_BUFFER: i32 = 0x1000_000d;
const MACH_MSG_IPC_SPACE: i32 = 0x0000_2000;
const KERN_SUCCESS: libc::kern_return_t = 0;

/// <mach/message.h>'s mach_msg_header_t.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct MachMsgHeader {
    msgh_bits: u32,
    msgh_size: u32,
    msgh_remote_port: libc::mach_port_t,
    msgh_local_port: libc::mach_port_t,
    msgh_voucher_port: libc::mach_port_t,
    msgh_id: i32,
}

/// <mach/message.h>'s mach_msg_empty_rcv_t: a header and its trailer, which a received empty message fills.
#[repr(C)]
#[derive(Default)]
struct MachMsgEmptyRcv {
    header: MachMsgHeader,
    msgh_trailer_type: u32,
    msgh_trailer_size: u32,
}

// What libSystem exports, as <mach/mach_init.h>, <mach/mach_port.h> and <mach/message.h> declare it. libc's own
// mach_task_self is deprecated.
unsafe extern "C" {
    /// This task's port, which mach_init.h's mach_task_self() names; libSystem sets it before main and never again.
    safe static mach_task_self_: libc::mach_port_t;
    fn mach_port_allocate(
        task: libc::mach_port_t,
        right: u32,
        name: *mut libc::mach_port_t,
    ) -> libc::kern_return_t;
    fn mach_port_mod_refs(
        task: libc::mach_port_t,
        name: libc::mach_port_t,
        right: u32,
        delta: i32,
    ) -> libc::kern_return_t;
    fn mach_msg(
        msg: *mut MachMsgHeader,
        option: i32,
        send_size: u32,
        rcv_size: u32,
        rcv_name: libc::mach_port_t,
        timeout: u32,
        notify: libc::mach_port_t,
    ) -> i32;
    fn mach_msg_destroy(msg: *mut MachMsgHeader);
}

/// ScopedMachReceiveRight: the wakeup port's receive right, given up when the last holder drops it.
struct WakeupPort(libc::mach_port_t);

impl Drop for WakeupPort {
    fn drop(&mut self) {
        // SAFETY: a receive right this process allocated and holds once.
        let kr =
            unsafe { mach_port_mod_refs(mach_task_self_, self.0, MACH_PORT_RIGHT_RECEIVE, -1) };
        debug_assert!(kr == KERN_SUCCESS, "mach_port_mod_refs: {kr:#x}");
    }
}

/// ScheduleWork from any thread: an empty message to the wakeup port, which the pump's kevent64 receives.
#[derive(Clone)]
pub struct WorkScheduler(Arc<WakeupPort>);

impl WorkScheduler {
    pub fn schedule_work(&self) {
        let size = u32::try_from(size_of::<MachMsgHeader>()).expect("a header's size fits");
        let mut message = MachMsgHeader {
            msgh_bits: MACH_MSG_TYPE_MAKE_SEND_ONCE,
            msgh_size: size,
            msgh_remote_port: self.0.0,
            ..Default::default()
        };
        // SAFETY: a header-only message of the size it states, sent with no timeout and no receive half
        // (mach_msg_send).
        let kr = unsafe { mach_msg(&mut message, MACH_SEND_MSG, size, 0, 0, 0, 0) };
        if kr != KERN_SUCCESS {
            // A full queue means a wakeup is already pending; the kernel hands back the send-once right, which is
            // destroyed so it does not leak.
            debug_assert!(
                kr & !MACH_MSG_IPC_SPACE == MACH_SEND_NO_BUFFER,
                "mach_msg_send: {kr:#x}"
            );
            // SAFETY: the message the failed send returned.
            unsafe { mach_msg_destroy(&mut message) };
        }
    }
}

/// The state an FdWatchController shares with the pump's registrations.
struct ControllerState {
    fd: Cell<RawFd>,
    mode: Cell<i32>,
    watcher: RefCell<Option<Weak<dyn FdWatcher>>>,
    pump: RefCell<Weak<MessagePumpKqueue>>,
}

/// MessagePumpKqueue::FdWatchController. Dropping it stops its watch.
pub struct FdWatchController(Rc<ControllerState>);

impl Default for FdWatchController {
    fn default() -> Self {
        Self::new()
    }
}

impl FdWatchController {
    pub fn new() -> Self {
        Self(Rc::new(ControllerState {
            fd: Cell::new(-1),
            mode: Cell::new(0),
            watcher: RefCell::new(None),
            pump: RefCell::new(Weak::new()),
        }))
    }

    /// StopWatchingFileDescriptor: the watch's events are deleted and the watcher let go; safe at any time.
    pub fn stop_watching_file_descriptor(&self) -> bool {
        let pump = self.0.pump.borrow().upgrade();
        match pump {
            Some(pump) => pump.stop_watching_file_descriptor(&self.0),
            None => true,
        }
    }
}

impl Drop for FdWatchController {
    fn drop(&mut self) {
        self.stop_watching_file_descriptor();
    }
}

impl ControllerState {
    /// Reset.
    fn reset(&self) {
        self.fd.set(-1);
        self.mode.set(0);
        *self.watcher.borrow_mut() = None;
        *self.pump.borrow_mut() = Weak::new();
    }
}

/// A kevent64_s of `filter` on `ident`, its other members zero.
fn event(ident: u64, filter: i16, flags: u16) -> libc::kevent64_s {
    libc::kevent64_s {
        ident,
        filter,
        flags,
        fflags: 0,
        data: 0,
        udata: 0,
        ext: [0, 0],
    }
}

pub struct MessagePumpKqueue {
    this: Weak<MessagePumpKqueue>,
    kqueue: OwnedFd,
    wakeup: Arc<WakeupPort>,
    /// The buffer the wakeup port's messages are received into, at a fixed address for the pump's life: only the
    /// kernel writes it and nothing reads it.
    _wakeup_buffer: Box<UnsafeCell<MachMsgEmptyRcv>>,
    /// fd_controllers_: the controller of each registered event, by the udata it carries.
    fd_controllers: RefCell<BTreeMap<u64, Rc<ControllerState>>>,
    next_udata: Cell<u64>,
    /// The events registered in the kqueue, the wakeup port's among them; the receive buffer is at least as long.
    event_count: Cell<usize>,
    /// The wakeup timer's time, None for TimeTicks::Max (no timer).
    scheduled_wakeup_time: Cell<Option<Instant>>,
    /// keep_running_ while Run runs, None outside it.
    keep_running: Cell<Option<bool>>,
}

/// kevent64 with no timeout, retried while a signal interrupts it (HANDLE_EINTR).
fn kevent64(
    kq: RawFd,
    changes: &[libc::kevent64_s],
    events: &mut [libc::kevent64_s],
    flags: u32,
) -> libc::c_int {
    loop {
        // SAFETY: a live kqueue and two buffers of the lengths given.
        let rv = unsafe {
            libc::kevent64(
                kq,
                changes.as_ptr(),
                libc::c_int::try_from(changes.len()).expect("a change list's length fits"),
                events.as_mut_ptr(),
                libc::c_int::try_from(events.len()).expect("an event list's length fits"),
                flags,
                std::ptr::null(),
            )
        };
        if rv >= 0 || std::io::Error::last_os_error().raw_os_error() != Some(libc::EINTR) {
            return rv;
        }
    }
}

impl MessagePumpKqueue {
    pub fn new() -> Rc<Self> {
        // SAFETY: no arguments.
        let kq = unsafe { libc::kqueue() };
        assert!(kq >= 0, "kqueue: {}", std::io::Error::last_os_error());
        // SAFETY: a new descriptor this pump owns.
        let kqueue = unsafe { OwnedFd::from_raw_fd(kq) };
        let mut port: libc::mach_port_t = 0;
        // SAFETY: this task's name and a writable port name.
        let kr = unsafe { mach_port_allocate(mach_task_self_, MACH_PORT_RIGHT_RECEIVE, &mut port) };
        assert!(kr == KERN_SUCCESS, "mach_port_allocate: {kr:#x}");
        let wakeup_buffer = Box::new(UnsafeCell::new(MachMsgEmptyRcv::default()));
        // The wakeup message is received as part of kevent64, into the buffer ext names.
        let mut wake = event(u64::from(port), libc::EVFILT_MACHPORT, libc::EV_ADD);
        wake.fflags = MACH_RCV_MSG;
        wake.ext = [
            wakeup_buffer.get() as usize as u64,
            u64::try_from(size_of::<MachMsgEmptyRcv>()).expect("a buffer's size fits"),
        ];
        let rv = kevent64(kqueue.as_raw_fd(), &[wake], &mut [], 0);
        assert!(rv == 0, "kevent64: {}", std::io::Error::last_os_error());
        Rc::new_cyclic(|this| Self {
            this: this.clone(),
            kqueue,
            wakeup: Arc::new(WakeupPort(port)),
            _wakeup_buffer: wakeup_buffer,
            fd_controllers: RefCell::default(),
            next_udata: Cell::new(1),
            event_count: Cell::new(1),
            scheduled_wakeup_time: Cell::new(None),
            keep_running: Cell::new(None),
        })
    }

    pub fn work_scheduler(&self) -> WorkScheduler {
        WorkScheduler(self.wakeup.clone())
    }

    /// Run: a non-blocking pass over the kqueue and DoWork; with neither finding work, DoIdleWork and a wait
    /// until the next delayed work; until Quit.
    pub fn run(&self, delegate: &dyn Delegate) {
        assert!(
            self.keep_running.get().is_none(),
            "Run is not nested in this port"
        );
        self.keep_running.set(Some(true));
        let keep_running = || self.keep_running.get() == Some(true);
        while keep_running() {
            let mut do_more_work = self.do_internal_work(None);
            if !keep_running() {
                break;
            }
            let next_work_info = delegate.do_work();
            do_more_work |= next_work_info.is_immediate();
            if !keep_running() {
                break;
            }
            if do_more_work {
                continue;
            }
            delegate.do_idle_work();
            if !keep_running() {
                break;
            }
            self.do_internal_work(Some(&next_work_info));
        }
        self.keep_running.set(None);
    }

    /// Quit: Run returns once the work in progress ends; its wait is woken.
    pub fn quit(&self) {
        debug_assert!(
            self.keep_running.get().is_some(),
            "Quit() called outside of Run()"
        );
        self.keep_running.set(Some(false));
        self.work_scheduler().schedule_work();
    }

    /// WatchFileDescriptor: `watcher` is told when `fd` can be read or written as `mode` asks, on every such
    /// event while `persistent`, else once. False where the controller watches another descriptor or the kqueue
    /// refused the events.
    pub fn watch_file_descriptor(
        &self,
        fd: RawFd,
        persistent: bool,
        mode: i32,
        controller: &FdWatchController,
        watcher: Weak<dyn FdWatcher>,
    ) -> bool {
        assert!(fd >= 0, "a watched descriptor is open");
        assert!(
            mode & WATCH_READ_WRITE != 0,
            "a watch asks to read or write"
        );
        let state = &controller.0;
        if state.fd.get() != -1 && state.fd.get() != fd {
            return false;
        }
        self.stop_watching_file_descriptor(state);
        let flags = libc::EV_ADD | if persistent { 0 } else { libc::EV_ONESHOT };
        let ident = u64::try_from(fd).expect("a watched descriptor is non-negative");
        let mut events = Vec::new();
        let mut added = Vec::new();
        for (bit, filter) in [
            (WATCH_READ, libc::EVFILT_READ),
            (WATCH_WRITE, libc::EVFILT_WRITE),
        ] {
            if mode & bit != 0 {
                let udata = self.next_udata.get();
                self.next_udata.set(udata + 1);
                self.fd_controllers
                    .borrow_mut()
                    .insert(udata, state.clone());
                added.push(udata);
                let mut e = event(ident, filter, flags);
                e.udata = udata;
                events.push(e);
            }
        }
        if kevent64(self.kqueue.as_raw_fd(), &events, &mut [], 0) < 0 {
            for udata in added {
                self.fd_controllers.borrow_mut().remove(&udata);
            }
            return false;
        }
        self.event_count.set(self.event_count.get() + events.len());
        state.fd.set(fd);
        state.mode.set(mode);
        *state.watcher.borrow_mut() = Some(watcher);
        *state.pump.borrow_mut() = self.this.clone();
        true
    }

    /// StopWatchingFileDescriptor: the controller's events deleted from the kqueue and from fd_controllers_.
    fn stop_watching_file_descriptor(&self, state: &Rc<ControllerState>) -> bool {
        let (fd, mode) = (state.fd.get(), state.mode.get());
        state.reset();
        if fd < 0 {
            return true;
        }
        let ident = u64::try_from(fd).expect("a watched descriptor is non-negative");
        let mut events = Vec::new();
        if mode & WATCH_READ != 0 {
            events.push(event(ident, libc::EVFILT_READ, libc::EV_DELETE));
        }
        if mode & WATCH_WRITE != 0 {
            events.push(event(ident, libc::EVFILT_WRITE, libc::EV_DELETE));
        }
        let rv = kevent64(self.kqueue.as_raw_fd(), &events, &mut [], 0);
        self.fd_controllers
            .borrow_mut()
            .retain(|_, c| !Rc::ptr_eq(c, state));
        self.event_count.set(self.event_count.get() - events.len());
        rv >= 0
    }

    /// DoInternalWork: the kqueue's ready events, at once (`next_work_info` None) or waiting until the next
    /// delayed work, its timer set first; whether any was work. Run's own step; the crate's tests call it to take
    /// one pass.
    pub(crate) fn do_internal_work(&self, next_work_info: Option<&NextWorkInfo>) -> bool {
        let mut events = vec![event(0, 0, 0); self.event_count.get()];
        let flags = match next_work_info {
            None => libc::KEVENT_FLAG_IMMEDIATE,
            Some(info) => {
                self.maybe_update_wakeup_timer(match info.delayed_run_time {
                    DelayedRunTime::Immediate => panic!("a pump with immediate work does not wait"),
                    DelayedRunTime::At(t) => Some(t),
                    DelayedRunTime::Max => None,
                });
                0
            }
        };
        let rv = kevent64(self.kqueue.as_raw_fd(), &[], &mut events, flags);
        assert!(rv >= 0, "kevent64: {}", std::io::Error::last_os_error());
        if rv == 0 {
            return false;
        }
        let count = usize::try_from(rv).expect("a positive count");
        self.process_events(&events[..count])
    }

    /// ProcessEvents: each ready descriptor's watcher told, the wakeup message taken, the timer's firing noted.
    fn process_events(&self, events: &[libc::kevent64_s]) -> bool {
        let mut did_work = false;
        for e in events {
            if e.filter == libc::EVFILT_READ || e.filter == libc::EVFILT_WRITE {
                did_work = true;
                let controller = self.fd_controllers.borrow().get(&e.udata).cloned();
                // A controller another callout removed before this event was handled is skipped.
                let Some(controller) = controller else {
                    continue;
                };
                let watcher = controller.watcher.borrow().as_ref().and_then(Weak::upgrade);
                if e.flags & libc::EV_ONESHOT != 0 {
                    // A one-shot event is gone from the kqueue, so the controller stops tracking it.
                    controller.reset();
                    self.fd_controllers.borrow_mut().remove(&e.udata);
                    self.event_count.set(self.event_count.get() - 1);
                }
                if let Some(watcher) = watcher {
                    let fd = RawFd::try_from(e.ident).expect("a watched descriptor fits an int");
                    if e.filter == libc::EVFILT_READ {
                        watcher.on_file_can_read_without_blocking(fd);
                    } else {
                        watcher.on_file_can_write_without_blocking(fd);
                    }
                }
            } else if e.filter == libc::EVFILT_MACHPORT {
                assert!(
                    e.ident == u64::from(self.wakeup.0),
                    "the wakeup port is the only Mach port watched"
                );
                // The wakeup only wakes the pump; it is not work.
            } else if e.filter == libc::EVFILT_TIMER {
                debug_assert!(
                    self.scheduled_wakeup_time
                        .get()
                        .is_some_and(|t| t <= Instant::now()),
                    "the wakeup timer fires at or after its time"
                );
                self.scheduled_wakeup_time.set(None);
                self.event_count.set(self.event_count.get() - 1);
            } else {
                panic!("an unexpected event of filter {}", e.filter);
            }
        }
        did_work
    }

    /// MaybeUpdateWakeupTimer: the one EVFILT_TIMER set to `wakeup_time` (one-shot, in microseconds from now),
    /// or deleted for None.
    fn maybe_update_wakeup_timer(&self, wakeup_time: Option<Instant>) {
        let scheduled = self.scheduled_wakeup_time.get();
        if wakeup_time == scheduled {
            return;
        }
        match wakeup_time {
            None => {
                let timer = event(0, libc::EVFILT_TIMER, libc::EV_DELETE);
                let rv = kevent64(self.kqueue.as_raw_fd(), &[timer], &mut [], 0);
                assert!(
                    rv == 0,
                    "kevent64, delete timer: {}",
                    std::io::Error::last_os_error()
                );
                self.event_count.set(self.event_count.get() - 1);
            }
            Some(t) => {
                let mut timer = event(0, libc::EVFILT_TIMER, libc::EV_ADD | libc::EV_ONESHOT);
                timer.fflags = libc::NOTE_USECONDS;
                // From now rather than recent_now, so the wait never undersleeps; a time past is due at once.
                let now = Instant::now();
                timer.data = if t >= now {
                    i64::try_from((t - now).as_micros()).unwrap_or(i64::MAX)
                } else {
                    -i64::try_from((now - t).as_micros()).unwrap_or(i64::MAX)
                };
                let rv = kevent64(self.kqueue.as_raw_fd(), &[timer], &mut [], 0);
                assert!(
                    rv == 0,
                    "kevent64, set timer: {}",
                    std::io::Error::last_os_error()
                );
                if scheduled.is_none() {
                    self.event_count.set(self.event_count.get() + 1);
                }
            }
        }
        self.scheduled_wakeup_time.set(wakeup_time);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::os::unix::net::UnixStream;
    use std::time::Duration;

    /// A socket pair, the receiver non-blocking.
    fn pair() -> (UnixStream, UnixStream) {
        let (receiver, sender) = UnixStream::pair().expect("socketpair");
        receiver.set_nonblocking(true).expect("non-blocking");
        (receiver, sender)
    }

    struct Counts {
        reads: Cell<u32>,
        writes: Cell<u32>,
    }

    impl FdWatcher for Counts {
        fn on_file_can_read_without_blocking(&self, _: RawFd) {
            self.reads.set(self.reads.get() + 1);
        }
        fn on_file_can_write_without_blocking(&self, _: RawFd) {
            self.writes.set(self.writes.get() + 1);
        }
    }

    fn counts() -> Rc<Counts> {
        Rc::new(Counts {
            reads: Cell::new(0),
            writes: Cell::new(0),
        })
    }

    #[test]
    #[should_panic(expected = "Quit() called outside of Run()")]
    fn quit_outside_of_run() {
        MessagePumpKqueue::new().quit();
    }

    /// A persistent read watch is told on each pass while bytes wait; a one-shot one once, and its controller
    /// then watches nothing.
    #[test]
    fn persistent_and_one_shot_reads() {
        let pump = MessagePumpKqueue::new();
        let (receiver, mut sender) = pair();
        sender.write_all(b"x").expect("the sender writes");
        let persistent = counts();
        let controller = FdWatchController::new();
        let weak: Weak<dyn FdWatcher> = Rc::downgrade(&persistent) as _;
        assert!(pump.watch_file_descriptor(
            receiver.as_raw_fd(),
            true,
            WATCH_READ,
            &controller,
            weak
        ));
        assert!(pump.do_internal_work(None));
        assert!(pump.do_internal_work(None));
        assert_eq!(persistent.reads.get(), 2);
        assert!(controller.stop_watching_file_descriptor());
        assert!(
            !pump.do_internal_work(None),
            "a stopped watch tells nothing"
        );

        let once = counts();
        let weak: Weak<dyn FdWatcher> = Rc::downgrade(&once) as _;
        assert!(pump.watch_file_descriptor(
            receiver.as_raw_fd(),
            false,
            WATCH_READ,
            &controller,
            weak
        ));
        assert!(pump.do_internal_work(None));
        assert!(!pump.do_internal_work(None));
        assert_eq!(once.reads.get(), 1);
        assert_eq!(controller.0.fd.get(), -1, "a fired one-shot watch is reset");
        assert_eq!(
            pump.event_count.get(),
            1,
            "only the wakeup port stays registered"
        );
    }

    /// A read-and-write watch is told of both, and a dropped controller's events are gone.
    #[test]
    fn read_write_and_drop() {
        let pump = MessagePumpKqueue::new();
        let (receiver, mut sender) = pair();
        sender.write_all(b"x").expect("the sender writes");
        let both = counts();
        {
            let controller = FdWatchController::new();
            let weak: Weak<dyn FdWatcher> = Rc::downgrade(&both) as _;
            assert!(pump.watch_file_descriptor(
                receiver.as_raw_fd(),
                true,
                WATCH_READ_WRITE,
                &controller,
                weak
            ));
            assert!(pump.do_internal_work(None));
            assert_eq!((both.reads.get(), both.writes.get()), (1, 1));
        }
        assert!(
            !pump.do_internal_work(None),
            "a dropped controller's events are deleted"
        );
        assert_eq!(pump.event_count.get(), 1);
    }

    /// ScheduleWork from another thread wakes a Run that waits with no delayed work.
    #[test]
    fn schedule_work_wakes_a_waiting_run() {
        struct Twice<'a> {
            pump: &'a MessagePumpKqueue,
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
        let pump = MessagePumpKqueue::new();
        let delegate = Twice {
            pump: &pump,
            scheduler: pump.work_scheduler(),
            calls: Cell::new(0),
        };
        pump.run(&delegate);
        assert_eq!(delegate.calls.get(), 2);
    }

    /// A delayed run time bounds the wait: DoWork runs again once it is reached, with nothing ready.
    #[test]
    fn delayed_run_time_bounds_the_wait() {
        struct Delayed<'a> {
            pump: &'a MessagePumpKqueue,
            due: Cell<Option<Instant>>,
        }
        impl Delegate for Delayed<'_> {
            fn do_work(&self) -> NextWorkInfo {
                let now = Instant::now();
                match self.due.get() {
                    None => self.due.set(Some(now + Duration::from_millis(5))),
                    Some(due) => {
                        assert!(now >= due, "the wait lasted to the delayed run time");
                        self.pump.quit();
                    }
                }
                NextWorkInfo {
                    delayed_run_time: DelayedRunTime::At(self.due.get().expect("set above")),
                    recent_now: now,
                }
            }
            fn do_idle_work(&self) {}
        }
        let pump = MessagePumpKqueue::new();
        pump.run(&Delayed {
            pump: &pump,
            due: Cell::new(None),
        });
    }
}
