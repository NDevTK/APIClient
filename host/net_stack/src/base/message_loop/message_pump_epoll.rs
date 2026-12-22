//! Chromium base/message_loop/message_pump_epoll.cc at 159.0.8154.112, the IO pump Chrome's network service runs on
//! Linux: one epoll(7) set over the descriptors its watchers registered (WatchFileDescriptor, persistent or
//! EPOLLONESHOT), and an eventfd that ScheduleWork writes from any thread. Run alternates its delegate's DoWork with
//! waits whose timeout is the delegate's next delayed run time.
//!
//! Not ported: kUsePollForMessagePumpEpoll's poll(2) path and kBatchNativeEventsInMessagePumpEpoll's batching, both
//! disabled by default; the periodic histogram; the delegate's work-item, native-work and BeforeWait hooks, which
//! feed ThreadController's tracing and metrics; and a nested Run, which only RunLoop's nesting makes.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::rc::{Rc, Weak};
use std::sync::Arc;
use std::time::Duration;

use super::message_pump::Delegate;
pub use super::watchable_io_message_pump_posix::{
    FdWatcher, WATCH_READ, WATCH_READ_WRITE, WATCH_WRITE,
};

/// The epoll data of the wake event's registration, which no descriptor's is (a descriptor is a non-negative int).
const WAKE_KEY: u64 = u64::MAX;

/// InterestParams.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct InterestParams {
    fd: RawFd,
    read: bool,
    write: bool,
    one_shot: bool,
}

/// Interest: one controller's interest in a descriptor, which takes part in waits while active.
struct Interest {
    controller: Rc<ControllerState>,
    params: InterestParams,
    active: Cell<bool>,
}

/// The state an FdWatchController shares with the interests it made.
struct ControllerState {
    watcher: RefCell<Option<Weak<dyn FdWatcher>>>,
    pump: RefCell<Weak<MessagePumpEpoll>>,
    interest: RefCell<Option<Rc<Interest>>>,
    /// The FdWatchController was dropped, its was_destroyed_ flag.
    destroyed: Cell<bool>,
}

/// MessagePumpEpoll::FdWatchController. Dropping it stops its watch.
pub struct FdWatchController(Rc<ControllerState>);

impl Default for FdWatchController {
    fn default() -> Self {
        Self::new()
    }
}

impl FdWatchController {
    pub fn new() -> Self {
        Self(Rc::new(ControllerState {
            watcher: RefCell::new(None),
            pump: RefCell::new(Weak::new()),
            interest: RefCell::new(None),
            destroyed: Cell::new(false),
        }))
    }

    /// StopWatchingFileDescriptor: the watcher is let go and the interest unregistered; safe at any time.
    pub fn stop_watching_file_descriptor(&self) {
        stop_watching(&self.0);
    }
}

fn stop_watching(state: &Rc<ControllerState>) {
    *state.watcher.borrow_mut() = None;
    let pump = state.pump.replace(Weak::new()).upgrade();
    let interest = state.interest.borrow_mut().take();
    if let (Some(pump), Some(interest)) = (pump, interest) {
        pump.unregister_interest(&interest);
    }
}

impl Drop for FdWatchController {
    fn drop(&mut self) {
        stop_watching(&self.0);
        debug_assert!(!self.0.destroyed.get(), "a controller is dropped once");
        self.0.destroyed.set(true);
    }
}

impl ControllerState {
    fn watcher(&self) -> Option<Rc<dyn FdWatcher>> {
        self.watcher.borrow().as_ref().and_then(Weak::upgrade)
    }

    /// OnFdReadable: a watch stopped by the write half of the same event is not called.
    fn on_fd_readable(&self, fd: RawFd) {
        if let Some(watcher) = self.watcher() {
            watcher.on_file_can_read_without_blocking(fd);
        }
    }

    fn on_fd_writable(&self, fd: RawFd) {
        let watcher = self.watcher();
        debug_assert!(
            watcher.is_some(),
            "a writable event reaches a watching controller"
        );
        if let Some(watcher) = watcher {
            watcher.on_file_can_write_without_blocking(fd);
        }
    }
}

