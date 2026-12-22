//! Chromium net/http/http_chunked_decoder.cc at 159.0.8154.112: removes the chunk framing of a body read with
//! `Transfer-Encoding: chunked` (RFC 9112 §7.1), in place, across reads that split it anywhere.
//!
//! A chunk-size is parsed more leniently than the RFC's 1*HEXDIG: trailing spaces are allowed, because sites pad
//! it ("819b   "), and nothing else is. Chunk extensions are ignored, and so is the trailer section.

use crate::base::net_errors::{ERR_INVALID_CHUNKED_ENCODING, NetError};
use crate::base::string_number_conversions::hex_string_to_int64;

/// kMaxLineBufLen: the longest chunk-size line, extensions included, kept between calls. It is long so as not
/// to constrain extensions.
pub const K_MAX_LINE_BUF_LEN: usize = 16384;

#[derive(Default)]
pub struct HttpChunkedDecoder {
    /// Bytes of the current chunk's data not yet seen; a u64, as it can exceed usize.
    chunk_remaining: u64,
    /// A partial chunk-size line.
    line_buf: Vec<u8>,
    /// Waiting for the CRLF after a chunk's data.
    chunk_terminator_remaining: bool,
    /// The last-chunk (size 0) was seen.
    reached_last_chunk: bool,
    /// The final CRLF was seen.
    reached_eof: bool,
    bytes_after_eof: usize,
}

impl HttpChunkedDecoder {
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether a FilterBuf met the final CRLF.
    pub fn reached_eof(&self) -> bool {
        self.reached_eof
    }

    /// The bytes after the final CRLF.
    pub fn bytes_after_eof(&self) -> usize {
        self.bytes_after_eof
    }

    /// FilterBuf: removes the chunk framing from `buf` in place and answers how many bytes of data it now
    /// starts with, or ERR_INVALID_CHUNKED_ENCODING.
    pub fn filter_buf(&mut self, buf: &mut [u8]) -> NetError {
        let mut result = 0usize;
        // The data so far is buf[..result]; what remains to filter is buf[start..end].
        let mut start = 0usize;
        let mut end = buf.len();
        while start < end {
            if self.chunk_remaining > 0 {
                let num = usize::try_from(self.chunk_remaining)
                    .unwrap_or(usize::MAX)
                    .min(end - start);
                self.chunk_remaining -= num as u64;
                result += num;
                start += num;
                // A chunk's data is followed by a CRLF.
                if self.chunk_remaining == 0 {
                    self.chunk_terminator_remaining = true;
                }
                continue;
            } else if self.reached_eof {
                self.bytes_after_eof += end - start;
                break;
            }
            let bytes_consumed = match self.scan_for_chunk_remaining(&buf[start..end]) {
                Ok(n) => n,
                Err(e) => return e,
            };
            // The rest moves over the line just consumed, so the data stays contiguous.
            buf.copy_within(start + bytes_consumed..end, start);
            end -= bytes_consumed;
        }
        NetError::try_from(result).expect("a buffer's data fits a net result")
    }

