//! A WebSocket's part of the network process protocol: what the zone asks of one and what it is told of it, as
//! Chromium's network.mojom.WebSocket, WebSocketHandshakeClient and WebSocketClient divide it, with the data pipes'
//! bytes in the messages and their room counted on both sides.

use crate::address_space::Spaces;
use crate::protocol::{Malformed, Reader, Writer};
use crate::{Header, PrivacyMode};

/// The bytes that may be on their way in one direction (kReceiveDataPipeCapacity): the zone sends none past what the
/// process has read (`FromSocket::Read`), and the process reads the connection no further once the zone has taken that
/// much less than it was told (`ToSocket::Taken`).
pub const CAPACITY: usize = 131_000;

/// WebSocketMessageType, and a message's later pieces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MessageType {
    Continuation,
    Text,
    Binary,
}

impl MessageType {
    /// RFC 6455 §5.2's opcode.
    pub fn opcode(self) -> u8 {
        self as u8
    }

    /// The type of a data frame's `opcode`.
    pub fn of(opcode: u8) -> Option<Self> {
        [Self::Continuation, Self::Text, Self::Binary]
            .get(usize::from(opcode))
            .copied()
    }
}

/// CreateWebSocket's arguments as the zone computed them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Open {
    pub partition: String,
    pub privacy_mode: PrivacyMode,
    /// A ws or wss URL.
    pub url: String,
    /// The handshake's fields in their order, but for Host and Connection and for the key, the subprotocols and the
    /// extensions, which are the process's.
    pub headers: Vec<Header>,
    pub protocols: Vec<String>,
    pub proxy: Option<String>,
    /// See `ToProcess::Send`.
    pub spaces: Spaces,
}

/// From the zone, of the WebSocket whose `Open` its id names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ToSocket {
    Open(Open),
    /// The next piece of a message, of at most CAPACITY bytes, the last with `is_final`.
    Frame {
        kind: MessageType,
        is_final: bool,
        bytes: Vec<u8>,
    },
    /// StartClosingHandshake, after the messages before it.
    Close {
        code: u16,
        reason: String,
    },
    /// The zone has taken this many bytes of the frames it was told.
    Taken {
        bytes: u64,
    },
    /// The page is gone: the connection ends as it stands, and nothing more is told of it.
    Drop,
}

/// From the process. `Failed` and `Dropped` are each the last.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FromSocket {
    /// OnConnectionEstablished.
    Opened {
        protocol: String,
        extensions: String,
        /// The values of the answer's `Set-Cookie` fields, which are the zone's to store.
        cookies: Vec<Vec<u8>>,
    },
    /// OnDataFrame.
    Frame {
        kind: MessageType,
        is_final: bool,
        bytes: Vec<u8>,
    },
    /// The process has read this many bytes of the frames it was sent.
    Read { bytes: u64 },
    /// OnClosingHandshake: the server began the closing handshake.
    Closing,
    /// OnDropChannel.
    Dropped {
        was_clean: bool,
        code: u16,
        reason: String,
    },
    /// OnFailure, or the channel's failure: Chrome's message for the console.
    Failed { message: String },
}

const OPEN: u8 = 0;
const FRAME: u8 = 1;
const CLOSE: u8 = 2;
const TAKEN: u8 = 3;
const DROP: u8 = 4;
const CLOSING: u8 = 5;

fn write_frame(w: &mut Writer, kind: MessageType, is_final: bool, bytes: &[u8]) {
    w.u8(FRAME);
    w.u8(kind as u8);
    w.u8(u8::from(is_final));
    w.bytes(bytes);
}

fn read_frame(r: &mut Reader<'_>) -> Result<(MessageType, bool, Vec<u8>), Malformed> {
    let kind = r.u8()?;
    let kind =
        MessageType::of(kind).ok_or_else(|| Malformed(format!("a message type of {kind}")))?;
    let is_final = r.flag("a frame's end")?;
    let bytes = r.bytes()?;
    if bytes.len() > CAPACITY {
        return Err(Malformed(format!("a frame of {} bytes", bytes.len())));
    }
    Ok((kind, is_final, bytes))
}