/// EpollEventEntry: a descriptor's interests and what is registered for it.
struct EpollEventEntry {
    fd: RawFd,
    registered_events: Cell<u32>,
    interests: RefCell<Vec<Rc<Interest>>>,
    stopped: Cell<bool>,
    /// Erased from the pump's entries, which in Chrome destroys it and voids its event in a dispatch in progress.
    erased: Cell<bool>,
}

impl EpollEventEntry {
    /// ComputeActiveEvents: EPOLLIN and EPOLLOUT of the active interests, EPOLLONESHOT when all are one-shot.
    fn compute_active_events(&self) -> u32 {
        let mut events = 0u32;
        let mut one_shot = true;
        for interest in self.interests.borrow().iter() {
            if !interest.active.get() {
                continue;
            }
            let p = interest.params;
            events |= if p.read { libc::EPOLLIN as u32 } else { 0 }
                | if p.write { libc::EPOLLOUT as u32 } else { 0 };
            one_shot &= p.one_shot;
        }
        if events != 0 && one_shot {
            return events | libc::EPOLLONESHOT as u32;
        }
        events
    }
}

/// ScheduleWork from any thread: one write to the pump's eventfd.
#[derive(Clone)]
pub struct WorkScheduler(Arc<OwnedFd>);

impl WorkScheduler {
    pub fn schedule_work(&self) {
        let value: u64 = 1;
        // SAFETY: an eventfd this handle holds open, and an 8-byte value.
        let n = unsafe { libc::write(self.0.as_raw_fd(), (&raw const value).cast(), 8) };
        // EAGAIN means the counter would overflow, so it is non-zero and the wait still wakes.
        debug_assert!(
            n == 8 || std::io::Error::last_os_error().raw_os_error() == Some(libc::EAGAIN),
            "the wake event takes the write: {}",
            std::io::Error::last_os_error()
        );
    }
}

pub struct MessagePumpEpoll {
    this: Weak<MessagePumpEpoll>,
    epoll: OwnedFd,
    wake_event: Arc<OwnedFd>,
    entries: RefCell<BTreeMap<RawFd, Rc<EpollEventEntry>>>,
    /// RunState's should_quit while Run runs, None outside it.
    should_quit: Cell<Option<bool>>,
}

impl MessagePumpEpoll {
    pub fn new() -> Rc<Self> {
        // SAFETY: integer arguments only.
        let epoll = unsafe { libc::epoll_create1(0) };
        assert!(
            epoll >= 0,
            "epoll_create1: {}",
            std::io::Error::last_os_error()
        );
        // SAFETY: integer arguments only.
        let wake = unsafe { libc::eventfd(0, libc::EFD_NONBLOCK) };
        assert!(wake >= 0, "eventfd: {}", std::io::Error::last_os_error());
        // SAFETY: two new descriptors this pump owns.
        let (epoll, wake_event) = unsafe {
            (
                OwnedFd::from_raw_fd(epoll),
                Arc::new(OwnedFd::from_raw_fd(wake)),
            )
        };
        let mut event = libc::epoll_event {
            events: libc::EPOLLIN as u32,
            u64: WAKE_KEY,
        };
        // SAFETY: a live epoll set, a live eventfd and an initialized event.
        let rv = unsafe {
            libc::epoll_ctl(
                epoll.as_raw_fd(),
                libc::EPOLL_CTL_ADD,
                wake_event.as_raw_fd(),
                &mut event,
            )
        };
        assert!(rv == 0, "epoll_ctl: {}", std::io::Error::last_os_error());
        Rc::new_cyclic(|this| Self {
            this: this.clone(),
            epoll,
            wake_event,
            entries: RefCell::new(BTreeMap::new()),
            should_quit: Cell::new(None),
        })
    }

    pub fn work_scheduler(&self) -> WorkScheduler {
        WorkScheduler(self.wake_event.clone())
    }

