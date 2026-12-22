//! Chromium net/spdy/spdy_write_queue_unittest.cc at 159.0.8154.112, case for case. MakeTestStream's SpdyStream with
//! no session reads here as TestStream, which answers the queue's two reads; the traffic-annotation checks have no
//! counterpart, since writes carry none. A removal's producers are dropped once the queue's borrow ends, which is
//! when Chrome's removal methods destroy them.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use super::spdy_buffer::SpdyBuffer;
use super::spdy_buffer_producer::{SimpleBufferProducer, SpdyBufferProducer};
use super::spdy_write_queue::{SpdyWriteQueue, SpdyWriteQueueStream};
use crate::base::request_priority::{DEFAULT_PRIORITY, RequestPriority};
use crate::base::weak_ptr::{WeakPtr, WeakPtrFactory};
use crate::quiche::http2::core::spdy_protocol::{SpdyFrameType, SpdySerializedFrame, SpdyStreamId};

const HIGHEST: RequestPriority = RequestPriority::Highest;
const MEDIUM: RequestPriority = RequestPriority::Medium;
const LOW: RequestPriority = RequestPriority::Low;

const ORIGINAL: &[u8] = b"original\0";
const REQUEUED: &[u8] = b"requeued\0";

/// A stream with a priority and an id, as MakeTestStream's SpdyStream with no session.
struct TestStream {
    weak_ptr_factory: WeakPtrFactory<TestStream>,
    priority: RequestPriority,
    stream_id: Cell<SpdyStreamId>,
}

impl SpdyWriteQueueStream for TestStream {
    fn priority(&self) -> RequestPriority {
        self.priority
    }

    fn stream_id(&self) -> SpdyStreamId {
        self.stream_id.get()
    }
}

fn make_test_stream(priority: RequestPriority) -> Rc<TestStream> {
    Rc::new_cyclic(|weak| TestStream {
        weak_ptr_factory: WeakPtrFactory::new(weak.clone()),
        priority,
        stream_id: Cell::new(0),
    })
}

/// GetWeakPtr.
fn weak(stream: &Rc<TestStream>) -> WeakPtr<TestStream> {
    stream.weak_ptr_factory.get_weak_ptr()
}

type Queue = SpdyWriteQueue<TestStream>;

/// A producer of a frame holding `s`.
fn string_to_producer(s: &str) -> Box<dyn SpdyBufferProducer> {
    let frame = SpdySerializedFrame::new(s.as_bytes().to_vec());
    Box::new(SimpleBufferProducer::new(SpdyBuffer::from_frame(frame)))
}

/// A producer of a frame holding `i` in decimal.
fn int_to_producer(i: i32) -> Box<dyn SpdyBufferProducer> {
    string_to_producer(&i.to_string())
}

/// RequeingBufferProducer: its buffer enqueues another buffer on `queue` when it is consumed or discarded.
fn requeing_buffer_producer(queue: &Rc<RefCell<Queue>>) -> Box<dyn SpdyBufferProducer> {
    let mut buffer = SpdyBuffer::new(ORIGINAL);
    let queue = Rc::downgrade(queue);
    buffer.add_consume_callback(Box::new(move |_, _| {
        let buffer_producer = Box::new(SimpleBufferProducer::new(SpdyBuffer::new(REQUEUED)));
        let queue = queue.upgrade().expect("the queue outlives its writes");
        queue.borrow_mut().enqueue(
            MEDIUM,
            SpdyFrameType::RST_STREAM,
            buffer_producer,
            WeakPtr::null(),
        );
    }));
    Box::new(SimpleBufferProducer::new(buffer))
}

fn producer_to_string(producer: Box<dyn SpdyBufferProducer>) -> String {
    String::from_utf8(producer.produce_buffer().get_remaining().to_vec()).unwrap()
}

fn producer_to_int(producer: Box<dyn SpdyBufferProducer>) -> i32 {
    producer_to_string(producer).parse().unwrap()
}

/// Whether `stream` is the stream `expected` names, as comparing the WeakPtr's get() with a pointer does.
fn same_stream(expected: Option<&Rc<TestStream>>, stream: &WeakPtr<TestStream>) -> bool {
    match (expected, stream.get()) {
        (None, None) => true,
        (Some(expected), Some(stream)) => Rc::ptr_eq(expected, &stream),
        _ => false,
    }
}

