//! Chromium net/websockets/websocket_frame_parser.cc: a server's bytes as frames' chunks, in pieces of any size.

use super::websocket_errors::*;
use super::websocket_frame::*;

/// kMaximumFrameHeaderSize: two bytes, a length of eight and a mask of four.
const MAXIMUM_FRAME_HEADER_SIZE: usize = 14;

#[derive(Default)]
pub struct WebSocketFrameParser {
    /// The start of a head whose rest has not come.
    incomplete_header_buffer: Vec<u8>,
    /// The frame whose payload is being read, and how much of it was.
    current_frame_header: Option<WebSocketFrameHeader>,
    frame_offset: u64,
    /// The code of the first frame that broke the protocol, after which nothing is read.
    error: Option<u16>,
}

impl WebSocketFrameParser {
    /// Decode: `data`'s chunks onto `frame_chunks`, or the close code of a head that breaks the protocol.
    pub fn decode(
        &mut self,
        mut data: &[u8],
        frame_chunks: &mut Vec<WebSocketFrameChunk>,
    ) -> Result<(), u16> {
        if let Some(error) = self.error {
            return Err(error);
        }
        if data.is_empty() {
            return Ok(());
        }
        let mut first_chunk = false;
        if !self.incomplete_header_buffer.is_empty() {
            let original_size = self.incomplete_header_buffer.len();
            let more = data.len().min(MAXIMUM_FRAME_HEADER_SIZE - original_size);
            self.incomplete_header_buffer
                .extend_from_slice(&data[..more]);
            let buffer = std::mem::take(&mut self.incomplete_header_buffer);
            let consumed = self.decode_frame_header(&buffer)?;
            if self.current_frame_header.is_none() {
                self.incomplete_header_buffer = buffer;
                return Ok(());
            }
            data = &data[consumed - original_size..];
            first_chunk = true;
        }
        while !data.is_empty() || first_chunk {
            if self.current_frame_header.is_none() {
                let consumed = self.decode_frame_header(data)?;
                if self.current_frame_header.is_none() {
                    self.incomplete_header_buffer.extend_from_slice(data);
                    return Ok(());
                }
                data = &data[consumed..];
                first_chunk = true;
            }
            frame_chunks.push(self.decode_frame_payload(first_chunk, &mut data));
            first_chunk = false;
        }
        Ok(())
    }

    fn fail<T>(&mut self, error: u16) -> Result<T, u16> {
        self.error = Some(error);
        Err(error)
    }

    /// DecodeFrameHeader: the head's length, with the head kept; 0 where it is not whole yet.
    fn decode_frame_header(&mut self, data: &[u8]) -> Result<usize, u16> {
        let [first_byte, second_byte, rest @ ..] = data else {
            return Ok(0);
        };
        let mut current = 2;
        let payload_length = match second_byte & !MASK_BIT {
            PAYLOAD_LENGTH_WITH_TWO_BYTE_EXTENDED_LENGTH_FIELD => {
                let Some(length) = rest.first_chunk() else {
                    return Ok(0);
                };
                current += 2;
                let length = u64::from(u16::from_be_bytes(*length));
                if length <= MAX_PAYLOAD_LENGTH_WITHOUT_EXTENDED_LENGTH_FIELD {
                    return self.fail(PROTOCOL_ERROR);
                }
                length
            }
            PAYLOAD_LENGTH_WITH_EIGHT_BYTE_EXTENDED_LENGTH_FIELD => {
                let Some(length) = rest.first_chunk() else {
                    return Ok(0);
                };
                current += 8;
                let length = u64::from_be_bytes(*length);
                if length <= u64::from(u16::MAX) || length > i64::MAX as u64 {
                    return self.fail(PROTOCOL_ERROR);
                }
                if length > i32::MAX as u64 {
                    return self.fail(MESSAGE_TOO_BIG);
                }
                length
            }
            length => u64::from(length),
        };
        let masking_key = if second_byte & MASK_BIT != 0 {
            let Some(key) = data[current..].first_chunk() else {
                return Ok(0);
            };
            current += key.len();
            Some(*key)
        } else {
            None
        };
        self.current_frame_header = Some(WebSocketFrameHeader {
            is_final: first_byte & FINAL_BIT != 0,
            reserved1: first_byte & RESERVED1_BIT != 0,
            reserved2: first_byte & RESERVED2_BIT != 0,
            reserved3: first_byte & RESERVED3_BIT != 0,
            opcode: first_byte & OP_CODE_MASK,
            masking_key,
            payload_length,
        });
        debug_assert_eq!(
            self.frame_offset, 0,
            "a frame begins at its payload's start"
        );
        Ok(current)
    }

    fn decode_frame_payload(&mut self, first_chunk: bool, data: &mut &[u8]) -> WebSocketFrameChunk {
        let header = self
            .current_frame_header
            .as_ref()
            .expect("a payload follows its head");
        let left = header.payload_length - self.frame_offset;
        let (payload, rest) = data.split_at(left.min(data.len() as u64) as usize);
        *data = rest;
        self.frame_offset += payload.len() as u64;
        let final_chunk = self.frame_offset == header.payload_length;
        let chunk = WebSocketFrameChunk {
            header: first_chunk.then(|| header.clone()),
            final_chunk,
            payload: payload.to_vec(),
        };
        if final_chunk {
            self.current_frame_header = None;
            self.frame_offset = 0;
        }
        chunk
    }
}
