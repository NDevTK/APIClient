//! Chromium net/base/elements_upload_data_stream_unittest.cc at 159.0.8154.112, case for case. The test's run
//! loop is RunLoop: it runs the tasks the readers post, each returning the stream's completion when it finished
//! the operation the test waits on, as TestCompletionCallback would receive it.
//!
//! The network process holds no file: the zone reads one and sends its bytes. So File, FileSmallerThanLength and
//! FileChanged, which test UploadFileElementReader itself, are not ported, and the cases that use a file element
//! to test the stream use FileLikeElementReader, whose Init and Read complete in a posted task as the file
//! reader's do.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use super::elements_upload_data_stream::ElementsUploadDataStream;
use super::io_buffer::IoBuffer;
use super::net_errors::*;
use super::upload_bytes_element_reader::UploadBytesElementReader;
use super::upload_data_stream::UploadDataStream;
use super::upload_element_reader::{CompletionOnceCallback, UploadElementReader};
use super::upload_progress::UploadProgress;

const K_TEST_DATA: &[u8] = b"0123456789";
const K_TEST_BUFFER_SIZE: usize = 1 << 14;

type Task = Box<dyn FnOnce() -> Option<NetError>>;

/// The test's single-threaded task runner and its run loop.
#[derive(Clone, Default)]
struct RunLoop(Rc<RefCell<VecDeque<Task>>>);

impl RunLoop {
    fn post(&self, task: Task) {
        self.0.borrow_mut().push_back(task);
    }

    fn pop(&self) -> Option<Task> {
        self.0.borrow_mut().pop_front()
    }

    /// TestCompletionCallback::WaitForResult: runs tasks until one completes the operation waited on.
    fn wait_for_result(&self) -> NetError {
        loop {
            let task = self.pop().expect("a task runs while the callback waits");
            if let Some(result) = task() {
                return result;
            }
        }
    }

    /// RunLoop::RunUntilIdle: runs every task, answering the completions they made.
    fn run_until_idle(&self) -> Vec<NetError> {
        let mut completed = Vec::new();
        while let Some(task) = self.pop() {
            completed.extend(task());
        }
        completed
    }
}

fn bytes_reader(bytes: &[u8]) -> Box<dyn UploadElementReader> {
    Box::new(UploadBytesElementReader::new(bytes.to_vec()))
}

/// ReadFromUploadDataStream: every byte left in the stream.
fn read_from_upload_data_stream(
    stream: &Rc<RefCell<ElementsUploadDataStream>>,
    tasks: &RunLoop,
) -> Vec<u8> {
    let mut data_read = Vec::new();
    let buf = IoBuffer::new(K_TEST_BUFFER_SIZE);
    while !stream.borrow().is_eof() {
        let result = stream.borrow_mut().read(&buf, K_TEST_BUFFER_SIZE);
        let bytes_read = if result != ERR_IO_PENDING {
            result
        } else {
            tasks.wait_for_result()
        };
        let bytes_read = usize::try_from(bytes_read).expect("a read succeeds");
        data_read.extend_from_slice(&buf.span()[..bytes_read]);
    }
    data_read
}

/// What MockUploadElementReader's Init does, once: return a result, or return ERR_IO_PENDING and post it.
#[derive(Clone, Copy)]
enum InitExpectation {
    Return(NetError),
    Async(NetError),
}

/// MockUploadElementReader: an element whose Init and Read do what the test expects of them, each once.
struct MockUploadElementReader {
    content_length: u64,
    bytes_remaining: u64,
    is_in_memory: bool,
    tasks: RunLoop,
    init: Option<InitExpectation>,
    /// SetReadExpectation's result.
    read: Option<NetError>,
}

impl MockUploadElementReader {
    fn new(content_length: usize, is_in_memory: bool, tasks: &RunLoop) -> Self {
        Self {
            content_length: content_length as u64,
            bytes_remaining: content_length as u64,
            is_in_memory,
            tasks: tasks.clone(),
            init: None,
            read: None,
        }
    }