    /// WatchFileDescriptor: `watcher` is told when `fd` can be read or written as `mode` asks, on every such
    /// event while `persistent`, else once until it is watched again. A controller's new interest replaces its
    /// previous one.
    pub fn watch_file_descriptor(
        &self,
        fd: RawFd,
        persistent: bool,
        mode: i32,
        controller: &FdWatchController,
        watcher: Weak<dyn FdWatcher>,
    ) -> bool {
        assert!(fd >= 0, "a watched descriptor is open");
        let params = InterestParams {
            fd,
            read: mode == WATCH_READ || mode == WATCH_READ_WRITE,
            write: mode == WATCH_WRITE || mode == WATCH_READ_WRITE,
            one_shot: !persistent,
        };
        let state = &controller.0;
        let (entry, is_new_fd_entry) = {
            let mut entries = self.entries.borrow_mut();
            let is_new = !entries.contains_key(&fd);
            let entry = entries
                .entry(fd)
                .or_insert_with(|| {
                    Rc::new(EpollEventEntry {
                        fd,
                        registered_events: Cell::new(0),
                        interests: RefCell::new(Vec::new()),
                        stopped: Cell::new(false),
                        erased: Cell::new(false),
                    })
                })
                .clone();
            (entry, is_new)
        };
        let existing = state.interest.borrow().clone();
        match existing {
            Some(existing) if existing.params == params => existing.active.set(true),
            existing => {
                let interest = Rc::new(Interest {
                    controller: state.clone(),
                    params,
                    active: Cell::new(true),
                });
                *state.interest.borrow_mut() = Some(interest.clone());
                entry.interests.borrow_mut().push(interest);
                if let Some(existing) = existing {
                    self.unregister_interest(&existing);
                }
            }
        }
        if is_new_fd_entry {
            self.add_epoll_event(&entry);
        } else {
            self.update_epoll_event(&entry);
        }
        *state.pump.borrow_mut() = self.this.clone();
        *state.watcher.borrow_mut() = Some(watcher);
        true
    }

