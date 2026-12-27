//! Chromium net/websockets/websocket_channel.cc: a WebSocket once its handshake is done, its messages, its pings and
//! its closing handshake (RFC 6455 §5 Data Framing, §7 Closing the Connection). What Chrome tells the
//! WebSocketEventInterface waits here as `ChannelEvent`s for the owner to take.

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use super::websocket_basic_stream::WebSocketStream;
use super::websocket_errors::*;
use super::websocket_frame::*;
use crate::base::net_errors::*;
use crate::base::single_thread_task_runner::SingleThreadTaskRunner;
use crate::base::time::TimeDelta;
use crate::base::timer::OneShotTimer;
use crate::from_here;

/// kClosingHandshakeTimeoutSeconds: how long the server may take to answer a close frame.
const CLOSING_HANDSHAKE_TIMEOUT: TimeDelta = TimeDelta::from_seconds(60);
/// kUnderlyingConnectionCloseTimeoutSeconds: how long it may then take to end the connection.
const UNDERLYING_CONNECTION_CLOSE_TIMEOUT: TimeDelta = TimeDelta::from_seconds(2);
/// kMaximumCloseReasonLength: a control frame's payload less the code.
const MAXIMUM_CLOSE_REASON_LENGTH: usize = 125 - 2;
/// kReceiveDataPipeCapacity (services/network/websocket.cc): how many bytes may be out to the reader untaken before
/// the connection is read no further.
const RECEIVE_DATA_PIPE_CAPACITY: usize = 131_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Connected,
    SendClosed,
    RecvClosed,
    CloseWait,
    Closed,
}

/// WebSocketEventInterface's calls.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChannelEvent {
    /// OnDataFrame: the next piece of a message, `opcode` text or binary on its first and a continuation after.
    DataFrame {
        is_final: bool,
        opcode: u8,
        payload: Vec<u8>,
    },
    /// OnSendDataFrameDone: everything that was sent has been handed to the connection.
    SendDataFrameDone,
    /// OnClosingHandshake: the server began the closing handshake.
    ClosingHandshake,
    /// OnDropChannel: the connection is over.
    DropChannel {
        was_clean: bool,
        code: u16,
        reason: String,
    },
    /// OnFailChannel: the connection was failed for what the server sent, which `message` tells the console.
    FailChannel { message: String },
}

/// base::StreamingUtf8Validator: text that comes in pieces.
#[derive(Default)]
struct StreamingUtf8Validator {
    /// The start of a character whose rest has not come.
    midpoint: Vec<u8>,
}

impl StreamingUtf8Validator {
    /// AddBytes: whether the text is still valid, and complete where `is_final`.
    fn add_bytes(&mut self, data: &[u8], is_final: bool) -> bool {
        let mut data = data;
        while !self.midpoint.is_empty() && !data.is_empty() {
            self.midpoint.push(data[0]);
            data = &data[1..];
            match std::str::from_utf8(&self.midpoint) {
                Ok(_) => self.midpoint.clear(),
                Err(e) if e.error_len().is_none() => {}
                Err(_) => return false,
            }
        }
        if let Err(e) = std::str::from_utf8(data) {
            if e.error_len().is_some() {
                return false;
            }
            self.midpoint = data[e.valid_up_to()..].to_vec();
        }
        !(is_final && !self.midpoint.is_empty())
    }
}

/// The channel was dropped or failed: nothing of it is to be touched after (CHANNEL_DELETED).
struct Deleted;

type ChannelState = Result<(), Deleted>;

