//! Chromium net/websockets/websocket_basic_stream.cc: frames over a connection, masked as they are sent and read as
//! they come. Its owner reports the connection's ends of a wait: `on_read_ready` and `on_write_complete`.

use std::collections::VecDeque;
use std::time::Instant;

use super::websocket_chunk_assembler::WebSocketChunkAssembler;
use super::websocket_errors::websocket_error_to_net_error;
use super::websocket_frame::*;
use super::websocket_frame_parser::WebSocketFrameParser;
use crate::base::net_errors::*;
use crate::base::rand_util::rand_bytes;

/// kLargeReadBufferSize and kSmallReadBufferSize: a fast connection is read in large pieces.
const LARGE_READ_BUFFER_SIZE: usize = 131_000;
const SMALL_READ_BUFFER_SIZE: usize = 1000;
/// kThresholdInBytesPerSecond: what counts as fast.
const THRESHOLD_IN_BYTES_PER_SECOND: f64 = 1200.0 * 1000.0;
/// rolling_average_window_.
const ROLLING_AVERAGE_WINDOW: usize = 100;

/// WebSocketBasicStream::Adapter: the connection, an HTTP/1.1 socket or a stream of an HTTP/2 session.
pub trait Adapter {
    /// Bytes into `buf`: a count, 0 at the peer's end, ERR_IO_PENDING or another error.
    fn read(&mut self, buf: &mut [u8]) -> NetError;

    /// How many of `buf`'s bytes were written, or ERR_IO_PENDING, after which the owner reports the count.
    /// `is_final` with the bytes after which nothing is sent.
    fn write(&mut self, buf: &[u8], is_final: bool) -> NetError;

    fn disconnect(&mut self);
}

/// WebSocketStream. A read or a write that answered ERR_IO_PENDING goes on by `on_read_ready` or
/// `on_write_complete`, which answer as the call would have.
pub trait WebSocketStream {
    /// ReadFrames: at least one frame onto `frames` and OK, ERR_IO_PENDING, or an error.
    fn read_frames(&mut self, frames: &mut Vec<WebSocketFrame>) -> NetError;

    /// The connection can be read again (`OK`), or its read failed.
    fn on_read_ready(&mut self, result: NetError, frames: &mut Vec<WebSocketFrame>) -> NetError;

    /// WriteFrames.
    fn write_frames(&mut self, frames: Vec<WebSocketFrame>) -> NetError;

    /// The write that waited ended with `result`, a count or an error.
    fn on_write_complete(&mut self, result: NetError) -> NetError;

    fn close(&mut self);
}

/// BufferSizeManager: which of the two sizes the connection's speed asks for.
#[derive(Default)]
struct BufferSizeManager {
    read_start_timestamps: VecDeque<Instant>,
    recent_read_sizes: VecDeque<usize>,
    rolling_byte_total: usize,
    is_large: bool,
}

impl BufferSizeManager {
    fn on_read_complete(&mut self, now: Instant, size: usize) {
        self.rolling_byte_total += size;
        self.recent_read_sizes.push_back(size);
        if self.read_start_timestamps.len() < ROLLING_AVERAGE_WINDOW {
            return;
        }
        let start = self
            .read_start_timestamps
            .pop_front()
            .expect("a window of read starts");
        let took = (now - start).as_secs_f64();
        self.is_large = self.rolling_byte_total as f64 / THRESHOLD_IN_BYTES_PER_SECOND >= took;
        self.rolling_byte_total -= self
            .recent_read_sizes
            .pop_front()
            .expect("each read that began ended");
    }
}

pub struct WebSocketBasicStream {
    connection: Box<dyn Adapter>,
    /// The bytes that came with the handshake's response.
    http_read_buffer: Vec<u8>,
    read_buffer: Vec<u8>,
    sizes: BufferSizeManager,
    parser: WebSocketFrameParser,
    chunk_assembler: WebSocketChunkAssembler,
    /// The write that is out: its bytes, how many went, and whether nothing follows them.
    writing: Option<(Vec<u8>, usize, bool)>,
}

impl WebSocketBasicStream {
    pub fn new(connection: Box<dyn Adapter>, http_read_buffer: Vec<u8>) -> Self {
        Self {
            connection,
            http_read_buffer,
            read_buffer: vec![0; SMALL_READ_BUFFER_SIZE],
            sizes: BufferSizeManager::default(),
            parser: WebSocketFrameParser::default(),
            chunk_assembler: WebSocketChunkAssembler::default(),
            writing: None,
        }
    }

