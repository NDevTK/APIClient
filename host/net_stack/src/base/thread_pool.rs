//! base::ThreadPool's PostTaskAndReplyWithResult (base/task/thread_pool.h at 159.0.8154.112) for a component that
//! lives on one SingleThreadTaskRunner, the origin, and blocks on files or the OS elsewhere. A task runs on a
//! thread of its own (MayBlock, CONTINUE_ON_SHUTDOWN: nothing joins it), and its reply is posted back to the origin
//! as a task. Another thread posts to the origin through an OriginTaskRunner, as Chrome's code posts to a
//! SingleThreadTaskRunner it took on the origin.
//!
//! What crosses threads waits in one queue until the origin's loop delivers it onto its runner; the loop waits on
//! the queue when it has nothing due (wait_for_posted). Reusing threads, as Chrome's pool does, is not ported: no
//! task can observe which thread runs it.

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::rc::Rc;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use super::location::Location;
use super::single_thread_task_runner::SingleThreadTaskRunner;

/// A task another thread posts to the origin.
pub type CrossThreadClosure = Box<dyn FnOnce() + Send>;

/// A registered reply, which takes its task's result.
type Reply = Box<dyn FnOnce(Box<dyn Any + Send>)>;

/// One item waiting for the origin.
enum Posted {
    /// A pool task's result, for the reply registered under the id.
    Reply(u64, Box<dyn Any + Send>),
    /// A task another thread posted.
    Task(Location, CrossThreadClosure),
}

#[derive(Default)]
struct Queue {
    posted: VecDeque<Posted>,
    /// Pool tasks started and not yet finished.
    in_flight: usize,
}

#[derive(Default)]
struct Shared {
    queue: Mutex<Queue>,
    posted: Condvar,
}

impl Shared {
    fn push(&self, item: Posted, finished_task: bool) {
        let mut queue = self
            .queue
            .lock()
            .expect("no thread panics holding the pool's queue");
        queue.posted.push_back(item);
        if finished_task {
            queue.in_flight = queue
                .in_flight
                .checked_sub(1)
                .expect("a finished task was counted in flight");
        }
        drop(queue);
        self.posted.notify_all();
    }
}

/// The origin's SingleThreadTaskRunner as another thread holds it: PostTask only.
#[derive(Clone)]
pub struct OriginTaskRunner(Arc<Shared>);

impl OriginTaskRunner {
    pub fn post_task(&self, from_here: Location, task: CrossThreadClosure) {
        self.0.push(Posted::Task(from_here, task), false);
    }
}

/// The pool, held on the origin.
pub struct ThreadPool {
    task_runner: Rc<SingleThreadTaskRunner>,
    shared: Arc<Shared>,
    replies: RefCell<HashMap<u64, Reply>>,
    next_reply_id: Cell<u64>,
}

impl ThreadPool {
    /// A pool whose replies, and whose OriginTaskRunner's tasks, run on `task_runner`.
    pub fn new(task_runner: Rc<SingleThreadTaskRunner>) -> Rc<Self> {
        Rc::new(Self {
            task_runner,
            shared: Arc::default(),
            replies: RefCell::default(),
            next_reply_id: Cell::new(0),
        })
    }

    pub fn task_runner(&self) -> &Rc<SingleThreadTaskRunner> {
        &self.task_runner
    }

    /// The origin's runner for other threads.
    pub fn origin_task_runner(&self) -> OriginTaskRunner {
        OriginTaskRunner(self.shared.clone())
    }

    /// PostTaskAndReplyWithResult: `task` on a thread of its own, then `reply` with its result as a task on the
    /// origin.
    pub fn post_task_and_reply_with_result<R: Send + 'static>(
        &self,
        from_here: Location,
        task: impl FnOnce() -> R + Send + 'static,
        reply: impl FnOnce(R) + 'static,
    ) {
        let id = self.next_reply_id.get();
        self.next_reply_id.set(id + 1);
        self.replies.borrow_mut().insert(
            id,
            Box::new(move |result: Box<dyn Any + Send>| {
                reply(
                    *result
                        .downcast::<R>()
                        .expect("a reply takes its own task's result"),
                );
            }),
        );
        self.shared
            .queue
            .lock()
            .expect("no thread panics holding the pool's queue")
            .in_flight += 1;
        let shared = self.shared.clone();
        std::thread::Builder::new()
            .name(format!("ThreadPool {}", from_here.function_name()))
            .spawn(move || {
                let result = task();
                shared.push(Posted::Reply(id, Box::new(result)), true);
            })
            .expect("the OS starts a thread");
    }

    /// Moves everything other threads posted onto the origin's runner, in the order it was posted, each as a task
    /// due now.
    pub fn deliver(&self) {
        let posted = std::mem::take(
            &mut self
                .shared
                .queue
                .lock()
                .expect("no thread panics holding the pool's queue")
                .posted,
        );
        for item in posted {
            match item {
                Posted::Task(from_here, task) => self.task_runner.post_task(from_here, task),
                Posted::Reply(id, result) => {
                    let reply = self
                        .replies
                        .borrow_mut()
                        .remove(&id)
                        .expect("each reply is registered once and delivered once");
                    self.task_runner
                        .post_task(crate::from_here!(), Box::new(move || reply(result)));
                }
            }
        }
    }

    /// Blocks while nothing waits for delivery and a pool task runs; true when something waits, false when nothing
    /// does and no pool task runs. Both are read under one lock, since a finishing task posts its reply and leaves
    /// the count in one step: two reads could miss the reply and the task both.
    pub fn wait_for_posted_while_task_in_flight(&self) -> bool {
        let queue = self
            .shared
            .queue
            .lock()
            .expect("no thread panics holding the pool's queue");
        let queue = self
            .shared
            .posted
            .wait_while(queue, |q| q.posted.is_empty() && q.in_flight > 0)
            .expect("no thread panics holding the pool's queue");
        !queue.posted.is_empty()
    }

    /// Blocks until another thread posted something not yet delivered, or `timeout` passes; true when something
    /// waits.
    pub fn wait_for_posted(&self, timeout: Option<Duration>) -> bool {
        let queue = self
            .shared
            .queue
            .lock()
            .expect("no thread panics holding the pool's queue");
        let wait = |q: &mut Queue| q.posted.is_empty();
        let queue = match timeout {
            None => self
                .shared
                .posted
                .wait_while(queue, wait)
                .expect("no thread panics holding the pool's queue"),
            Some(timeout) => {
                self.shared
                    .posted
                    .wait_timeout_while(queue, timeout, wait)
                    .expect("no thread panics holding the pool's queue")
                    .0
            }
        };
        !queue.posted.is_empty()
    }
}