struct Channel {
    stream: Box<dyn WebSocketStream>,
    state: State,
    events: Vec<ChannelEvent>,
    /// A write is out, and what is to be sent after it (data_being_sent_ and data_to_send_next_).
    is_writing: bool,
    data_to_send_next: Vec<WebSocketFrame>,
    /// A read is out.
    is_reading: bool,
    /// Bytes of the data frames told and not yet taken by the reader.
    unread: usize,
    outgoing_utf8_validator: StreamingUtf8Validator,
    sending_text_message: bool,
    incoming_utf8_validator: StreamingUtf8Validator,
    receiving_text_message: bool,
    expecting_to_handle_continuation: bool,
    /// The message's first piece has been told, so what follows is told as a continuation.
    initial_frame_forwarded: bool,
    received_close: Option<CloseFrame>,
    close_timer: OneShotTimer,
    this: Weak<WebSocketChannel>,
}

pub struct WebSocketChannel(RefCell<Channel>);

impl WebSocketChannel {
    /// OnConnectSuccess: the channel over `stream`, whose connection's owner is told of the channel next, and which
    /// `read_frames` then starts to read.
    pub fn new(
        stream: Box<dyn WebSocketStream>,
        task_runner: &Rc<SingleThreadTaskRunner>,
    ) -> Rc<Self> {
        Rc::new_cyclic(|this| {
            Self(RefCell::new(Channel {
                stream,
                state: State::Connected,
                events: Vec::new(),
                is_writing: false,
                data_to_send_next: Vec::new(),
                is_reading: false,
                unread: 0,
                outgoing_utf8_validator: StreamingUtf8Validator::default(),
                sending_text_message: false,
                incoming_utf8_validator: StreamingUtf8Validator::default(),
                receiving_text_message: false,
                expecting_to_handle_continuation: false,
                initial_frame_forwarded: false,
                received_close: None,
                close_timer: OneShotTimer::new(task_runner),
                this: this.clone(),
            }))
        })
    }

    /// The events since the last call. After `DropChannel` or `FailChannel` there are none.
    pub fn take_events(&self) -> Vec<ChannelEvent> {
        std::mem::take(&mut self.0.borrow_mut().events)
    }

    /// SendFrame: the next piece of a message, `opcode` as in `ChannelEvent::DataFrame`. One sent once the
    /// connection is closing goes nowhere.
    pub fn send_frame(&self, is_final: bool, opcode: u8, payload: Vec<u8>) {
        let _deleted = self.0.borrow_mut().send_frame(is_final, opcode, payload);
    }

    /// StartClosingHandshake.
    pub fn start_closing_handshake(&self, code: u16, reason: &str) {
        let _deleted = self.0.borrow_mut().start_closing_handshake(code, reason);
    }

    /// InClosingState: nothing that is sent goes anywhere any more.
    pub fn is_closing(&self) -> bool {
        self.0.borrow().in_closing_state()
    }

    /// ReadFrames: reads until the reader has enough or the connection waits.
    pub fn read_frames(&self) {
        let _deleted = self.0.borrow_mut().read_frames();
    }

    /// The reader took `bytes` of what it was told.
    pub fn on_data_taken(&self, bytes: usize) {
        let mut channel = self.0.borrow_mut();
        channel.unread = channel
            .unread
            .checked_sub(bytes)
            .expect("the reader takes what it was told");
        if channel.state != State::Closed {
            let _deleted = channel.read_frames();
        }
    }

    /// The connection can be read again (`OK`), or its read failed. One that no read waited for is found by the next
    /// read.
    pub fn on_read_ready(&self, result: NetError) {
        let mut channel = self.0.borrow_mut();
        if !channel.is_reading || channel.state == State::Closed {
            return;
        }
        let mut frames = Vec::new();
        let result = channel.stream.on_read_ready(result, &mut frames);
        if result != ERR_IO_PENDING {
            channel.is_reading = false;
            if channel.on_read_done(result, frames).is_ok() {
                let _deleted = channel.read_frames();
            }
        }
    }

    /// The connection's write ended with `result`, a count or an error.
    pub fn on_write_complete(&self, result: NetError) {
        let mut channel = self.0.borrow_mut();
        if channel.state == State::Closed {
            return;
        }
        let result = channel.stream.on_write_complete(result);
        if result != ERR_IO_PENDING {
            let _deleted = channel.write_on(result);
        }
    }

