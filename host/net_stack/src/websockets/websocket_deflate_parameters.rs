//! Chromium net/websockets/websocket_deflate_parameters.cc: permessage-deflate's parameters as a server answers them
//! (RFC 7692 §7.1 Negotiation Parameters).

use super::websocket_extension::WebSocketExtension;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WebSocketDeflateParameters {
    pub server_no_context_take_over: bool,
    pub client_no_context_take_over: bool,
    pub server_max_window_bits: Option<u32>,
    pub client_max_window_bits: Option<u32>,
}

/// GetWindowBits with IsValidWindowBits: 8 to 15, without a leading zero.
fn get_window_bits(value: Option<&[u8]>) -> Option<u32> {
    match value? {
        [digit @ b'8'..=b'9'] => Some(u32::from(digit - b'0')),
        [b'1', digit @ b'0'..=b'5'] => Some(10 + u32::from(digit - b'0')),
        _ => None,
    }
}

impl WebSocketDeflateParameters {
    /// Initialize with IsValidAsResponse: what a server's `extension` asks for, or why it is none.
    pub fn from_response(extension: &WebSocketExtension) -> Result<Self, String> {
        let mut made = Self::default();
        for p in &extension.parameters {
            let name = String::from_utf8_lossy(&p.name);
            let duplicate = || {
                Err(format!(
                    "Received duplicate permessage-deflate extension parameter {name}"
                ))
            };
            let invalid = || Err(format!("Received invalid {name} parameter"));
            let value = p.value.as_deref();
            match p.name.as_slice() {
                b"server_no_context_takeover" | b"client_no_context_takeover" => {
                    let flag = if p.name.starts_with(b"server") {
                        &mut made.server_no_context_take_over
                    } else {
                        &mut made.client_no_context_take_over
                    };
                    if *flag {
                        return duplicate();
                    }
                    if value.is_some() {
                        return invalid();
                    }
                    *flag = true;
                }
                b"server_max_window_bits" | b"client_max_window_bits" => {
                    let of_client = p.name.starts_with(b"client");
                    let bits = if of_client {
                        &mut made.client_max_window_bits
                    } else {
                        &mut made.server_max_window_bits
                    };
                    if bits.is_some() {
                        return duplicate();
                    }
                    if of_client && value.is_none() {
                        return Err("client_max_window_bits must have value".to_owned());
                    }
                    let Some(value) = get_window_bits(value) else {
                        return invalid();
                    };
                    *bits = Some(value);
                }
                _ => {
                    return Err(
                        "Received an unexpected permessage-deflate extension parameter".to_owned(),
                    );
                }
            }
        }
        Ok(made)
    }
}
