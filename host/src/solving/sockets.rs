//! The WebSockets of a page's visit, between its renderer and the network process: each side has room for `CAPACITY` bytes of the other's,
//! so nothing of a message waits here. The solver opens none and hears what the visit's brought (replay.rs).

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use apiclient_messages::sockets::{Hears, Says};
use apiclient_messages::{Bytes, Request, Str, ToRenderer};
use apiclient_net::NetProcess;
use apiclient_net::web_socket::{CAPACITY, FromSocket, MessageType};
use apiclient_renderer::Asked;

const _: () = assert!(CAPACITY == apiclient_messages::sockets::CAPACITY);

pub struct Socket {
    pub asked: Box<Asked>,
    /// Its place among the visit's requests, and when it was asked for.
    pub place: usize,
    pub since: Instant,
    pub is_open: bool,
    /// Whether the last piece from the page, and from the server, was not a message's last; and whether that is a text.
    is_sending: bool,
    comes: Option<bool>,
}

impl Socket {
    pub fn new(asked: Box<Asked>, place: usize, since: Instant) -> Socket {
        Socket {
            asked,
            place,
            since,
            is_open: false,
            is_sending: false,
            comes: None,
        }
    }

    /// Does with the network process's socket what the page says, but for `Drops`.
    pub fn does(&mut self, net: &mut NetProcess, id: u64, says: Says) {
        match says {
            Says::Piece {
                is_text,
                bytes,
                last,
            } => {
                let kind = match is_text {
                    _ if self.is_sending => MessageType::Continuation,
                    true => MessageType::Text,
                    false => MessageType::Binary,
                };
                self.is_sending = !last;
                net.send_on_socket(id, kind, last, bytes.to_vec());
            }
            Says::Read { bytes } => net.socket_taken(id, bytes.into()),
            Says::Closes { code, reason } => {
                // RFC 6455 §7.4.1: 1005 stands for a close frame without a code.
                let code = code.and_then(|code| u16::try_from(code).ok());
                net.close_socket(id, code.unwrap_or(1005), reason.to_string());
            }
            Says::Drops => unreachable!("who drops it has it no more"),
        }
    }

    /// What the renderer is told of what came of it.
    pub fn hears(&mut self, event: FromSocket) -> Vec<Hears> {
        let hears = match event {
            FromSocket::Opened {
                protocol,
                extensions,
                ..
            } => match (Str::new(protocol), Str::new(extensions)) {
                (Some(protocol), Some(extensions)) => Hears::Opened {
                    protocol,
                    extensions,
                },
                _ => Hears::Failed,
            },
            FromSocket::Frame {
                kind,
                is_final,
                bytes,
            } => {
                let is_text = match kind {
                    MessageType::Continuation => self.comes.unwrap_or_default(),
                    kind => kind == MessageType::Text,
                };
                self.comes = (!is_final).then_some(is_text);
                let count = bytes.len().div_ceil(ToRenderer::BODY).max(1);
                let piece = |at: usize| {
                    let from = at * ToRenderer::BODY;
                    let piece = &bytes[from..bytes.len().min(from + ToRenderer::BODY)];
                    Hears::Piece {
                        is_text,
                        bytes: Bytes::new(piece).expect("it is no longer"),
                        last: is_final && at + 1 == count,
                    }
                };
                return (0..count).map(piece).collect();
            }
            FromSocket::Read { bytes } => Hears::Read {
                bytes: u32::try_from(bytes).expect("no more was sent"),
            },
            FromSocket::Closing => Hears::Closing,
            FromSocket::Dropped {
                was_clean,
                code,
                reason,
            } => Hears::Closed {
                is_clean: was_clean,
                code: code.into(),
                reason: Str::cut(&reason),
            },
            FromSocket::Failed { .. } => Hears::Failed,
        };
        vec![hears]
    }
}

/// The sockets of one renderer, by the network process's ids, and services/network/websocket_throttler.cc's
/// WebSocketPerProcessThrottler over their handshakes, by which a page that opens many has each wait for longer.
#[derive(Default)]
pub struct Sockets {
    pub all: BTreeMap<u64, Socket>,
    /// The requests whose handshakes did not leave yet, and whether the page gave them up.
    pub asked: BTreeMap<Request, bool>,
    pending: u32,
    /// How many handshakes failed and succeeded, in the period before this one and in this.
    failed: [u32; 2],
    succeeded: [u32; 2],
    /// When this period began.
    period: Option<Instant>,
}

/// kMaxPendingWebSocketConnections.
const MOST_PENDING: u32 = 255;
/// How often WebSocketThrottler::OnTimer rolls the counts.
const PERIOD: Duration = Duration::from_mins(3);

impl Sockets {
    /// How long the next handshake waits, or none where too many are pending. `random`: any number.
    pub fn delay(&mut self, now: Instant, random: u64) -> Option<Duration> {
        let period = *self.period.get_or_insert(now);
        let passed = now.saturating_duration_since(period).as_secs() / PERIOD.as_secs();
        for _ in 0..passed.min(2) {
            for counts in [&mut self.failed, &mut self.succeeded] {
                *counts = [counts[1], 0];
            }
        }
        if passed > 0 {
            self.period = Some(now);
        }
        if self.pending >= MOST_PENDING {
            return None;
        }
        let [failed, succeeded] = [self.failed, self.succeeded].map(|of| of[0] + of[1]);
        let power = (self.pending + failed / (succeeded + 1)).min(16);
        let millis = (1000 + random % 4001) << power;
        self.pending += 1;
        Some(Duration::from_millis(millis / 65536))
    }

    /// A handshake is over.
    pub fn is_shaken(&mut self, is_success: bool) {
        self.pending -= 1;
        match is_success {
            true => self.succeeded[1] += 1,
            false => self.failed[1] += 1,
        }
    }

    /// The network process's id of the socket that this request opened.
    pub fn of(&self, request: Request) -> Option<u64> {
        let found = self.all.iter().find(|(_, of)| of.asked.request == request);
        found.map(|(id, _)| *id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_that_opens_many_waits_for_longer() {
        let now = Instant::now();
        let mut sockets = Sockets::default();
        let millis = |sockets: &mut Sockets, now| sockets.delay(now, 4000).map(|of| of.as_millis());
        assert_eq!(millis(&mut sockets, now), Some(0));
        for _ in 1..16 {
            sockets.delay(now, 0);
        }
        assert_eq!(millis(&mut sockets, now), Some(5000));
        while millis(&mut sockets, now).is_some() {}
        assert_eq!(sockets.pending, MOST_PENDING);
        for _ in 0..MOST_PENDING {
            sockets.is_shaken(false);
        }
        assert_eq!(millis(&mut sockets, now + PERIOD), Some(5000));
        sockets.is_shaken(true);
        assert_eq!(millis(&mut sockets, now + 3 * PERIOD), Some(0));
    }
}
