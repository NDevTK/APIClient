//! Chromium net/http/http_stream_parser.cc over a server's HTTP/1.x reply: a GET is sent, then every head is
//! read (1xx ones included) and the body is read to its end, over a scripted socket that answers reads from the
//! reply and then reports the peer's close.
//!
//! The first input byte picks the URL (http on its default port, https, http on 8080), the method (GET or HEAD)
//! and whether the connection is reused; the second sets the body buffer's length; the third seeds how the reply
//! is split. The reply is run twice: once with every byte available to the first read, and once split into
//! pieces, some answered ERR_IO_PENDING first and delivered on readiness. Nothing panics, and both runs answer
//! the same heads, body bytes, final result and received byte count, except after an error in the body: a read
//! whose framing fails delivers none of its data, so the bodies agree up to the shorter, and the bytes counted
//! are those read before the failure. Reuse and the bytes left after the body are not compared: bytes after a
//! Content-Length body that arrive in its last read are discarded and mark the connection unusable, while the
//! same bytes in a later read are never read. Nor is a chunked body holding a CR not followed by LF, or a reply
//! longer than kMaxLineBufLen: HttpChunkedDecoder drops a CR that ends a read's partial chunk-size line and
//! bounds only a line split across reads, so there Chrome's outcome depends on where reads end.

#![no_main]

use std::cell::RefCell;
use std::rc::Rc;

use apiclient_net_stack::base::io_buffer::{GrowableIoBuffer, IoBuffer};
use apiclient_net_stack::base::ip_address::IpAddress;
use apiclient_net_stack::base::ip_endpoint::IpEndPoint;
use apiclient_net_stack::base::net_errors::*;
use apiclient_net_stack::base::time::{Clock, Time, TimeTicks};
use apiclient_net_stack::http::http_request_headers::HttpRequestHeaders;
use apiclient_net_stack::http::http_response_info::HttpResponseInfo;
use apiclient_net_stack::http::http_stream_parser::HttpStreamParser;
use apiclient_net_stack::socket::stream_socket::StreamSocket;
use apiclient_net_stack::ssl::ssl_info::SslInfo;

use libfuzzer_sys::fuzz_target;

struct FixedClock;

impl Clock for FixedClock {
    fn now(&mut self) -> Time {
        Time::from_time_t(1234)
    }

    fn now_ticks(&mut self) -> TimeTicks {
        TimeTicks::from_microseconds(1234)
    }
}

enum Piece {
    Data(Vec<u8>),
    /// The next read answers ERR_IO_PENDING, and the socket is then ready.
    Pending,
}

/// A connected socket whose reads are the pieces in order, then the peer's close; writes complete at once.
struct ScriptedSocket {
    pieces: std::collections::VecDeque<Piece>,
}

impl StreamSocket for ScriptedSocket {
    fn read_if_ready(&mut self, buf: &mut [u8]) -> NetError {
        assert!(!buf.is_empty());
        match self.pieces.pop_front() {
            None => 0,
            Some(Piece::Pending) => ERR_IO_PENDING,
            Some(Piece::Data(mut bytes)) => {
                let n = bytes.len().min(buf.len());
                buf[..n].copy_from_slice(&bytes[..n]);
                if n < bytes.len() {
                    self.pieces.push_front(Piece::Data(bytes.split_off(n)));
                }
                n as NetError
            }
        }
    }

    fn write(&mut self, buf: &[u8]) -> NetError {
        buf.len() as NetError
    }

    fn disconnect(&mut self) {}

    fn is_connected(&self) -> bool {
        true
    }

    fn is_connected_and_idle(&self) -> bool {
        self.pieces.is_empty()
    }

    fn get_peer_address(&self) -> Result<IpEndPoint, NetError> {
        Ok(IpEndPoint::new(IpAddress::from_bytes(&[192, 0, 2, 1]), 80))
    }

    fn was_ever_used(&self) -> bool {
        false
    }

    fn get_ssl_info(&self) -> Option<SslInfo> {
        None
    }
}

/// What a run answers: each head's raw block, the body, the result that ended the run and whether a body
/// read answered it, and the bytes counted.
#[derive(Debug, PartialEq, Eq)]
struct Outcome {
    heads: Vec<Vec<u8>>,
    body: Vec<u8>,
    result: NetError,
    in_body: bool,
    /// The last head's body is chunked.
    chunked: bool,
    received_bytes: u64,
}

