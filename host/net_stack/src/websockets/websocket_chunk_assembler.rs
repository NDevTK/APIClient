//! Chromium net/websockets/websocket_chunk_assembler.cc: chunks as frames. A data frame's chunk goes on as a frame at
//! once, the later ones as continuations; a control frame waits for its end.

use super::websocket_frame::*;
use crate::base::net_errors::*;

/// kMaxControlFramePayload (RFC 6455 §5.5 Control Frames).
const MAX_CONTROL_FRAME_PAYLOAD: u64 = 125;

#[derive(Default)]
pub struct WebSocketChunkAssembler {
    /// The frame whose chunks are coming, with whether one has gone on already.
    current: Option<(WebSocketFrameHeader, bool)>,
    /// A control frame's payload so far.
    chunk_buffer: Vec<u8>,
}

impl WebSocketChunkAssembler {
    /// HandleChunk: the frame `chunk` makes, or None where more of it has to come.
    pub fn handle_chunk(
        &mut self,
        chunk: WebSocketFrameChunk,
    ) -> Result<Option<WebSocketFrame>, NetError> {
        if let Some(header) = chunk.header {
            assert!(
                self.current.is_none(),
                "a frame begins after the one before it ended"
            );
            self.current = Some((header, false));
        }
        let (header, continues) = self
            .current
            .as_mut()
            .expect("a frame's first chunk has its head");
        if is_control_op_code(header.opcode) {
            if !header.is_final || header.payload_length > MAX_CONTROL_FRAME_PAYLOAD {
                return Err(ERR_WS_PROTOCOL_ERROR);
            }
            self.chunk_buffer.extend_from_slice(&chunk.payload);
            if !chunk.final_chunk {
                return Ok(None);
            }
            let header = header.clone();
            let payload = std::mem::take(&mut self.chunk_buffer);
            self.current = None;
            return Ok(Some(WebSocketFrame { header, payload }));
        }
        if *continues && !chunk.final_chunk && chunk.payload.is_empty() {
            return Ok(None);
        }
        let mut now = header.clone();
        if *continues {
            now.opcode = OP_CODE_CONTINUATION;
            now.reserved1 = false;
            now.reserved2 = false;
            now.reserved3 = false;
        }
        now.payload_length = chunk.payload.len() as u64;
        now.is_final = header.is_final && chunk.final_chunk;
        *continues = true;
        if chunk.final_chunk {
            self.current = None;
        }
        Ok(Some(WebSocketFrame {
            header: now,
            payload: chunk.payload,
        }))
    }
}