    /// Reads until there is a frame.
    fn read_everything(&mut self, frames: &mut Vec<WebSocketFrame>) -> NetError {
        loop {
            let size = if self.sizes.is_large {
                LARGE_READ_BUFFER_SIZE
            } else {
                SMALL_READ_BUFFER_SIZE
            };
            if self.read_buffer.len() != size {
                self.read_buffer = vec![0; size];
            }
            let result = self.connection.read(&mut self.read_buffer);
            if result == ERR_IO_PENDING {
                return result;
            }
            let result = self.handle_read_result(result, frames);
            if result != ERR_IO_PENDING {
                return result;
            }
            self.sizes.read_start_timestamps.push_back(Instant::now());
        }
    }

    fn handle_read_result(
        &mut self,
        result: NetError,
        frames: &mut Vec<WebSocketFrame>,
    ) -> NetError {
        let Ok(count) = usize::try_from(result) else {
            return result;
        };
        if count == 0 {
            return ERR_CONNECTION_CLOSED;
        }
        self.sizes.on_read_complete(Instant::now(), count);
        let buffer = std::mem::take(&mut self.read_buffer);
        let result = self.decode(&buffer[..count], frames);
        self.read_buffer = buffer;
        result
    }

    /// The frames `data` completes: OK, ERR_IO_PENDING where it completes none, or an error.
    fn decode(&mut self, data: &[u8], frames: &mut Vec<WebSocketFrame>) -> NetError {
        let mut chunks = Vec::new();
        if let Err(error) = self.parser.decode(data, &mut chunks) {
            return websocket_error_to_net_error(error);
        }
        for chunk in chunks {
            match self.chunk_assembler.handle_chunk(chunk) {
                Ok(frame) => frames.extend(frame),
                Err(error) => return error,
            }
        }
        if frames.is_empty() {
            ERR_IO_PENDING
        } else {
            OK
        }
    }

    /// DrainWriteBuffer: writes what is out until the connection waits or all of it went.
    fn drain(&mut self) -> NetError {
        while let Some((buffer, at, is_final)) = &mut self.writing {
            if *at == buffer.len() {
                self.writing = None;
                return OK;
            }
            let result = self.connection.write(&buffer[*at..], *is_final);
            assert_ne!(result, 0, "a write of some bytes writes one at the least");
            match usize::try_from(result) {
                Ok(count) => *at += count,
                Err(_) => return result,
            }
        }
        OK
    }
}

impl WebSocketStream for WebSocketBasicStream {
    fn read_frames(&mut self, frames: &mut Vec<WebSocketFrame>) -> NetError {
        debug_assert!(frames.is_empty(), "the frames read before were handled");
        if !self.http_read_buffer.is_empty() {
            let buffer = std::mem::take(&mut self.http_read_buffer);
            let result = self.decode(&buffer, frames);
            if result != ERR_IO_PENDING {
                return result;
            }
        }
        self.sizes.read_start_timestamps.push_back(Instant::now());
        self.read_everything(frames)
    }

    fn on_read_ready(&mut self, result: NetError, frames: &mut Vec<WebSocketFrame>) -> NetError {
        if result < 0 {
            return result;
        }
        self.read_everything(frames)
    }

    fn write_frames(&mut self, frames: Vec<WebSocketFrame>) -> NetError {
        assert!(self.writing.is_none(), "one write is out at a time");
        if frames.is_empty() {
            return OK;
        }
        let mut combined = Vec::new();
        let mut is_final = false;
        for mut frame in frames {
            is_final |= frame.header.opcode == OP_CODE_CLOSE;
            let mut masking_key = WebSocketMaskingKey::default();
            rand_bytes(&mut masking_key);
            debug_assert_eq!(
                frame.header.payload_length,
                frame.payload.len() as u64,
                "a frame's head states its payload"
            );
            write_websocket_frame_header(&frame.header, &masking_key, &mut combined);
            mask_websocket_frame_payload(&masking_key, &mut frame.payload);
            combined.extend_from_slice(&frame.payload);
        }
        self.writing = Some((combined, 0, is_final));
        self.drain()
    }

    fn on_write_complete(&mut self, result: NetError) -> NetError {
        let (_, at, _) = self.writing.as_mut().expect("the write that ended was out");
        match usize::try_from(result) {
            Ok(count) => *at += count,
            Err(_) => return result,
        }
        self.drain()
    }

    fn close(&mut self) {
        self.connection.disconnect();
    }
}