    /// ~WebSocketChannel, where its reader is gone: the connection ends without a closing handshake.
    pub fn close(&self) {
        let mut channel = self.0.borrow_mut();
        if channel.state != State::Closed {
            channel.end();
        }
    }
}

impl Drop for WebSocketChannel {
    fn drop(&mut self) {
        self.close();
    }
}

impl Channel {
    /// InClosingState.
    fn in_closing_state(&self) -> bool {
        debug_assert_ne!(self.state, State::RecvClosed, "within SendClose alone");
        self.state != State::Connected
    }

    /// The connection goes, and the timer with it.
    fn end(&mut self) {
        self.stream.close();
        self.state = State::Closed;
        self.close_timer.stop();
    }

    /// DoDropChannel, the connection ended.
    fn drop_channel(&mut self, was_clean: bool, code: u16, reason: String) -> ChannelState {
        self.end();
        self.events.push(ChannelEvent::DropChannel {
            was_clean,
            code,
            reason,
        });
        Err(Deleted)
    }

    fn send_frame(&mut self, is_final: bool, opcode: u8, payload: Vec<u8>) -> ChannelState {
        if self.in_closing_state() {
            return Ok(());
        }
        debug_assert!(is_known_data_op_code(opcode), "a message is of data frames");
        if opcode == OP_CODE_TEXT || (opcode == OP_CODE_CONTINUATION && self.sending_text_message) {
            if !self.outgoing_utf8_validator.add_bytes(&payload, is_final) {
                return self.fail_channel(Broken {
                    code: GOING_AWAY,
                    reason: "",
                    message: "Browser sent a text frame containing invalid UTF-8".to_owned(),
                });
            }
            self.sending_text_message = !is_final;
        }
        self.send_frame_internal(WebSocketFrame::new(opcode, is_final, payload))
    }

    fn start_closing_handshake(&mut self, code: u16, reason: &str) -> ChannelState {
        if self.in_closing_state() {
            return Ok(());
        }
        if self.received_close.is_some() {
            return self.respond_to_closing_handshake();
        }
        self.start_close_timer(CLOSING_HANDSHAKE_TIMEOUT);
        // IsStrictlyValidCloseStatusCode: what an endpoint may put into a close frame (RFC 6455 §7.4).
        let is_valid = matches!(code, 1000..=1005 | 1007..=1013 | 3000..=4999);
        if !is_valid || reason.len() > MAXIMUM_CLOSE_REASON_LENGTH {
            self.send_close(INTERNAL_SERVER_ERROR, "")?;
        } else {
            self.send_close(code, reason)?;
        }
        self.state = State::SendClosed;
        Ok(())
    }

    fn start_close_timer(&self, delay: TimeDelta) {
        let this = self.this.clone();
        self.close_timer.start(
            from_here!(),
            delay,
            Box::new(move || {
                if let Some(this) = this.upgrade() {
                    this.0.borrow_mut().close_timeout();
                }
            }),
        );
    }

    /// CloseTimeout.
    fn close_timeout(&mut self) {
        let _deleted = match self.received_close.take() {
            Some(close) => self.drop_channel(true, close.code, close.reason),
            None => self.drop_channel(false, ABNORMAL_CLOSURE, String::new()),
        };
    }

    /// SendFrameInternal and WriteFrames: `frame` goes now, or with the others that wait for the write that is out.
    fn send_frame_internal(&mut self, frame: WebSocketFrame) -> ChannelState {
        if self.is_writing {
            self.data_to_send_next.push(frame);
            return Ok(());
        }
        self.is_writing = true;
        match self.stream.write_frames(vec![frame]) {
            ERR_IO_PENDING => Ok(()),
            result => self.write_on(result),
        }
    }

