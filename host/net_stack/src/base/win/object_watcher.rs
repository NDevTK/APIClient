//! Chromium base/win/object_watcher.cc at 159.0.8154.112: a wait on a kernel object, registered with the OS's
//! wait threads (RegisterWaitForSingleObject, WT_EXECUTEINWAITTHREAD), whose signal runs the delegate on the
//! thread that started the watch. The wait thread's DoneWaiting posts the signal to that thread's
//! MessagePumpForIo (message_pump_win.rs's post_signal), which runs Signal unless the watch stopped meanwhile.

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use windows_sys::Win32::Foundation::{CloseHandle, ERROR_IO_PENDING, GetLastError, HANDLE};
use windows_sys::Win32::System::Threading::{
    CreateEventW, INFINITE, RegisterWaitForSingleObject, UnregisterWaitEx, WT_EXECUTEINWAITTHREAD,
    WT_EXECUTEONLYONCE, WaitForSingleObject,
};

use crate::base::message_loop::message_pump_win::{MessagePumpForIo, SignalPoster, SignalTarget};

/// ObjectWatcher::Delegate.
pub trait ObjectWatcherDelegate {
    /// The watched `object` was signaled.
    fn on_object_signaled(&self, object: HANDLE);
}

/// What DoneWaiting reads on the wait thread: the port to post to and the watch's serial. It is freed only once
/// UnregisterWaitEx has waited out every callback.
struct WaitContext {
    poster: SignalPoster,
    serial: u64,
}

/// One standing watch.
struct Watch {
    wait_object: HANDLE,
    object: HANDLE,
    serial: u64,
    context: *mut WaitContext,
    run_once: bool,
}

struct State {
    pump: Weak<MessagePumpForIo>,
    watch: RefCell<Option<Watch>>,
    delegate: RefCell<Option<Weak<dyn ObjectWatcherDelegate>>>,
    this: Weak<State>,
}

/// ObjectWatcher. Dropping it stops its watch.
pub struct ObjectWatcher(Rc<State>);

/// DoneWaiting: on a wait thread, the object was signaled; the watch's thread is told through its pump.
unsafe extern "system" fn done_waiting(param: *mut core::ffi::c_void, timed_out: bool) {
    debug_assert!(!timed_out, "a watch waits without a timeout");
    // SAFETY: `param` is the WaitContext StartWatchingInternal registered, which StopWatching frees only after
    // UnregisterWaitEx returned, so after this callback ended.
    let context = unsafe { &*param.cast::<WaitContext>() };
    context.poster.post_signal(context.serial);
}

impl ObjectWatcher {
    /// A watcher whose watches signal on `pump`'s thread.
    pub fn new(pump: &Rc<MessagePumpForIo>) -> Self {
        ObjectWatcher(Rc::new_cyclic(|this| State {
            pump: Rc::downgrade(pump),
            watch: RefCell::new(None),
            delegate: RefCell::new(None),
            this: this.clone(),
        }))
    }

    /// StartWatchingOnce: `delegate` is told once `object` is signaled, after which the watch has stopped.
    pub fn start_watching_once(
        &self,
        object: HANDLE,
        delegate: Weak<dyn ObjectWatcherDelegate>,
    ) -> bool {
        self.0.start_watching_internal(object, delegate, true)
    }

    /// StartWatchingMultipleTimes: `delegate` is told on each signal until the watch is stopped.
    pub fn start_watching_multiple_times(
        &self,
        object: HANDLE,
        delegate: Weak<dyn ObjectWatcherDelegate>,
    ) -> bool {
        self.0.start_watching_internal(object, delegate, false)
    }

    /// StopWatching: false where nothing was watched. Waits for a callback in flight on a wait thread to end.
    pub fn stop_watching(&self) -> bool {
        self.0.stop_watching()
    }

    pub fn is_watching(&self) -> bool {
        self.0.watch.borrow().is_some()
    }

    pub fn get_watched_object(&self) -> Option<HANDLE> {
        self.0.watch.borrow().as_ref().map(|w| w.object)
    }
}