    fn expect_init(mut self, init: InitExpectation) -> Self {
        self.init = Some(init);
        self
    }

    /// SetAsyncInitExpectation.
    fn set_async_init_expectation(self, result: NetError) -> Self {
        self.expect_init(InitExpectation::Async(result))
    }

    /// SetReadExpectation.
    fn set_read_expectation(mut self, result: NetError) -> Self {
        self.read = Some(result);
        self
    }
}

impl UploadElementReader for MockUploadElementReader {
    fn init(&mut self, callback: CompletionOnceCallback) -> NetError {
        match self.init.take().expect("Init is called once, as expected") {
            InitExpectation::Return(result) => result,
            InitExpectation::Async(result) => {
                self.tasks.post(Box::new(move || callback(result)));
                ERR_IO_PENDING
            }
        }
    }

    fn get_content_length(&self) -> u64 {
        self.content_length
    }

    fn bytes_remaining(&self) -> u64 {
        self.bytes_remaining
    }

    fn is_in_memory(&self) -> bool {
        self.is_in_memory
    }

    fn read(
        &mut self,
        _buf: &IoBuffer,
        _buf_length: usize,
        callback: CompletionOnceCallback,
    ) -> NetError {
        let read_result = self.read.take().expect("Read is called once, as expected");
        if let Ok(n) = u64::try_from(read_result) {
            self.bytes_remaining = self.bytes_remaining.saturating_sub(n);
        }
        if self.is_in_memory {
            return read_result;
        }
        self.tasks.post(Box::new(move || callback(read_result)));
        ERR_IO_PENDING
    }
}

impl Drop for MockUploadElementReader {
    /// gmock's verification: every expected call was made.
    fn drop(&mut self) {
        if !std::thread::panicking() {
            assert!(self.init.is_none(), "an expected Init was not called");
            assert!(self.read.is_none(), "an expected Read was not called");
        }
    }
}

/// SimpleHugeElementReader: an in-memory element of `length` bytes that reads nothing.
struct SimpleHugeElementReader {
    length: u64,
}

impl UploadElementReader for SimpleHugeElementReader {
    fn init(&mut self, _callback: CompletionOnceCallback) -> NetError {
        OK
    }

    fn get_content_length(&self) -> u64 {
        self.length
    }

    fn bytes_remaining(&self) -> u64 {
        self.length
    }

    fn is_in_memory(&self) -> bool {
        true
    }

    fn read(
        &mut self,
        _buf: &IoBuffer,
        _buf_length: usize,
        _callback: CompletionOnceCallback,
    ) -> NetError {
        0
    }
}

/// FileLikeElementReader: bytes read as UploadFileElementReader reads a file's: Init learns the length and
/// Read copies, each in a posted task, and Init aborts a pending Init or Read.
struct FileLikeElementReader {
    bytes: Vec<u8>,
    tasks: RunLoop,
    content_length: Rc<RefCell<u64>>,
    bytes_remaining: Rc<RefCell<u64>>,
    /// Advanced by Init, so a task of an aborted operation does nothing.
    generation: Rc<RefCell<u64>>,
}

impl FileLikeElementReader {
    fn boxed(bytes: &[u8], tasks: &RunLoop) -> Box<dyn UploadElementReader> {
        Box::new(Self {
            bytes: bytes.to_vec(),
            tasks: tasks.clone(),
            content_length: Rc::default(),
            bytes_remaining: Rc::default(),
            generation: Rc::default(),
        })
    }
}

impl UploadElementReader for FileLikeElementReader {
    fn init(&mut self, callback: CompletionOnceCallback) -> NetError {
        *self.content_length.borrow_mut() = 0;
        *self.bytes_remaining.borrow_mut() = 0;
        *self.generation.borrow_mut() += 1;
        let at = *self.generation.borrow();
        let generation = self.generation.clone();
        let length = self.bytes.len() as u64;
        let (content_length, bytes_remaining) =
            (self.content_length.clone(), self.bytes_remaining.clone());
        self.tasks.post(Box::new(move || {
            if *generation.borrow() != at {
                return None;
            }
            *content_length.borrow_mut() = length;
            *bytes_remaining.borrow_mut() = length;
            callback(OK)
        }));
        ERR_IO_PENDING
    }

