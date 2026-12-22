//! Chromium net/base/io_buffer.h at 159.0.8154.112: the buffers of an operation that can complete after the call
//! that started it returned. An IOBuffer is shared by the caller and the operation that writes it later; a
//! GrowableIOBuffer has one owner, which keeps its offset.

use std::cell::{Ref, RefCell, RefMut};
use std::rc::Rc;

/// IOBufferWithSize: bytes the operation keeps until it completes and the caller reads after. Clones share the
/// bytes, as scoped_refptr<IOBuffer> does. A buffer is all of its bytes, or a DrainableIOBuffer's unconsumed
/// ones (`DrainableIoBuffer::data`), which share their base's.
#[derive(Clone, Debug, Default)]
pub struct IoBuffer {
    bytes: Rc<RefCell<Vec<u8>>>,
    /// The buffer is `bytes[start..start + size]`.
    start: usize,
    size: usize,
}

impl IoBuffer {
    /// `size` zeroed bytes.
    pub fn new(size: usize) -> Self {
        Self {
            bytes: Rc::new(RefCell::new(vec![0; size])),
            start: 0,
            size,
        }
    }

    pub fn size(&self) -> usize {
        self.size
    }

    pub fn span(&self) -> Ref<'_, [u8]> {
        Ref::map(self.bytes.borrow(), |b| {
            &b[self.start..self.start + self.size]
        })
    }

    pub fn span_mut(&self) -> RefMut<'_, [u8]> {
        RefMut::map(self.bytes.borrow_mut(), |b| {
            &mut b[self.start..self.start + self.size]
        })
    }

    /// Whether the two are one buffer.
    pub fn ptr_eq(&self, other: &IoBuffer) -> bool {
        Rc::ptr_eq(&self.bytes, &other.bytes)
            && (self.start, self.size) == (other.start, other.size)
    }
}

/// DrainableIOBuffer: the first `size` bytes of a base buffer, consumed from the front, for an operation that
/// fills or drains it over several calls. A clone shares the bytes but keeps its own offset.
#[derive(Clone, Debug)]
pub struct DrainableIoBuffer {
    base: IoBuffer,
    /// The length it was made with, which `used` never passes.
    length: usize,
    used: usize,
}

impl DrainableIoBuffer {
    pub fn new(base: IoBuffer, size: usize) -> Self {
        assert!(
            size <= base.size(),
            "a drainable buffer of {size} bytes over {}",
            base.size()
        );
        Self {
            base,
            length: size,
            used: 0,
        }
    }

    /// DidConsume: the next `bytes` are consumed.
    pub fn did_consume(&mut self, bytes: usize) {
        self.set_offset(self.used + bytes);
    }

    pub fn bytes_remaining(&self) -> usize {
        self.length - self.used
    }

    pub fn bytes_consumed(&self) -> usize {
        self.used
    }

    /// SetOffset: the first `bytes` are consumed and the rest are not.
    pub fn set_offset(&mut self, bytes: usize) {
        assert!(
            bytes <= self.length,
            "an offset of {bytes} in {} bytes",
            self.length
        );
        self.used = bytes;
    }

    /// The IOBuffer this one is (its data() and size()): the unconsumed bytes, shared with the base.
    pub fn data(&self) -> IoBuffer {
        IoBuffer {
            bytes: self.base.bytes.clone(),
            start: self.base.start + self.used,
            size: self.bytes_remaining(),
        }
    }
}

/// GrowableIOBuffer: bytes whose capacity changes, with an offset that splits them into the bytes before it
/// (span_before_offset) and the free space after it (span).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GrowableIoBuffer {
    real_data: Vec<u8>,
    offset: usize,
}

impl GrowableIoBuffer {
    pub fn new() -> Self {
        Self::default()
    }

    /// SetCapacity: resizes the buffer, keeping the bytes that fit, and clamps the offset to the new capacity.
    pub fn set_capacity(&mut self, capacity: usize) {
        self.real_data.resize(capacity, 0);
        self.offset = self.offset.min(capacity);
    }

    pub fn capacity(&self) -> usize {
        self.real_data.len()
    }

    pub fn set_offset(&mut self, offset: usize) {
        assert!(
            offset <= self.capacity(),
            "offset {offset} beyond capacity {}",
            self.capacity()
        );
        self.offset = offset;
    }

    pub fn offset(&self) -> usize {
        self.offset
    }

    /// DidConsume: advances the offset over `bytes` of the free space.
    pub fn did_consume(&mut self, bytes: usize) {
        assert!(bytes <= self.remaining_capacity());
        self.offset += bytes;
    }

    pub fn remaining_capacity(&self) -> usize {
        self.capacity() - self.offset
    }

    /// The whole buffer, the bytes before the offset included.
    pub fn everything(&self) -> &[u8] {
        &self.real_data
    }

    pub fn everything_mut(&mut self) -> &mut [u8] {
        &mut self.real_data
    }

    /// The free space after the offset.
    pub fn span_mut(&mut self) -> &mut [u8] {
        &mut self.real_data[self.offset..]
    }

    pub fn span_before_offset(&self) -> &[u8] {
        &self.real_data[..self.offset]
    }
}