    /// Run: DoWork, the events ready now, DoIdleWork when neither had work, then a wait until the next delayed
    /// work, until Quit.
    pub fn run(&self, delegate: &dyn Delegate) {
        assert!(
            self.should_quit.get().is_none(),
            "Run is not nested in this port"
        );
        self.should_quit.set(Some(false));
        let quit = || self.should_quit.get() == Some(true);
        loop {
            let next_work_info = delegate.do_work();
            let immediate_work_available = next_work_info.is_immediate();
            if quit() {
                break;
            }
            let did_native_work = self.wait_for_epoll_events(Some(Duration::ZERO));
            if quit() {
                break;
            }
            if immediate_work_available || did_native_work {
                continue;
            }
            delegate.do_idle_work();
            if quit() {
                break;
            }
            self.wait_for_epoll_events(next_work_info.remaining_delay());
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

    fn ctl(&self, op: libc::c_int, fd: RawFd, events: u32) -> libc::c_int {
        let mut event = libc::epoll_event {
            events,
            u64: u64::try_from(fd).expect("a watched descriptor is non-negative"),
        };
        // SAFETY: a live epoll set and an initialized event; EPOLL_CTL_DEL ignores it.
        unsafe { libc::epoll_ctl(self.epoll.as_raw_fd(), op, fd, &mut event) }
    }

    fn add_epoll_event(&self, entry: &EpollEventEntry) {
        debug_assert!(!entry.stopped.get());
        let events = entry.compute_active_events();
        let rv = self.ctl(libc::EPOLL_CTL_ADD, entry.fd, events);
        debug_assert!(
            rv == 0,
            "epoll_ctl(ADD) of descriptor {}: {}",
            entry.fd,
            std::io::Error::last_os_error()
        );
        entry.registered_events.set(events);
    }

    fn update_epoll_event(&self, entry: &EpollEventEntry) {
        let events = entry.compute_active_events();
        if !entry.stopped.get() {
            if events == 0 {
                // A one-shot registration that fired is already disabled; anything else is stopped, and the
                // entry kept while its event is handled.
                if entry.registered_events.get() & libc::EPOLLONESHOT as u32 == 0 {
                    self.stop_epoll_event(entry);
                }
                return;
            }
            if events == entry.registered_events.get() && events & libc::EPOLLONESHOT as u32 == 0 {
                return;
            }
            let rv = self.ctl(libc::EPOLL_CTL_MOD, entry.fd, events);
            debug_assert!(
                rv == 0,
                "epoll_ctl(MOD) of descriptor {}: {}",
                entry.fd,
                std::io::Error::last_os_error()
            );
            entry.registered_events.set(events);
        } else if events != 0 {
            entry.stopped.set(false);
            self.add_epoll_event(entry);
        }
    }

    fn stop_epoll_event(&self, entry: &EpollEventEntry) {
        if !entry.stopped.get() {
            let rv = self.ctl(libc::EPOLL_CTL_DEL, entry.fd, 0);
            debug_assert!(
                rv == 0,
                "epoll_ctl(DEL) of descriptor {}: {}",
                entry.fd,
                std::io::Error::last_os_error()
            );
            entry.stopped.set(true);
            entry.registered_events.set(0);
        }
    }

    fn unregister_interest(&self, interest: &Rc<Interest>) {
        // A dispatch in progress goes through a copy of the entry's interests and skips the inactive ones, so an
        // interest another watcher of the descriptor stopped is not told of the event.
        interest.active.set(false);
        let fd = interest.params.fd;
        let entry = self
            .entries
            .borrow()
            .get(&fd)
            .cloned()
            .unwrap_or_else(|| panic!("descriptor {fd}'s interest has its entry"));
        let empty = {
            let mut interests = entry.interests.borrow_mut();
            let at = interests
                .iter()
                .position(|i| Rc::ptr_eq(i, interest))
                .expect("an interest is in its entry");
            interests.remove(at);
            interests.is_empty()
        };
        if empty {
            self.stop_epoll_event(&entry);
            entry.erased.set(true);
            self.entries.borrow_mut().remove(&fd);
        } else {
            self.update_epoll_event(&entry);
        }
    }

    /// WaitForEpollEvents: waits up to `timeout` (None: no limit, rounded up to whole milliseconds) and dispatches
    /// what is ready. Whether anything was. Run's own step; the crate's tests call it to take one wait.
    pub(crate) fn wait_for_epoll_events(&self, timeout: Option<Duration>) -> bool {
        let epoll_timeout = timeout.map_or(-1, |t| {
            i32::try_from(t.as_nanos().div_ceil(1_000_000)).unwrap_or(i32::MAX)
        });
        let mut events = [libc::epoll_event { events: 0, u64: 0 }; 16];
        // SAFETY: a live epoll set and a buffer of 16 events.
        let n = unsafe {
            libc::epoll_wait(
                self.epoll.as_raw_fd(),
                events.as_mut_ptr(),
                16,
                epoll_timeout,
            )
        };
        if n < 0 {
            debug_assert!(
                std::io::Error::last_os_error().raw_os_error() == Some(libc::EINTR),
                "epoll_wait: {}",
                std::io::Error::last_os_error()
            );
            return false;
        }
        if n == 0 {
            return false;
        }
        let ready = &events[..usize::try_from(n).expect("a positive count")];
        // Every ready entry is taken before any is dispatched, so a handler that erases another's entry voids
        // that entry's event.
        let mut dispatch = Vec::new();
        for e in ready {
            let (data, events) = (e.u64, e.events);
            if data == WAKE_KEY {
                self.handle_wake_up();
                continue;
            }
            let fd = RawFd::try_from(data).expect("an entry's data is its descriptor");
            let entry = self
                .entries
                .borrow()
                .get(&fd)
                .cloned()
                .unwrap_or_else(|| panic!("ready descriptor {fd} has its entry"));
            dispatch.push((entry, events));
        }
        for (entry, events) in dispatch {
            if !entry.erased.get() {
                self.on_epoll_event(&entry, events);
            }
        }
        true
    }

    fn on_epoll_event(&self, entry: &EpollEventEntry, events: u32) {
        debug_assert!(!entry.stopped.get());
        let readable = events & libc::EPOLLIN as u32 != 0;
        let writable = events & libc::EPOLLOUT as u32 != 0;
        // A peer's closure raises EPOLLHUP or EPOLLERR or both; watchers then see the descriptor ready.
        let disconnected = events & (libc::EPOLLHUP | libc::EPOLLERR) as u32 != 0;
        debug_assert!(readable || writable || disconnected);
        let interests = entry.interests.borrow().clone();
        let mut event_handled = false;
        for interest in &interests {
            if !interest.active.get() {
                continue;
            }
            let p = interest.params;
            let can_read = (readable || disconnected) && p.read;
            let can_write = (writable || disconnected) && p.write && (!p.one_shot || !can_read);
            if !can_read && !can_write {
                continue;
            }
            if p.one_shot {
                interest.active.set(false);
                self.update_epoll_event(entry);
            }
            if !interest.controller.destroyed.get() {
                self.handle_event(entry.fd, can_read, can_write, &interest.controller);
                event_handled = true;
            }
        }
        if disconnected && !event_handled {
            self.stop_epoll_event(entry);
        }
    }

    /// HandleEvent: a descriptor both readable and writable is written first, then read unless the write's
    /// handler dropped the controller.
    fn handle_event(
        &self,
        fd: RawFd,
        can_read: bool,
        can_write: bool,
        controller: &ControllerState,
    ) {
        if can_write {
            controller.on_fd_writable(fd);
        }
        if can_read && !controller.destroyed.get() {
            controller.on_fd_readable(fd);
        }
    }

    fn handle_wake_up(&self) {
        let mut value = 0u64;
        // SAFETY: the pump's eventfd and an 8-byte buffer.
        let n = unsafe { libc::read(self.wake_event.as_raw_fd(), (&raw mut value).cast(), 8) };
        debug_assert!(
            n == 8,
            "the wake event reads: {}",
            std::io::Error::last_os_error()
        );
    }
}

/// message_pump_epoll_unittest.cc's cases. Not ported: NestedPumpWatcher and NestedNotification, which run a
/// nested RunLoop inside a watcher (this port runs no nested Run).
#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::message_loop::message_pump::{DelayedRunTime, NextWorkInfo};
    use std::io::Write;
    use std::os::unix::net::UnixStream;
    use std::time::Instant;

    /// The fixture's socket pair: the receiver non-blocking, as SetUp makes it.
    fn pair() -> (UnixStream, UnixStream) {
        let (receiver, sender) = UnixStream::pair().expect("socketpair");
        receiver.set_nonblocking(true).expect("non-blocking");
        (receiver, sender)
    }

    /// SimulateIOEvent.
    fn simulate_io_event(pump: &MessagePumpEpoll, controller: &Rc<ControllerState>) {
        pump.handle_event(0, true, true, controller);
    }

    #[test]
    #[should_panic(expected = "Quit() called outside of Run()")]
    fn quit_outside_of_run() {
        MessagePumpEpoll::new().quit();
    }

    /// DeleteWatcher: the write handler drops the controller, so the read handler is not called.
    struct DeleteWatcher(RefCell<Option<FdWatchController>>);

    impl FdWatcher for DeleteWatcher {
        fn on_file_can_read_without_blocking(&self, _: RawFd) {
            unreachable!("the controller was dropped");
        }
        fn on_file_can_write_without_blocking(&self, _: RawFd) {
            assert!(self.0.borrow_mut().take().is_some());
        }
    }

    #[test]
    fn delete_watcher() {
        let (receiver, _sender) = pair();
        let delegate = Rc::new(DeleteWatcher(RefCell::new(Some(FdWatchController::new()))));
        let pump = MessagePumpEpoll::new();
        let state = {
            let controller = delegate.0.borrow();
            let controller = controller.as_ref().unwrap();
            let watcher: Weak<dyn FdWatcher> = Rc::downgrade(&delegate) as _;
            pump.watch_file_descriptor(
                receiver.as_raw_fd(),
                false,
                WATCH_READ_WRITE,
                controller,
                watcher,
            );
            controller.0.clone()
        };
        simulate_io_event(&pump, &state);
        assert!(delegate.0.borrow().is_none());
    }

    /// StopWatcher: the write handler stops the watch, so the read handler is not called.
    struct StopWatcher(FdWatchController);

    impl FdWatcher for StopWatcher {
        fn on_file_can_read_without_blocking(&self, _: RawFd) {
            unreachable!("the watch was stopped");
        }
        fn on_file_can_write_without_blocking(&self, _: RawFd) {
            self.0.stop_watching_file_descriptor();
        }
    }

    #[test]
    fn stop_watcher() {
        let (receiver, _sender) = pair();
        let pump = MessagePumpEpoll::new();
        let delegate = Rc::new(StopWatcher(FdWatchController::new()));
        let watcher: Weak<dyn FdWatcher> = Rc::downgrade(&delegate) as _;
        pump.watch_file_descriptor(
            receiver.as_raw_fd(),
            false,
            WATCH_READ_WRITE,
            &delegate.0,
            watcher,
        );
        simulate_io_event(&pump, &delegate.0.0);
        assert!(
            pump.entries.borrow().is_empty(),
            "the stopped watch is unregistered"
        );
    }

    /// StopOtherWatcherOnRead, StopBothWatchersOnRead: the read handler stops the controllers it was given.
    #[derive(Default)]
    struct StopWatchersOnRead {
        controllers: RefCell<Vec<Rc<FdWatchController>>>,
        read_count: Cell<u32>,
    }

    impl FdWatcher for StopWatchersOnRead {
        fn on_file_can_read_without_blocking(&self, _: RawFd) {
            self.read_count.set(self.read_count.get() + 1);
            for controller in self.controllers.borrow().iter() {
                controller.stop_watching_file_descriptor();
            }
        }
        fn on_file_can_write_without_blocking(&self, _: RawFd) {
            unreachable!("the write watch was stopped");
        }
    }

    /// StopOtherControllerOnSameFdDuringDispatch and StopOtherWatcherDuringEvent: one event readies two controllers
    /// of a descriptor, and the first one's handler stops the second, or both, without dropping them.
    #[test]
    fn stop_other_controller_on_same_fd_during_dispatch() {
        for (persistent, stop_both) in [(true, false), (false, true)] {
            let (receiver, mut sender) = pair();
            let pump = MessagePumpEpoll::new();
            let delegate = Rc::new(StopWatchersOnRead::default());
            let read_controller = Rc::new(FdWatchController::new());
            let write_controller = Rc::new(FdWatchController::new());
            delegate
                .controllers
                .borrow_mut()
                .push(write_controller.clone());
            if stop_both {
                delegate
                    .controllers
                    .borrow_mut()
                    .insert(0, read_controller.clone());
            }
            // The read interest is registered, and so dispatched, first.
            for (mode, controller) in [
                (WATCH_READ, &read_controller),
                (WATCH_WRITE, &write_controller),
            ] {
                let watcher: Weak<dyn FdWatcher> = Rc::downgrade(&delegate) as _;
                assert!(pump.watch_file_descriptor(
                    receiver.as_raw_fd(),
                    persistent,
                    mode,
                    controller,
                    watcher,
                ));
            }
            // A fresh socket is writable, so a byte to read makes one event ready both.
            sender.write_all(&[0]).expect("the sender writes");
            assert!(pump.wait_for_epoll_events(Some(Duration::ZERO)));
            assert_eq!(delegate.read_count.get(), 1);
        }
    }

    /// QuitWatcher: a watcher quits the loop it was told in, and the work posted before its quit does not run.
    struct QuitWatcher {
        pump: Rc<MessagePumpEpoll>,
        fatal_posted: Cell<bool>,
    }

    impl FdWatcher for QuitWatcher {
        fn on_file_can_read_without_blocking(&self, _: RawFd) {
            self.fatal_posted.set(true);
            self.pump.quit();
        }
        fn on_file_can_write_without_blocking(&self, _: RawFd) {
            unreachable!("only reads are watched");
        }
    }

    struct WriteOnceDelegate<'a> {
        sender: &'a UnixStream,
        watcher: &'a QuitWatcher,
        wrote: Cell<bool>,
    }

