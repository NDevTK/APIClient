//! Chromium net/websockets/websocket_frame.cc: a frame's head and its bytes (RFC 6455 §5.2 Base Framing Protocol),
//! its masking (§5.3 Client-to-Server Masking), and what a close frame holds (§5.5.1 Close).

use super::websocket_errors::*;

pub const OP_CODE_CONTINUATION: u8 = 0x0;
pub const OP_CODE_TEXT: u8 = 0x1;
pub const OP_CODE_BINARY: u8 = 0x2;
pub const OP_CODE_CLOSE: u8 = 0x8;
pub const OP_CODE_PING: u8 = 0x9;
pub const OP_CODE_PONG: u8 = 0xA;

pub(super) const FINAL_BIT: u8 = 0x80;
pub(super) const RESERVED1_BIT: u8 = 0x40;
pub(super) const RESERVED2_BIT: u8 = 0x20;
pub(super) const RESERVED3_BIT: u8 = 0x10;
pub(super) const OP_CODE_MASK: u8 = 0xF;
pub(super) const MASK_BIT: u8 = 0x80;
pub(super) const MAX_PAYLOAD_LENGTH_WITHOUT_EXTENDED_LENGTH_FIELD: u64 = 125;
pub(super) const PAYLOAD_LENGTH_WITH_TWO_BYTE_EXTENDED_LENGTH_FIELD: u8 = 126;
pub(super) const PAYLOAD_LENGTH_WITH_EIGHT_BYTE_EXTENDED_LENGTH_FIELD: u8 = 127;

pub type WebSocketMaskingKey = [u8; 4];

/// WebSocketFrameHeader. A frame's payload may come in several `WebSocketFrame`s, each a frame of its own to what
/// reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WebSocketFrameHeader {
    pub is_final: bool,
    pub reserved1: bool,
    pub reserved2: bool,
    pub reserved3: bool,
    pub opcode: u8,
    /// The key of a masked frame. No server may mask one, so the channel refuses it.
    pub masking_key: Option<WebSocketMaskingKey>,
    pub payload_length: u64,
}

impl WebSocketFrameHeader {
    pub fn new(opcode: u8) -> Self {
        Self {
            is_final: false,
            reserved1: false,
            reserved2: false,
            reserved3: false,
            opcode,
            masking_key: None,
            payload_length: 0,
        }
    }
}

/// IsKnownDataOpCode.
pub fn is_known_data_op_code(opcode: u8) -> bool {
    matches!(opcode, OP_CODE_CONTINUATION | OP_CODE_TEXT | OP_CODE_BINARY)
}

/// IsKnownControlOpCode or IsReservedControlOpCode.
pub fn is_control_op_code(opcode: u8) -> bool {
    opcode & 0x8 != 0
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WebSocketFrame {
    pub header: WebSocketFrameHeader,
    pub payload: Vec<u8>,
}

impl WebSocketFrame {
    /// A whole frame of the client's.
    pub fn new(opcode: u8, is_final: bool, payload: Vec<u8>) -> Self {
        let mut header = WebSocketFrameHeader::new(opcode);
        header.is_final = is_final;
        header.payload_length = payload.len() as u64;
        Self { header, payload }
    }
}

/// WebSocketFrameChunk: a piece of a frame as it arrived, the first with the frame's head.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WebSocketFrameChunk {
    pub header: Option<WebSocketFrameHeader>,
    pub final_chunk: bool,
    pub payload: Vec<u8>,
}

/// WriteWebSocketFrameHeader for a client's frame, which is always masked, by `masking_key`.
pub fn write_websocket_frame_header(
    header: &WebSocketFrameHeader,
    masking_key: &WebSocketMaskingKey,
    out: &mut Vec<u8>,
) {
    debug_assert_eq!(
        header.opcode & OP_CODE_MASK,
        header.opcode,
        "an opcode is of four bits"
    );
    let mut first_byte = header.opcode;
    for (on, bit) in [
        (header.is_final, FINAL_BIT),
        (header.reserved1, RESERVED1_BIT),
        (header.reserved2, RESERVED2_BIT),
        (header.reserved3, RESERVED3_BIT),
    ] {
        if on {
            first_byte |= bit;
        }
    }
    out.push(first_byte);
    if header.payload_length <= MAX_PAYLOAD_LENGTH_WITHOUT_EXTENDED_LENGTH_FIELD {
        out.push(MASK_BIT | header.payload_length as u8);
    } else if let Ok(length) = u16::try_from(header.payload_length) {
        out.push(MASK_BIT | PAYLOAD_LENGTH_WITH_TWO_BYTE_EXTENDED_LENGTH_FIELD);
        out.extend_from_slice(&length.to_be_bytes());
    } else {
        out.push(MASK_BIT | PAYLOAD_LENGTH_WITH_EIGHT_BYTE_EXTENDED_LENGTH_FIELD);
        out.extend_from_slice(&header.payload_length.to_be_bytes());
    }
    out.extend_from_slice(masking_key);
}

/// MaskWebSocketFramePayload over a frame's payload from its start.
pub fn mask_websocket_frame_payload(masking_key: &WebSocketMaskingKey, data: &mut [u8]) {
    let key = u32::from_ne_bytes(*masking_key);
    let (words, rest) = data.as_chunks_mut::<4>();
    for word in words {
        *word = (u32::from_ne_bytes(*word) ^ key).to_ne_bytes();
    }
    for (byte, key) in rest.iter_mut().zip(masking_key) {
        *byte ^= key;
    }
}

/// ParseCloseFrame's result where the frame is well formed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CloseFrame {
    pub code: u16,
    pub reason: String,
}

/// What a connection ends with for a frame that breaks the protocol: the code and the reason for the server, and
/// Chrome's message for the console.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Broken {
    pub code: u16,
    pub reason: &'static str,
    pub message: String,
}

/// ParseCloseFrame.
pub fn parse_close_frame(payload: &[u8]) -> Result<CloseFrame, Broken> {
    let broken = |reason, message: &str| {
        Err(Broken {
            code: PROTOCOL_ERROR,
            reason,
            message: message.to_owned(),
        })
    };
    let (code, reason) = match payload {
        [] => {
            return Ok(CloseFrame {
                code: NO_STATUS_RECEIVED,
                reason: String::new(),
            });
        }
        [_] => {
            return broken(
                "",
                "Received a broken close frame with an invalid size of 1 byte.",
            );
        }
        [high, low, reason @ ..] => (u16::from_be_bytes([*high, *low]), reason),
    };
    if matches!(code, NO_STATUS_RECEIVED | ABNORMAL_CLOSURE | TLS_HANDSHAKE) {
        return broken(
            "",
            "Received a broken close frame containing a reserved status code.",
        );
    }
    match std::str::from_utf8(reason) {
        Ok(reason) => Ok(CloseFrame {
            code,
            reason: reason.to_owned(),
        }),
        Err(_) => broken(
            "Invalid UTF-8 in Close frame",
            "Received a broken close frame containing invalid UTF-8.",
        ),
    }
}