impl Drop for ObjectWatcher {
    fn drop(&mut self) {
        self.0.stop_watching();
    }
}

impl State {
    fn start_watching_internal(
        &self,
        object: HANDLE,
        delegate: Weak<dyn ObjectWatcherDelegate>,
        run_once: bool,
    ) -> bool {
        assert!(self.watch.borrow().is_none(), "Already watching an object");
        let pump = self
            .pump
            .upgrade()
            .expect("a watcher's pump outlives its watches");
        let target: Weak<dyn SignalTarget> = self.this.clone() as _;
        let serial = pump.add_signal_target(target);
        let context = Box::into_raw(Box::new(WaitContext {
            poster: pump.signal_poster(),
            serial,
        }));
        let mut wait_flags = WT_EXECUTEINWAITTHREAD;
        if run_once {
            wait_flags |= WT_EXECUTEONLYONCE;
        }
        // DoneWaiting may run before RegisterWaitForSingleObject returns; its post is handled on this thread, so
        // the state below is set before it is read.
        *self.delegate.borrow_mut() = Some(delegate);
        let mut wait_object: HANDLE = std::ptr::null_mut();
        // SAFETY: `object` is a handle the caller keeps open while watched, and `context` lives until the wait
        // is unregistered (stop_watching).
        let ok = unsafe {
            RegisterWaitForSingleObject(
                &mut wait_object,
                object,
                Some(done_waiting),
                context.cast_const().cast(),
                INFINITE,
                wait_flags,
            )
        };
        if ok == 0 {
            // DPLOG(FATAL) in Chrome: the OS refused a wait on a handle this process holds.
            panic!(
                "RegisterWaitForSingleObject failed: {}",
                std::io::Error::last_os_error()
            );
        }
        *self.watch.borrow_mut() = Some(Watch {
            wait_object,
            object,
            serial,
            context,
            run_once,
        });
        true
    }

    fn stop_watching(&self) -> bool {
        let Some(watch) = self.watch.borrow_mut().take() else {
            return false;
        };
        // SAFETY: an unnamed manual-reset event, closed below.
        let event = unsafe { CreateEventW(std::ptr::null(), 1, 0, std::ptr::null()) };
        assert!(
            !event.is_null(),
            "CreateEventW: {}",
            std::io::Error::last_os_error()
        );
        // SAFETY: a wait this watcher registered and has not unregistered; `event` is signaled once every
        // callback of it has ended.
        let ok = unsafe { UnregisterWaitEx(watch.wait_object, event) };
        if ok == 0 {
            // SAFETY: reads this thread's last error.
            let error = unsafe { GetLastError() };
            assert!(
                error == ERROR_IO_PENDING,
                "UnregisterWaitEx failed: {}",
                std::io::Error::from_raw_os_error(error as i32)
            );
        }
        // SAFETY: `event` is a live event this function owns.
        unsafe {
            WaitForSingleObject(event, INFINITE);
            CloseHandle(event);
        }
        // SAFETY: no callback runs any longer, so nothing else reads the context Box::into_raw made.
        drop(unsafe { Box::from_raw(watch.context) });
        if let Some(pump) = self.pump.upgrade() {
            pump.remove_signal_target(watch.serial);
        }
        *self.delegate.borrow_mut() = None;
        true
    }
}