/// Waits out ERR_IO_PENDING as the owner would: the socket is ready at once.
fn complete(
    parser: &mut HttpStreamParser,
    socket: &mut ScriptedSocket,
    mut rv: NetError,
) -> NetError {
    while rv == ERR_IO_PENDING {
        rv = parser.on_read_ready(socket, OK);
    }
    rv
}

fn run(flags: u8, body_buf_len: usize, pieces: Vec<Piece>) -> Outcome {
    let spec = ["http://h/", "https://h/", "http://h:8080/", "http://h/"][usize::from(flags & 3)];
    let method: &[u8] = if flags & 4 != 0 { b"HEAD" } else { b"GET" };
    let mut parser = HttpStreamParser::new(
        flags & 8 != 0,
        url::Url::parse(spec, None).expect("an address"),
        method,
        None,
        GrowableIoBuffer::new(),
        Box::new(FixedClock),
    );
    let mut socket = ScriptedSocket {
        pieces: pieces.into(),
    };
    let mut request_line = method.to_vec();
    request_line.extend_from_slice(b" / HTTP/1.1\r\n");
    let response = Rc::new(RefCell::new(HttpResponseInfo::default()));
    assert_eq!(
        parser.send_request(
            &mut socket,
            &request_line,
            &HttpRequestHeaders::new(),
            response.clone()
        ),
        OK
    );
    let mut outcome = Outcome {
        heads: Vec::new(),
        body: Vec::new(),
        result: OK,
        in_body: false,
        chunked: false,
        received_bytes: 0,
    };
    loop {
        let rv = parser.read_response_headers(&mut socket);
        let rv = complete(&mut parser, &mut socket, rv);
        if let Some(headers) = &response.borrow().headers {
            outcome.heads.push(headers.raw_headers().to_vec());
            outcome.chunked = headers.is_chunk_encoded();
        }
        if rv != OK {
            outcome.result = rv;
            outcome.received_bytes = parser.received_bytes();
            return outcome;
        }
        let code = response.borrow().headers.as_ref().unwrap().response_code();
        if code / 100 != 1 {
            break;
        }
    }
    let buf = IoBuffer::new(body_buf_len);
    outcome.in_body = true;
    loop {
        let rv = parser.read_response_body(&mut socket, &buf, body_buf_len);
        let rv = complete(&mut parser, &mut socket, rv);
        if rv <= 0 {
            outcome.result = rv;
            break;
        }
        assert!(rv as usize <= body_buf_len);
        outcome.body.extend_from_slice(&buf.span()[..rv as usize]);
    }
    assert!(
        parser.is_response_body_complete()
            || outcome.result != OK
            || !parser.can_find_end_of_response()
    );
    outcome.received_bytes = parser.received_bytes();
    outcome
}

fuzz_target!(|data: &[u8]| {
    if data.len() < 3 {
        return;
    }
    let (flags, body_buf_len, mut seed) =
        (data[0], usize::from(data[1]) + 1, u32::from(data[2]) | 1);
    let reply = &data[3..];

    let whole = run(flags, body_buf_len, vec![Piece::Data(reply.to_vec())]);
    assert!(whole.received_bytes <= reply.len() as u64);

    let mut pieces = Vec::new();
    let mut rest = reply;
    while !rest.is_empty() {
        seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        if seed >> 31 != 0 {
            pieces.push(Piece::Pending);
        }
        let n = (((seed >> 16) % 7) as usize + 1).min(rest.len());
        pieces.push(Piece::Data(rest[..n].to_vec()));
        rest = &rest[n..];
    }
    let split = run(flags, body_buf_len, pieces);
    let bare_cr = reply
        .iter()
        .enumerate()
        .any(|(i, &c)| c == b'\r' && reply.get(i + 1) != Some(&b'\n'));
    if reply.len() > 16384 || (whole.chunked && bare_cr) {
        return;
    }
    if split.in_body && split.result < 0 {
        assert_eq!(
            (&whole.heads, whole.result, whole.in_body),
            (&split.heads, split.result, split.in_body),
            "one read and split reads fail alike"
        );
        let n = whole.body.len().min(split.body.len());
        assert_eq!(
            whole.body[..n],
            split.body[..n],
            "the bodies agree before the failure"
        );
    } else {
        assert_eq!(whole, split, "one read and split reads answer alike");
    }
});
