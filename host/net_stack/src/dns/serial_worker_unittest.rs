//! net/dns/serial_worker_unittest.cc at 159.0.8154.112, case for case. The fixture's state that DoWork touches on
//! the pool is shared across threads; the state only the origin touches (the followup closure and the
//! OnWorkFinished answer) lives in the test thread's own storage, which Chrome's fixture reaches through a raw
//! pointer.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::{Arc, Condvar, Mutex};

use super::serial_worker::{SerialWorker, SerialWorkerClient, WorkItem};
use crate::base::backoff_entry::Policy;
use crate::base::single_thread_task_runner::OnceClosure;
use crate::base::thread_pool::OriginTaskRunner;
use crate::base::time::TimeDelta;
use crate::from_here;
use crate::test::task_environment::TaskEnvironment;

const BACKOFF_INITIAL_DELAY: TimeDelta = TimeDelta::from_milliseconds(100);
const BACKOFF_MULTIPLY_FACTOR: i64 = 2;
const MAX_RETRIES: i32 = 3;

const TEST_BACKOFF_POLICY: Policy = Policy {
    num_errors_to_ignore: 0,
    initial_delay_ms: BACKOFF_INITIAL_DELAY.in_milliseconds(),
    multiply_factor: BACKOFF_MULTIPLY_FACTOR as f64,
    jitter_factor: 0.0,
    maximum_backoff_ms: TimeDelta::from_seconds(1).in_milliseconds(),
    entry_lifetime_ms: -1,
    always_use_initial_delay: false,
};

/// base::WaitableEvent with ResetPolicy::AUTOMATIC, not signaled at first.
#[derive(Default)]
struct WaitableEvent {
    signaled: Mutex<bool>,
    cv: Condvar,
}

impl WaitableEvent {
    fn signal(&self) {
        *self.signaled.lock().unwrap() = true;
        self.cv.notify_all();
    }

    fn wait(&self) {
        let mut signaled = self
            .cv
            .wait_while(self.signaled.lock().unwrap(), |s| !*s)
            .unwrap();
        *signaled = false;
    }
}

/// What DoWork reads and writes from the pool.
struct Shared {
    origin: OriginTaskRunner,
    input_value: AtomicI32,
    output_value: AtomicI32,
    num_work_calls_observed: AtomicI32,
    work_allowed: WaitableEvent,
    work_called: WaitableEvent,
    /// work_running_ under work_lock_.
    work_running: Mutex<bool>,
    breakpoint: Mutex<String>,
    quit: AtomicBool,
}

impl Shared {
    /// BreakCallback.
    fn break_callback(&self, breakpoint: &str) {
        *self.breakpoint.lock().unwrap() = breakpoint.to_owned();
        self.quit.store(true, Ordering::SeqCst);
    }

    /// OnWork: checks DoWork runs serially, breaks, and waits to be allowed on.
    fn on_work(self: &Arc<Self>) {
        {
            let mut work_running = self.work_running.lock().unwrap();
            assert!(!*work_running, "`DoWork()` is not called serially!");
            *work_running = true;
        }
        self.num_work_calls_observed.fetch_add(1, Ordering::SeqCst);
        let shared = self.clone();
        self.origin.post_task(
            from_here!(),
            Box::new(move || shared.break_callback("OnWork")),
        );
        self.work_allowed.wait();
        self.output_value
            .store(self.input_value.load(Ordering::SeqCst), Ordering::SeqCst);
        *self.work_running.lock().unwrap() = false;
        self.work_called.signal();
    }
}

/// The fixture's origin-only state.
struct Origin {
    env: TaskEnvironment,
    shared: Arc<Shared>,
    work_finished_calls: Cell<i32>,
    on_work_finished_should_report_success: Cell<bool>,
    followup_immediately: Cell<bool>,
    followup_closure: RefCell<Option<OnceClosure>>,
}

thread_local! {
    static ORIGIN: RefCell<Option<Rc<Origin>>> = const { RefCell::new(None) };
}

fn origin() -> Rc<Origin> {
    ORIGIN.with(|o| {
        o.borrow()
            .clone()
            .expect("the fixture is set up on this thread")
    })
}

impl Origin {
    /// BreakNow, from the origin.
    fn break_now(&self, breakpoint: &'static str) {
        let shared = self.shared.clone();
        self.env.task_runner.post_task(
            from_here!(),
            Box::new(move || shared.break_callback(breakpoint)),
        );
    }

    fn on_followup(&self, closure: OnceClosure) {
        *self.followup_closure.borrow_mut() = Some(closure);
        self.break_now("OnFollowup");
        if self.followup_immediately.get() {
            self.complete_followup();
        }
    }

