//! quiche/http2/hpack/decoder/hpack_decoder_string_buffer.cc at 0b2bc13f: collects one HPACK string, a name or
//! a value, decoding its Huffman encoding as it arrives.
//!
//! A plain string that arrives whole stays where it is in the input: quiche keeps a view of the caller's bytes
//! (the UNBUFFERED backing), and every read of it happens within the decode call that holds those bytes, since
//! HpackDecoder buffers any string still pending when a fragment ends. Here the view is the string's range in
//! that input, which `on_data` records and each read is handed again. A string that spans buffers, or is
//! Huffman encoded, is copied into the buffer (the BUFFERED backing).

use std::fmt::Write;
use std::ops::Range;

use crate::quiche::http2::hpack::huffman::hpack_huffman_decoder::HpackHuffmanDecoder;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Reset,
    Collecting,
    Complete,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backing {
    Reset,
    Unbuffered,
    Buffered,
}

pub struct HpackDecoderStringBuffer {
    buffer: Vec<u8>,
    /// An unbuffered string's range in the input that holds it, and that input's address.
    value: Range<usize>,
    input_base: usize,
    decoder: HpackHuffmanDecoder,
    remaining_len: usize,
    is_huffman_encoded: bool,
    state: State,
    backing: Backing,
}

impl Default for HpackDecoderStringBuffer {
    fn default() -> Self {
        Self {
            buffer: Vec::new(),
            value: 0..0,
            input_base: 0,
            decoder: HpackHuffmanDecoder::default(),
            remaining_len: 0,
            is_huffman_encoded: false,
            state: State::Reset,
            backing: Backing::Reset,
        }
    }
}

/// The range `data` occupies in `input`, of which it must be a part.
fn range_in(data: &[u8], input: &[u8]) -> Range<usize> {
    let start = (data.as_ptr() as usize).wrapping_sub(input.as_ptr() as usize);
    assert!(
        start <= input.len() && data.len() <= input.len() - start,
        "the string's bytes lie outside the input handed with them"
    );
    start..start + data.len()
}

impl HpackDecoderStringBuffer {
    pub fn reset(&mut self) {
        self.state = State::Reset;
    }

    /// Starts collecting a string of `len` encoded bytes.
    pub fn on_start(&mut self, huffman_encoded: bool, len: usize) {
        debug_assert_eq!(self.state, State::Reset);
        self.remaining_len = len;
        self.is_huffman_encoded = huffman_encoded;
        self.state = State::Collecting;
        if huffman_encoded {
            // Decoded into the buffer as it arrives. The shortest code is 5 bits, so the plain text is at most 8/5
            // of the encoded length.
            self.decoder.reset();
            self.buffer.clear();
            self.backing = Backing::Buffered;
            self.buffer.reserve(len * 8 / 5);
        } else {
            // Whether the string needs the buffer is known at its first data.
            self.backing = Backing::Reset;
            self.value = 0..0;
        }
    }

    /// Collects `data`, a part of `input`; false for a Huffman encoding error.
    pub fn on_data(&mut self, data: &[u8], input: &[u8]) -> bool {
        debug_assert_eq!(self.state, State::Collecting);
        debug_assert!(
            data.len() <= self.remaining_len,
            "{} > {}",
            data.len(),
            self.remaining_len
        );
        self.remaining_len -= data.len();
        if self.is_huffman_encoded {
            debug_assert_eq!(self.backing, Backing::Buffered);
            return self.decoder.decode(data, &mut self.buffer);
        }
        if self.backing == Backing::Reset {
            // The first data: a whole string stays in the input, a part is buffered.
            if self.remaining_len == 0 {
                self.value = range_in(data, input);
                self.input_base = input.as_ptr() as usize;
                self.backing = Backing::Unbuffered;
                return true;
            }
            self.backing = Backing::Buffered;
            self.buffer.clear();
            self.buffer.reserve(self.remaining_len + data.len());
            self.buffer.extend_from_slice(data);
            return true;
        }
        // Later data of a string that spans buffers.
        debug_assert_eq!(self.backing, Backing::Buffered);
        self.buffer.extend_from_slice(data);
        true
    }

