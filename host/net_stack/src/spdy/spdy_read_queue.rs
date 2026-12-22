//! Chromium net/spdy/spdy_read_queue.cc at 159.0.8154.112: a FIFO of the bytes a stream received, which its
//! delegate reads out.

use std::collections::VecDeque;

use super::spdy_buffer::SpdyBuffer;

/// SpdyReadQueue. `total_size` is the sum of the buffers' remaining sizes.
#[derive(Default)]
pub struct SpdyReadQueue {
    queue: VecDeque<SpdyBuffer>,
    total_size: usize,
}

impl SpdyReadQueue {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_empty(&self) -> bool {
        debug_assert_eq!(
            self.queue.is_empty(),
            self.total_size == 0,
            "the queue holds {} buffers and {} bytes",
            self.queue.len(),
            self.total_size
        );
        self.queue.is_empty()
    }

    pub fn get_total_size(&self) -> usize {
        self.total_size
    }

    /// Enqueues `buffer`, which holds at least one byte.
    pub fn enqueue(&mut self, buffer: SpdyBuffer) {
        debug_assert!(
            buffer.get_remaining_size() > 0,
            "an enqueued buffer holds bytes"
        );
        self.total_size += buffer.get_remaining_size();
        self.queue.push_back(buffer);
    }

    /// Dequeue: copies up to `out.len()` bytes, at least one, into `out` and returns how many. The consume
    /// callbacks run once the queue's state is final: the partly read front buffer's Consume first, then the
    /// Discard of each buffer read whole, in queue order, as Chrome runs them.
    pub fn dequeue(&mut self, out: &mut [u8]) -> usize {
        debug_assert!(!out.is_empty(), "a dequeue reads into at least one byte");
        let mut bytes_copied = 0;
        let mut to_discard = Vec::new();
        let mut to_consume = 0;
        while let Some(buffer) = self.queue.front() {
            if bytes_copied == out.len() {
                break;
            }
            let bytes_to_copy = (out.len() - bytes_copied).min(buffer.get_remaining_size());
            out[bytes_copied..bytes_copied + bytes_to_copy]
                .copy_from_slice(&buffer.get_remaining()[..bytes_to_copy]);
            bytes_copied += bytes_to_copy;
            if bytes_to_copy == buffer.get_remaining_size() {
                to_discard.extend(self.queue.pop_front());
            } else {
                to_consume = bytes_to_copy;
                break;
            }
        }
        self.total_size -= bytes_copied;
        if to_consume > 0 {
            let front = self.queue.front_mut();
            front
                .expect("a partly read buffer stays at the front")
                .consume(to_consume);
        }
        drop(to_discard);
        bytes_copied
    }

    /// Removes every byte; each buffer's callbacks see its remaining bytes discarded.
    pub fn clear(&mut self) {
        self.queue.clear();
        self.total_size = 0;
    }
}
