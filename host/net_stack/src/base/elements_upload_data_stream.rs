//! Chromium net/base/elements_upload_data_stream.cc at 159.0.8154.112: a body of known length made of elements
//! read in order. A reader that answers ERR_IO_PENDING completes through a callback holding a weak pointer to
//! the stream, which Reset invalidates, so the completion of an aborted Init or Read reaches nothing.

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use super::io_buffer::{DrainableIoBuffer, IoBuffer};
use super::net_errors::*;
use super::upload_data_stream::{UploadDataStream, UploadDataStreamState};
use super::upload_element_reader::{CompletionOnceCallback, UploadElementReader};

pub struct ElementsUploadDataStream {
    state: UploadDataStreamState,
    element_readers: Vec<Box<dyn UploadElementReader>>,
    /// The element the next read starts in.
    element_index: usize,
    /// The error a read failed with, or OK.
    read_error: NetError,
    /// weak_ptr_factory_: the stream itself, and the generation of the weak pointers its callbacks hold, which
    /// ResetInternal's InvalidateWeakPtrs advances.
    this: Weak<RefCell<ElementsUploadDataStream>>,
    weak_generation: u64,
}

/// The weak pointer a callback binds: the stream while it lives and its pointers of this generation are valid.
#[derive(Clone)]
struct WeakStream {
    stream: Weak<RefCell<ElementsUploadDataStream>>,
    generation: u64,
}

impl WeakStream {
    /// Runs `f` on the stream if the pointer is still valid; otherwise nothing runs.
    fn run(
        self,
        f: impl FnOnce(&mut ElementsUploadDataStream) -> Option<NetError>,
    ) -> Option<NetError> {
        let stream = self.stream.upgrade()?;
        let mut stream = stream.borrow_mut();
        if stream.weak_generation != self.generation {
            return None;
        }
        f(&mut stream)
    }
}

impl ElementsUploadDataStream {
    pub fn new(
        element_readers: Vec<Box<dyn UploadElementReader>>,
        identifier: i64,
    ) -> Rc<RefCell<Self>> {
        Rc::new_cyclic(|this| {
            RefCell::new(Self {
                state: UploadDataStreamState::new(false, false, identifier),
                element_readers,
                element_index: 0,
                read_error: OK,
                this: this.clone(),
                weak_generation: 0,
            })
        })
    }

    /// CreateWithReader: a stream of one element, with the unspecified identifier 0.
    pub fn create_with_reader(reader: Box<dyn UploadElementReader>) -> Rc<RefCell<Self>> {
        Self::new(vec![reader], 0)
    }

    fn weak(&self) -> WeakStream {
        WeakStream {
            stream: self.this.clone(),
            generation: self.weak_generation,
        }
    }

    /// InitElements: runs Init on every element from `start_index`, then sets the size to their total.
    fn init_elements(&mut self, start_index: usize) -> NetError {
        for i in start_index..self.element_readers.len() {
            let weak = self.weak();
            let callback: CompletionOnceCallback = Box::new(move |result| {
                weak.run(|stream| stream.on_init_element_completed(i, result))
            });
            let reader = &mut self.element_readers[i];
            let result = reader.init(callback);
            debug_assert!(result != ERR_IO_PENDING || !reader.is_in_memory());
            debug_assert!(result <= OK);
            if result != OK {
                return result;
            }
        }
        let total_size = self
            .element_readers
            .iter()
            .try_fold(0u64, |total, r| total.checked_add(r.get_content_length()));
        let Some(total_size) = total_size else {
            return ERR_FILE_TOO_BIG;
        };
        self.set_size(total_size);
        OK
    }

    /// OnInitElementCompleted: element `index` finished Init; the next ones are initialized, and the stream's
    /// Init completes on an error or once every element is done.
    fn on_init_element_completed(&mut self, index: usize, result: NetError) -> Option<NetError> {
        debug_assert_ne!(result, ERR_IO_PENDING);
        let mut result = result;
        if result == OK {
            result = self.init_elements(index + 1);
        }
        if result == ERR_IO_PENDING {
            return None;
        }
        self.on_init_completed(result)
    }

    /// ReadElements: fills `buf` from the elements in order: the bytes read, the read's error, or ERR_IO_PENDING,
    /// in which case the pending element's callback holds `buf`.
    fn read_elements(&mut self, mut buf: DrainableIoBuffer) -> NetError {
        while self.read_error == OK && self.element_index < self.element_readers.len() {
            let weak = self.weak();
            let reader = &mut self.element_readers[self.element_index];
            if reader.bytes_remaining() == 0 {
                self.element_index += 1;
                continue;
            }
            if buf.bytes_remaining() == 0 {
                break;
            }
            let pending = buf.clone();
            let callback: CompletionOnceCallback = Box::new(move |result| {
                weak.run(|stream| stream.on_read_element_completed(pending, result))
            });
            let result = reader.read(&buf.data(), buf.bytes_remaining(), callback);
            if result == ERR_IO_PENDING {
                return ERR_IO_PENDING;
            }
            self.process_read_result(&mut buf, result);
        }
        if buf.bytes_consumed() > 0 {
            return NetError::try_from(buf.bytes_consumed())
                .expect("a read's length fits a net result");
        }
        self.read_error
    }

    /// OnReadElementCompleted: an element's read finished; reading resumes, and the stream's Read completes once
    /// ReadElements answers.
    fn on_read_element_completed(
        &mut self,
        mut buf: DrainableIoBuffer,
        result: NetError,
    ) -> Option<NetError> {
        self.process_read_result(&mut buf, result);
        let result = self.read_elements(buf);
        if result == ERR_IO_PENDING {
            return None;
        }
        self.on_read_completed(result)
    }

    /// ProcessReadResult: a count is consumed from `buf`; an error is kept, ending the read.
    fn process_read_result(&mut self, buf: &mut DrainableIoBuffer, result: NetError) {
        debug_assert_ne!(result, ERR_IO_PENDING);
        debug_assert_eq!(self.read_error, OK);
        match usize::try_from(result) {
            Ok(n) => buf.did_consume(n),
            Err(_) => self.read_error = result,
        }
    }
}

impl UploadDataStream for ElementsUploadDataStream {
    fn state(&self) -> &UploadDataStreamState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut UploadDataStreamState {
        &mut self.state
    }

    fn init_internal(&mut self) -> NetError {
        self.init_elements(0)
    }

    fn read_internal(&mut self, buf: &IoBuffer, buf_len: usize) -> NetError {
        debug_assert!(buf_len > 0);
        self.read_elements(DrainableIoBuffer::new(buf.clone(), buf_len))
    }

    /// IsInMemory: every element is.
    fn is_in_memory(&self) -> bool {
        self.element_readers.iter().all(|r| r.is_in_memory())
    }

    fn get_element_readers(&self) -> Option<&[Box<dyn UploadElementReader>]> {
        Some(&self.element_readers)
    }

    fn reset_internal(&mut self) {
        self.weak_generation += 1;
        self.read_error = OK;
        self.element_index = 0;
    }
}