    fn get_content_length(&self) -> u64 {
        *self.content_length.borrow()
    }

    fn bytes_remaining(&self) -> u64 {
        *self.bytes_remaining.borrow()
    }

    fn read(
        &mut self,
        buf: &IoBuffer,
        buf_length: usize,
        callback: CompletionOnceCallback,
    ) -> NetError {
        let remaining = *self.bytes_remaining.borrow() as usize;
        let n = remaining.min(buf_length);
        if n == 0 {
            return 0;
        }
        let at = *self.generation.borrow();
        let generation = self.generation.clone();
        let offset = self.bytes.len() - remaining;
        let bytes = self.bytes[offset..offset + n].to_vec();
        let (buf, bytes_remaining) = (buf.clone(), self.bytes_remaining.clone());
        self.tasks.post(Box::new(move || {
            if *generation.borrow() != at {
                return None;
            }
            buf.span_mut()[..n].copy_from_slice(&bytes);
            *bytes_remaining.borrow_mut() -= n as u64;
            callback(n as NetError)
        }));
        ERR_IO_PENDING
    }
}

#[test]
fn empty_upload_data() {
    let stream = ElementsUploadDataStream::new(Vec::new(), 0);
    let mut stream = stream.borrow_mut();
    assert_eq!(stream.init(), OK);
    assert!(stream.is_in_memory());
    assert_eq!(stream.size(), 0);
    assert_eq!(stream.position(), 0);
    assert!(stream.is_eof());
}

#[test]
fn consume_all_bytes() {
    let stream = ElementsUploadDataStream::new(vec![bytes_reader(K_TEST_DATA)], 0);
    let mut stream = stream.borrow_mut();
    assert_eq!(stream.init(), OK);
    assert!(stream.is_in_memory());
    assert_eq!(stream.size(), K_TEST_DATA.len() as u64);
    assert_eq!(stream.position(), 0);
    assert!(!stream.is_eof());
    let buf = IoBuffer::new(K_TEST_BUFFER_SIZE);
    while !stream.is_eof() {
        let bytes_read = stream.read(&buf, K_TEST_BUFFER_SIZE);
        assert!(bytes_read >= 0, "not an error");
    }
    assert_eq!(stream.position(), K_TEST_DATA.len() as u64);
    assert!(stream.is_eof());
}

#[test]
fn read_error_sync() {
    let tasks = RunLoop::default();
    // This element cannot be read.
    let reader = MockUploadElementReader::new(K_TEST_DATA.len(), true, &tasks)
        .expect_init(InitExpectation::Return(OK))
        .set_read_expectation(ERR_FAILED);
    // This element is ignored because of the error from the previous reader.
    let stream =
        ElementsUploadDataStream::new(vec![Box::new(reader), bytes_reader(K_TEST_DATA)], 0);
    let mut stream = stream.borrow_mut();

    assert_eq!(stream.init(), OK);
    assert_eq!(stream.size(), K_TEST_DATA.len() as u64 * 2);
    assert_eq!(stream.position(), 0);
    assert!(!stream.is_eof());

    // A buffer filled with non-zero data.
    let buf = IoBuffer::new(K_TEST_BUFFER_SIZE);
    buf.span_mut().fill(0xff);

    assert_eq!(stream.read(&buf, K_TEST_BUFFER_SIZE), ERR_FAILED);
    assert_eq!(stream.position(), 0);
    assert!(!stream.is_eof());

    // The buffer is untouched.
    assert_eq!(buf.span().iter().filter(|&&b| b == 0).count(), 0);
}