    /// Ends the string; false when its Huffman encoding does not end properly (RFC 7541 §5.2).
    pub fn on_end(&mut self) -> bool {
        debug_assert_eq!(self.state, State::Collecting);
        debug_assert_eq!(0, self.remaining_len);
        if self.is_huffman_encoded {
            debug_assert_eq!(self.backing, Backing::Buffered);
            if !self.decoder.input_properly_terminated() {
                return false;
            }
        }
        self.state = State::Complete;
        true
    }

    /// Copies an unbuffered string out of `input`, the input that holds it, before that input goes away.
    pub fn buffer_string_if_unbuffered(&mut self, input: &[u8]) {
        if self.state != State::Reset && self.backing == Backing::Unbuffered {
            self.buffer.clear();
            let s = self.unbuffered(input);
            self.buffer.extend_from_slice(s);
            self.backing = Backing::Buffered;
        }
    }

    pub fn is_buffered(&self) -> bool {
        self.state != State::Reset && self.backing == Backing::Buffered
    }

    pub fn buffered_length(&self) -> usize {
        if self.is_buffered() {
            self.buffer.len()
        } else {
            0
        }
    }

    /// The complete string; `input` is the input of the decode call that delivered it.
    pub fn str<'s>(&'s self, input: &'s [u8]) -> &'s [u8] {
        debug_assert_eq!(self.state, State::Complete);
        match self.backing {
            Backing::Buffered => &self.buffer,
            Backing::Unbuffered => self.unbuffered(input),
            // A plain empty string.
            Backing::Reset => b"",
        }
    }

    /// The string if it is complete, else empty.
    pub fn get_string_if_complete<'s>(&'s self, input: &'s [u8]) -> &'s [u8] {
        if self.state != State::Complete {
            return b"";
        }
        self.str(input)
    }

    /// Takes the complete, buffered string and resets.
    pub fn release_string(&mut self, input: &[u8]) -> Vec<u8> {
        debug_assert_eq!(self.state, State::Complete);
        debug_assert_eq!(self.backing, Backing::Buffered);
        if self.state != State::Complete {
            return Vec::new();
        }
        self.state = State::Reset;
        if self.backing == Backing::Buffered {
            std::mem::take(&mut self.buffer)
        } else {
            self.str_unchecked(input).to_vec()
        }
    }

    fn str_unchecked<'s>(&'s self, input: &'s [u8]) -> &'s [u8] {
        match self.backing {
            Backing::Buffered => &self.buffer,
            Backing::Unbuffered => self.unbuffered(input),
            Backing::Reset => b"",
        }
    }

    fn unbuffered<'s>(&self, input: &'s [u8]) -> &'s [u8] {
        debug_assert_eq!(
            self.input_base,
            input.as_ptr() as usize,
            "an unbuffered string is read against the input that holds it"
        );
        &input[self.value.clone()]
    }

    pub fn state_for_testing(&self) -> State {
        self.state
    }

    pub fn backing_for_testing(&self) -> Backing {
        self.backing
    }

    /// quiche's OutputDebugStringTo; `input` is as for `str`.
    pub fn debug_string(&self, input: &[u8]) -> String {
        let mut out = format!("{{state={}", state_name(self.state));
        if self.state != State::Reset {
            let _ = write!(
                out,
                ", backing={}, remaining_len={}, is_huffman_encoded={}",
                backing_name(self.backing),
                self.remaining_len,
                self.is_huffman_encoded
            );
            if self.backing == Backing::Buffered {
                let _ = write!(out, ", buffer: {}", String::from_utf8_lossy(&self.buffer));
            } else {
                let _ = write!(
                    out,
                    ", value: {}",
                    String::from_utf8_lossy(self.str_unchecked(input))
                );
            }
        }
        out.push('}');
        out
    }
}

fn state_name(v: State) -> &'static str {
    match v {
        State::Reset => "RESET",
        State::Collecting => "COLLECTING",
        State::Complete => "COMPLETE",
    }
}

fn backing_name(v: Backing) -> &'static str {
    match v {
        Backing::Reset => "RESET",
        Backing::Unbuffered => "UNBUFFERED",
        Backing::Buffered => "BUFFERED",
    }
}
