//! Chromium net/base/chunked_upload_data_stream.cc at 159.0.8154.112: a body of unknown length, appended to while
//! it is sent, which HTTP/1.1 frames with chunked transfer coding.

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use super::io_buffer::IoBuffer;
use super::net_errors::*;
use super::upload_data_stream::{UploadDataStream, UploadDataStreamState};

pub struct ChunkedUploadDataStream {
    state: UploadDataStreamState,
    upload_data: Vec<Vec<u8>>,
    /// The element and the offset in it the next read starts at.
    read_index: usize,
    read_offset: usize,
    all_data_appended: bool,
    /// The buffer of a read that waits for data, and its length.
    read_buffer: Option<(IoBuffer, usize)>,
}

/// ChunkedUploadDataStream::Writer: appends to a stream it does not keep alive, so its user need not know
/// whether the stream's owner has dropped it.
pub struct Writer {
    upload_data_stream: Weak<RefCell<ChunkedUploadDataStream>>,
}

/// A Writer's AppendData found its stream gone, which Chrome answers false.
#[derive(Debug, PartialEq, Eq)]
pub struct StreamGone;

impl Writer {
    /// AppendData: the stream's AppendData, whose completion of a read that waited for data is returned.
    pub fn append_data(&self, data: &[u8], is_done: bool) -> Result<Option<NetError>, StreamGone> {
        let stream = self.upload_data_stream.upgrade().ok_or(StreamGone)?;
        let completion = stream.borrow_mut().append_data(data, is_done);
        Ok(completion)
    }
}

impl ChunkedUploadDataStream {
    /// CreateWriter: a Writer for `stream`. Every writer of a stream appends to it, and none may append once one
    /// appended its last data.
    pub fn create_writer(stream: &Rc<RefCell<Self>>) -> Writer {
        Writer {
            upload_data_stream: Rc::downgrade(stream),
        }
    }

    pub fn new(identifier: i64, has_null_source: bool) -> Self {
        Self {
            state: UploadDataStreamState::new(true, has_null_source, identifier),
            upload_data: Vec::new(),
            read_index: 0,
            read_offset: 0,
            all_data_appended: false,
            read_buffer: None,
        }
    }

    /// AppendData: adds `data`, the last of the body when `is_done`. A read waiting for data completes, and its
    /// result is returned for the owner to hand to the reader.
    pub fn append_data(&mut self, data: &[u8], is_done: bool) -> Option<NetError> {
        debug_assert!(!self.all_data_appended);
        debug_assert!(!data.is_empty() || is_done);
        if !data.is_empty() {
            self.upload_data.push(data.to_vec());
        }
        self.all_data_appended = is_done;
        let (buf, buf_len) = self.read_buffer.take()?;
        let result = self.read_chunk(&buf, buf_len);
        debug_assert!(result >= 0);
        self.on_read_completed(result)
    }

    /// ReadChunk: copies what has been appended; ERR_IO_PENDING when nothing is there and more is to come.
    fn read_chunk(&mut self, buf: &IoBuffer, buf_len: usize) -> NetError {
        let mut bytes_read = 0;
        {
            let mut out = buf.span_mut();
            while self.read_index < self.upload_data.len() && bytes_read < buf_len {
                let data = &self.upload_data[self.read_index];
                let n = (buf_len - bytes_read).min(data.len() - self.read_offset);
                out[bytes_read..bytes_read + n]
                    .copy_from_slice(&data[self.read_offset..self.read_offset + n]);
                bytes_read += n;
                self.read_offset += n;
                if self.read_offset == data.len() {
                    self.read_index += 1;
                    self.read_offset = 0;
                }
            }
        }
        debug_assert!(bytes_read <= buf_len);
        if bytes_read == 0 && !self.all_data_appended {
            return ERR_IO_PENDING;
        }
        if self.read_index == self.upload_data.len() && self.all_data_appended {
            self.set_is_final_chunk();
        }
        NetError::try_from(bytes_read).expect("a read's length fits a net result")
    }
}

impl UploadDataStream for ChunkedUploadDataStream {
    fn state(&self) -> &UploadDataStreamState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut UploadDataStreamState {
        &mut self.state
    }

    fn init_internal(&mut self) -> NetError {
        debug_assert!(self.read_buffer.is_none());
        debug_assert_eq!((self.read_index, self.read_offset), (0, 0));
        OK
    }

    fn read_internal(&mut self, buf: &IoBuffer, buf_len: usize) -> NetError {
        debug_assert!(buf_len > 0);
        debug_assert!(self.read_buffer.is_none());
        let result = self.read_chunk(buf, buf_len);
        if result == ERR_IO_PENDING {
            self.read_buffer = Some((buf.clone(), buf_len));
        }
        result
    }

    fn reset_internal(&mut self) {
        self.read_buffer = None;
        self.read_index = 0;
        self.read_offset = 0;
    }
}