impl SignalTarget for State {
    /// Signal: the delegate is told, the watch stopped first for a one-shot watch, since the delegate may start
    /// another or drop this watcher.
    fn on_signal(&self) {
        let (object, run_once) = {
            let watch = self.watch.borrow();
            let watch = watch.as_ref().expect("a signaled watch stands");
            (watch.object, watch.run_once)
        };
        let delegate = self
            .delegate
            .borrow()
            .clone()
            .expect("a standing watch has its delegate");
        if run_once {
            self.stop_watching();
        }
        if let Some(delegate) = delegate.upgrade() {
            delegate.on_object_signaled(object);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use windows_sys::Win32::System::Threading::SetEvent;

    struct Count(Cell<u32>);

    impl ObjectWatcherDelegate for Count {
        fn on_object_signaled(&self, _object: HANDLE) {
            self.0.set(self.0.get() + 1);
        }
    }

    fn event() -> HANDLE {
        // SAFETY: an unnamed manual-reset event; each test closes it.
        let e = unsafe { CreateEventW(std::ptr::null(), 1, 0, std::ptr::null()) };
        assert!(!e.is_null());
        e
    }

    /// object_watcher_unittest.cc's BasicSignal: a one-shot watch tells its delegate once and stops.
    #[test]
    fn basic_signal() {
        let pump = MessagePumpForIo::new();
        let watcher = ObjectWatcher::new(&pump);
        let delegate = Rc::new(Count(Cell::new(0)));
        let e = event();
        let weak: Weak<dyn ObjectWatcherDelegate> = Rc::downgrade(&delegate) as _;
        assert!(watcher.start_watching_once(e, weak));
        assert!(watcher.is_watching());
        assert_eq!(watcher.get_watched_object(), Some(e));
        // SAFETY: a live event.
        unsafe { SetEvent(e) };
        assert!(pump.wait_for_io_completion(INFINITE));
        assert_eq!(delegate.0.get(), 1);
        assert!(!watcher.is_watching());
        // SAFETY: the event made above.
        unsafe { CloseHandle(e) };
    }

    /// CancelAfterSet: a watch stopped after its object was signaled, before the signal ran, tells no one.
    #[test]
    fn cancel_after_set() {
        let pump = MessagePumpForIo::new();
        let watcher = ObjectWatcher::new(&pump);
        let delegate = Rc::new(Count(Cell::new(0)));
        let e = event();
        let weak: Weak<dyn ObjectWatcherDelegate> = Rc::downgrade(&delegate) as _;
        assert!(watcher.start_watching_once(e, weak));
        // SAFETY: a live event.
        unsafe { SetEvent(e) };
        // The wait thread posts its signal; StopWatching waits for that callback to end.
        std::thread::sleep(std::time::Duration::from_millis(30));
        assert!(watcher.stop_watching());
        // A signal posted before the stop is taken here and dropped.
        pump.wait_for_io_completion(0);
        assert_eq!(delegate.0.get(), 0, "a stopped watch's signal is dropped");
        // SAFETY: the event made above.
        unsafe { CloseHandle(e) };
    }

    /// SignalBeforeWatch: an object signaled before the watch starts signals it at once.
    #[test]
    fn signal_before_watch() {
        let pump = MessagePumpForIo::new();
        let watcher = ObjectWatcher::new(&pump);
        let delegate = Rc::new(Count(Cell::new(0)));
        let e = event();
        // SAFETY: a live event.
        unsafe { SetEvent(e) };
        let weak: Weak<dyn ObjectWatcherDelegate> = Rc::downgrade(&delegate) as _;
        assert!(watcher.start_watching_once(e, weak));
        assert!(pump.wait_for_io_completion(INFINITE));
        assert_eq!(delegate.0.get(), 1);
        // SAFETY: the event made above.
        unsafe { CloseHandle(e) };
    }

    /// The watcher's drop stops its watch, so a later signal reaches no one.
    #[test]
    fn drop_stops_the_watch() {
        let pump = MessagePumpForIo::new();
        let delegate = Rc::new(Count(Cell::new(0)));
        let e = event();
        {
            let watcher = ObjectWatcher::new(&pump);
            let weak: Weak<dyn ObjectWatcherDelegate> = Rc::downgrade(&delegate) as _;
            assert!(watcher.start_watching_once(e, weak));
        }
        // SAFETY: a live event.
        unsafe { SetEvent(e) };
        assert!(!pump.wait_for_io_completion(50), "no wait stands");
        assert_eq!(delegate.0.get(), 0);
        // SAFETY: the event made above.
        unsafe { CloseHandle(e) };
    }
}