#[test]
fn read_error_async() {
    let tasks = RunLoop::default();
    // This element cannot be read.
    let reader = MockUploadElementReader::new(K_TEST_DATA.len(), false, &tasks)
        .set_async_init_expectation(OK)
        .set_read_expectation(ERR_FAILED);
    // This element is ignored because of the error from the previous reader.
    let stream =
        ElementsUploadDataStream::new(vec![Box::new(reader), bytes_reader(K_TEST_DATA)], 0);

    assert_eq!(stream.borrow_mut().init(), ERR_IO_PENDING);
    assert_eq!(tasks.wait_for_result(), OK);
    assert_eq!(stream.borrow().size(), K_TEST_DATA.len() as u64 * 2);
    assert_eq!(stream.borrow().position(), 0);
    assert!(!stream.borrow().is_eof());

    // A buffer filled with non-zero data.
    let buf = IoBuffer::new(K_TEST_BUFFER_SIZE);
    buf.span_mut().fill(0xff);

    assert_eq!(
        stream.borrow_mut().read(&buf, K_TEST_BUFFER_SIZE),
        ERR_IO_PENDING
    );
    assert_eq!(tasks.wait_for_result(), ERR_FAILED);
    assert_eq!(stream.borrow().position(), 0);
    assert!(!stream.borrow().is_eof());

    // The buffer is untouched.
    assert_eq!(buf.span().iter().filter(|&&b| b == 0).count(), 0);
}

#[test]
fn file_and_bytes() {
    let tasks = RunLoop::default();
    // The file element is the range of 4 bytes at offset 1.
    let file_range = &K_TEST_DATA[1..5];
    let stream = ElementsUploadDataStream::new(
        vec![
            FileLikeElementReader::boxed(file_range, &tasks),
            bytes_reader(K_TEST_DATA),
        ],
        0,
    );
    let stream_size = (K_TEST_DATA.len() + file_range.len()) as u64;
    assert_eq!(stream.borrow_mut().init(), ERR_IO_PENDING);
    assert_eq!(tasks.wait_for_result(), OK);
    assert!(!stream.borrow().is_in_memory());
    assert_eq!(stream.borrow().size(), stream_size);
    assert_eq!(stream.borrow().position(), 0);
    assert!(!stream.borrow().is_eof());
    let buf = IoBuffer::new(K_TEST_BUFFER_SIZE);
    while !stream.borrow().is_eof() {
        let result = stream.borrow_mut().read(&buf, K_TEST_BUFFER_SIZE);
        let bytes_read = if result != ERR_IO_PENDING {
            result
        } else {
            tasks.wait_for_result()
        };
        assert!(bytes_read >= 0, "not an error");
    }
    assert_eq!(stream.borrow().position(), stream_size);
    assert!(stream.borrow().is_eof());
}

/// Init with in-memory readers and readers that are not.
#[test]
fn init_async() {
    let tasks = RunLoop::default();
    let sync = || {
        Box::new(
            MockUploadElementReader::new(K_TEST_DATA.len(), true, &tasks)
                .expect_init(InitExpectation::Return(OK)),
        ) as Box<dyn UploadElementReader>
    };
    let pending = || {
        Box::new(
            MockUploadElementReader::new(K_TEST_DATA.len(), false, &tasks)
                .set_async_init_expectation(OK),
        ) as Box<dyn UploadElementReader>
    };
    let stream =
        ElementsUploadDataStream::new(vec![sync(), sync(), pending(), pending(), sync()], 0);
    assert_eq!(stream.borrow_mut().init(), ERR_IO_PENDING);
    assert_eq!(tasks.wait_for_result(), OK);
}

/// A reader's Init fails asynchronously.
#[test]
fn init_async_failure_async() {
    let tasks = RunLoop::default();
    let reader = MockUploadElementReader::new(K_TEST_DATA.len(), false, &tasks)
        .set_async_init_expectation(ERR_FAILED);
    let stream = ElementsUploadDataStream::new(vec![Box::new(reader)], 0);
    assert_eq!(stream.borrow_mut().init(), ERR_IO_PENDING);
    assert_eq!(tasks.wait_for_result(), ERR_FAILED);
}

