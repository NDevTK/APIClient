//! Chromium net/base/upload_bytes_element_reader.cc at 159.0.8154.112: an element of a request body made of
//! bytes in memory. It owns them, which is UploadOwnedBytesElementReader's job in Chrome; Chrome's
//! UploadBytesElementReader borrows bytes its caller keeps alive, which a Rust owner moves in instead.

use super::io_buffer::IoBuffer;
use super::net_errors::*;
use super::upload_element_reader::{CompletionOnceCallback, UploadElementReader};

pub struct UploadBytesElementReader {
    bytes: Vec<u8>,
    offset: usize,
}

impl UploadBytesElementReader {
    pub fn new(bytes: Vec<u8>) -> Self {
        Self { bytes, offset: 0 }
    }

    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }
}

impl UploadElementReader for UploadBytesElementReader {
    /// Init: rewinds; the bytes are ready at once.
    fn init(&mut self, _callback: CompletionOnceCallback) -> NetError {
        self.offset = 0;
        OK
    }

    fn get_content_length(&self) -> u64 {
        self.bytes.len() as u64
    }

    fn bytes_remaining(&self) -> u64 {
        (self.bytes.len() - self.offset) as u64
    }

    fn is_in_memory(&self) -> bool {
        true
    }

    /// Read: as many of the remaining bytes as `buf_length` allows, at once.
    fn read(
        &mut self,
        buf: &IoBuffer,
        buf_length: usize,
        _callback: CompletionOnceCallback,
    ) -> NetError {
        let n = buf_length.min(self.bytes.len() - self.offset);
        buf.span_mut()[..n].copy_from_slice(&self.bytes[self.offset..self.offset + n]);
        self.offset += n;
        NetError::try_from(n).expect("a read's length fits a net result")
    }
}