    impl Delegate for WriteOnceDelegate<'_> {
        fn do_work(&self) -> NextWorkInfo {
            assert!(!self.watcher.fatal_posted.get(), "Reached fatal closure.");
            if !self.wrote.replace(true) {
                (&*self.sender).write_all(&[0]).expect("the sender writes");
            }
            NextWorkInfo {
                delayed_run_time: DelayedRunTime::Max,
                recent_now: Instant::now(),
            }
        }
        fn do_idle_work(&self) {}
    }

    #[test]
    fn quit_watcher() {
        let (receiver, sender) = pair();
        let pump = MessagePumpEpoll::new();
        let delegate = Rc::new(QuitWatcher {
            pump: pump.clone(),
            fatal_posted: Cell::new(false),
        });
        let controller = FdWatchController::new();
        let watcher: Weak<dyn FdWatcher> = Rc::downgrade(&delegate) as _;
        pump.watch_file_descriptor(
            receiver.as_raw_fd(),
            false,
            WATCH_READ,
            &controller,
            watcher,
        );
        pump.run(&WriteOnceDelegate {
            sender: &sender,
            watcher: &delegate,
            wrote: Cell::new(false),
        });
        assert!(delegate.fatal_posted.get());
    }

    /// RepeatWatcher: told of the unread byte `repeat` times, re-watching each time when one-shot and stopping
    /// at the last when persistent.
    struct RepeatWatcher {
        pump: Rc<MessagePumpEpoll>,
        this: Weak<RepeatWatcher>,
        fd: RawFd,
        persistent: bool,
        repeat: Cell<u32>,
        controller: FdWatchController,
    }

    impl RepeatWatcher {
        fn start_watching(&self) {
            let watcher: Weak<dyn FdWatcher> = self.this.clone() as _;
            assert!(self.pump.watch_file_descriptor(
                self.fd,
                self.persistent,
                WATCH_READ,
                &self.controller,
                watcher,
            ));
        }
    }

    impl FdWatcher for RepeatWatcher {
        fn on_file_can_read_without_blocking(&self, fd: RawFd) {
            assert_eq!(fd, self.fd);
            assert!(self.repeat.get() > 0);
            self.repeat.set(self.repeat.get() - 1);
            if self.persistent {
                if self.repeat.get() == 0 {
                    self.controller.stop_watching_file_descriptor();
                }
            } else if self.repeat.get() > 0 {
                self.start_watching();
            }
        }
        fn on_file_can_write_without_blocking(&self, _: RawFd) {
            unreachable!("only reads are watched");
        }
    }

    /// RunUntilIdle: the loop quits at its first idle point.
    struct UntilIdle<'a>(&'a MessagePumpEpoll);

    impl Delegate for UntilIdle<'_> {
        fn do_work(&self) -> NextWorkInfo {
            NextWorkInfo {
                delayed_run_time: DelayedRunTime::Max,
                recent_now: Instant::now(),
            }
        }
        fn do_idle_work(&self) {
            self.0.quit();
        }
    }

    fn repeat_event_test(persistent: bool, repeat: u32) {
        let (receiver, mut sender) = pair();
        let pump = MessagePumpEpoll::new();
        let delegate = Rc::new_cyclic(|this| RepeatWatcher {
            pump: pump.clone(),
            this: this.clone(),
            fd: receiver.as_raw_fd(),
            persistent,
            repeat: Cell::new(repeat),
            controller: FdWatchController::new(),
        });
        delegate.start_watching();
        sender.write_all(&[0]).expect("the sender writes");
        pump.run(&UntilIdle(&pump));
        assert_eq!(delegate.repeat.get(), 0);
    }

    #[test]
    fn repeat_persistent_event() {
        repeat_event_test(true, 3);
    }

    #[test]
    fn repeat_one_shot_event() {
        repeat_event_test(false, 3);
    }

    /// ScheduleWork from another thread wakes a Run waiting with no delayed work, and the wake is consumed.
    #[test]
    fn schedule_work_wakes_a_waiting_run() {
        struct Twice<'a> {
            pump: &'a MessagePumpEpoll,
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
        let pump = MessagePumpEpoll::new();
        let delegate = Twice {
            pump: &pump,
            scheduler: pump.work_scheduler(),
            calls: Cell::new(0),
        };
        pump.run(&delegate);
        assert_eq!(delegate.calls.get(), 2);
        assert!(
            !pump.wait_for_epoll_events(Some(Duration::ZERO)),
            "the wake was read"
        );
    }

    /// A delayed run time bounds the wait: DoWork runs again once it is reached, with nothing ready.
    #[test]
    fn delayed_run_time_bounds_the_wait() {
        struct Delayed<'a> {
            pump: &'a MessagePumpEpoll,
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
                    delayed_run_time: DelayedRunTime::At(self.due.get().unwrap()),
                    recent_now: now,
                }
            }
            fn do_idle_work(&self) {}
        }
        let pump = MessagePumpEpoll::new();
        pump.run(&Delayed {
            pump: &pump,
            due: Cell::new(None),
        });
    }
}
