//! Chromium net/filter/mock_source_stream.cc at 155.0.8059.84: a SourceStream answering queued results, each
//! at once (SYNC) or once the test completes it (ASYNC). The test shares it with the stream that reads it, so it
//! lives in an Rc.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;

use super::source_stream::SourceStream;
use super::source_stream_type::SourceStreamType;
use crate::base::completion_once_callback::CompletionOnceCallback;
use crate::base::io_buffer::IoBuffer;
use crate::base::net_errors::{ERR_IO_PENDING, NetError, OK};

/// MockSourceStream::Mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Sync,
    Async,
}

struct QueuedResult {
    data: Vec<u8>,
    error: NetError,
    mode: Mode,
}

/// MockSourceStream.
pub struct MockSourceStream {
    read_one_byte_at_a_time: Cell<bool>,
    always_report_has_more_bytes: Cell<bool>,
    results: RefCell<VecDeque<QueuedResult>>,
    awaiting_completion: Cell<bool>,
    dest_buffer: RefCell<Option<(IoBuffer, usize)>>,
    callback: RefCell<Option<CompletionOnceCallback>>,
    expect_all_input_consumed: Cell<bool>,
}

impl MockSourceStream {
    pub fn new() -> Self {
        Self {
            read_one_byte_at_a_time: Cell::new(false),
            always_report_has_more_bytes: Cell::new(true),
            results: RefCell::new(VecDeque::new()),
            awaiting_completion: Cell::new(false),
            dest_buffer: RefCell::new(None),
            callback: RefCell::new(None),
            expect_all_input_consumed: Cell::new(true),
        }
    }

    /// AddReadResult: the next read answers `data`, or `error` (with no data).
    pub fn add_read_result(&self, data: &[u8], error: NetError, mode: Mode) {
        if error != OK {
            assert!(data.is_empty(), "a result is data or an error");
        } else {
            // FilterSourceStream reads into 32 KiB.
            assert!(data.len() <= 32 * 1024, "a read of {} bytes", data.len());
        }
        let mut results = self.results.borrow_mut();
        if !data.is_empty() && self.read_one_byte_at_a_time.get() {
            results.extend(data.iter().map(|&b| QueuedResult {
                data: vec![b],
                error: OK,
                mode,
            }));
            return;
        }
        results.push_back(QueuedResult {
            data: data.to_vec(),
            error,
            mode,
        });
    }

    /// CompleteNextRead: answers the pending ASYNC read.
    pub fn complete_next_read(&self) {
        assert!(self.awaiting_completion.replace(false), "a read is pending");
        let r = self
            .results
            .borrow_mut()
            .pop_front()
            .expect("a pending read has its result queued");
        assert_eq!(r.mode, Mode::Async);
        let (dest, size) = self
            .dest_buffer
            .borrow_mut()
            .take()
            .expect("a pending read holds its buffer");
        assert!(size >= r.data.len());
        dest.span_mut()[..r.data.len()].copy_from_slice(&r.data);
        let callback = self
            .callback
            .borrow_mut()
            .take()
            .expect("a pending read holds its callback");
        callback(if r.error == OK {
            NetError::try_from(r.data.len()).expect("a read fits an int")
        } else {
            r.error
        });
    }

    pub fn set_read_one_byte_at_a_time(&self, read_one_byte_at_a_time: bool) {
        self.read_one_byte_at_a_time.set(read_one_byte_at_a_time);
    }

    pub fn set_always_report_has_more_bytes(&self, always_report_has_more_bytes: bool) {
        self.always_report_has_more_bytes
            .set(always_report_has_more_bytes);
    }

    pub fn awaiting_completion(&self) -> bool {
        self.awaiting_completion.get()
    }

    pub fn set_expect_all_input_consumed(&self, expect_all_input_consumed: bool) {
        self.expect_all_input_consumed
            .set(expect_all_input_consumed);
    }
}

impl Drop for MockSourceStream {
    fn drop(&mut self) {
        if std::thread::panicking() {
            return;
        }
        assert!(!self.awaiting_completion.get(), "a read is still pending");
        if self.expect_all_input_consumed.get() {
            assert!(
                self.results.borrow().is_empty(),
                "every queued result was read"
            );
        }
    }
}

impl SourceStream for MockSourceStream {
    fn read(
        &self,
        dest_buffer: &IoBuffer,
        buffer_size: usize,
        callback: CompletionOnceCallback,
    ) -> NetError {
        assert!(!self.awaiting_completion.get(), "one read at a time");
        let mut results = self.results.borrow_mut();
        let r = results.front().expect("a read has a queued result");
        assert!(buffer_size >= r.data.len());
        if r.mode == Mode::Async {
            self.awaiting_completion.set(true);
            self.dest_buffer
                .replace(Some((dest_buffer.clone(), buffer_size)));
            self.callback.replace(Some(callback));
            return ERR_IO_PENDING;
        }
        let r = results.pop_front().expect("the front is queued");
        dest_buffer.span_mut()[..r.data.len()].copy_from_slice(&r.data);
        if r.error == OK {
            NetError::try_from(r.data.len()).expect("a read fits an int")
        } else {
            r.error
        }
    }

    fn description(&self) -> String {
        String::new()
    }

    fn may_have_more_bytes(&self) -> bool {
        self.always_report_has_more_bytes.get() || !self.results.borrow().is_empty()
    }

    fn source_type(&self) -> SourceStreamType {
        SourceStreamType::None
    }
}