    /// OnWriteDone, and the writes that follow the one that answered `result`.
    fn write_on(&mut self, mut result: NetError) -> ChannelState {
        loop {
            match result {
                ERR_IO_PENDING => return Ok(()),
                OK => {}
                _ => return self.drop_channel(false, ABNORMAL_CLOSURE, String::new()),
            }
            if self.data_to_send_next.is_empty() {
                self.is_writing = false;
                self.events.push(ChannelEvent::SendDataFrameDone);
                return Ok(());
            }
            let frames = std::mem::take(&mut self.data_to_send_next);
            result = self.stream.write_frames(frames);
        }
    }

    /// HasPendingDataFrames: the reader has as much as it may hold.
    fn has_pending_data_frames(&self) -> bool {
        self.unread >= RECEIVE_DATA_PIPE_CAPACITY
    }

    fn read_frames(&mut self) -> ChannelState {
        if self.is_reading {
            return Ok(());
        }
        if !self.has_pending_data_frames()
            && self.received_close.is_some()
            && !self.in_closing_state()
        {
            self.respond_to_closing_handshake()?;
        }
        while !self.has_pending_data_frames() {
            let mut frames = Vec::new();
            let result = self.stream.read_frames(&mut frames);
            if result == ERR_IO_PENDING {
                self.is_reading = true;
                return Ok(());
            }
            self.on_read_done(result, frames)?;
        }
        Ok(())
    }

    fn on_read_done(&mut self, result: NetError, frames: Vec<WebSocketFrame>) -> ChannelState {
        match result {
            OK => {
                assert!(!frames.is_empty(), "a read that ended well read a frame");
                for frame in frames {
                    self.handle_frame(frame)?;
                }
                Ok(())
            }
            ERR_WS_PROTOCOL_ERROR => self.fail_channel(Broken {
                code: PROTOCOL_ERROR,
                reason: "WebSocket Protocol Error",
                message: "Invalid frame header".to_owned(),
            }),
            _ => match self.received_close.take() {
                Some(close) => {
                    self.drop_channel(result == ERR_CONNECTION_CLOSED, close.code, close.reason)
                }
                None => self.drop_channel(false, ABNORMAL_CLOSURE, String::new()),
            },
        }
    }

    /// HandleFrame and HandleFrameByState.
    fn handle_frame(&mut self, frame: WebSocketFrame) -> ChannelState {
        let header = &frame.header;
        let opcode = header.opcode;
        let broken = |reason, message| Broken {
            code: PROTOCOL_ERROR,
            reason,
            message,
        };
        if header.masking_key.is_some() {
            return self.fail_channel(broken(
                "Masked frame from server",
                "A server must not mask any frames that it sends to the client.".to_owned(),
            ));
        }
        if header.reserved1 || header.reserved2 || header.reserved3 {
            return self.fail_channel(broken(
                "Invalid reserved bit",
                format!(
                    "One or more reserved bits are on: reserved1 = {}, reserved2 = {}, reserved3 = {}",
                    u8::from(header.reserved1),
                    u8::from(header.reserved2),
                    u8::from(header.reserved3)
                ),
            ));
        }
        if self.state == State::CloseWait {
            let name = match opcode {
                OP_CODE_TEXT | OP_CODE_BINARY | OP_CODE_CONTINUATION => "Data frame",
                OP_CODE_PING => "Ping",
                OP_CODE_PONG => "Pong",
                OP_CODE_CLOSE => "Close",
                _ => "Unknown frame type",
            };
            return self.fail_channel(broken("", format!("{name} received after close")));
        }
        match opcode {
            OP_CODE_TEXT | OP_CODE_BINARY | OP_CODE_CONTINUATION => self.handle_data_frame(frame),
            OP_CODE_PING if self.state == State::Connected => {
                self.send_frame_internal(WebSocketFrame::new(OP_CODE_PONG, true, frame.payload))
            }
            OP_CODE_PING | OP_CODE_PONG => Ok(()),
            OP_CODE_CLOSE => match parse_close_frame(&frame.payload) {
                Ok(close) => self.handle_close_frame(close),
                Err(why) => self.fail_channel(why),
            },
            _ => self.fail_channel(broken(
                "Unknown opcode",
                format!("Unrecognized frame opcode: {opcode}"),
            )),
        }
    }