/// A reader's Init fails synchronously.
#[test]
fn init_async_failure_sync() {
    let tasks = RunLoop::default();
    let reader = MockUploadElementReader::new(K_TEST_DATA.len(), false, &tasks)
        .set_async_init_expectation(OK);
    let reader2 = MockUploadElementReader::new(K_TEST_DATA.len(), true, &tasks)
        .expect_init(InitExpectation::Return(ERR_FAILED));
    let stream = ElementsUploadDataStream::new(vec![Box::new(reader), Box::new(reader2)], 0);
    assert_eq!(stream.borrow_mut().init(), ERR_IO_PENDING);
    assert_eq!(tasks.wait_for_result(), ERR_FAILED);
}

/// Read with a buffer whose size is the data's.
#[test]
fn read_async_with_exact_size_buffer() {
    let stream = ElementsUploadDataStream::new(vec![bytes_reader(K_TEST_DATA)], 0);
    let mut stream = stream.borrow_mut();
    assert_eq!(stream.init(), OK);
    assert!(stream.is_in_memory());
    assert_eq!(stream.size(), K_TEST_DATA.len() as u64);
    assert_eq!(stream.position(), 0);
    assert!(!stream.is_eof());
    let buf = IoBuffer::new(K_TEST_DATA.len());
    let bytes_read = stream.read(&buf, K_TEST_DATA.len());
    assert_ne!(bytes_read, 0, "not an error");
    assert_eq!(stream.position(), K_TEST_DATA.len() as u64);
    assert!(stream.is_eof());
}

/// Async Read with in-memory readers and readers that are not.
#[test]
fn read_async() {
    let tasks = RunLoop::default();
    let len = K_TEST_DATA.len();
    let sync = || {
        Box::new(
            MockUploadElementReader::new(len, true, &tasks)
                .expect_init(InitExpectation::Return(OK))
                .set_read_expectation(len as NetError),
        ) as Box<dyn UploadElementReader>
    };
    let pending = || {
        Box::new(
            MockUploadElementReader::new(len, false, &tasks)
                .set_async_init_expectation(OK)
                .set_read_expectation(len as NetError),
        ) as Box<dyn UploadElementReader>
    };
    let stream = ElementsUploadDataStream::new(vec![sync(), pending(), sync(), pending()], 0);

    assert_eq!(stream.borrow_mut().init(), ERR_IO_PENDING);
    assert_eq!(tasks.wait_for_result(), OK);

    let buf = IoBuffer::new(K_TEST_BUFFER_SIZE);

    // Consume the first element.
    assert_ne!(stream.borrow_mut().read(&buf, len), 0);
    assert_eq!(
        tasks.run_until_idle(),
        Vec::<NetError>::new(),
        "a read that completed at once runs no callback"
    );

    // Consume the second element.
    assert_eq!(stream.borrow_mut().read(&buf, len), ERR_IO_PENDING);
    assert_ne!(tasks.wait_for_result(), 0);

    // Consume the third and the fourth elements.
    assert_eq!(stream.borrow_mut().read(&buf, len * 2), ERR_IO_PENDING);
    assert_eq!(tasks.wait_for_result(), (len * 2) as NetError);
}

/// MultipleInit: Init again after reading everything rewinds the stream.
#[test]
fn multiple_init() {
    let tasks = RunLoop::default();
    let stream = ElementsUploadDataStream::new(
        vec![
            bytes_reader(K_TEST_DATA),
            FileLikeElementReader::boxed(K_TEST_DATA, &tasks),
        ],
        0,
    );
    let expected_data = [K_TEST_DATA, K_TEST_DATA].concat();

    assert_eq!(stream.borrow_mut().init(), ERR_IO_PENDING);
    assert_eq!(tasks.wait_for_result(), OK);
    assert!(!stream.borrow().is_eof());
    assert_eq!(stream.borrow().size(), K_TEST_DATA.len() as u64 * 2);

    assert_eq!(read_from_upload_data_stream(&stream, &tasks), expected_data);
    assert!(stream.borrow().is_eof());

    // Init again to reset.
    assert_eq!(stream.borrow_mut().init(), ERR_IO_PENDING);
    assert_eq!(tasks.wait_for_result(), OK);
    assert!(!stream.borrow().is_eof());
    assert_eq!(stream.borrow().size(), K_TEST_DATA.len() as u64 * 2);

    assert_eq!(read_from_upload_data_stream(&stream, &tasks), expected_data);
    assert!(stream.borrow().is_eof());
}