    fn on_work_finished(&self) -> bool {
        assert_eq!(
            self.shared.output_value.load(Ordering::SeqCst),
            self.shared.input_value.load(Ordering::SeqCst)
        );
        self.work_finished_calls
            .set(self.work_finished_calls.get() + 1);
        self.break_now("OnWorkFinished");
        self.on_work_finished_should_report_success.get()
    }

    fn complete_followup(&self) {
        let closure = self
            .followup_closure
            .borrow_mut()
            .take()
            .expect("a followup is waiting");
        self.env.task_runner.post_task(from_here!(), closure);
    }
}

struct TestWorkItem {
    shared: Arc<Shared>,
}

impl WorkItem for TestWorkItem {
    fn do_work(&mut self) {
        self.shared.on_work();
    }

    fn followup_work(self: Box<Self>, closure: Box<dyn FnOnce(Box<Self>)>) {
        origin().on_followup(Box::new(move || closure(self)));
    }
}

struct TestSerialWorker {
    shared: Arc<Shared>,
}

impl SerialWorkerClient for TestSerialWorker {
    type Item = TestWorkItem;

    fn create_work_item(&self) -> Box<TestWorkItem> {
        Box::new(TestWorkItem {
            shared: self.shared.clone(),
        })
    }

    fn on_work_finished(&self, _work_item: Box<TestWorkItem>) -> bool {
        origin().on_work_finished()
    }
}

struct SerialWorkerTest {
    origin: Rc<Origin>,
    worker: Option<Rc<SerialWorker<TestSerialWorker>>>,
}

impl SerialWorkerTest {
    fn new() -> Self {
        let env = TaskEnvironment::default();
        let shared = Arc::new(Shared {
            origin: env.pool.origin_task_runner(),
            input_value: AtomicI32::new(0),
            output_value: AtomicI32::new(-1),
            num_work_calls_observed: AtomicI32::new(0),
            work_allowed: WaitableEvent::default(),
            work_called: WaitableEvent::default(),
            work_running: Mutex::new(false),
            breakpoint: Mutex::default(),
            quit: AtomicBool::new(false),
        });
        let worker = SerialWorker::new(
            TestSerialWorker {
                shared: shared.clone(),
            },
            env.pool.clone(),
            MAX_RETRIES,
            Some(TEST_BACKOFF_POLICY),
        );
        let origin = Rc::new(Origin {
            env,
            shared,
            work_finished_calls: Cell::new(0),
            on_work_finished_should_report_success: Cell::new(true),
            followup_immediately: Cell::new(true),
            followup_closure: RefCell::new(None),
        });
        ORIGIN.with(|o| *o.borrow_mut() = Some(origin.clone()));
        Self {
            origin,
            worker: Some(worker),
        }
    }

    fn worker(&self) -> &SerialWorker<TestSerialWorker> {
        self.worker.as_ref().expect("the worker is alive")
    }

    fn shared(&self) -> &Shared {
        &self.origin.shared
    }

    fn run_until_break(&self, b: &str) {
        self.shared().quit.store(false, Ordering::SeqCst);
        self.origin
            .env
            .run_until(|| self.shared().quit.load(Ordering::SeqCst));
        assert_eq!(*self.shared().breakpoint.lock().unwrap(), b);
    }

    /// UnblockWork: lets a blocked OnWork run and waits for it.
    fn unblock_work(&self) {
        assert!(*self.shared().work_running.lock().unwrap());
        self.shared().work_allowed.signal();
        self.shared().work_called.wait();
    }

    fn work_finished_calls(&self) -> i32 {
        self.origin.work_finished_calls.get()
    }

    fn increment_input(&self) {
        self.shared().input_value.fetch_add(1, Ordering::SeqCst);
    }

    fn is_idle(&self) -> bool {
        self.origin.env.is_idle_for_testing()
    }
}

impl Drop for SerialWorkerTest {
    /// TearDown.
    fn drop(&mut self) {
        if let Some(worker) = &self.worker {
            worker.cancel();
        }
        let work_running = *self.shared().work_running.lock().unwrap();
        if work_running {
            self.unblock_work();
        }
        ORIGIN.with(|o| *o.borrow_mut() = None);
        if !std::thread::panicking() {
            assert!(!work_running, "OnWork should be done by TearDown");
        }
    }
}

#[test]
fn run_work_multiple_times() {
    let t = SerialWorkerTest::new();
    for i in 0..3 {
        t.increment_input();
        t.worker().work_now();
        t.run_until_break("OnWork");
        assert_eq!(t.work_finished_calls(), i);
        t.unblock_work();
        t.run_until_break("OnFollowup");
        t.run_until_break("OnWorkFinished");
        assert_eq!(t.work_finished_calls(), i + 1);
        assert!(t.is_idle());
    }
}

