//! Chromium net/base/io_buffer.h at 155.0.8059.84: the buffers of an operation that can complete after the call
//! that started it returned. An IOBuffer is shared by the caller and the operation that writes it later; a
//! GrowableIOBuffer has one owner, which keeps its offset.

use std::cell::{Ref, RefCell, RefMut};
use std::rc::Rc;

/// IOBufferWithSize: bytes the operation keeps until it completes and the caller reads after. Clones share the
/// bytes, as scoped_refptr<IOBuffer> does.
#[derive(Clone, Debug, Default)]
pub struct IoBuffer(Rc<RefCell<Vec<u8>>>);

impl IoBuffer {
    /// `size` zeroed bytes.
    pub fn new(size: usize) -> Self {
        Self(Rc::new(RefCell::new(vec![0; size])))
    }

    pub fn size(&self) -> usize {
        self.0.borrow().len()
    }

    pub fn span(&self) -> Ref<'_, [u8]> {
        Ref::map(self.0.borrow(), Vec::as_slice)
    }

    pub fn span_mut(&self) -> RefMut<'_, [u8]> {
        RefMut::map(self.0.borrow_mut(), Vec::as_mut_slice)
    }

    /// Whether the two are one buffer.
    pub fn ptr_eq(&self, other: &IoBuffer) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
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
