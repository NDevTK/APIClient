//! Chromium net/websockets/websocket_extension.h: an extension with its parameters (RFC 6455 §9.1 Negotiating
//! Extensions).

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Parameter {
    pub name: Vec<u8>,
    /// Never empty.
    pub value: Option<Vec<u8>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WebSocketExtension {
    pub name: Vec<u8>,
    pub parameters: Vec<Parameter>,
}
