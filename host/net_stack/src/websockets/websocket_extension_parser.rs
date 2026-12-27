//! Chromium net/websockets/websocket_extension_parser.cc: a Sec-WebSocket-Extensions field's value (RFC 6455 §9.1
//! Negotiating Extensions).

use super::websocket_extension::{Parameter, WebSocketExtension};
use crate::http::http_util::is_token_char;

/// ParseWebSocketExtensions: none where `data` is not a list of extensions.
pub fn parse_websocket_extensions(data: &[u8]) -> Vec<WebSocketExtension> {
    let mut parser = Parser { remaining: data };
    let mut extensions = Vec::new();
    loop {
        let Some(extension) = parser.consume_extension() else {
            return Vec::new();
        };
        extensions.push(extension);
        if !parser.consume_if_match(b',') {
            break;
        }
    }
    parser.consume_spaces();
    if parser.remaining.is_empty() {
        extensions
    } else {
        Vec::new()
    }
}

struct Parser<'a> {
    remaining: &'a [u8],
}

impl<'a> Parser<'a> {
    fn consume_spaces(&mut self) {
        while let [b' ' | b'\t', rest @ ..] = self.remaining {
            self.remaining = rest;
        }
    }

    fn consume_if_match(&mut self, c: u8) -> bool {
        self.consume_spaces();
        match self.remaining {
            [first, rest @ ..] if *first == c => {
                self.remaining = rest;
                true
            }
            _ => false,
        }
    }

    fn consume_extension(&mut self) -> Option<WebSocketExtension> {
        let name = self.consume_token()?.to_vec();
        let mut parameters = Vec::new();
        while self.consume_if_match(b';') {
            let name = self.consume_token()?.to_vec();
            let value = if !self.consume_if_match(b'=') {
                None
            } else if self.consume_if_match(b'"') {
                Some(self.consume_quoted_token()?)
            } else {
                Some(self.consume_token()?.to_vec())
            };
            parameters.push(Parameter { name, value });
        }
        Some(WebSocketExtension { name, parameters })
    }

    fn consume_token(&mut self) -> Option<&'a [u8]> {
        self.consume_spaces();
        let count = self
            .remaining
            .iter()
            .take_while(|c| is_token_char(**c))
            .count();
        let (token, rest) = self.remaining.split_at(count);
        self.remaining = rest;
        (count != 0).then_some(token)
    }

    /// ConsumeQuotedToken, past its first quote.
    fn consume_quoted_token(&mut self) -> Option<Vec<u8>> {
        let mut token = Vec::new();
        loop {
            let c = match self.remaining {
                [b'"', rest @ ..] => {
                    self.remaining = rest;
                    return (!token.is_empty()).then_some(token);
                }
                [b'\\', c, rest @ ..] | [c, rest @ ..] => {
                    self.remaining = rest;
                    *c
                }
                [] => return None,
            };
            if !is_token_char(c) {
                return None;
            }
            token.push(c);
        }
    }
}