impl ToSocket {
    pub(crate) fn write(&self, w: &mut Writer) {
        match self {
            Self::Open(open) => {
                w.u8(OPEN);
                w.bytes(open.partition.as_bytes());
                w.u8(open.privacy_mode as u8);
                w.bytes(open.url.as_bytes());
                w.headers(&open.headers);
                w.u64(open.protocols.len() as u64);
                for protocol in &open.protocols {
                    w.bytes(protocol.as_bytes());
                }
                w.optional_bytes(open.proxy.as_deref().map(str::as_bytes));
                w.u8(open.spaces.bits());
            }
            Self::Frame {
                kind,
                is_final,
                bytes,
            } => write_frame(w, *kind, *is_final, bytes),
            Self::Close { code, reason } => {
                w.u8(CLOSE);
                w.u16(*code);
                w.bytes(reason.as_bytes());
            }
            Self::Taken { bytes } => {
                w.u8(TAKEN);
                w.u64(*bytes);
            }
            Self::Drop => w.u8(DROP),
        }
    }

    pub(crate) fn read(r: &mut Reader<'_>) -> Result<Self, Malformed> {
        Ok(match r.u8()? {
            OPEN => Self::Open(Open {
                partition: r.string()?,
                privacy_mode: r.privacy_mode()?,
                url: r.string()?,
                headers: r.headers()?,
                protocols: {
                    let n = r.u64()?;
                    (0..n).map(|_| r.string()).collect::<Result<_, _>>()?
                },
                proxy: r
                    .optional_bytes("a proxy")?
                    .map(|p| {
                        String::from_utf8(p)
                            .map_err(|_| Malformed("a proxy is not UTF-8".to_owned()))
                    })
                    .transpose()?,
                spaces: r.spaces()?,
            }),
            FRAME => {
                let (kind, is_final, bytes) = read_frame(r)?;
                Self::Frame {
                    kind,
                    is_final,
                    bytes,
                }
            }
            CLOSE => Self::Close {
                code: r.u16()?,
                reason: r.string()?,
            },
            TAKEN => Self::Taken { bytes: r.u64()? },
            DROP => Self::Drop,
            k => return Err(Malformed(format!("a WebSocket's message kind {k}"))),
        })
    }
}

impl FromSocket {
    pub(crate) fn write(&self, w: &mut Writer) {
        match self {
            Self::Opened {
                protocol,
                extensions,
                cookies,
            } => {
                w.u8(OPEN);
                w.bytes(protocol.as_bytes());
                w.bytes(extensions.as_bytes());
                w.u64(cookies.len() as u64);
                cookies.iter().for_each(|cookie| w.bytes(cookie));
            }
            Self::Frame {
                kind,
                is_final,
                bytes,
            } => write_frame(w, *kind, *is_final, bytes),
            Self::Read { bytes } => {
                w.u8(TAKEN);
                w.u64(*bytes);
            }
            Self::Closing => w.u8(CLOSING),
            Self::Dropped {
                was_clean,
                code,
                reason,
            } => {
                w.u8(CLOSE);
                w.u8(u8::from(*was_clean));
                w.u16(*code);
                w.bytes(reason.as_bytes());
            }
            Self::Failed { message } => {
                w.u8(DROP);
                w.bytes(message.as_bytes());
            }
        }
    }

    pub(crate) fn read(r: &mut Reader<'_>) -> Result<Self, Malformed> {
        Ok(match r.u8()? {
            OPEN => Self::Opened {
                protocol: r.string()?,
                extensions: r.string()?,
                cookies: {
                    let n = r.u64()?;
                    (0..n).map(|_| r.bytes()).collect::<Result<_, _>>()?
                },
            },
            FRAME => {
                let (kind, is_final, bytes) = read_frame(r)?;
                Self::Frame {
                    kind,
                    is_final,
                    bytes,
                }
            }
            TAKEN => Self::Read { bytes: r.u64()? },
            CLOSING => Self::Closing,
            CLOSE => Self::Dropped {
                was_clean: r.flag("a clean end")?,
                code: r.u16()?,
                reason: r.string()?,
            },
            DROP => Self::Failed {
                message: r.string()?,
            },
            k => return Err(Malformed(format!("a WebSocket's message kind {k}"))),
        })
    }
}