#[test]
fn trigger_two_times_before_run() {
    let t = SerialWorkerTest::new();
    t.increment_input();
    t.worker().work_now();
    t.worker().work_now();

    t.run_until_break("OnWork");
    t.unblock_work();
    t.run_until_break("OnWork");
    t.unblock_work();
    t.run_until_break("OnFollowup");
    t.run_until_break("OnWorkFinished");

    assert_eq!(t.work_finished_calls(), 1);
    assert!(t.is_idle());
}

#[test]
fn trigger_three_times_before_run() {
    let t = SerialWorkerTest::new();
    t.increment_input();
    t.worker().work_now();
    t.worker().work_now();
    t.worker().work_now();

    t.run_until_break("OnWork");
    t.unblock_work();
    t.run_until_break("OnWork");
    t.unblock_work();
    t.run_until_break("OnFollowup");
    t.run_until_break("OnWorkFinished");

    assert_eq!(t.work_finished_calls(), 1);
    assert!(t.is_idle());
}

#[test]
fn delay_followup_completion() {
    let t = SerialWorkerTest::new();
    t.origin.followup_immediately.set(false);
    t.worker().work_now();

    t.run_until_break("OnWork");
    t.unblock_work();
    t.run_until_break("OnFollowup");
    assert!(t.is_idle());

    t.origin.complete_followup();
    t.run_until_break("OnWorkFinished");

    assert_eq!(t.work_finished_calls(), 1);
    assert!(t.is_idle());
}

#[test]
fn retrigger_during_run() {
    let t = SerialWorkerTest::new();
    t.worker().work_now();
    t.run_until_break("OnWork");

    t.worker().work_now();
    t.worker().work_now();

    t.unblock_work();
    t.run_until_break("OnWork");
    t.unblock_work();
    t.run_until_break("OnFollowup");
    t.run_until_break("OnWorkFinished");

    assert_eq!(t.work_finished_calls(), 1);
    assert!(t.is_idle());
}

#[test]
fn retrigger_during_followup() {
    let t = SerialWorkerTest::new();
    t.origin.followup_immediately.set(false);
    t.worker().work_now();
    t.run_until_break("OnWork");
    t.unblock_work();
    t.run_until_break("OnFollowup");

    t.worker().work_now();
    t.worker().work_now();

    t.origin.complete_followup();
    t.run_until_break("OnWork");
    t.unblock_work();
    t.run_until_break("OnFollowup");
    t.origin.complete_followup();
    t.run_until_break("OnWorkFinished");

    assert_eq!(t.work_finished_calls(), 1);
    assert!(t.is_idle());
}

#[test]
fn cancel_during_work() {
    let t = SerialWorkerTest::new();
    t.worker().work_now();

    t.run_until_break("OnWork");

    t.worker().cancel();
    t.unblock_work();

    t.origin.env.run_until_idle();
    assert_eq!(*t.shared().breakpoint.lock().unwrap(), "OnWork");

    assert_eq!(t.work_finished_calls(), 0);
    assert!(t.is_idle());
}

#[test]
fn cancel_during_followup() {
    let t = SerialWorkerTest::new();
    t.origin.followup_immediately.set(false);
    t.worker().work_now();

    t.run_until_break("OnWork");
    t.unblock_work();
    t.run_until_break("OnFollowup");

    t.worker().cancel();
    t.origin.complete_followup();

    t.origin.env.run_until_idle();
    assert_eq!(*t.shared().breakpoint.lock().unwrap(), "OnFollowup");

    assert_eq!(t.work_finished_calls(), 0);
    assert!(t.is_idle());
}

#[test]
fn delete_during_work() {
    let mut t = SerialWorkerTest::new();
    t.worker().work_now();

    t.run_until_break("OnWork");

    t.worker = None;
    t.unblock_work();

    t.origin.env.run_until_idle();
    assert_eq!(*t.shared().breakpoint.lock().unwrap(), "OnWork");

    assert_eq!(t.work_finished_calls(), 0);
    assert!(t.is_idle());
}

#[test]
fn delete_during_followup() {
    let mut t = SerialWorkerTest::new();
    t.origin.followup_immediately.set(false);
    t.worker().work_now();

    t.run_until_break("OnWork");
    t.unblock_work();
    t.run_until_break("OnFollowup");

    t.worker = None;
    t.origin.complete_followup();

    t.origin.env.run_until_idle();
    assert_eq!(*t.shared().breakpoint.lock().unwrap(), "OnFollowup");

    assert_eq!(t.work_finished_calls(), 0);
    assert!(t.is_idle());
}

