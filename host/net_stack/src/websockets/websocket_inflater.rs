//! Chromium net/websockets/websocket_inflater.cc: a message's bytes decompressed (RFC 7692 §7.2.2 Decompression). At
//! most `CAPACITY` bytes are decompressed ahead of what was taken, so a small message that stands for a large one
//! takes no memory before its reader wants it.

use apiclient_compression::zlib::contrib::optimizations::inflate::InflateState;
use apiclient_compression::zlib::{Z_BUF_ERROR, Z_OK, Z_STREAM_END};

/// The data is no deflate stream.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Invalid;

/// output_buffer_'s capacity: WebSocketDeflateStream's kChunkSize.
pub const CAPACITY: usize = 32 * 1024;

pub struct WebSocketInflater {
    stream: InflateState,
    /// input_queue_: what was added and not yet read, from `at` on.
    input: Vec<u8>,
    at: usize,
    output: Vec<u8>,
}

impl WebSocketInflater {
    /// A server's window is never over 15 bits, whatever was agreed.
    pub fn new() -> Self {
        Self {
            stream: InflateState::new(-15).expect("a raw stream's window of 15 bits"),
            input: Vec::new(),
            at: 0,
            output: Vec::new(),
        }
    }

    pub fn add_bytes(&mut self, data: &[u8]) -> Result<(), Invalid> {
        self.input.drain(..self.at);
        self.at = 0;
        self.input.extend_from_slice(data);
        self.fill()
    }

    /// Finish: the empty block's four bytes that the sender left out.
    pub fn finish(&mut self) -> Result<(), Invalid> {
        self.add_bytes(&[0, 0, 0xff, 0xff])
    }

    pub fn current_output_size(&self) -> usize {
        self.output.len()
    }

    /// GetOutput of all that is decompressed, after which more of what waits is.
    pub fn take_output(&mut self) -> Result<Vec<u8>, Invalid> {
        let output = std::mem::take(&mut self.output);
        self.fill()?;
        Ok(output)
    }

    /// InflateExistingInput and InflateChokedInput: decompresses until the output is full or the input is used up.
    fn fill(&mut self) -> Result<(), Invalid> {
        while self.output.len() < CAPACITY {
            let from = self.output.len();
            self.output.resize(CAPACITY, 0);
            let mut input = &self.input[self.at..];
            let mut room = &mut self.output[from..];
            let result = self.stream.inflate(&mut input, &mut room);
            let to = CAPACITY - room.len();
            self.at = self.input.len() - input.len();
            self.output.truncate(to);
            match result {
                // A block marked as the stream's last ends the stream, and another may follow it.
                Z_STREAM_END => self.stream.reset(),
                Z_OK | Z_BUF_ERROR if to == from => return Ok(()),
                Z_OK | Z_BUF_ERROR => {}
                _ => return Err(Invalid),
            }
        }
        Ok(())
    }
}

impl Default for WebSocketInflater {
    fn default() -> Self {
        Self::new()
    }
}