/// How far a WebSocket's connection is, as the zone holds the process to it.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Told {
    opened: bool,
    /// Bytes sent and not yet read, and bytes told and not yet taken.
    pub(crate) sent: u64,
    pub(crate) untaken: u64,
}

impl Told {
    /// Holds `event`, which is input, to what the process may say now.
    pub(crate) fn check(&mut self, event: &FromSocket) -> Result<(), String> {
        let refuse = |why: &str| Err(format!("the network process told of a WebSocket {why}"));
        match event {
            FromSocket::Opened { .. } if self.opened => return refuse("opened twice"),
            FromSocket::Opened { .. } => self.opened = true,
            FromSocket::Failed { .. } => {}
            _ if !self.opened => return refuse("before it opened"),
            FromSocket::Frame { bytes, .. } => {
                self.untaken += bytes.len() as u64;
                // A read ends past the room by what one read of the connection inflates to.
                if self.untaken > 4 * CAPACITY as u64 {
                    return refuse("more than its room");
                }
            }
            FromSocket::Read { bytes } => {
                self.sent = match self.sent.checked_sub(*bytes) {
                    Some(left) => left,
                    None => return refuse("reading more than it was sent"),
                };
            }
            FromSocket::Closing | FromSocket::Dropped { .. } => {}
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::{FromProcess, ToProcess};

    fn payload(framed: &[u8]) -> &[u8] {
        &framed[5..]
    }

    #[test]
    fn each_message_crosses() {
        let open = ToSocket::Open(Open {
            partition: "https://a.test".into(),
            privacy_mode: PrivacyMode::Disabled,
            url: "wss://a.test/s".into(),
            headers: vec![Header {
                name: b"Origin".to_vec(),
                value: b"https://a.test".to_vec(),
            }],
            protocols: vec!["a".into(), "b".into()],
            proxy: None,
            spaces: Spaces::from(crate::address_space::Space::Local),
        });
        let frame = || (MessageType::Text, true, b"x".to_vec());
        let (kind, is_final, bytes) = frame();
        for message in [
            open,
            ToSocket::Frame {
                kind,
                is_final,
                bytes,
            },
            ToSocket::Close {
                code: 1000,
                reason: "r".into(),
            },
            ToSocket::Taken { bytes: 7 },
            ToSocket::Drop,
        ] {
            let m = ToProcess::Socket { id: 3, message };
            assert_eq!(ToProcess::decode(payload(&m.encode())), Ok(m));
        }
        let (kind, is_final, bytes) = frame();
        for message in [
            FromSocket::Opened {
                protocol: "a".into(),
                extensions: "permessage-deflate".into(),
                cookies: vec![b"a=1".to_vec(), Vec::new()],
            },
            FromSocket::Frame {
                kind,
                is_final,
                bytes,
            },
            FromSocket::Read { bytes: 7 },
            FromSocket::Closing,
            FromSocket::Dropped {
                was_clean: true,
                code: 1000,
                reason: String::new(),
            },
            FromSocket::Failed {
                message: "m".into(),
            },
        ] {
            let m = FromProcess::Socket { id: 3, message };
            assert_eq!(FromProcess::decode(payload(&m.encode())), Ok(m));
        }
    }

    #[test]
    fn the_process_is_held_to_what_it_was_sent() {
        let mut told = Told::default();
        assert!(told.check(&FromSocket::Closing).is_err());
        let opened = FromSocket::Opened {
            protocol: String::new(),
            extensions: String::new(),
            cookies: Vec::new(),
        };
        assert!(told.check(&opened).is_ok());
        assert!(told.check(&opened).is_err());
        told.sent = 5;
        assert!(told.check(&FromSocket::Read { bytes: 5 }).is_ok());
        assert!(told.check(&FromSocket::Read { bytes: 1 }).is_err());
    }
}
