//! Chromium net/socket/socks5_client_socket.cc over a SOCKS5 proxy's replies, as socks5_client_socket_fuzzer.cc
//! drives it: Connect to `foo`:80 over a socket whose reads are the input. The first input byte seeds how the
//! replies are split and which writes complete partially or pending.
//!
//! The replies are run with every byte available to the first read, and split into pieces, some answered
//! ERR_IO_PENDING first and delivered on readiness, with writes taking a few bytes at a time. Nothing panics, and
//! both runs answer alike: the same result and the same bytes consumed, since the handshake never reads past what
//! the reply's own fields ask for. The bytes written are the greeting and the CONNECT request, in full when the
//! handshake completes. On OK the proxy chose no authentication, the reply says version 5 and succeeded, the bytes
//! consumed are the greeting reply and the whole reply RFC 1928 §6 frames, and a read after the handshake reaches
//! the transport.

#![no_main]

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use apiclient_net_stack::base::host_port_pair::HostPortPair;
use apiclient_net_stack::base::ip_address::IpAddress;
use apiclient_net_stack::base::ip_endpoint::IpEndPoint;
use apiclient_net_stack::base::net_errors::*;
use apiclient_net_stack::socket::socks5_client_socket::Socks5ClientSocket;
use apiclient_net_stack::socket::stream_socket::StreamSocket;
use apiclient_net_stack::ssl::ssl_info::SslInfo;

use libfuzzer_sys::fuzz_target;

const GREETING: [u8; 3] = [0x05, 0x01, 0x00];
const REQUEST: [u8; 10] = [0x05, 0x01, 0x00, 0x03, 3, b'f', b'o', b'o', 0x00, 80];

enum Piece {
    Data(Vec<u8>),
    /// The next read answers ERR_IO_PENDING, and the socket is then ready.
    Pending,
}

#[derive(Default)]
struct Wire {
    pieces: VecDeque<Piece>,
    consumed: usize,
    written: Vec<u8>,
    /// Each write's limit: how many bytes it takes, and whether it first answers ERR_IO_PENDING.
    write_plan: VecDeque<(usize, bool)>,
    /// A pending write's count, completed by the owner.
    pending_write: Option<usize>,
}

/// A connected socket whose reads are the pieces in order, then the peer's close.
struct ScriptedSocket(Rc<RefCell<Wire>>);

impl StreamSocket for ScriptedSocket {
    fn read_if_ready(&mut self, buf: &mut [u8]) -> NetError {
        assert!(!buf.is_empty());
        let mut wire = self.0.borrow_mut();
        match wire.pieces.pop_front() {
            None => 0,
            Some(Piece::Pending) => ERR_IO_PENDING,
            Some(Piece::Data(mut bytes)) => {
                let n = bytes.len().min(buf.len());
                buf[..n].copy_from_slice(&bytes[..n]);
                if n < bytes.len() {
                    wire.pieces.push_front(Piece::Data(bytes.split_off(n)));
                }
                wire.consumed += n;
                n as NetError
            }
        }
    }

    fn write(&mut self, buf: &[u8]) -> NetError {
        assert!(!buf.is_empty());
        let mut wire = self.0.borrow_mut();
        assert!(wire.pending_write.is_none(), "one write at a time");
        let (limit, pending) = wire.write_plan.pop_front().unwrap_or((usize::MAX, false));
        let n = buf.len().min(limit);
        wire.written.extend_from_slice(&buf[..n]);
        if pending {
            wire.pending_write = Some(n);
            return ERR_IO_PENDING;
        }
        n as NetError
    }

    fn disconnect(&mut self) {}

    fn is_connected(&self) -> bool {
        true
    }

    fn is_connected_and_idle(&self) -> bool {
        self.0.borrow().pieces.is_empty()
    }

    fn get_peer_address(&self) -> Result<IpEndPoint, NetError> {
        Ok(IpEndPoint::new(
            IpAddress::from_bytes(&[192, 0, 2, 1]),
            1080,
        ))
    }

    fn was_ever_used(&self) -> bool {
        false
    }

    fn get_ssl_info(&self) -> Option<SslInfo> {
        None
    }
}

/// The length of the reply RFC 1928 §6 frames at the start of `reply`, when it is a success.
fn framed_reply_len(reply: &[u8]) -> Option<usize> {
    let address = match reply.get(3)? {
        0x01 => 4,
        0x04 => 16,
        0x03 => 1 + usize::from(*reply.get(4)?),
        _ => return None,
    };
    Some(4 + address + 2)
}

#[derive(Debug, PartialEq, Eq)]
struct Outcome {
    result: NetError,
    consumed: usize,
}

fn run(replies: &[u8], pieces: Vec<Piece>, write_plan: VecDeque<(usize, bool)>) -> Outcome {
    let wire = Rc::new(RefCell::new(Wire {
        pieces: pieces.into(),
        write_plan,
        ..Wire::default()
    }));
    let mut socket = Socks5ClientSocket::new(
        Box::new(ScriptedSocket(wire.clone())),
        &HostPortPair::new("foo", 80),
    );
    let mut rv = socket.connect();
    while rv == ERR_IO_PENDING {
        let pending_write = wire.borrow_mut().pending_write.take();
        let done = match pending_write {
            Some(n) => socket.on_transport_write_complete(n as NetError),
            None => socket.on_transport_read_ready(OK),
        };
        rv = done.unwrap_or(ERR_IO_PENDING);
    }
    let consumed = wire.borrow().consumed;
    let written = wire.borrow().written.clone();
    let expected: Vec<u8> = [&GREETING[..], &REQUEST[..]].concat();
    assert!(
        expected.starts_with(&written),
        "{written:?} is the greeting and request so far"
    );
    if rv == OK {
        assert_eq!(written, expected, "the whole request was written");
        assert!(socket.is_connected());
        assert_eq!(
            replies[..2],
            [0x05, 0x00],
            "the proxy chose no authentication"
        );
        assert_eq!(
            replies[2..5],
            [0x05, 0x00, 0x00],
            "the reply is version 5, succeeded"
        );
        let reply_len = framed_reply_len(&replies[2..]).expect("a framed success reply");
        assert_eq!(
            consumed,
            2 + reply_len,
            "the handshake read exactly its replies"
        );
        wire.borrow_mut()
            .pieces
            .push_front(Piece::Data(b"x".to_vec()));
        assert_eq!(socket.read_if_ready(&mut [0; 4]), 1);
    } else {
        assert!(rv < 0, "Connect answers OK or an error, not {rv}");
        assert!(!socket.is_connected());
    }
    Outcome {
        result: rv,
        consumed,
    }
}

fuzz_target!(|data: &[u8]| {
    let Some((&seed, replies)) = data.split_first() else {
        return;
    };
    let whole = run(
        replies,
        vec![Piece::Data(replies.to_vec())],
        VecDeque::new(),
    );

    let mut seed = u32::from(seed) | 1;
    let mut next = || {
        seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        seed >> 16
    };
    let mut pieces = Vec::new();
    let mut rest = replies;
    while !rest.is_empty() {
        if next() & 1 != 0 {
            pieces.push(Piece::Pending);
        }
        let n = ((next() % 4) as usize + 1).min(rest.len());
        pieces.push(Piece::Data(rest[..n].to_vec()));
        rest = &rest[n..];
    }
    let write_plan = (0..16)
        .map(|_| ((next() % 4) as usize + 1, next() & 1 != 0))
        .collect();
    let split = run(replies, pieces, write_plan);
    assert_eq!(whole, split, "one read and split reads answer alike");
});
