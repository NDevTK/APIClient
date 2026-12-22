//! Chromium net/spdy/spdy_read_queue_unittest.cc at 159.0.8154.112, case for case. DrainToString's padding checks
//! guard against writes outside the given span, which a slice cannot make, so they are kept as written.
//!
//! ReentrantDequeue: Chrome guards a callback that re-enters the queue and destroys the front buffer. Here a
//! callback reaches the queue only through its owner's RefCell, which the outer Dequeue holds, so the re-entrant
//! Dequeue is refused; the case checks that the outer Dequeue's result and the callbacks' runs are Chrome's, and
//! that the buffer the inner Dequeue would have discarded is discarded once the queue is cleared.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use super::spdy_buffer::{ConsumeSource, SpdyBuffer};
use super::spdy_read_queue::SpdyReadQueue;

const DATA: &[u8] = b"SPDY read queue test data.\0Some more data.\0";

/// Enqueues `data` onto `queue` in chunks of at most `max_buffer_size` bytes.
fn enqueue_string(data: &[u8], max_buffer_size: usize, queue: &mut SpdyReadQueue) {
    assert!(!data.is_empty());
    assert!(max_buffer_size > 0);
    let old_total_size = queue.get_total_size();

    let mut i = 0;
    while i < data.len() {
        let buffer_size = (data.len() - i).min(max_buffer_size);
        queue.enqueue(SpdyBuffer::new(&data[i..i + buffer_size]));
        i += buffer_size;
        assert!(!queue.is_empty());
        assert_eq!(old_total_size + i, queue.get_total_size());
    }
}

/// Dequeues every byte in `queue` in chunks of at most `max_buffer_size` bytes.
fn drain_to_string(max_buffer_size: usize, queue: &mut SpdyReadQueue) -> Vec<u8> {
    let mut data = Vec::new();

    // Pad the buffer so out-of-bound writes would show.
    let padding = 4096.max(queue.get_total_size());
    let mut buffer = vec![0u8; padding + max_buffer_size + padding];

    while !queue.is_empty() {
        let old_total_size = queue.get_total_size();
        assert!(old_total_size > 0);
        let dequeued_bytes = queue.dequeue(&mut buffer[padding..padding + max_buffer_size]);

        assert!(buffer[..padding].iter().all(|&b| b == 0));
        assert!(buffer[buffer.len() - padding..].iter().all(|&b| b == 0));

        data.extend_from_slice(&buffer[padding..padding + dequeued_bytes]);
        assert_eq!(dequeued_bytes, max_buffer_size.min(dequeued_bytes));
        assert_eq!(queue.get_total_size(), old_total_size - dequeued_bytes);
    }
    assert!(queue.is_empty());
    data
}

/// Enqueues the test data with the given enqueue and dequeue buffer sizes.
fn run_enqueue_dequeue_test(enqueue_max_buffer_size: usize, dequeue_max_buffer_size: usize) {
    let mut read_queue = SpdyReadQueue::new();
    enqueue_string(DATA, enqueue_max_buffer_size, &mut read_queue);
    let drained_data = drain_to_string(dequeue_max_buffer_size, &mut read_queue);
    assert_eq!(DATA, drained_data);
}

#[test]
fn large_enqueue_and_dequeue_buffers() {
    run_enqueue_dequeue_test(2 * DATA.len(), 2 * DATA.len());
}

#[test]
fn one_byte_enqueue_and_dequeue_buffers() {
    run_enqueue_dequeue_test(1, 1);
}

#[test]
fn coprime_buffer_sizes() {
    run_enqueue_dequeue_test(2, 3);
    run_enqueue_dequeue_test(3, 2);
}

#[test]
fn clear() {
    let mut buffer = SpdyBuffer::new(DATA);
    let discarded = Rc::new(Cell::new(false));
    let discarded_bytes = Rc::new(Cell::new(0));
    let (d, db) = (Rc::clone(&discarded), Rc::clone(&discarded_bytes));
    buffer.add_consume_callback(Box::new(move |delta, consume_source| {
        assert_eq!(ConsumeSource::Discard, consume_source);
        d.set(true);
        db.set(delta);
    }));

    let mut read_queue = SpdyReadQueue::new();
    read_queue.enqueue(buffer);

    assert!(!discarded.get());
    assert_eq!(0, discarded_bytes.get());
    assert!(!read_queue.is_empty());

    read_queue.clear();

    assert!(discarded.get());
    assert_eq!(DATA.len(), discarded_bytes.get());
    assert!(read_queue.is_empty());
}

#[test]
fn reentrant_dequeue() {
    const PAYLOAD_SIZE: usize = 20;
    const USER_BUF_LEN: usize = 12;

    let payload = [0u8; PAYLOAD_SIZE];
    let queue = Rc::new(RefCell::new(SpdyReadQueue::new()));
    let mut buffer = SpdyBuffer::new(&payload);

    let reentry_fired = Rc::new(Cell::new(false));
    let reentry_refused = Rc::new(Cell::new(false));
    let (q, fired, refused) = (
        Rc::downgrade(&queue),
        Rc::clone(&reentry_fired),
        Rc::clone(&reentry_refused),
    );
    buffer.add_consume_callback(Box::new(move |_, _| {
        if fired.get() {
            return;
        }
        fired.set(true);
        let queue = q.upgrade().expect("the queue outlives its buffers");
        refused.set(queue.try_borrow_mut().is_err());
    }));
    let second_callback_called = Rc::new(Cell::new(0));
    let counter = Rc::clone(&second_callback_called);
    buffer.add_consume_callback(Box::new(move |_, _| counter.set(counter.get() + 1)));

    queue.borrow_mut().enqueue(buffer);

    let mut user_buf = [0u8; USER_BUF_LEN];
    let copied = queue.borrow_mut().dequeue(&mut user_buf);

    assert_eq!(copied, USER_BUF_LEN);
    assert!(reentry_fired.get());
    assert!(reentry_refused.get());
    assert_eq!(1, second_callback_called.get());
    assert_eq!(PAYLOAD_SIZE - USER_BUF_LEN, queue.borrow().get_total_size());

    queue.borrow_mut().clear();
    assert_eq!(2, second_callback_called.get());
}

/// The armed control: a drain that loses a byte fails the comparison with the enqueued data.
#[test]
#[should_panic(expected = "assertion `left == right` failed")]
fn negative_control_lost_byte() {
    let mut read_queue = SpdyReadQueue::new();
    enqueue_string(DATA, 5, &mut read_queue);
    let mut drained = drain_to_string(3, &mut read_queue);
    drained.pop();
    assert_eq!(DATA, drained);
}
