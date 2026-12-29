//! The network service's WebSocket for one of the zone's, as services/network/websocket.cc sits over //net: its opening
//! handshake, then its channel, whose frames cross to the zone within the room web_socket.rs counts.

use std::collections::VecDeque;
use std::rc::Rc;

use crate::connected::Reach;
use apiclient_net::web_socket::{FromSocket, MessageType, Open, ToSocket};
use apiclient_net_stack::base::single_thread_task_runner::SingleThreadTaskRunner;
use apiclient_net_stack::http::http_request_headers::HttpRequestHeaders;
use apiclient_net_stack::http::http_request_info::HttpRequestInfo;
use apiclient_net_stack::socket::transport_client_socket_pool::Pool;
use apiclient_net_stack::websockets::websocket_channel::{ChannelEvent, WebSocketChannel};
use apiclient_net_stack::websockets::websocket_handshake_stream_base::WebSocketHandshakeStreamCreateHelper;
use apiclient_net_stack::websockets::websocket_stream::WebSocketStreamRequest;
use url::Url;

enum State {
    Connecting(WebSocketStreamRequest),
    Open(Rc<WebSocketChannel>),
    /// Its last event was told.
    Ended,
}

/// What the zone asked to be sent and the channel has not been given yet (pending_send_data_frames_ and
/// pending_start_closing_handshake_).
enum Pending {
    Frame(MessageType, bool, Vec<u8>),
    Close(u16, String),
}

pub struct WebSocket {
    state: State,
    reach: Reach,
    pending: VecDeque<Pending>,
    /// blocked_on_websocket_channel_: a frame was given to the channel and is not handed to the connection yet.
    is_blocked: bool,
}

impl WebSocket {
    /// Starts the opening handshake of WebSocket `id`.
    pub fn start(
        pool: &Rc<Pool>,
        task_runner: &Rc<SingleThreadTaskRunner>,
        id: u64,
        open: &Open,
    ) -> Self {
        let mut extra_headers = HttpRequestHeaders::new();
        for h in &open.headers {
            extra_headers.set_header(&h.name, &h.value);
        }
        extra_headers.set_header(b"Connection", b"Upgrade");
        let protocols = open
            .protocols
            .iter()
            .map(|p| p.as_bytes().to_vec())
            .collect();
        let url = Url::parse(&open.url, None).expect("the zone sends an address that it parsed");
        let info = HttpRequestInfo {
            method: b"GET".to_vec(),
            extra_headers,
            privacy_mode: open.privacy_mode,
            websocket: Some(WebSocketHandshakeStreamCreateHelper::new(protocols)),
            ..HttpRequestInfo::new(url)
        };
        let proxy = apiclient_net::proxy::proxy_chain(open.proxy.as_deref());
        let reach = Reach::new(open.spaces);
        Self {
            state: State::Connecting(WebSocketStreamRequest::start(
                pool,
                task_runner,
                id,
                &open.partition,
                info,
                proxy,
                reach.callback(),
            )),
            reach,
            pending: VecDeque::new(),
            is_blocked: false,
        }
    }

    pub fn reach(&self) -> &Reach {
        &self.reach
    }

    /// The zone's `message`, but for its Open and its Drop.
    pub fn on_message(&mut self, message: ToSocket) {
        match message {
            ToSocket::Frame {
                kind,
                is_final,
                bytes,
            } => self
                .pending
                .push_back(Pending::Frame(kind, is_final, bytes)),
            ToSocket::Close { code, reason } => {
                self.pending.push_back(Pending::Close(code, reason));
            }
            ToSocket::Taken { bytes } => {
                if let State::Open(channel) = &self.state {
                    channel.on_data_taken(bytes as usize);
                }
            }
            ToSocket::Open(_) | ToSocket::Drop => {
                unreachable!("the loop makes and drops a WebSocket")
            }
        }
    }

    /// Goes on as far as it can, telling the zone by `tell`. Whether it is over.
    pub fn run(
        &mut self,
        task_runner: &Rc<SingleThreadTaskRunner>,
        tell: &mut dyn FnMut(FromSocket),
    ) -> bool {
        if let State::Connecting(request) = &self.state
            && let Some(result) = request.take_result()
        {
            self.state = match result {
                Ok(upgraded) => {
                    let channel = WebSocketChannel::new(upgraded.stream, task_runner);
                    (upgraded.set_channel)(Rc::downgrade(&channel));
                    // The subprotocol is one of the asked, and the extensions are of ASCII tokens.
                    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
                    tell(FromSocket::Opened {
                        protocol: text(&upgraded.sub_protocol),
                        extensions: text(&upgraded.extensions),
                        cookies: upgraded.cookies,
                    });
                    channel.read_frames();
                    State::Open(channel)
                }
                Err(failure) => {
                    tell(FromSocket::Failed {
                        message: failure.message,
                    });
                    State::Ended
                }
            };
        }
        let State::Open(channel) = &self.state else {
            return matches!(self.state, State::Ended);
        };
        let channel = channel.clone();
        loop {
            for event in channel.take_events() {
                match event {
                    ChannelEvent::DataFrame {
                        is_final,
                        opcode,
                        payload,
                    } => {
                        let kind = MessageType::of(opcode).expect("a data frame's opcode");
                        tell(FromSocket::Frame {
                            kind,
                            is_final,
                            bytes: payload,
                        });
                    }
                    ChannelEvent::SendDataFrameDone => self.is_blocked = false,
                    ChannelEvent::ClosingHandshake => tell(FromSocket::Closing),
                    ChannelEvent::DropChannel {
                        was_clean,
                        code,
                        reason,
                    } => {
                        tell(FromSocket::Dropped {
                            was_clean,
                            code,
                            reason,
                        });
                        self.state = State::Ended;
                        return true;
                    }
                    ChannelEvent::FailChannel { message } => {
                        tell(FromSocket::Failed { message });
                        self.state = State::Ended;
                        return true;
                    }
                }
            }
            if self.is_blocked {
                return false;
            }
            match self.pending.pop_front() {
                None => return false,
                Some(Pending::Frame(kind, is_final, bytes)) => {
                    tell(FromSocket::Read {
                        bytes: bytes.len() as u64,
                    });
                    self.is_blocked = true;
                    channel.send_frame(is_final, kind.opcode(), bytes);
                    // A frame sent once the connection is closing goes nowhere, and no event answers it.
                    if channel.is_closing() {
                        self.is_blocked = false;
                    }
                }
                Some(Pending::Close(code, reason)) => {
                    channel.start_closing_handshake(code, &reason)
                }
            }
        }
    }

    /// The zone dropped it.
    pub fn cancel(self) {
        match self.state {
            State::Connecting(request) => request.cancel(),
            State::Open(channel) => channel.close(),
            State::Ended => {}
        }
    }
}