/// MultipleInitAsync: as MultipleInit, the two Inits completing through one callback.
#[test]
fn multiple_init_async() {
    let tasks = RunLoop::default();
    let stream = ElementsUploadDataStream::new(
        vec![
            bytes_reader(K_TEST_DATA),
            FileLikeElementReader::boxed(K_TEST_DATA, &tasks),
        ],
        0,
    );
    let expected_data = [K_TEST_DATA, K_TEST_DATA].concat();

    assert_eq!(stream.borrow_mut().init(), ERR_IO_PENDING);
    assert_eq!(tasks.wait_for_result(), OK);
    assert!(!stream.borrow().is_eof());
    assert_eq!(stream.borrow().size(), K_TEST_DATA.len() as u64 * 2);

    assert_eq!(read_from_upload_data_stream(&stream, &tasks), expected_data);
    assert!(stream.borrow().is_eof());

    assert_eq!(stream.borrow_mut().init(), ERR_IO_PENDING);
    assert_eq!(tasks.wait_for_result(), OK);
    assert!(!stream.borrow().is_eof());
    assert_eq!(stream.borrow().size(), K_TEST_DATA.len() as u64 * 2);

    assert_eq!(read_from_upload_data_stream(&stream, &tasks), expected_data);
    assert!(stream.borrow().is_eof());
}

/// InitToReset: Init after a partial read rewinds the stream.
#[test]
fn init_to_reset() {
    let tasks = RunLoop::default();
    let stream = ElementsUploadDataStream::new(
        vec![
            bytes_reader(K_TEST_DATA),
            FileLikeElementReader::boxed(K_TEST_DATA, &tasks),
        ],
        0,
    );
    let expected_data = [K_TEST_DATA, K_TEST_DATA].concat();

    assert_eq!(stream.borrow_mut().init(), ERR_IO_PENDING);
    assert_eq!(tasks.wait_for_result(), OK);
    assert!(!stream.borrow().is_eof());
    assert_eq!(stream.borrow().size(), K_TEST_DATA.len() as u64 * 2);

    // Read some.
    let len = K_TEST_DATA.len() + K_TEST_DATA.len() / 2;
    let buf = IoBuffer::new(len);
    assert_eq!(stream.borrow_mut().read(&buf, len), ERR_IO_PENDING);
    assert_eq!(tasks.wait_for_result(), len as NetError);
    assert_eq!(stream.borrow().position(), len as u64);

    // Init to reset the state.
    assert_eq!(stream.borrow_mut().init(), ERR_IO_PENDING);
    assert_eq!(tasks.wait_for_result(), OK);
    assert!(!stream.borrow().is_eof());
    assert_eq!(stream.borrow().size(), K_TEST_DATA.len() as u64 * 2);

    // Read.
    let buf2 = IoBuffer::new(K_TEST_DATA.len() * 2);
    assert_eq!(stream.borrow_mut().read(&buf2, buf2.size()), ERR_IO_PENDING);
    assert_eq!(tasks.wait_for_result(), buf2.size() as NetError);
    assert_eq!(&*buf2.span(), &expected_data[..]);
}

