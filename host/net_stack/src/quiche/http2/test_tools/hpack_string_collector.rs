//! quiche/http2/test_tools/hpack_string_collector.cc at 0b2bc13f: an HpackStringDecoderListener that collects
//! one string and checks the order of the calls, for comparing a decoding with what was expected.

use std::fmt;

use crate::quiche::http2::hpack::decoder::hpack_string_decoder_listener::HpackStringDecoderListener;
use crate::quiche::http2::test_tools::verify_macros::{
    AssertionResult, http2_verify_eq, http2_verify_true,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CollectorState {
    #[default]
    Genesis,
    Started,
    Ended,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HpackStringCollector {
    pub s: Vec<u8>,
    pub len: usize,
    pub huffman_encoded: bool,
    pub state: CollectorState,
}

impl HpackStringCollector {
    /// A collector that has collected all of `s`.
    pub fn new(s: &[u8], huffman: bool) -> Self {
        Self {
            s: s.to_vec(),
            len: s.len(),
            huffman_encoded: huffman,
            state: CollectorState::Ended,
        }
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn is_clear(&self) -> bool {
        self.s.is_empty()
            && self.len == 0
            && !self.huffman_encoded
            && self.state == CollectorState::Genesis
    }

    pub fn is_in_progress(&self) -> bool {
        self.state == CollectorState::Started
    }

    pub fn has_ended(&self) -> bool {
        self.state == CollectorState::Ended
    }

    /// Whether the whole string collected is `s`, Huffman encoded as `is_huffman_encoded` says.
    pub fn collected(&self, s: &[u8], is_huffman_encoded: bool) -> AssertionResult {
        http2_verify_true!(self.has_ended());
        http2_verify_eq!(s.len(), self.len);
        http2_verify_eq!(is_huffman_encoded, self.huffman_encoded);
        http2_verify_eq!(s, &self.s[..]);
        Ok(())
    }
}

impl HpackStringDecoderListener for HpackStringCollector {
    fn on_string_start(&mut self, huffman: bool, length: usize) {
        assert!(self.is_clear(), "{self}");
        self.state = CollectorState::Started;
        self.huffman_encoded = huffman;
        self.len = length;
    }

    fn on_string_data(&mut self, data: &[u8]) {
        assert!(self.is_in_progress(), "{self}");
        assert!(data.len() <= self.len, "{self}");
        self.s.extend_from_slice(data);
        assert!(self.s.len() <= self.len, "{self}");
    }

    fn on_string_end(&mut self) {
        assert!(self.is_in_progress(), "{self}");
        assert_eq!(self.s.len(), self.len, "{self}");
        self.state = CollectorState::Ended;
    }
}

impl fmt::Display for HpackStringCollector {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let state = match self.state {
            CollectorState::Genesis => "kGenesis",
            CollectorState::Started => "kStarted",
            CollectorState::Ended => "kEnded",
        };
        write!(f, "HpackStringCollector(state={state}")?;
        if self.state == CollectorState::Genesis {
            return f.write_str(")");
        }
        if self.huffman_encoded {
            f.write_str(", Huffman Encoded")?;
        }
        write!(f, ", Length={}", self.len)?;
        if !self.s.is_empty() && self.len != self.s.len() {
            write!(f, " ({})", self.s.len())?;
        }
        let escaped: String = self
            .s
            .iter()
            .flat_map(|&b| std::ascii::escape_default(b))
            .map(char::from)
            .collect();
        write!(f, ", String=\"{escaped}\")")
    }
}
