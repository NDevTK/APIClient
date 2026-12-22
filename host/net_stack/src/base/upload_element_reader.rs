//! Chromium net/base/upload_element_reader.h at 159.0.8154.112: one element of a request body, which
//! ElementsUploadDataStream reads in order.

use super::io_buffer::IoBuffer;
use super::net_errors::NetError;

/// CompletionOnceCallback: run once with the result of an operation that answered ERR_IO_PENDING. It returns the
/// result of the operation the layer above waits on when this completion finished that one too, for the task that
/// ran it to hand on, as Chrome's callback would run the next callback up the chain.
pub type CompletionOnceCallback = Box<dyn FnOnce(NetError) -> Option<NetError>>;

pub trait UploadElementReader {
    /// Init: rewinds the element, aborting a pending Init or Read. OK, an error, or ERR_IO_PENDING, after which
    /// `callback` is run with the result. Every other method needs an Init that succeeded.
    fn init(&mut self, callback: CompletionOnceCallback) -> NetError;

    /// GetContentLength: the element's length in bytes.
    fn get_content_length(&self) -> u64;

    /// BytesRemaining: how many bytes are left to read.
    fn bytes_remaining(&self) -> u64;

    /// IsInMemory: every byte is in memory, so Init and Read complete at once.
    fn is_in_memory(&self) -> bool {
        false
    }

    /// Read: up to `buf_length` bytes into `buf`, which must be more than 0: the count read, an error, or
    /// ERR_IO_PENDING, after which `callback` is run with one of those and the reader keeps `buf` until then.
    fn read(
        &mut self,
        buf: &IoBuffer,
        buf_length: usize,
        callback: CompletionOnceCallback,
    ) -> NetError;
}
