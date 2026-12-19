//! Chromium net/spdy/spdy_write_queue.cc at 155.0.8059.84: the frames a session will write, ordered by priority
//! and then first in, first out. This order puts a high-priority request's HEADERS and DATA ahead of a
//! low-priority one's that was issued earlier.
//!
//! A method that removes writes returns their producers instead of dropping them: dropping one drops its buffer,
//! whose Discard callbacks may enqueue again, which they can do only once the caller no longer borrows the queue.
//! Chrome defers the same destruction to the end of the method and checks that nothing re-enters before it. Each
//! write also carries Chrome's traffic annotation, an audit tag the socket's Write records; nothing here reads it,
//! so it is not carried.

use std::collections::VecDeque;
use std::rc::Weak;

use super::spdy_buffer_producer::SpdyBufferProducer;
use crate::base::request_priority::{NUM_PRIORITIES, RequestPriority};
use crate::quiche::http2::core::spdy_protocol::{SpdyFrameType, SpdyStreamId};

/// The two reads the queue makes of a stream it holds writes for. SpdyStream implements it when net/spdy's
/// SpdyStream is ported (member 8 of docs/net-stack-design.md step 6).
pub trait SpdyWriteQueueStream {
    /// The stream's priority, which a write enqueued for it carries.
    fn priority(&self) -> RequestPriority;
    /// The stream's id, 0 until its HEADERS is written.
    fn stream_id(&self) -> SpdyStreamId;
}

/// IsSpdyFrameTypeWriteCapped: whether a frame of `frame_type` counts against the cap on queued frames.
pub fn is_spdy_frame_type_write_capped(frame_type: SpdyFrameType) -> bool {
    matches!(
        frame_type,
        SpdyFrameType::RST_STREAM
            | SpdyFrameType::SETTINGS
            | SpdyFrameType::WINDOW_UPDATE
            | SpdyFrameType::PING
            | SpdyFrameType::GOAWAY
    )
}

/// A write the queue removed or dequeued: its frame type, its producer and its stream.
pub type QueuedWrite<S> = (SpdyFrameType, Box<dyn SpdyBufferProducer>, Option<Weak<S>>);

/// A frame producer and its stream, which was alive when the write was enqueued if it is Some.
struct PendingWrite<S> {
    frame_type: SpdyFrameType,
    frame_producer: Box<dyn SpdyBufferProducer>,
    stream: Option<Weak<S>>,
}

/// SpdyWriteQueue, binned by priority.
pub struct SpdyWriteQueue<S> {
    /// The queued frames whose type is write-capped, over every priority.
    num_queued_capped_frames: usize,
    queue: [VecDeque<PendingWrite<S>>; NUM_PRIORITIES],
}

impl<S> Default for SpdyWriteQueue<S> {
    fn default() -> Self {
        Self {
            num_queued_capped_frames: 0,
            queue: std::array::from_fn(|_| VecDeque::new()),
        }
    }
}

impl<S: SpdyWriteQueueStream> SpdyWriteQueue<S> {
    pub fn new() -> Self {
        Self::default()
    }

    /// IsEmpty: whether the next dequeue returns nothing.
    pub fn is_empty(&self) -> bool {
        self.queue.iter().all(VecDeque::is_empty)
    }

    /// Enqueue: queues `frame_producer`'s frame of `frame_type` at `priority`, for `stream` if it is alive, whose
    /// priority is then `priority` and which must stay alive until the write is dequeued or removed.
    pub fn enqueue(
        &mut self,
        priority: RequestPriority,
        frame_type: SpdyFrameType,
        frame_producer: Box<dyn SpdyBufferProducer>,
        stream: Option<Weak<S>>,
    ) {
        let stream = stream.filter(|stream| stream.strong_count() > 0);
        if let Some(live) = stream.as_ref().and_then(Weak::upgrade) {
            debug_assert_eq!(
                live.priority(),
                priority,
                "a write is enqueued at its stream's priority"
            );
        }
        self.queue[priority as usize].push_back(PendingWrite {
            frame_type,
            frame_producer,
            stream,
        });
        if is_spdy_frame_type_write_capped(frame_type) {
            self.num_queued_capped_frames += 1;
        }
    }

