//! Chromium net/base/elements_upload_data_stream.cc at 155.0.8059.84: a body of known length made of elements read
//! in order. The network process sends bytes the zone computed, so every element is in memory and every Init and
//! Read completes at once; a file or blob element is read by the zone, which holds it.

use super::io_buffer::IoBuffer;
use super::net_errors::*;
use super::upload_bytes_element_reader::UploadBytesElementReader;
use super::upload_data_stream::{UploadDataStream, UploadDataStreamState};

pub struct ElementsUploadDataStream {
    state: UploadDataStreamState,
    element_readers: Vec<UploadBytesElementReader>,
    /// The element the next read starts in.
    element_index: usize,
}

impl ElementsUploadDataStream {
    pub fn new(element_readers: Vec<UploadBytesElementReader>, identifier: i64) -> Self {
        Self {
            state: UploadDataStreamState::new(false, false, identifier),
            element_readers,
            element_index: 0,
        }
    }

    /// CreateWithReader.
    pub fn create_with_reader(reader: UploadBytesElementReader) -> Self {
        Self::new(vec![reader], 0)
    }
}

impl UploadDataStream for ElementsUploadDataStream {
    fn state(&self) -> &UploadDataStreamState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut UploadDataStreamState {
        &mut self.state
    }

    /// InitInternal (InitElements from 0): the length is the elements' total.
    fn init_internal(&mut self) -> NetError {
        let mut total_size = 0u64;
        for reader in &mut self.element_readers {
            reader.init();
            total_size = total_size
                .checked_add(reader.get_content_length())
                .expect("in-memory elements total less than u64::MAX bytes");
        }
        self.set_size(total_size);
        OK
    }

    /// ReadInternal (ReadElements): fills `buf[..buf_len]` from the elements in order.
    fn read_internal(&mut self, buf: &IoBuffer, buf_len: usize) -> NetError {
        debug_assert!(buf_len > 0);
        let mut consumed = 0;
        let mut out = buf.span_mut();
        while self.element_index < self.element_readers.len() {
            let reader = &mut self.element_readers[self.element_index];
            if reader.bytes_remaining() == 0 {
                self.element_index += 1;
                continue;
            }
            if consumed == buf_len {
                break;
            }
            consumed += reader.read(&mut out[consumed..buf_len]);
        }
        NetError::try_from(consumed).expect("a read's length fits a net result")
    }

    /// IsInMemory: every element is.
    fn is_in_memory(&self) -> bool {
        true
    }

    fn reset_internal(&mut self) {
        self.element_index = 0;
    }
}
