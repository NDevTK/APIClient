//! The frames, the extension and the channel over a connection that a test plays, by RFC 6455's and RFC 7692's own
//! examples and by Chromium's net/websockets tests' cases.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

use super::websocket_basic_handshake_stream::{
    compute_sec_websocket_accept, validate_upgrade_response,
};
use super::websocket_basic_stream::{Adapter, WebSocketBasicStream, WebSocketStream};
use super::websocket_channel::{ChannelEvent, WebSocketChannel};
use super::websocket_deflate_parameters::WebSocketDeflateParameters;
use super::websocket_deflate_stream::WebSocketDeflateStream;
use super::websocket_errors::*;
use super::websocket_extension_parser::parse_websocket_extensions;
use super::websocket_frame::*;
use super::websocket_frame_parser::WebSocketFrameParser;
use crate::base::message_loop::loop_clock::LoopClock;
use crate::base::net_errors::*;
use crate::http::http_response_headers::HttpResponseHeaders;
use crate::http::http_util::assemble_raw_headers;

/// The connection's two directions as the test sees them.
#[derive(Default)]
struct Wire {
    incoming: Vec<u8>,
    ended: bool,
    sent: Vec<u8>,
    /// How much a write takes before the next one waits.
    room: usize,
    disconnected: bool,
}

struct Played(Rc<RefCell<Wire>>);

impl Adapter for Played {
    fn read(&mut self, buf: &mut [u8]) -> NetError {
        let mut wire = self.0.borrow_mut();
        if wire.incoming.is_empty() {
            return if wire.ended { 0 } else { ERR_IO_PENDING };
        }
        let count = buf.len().min(wire.incoming.len());
        buf[..count].copy_from_slice(&wire.incoming[..count]);
        wire.incoming.drain(..count);
        count as NetError
    }

    fn write(&mut self, buf: &[u8], _is_final: bool) -> NetError {
        let mut wire = self.0.borrow_mut();
        if wire.room == 0 {
            return ERR_IO_PENDING;
        }
        let count = buf.len().min(wire.room);
        wire.room -= count;
        wire.sent.extend_from_slice(&buf[..count]);
        count as NetError
    }

    fn disconnect(&mut self) {
        self.0.borrow_mut().disconnected = true;
    }
}

struct Session {
    wire: Rc<RefCell<Wire>>,
    channel: Rc<WebSocketChannel>,
    clock: LoopClock,
}

impl Session {
    fn new(deflate: bool) -> Self {
        let wire = Rc::new(RefCell::new(Wire {
            room: usize::MAX,
            ..Wire::default()
        }));
        let mut stream: Box<dyn WebSocketStream> = Box::new(WebSocketBasicStream::new(
            Box::new(Played(wire.clone())),
            Vec::new(),
        ));
        if deflate {
            stream = Box::new(WebSocketDeflateStream::new(
                stream,
                &WebSocketDeflateParameters::default(),
            ));
        }
        let clock = LoopClock::new();
        let channel = WebSocketChannel::new(stream, &clock.task_runner);
        channel.read_frames();
        Self {
            wire,
            channel,
            clock,
        }
    }

    /// The server's bytes arrive, and what the channel told of them.
    fn receives(&self, bytes: &[u8]) -> Vec<ChannelEvent> {
        self.wire.borrow_mut().incoming.extend_from_slice(bytes);
        self.channel.on_read_ready(OK);
        self.channel.take_events()
    }

    /// The frames sent since the last call, unmasked, each as its first byte and its payload.
    fn sent(&self) -> Vec<(u8, Vec<u8>)> {
        let sent = std::mem::take(&mut self.wire.borrow_mut().sent);
        let mut chunks = Vec::new();
        WebSocketFrameParser::default()
            .decode(&sent, &mut chunks)
            .expect("the channel sends whole frames");
        chunks
            .into_iter()
            .map(|chunk| {
                assert!(chunk.final_chunk);
                let header = chunk.header.expect("a frame in one chunk has its head");
                let mut payload = chunk.payload;
                mask_websocket_frame_payload(
                    &header.masking_key.expect("a client masks every frame"),
                    &mut payload,
                );
                let first = u8::from(header.is_final) << 7
                    | u8::from(header.reserved1) << 6
                    | header.opcode;
                (first, payload)
            })
            .collect()
    }
}

