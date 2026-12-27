//! Chromium net/http/http_response_body_drainer.cc at 159.0.8154.112: reads the short rest of a body that nobody wants any more, so that
//! its connection carries another request. HttpNetworkSession, which owns the drainers there, is their own callbacks here: a drainer
//! lives until its read or its timer finished it.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use super::http_stream::HttpStream;
use crate::base::io_buffer::IoBuffer;
use crate::base::net_errors::*;
use crate::base::single_thread_task_runner::{DelayedTaskHandle, SingleThreadTaskRunner};
use crate::base::time::TimeDelta;

/// kDrainBodyBufferSize: a body with more bytes left than this has its connection closed.
const K_DRAIN_BODY_BUFFER_SIZE: usize = 16384;
const K_TIMEOUT_IN_SECONDS: i64 = 5;

pub struct HttpResponseBodyDrainer {
    stream: Rc<dyn HttpStream>,
    read_buf: IoBuffer,
    total_read: Cell<usize>,
    timer: RefCell<Option<DelayedTaskHandle>>,
}

impl HttpResponseBodyDrainer {
    /// Start: takes `stream` over, whose response's head was read.
    pub fn start(stream: Rc<dyn HttpStream>, task_runner: &Rc<SingleThreadTaskRunner>) {
        let this = Rc::new(Self {
            stream,
            read_buf: IoBuffer::new(K_DRAIN_BODY_BUFFER_SIZE),
            total_read: Cell::new(0),
            timer: RefCell::new(None),
        });
        let rv = this.drain(None);
        if rv != ERR_IO_PENDING {
            return this.finish(rv);
        }
        let drainer = this.clone();
        let timer = task_runner.post_cancelable_delayed_task(
            crate::from_here!(),
            Box::new(move || drainer.finish(ERR_TIMED_OUT)),
            TimeDelta::from_seconds(K_TIMEOUT_IN_SECONDS),
        );
        *this.timer.borrow_mut() = Some(timer);
    }

    /// DoLoop: takes what a read answered, if one did, and reads on until one waits.
    fn drain(self: &Rc<Self>, mut result: Option<NetError>) -> NetError {
        loop {
            if let Some(result) = result {
                if result < 0 {
                    return result;
                }
                let read = usize::try_from(result).expect("a read's count is not negative");
                let total_read = self.total_read.get() + read;
                self.total_read.set(total_read);
                if self.stream.is_response_body_complete() {
                    return OK;
                }
                if total_read >= K_DRAIN_BODY_BUFFER_SIZE {
                    return ERR_RESPONSE_BODY_TOO_BIG_TO_DRAIN;
                }
                if read == 0 {
                    return ERR_CONNECTION_CLOSED;
                }
            }
            let this = self.clone();
            let rv = self.stream.read_response_body(
                &self.read_buf,
                K_DRAIN_BODY_BUFFER_SIZE - self.total_read.get(),
                Box::new(move |result| this.on_io_complete(result)),
            );
            if rv == ERR_IO_PENDING {
                return rv;
            }
            result = Some(rv);
        }
    }

    fn on_io_complete(self: &Rc<Self>, result: NetError) {
        let rv = self.drain(Some(result));
        if rv != ERR_IO_PENDING {
            if let Some(timer) = self.timer.take() {
                timer.cancel_task();
            }
            self.finish(rv);
        }
    }

    fn finish(&self, result: NetError) {
        self.stream
            .close(result < 0 || !self.stream.can_reuse_connection());
        self.stream.destroy();
    }
}
