//! Chromium net/websockets/websocket_deflater.cc: a message's bytes compressed (RFC 7692 §7.2.1 Compression).

use apiclient_compression::zlib::deflate::{DeflateState, Flush};
use apiclient_compression::zlib::{Z_BUF_ERROR, Z_OK};

/// kFixedBufferSize: the pieces deflate writes, whose ends show on the wire (deflate.rs).
const FIXED_BUFFER_SIZE: usize = 4096;

pub struct WebSocketDeflater {
    stream: DeflateState,
    takes_over_context: bool,
    buffer: Vec<u8>,
    are_bytes_added: bool,
}

impl WebSocketDeflater {
    /// Initialize: a window of 8 bits is one of 9, whose matches stay within 250 bytes.
    pub fn new(window_bits: u32, takes_over_context: bool) -> Self {
        Self {
            stream: DeflateState::new(window_bits.max(9)),
            takes_over_context,
            buffer: Vec::new(),
            are_bytes_added: false,
        }
    }

    pub fn add_bytes(&mut self, data: &[u8]) {
        if !data.is_empty() {
            self.are_bytes_added = true;
            self.deflate(data, Flush::No);
        }
    }

    /// Finish: the message's end, without the four bytes a receiver puts back.
    pub fn finish(&mut self) {
        if self.are_bytes_added {
            self.deflate(&[], Flush::Sync);
            assert!(
                self.buffer.ends_with(&[0, 0, 0xff, 0xff]),
                "a flushed stream ends with an empty stored block"
            );
            self.buffer.truncate(self.buffer.len() - 4);
        } else {
            self.buffer.push(0);
        }
        if !self.takes_over_context {
            self.stream.reset();
        }
        self.are_bytes_added = false;
    }

    pub fn current_output_size(&self) -> usize {
        self.buffer.len()
    }

    /// GetOutput of all there is.
    pub fn take_output(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.buffer)
    }

    fn deflate(&mut self, mut data: &[u8], flush: Flush) {
        let mut piece = [0; FIXED_BUFFER_SIZE];
        loop {
            let (written, code) = self.stream.deflate(&mut data, flush, &mut piece);
            self.buffer.extend_from_slice(&piece[..written]);
            if code != Z_OK {
                assert!(
                    code == Z_BUF_ERROR && data.is_empty(),
                    "deflate stops where it has taken everything"
                );
                return;
            }
        }
    }
}