    /// ScanForChunkRemaining: consumes the next line of framing from `buf`, which is not empty, and answers how
    /// many bytes it consumed. A line without its LF is kept until the next call.
    fn scan_for_chunk_remaining(&mut self, buf: &[u8]) -> Result<usize, NetError> {
        debug_assert!(!buf.is_empty(), "a scan has bytes to scan");
        let Some(index_of_lf) = buf.iter().position(|&c| c == b'\n') else {
            // Save the partial line, without a trailing CR, and wait for more data.
            let partial = buf.strip_suffix(b"\r").unwrap_or(buf);
            if self.line_buf.len() + partial.len() > K_MAX_LINE_BUF_LEN {
                return Err(ERR_INVALID_CHUNKED_ENCODING);
            }
            self.line_buf.extend_from_slice(partial);
            return Ok(buf.len());
        };
        let mut line = &buf[..index_of_lf];
        // A CR before the LF is part of the line terminator.
        if let Some(stripped) = line.strip_suffix(b"\r") {
            line = stripped;
        }
        let bytes_consumed = index_of_lf + 1;
        let joined;
        if !self.line_buf.is_empty() {
            if self.line_buf.len() + line.len() > K_MAX_LINE_BUF_LEN {
                return Err(ERR_INVALID_CHUNKED_ENCODING);
            }
            self.line_buf.extend_from_slice(line);
            joined = std::mem::take(&mut self.line_buf);
            line = &joined;
        }
        if self.reached_last_chunk {
            // A trailer line is ignored; the empty line ends the body.
            if line.is_empty() {
                self.reached_eof = true;
            }
        } else if self.chunk_terminator_remaining {
            if !line.is_empty() {
                return Err(ERR_INVALID_CHUNKED_ENCODING);
            }
            self.chunk_terminator_remaining = false;
        } else if !line.is_empty() {
            // Chunk extensions are ignored.
            let size = line
                .iter()
                .position(|&c| c == b';')
                .map_or(line, |semicolon| &line[..semicolon]);
            self.chunk_remaining =
                Self::parse_chunk_size(size).ok_or(ERR_INVALID_CHUNKED_ENCODING)?;
            if self.chunk_remaining == 0 {
                self.reached_last_chunk = true;
            }
        } else {
            // A missing chunk-size.
            return Err(ERR_INVALID_CHUNKED_ENCODING);
        }
        self.line_buf.clear();
        Ok(bytes_consumed)
    }

    /// ParseChunkSize: hex digits followed by any spaces (^\X+[ ]*$), up to the largest int64. Stricter than
    /// HexStringToInt64: no sign and no "0x".
    fn parse_chunk_size(buf: &[u8]) -> Option<u64> {
        let mut digits = buf;
        while let Some(stripped) = digits.strip_suffix(b" ") {
            digits = stripped;
        }
        if !digits.iter().all(u8::is_ascii_hexdigit) {
            return None;
        }
        let digits = std::str::from_utf8(digits).expect("hex digits are ASCII");
        match hex_string_to_int64(digits) {
            (parsed, true) if parsed >= 0 => Some(parsed as u64),
            _ => None,
        }
    }
}

/// net/http/http_chunked_decoder_unittest.cc at 159.0.8154.112, case for case.
#[cfg(test)]
mod tests {
    use super::*;

    fn run_test(
        inputs: &[&[u8]],
        expected_output: &[u8],
        expected_eof: bool,
        bytes_after_eof: usize,
    ) {
        let mut decoder = HttpChunkedDecoder::new();
        assert!(!decoder.reached_eof());
        let mut result = Vec::new();
        for input in inputs {
            let mut copy = input.to_vec();
            let n = decoder.filter_buf(&mut copy);
            assert!(n >= 0, "{n}");
            result.extend_from_slice(&copy[..n as usize]);
        }
        assert_eq!(result, expected_output);
        assert_eq!(decoder.reached_eof(), expected_eof);
        assert_eq!(decoder.bytes_after_eof(), bytes_after_eof);
    }

    /// Feeds `inputs` until one fails, which must be the `fail_index`th.
    fn run_test_until_failure(inputs: &[&[u8]], fail_index: usize) {
        let mut decoder = HttpChunkedDecoder::new();
        assert!(!decoder.reached_eof());
        for (i, input) in inputs.iter().enumerate() {
            let mut copy = input.to_vec();
            let n = decoder.filter_buf(&mut copy);
            if n < 0 {
                assert_eq!(n, ERR_INVALID_CHUNKED_ENCODING);
                assert_eq!(i, fail_index);
                return;
            }
        }
        panic!("no input failed; the {fail_index}th should have");
    }

    #[test]
    fn basic() {
        run_test(&[b"B\r\nhello hello\r\n0\r\n\r\n"], b"hello hello", true, 0);
    }

    #[test]
    fn one_chunk() {
        run_test(&[b"5\r\nhello\r\n"], b"hello", false, 0);
    }

