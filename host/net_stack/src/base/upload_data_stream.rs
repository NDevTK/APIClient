//! Chromium net/base/upload_data_stream.cc at 159.0.8154.112: a request body as its sender reads it. The trait's
//! provided methods are the base class's algorithm, which an implementation does not override; the required ones
//! are its virtual internals (InitInternal, ReadInternal, ResetInternal).
//!
//! An Init or Read that answers ERR_IO_PENDING completes when the implementation calls OnInitCompleted or
//! OnReadCompleted, which return the result for the owner to hand to the operation that waits on it, as Chrome
//! runs the stored callback. A check is an assert where Chrome's is a CHECK and a debug_assert where it is a
//! DCHECK.

use super::io_buffer::IoBuffer;
use super::net_errors::*;
use super::upload_element_reader::UploadElementReader;
use super::upload_progress::UploadProgress;

/// The base class's members.
#[derive(Debug)]
pub struct UploadDataStreamState {
    total_size: u64,
    current_position: u64,
    identifier: i64,
    is_chunked: bool,
    has_null_source: bool,
    initialized_successfully: bool,
    is_eof: bool,
    /// callback_: an Init or Read answered ERR_IO_PENDING and waits for its completion.
    callback_pending: bool,
}

impl UploadDataStreamState {
    pub fn new(is_chunked: bool, has_null_source: bool, identifier: i64) -> Self {
        Self {
            total_size: 0,
            current_position: 0,
            identifier,
            is_chunked,
            has_null_source,
            initialized_successfully: false,
            is_eof: false,
            callback_pending: false,
        }
    }
}

pub trait UploadDataStream {
    fn state(&self) -> &UploadDataStreamState;
    fn state_mut(&mut self) -> &mut UploadDataStreamState;

    /// InitInternal: OK, an error, or ERR_IO_PENDING followed by OnInitCompleted.
    fn init_internal(&mut self) -> NetError;

    /// ReadInternal: bytes written to `buf[..buf_len]`, an error, or ERR_IO_PENDING followed by OnReadCompleted,
    /// in which case the implementation keeps `buf`.
    fn read_internal(&mut self, buf: &IoBuffer, buf_len: usize) -> NetError;

    /// ResetInternal: drops any pending operation and rewinds.
    fn reset_internal(&mut self);

    /// IsInMemory: every byte is available at once, so Init and Read never answer ERR_IO_PENDING.
    fn is_in_memory(&self) -> bool {
        false
    }

    /// GetElementReaders: the element readers the stream owns, if it is made of elements.
    fn get_element_readers(&self) -> Option<&[Box<dyn UploadElementReader>]> {
        None
    }

    /// GetUploadProgress: nothing while Init has not succeeded.
    fn get_upload_progress(&self) -> UploadProgress {
        let state = self.state();
        if !state.initialized_successfully {
            return UploadProgress::default();
        }
        UploadProgress::new(state.current_position, state.total_size)
    }

    /// AllowHTTP1.
    fn allow_http1(&self) -> bool {
        true
    }

    /// Init: resets the stream, then initializes it.
    fn init(&mut self) -> NetError {
        self.reset();
        debug_assert!(!self.state().initialized_successfully);
        let result = self.init_internal();
        if result == ERR_IO_PENDING {
            debug_assert!(
                !self.is_in_memory(),
                "an in-memory body initializes at once"
            );
            self.state_mut().callback_pending = true;
        } else {
            let completion = self.on_init_completed(result);
            debug_assert_eq!(completion, None);
        }
        result
    }

    /// Read: up to `buf_len` bytes into `buf`; 0 at the end of the body.
    fn read(&mut self, buf: &IoBuffer, buf_len: usize) -> NetError {
        debug_assert!(
            self.state().initialized_successfully,
            "a body is read after Init succeeded"
        );
        debug_assert!(buf_len > 0 && buf_len <= buf.size());
        let mut result = 0;
        if !self.state().is_eof {
            result = self.read_internal(buf, buf_len);
        }
        if result == ERR_IO_PENDING {
            debug_assert!(!self.is_in_memory(), "an in-memory body reads at once");
            self.state_mut().callback_pending = true;
        } else {
            let completion = self.on_read_completed(result);
            debug_assert_eq!(completion, None);
        }
        result
    }

    fn size(&self) -> u64 {
        self.state().total_size
    }

    fn position(&self) -> u64 {
        self.state().current_position
    }

    fn identifier(&self) -> i64 {
        self.state().identifier
    }

    fn is_chunked(&self) -> bool {
        self.state().is_chunked
    }

    fn has_null_source(&self) -> bool {
        self.state().has_null_source
    }

    /// IsEOF: every byte has been read.
    fn is_eof(&self) -> bool {
        let state = self.state();
        debug_assert!(state.initialized_successfully);
        debug_assert!(
            state.is_chunked || state.is_eof == (state.current_position == state.total_size)
        );
        state.is_eof
    }

    /// Reset: rewinds to before Init, cancelling a pending Init or Read.
    fn reset(&mut self) {
        let state = self.state_mut();
        state.current_position = 0;
        state.initialized_successfully = false;
        state.is_eof = false;
        state.total_size = 0;
        state.callback_pending = false;
        self.reset_internal();
    }

    /// SetSize: the body's length, set by InitInternal of a body that is not chunked.
    fn set_size(&mut self, size: u64) {
        let state = self.state_mut();
        debug_assert!(!state.initialized_successfully);
        debug_assert!(!state.is_chunked);
        state.total_size = size;
    }

    /// SetIsFinalChunk: a chunked body's last bytes have been read.
    fn set_is_final_chunk(&mut self) {
        let state = self.state_mut();
        debug_assert!(state.initialized_successfully);
        debug_assert!(state.is_chunked);
        debug_assert!(!state.is_eof);
        state.is_eof = true;
    }

    /// OnInitCompleted: records Init's result, which is returned when a caller waits for it.
    fn on_init_completed(&mut self, result: NetError) -> Option<NetError> {
        debug_assert_ne!(result, ERR_IO_PENDING);
        let state = self.state_mut();
        debug_assert!(!state.initialized_successfully);
        debug_assert_eq!(state.current_position, 0);
        debug_assert!(!state.is_eof);
        if result == OK {
            state.initialized_successfully = true;
            if !state.is_chunked && state.total_size == 0 {
                state.is_eof = true;
            }
        }
        std::mem::take(&mut state.callback_pending).then_some(result)
    }

    /// OnReadCompleted: advances the position over a read's bytes; the result is returned when a caller waits
    /// for it.
    fn on_read_completed(&mut self, result: NetError) -> Option<NetError> {
        debug_assert_ne!(result, ERR_IO_PENDING);
        let state = self.state_mut();
        debug_assert!(state.initialized_successfully);
        debug_assert!(
            result != 0 || state.is_eof,
            "a read answers 0 only at the end"
        );
        if result > 0 {
            state.current_position += result as u64;
            if !state.is_chunked {
                assert!(state.current_position <= state.total_size);
                if state.current_position == state.total_size {
                    state.is_eof = true;
                }
            }
        }
        std::mem::take(&mut state.callback_pending).then_some(result)
    }
}