/// Producers of different priorities are dequeued in priority order with their streams.
#[test]
fn dequeues_by_priority() {
    let mut write_queue = Queue::new();

    let producer_low = string_to_producer("LOW");
    let producer_medium = string_to_producer("MEDIUM");
    let producer_highest = string_to_producer("HIGHEST");

    let stream_medium = make_test_stream(MEDIUM);
    let stream_highest = make_test_stream(HIGHEST);

    // A null stream should still work.
    write_queue.enqueue(LOW, SpdyFrameType::HEADERS, producer_low, WeakPtr::null());
    write_queue.enqueue(
        MEDIUM,
        SpdyFrameType::HEADERS,
        producer_medium,
        weak(&stream_medium),
    );
    write_queue.enqueue(
        HIGHEST,
        SpdyFrameType::RST_STREAM,
        producer_highest,
        weak(&stream_highest),
    );

    let (frame_type, frame_producer, stream) = write_queue.dequeue().unwrap();
    assert_eq!(SpdyFrameType::RST_STREAM, frame_type);
    assert_eq!("HIGHEST", producer_to_string(frame_producer));
    assert!(same_stream(Some(&stream_highest), &stream));

    let (frame_type, frame_producer, stream) = write_queue.dequeue().unwrap();
    assert_eq!(SpdyFrameType::HEADERS, frame_type);
    assert_eq!("MEDIUM", producer_to_string(frame_producer));
    assert!(same_stream(Some(&stream_medium), &stream));

    let (frame_type, frame_producer, stream) = write_queue.dequeue().unwrap();
    assert_eq!(SpdyFrameType::HEADERS, frame_type);
    assert_eq!("LOW", producer_to_string(frame_producer));
    assert!(same_stream(None, &stream));

    assert!(write_queue.dequeue().is_none());
}

/// Producers of the same priority are dequeued first in, first out, with their streams.
#[test]
fn dequeues_fifo() {
    let mut write_queue = Queue::new();

    let stream1 = make_test_stream(DEFAULT_PRIORITY);
    let stream2 = make_test_stream(DEFAULT_PRIORITY);
    let stream3 = make_test_stream(DEFAULT_PRIORITY);

    write_queue.enqueue(
        DEFAULT_PRIORITY,
        SpdyFrameType::HEADERS,
        int_to_producer(1),
        weak(&stream1),
    );
    write_queue.enqueue(
        DEFAULT_PRIORITY,
        SpdyFrameType::HEADERS,
        int_to_producer(2),
        weak(&stream2),
    );
    write_queue.enqueue(
        DEFAULT_PRIORITY,
        SpdyFrameType::RST_STREAM,
        int_to_producer(3),
        weak(&stream3),
    );

    let (frame_type, frame_producer, stream) = write_queue.dequeue().unwrap();
    assert_eq!(SpdyFrameType::HEADERS, frame_type);
    assert_eq!(1, producer_to_int(frame_producer));
    assert!(same_stream(Some(&stream1), &stream));

    let (frame_type, frame_producer, stream) = write_queue.dequeue().unwrap();
    assert_eq!(SpdyFrameType::HEADERS, frame_type);
    assert_eq!(2, producer_to_int(frame_producer));
    assert!(same_stream(Some(&stream2), &stream));

    let (frame_type, frame_producer, stream) = write_queue.dequeue().unwrap();
    assert_eq!(SpdyFrameType::RST_STREAM, frame_type);
    assert_eq!(3, producer_to_int(frame_producer));
    assert!(same_stream(Some(&stream3), &stream));

    assert!(write_queue.dequeue().is_none());
}

/// After RemovePendingWritesForStream on one stream, no dequeued write is for it.
#[test]
fn remove_pending_writes_for_stream() {
    let mut write_queue = Queue::new();

    let stream1 = make_test_stream(DEFAULT_PRIORITY);
    let stream2 = make_test_stream(DEFAULT_PRIORITY);

    for i in 0..100 {
        let stream = if i % 3 == 0 { &stream1 } else { &stream2 };
        write_queue.enqueue(
            DEFAULT_PRIORITY,
            SpdyFrameType::HEADERS,
            int_to_producer(i),
            weak(stream),
        );
    }

    drop(write_queue.remove_pending_writes_for_stream(&stream2));

    for i in (0..100).step_by(3) {
        let (frame_type, frame_producer, stream) = write_queue.dequeue().unwrap();
        assert_eq!(SpdyFrameType::HEADERS, frame_type);
        assert_eq!(i, producer_to_int(frame_producer));
        assert!(same_stream(Some(&stream1), &stream));
    }

    assert!(write_queue.dequeue().is_none());
}