    #[test]
    fn typical() {
        let inputs: &[&[u8]] = &[
            b"5\r\nhello\r\n",
            b"1\r\n \r\n",
            b"5\r\nworld\r\n",
            b"0\r\n\r\n",
        ];
        run_test(inputs, b"hello world", true, 0);
    }

    #[test]
    fn incremental() {
        let inputs: &[&[u8]] = &[
            b"5", b"\r", b"\n", b"hello", b"\r", b"\n", b"0", b"\r", b"\n", b"\r", b"\n",
        ];
        run_test(inputs, b"hello", true, 0);
    }

    /// As incremental, with the carriage returns grouped with the input before them.
    #[test]
    fn incremental2() {
        let inputs: &[&[u8]] = &[b"5\r", b"\n", b"hello\r", b"\n", b"0\r", b"\n\r", b"\n"];
        run_test(inputs, b"hello", true, 0);
    }

    #[test]
    fn lf_instead_of_crlf() {
        let inputs: &[&[u8]] = &[b"5\nhello\n", b"1\n \n", b"5\nworld\n", b"0\n\n"];
        run_test(inputs, b"hello world", true, 0);
    }

    #[test]
    fn extensions() {
        let inputs: &[&[u8]] = &[b"5;x=0\r\nhello\r\n", b"0;y=\"2 \"\r\n\r\n"];
        run_test(inputs, b"hello", true, 0);
    }

    #[test]
    fn trailers() {
        let inputs: &[&[u8]] = &[
            b"5\r\nhello\r\n",
            b"0\r\n",
            b"Foo: 1\r\n",
            b"Bar: 2\r\n",
            b"\r\n",
        ];
        run_test(inputs, b"hello", true, 0);
    }

    #[test]
    fn trailers_unfinished() {
        let inputs: &[&[u8]] = &[b"5\r\nhello\r\n", b"0\r\n", b"Foo: 1\r\n"];
        run_test(inputs, b"hello", false, 0);
    }

    /// A chunk-size larger than can be handled fails, before the body's end is missed.
    #[test]
    fn invalid_chunk_size_too_big() {
        run_test_until_failure(&[b"48469410265455838241\r\nhello\r\n", b"0\r\n\r\n"], 0);
    }

    #[test]
    fn invalid_chunk_size_0x() {
        run_test_until_failure(&[b"0x5\r\nhello\r\n", b"0\r\n\r\n"], 0);
    }

    /// Contrary to RFC 7230.
    #[test]
    fn chunk_size_trailing_space() {
        run_test(&[b"5      \r\nhello\r\n", b"0\r\n\r\n"], b"hello", true, 0);
    }

    #[test]
    fn invalid_chunk_size_trailing_tab() {
        run_test_until_failure(&[b"5\t\r\nhello\r\n", b"0\r\n\r\n"], 0);
    }

    #[test]
    fn invalid_chunk_size_trailing_form_feed() {
        run_test_until_failure(&[b"5\x0c\r\nhello\r\n", b"0\r\n\r\n"], 0);
    }

    #[test]
    fn invalid_chunk_size_trailing_vertical_tab() {
        run_test_until_failure(&[b"5\x0b\r\nhello\r\n", b"0\r\n\r\n"], 0);
    }

    #[test]
    fn invalid_chunk_size_trailing_non_hex_digit() {
        run_test_until_failure(&[b"5H\r\nhello\r\n", b"0\r\n\r\n"], 0);
    }

    #[test]
    fn invalid_chunk_size_leading_space() {
        run_test_until_failure(&[b" 5\r\nhello\r\n", b"0\r\n\r\n"], 0);
    }

    #[test]
    fn invalid_leading_separator() {
        run_test_until_failure(&[b"\r\n5\r\nhello\r\n", b"0\r\n\r\n"], 0);
    }

    #[test]
    fn invalid_chunk_size_no_separator() {
        run_test_until_failure(&[b"5\r\nhello", b"1\r\n \r\n", b"0\r\n\r\n"], 1);
    }

    #[test]
    fn invalid_chunk_size_negative() {
        run_test_until_failure(&[b"8\r\n12345678\r\n-5\r\nhello\r\n", b"0\r\n\r\n"], 0);
    }

