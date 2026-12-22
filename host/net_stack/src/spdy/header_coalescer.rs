//! Chromium net/spdy/header_coalescer.cc at 159.0.8154.112: the SpdyHeadersHandlerInterface that collects a
//! received field block into an HttpHeaderBlock and refuses the block at its first malformed field (RFC 9113
//! §8.1.1 Malformed Messages): an empty name, a pseudo-header after a regular field (§8.3 HTTP Control Data), a
//! name that is not a token or has an uppercase letter (§8.2.1 Field Validity), a field section past the
//! SETTINGS_MAX_HEADER_LIST_SIZE this end advertised (§6.5.2 Defined Settings), or a value with a byte that
//! field-content excludes (RFC 9110 §5.5 Field Values).
//!
//! A value may begin or end with SP or HTAB, which RFC 9113 §8.2.1 Field Validity forbids, as Chromium 155's
//! coalescer accepts it (header_coalescer_test.cc's HeaderValueValid).

use crate::http::http_util::is_valid_header_name;
use crate::quiche::common::http::http_header_block::HttpHeaderBlock;
use crate::quiche::http2::core::spdy_headers_handler_interface::SpdyHeadersHandlerInterface;

/// Each field's overhead in the field section's size (RFC 9113 §6.5.2 Defined Settings).
const FIELD_LINE_OVERHEAD: usize = 32;

/// A field the coalescer refused, and why, as Chromium's NetLog records it (HTTP2_SESSION_RECV_INVALID_HEADER).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InvalidHeader {
    pub name: Vec<u8>,
    pub value: Vec<u8>,
    pub error: String,
}

pub struct HeaderCoalescer {
    headers: HttpHeaderBlock,
    /// False once release_headers has taken the block.
    headers_valid: bool,
    /// The field section's size so far, each field's name and value plus FIELD_LINE_OVERHEAD.
    header_list_size: usize,
    /// The first field refused, which stands in for Chromium's NetLog entry; no field is added after it.
    invalid_header: Option<InvalidHeader>,
    regular_header_seen: bool,
    max_header_list_size: u32,
}

impl HeaderCoalescer {
    /// `max_header_list_size` is the SETTINGS_MAX_HEADER_LIST_SIZE this end advertised.
    pub fn new(max_header_list_size: u32) -> Self {
        Self {
            headers: HttpHeaderBlock::new(),
            headers_valid: true,
            header_list_size: 0,
            invalid_header: None,
            regular_header_seen: false,
            max_header_list_size,
        }
    }

    /// The block's fields, taken once.
    pub fn release_headers(&mut self) -> HttpHeaderBlock {
        debug_assert!(self.headers_valid, "the headers are released once");
        self.headers_valid = false;
        std::mem::take(&mut self.headers)
    }

    /// Whether a field was refused, which makes the block's message malformed.
    pub fn error_seen(&self) -> bool {
        self.invalid_header.is_some()
    }

    pub fn invalid_header(&self) -> Option<&InvalidHeader> {
        self.invalid_header.as_ref()
    }

    /// Adds the field, or returns why it is refused.
    fn add_header(&mut self, key: &[u8], value: &[u8]) -> Result<(), String> {
        let Some((&first, rest)) = key.split_first() else {
            return Err("Header name must not be empty.".into());
        };

        let key_name = if first == b':' {
            if self.regular_header_seen {
                return Err("Pseudo header must not follow regular headers.".into());
            }
            rest
        } else {
            self.regular_header_seen = true;
            key
        };

        if !is_valid_header_name(key_name) {
            return Err("Invalid character in header name.".into());
        }

        if key_name.iter().any(u8::is_ascii_uppercase) {
            return Err("Upper case characters in header name.".into());
        }

        self.header_list_size += key.len() + value.len() + FIELD_LINE_OVERHEAD;
        if self.header_list_size > self.max_header_list_size as usize {
            return Err("Header list too large.".into());
        }

        // field-content's bytes: HTAB, SP, VCHAR (0x21-0x7E) and obs-text (0x80-0xFF).
        if let Some(&c) = value
            .iter()
            .find(|&&c| c < b'\t' || (b'\t' < c && c < 0x20) || c == 0x7f)
        {
            return Err(format!("Invalid character 0x{c:02X} in header value."));
        }

        self.headers.append_value_or_add_header(key, value);
        Ok(())
    }
}

impl SpdyHeadersHandlerInterface for HeaderCoalescer {
    fn on_header_block_start(&mut self) {}

    fn on_header(&mut self, key: &[u8], value: &[u8]) {
        if self.invalid_header.is_some() {
            return;
        }
        if let Err(error) = self.add_header(key, value) {
            self.invalid_header = Some(InvalidHeader {
                name: key.to_vec(),
                value: value.to_vec(),
                error,
            });
        }
    }

    fn on_header_block_end(
        &mut self,
        _uncompressed_header_bytes: usize,
        _compressed_header_bytes: usize,
    ) {
    }
}