    fn handle_data_frame(&mut self, frame: WebSocketFrame) -> ChannelState {
        if self.state != State::Connected || self.received_close.is_some() {
            return Ok(());
        }
        let WebSocketFrame { header, payload } = frame;
        let (opcode, is_final) = (header.opcode, header.is_final);
        let got_continuation = opcode == OP_CODE_CONTINUATION;
        if got_continuation != self.expecting_to_handle_continuation {
            let (message, reason) = if got_continuation {
                (
                    "Received unexpected continuation frame.",
                    "Unexpected continuation",
                )
            } else {
                (
                    "Received start of new message but previous message is unfinished.",
                    "Previous data frame unfinished",
                )
            };
            return self.fail_channel(Broken {
                code: PROTOCOL_ERROR,
                reason,
                message: message.to_owned(),
            });
        }
        self.expecting_to_handle_continuation = !is_final;
        // A message whose first frame was empty is told from its second on, by the message's own kind.
        let opcode_to_send = if !got_continuation || self.initial_frame_forwarded {
            opcode
        } else if self.receiving_text_message {
            OP_CODE_TEXT
        } else {
            OP_CODE_BINARY
        };
        if opcode == OP_CODE_TEXT || (got_continuation && self.receiving_text_message) {
            if !self.incoming_utf8_validator.add_bytes(&payload, is_final) {
                return self.fail_channel(Broken {
                    code: PROTOCOL_ERROR,
                    reason: "Invalid UTF-8 in text frame",
                    message: "Could not decode a text frame as UTF-8.".to_owned(),
                });
            }
            self.receiving_text_message = !is_final;
        }
        if payload.is_empty() && !is_final {
            return Ok(());
        }
        self.initial_frame_forwarded = !is_final;
        self.unread += payload.len();
        self.events.push(ChannelEvent::DataFrame {
            is_final,
            opcode: opcode_to_send,
            payload,
        });
        Ok(())
    }

    fn handle_close_frame(&mut self, close: CloseFrame) -> ChannelState {
        match self.state {
            State::Connected => {
                self.received_close = Some(close);
                // The reader has the messages before it learns of the closing.
                if self.has_pending_data_frames() {
                    return Ok(());
                }
                self.respond_to_closing_handshake()
            }
            State::SendClosed => {
                self.state = State::CloseWait;
                self.close_timer.stop();
                self.start_close_timer(UNDERLYING_CONNECTION_CLOSE_TIMEOUT);
                self.received_close = Some(close);
                Ok(())
            }
            state => {
                unreachable!("a close frame is handled while the channel reads, not {state:?}")
            }
        }
    }

    fn respond_to_closing_handshake(&mut self) -> ChannelState {
        let close = self
            .received_close
            .clone()
            .expect("the server's close frame is what is answered");
        debug_assert_eq!(self.state, State::Connected, "a close is answered once");
        self.state = State::RecvClosed;
        self.send_close(close.code, &close.reason)?;
        self.state = State::CloseWait;
        self.start_close_timer(UNDERLYING_CONNECTION_CLOSE_TIMEOUT);
        self.events.push(ChannelEvent::ClosingHandshake);
        Ok(())
    }

    fn send_close(&mut self, code: u16, reason: &str) -> ChannelState {
        let mut payload = Vec::new();
        if code != NO_STATUS_RECEIVED {
            payload.extend_from_slice(&code.to_be_bytes());
            payload.extend_from_slice(reason.as_bytes());
        }
        self.send_frame_internal(WebSocketFrame::new(OP_CODE_CLOSE, true, payload))
    }

    fn fail_channel(&mut self, why: Broken) -> ChannelState {
        if self.state == State::Connected {
            self.send_close(why.code, why.reason)?;
        }
        self.end();
        self.events.push(ChannelEvent::FailChannel {
            message: why.message,
        });
        Err(Deleted)
    }
}
