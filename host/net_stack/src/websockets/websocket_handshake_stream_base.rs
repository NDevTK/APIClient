//! Chromium net/websockets/websocket_handshake_stream_base.cc and websocket_handshake_stream_create_helper.cc: what the
//! opening handshake sends beside the caller's fields and checks of the answer, over HTTP/1.1 and HTTP/2 alike (RFC
//! 6455 §4.1 Client Requirements), and the way from the finished handshake to the channel.

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use super::websocket_basic_stream::{Adapter, WebSocketBasicStream, WebSocketStream};
use super::websocket_channel::WebSocketChannel;
use super::websocket_deflate_parameters::WebSocketDeflateParameters;
use super::websocket_deflate_stream::WebSocketDeflateStream;
use super::websocket_extension_parser::parse_websocket_extensions;
use crate::base::net_errors::NetError;
use crate::http::http_request_headers::HttpRequestHeaders;
use crate::http::http_response_headers::HttpResponseHeaders;

pub(super) const SEC_WEBSOCKET_PROTOCOL: &[u8] = b"Sec-WebSocket-Protocol";
pub(super) const SEC_WEBSOCKET_EXTENSIONS: &[u8] = b"Sec-WebSocket-Extensions";

/// The one extension asked for (CreateBasicStream).
const REQUESTED_EXTENSIONS: &[u8] = b"permessage-deflate; client_max_window_bits";

/// WebSocketStream::ConnectDelegate::OnFailure's arguments: Chrome's message for the console, the net error, and the
/// status where the server answered with one that is no upgrade.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failure {
    pub message: String,
    pub net_error: NetError,
    pub response_code: Option<i32>,
}

/// A handshake that succeeded: the frames' stream over its connection, and what the server chose.
pub struct Upgraded {
    pub stream: Box<dyn WebSocketStream>,
    pub sub_protocol: Vec<u8>,
    pub extensions: Vec<u8>,
    /// The values of its `Set-Cookie` fields.
    pub cookies: Vec<Vec<u8>>,
    /// Told the channel that takes the stream, to which the connection's ends of a wait go from then on.
    pub set_channel: Box<dyn FnOnce(Weak<WebSocketChannel>)>,
}

/// WebSocketHandshakeStreamBase::Upgrade; none where the connection went meanwhile.
pub trait WebSocketHandshakeStream {
    fn upgrade(&self) -> Option<Upgraded>;
}

/// WebSocketHandshakeStreamCreateHelper, which the request carries to the stream that the pool makes for it, and
/// through which that stream says how the handshake went.
pub struct WebSocketHandshakeStreamCreateHelper {
    pub requested_sub_protocols: Vec<Vec<u8>>,
    pub(super) stream: RefCell<Option<Weak<dyn WebSocketHandshakeStream>>>,
    pub(super) failure: RefCell<Option<Failure>>,
}

impl WebSocketHandshakeStreamCreateHelper {
    pub fn new(requested_sub_protocols: Vec<Vec<u8>>) -> Rc<Self> {
        Rc::new(Self {
            requested_sub_protocols,
            stream: RefCell::new(None),
            failure: RefCell::new(None),
        })
    }

    /// OnFailure of the request.
    pub(super) fn on_failure(
        &self,
        message: String,
        net_error: NetError,
        response_code: Option<i32>,
    ) {
        self.failure.replace(Some(Failure {
            message,
            net_error,
            response_code,
        }));
    }

    /// AddVectorHeaders.
    pub(super) fn add_vector_headers(&self, headers: &mut HttpRequestHeaders) {
        headers.set_header(SEC_WEBSOCKET_EXTENSIONS, REQUESTED_EXTENSIONS);
        if !self.requested_sub_protocols.is_empty() {
            headers.set_header(
                SEC_WEBSOCKET_PROTOCOL,
                &self.requested_sub_protocols.join(&b", "[..]),
            );
        }
    }
}

/// What a valid answer chose: the subprotocol, the extensions as the server wrote them, and permessage-deflate's
/// parameters where it is among them.
#[derive(Clone, Debug, Default)]
pub(super) struct Chosen {
    sub_protocol: Vec<u8>,
    extensions: Vec<u8>,
    cookies: Vec<Vec<u8>>,
    deflate: Option<WebSocketDeflateParameters>,
}