/// After RemovePendingWritesForStreamsAfter, no dequeued write is for a stream with no id or an id past the
/// argument.
#[test]
fn remove_pending_writes_for_streams_after() {
    let mut write_queue = Queue::new();

    let stream1 = make_test_stream(DEFAULT_PRIORITY);
    stream1.stream_id.set(1);
    let stream2 = make_test_stream(DEFAULT_PRIORITY);
    stream2.stream_id.set(3);
    let stream3 = make_test_stream(DEFAULT_PRIORITY);
    stream3.stream_id.set(5);
    // No stream id assigned.
    let stream4 = make_test_stream(DEFAULT_PRIORITY);
    let streams = [&stream1, &stream2, &stream3, &stream4];

    for i in 0..100 {
        write_queue.enqueue(
            DEFAULT_PRIORITY,
            SpdyFrameType::HEADERS,
            int_to_producer(i),
            weak(streams[i as usize % streams.len()]),
        );
    }

    drop(write_queue.remove_pending_writes_for_streams_after(stream1.stream_id()));

    for i in (0..100).step_by(streams.len()) {
        let (frame_type, frame_producer, stream) = write_queue
            .dequeue()
            .unwrap_or_else(|| panic!("Unable to Dequeue i: {i}"));
        assert_eq!(SpdyFrameType::HEADERS, frame_type);
        assert_eq!(i, producer_to_int(frame_producer));
        assert!(same_stream(Some(&stream1), &stream));
    }

    assert!(write_queue.dequeue().is_none());
}

/// After Clear, Dequeue returns nothing.
#[test]
fn clear() {
    let mut write_queue = Queue::new();

    for i in 0..100 {
        write_queue.enqueue(
            DEFAULT_PRIORITY,
            SpdyFrameType::HEADERS,
            int_to_producer(i),
            WeakPtr::null(),
        );
    }

    drop(write_queue.clear());

    assert!(write_queue.dequeue().is_none());
}

#[test]
fn requeing_producer_without_reentrance() {
    let queue = Rc::new(RefCell::new(Queue::new()));
    let producer = requeing_buffer_producer(&queue);
    queue.borrow_mut().enqueue(
        DEFAULT_PRIORITY,
        SpdyFrameType::HEADERS,
        producer,
        WeakPtr::null(),
    );
    {
        let dequeued = queue.borrow_mut().dequeue();
        let (_, producer, _) = dequeued.unwrap();
        assert!(queue.borrow().is_empty());
        assert_eq!(ORIGINAL, producer.produce_buffer().get_remaining());
    }
    // The produced buffer was destroyed, and a buffer is re-queued.
    assert!(!queue.borrow().is_empty());

    let dequeued = queue.borrow_mut().dequeue();
    let (_, producer, _) = dequeued.unwrap();
    assert_eq!(REQUEUED, producer.produce_buffer().get_remaining());
}

#[test]
fn reentrance_on_clear() {
    let queue = Rc::new(RefCell::new(Queue::new()));
    let producer = requeing_buffer_producer(&queue);
    queue.borrow_mut().enqueue(
        DEFAULT_PRIORITY,
        SpdyFrameType::HEADERS,
        producer,
        WeakPtr::null(),
    );

    let erased = queue.borrow_mut().clear();
    drop(erased);
    assert!(!queue.borrow().is_empty());

    let dequeued = queue.borrow_mut().dequeue();
    let (_, producer, _) = dequeued.unwrap();
    assert_eq!(REQUEUED, producer.produce_buffer().get_remaining());
}

#[test]
fn reentrance_on_remove_pending_writes_after() {
    let stream = make_test_stream(DEFAULT_PRIORITY);
    stream.stream_id.set(2);

    let queue = Rc::new(RefCell::new(Queue::new()));
    let producer = requeing_buffer_producer(&queue);
    queue.borrow_mut().enqueue(
        DEFAULT_PRIORITY,
        SpdyFrameType::HEADERS,
        producer,
        weak(&stream),
    );

    let erased = queue
        .borrow_mut()
        .remove_pending_writes_for_streams_after(1);
    drop(erased);
    assert!(!queue.borrow().is_empty());

    let dequeued = queue.borrow_mut().dequeue();
    let (_, producer, _) = dequeued.unwrap();
    assert_eq!(REQUEUED, producer.produce_buffer().get_remaining());
}