/// A server's frame of a short payload.
fn frame(first: u8, payload: &[u8]) -> Vec<u8> {
    let mut frame = vec![first, payload.len() as u8];
    assert!(payload.len() < 126);
    frame.extend_from_slice(payload);
    frame
}

fn data(is_final: bool, opcode: u8, payload: &[u8]) -> ChannelEvent {
    ChannelEvent::DataFrame {
        is_final,
        opcode,
        payload: payload.to_vec(),
    }
}

/// Every length crosses its own head, whole and a byte at a time.
#[test]
fn a_frame_is_read_as_it_was_written() {
    for length in [0, 1, 125, 126, 127, 0xffff, 0x10000] {
        let payload = vec![7; length];
        let written = WebSocketFrame::new(OP_CODE_BINARY, true, payload.clone());
        let mut wire = Vec::new();
        write_websocket_frame_header(&written.header, &[0; 4], &mut wire);
        let head = wire.len();
        assert_eq!(
            head,
            if length < 126 {
                6
            } else if length < 0x10000 {
                8
            } else {
                14
            }
        );
        wire.extend_from_slice(&payload);
        for step in [1, 5, wire.len()] {
            let mut parser = WebSocketFrameParser::default();
            let mut chunks = Vec::new();
            for piece in wire.chunks(step) {
                parser
                    .decode(piece, &mut chunks)
                    .expect("a well-formed frame");
            }
            let header = chunks[0].header.as_ref().expect("the first chunk's head");
            assert_eq!(
                (header.opcode, header.payload_length),
                (OP_CODE_BINARY, length as u64)
            );
            assert!(chunks.last().expect("a chunk").final_chunk);
            assert_eq!(
                chunks.iter().map(|c| c.payload.len()).sum::<usize>(),
                length
            );
        }
    }
}

/// websocket_frame_parser_unittest.cc's kFrameHeaderTests, where the length is no shortest one or too long.
#[test]
fn a_length_that_is_not_the_shortest_breaks_the_protocol() {
    for (head, code) in [
        (&b"\x81\x7E\x00\x7D"[..], PROTOCOL_ERROR),
        (b"\x81\x7F\x00\x00\x00\x00\x00\x00\xFF\xFF", PROTOCOL_ERROR),
        (b"\x81\x7F\x80\x00\x00\x00\x00\x00\x00\x00", PROTOCOL_ERROR),
        (b"\x81\x7F\x00\x00\x00\x00\x80\x00\x00\x00", MESSAGE_TOO_BIG),
    ] {
        let mut parser = WebSocketFrameParser::default();
        assert_eq!(parser.decode(head, &mut Vec::new()), Err(code), "{head:?}");
        assert_eq!(parser.decode(b"\x81\x00", &mut Vec::new()), Err(code));
    }
}

#[test]
fn close_frames() {
    let ok = |payload: &[u8]| parse_close_frame(payload).map(|c| (c.code, c.reason));
    assert_eq!(ok(b""), Ok((NO_STATUS_RECEIVED, String::new())));
    assert_eq!(ok(b"\x03\xe8"), Ok((1000, String::new())));
    assert_eq!(ok(b"\x03\xe8bye"), Ok((1000, "bye".to_owned())));
    for bad in [
        &b"\x03"[..],
        b"\x03\xed",
        b"\x03\xee",
        b"\x03\xf7",
        b"\x03\xe8\xff",
    ] {
        assert_eq!(ok(bad).expect_err("a broken frame").code, PROTOCOL_ERROR);
    }
}

