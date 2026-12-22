//! net/dns/serial_worker.cc at 159.0.8154.112: work that runs on the thread pool one item at a time, the
//! request to work again while it runs folded into one rerun, and a failure retried with back-off.
//!
//! Chrome's subclass supplies CreateWorkItem and OnWorkFinished; here a SerialWorkerClient does, over a work item
//! type of its own, so OnWorkFinished takes that type without a cast.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use crate::base::backoff_entry::{BackoffEntry, Policy};
use crate::base::single_thread_task_runner::OnceClosure;
use crate::base::thread_pool::ThreadPool;
use crate::base::time::TickClock;
use crate::base::timer::OneShotTimer;
use crate::from_here;

/// kDefaultBackoffPolicy.
pub const DEFAULT_BACKOFF_POLICY: Policy = Policy {
    num_errors_to_ignore: 0,
    initial_delay_ms: 5000,
    multiply_factor: 2.0,
    jitter_factor: 0.0,
    maximum_backoff_ms: -1,
    entry_lifetime_ms: -1,
    always_use_initial_delay: false,
};

/// SerialWorker::WorkItem: holds a run's parameters, helpers and results; it moves to the pool for DoWork and back.
pub trait WorkItem: Send + Sized + 'static {
    /// DoWork, on a pool thread.
    fn do_work(&mut self);

    /// FollowupWork, on the origin after DoWork, for work that is part of the run but cannot run on the pool:
    /// it hands the item to `closure` once done.
    fn followup_work(self: Box<Self>, closure: Box<dyn FnOnce(Box<Self>)>) {
        closure(self);
    }
}

/// The subclass's half of SerialWorker.
pub trait SerialWorkerClient: 'static {
    type Item: WorkItem;
    /// CreateWorkItem: a new item for a run.
    fn create_work_item(&self) -> Box<Self::Item>;
    /// OnWorkFinished, on the origin once a run's work and followup are done; true on success.
    fn on_work_finished(&self, work_item: Box<Self::Item>) -> bool;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Cancelled,
    Idle,
    /// DoWork posted to the pool, until its followup finishes.
    Working,
    /// WorkNow while Working: the work runs again.
    Pending,
}

pub struct SerialWorker<C: SerialWorkerClient> {
    client: C,
    pool: Rc<ThreadPool>,
    state: Cell<State>,
    max_number_of_retries: i32,
    backoff_entry: RefCell<BackoffEntry>,
    retry_timer: OneShotTimer,
    weak_self: Weak<SerialWorker<C>>,
}

impl<C: SerialWorkerClient> SerialWorker<C> {
    /// A worker whose work runs on `pool` and whose replies, retries and clock are its runner's. A failure is
    /// retried up to `max_number_of_retries` times, after `backoff_policy`'s delays.
    pub fn new(
        client: C,
        pool: Rc<ThreadPool>,
        max_number_of_retries: i32,
        backoff_policy: Option<Policy>,
    ) -> Rc<Self> {
        let clock: Rc<dyn TickClock> = pool.task_runner().clone();
        let retry_timer = OneShotTimer::new(pool.task_runner());
        Rc::new_cyclic(|weak_self| Self {
            client,
            pool,
            state: Cell::new(State::Idle),
            max_number_of_retries,
            backoff_entry: RefCell::new(BackoffEntry::new(
                backoff_policy.unwrap_or(DEFAULT_BACKOFF_POLICY),
                clock,
            )),
            retry_timer,
            weak_self: weak_self.clone(),
        })
    }

    pub fn client(&self) -> &C {
        &self.client
    }

    /// WorkNow: unless already scheduled, posts the work. Not a retry, so the failure count resets and a pending
    /// retry is cancelled.
    pub fn work_now(&self) {
        self.backoff_entry.borrow_mut().reset();
        self.retry_timer.stop();
        self.work_now_internal();
    }

    fn work_now_internal(&self) {
        match self.state.get() {
            State::Idle => {
                self.post_work(self.client.create_work_item());
                self.state.set(State::Working);
            }
            // Remember to work again after DoWork finishes.
            State::Working => self.state.set(State::Pending),
            State::Cancelled | State::Pending => {}
        }
    }

    /// Cancel: no more work is scheduled, and a run in flight ends without OnWorkFinished.
    pub fn cancel(&self) {
        self.state.set(State::Cancelled);
    }

    pub fn is_cancelled(&self) -> bool {
        self.state.get() == State::Cancelled
    }

    /// DoWork on the pool, replying to OnDoWorkFinished through a weak reference, so a worker dropped meanwhile
    /// drops the item with the reply.
    fn post_work(&self, mut work_item: Box<C::Item>) {
        let weak = self.weak_self.clone();
        self.pool.post_task_and_reply_with_result(
            from_here!(),
            move || {
                work_item.do_work();
                work_item
            },
            move |work_item| {
                if let Some(worker) = weak.upgrade() {
                    worker.on_do_work_finished(work_item);
                }
            },
        );
    }

    fn on_do_work_finished(&self, work_item: Box<C::Item>) {
        match self.state.get() {
            State::Cancelled => {}
            State::Working => {
                let weak = self.weak_self.clone();
                work_item.followup_work(Box::new(move |work_item| {
                    if let Some(worker) = weak.upgrade() {
                        worker.on_followup_work_finished(work_item);
                    }
                }));
            }
            State::Pending => self.rerun_work(work_item),
            State::Idle => panic!("DoWork finished on an idle SerialWorker"),
        }
    }

    fn on_followup_work_finished(&self, work_item: Box<C::Item>) {
        match self.state.get() {
            State::Cancelled => {}
            State::Working => {
                self.state.set(State::Idle);
                let succeeded = self.client.on_work_finished(work_item);
                let mut backoff_entry = self.backoff_entry.borrow_mut();
                if succeeded || backoff_entry.failure_count() >= self.max_number_of_retries {
                    backoff_entry.reset();
                } else {
                    backoff_entry.inform_of_request(false);
                    let delay = backoff_entry.get_time_until_release();
                    drop(backoff_entry);
                    let weak = self.weak_self.clone();
                    let retry: OnceClosure = Box::new(move || {
                        if let Some(worker) = weak.upgrade() {
                            worker.work_now_internal();
                        }
                    });
                    self.retry_timer.start(from_here!(), delay, retry);
                }
            }
            State::Pending => self.rerun_work(work_item),
            State::Idle => panic!("a followup finished on an idle SerialWorker"),
        }
    }

    /// RerunWork: WorkNow came while working, so the work runs again at once on the same item, which is not
    /// handed to the client, whose result would be stale.
    fn rerun_work(&self, work_item: Box<C::Item>) {
        assert_eq!(
            self.state.get(),
            State::Pending,
            "a rerun follows WorkNow while working"
        );
        self.state.set(State::Working);
        self.post_work(work_item);
    }

    pub fn get_backoff_entry_for_testing(&self) -> std::cell::Ref<'_, BackoffEntry> {
        self.backoff_entry.borrow()
    }

    pub fn get_retry_timer_for_testing(&self) -> &OneShotTimer {
        &self.retry_timer
    }

    /// GetFailureCount.
    pub fn get_failure_count(&self) -> i32 {
        self.backoff_entry.borrow().failure_count()
    }
}