#[test]
fn retry_and_then_succeed() {
    let t = SerialWorkerTest::new();
    assert_eq!(
        0,
        t.worker().get_backoff_entry_for_testing().failure_count()
    );

    t.origin.on_work_finished_should_report_success.set(false);
    t.increment_input();
    t.worker().work_now();
    t.run_until_break("OnWork");
    t.unblock_work();
    t.run_until_break("OnFollowup");
    t.run_until_break("OnWorkFinished");

    assert_eq!(
        1,
        t.worker().get_backoff_entry_for_testing().failure_count()
    );
    assert_eq!(
        BACKOFF_INITIAL_DELAY,
        t.worker()
            .get_backoff_entry_for_testing()
            .get_time_until_release()
    );

    t.origin.on_work_finished_should_report_success.set(true);

    t.run_until_break("OnWork");
    t.unblock_work();
    t.run_until_break("OnFollowup");
    t.run_until_break("OnWorkFinished");
    assert_eq!(
        0,
        t.worker().get_backoff_entry_for_testing().failure_count()
    );

    assert_eq!(2, t.shared().num_work_calls_observed.load(Ordering::SeqCst));
    assert!(t.is_idle());
}

#[test]
fn external_work_request_resets_retry_state() {
    let t = SerialWorkerTest::new();
    assert_eq!(
        0,
        t.worker().get_backoff_entry_for_testing().failure_count()
    );

    t.origin.on_work_finished_should_report_success.set(false);
    t.increment_input();
    t.worker().work_now();
    t.run_until_break("OnWork");
    t.unblock_work();
    t.run_until_break("OnFollowup");
    t.run_until_break("OnWorkFinished");

    assert_eq!(
        1,
        t.worker().get_backoff_entry_for_testing().failure_count()
    );
    assert!(t.worker().get_retry_timer_for_testing().is_running());
    assert_eq!(
        BACKOFF_INITIAL_DELAY,
        t.worker()
            .get_backoff_entry_for_testing()
            .get_time_until_release()
    );
    t.origin.on_work_finished_should_report_success.set(true);

    t.worker().work_now();
    assert_eq!(
        0,
        t.worker().get_backoff_entry_for_testing().failure_count()
    );
    assert!(!t.worker().get_retry_timer_for_testing().is_running());
    assert_eq!(
        TimeDelta::default(),
        t.worker()
            .get_backoff_entry_for_testing()
            .get_time_until_release()
    );
    t.run_until_break("OnWork");
    t.unblock_work();
    t.run_until_break("OnFollowup");
    t.run_until_break("OnWorkFinished");

    assert!(t.is_idle());
}

#[test]
fn multiple_failure_exponential_backoff() {
    let t = SerialWorkerTest::new();
    assert_eq!(
        0,
        t.worker().get_backoff_entry_for_testing().failure_count()
    );

    t.origin.on_work_finished_should_report_success.set(false);
    t.increment_input();
    t.worker().work_now();
    t.run_until_break("OnWork");
    t.unblock_work();
    t.run_until_break("OnFollowup");
    t.run_until_break("OnWorkFinished");

    for retry_attempt_count in 1..=MAX_RETRIES {
        assert_eq!(
            retry_attempt_count,
            t.worker().get_backoff_entry_for_testing().failure_count()
        );
        assert!(t.worker().get_retry_timer_for_testing().is_running());
        let expected_backoff_delay = if retry_attempt_count == 1 {
            BACKOFF_INITIAL_DELAY
        } else {
            BACKOFF_INITIAL_DELAY * BACKOFF_MULTIPLY_FACTOR * i64::from(retry_attempt_count - 1)
        };
        assert_eq!(
            expected_backoff_delay,
            t.worker()
                .get_backoff_entry_for_testing()
                .get_time_until_release(),
            "retry_attempt_count={retry_attempt_count}"
        );

        t.run_until_break("OnWork");
        t.unblock_work();
        t.run_until_break("OnFollowup");
        t.run_until_break("OnWorkFinished");
    }

    assert_eq!(
        0,
        t.worker().get_backoff_entry_for_testing().failure_count()
    );
    assert!(!t.worker().get_retry_timer_for_testing().is_running());
    assert_eq!(
        TimeDelta::default(),
        t.worker()
            .get_backoff_entry_for_testing()
            .get_time_until_release()
    );
    t.origin.on_work_finished_should_report_success.set(true);

    assert!(t.is_idle());
}