/// InitDuringAsyncInit: an Init while one is pending cancels it.
#[test]
fn init_during_async_init() {
    let tasks = RunLoop::default();
    let stream = ElementsUploadDataStream::new(
        vec![
            bytes_reader(K_TEST_DATA),
            FileLikeElementReader::boxed(K_TEST_DATA, &tasks),
        ],
        0,
    );
    let expected_data = [K_TEST_DATA, K_TEST_DATA].concat();

    // Start Init.
    assert_eq!(stream.borrow_mut().init(), ERR_IO_PENDING);

    // Init again to cancel the previous one.
    assert_eq!(stream.borrow_mut().init(), ERR_IO_PENDING);
    assert_eq!(tasks.wait_for_result(), OK);
    assert!(!stream.borrow().is_eof());
    assert_eq!(stream.borrow().size(), K_TEST_DATA.len() as u64 * 2);

    // Read.
    let buf2 = IoBuffer::new(K_TEST_DATA.len() * 2);
    assert_eq!(stream.borrow_mut().read(&buf2, buf2.size()), ERR_IO_PENDING);
    assert_eq!(tasks.wait_for_result(), buf2.size() as NetError);
    assert_eq!(&*buf2.span(), &expected_data[..]);
    assert!(stream.borrow().is_eof());

    // The cancelled operation's callback never runs.
    assert_eq!(tasks.run_until_idle(), Vec::<NetError>::new());
}

/// InitDuringAsyncRead: an Init while a read is pending cancels the read.
#[test]
fn init_during_async_read() {
    let tasks = RunLoop::default();
    let stream = ElementsUploadDataStream::new(
        vec![
            bytes_reader(K_TEST_DATA),
            FileLikeElementReader::boxed(K_TEST_DATA, &tasks),
        ],
        0,
    );
    let expected_data = [K_TEST_DATA, K_TEST_DATA].concat();

    assert_eq!(stream.borrow_mut().init(), ERR_IO_PENDING);
    assert_eq!(tasks.wait_for_result(), OK);
    assert!(!stream.borrow().is_eof());
    assert_eq!(stream.borrow().size(), K_TEST_DATA.len() as u64 * 2);

    // Start reading.
    let buf = IoBuffer::new(K_TEST_DATA.len() * 2);
    assert_eq!(stream.borrow_mut().read(&buf, buf.size()), ERR_IO_PENDING);

    // Init to cancel the read.
    assert_eq!(stream.borrow_mut().init(), ERR_IO_PENDING);
    assert_eq!(tasks.wait_for_result(), OK);
    assert!(!stream.borrow().is_eof());
    assert_eq!(stream.borrow().size(), K_TEST_DATA.len() as u64 * 2);

    // Read.
    let buf2 = IoBuffer::new(K_TEST_DATA.len() * 2);
    assert_eq!(stream.borrow_mut().read(&buf2, buf2.size()), ERR_IO_PENDING);
    assert_eq!(tasks.wait_for_result(), buf2.size() as NetError);
    assert_eq!(&*buf2.span(), &expected_data[..]);
    assert!(stream.borrow().is_eof());

    // The cancelled operation's callback never runs.
    assert_eq!(tasks.run_until_idle(), Vec::<NetError>::new());
}

/// TotalSizeOverflow: elements whose lengths total more than u64 holds fail Init.
#[test]
fn total_size_overflow() {
    let stream = ElementsUploadDataStream::new(
        vec![
            Box::new(SimpleHugeElementReader { length: u64::MAX }),
            Box::new(SimpleHugeElementReader { length: 10 }),
        ],
        0,
    );
    assert_eq!(stream.borrow_mut().init(), ERR_FILE_TOO_BIG);
}

/// Not a Chromium case: a Reset invalidates the callbacks the stream handed its readers. FileLikeElementReader
/// drops an aborted operation's task itself, as the file reader does, so InitDuringAsyncInit and
/// InitDuringAsyncRead would pass without this; a mock reader runs its callback whatever happened since.
#[test]
fn reset_invalidates_callbacks() {
    let tasks = RunLoop::default();
    let reader = MockUploadElementReader::new(K_TEST_DATA.len(), false, &tasks)
        .set_async_init_expectation(OK);
    let stream = ElementsUploadDataStream::new(vec![Box::new(reader)], 0);
    assert_eq!(stream.borrow_mut().init(), ERR_IO_PENDING);
    stream.borrow_mut().reset();
    assert_eq!(tasks.run_until_idle(), Vec::<NetError>::new());
    assert_eq!(
        stream.borrow().get_upload_progress(),
        UploadProgress::default(),
        "the aborted Init's completion initialized the stream"
    );
}
