//! Chromium net/spdy/spdy_buffer_producer.cc at 159.0.8154.112: what the write queue holds in place of a buffer,
//! since some frames are made only when they are written (a stream's HEADERS takes its stream id then).

use super::spdy_buffer::SpdyBuffer;

/// SpdyBufferProducer. Producing consumes the producer, so it produces at most once.
pub trait SpdyBufferProducer {
    /// ProduceBuffer: the buffer to write.
    fn produce_buffer(self: Box<Self>) -> SpdyBuffer;
}

/// SimpleBufferProducer: produces the one buffer it holds.
pub struct SimpleBufferProducer {
    buffer: SpdyBuffer,
}

impl SimpleBufferProducer {
    pub fn new(buffer: SpdyBuffer) -> Self {
        Self { buffer }
    }
}

impl SpdyBufferProducer for SimpleBufferProducer {
    fn produce_buffer(self: Box<Self>) -> SpdyBuffer {
        self.buffer
    }
}
