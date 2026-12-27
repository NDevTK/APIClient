//! Chromium net/websockets/websocket_deflate_stream.cc: permessage-deflate (RFC 7692) over another stream. Every
//! message is sent compressed, as Chrome's WebSocketDeflatePredictorImpl has it.

use std::collections::VecDeque;

use super::websocket_basic_stream::WebSocketStream;
use super::websocket_deflate_parameters::WebSocketDeflateParameters;
use super::websocket_deflater::WebSocketDeflater;
use super::websocket_frame::*;
use super::websocket_inflater::{CAPACITY, WebSocketInflater};
use crate::base::net_errors::*;

/// kChunkSize: a compressed frame goes out once it is this long, and an inflated one goes on at this length.
const CHUNK_SIZE: usize = CAPACITY;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ReadingState {
    NotReading,
    ReadingUncompressedMessage,
    ReadingCompressedMessage,
}

pub struct WebSocketDeflateStream {
    stream: Box<dyn WebSocketStream>,
    deflater: WebSocketDeflater,
    inflater: WebSocketInflater,
    is_writing_message: bool,
    current_writing_opcode: u8,
    reading_state: ReadingState,
    current_reading_opcode: u8,
    /// A frame of a compressed message whose inflated bytes were not all taken: whether it is the message's last.
    inflating_frame: Option<bool>,
    pending_input_frames: VecDeque<WebSocketFrame>,
}

impl WebSocketDeflateStream {
    pub fn new(stream: Box<dyn WebSocketStream>, params: &WebSocketDeflateParameters) -> Self {
        Self {
            stream,
            deflater: WebSocketDeflater::new(
                params.client_max_window_bits.unwrap_or(15),
                !params.client_no_context_take_over,
            ),
            inflater: WebSocketInflater::new(),
            is_writing_message: false,
            current_writing_opcode: OP_CODE_CONTINUATION,
            reading_state: ReadingState::NotReading,
            current_reading_opcode: OP_CODE_CONTINUATION,
            inflating_frame: None,
            pending_input_frames: VecDeque::new(),
        }
    }

    fn deflate(&mut self, frames: Vec<WebSocketFrame>) -> Vec<WebSocketFrame> {
        let mut frames_to_write = Vec::new();
        for frame in frames {
            if !is_known_data_op_code(frame.header.opcode) {
                frames_to_write.push(frame);
                continue;
            }
            if !self.is_writing_message {
                self.current_writing_opcode = frame.header.opcode;
                self.is_writing_message = true;
            }
            let is_final = frame.header.is_final;
            self.deflater.add_bytes(&frame.payload);
            if is_final {
                self.deflater.finish();
            }
            if self.deflater.current_output_size() >= CHUNK_SIZE || is_final {
                let opcode = self.current_writing_opcode;
                let mut compressed =
                    WebSocketFrame::new(opcode, is_final, self.deflater.take_output());
                compressed.header.reserved1 = opcode != OP_CODE_CONTINUATION;
                self.current_writing_opcode = OP_CODE_CONTINUATION;
                frames_to_write.push(compressed);
            }
            self.is_writing_message = !is_final;
        }
        frames_to_write
    }

    /// Inflate: what waits, onto `frames`, up to about two chunks of inflated bytes.
    fn inflate(&mut self, frames: &mut Vec<WebSocketFrame>) -> NetError {
        let mut total_inflated_bytes = 0;
        loop {
            let is_final = if let Some(is_final) = self.inflating_frame.take() {
                is_final
            } else {
                let Some(frame) = self.pending_input_frames.pop_front() else {
                    break;
                };
                if !is_known_data_op_code(frame.header.opcode) {
                    frames.push(frame);
                    continue;
                }
                if self.reading_state == ReadingState::NotReading {
                    self.reading_state = if frame.header.reserved1 {
                        ReadingState::ReadingCompressedMessage
                    } else {
                        ReadingState::ReadingUncompressedMessage
                    };
                    self.current_reading_opcode = frame.header.opcode;
                } else if frame.header.reserved1 {
                    return ERR_WS_PROTOCOL_ERROR;
                }
                let is_final = frame.header.is_final;
                if self.reading_state == ReadingState::ReadingUncompressedMessage {
                    if is_final {
                        self.reading_state = ReadingState::NotReading;
                    }
                    frames.push(frame);
                    continue;
                }
                if self.inflater.add_bytes(&frame.payload).is_err()
                    || (is_final && self.inflater.finish().is_err())
                {
                    return ERR_WS_PROTOCOL_ERROR;
                }
                is_final
            };
            while self.inflater.current_output_size() >= CHUNK_SIZE || is_final {
                let Ok(data) = self.inflater.take_output() else {
                    return ERR_WS_PROTOCOL_ERROR;
                };
                let ends = is_final && self.inflater.current_output_size() == 0;
                total_inflated_bytes += data.len();
                frames.push(WebSocketFrame::new(self.current_reading_opcode, ends, data));
                self.current_reading_opcode = OP_CODE_CONTINUATION;
                if ends {
                    break;
                }
                if total_inflated_bytes + self.inflater.current_output_size() >= 2 * CHUNK_SIZE {
                    self.inflating_frame = Some(is_final);
                    return OK;
                }
            }
            if is_final {
                self.reading_state = ReadingState::NotReading;
            }
            if total_inflated_bytes >= 2 * CHUNK_SIZE && !self.pending_input_frames.is_empty() {
                return OK;
            }
        }
        if frames.is_empty() {
            ERR_IO_PENDING
        } else {
            OK
        }
    }

    /// InflateAndReadIfNecessary, from a read that answered `result` with what it left in `frames`.
    fn go_on(&mut self, mut result: NetError, frames: &mut Vec<WebSocketFrame>) -> NetError {
        while result == OK {
            self.pending_input_frames.extend(frames.drain(..));
            result = self.inflate(frames);
            if result != ERR_IO_PENDING {
                break;
            }
            result = self.stream.read_frames(frames);
        }
        if result < 0 && result != ERR_IO_PENDING {
            frames.clear();
            self.inflating_frame = None;
            self.pending_input_frames.clear();
        }
        result
    }
}

impl WebSocketStream for WebSocketDeflateStream {
    fn read_frames(&mut self, frames: &mut Vec<WebSocketFrame>) -> NetError {
        self.go_on(OK, frames)
    }

    fn on_read_ready(&mut self, result: NetError, frames: &mut Vec<WebSocketFrame>) -> NetError {
        let result = self.stream.on_read_ready(result, frames);
        self.go_on(result, frames)
    }

    fn write_frames(&mut self, frames: Vec<WebSocketFrame>) -> NetError {
        let frames = self.deflate(frames);
        self.stream.write_frames(frames)
    }

    fn on_write_complete(&mut self, result: NetError) -> NetError {
        self.stream.on_write_complete(result)
    }

    fn close(&mut self) {
        self.inflating_frame = None;
        self.pending_input_frames.clear();
        self.stream.close();
    }
}
