//! Chromium net/filter/source_stream.h at 159.0.8154.112: a producer of bytes, the body's own or a decoder's.
//!
//! An implementor lives in an Rc and its methods take &self, since a read that answered ERR_IO_PENDING completes
//! through a callback that re-enters the stream that asked it.

use super::source_stream_type::SourceStreamType;
use crate::base::completion_once_callback::CompletionOnceCallback;
use crate::base::io_buffer::IoBuffer;
use crate::base::net_errors::NetError;

/// SourceStream.
pub trait SourceStream {
    /// Read: up to `buffer_size` bytes into `dest_buffer`. A count, 0 at the end of the stream, or an error;
    /// or ERR_IO_PENDING, after which `callback` runs once with one of those. `dest_buffer` is shared with the
    /// stream until then.
    fn read(
        &self,
        dest_buffer: &IoBuffer,
        buffer_size: usize,
        callback: CompletionOnceCallback,
    ) -> NetError;

    /// Description: the chain's types from the body outward, comma-separated, for logging.
    fn description(&self) -> String;

    /// MayHaveMoreBytes: false only once the stream is known to be complete.
    fn may_have_more_bytes(&self) -> bool;

    /// type().
    fn source_type(&self) -> SourceStreamType;
}
