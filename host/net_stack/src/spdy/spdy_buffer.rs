//! Chromium net/spdy/spdy_buffer.cc at 159.0.8154.112: bytes read from or to be written to an HTTP/2 connection,
//! consumed from the front, with callbacks told how many bytes each consume took and whether it was a Consume or
//! the buffer's destruction.

use std::rc::Rc;

use crate::quiche::http2::core::spdy_protocol::SpdySerializedFrame;

/// The bound on the largest frame any SPDY version has allowed.
const MAX_SPDY_FRAME_SIZE: usize = 0x00ff_ffff;

/// Whether a ConsumeCallback runs for a Consume or for the buffer's destruction.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ConsumeSource {
    Consume,
    Discard,
}

/// Called with the number of bytes consumed, never 0, and the source. A buffer runs it any number of times with
/// Consume and then at most once with Discard, and the sizes add up to the buffer's size.
pub type ConsumeCallback = Box<dyn FnMut(usize, ConsumeSource)>;

/// SpdyBuffer. Its bytes are shared with the buffers get_io_buffer_for_remaining_data returns, which outlive it.
pub struct SpdyBuffer {
    shared_frame: Rc<SpdySerializedFrame>,
    consume_callbacks: Vec<ConsumeCallback>,
    offset: usize,
}

impl SpdyBuffer {
    /// Holds `frame`'s bytes.
    pub fn from_frame(frame: SpdySerializedFrame) -> Self {
        Self {
            shared_frame: Rc::new(frame),
            consume_callbacks: Vec::new(),
            offset: 0,
        }
    }

    /// Holds a copy of `data`, which need not be a frame. `data` is 1 to 0xffffff bytes.
    pub fn new(data: &[u8]) -> Self {
        assert!(!data.is_empty(), "a SpdyBuffer holds at least one byte");
        assert!(
            data.len() <= MAX_SPDY_FRAME_SIZE,
            "{} bytes exceed the largest SPDY frame",
            data.len()
        );
        Self::from_frame(SpdySerializedFrame::new(data.to_vec()))
    }

    /// GetRemaining: the bytes not yet consumed.
    pub fn get_remaining(&self) -> &[u8] {
        &self.shared_frame.data()[self.offset..]
    }

    pub fn get_remaining_size(&self) -> usize {
        self.shared_frame.size() - self.offset
    }

    /// AddConsumeCallback.
    pub fn add_consume_callback(&mut self, consume_callback: ConsumeCallback) {
        self.consume_callbacks.push(consume_callback);
    }

    /// Consumes `consume_size` bytes, 1 to get_remaining_size().
    pub fn consume(&mut self, consume_size: usize) {
        self.consume_helper(consume_size, ConsumeSource::Consume);
    }

    /// GetIOBufferForRemainingData: the bytes not yet consumed, as a buffer a socket's Write may keep after this
    /// buffer is gone. A later consume does not move its start.
    pub fn get_io_buffer_for_remaining_data(&self) -> SharedFrameIoBuffer {
        SharedFrameIoBuffer {
            shared_frame: Rc::clone(&self.shared_frame),
            offset: self.offset,
        }
    }

    fn consume_helper(&mut self, consume_size: usize, consume_source: ConsumeSource) {
        debug_assert!(consume_size >= 1, "a consume takes at least one byte");
        debug_assert!(
            consume_size <= self.get_remaining_size(),
            "consume of {consume_size} bytes exceeds the {} remaining",
            self.get_remaining_size()
        );
        self.offset += consume_size;
        for callback in &mut self.consume_callbacks {
            callback(consume_size, consume_source);
        }
    }
}

impl Drop for SpdyBuffer {
    /// Bytes left unconsumed are reported to the callbacks as discarded.
    fn drop(&mut self) {
        let remaining = self.get_remaining_size();
        if remaining > 0 {
            self.consume_helper(remaining, ConsumeSource::Discard);
        }
    }
}

/// SpdyBuffer::SharedFrameIOBuffer: a SpdyBuffer's bytes from a fixed offset, holding a reference to them.
#[derive(Clone, Debug)]
pub struct SharedFrameIoBuffer {
    shared_frame: Rc<SpdySerializedFrame>,
    offset: usize,
}

impl SharedFrameIoBuffer {
    pub fn span(&self) -> &[u8] {
        &self.shared_frame.data()[self.offset..]
    }

    pub fn size(&self) -> usize {
        self.shared_frame.size() - self.offset
    }
}