/// websocket_extension_parser_unittest.cc's cases.
#[test]
fn extension_lists() {
    let shown = |value: &str| {
        parse_websocket_extensions(value.as_bytes())
            .iter()
            .map(|e| {
                let mut out = String::from_utf8_lossy(&e.name).into_owned();
                for p in &e.parameters {
                    out += &format!(
                        ";{}={:?}",
                        String::from_utf8_lossy(&p.name),
                        p.value.as_deref().map(String::from_utf8_lossy)
                    );
                }
                out
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(shown("foo"), ["foo"]);
    assert_eq!(shown("foo ,\t bar"), ["foo", "bar"]);
    assert_eq!(
        shown("foo; bar = \"b\\az\" ; quux"),
        ["foo;bar=Some(\"baz\");quux=None"]
    );
    for bad in [
        "",
        "foo;",
        "foo,",
        "foo;bar=",
        "foo bar",
        "foo;bar=\"\"",
        "foo;bar=\"baz",
        "foo;bar=\"b az\"",
        "foo,,bar",
        "\"foo\"",
        "foo;bar=\"baz\\",
    ] {
        assert_eq!(shown(bad), Vec::<String>::new(), "{bad}");
    }
}

fn response(fields: &str) -> HttpResponseHeaders {
    HttpResponseHeaders::new(&assemble_raw_headers(
        format!("HTTP/1.1 101 Switching Protocols\r\n{fields}\r\n").as_bytes(),
    ))
}

/// RFC 6455 §1.3 Opening Handshake's own key and answer, and what Chrome refuses in an answer.
#[test]
fn the_answer_to_a_handshake() {
    let accept = compute_sec_websocket_accept("dGhlIHNhbXBsZSBub25jZQ==");
    assert_eq!(accept, "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=");
    const UPGRADE: &str = "Upgrade: websocket\r\nConnection: Upgrade\r\n\
                           Sec-WebSocket-Accept: s3pPLMBiTxaQ9kYGzzhZRbK+xOo=\r\n";
    let asked = [b"chat".to_vec()];
    let check = |fields: &str, asked: &[Vec<u8>]| {
        validate_upgrade_response(&response(fields), &accept, asked)
            .map(|_| ())
            .err()
    };
    assert_eq!(check(UPGRADE, &[]), None);
    let with = |more: &str| format!("{UPGRADE}{more}");
    assert_eq!(
        check(&with("Sec-WebSocket-Protocol: chat\r\n"), &asked),
        None
    );
    assert_eq!(
        check(
            &with("Sec-WebSocket-Extensions: permessage-deflate; client_max_window_bits=9\r\n"),
            &[]
        ),
        None
    );
    for (fields, asked, message) in [
        (String::new(), &[][..], "'Upgrade' header is missing"),
        (
            UPGRADE.replace("websocket", "h2c"),
            &[],
            "'Upgrade' header value is not 'WebSocket': h2c",
        ),
        (
            UPGRADE.replace("xOo", "xOo0"),
            &[],
            "Incorrect 'Sec-WebSocket-Accept' header value",
        ),
        (
            UPGRADE.replace(": Upgrade", ": close"),
            &[],
            "'Connection' header value must contain 'Upgrade'",
        ),
        (
            with("Sec-WebSocket-Protocol: chat\r\n"),
            &[],
            "Response must not include 'Sec-WebSocket-Protocol' header if not present in request: chat",
        ),
        (
            with(""),
            &asked,
            "Sent non-empty 'Sec-WebSocket-Protocol' header but no response was received",
        ),
        (
            with("Sec-WebSocket-Protocol: b\r\n"),
            &asked,
            "'Sec-WebSocket-Protocol' header value 'b' in response does not match any of sent values",
        ),
        (
            with("Sec-WebSocket-Extensions: x-foo\r\n"),
            &[],
            "Found an unsupported extension 'x-foo' in 'Sec-WebSocket-Extensions' header",
        ),
        (
            with("Sec-WebSocket-Extensions: permessage-deflate; server_max_window_bits=07\r\n"),
            &[],
            "Error in permessage-deflate: Received invalid server_max_window_bits parameter",
        ),
        (
            with("Sec-WebSocket-Extensions: permessage-deflate; client_max_window_bits\r\n"),
            &[],
            "Error in permessage-deflate: client_max_window_bits must have value",
        ),
    ] {
        assert_eq!(check(&fields, asked).as_deref(), Some(message));
    }
}

/// A message in one frame, in pieces, with a ping between them, and an empty first frame.
#[test]
fn messages_and_pings() {
    let session = Session::new(false);
    assert_eq!(
        session.receives(b"\x81\x05Hello"),
        [data(true, OP_CODE_TEXT, b"Hello")]
    );
    assert_eq!(
        session.receives(&[frame(0x01, b"Hel"), frame(0x89, b"p"), frame(0x80, b"lo")].concat()),
        [
            data(false, OP_CODE_TEXT, b"Hel"),
            ChannelEvent::SendDataFrameDone,
            data(true, OP_CODE_CONTINUATION, b"lo"),
        ]
    );
    assert_eq!(session.sent(), [(0x8a, b"p".to_vec())]);
    // The first frame that says something carries the message's kind.
    assert_eq!(
        session.receives(&[frame(0x02, b""), frame(0x80, b"x")].concat()),
        [data(true, OP_CODE_BINARY, b"x")]
    );
    // A character cut between two frames.
    assert_eq!(
        session.receives(&[frame(0x01, b"\xe2\x82"), frame(0x80, b"\xac")].concat()),
        [
            data(false, OP_CODE_TEXT, b"\xe2\x82"),
            data(true, OP_CODE_CONTINUATION, b"\xac")
        ]
    );
    session
        .channel
        .send_frame(true, OP_CODE_TEXT, b"hi".to_vec());
    assert_eq!(session.sent(), [(0x81, b"hi".to_vec())]);
}

/// Frames of a server that breaks the protocol fail the channel, whose close frame says why.
#[test]
fn a_broken_frame_fails_the_channel() {
    for (bytes, code, reason) in [
        (frame(0xc1, b"x"), PROTOCOL_ERROR, "Invalid reserved bit"),
        (frame(0x80, b"x"), PROTOCOL_ERROR, "Unexpected continuation"),
        (
            [frame(0x01, b"x"), frame(0x81, b"y")].concat(),
            PROTOCOL_ERROR,
            "Previous data frame unfinished",
        ),
        (
            frame(0x81, b"\xff"),
            PROTOCOL_ERROR,
            "Invalid UTF-8 in text frame",
        ),
        (
            frame(0x81, b"\xe2\x82"),
            PROTOCOL_ERROR,
            "Invalid UTF-8 in text frame",
        ),
        (frame(0x83, b""), PROTOCOL_ERROR, "Unknown opcode"),
        (frame(0x09, b""), PROTOCOL_ERROR, "WebSocket Protocol Error"),
        (
            vec![0x81, 0x81, 0, 0, 0, 0, b'x'],
            PROTOCOL_ERROR,
            "Masked frame from server",
        ),
        (frame(0x88, b"\x03"), PROTOCOL_ERROR, ""),
    ] {
        let session = Session::new(false);
        let events = session.receives(&bytes);
        assert!(
            matches!(events.last(), Some(ChannelEvent::FailChannel { .. })),
            "{events:?}"
        );
        let mut close = code.to_be_bytes().to_vec();
        close.extend_from_slice(reason.as_bytes());
        assert_eq!(session.sent(), [(0x88, close)]);
        assert!(session.wire.borrow().disconnected);
    }
}

fn dropped(was_clean: bool, code: u16, reason: &str) -> ChannelEvent {
    ChannelEvent::DropChannel {
        was_clean,
        code,
        reason: reason.to_owned(),
    }
}

/// Either side closes, the other answers, and the connection's end is the channel's; without one it is not clean.
#[test]
fn closing_handshakes() {
    let ours = Session::new(false);
    ours.channel.start_closing_handshake(3001, "why");
    assert_eq!(ours.sent(), [(0x88, b"\x0b\xb9why".to_vec())]);
    ours.channel.take_events();
    assert_eq!(ours.receives(&frame(0x88, b"\x0b\xb9why")), []);
    ours.wire.borrow_mut().ended = true;
    assert_eq!(ours.receives(b""), [dropped(true, 3001, "why")]);

    let theirs = Session::new(false);
    assert_eq!(
        theirs.receives(&frame(0x88, b"")),
        [
            ChannelEvent::SendDataFrameDone,
            ChannelEvent::ClosingHandshake
        ]
    );
    assert_eq!(theirs.sent(), [(0x88, Vec::new())]);
    // The server leaves the connection open: the timer ends it, and the handshake was whole.
    let due = Instant::now() + std::time::Duration::from_secs(3);
    theirs.clock.run_due_tasks(due);
    assert_eq!(
        theirs.channel.take_events(),
        [dropped(true, NO_STATUS_RECEIVED, "")]
    );

    let gone = Session::new(false);
    gone.wire.borrow_mut().ended = true;
    assert_eq!(gone.receives(b""), [dropped(false, ABNORMAL_CLOSURE, "")]);
}

/// A write that waits keeps the later messages, which then go together, and a reader that takes nothing stops the
/// reads.
#[test]
fn both_directions_wait() {
    let session = Session::new(false);
    session.wire.borrow_mut().room = 3;
    session
        .channel
        .send_frame(true, OP_CODE_BINARY, b"abc".to_vec());
    session
        .channel
        .send_frame(true, OP_CODE_BINARY, b"de".to_vec());
    assert_eq!(session.channel.take_events(), []);
    session.wire.borrow_mut().room = usize::MAX;
    // The write that waited began at the fourth byte; its owner kept nothing of it here, so it is written now.
    session.wire.borrow_mut().sent.clear();
    session.channel.on_write_complete(6);
    assert_eq!(session.sent(), [(0x82, b"de".to_vec())]);
    assert_eq!(
        session.channel.take_events(),
        [ChannelEvent::SendDataFrameDone]
    );

    let mut large = vec![0x82, 0x7f, 0, 0, 0, 0, 0, 4, 0, 0];
    large.resize(10 + 0x40000, 1);
    let told = |events: &[ChannelEvent]| {
        events
            .iter()
            .map(|e| match e {
                ChannelEvent::DataFrame { payload, .. } => payload.len(),
                other => panic!("{other:?}"),
            })
            .sum::<usize>()
    };
    let first = told(&session.receives(&large));
    assert!((131_000..262_000).contains(&first), "{first}");
    session.channel.on_data_taken(first);
    let second = told(&session.channel.take_events());
    session.channel.on_data_taken(second);
    let third = told(&session.channel.take_events());
    assert_eq!(first + second + third, 0x40000);
}

/// RFC 7692 §7.2.3 Examples: a fragmented message, one with the context kept, a stored block and a block marked as the
/// stream's last; and what our own messages are.
#[test]
fn compressed_messages() {
    let session = Session::new(true);
    let hello = [0xf2, 0x48, 0xcd, 0xc9, 0xc9, 0x07, 0x00];
    let whole = |events: Vec<ChannelEvent>| {
        events
            .into_iter()
            .flat_map(|e| match e {
                ChannelEvent::DataFrame { payload, .. } => payload,
                other => panic!("{other:?}"),
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(whole(session.receives(&frame(0xc1, &hello))), b"Hello");
    let kept = [0xf2, 0x00, 0x11, 0x00, 0x00];
    assert_eq!(whole(session.receives(&frame(0xc1, &kept))), b"Hello");
    let pieces = [frame(0x41, &hello[..3]), frame(0x80, &hello[3..])].concat();
    assert_eq!(whole(session.receives(&pieces)), b"Hello");
    let stored = b"\x00\x05\x00\xfa\xff\x48\x65\x6c\x6c\x6f\x00";
    assert_eq!(whole(session.receives(&frame(0xc1, stored))), b"Hello");
    let last = [0xf3, 0x48, 0xcd, 0xc9, 0xc9, 0x07, 0x00, 0x00];
    assert_eq!(whole(session.receives(&frame(0xc1, &last))), b"Hello");
    assert_eq!(
        session.receives(b"\x81\x02no"),
        [data(true, OP_CODE_TEXT, b"no")]
    );

    session
        .channel
        .send_frame(false, OP_CODE_TEXT, b"hello hello ".to_vec());
    assert_eq!(session.sent(), []);
    session
        .channel
        .send_frame(true, OP_CODE_CONTINUATION, b"hello hello".to_vec());
    // What Chrome 159 sends for the message.
    let sent = vec![
        0xca, 0x48, 0xcd, 0xc9, 0xc9, 0x57, 0xc8, 0x40, 0x27, 0x01, 0x00,
    ];
    assert_eq!(session.sent(), [(0xc1, sent)]);

    let events = session.receives(&frame(0xc1, b"\xff\xff"));
    assert_eq!(
        events.last(),
        Some(&ChannelEvent::FailChannel {
            message: "Invalid frame header".to_owned()
        })
    );
}