#[test]
fn reentrance_on_remove_pending_writes_for_stream() {
    let stream = make_test_stream(DEFAULT_PRIORITY);
    stream.stream_id.set(2);

    let queue = Rc::new(RefCell::new(Queue::new()));
    let producer = requeing_buffer_producer(&queue);
    queue.borrow_mut().enqueue(
        DEFAULT_PRIORITY,
        SpdyFrameType::HEADERS,
        producer,
        weak(&stream),
    );

    let erased = queue.borrow_mut().remove_pending_writes_for_stream(&stream);
    drop(erased);
    assert!(!queue.borrow().is_empty());

    let dequeued = queue.borrow_mut().dequeue();
    let (_, producer, _) = dequeued.unwrap();
    assert_eq!(REQUEUED, producer.produce_buffer().get_remaining());
}

#[test]
fn change_priority() {
    let mut write_queue = Queue::new();

    let stream1 = make_test_stream(HIGHEST);
    let stream2 = make_test_stream(MEDIUM);
    let stream3 = make_test_stream(LOW);

    write_queue.enqueue(
        HIGHEST,
        SpdyFrameType::HEADERS,
        int_to_producer(1),
        weak(&stream1),
    );
    write_queue.enqueue(
        MEDIUM,
        SpdyFrameType::DATA,
        int_to_producer(2),
        weak(&stream2),
    );
    write_queue.enqueue(
        LOW,
        SpdyFrameType::RST_STREAM,
        int_to_producer(3),
        weak(&stream3),
    );

    write_queue.change_priority_of_writes_for_stream(&stream3, LOW, HIGHEST);

    let (frame_type, frame_producer, stream) = write_queue.dequeue().unwrap();
    assert_eq!(SpdyFrameType::HEADERS, frame_type);
    assert_eq!(1, producer_to_int(frame_producer));
    assert!(same_stream(Some(&stream1), &stream));

    let (frame_type, frame_producer, stream) = write_queue.dequeue().unwrap();
    assert_eq!(SpdyFrameType::RST_STREAM, frame_type);
    assert_eq!(3, producer_to_int(frame_producer));
    assert!(same_stream(Some(&stream3), &stream));

    let (frame_type, frame_producer, stream) = write_queue.dequeue().unwrap();
    assert_eq!(SpdyFrameType::DATA, frame_type);
    assert_eq!(2, producer_to_int(frame_producer));
    assert!(same_stream(Some(&stream2), &stream));

    assert!(write_queue.dequeue().is_none());
}

/// Not in Chrome's file: the count of queued write-capped frames follows enqueues, dequeues and removals, and
/// counts WINDOW_UPDATE and PING but not HEADERS.
#[test]
fn num_queued_capped_frames() {
    let mut write_queue = Queue::new();
    write_queue.enqueue(
        HIGHEST,
        SpdyFrameType::HEADERS,
        int_to_producer(1),
        WeakPtr::null(),
    );
    write_queue.enqueue(
        LOW,
        SpdyFrameType::WINDOW_UPDATE,
        int_to_producer(2),
        WeakPtr::null(),
    );
    write_queue.enqueue(
        LOW,
        SpdyFrameType::PING,
        int_to_producer(3),
        WeakPtr::null(),
    );
    assert_eq!(2, write_queue.num_queued_capped_frames());
    drop(write_queue.dequeue());
    assert_eq!(2, write_queue.num_queued_capped_frames());
    drop(write_queue.dequeue());
    assert_eq!(1, write_queue.num_queued_capped_frames());
    drop(write_queue.clear());
    assert_eq!(0, write_queue.num_queued_capped_frames());
}

/// The armed control: dropping a removal's producers while the queue is still borrowed refuses the re-entrant
/// enqueue their Discard callbacks make, which is the misuse Chrome's removing_writes_ check refuses.
#[test]
#[should_panic(expected = "already borrowed")]
fn negative_control_drop_while_borrowed() {
    let queue = Rc::new(RefCell::new(Queue::new()));
    let producer = requeing_buffer_producer(&queue);
    queue.borrow_mut().enqueue(
        DEFAULT_PRIORITY,
        SpdyFrameType::HEADERS,
        producer,
        WeakPtr::null(),
    );
    let mut borrowed = queue.borrow_mut();
    drop(borrowed.clear());
}
