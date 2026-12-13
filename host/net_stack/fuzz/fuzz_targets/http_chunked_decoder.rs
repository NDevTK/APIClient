//! Chromium net/http/http_chunked_decoder.cc over a server's chunked body: the first byte picks the size of the
//! reads the body arrives in (1 to 256 bytes), and the rest is the body.
//!
//! Nothing panics; a read answers at most its own length; and a body that fits one chunk-size line's limit fails
//! read whole exactly when it fails in pieces, and otherwise decodes to the same data, end and trailing byte
//! count. A failing read answers only its error, so the data before a failure depends on the reads. A read never ends just after
//! a CR: a partial line keeps no trailing CR, so "5\r" then "\r\n" is the line "5" where whole it is "5\r\r".

#![no_main]

use apiclient_net_stack::http::http_chunked_decoder::{HttpChunkedDecoder, K_MAX_LINE_BUF_LEN};

use libfuzzer_sys::fuzz_target;

/// The data decoded, the first error, whether the body ended and the bytes after its end.
fn decode(body: &[u8], read_size: usize) -> (Vec<u8>, Option<i32>, bool, usize) {
    let mut decoder = HttpChunkedDecoder::new();
    let mut data = Vec::new();
    let mut reads = Vec::new();
    let mut start = 0;
    while start < body.len() {
        let mut end = (start + read_size).min(body.len());
        while end < body.len() && body[end - 1] == b'\r' {
            end += 1;
        }
        reads.push(&body[start..end]);
        start = end;
    }
    for read in reads {
        let mut buf = read.to_vec();
        let n = decoder.filter_buf(&mut buf);
        if n < 0 {
            return (
                data,
                Some(n),
                decoder.reached_eof(),
                decoder.bytes_after_eof(),
            );
        }
        assert!(
            n as usize <= read.len(),
            "a read decodes to no more than itself"
        );
        data.extend_from_slice(&buf[..n as usize]);
    }
    (data, None, decoder.reached_eof(), decoder.bytes_after_eof())
}

fuzz_target!(|input: &[u8]| {
    let Some((&size, body)) = input.split_first() else {
        return;
    };
    let pieces = decode(body, usize::from(size) + 1);
    // The line limit applies only to a line kept across reads, so a longer body may fail in pieces alone.
    if body.len() < K_MAX_LINE_BUF_LEN && !body.is_empty() {
        let whole = decode(body, body.len());
        assert_eq!(whole.1, pieces.1);
        if whole.1.is_none() {
            assert_eq!(whole, pieces);
        }
    }
});