impl Chosen {
    /// ValidateSubProtocol and ValidateExtensions.
    pub(super) fn of(
        headers: &HttpResponseHeaders,
        requested_sub_protocols: &[Vec<u8>],
    ) -> Result<Self, String> {
        let sub_protocol = validate_sub_protocol(headers, requested_sub_protocols)?;
        let (extensions, deflate) = validate_extensions(headers)?;
        let mut line = 0;
        let cookies = std::iter::from_fn(|| headers.enumerate_header_lines(&mut line));
        let cookies = cookies.filter(|(name, _)| name.eq_ignore_ascii_case(b"set-cookie"));
        let cookies = cookies.map(|(_, value)| value.to_vec()).collect();
        Ok(Self {
            sub_protocol,
            extensions,
            cookies,
            deflate,
        })
    }

    /// Upgrade's stream over `connection`, whose first bytes, if it was read past the head, are `read`.
    pub(super) fn upgrade(
        self,
        connection: Box<dyn Adapter>,
        read: Vec<u8>,
        set_channel: Box<dyn FnOnce(Weak<WebSocketChannel>)>,
    ) -> Upgraded {
        let mut stream: Box<dyn WebSocketStream> =
            Box::new(WebSocketBasicStream::new(connection, read));
        if let Some(params) = &self.deflate {
            stream = Box::new(WebSocketDeflateStream::new(stream, params));
        }
        Upgraded {
            stream,
            sub_protocol: self.sub_protocol,
            extensions: self.extensions,
            cookies: self.cookies,
            set_channel,
        }
    }
}

/// MultipleHeaderValuesMessage.
pub(super) fn multiple_header_values_message(header_name: &str) -> String {
    format!("'{header_name}' header must not appear more than once in a response")
}

fn validate_sub_protocol(
    headers: &HttpResponseHeaders,
    requested_sub_protocols: &[Vec<u8>],
) -> Result<Vec<u8>, String> {
    let mut iter = 0;
    let mut value: Option<Vec<u8>> = None;
    while let Some(now) = headers.enumerate_header(&mut iter, SEC_WEBSOCKET_PROTOCOL) {
        if value.is_some() {
            return Err(multiple_header_values_message("Sec-WebSocket-Protocol"));
        }
        let text = String::from_utf8_lossy(now);
        if requested_sub_protocols.is_empty() {
            return Err(format!(
                "Response must not include 'Sec-WebSocket-Protocol' header if not present in request: {text}"
            ));
        }
        if !requested_sub_protocols.iter().any(|asked| asked == now) {
            return Err(format!(
                "'Sec-WebSocket-Protocol' header value '{text}' in response does not match any of sent values"
            ));
        }
        value = Some(now.to_vec());
    }
    if value.is_none() && !requested_sub_protocols.is_empty() {
        return Err(
            "Sent non-empty 'Sec-WebSocket-Protocol' header but no response was received"
                .to_owned(),
        );
    }
    Ok(value.unwrap_or_default())
}

fn validate_extensions(
    headers: &HttpResponseHeaders,
) -> Result<(Vec<u8>, Option<WebSocketDeflateParameters>), String> {
    let mut iter = 0;
    let mut header_values: Vec<Vec<u8>> = Vec::new();
    let mut deflate = None;
    while let Some(value) = headers.enumerate_header(&mut iter, SEC_WEBSOCKET_EXTENSIONS) {
        let extensions = parse_websocket_extensions(value);
        if extensions.is_empty() {
            return Err(format!(
                "'Sec-WebSocket-Extensions' header value is rejected by the parser: {}",
                String::from_utf8_lossy(value)
            ));
        }
        for extension in extensions {
            if extension.name != b"permessage-deflate" {
                return Err(format!(
                    "Found an unsupported extension '{}' in 'Sec-WebSocket-Extensions' header",
                    String::from_utf8_lossy(&extension.name)
                ));
            }
            if deflate.is_some() {
                return Err("Received duplicate permessage-deflate response".to_owned());
            }
            deflate = Some(
                WebSocketDeflateParameters::from_response(&extension)
                    .map_err(|why| format!("Error in permessage-deflate: {why}"))?,
            );
            header_values.push(value.to_vec());
        }
    }
    Ok((header_values.join(&b", "[..]), deflate))
}