    /// Dequeue: the earliest write of the highest priority, or None when the queue is empty.
    pub fn dequeue(&mut self) -> Option<QueuedWrite<S>> {
        let pending_write = self.queue.iter_mut().rev().find_map(VecDeque::pop_front)?;
        if let Some(stream) = &pending_write.stream {
            debug_assert!(
                stream.strong_count() > 0,
                "a write's stream outlives the write"
            );
        }
        if is_spdy_frame_type_write_capped(pending_write.frame_type) {
            self.remove_capped_frame();
        }
        Some((
            pending_write.frame_type,
            pending_write.frame_producer,
            pending_write.stream,
        ))
    }

    /// RemovePendingWritesForStream: removes every write for `stream`, all of which are at its priority, and
    /// returns their producers for the caller to drop once it no longer borrows the queue.
    #[must_use]
    pub fn remove_pending_writes_for_stream(
        &mut self,
        stream: &S,
    ) -> Vec<Box<dyn SpdyBufferProducer>> {
        let priority = stream.priority();
        #[cfg(debug_assertions)]
        for (i, queue) in self.queue.iter().enumerate() {
            if i != priority as usize {
                debug_assert!(
                    queue.iter().all(|w| !is_stream(w, stream)),
                    "a stream at priority {priority:?} has a write queued at priority {i}"
                );
            }
        }
        self.remove_writes(priority as usize..priority as usize + 1, |w| {
            is_stream(w, stream)
        })
    }

    /// RemovePendingWritesForStreamsAfter: removes every write whose stream is alive and has an id past
    /// `last_good_stream_id` or none yet, and returns their producers as remove_pending_writes_for_stream does.
    #[must_use]
    pub fn remove_pending_writes_for_streams_after(
        &mut self,
        last_good_stream_id: SpdyStreamId,
    ) -> Vec<Box<dyn SpdyBufferProducer>> {
        self.remove_writes(0..NUM_PRIORITIES, |w| {
            w.stream
                .as_ref()
                .and_then(Weak::upgrade)
                .is_some_and(|stream| {
                    stream.stream_id() > last_good_stream_id || stream.stream_id() == 0
                })
        })
    }

    /// ChangePriorityOfWritesForStream: moves `stream`'s writes, all at `old_priority`, behind the writes queued
    /// at `new_priority`.
    pub fn change_priority_of_writes_for_stream(
        &mut self,
        stream: &S,
        old_priority: RequestPriority,
        new_priority: RequestPriority,
    ) {
        #[cfg(debug_assertions)]
        for (i, queue) in self.queue.iter().enumerate() {
            if i != old_priority as usize {
                debug_assert!(
                    queue.iter().all(|w| !is_stream(w, stream)),
                    "a stream at priority {old_priority:?} has a write queued at priority {i}"
                );
            }
        }
        let old_queue = std::mem::take(&mut self.queue[old_priority as usize]);
        for pending_write in old_queue {
            let target = if is_stream(&pending_write, stream) {
                new_priority
            } else {
                old_priority
            };
            self.queue[target as usize].push_back(pending_write);
        }
    }

    /// Clear: removes every write and returns their producers as remove_pending_writes_for_stream does.
    #[must_use]
    pub fn clear(&mut self) -> Vec<Box<dyn SpdyBufferProducer>> {
        self.remove_writes(0..NUM_PRIORITIES, |_| true)
    }

    /// The queued frames whose type is write-capped, over every priority.
    pub fn num_queued_capped_frames(&self) -> usize {
        self.num_queued_capped_frames
    }

    /// Removes the writes `matches` picks from the priorities in `priorities`, keeping the others in order.
    fn remove_writes(
        &mut self,
        priorities: std::ops::Range<usize>,
        matches: impl Fn(&PendingWrite<S>) -> bool,
    ) -> Vec<Box<dyn SpdyBufferProducer>> {
        let mut erased_buffer_producers = Vec::new();
        for i in priorities {
            for pending_write in std::mem::take(&mut self.queue[i]) {
                if matches(&pending_write) {
                    if is_spdy_frame_type_write_capped(pending_write.frame_type) {
                        self.remove_capped_frame();
                    }
                    erased_buffer_producers.push(pending_write.frame_producer);
                } else {
                    self.queue[i].push_back(pending_write);
                }
            }
        }
        erased_buffer_producers
    }

    fn remove_capped_frame(&mut self) {
        debug_assert!(
            self.num_queued_capped_frames > 0,
            "a capped frame leaves the queue that counts none"
        );
        self.num_queued_capped_frames -= 1;
    }
}

/// Whether `pending_write` is for `stream`.
fn is_stream<S>(pending_write: &PendingWrite<S>, stream: &S) -> bool {
    pending_write
        .stream
        .as_ref()
        .is_some_and(|w| std::ptr::eq(w.as_ptr(), stream))
}