    #[test]
    fn invalid_chunk_size_plus() {
        run_test_until_failure(&[b"+5\r\nhello\r\n", b"0\r\n\r\n"], 0);
    }

    #[test]
    fn invalid_consecutive_crlfs() {
        run_test_until_failure(&[b"5\r\nhello\r\n", b"\r\n\r\n\r\n\r\n", b"0\r\n\r\n"], 1);
    }

    /// Chunks whose length overflows a signed and an unsigned 32-bit int pass through without the data moving.
    #[test]
    fn really_big_chunks() {
        // Bytes per call; the square root of the chunk lengths keeps the run short.
        const K_WRITTEN_BYTES_PER_ITERATION: usize = 0x10000;
        for chunk_length in [0xc000_0000_u64, 0x1_0000_0000] {
            let mut decoder = HttpChunkedDecoder::new();
            assert!(!decoder.reached_eof());
            let mut header = format!("{chunk_length:x}\r\n").into_bytes();
            assert_eq!(decoder.filter_buf(&mut header), OK_RESULT);
            assert!(!decoder.reached_eof());
            let mut data: Vec<u8> = (0..K_WRITTEN_BYTES_PER_ITERATION)
                .map(|i| i as u8)
                .collect();
            let mut total_written = 0u64;
            while total_written < chunk_length {
                assert_eq!(
                    decoder.filter_buf(&mut data) as usize,
                    K_WRITTEN_BYTES_PER_ITERATION
                );
                assert!(!decoder.reached_eof());
                total_written += K_WRITTEN_BYTES_PER_ITERATION as u64;
            }
            let mut final_chunk = b"\r\n0\r\n\r\n".to_vec();
            assert_eq!(decoder.filter_buf(&mut final_chunk), OK_RESULT);
            assert!(decoder.reached_eof());
            // The data held no framing, so it was never moved.
            assert!(data.iter().enumerate().all(|(i, &b)| b == i as u8));
        }
    }

    const OK_RESULT: NetError = 0;

    /// The smallest number a signed int64 cannot hold.
    #[test]
    fn excessive_chunk_len() {
        run_test_until_failure(&[b"8000000000000000\r\nhello\r\n"], 0);
    }

    /// The smallest number an unsigned int64 cannot hold.
    #[test]
    fn excessive_chunk_len2() {
        run_test_until_failure(&[b"10000000000000000\r\nhello\r\n"], 0);
    }

    #[test]
    fn basic_extra_data() {
        run_test(&[b"5\r\nhello\r\n0\r\n\r\nextra bytes"], b"hello", true, 11);
    }

    #[test]
    fn incremental_extra_data() {
        let inputs: &[&[u8]] = &[
            b"5",
            b"\r",
            b"\n",
            b"hello",
            b"\r",
            b"\n",
            b"0",
            b"\r",
            b"\n",
            b"\r",
            b"\nextra bytes",
        ];
        run_test(inputs, b"hello", true, 11);
    }

    #[test]
    fn multiple_extra_data_blocks() {
        run_test(
            &[b"5\r\nhello\r\n0\r\n\r\nextra", b" bytes"],
            b"hello",
            true,
            11,
        );
    }

    /// A chunk-size line that is too long.
    #[test]
    fn long_chunk_length_line() {
        let big_chunk = vec![b'0'; K_MAX_LINE_BUF_LEN];
        run_test_until_failure(&[&big_chunk, b"5"], 1);
    }

    /// A chunk-size line whose extension is too long.
    #[test]
    fn long_length_length_line() {
        let big_chunk = vec![b'0'; K_MAX_LINE_BUF_LEN];
        run_test_until_failure(&[b"5;", &big_chunk], 1);
    }

    /// A line too long for the limit across two reads.
    #[test]
    fn long_chunk_length_line_bypass() {
        let part1 = vec![b'A'; K_MAX_LINE_BUF_LEN - 1];
        run_test_until_failure(&[&part1, b"BC\n"], 1);
    }
}
