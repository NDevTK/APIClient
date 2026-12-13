//! The network process protocol, version 5: one frame per message over a pipe, a u32 little-endian payload
//! length and the payload. A payload is the magic `ACNP`, the version as a u16, a kind byte and the kind's
//! fields; an integer is little-endian, and a byte string is its u64 length and its bytes. Every Send is
//! answered by exactly one Reply or Error carrying its id; sends are answered as their transfers end, in any
//! order, so several are out at once. While a send is out the process may ask a Connect for it, each answered
//! by one Connected, which hands it a socket the zone connected (apiclient_sandbox::socket), and it states once,
//! before the answer, when every byte of the send's request is written (Written).
//!
//! Each side refuses a frame that does not decode to exactly one well-formed message. The process asserts on
//! the zone's frames, which this codebase computed; the zone refuses the process's frames as input, since the
//! process parses every server's bytes and may be compromised.

use crate::{Header, Protocol, Reply, Request, SendError};

const MAGIC: &[u8; 4] = b"ACNP";
pub const VERSION: u16 = 5;

/// The largest payload either side writes or reads; a reply body above it is a network error.
pub const MAX_PAYLOAD: usize = 1 << 30;

/// A message from the zone to the network process.
#[derive(Debug, PartialEq, Eq)]
pub enum ToProcess {
    /// Sends `request` in the partition `partition` (the top-level site its connections belong to), its
    /// connections made through `proxy` (curl's CURLOPT_PROXY spelling) or straight to the URL's host; `peer`
    /// is the `host:port` (IPv6 bracketed) those connections reach, the proxy's or the URL's.
    Send {
        id: u64,
        partition: String,
        request: Request,
        proxy: Option<String>,
        peer: String,
    },
    /// The answer to the Connect for send `id`: the bytes of the connected socket's hand-off, whose socket
    /// arrives beside them, or why the zone made no connection.
    Connected {
        id: u64,
        socket: Result<Vec<u8>, String>,
    },
}

/// A message from the network process to the zone.
#[derive(Debug, PartialEq, Eq)]
pub enum FromProcess {
    Reply {
        id: u64,
        reply: Reply,
    },
    Error {
        id: u64,
        error: SendError,
    },
    /// Send `id` needs a new connection: the zone connects one to the peer it decided for that send.
    Connect {
        id: u64,
    },
    /// Every byte of send `id`'s request, its head and its body, has been handed to the connection's transport,
    /// so nothing of it remains for the process to send but what the transport holds. At most once per send,
    /// before its Reply or Error; a send that ends before all of it was written has none.
    Written {
        id: u64,
    },
}

const SEND: u8 = 1;
const CONNECTED: u8 = 2;
const REPLY: u8 = 0x81;
const ERROR: u8 = 0x82;
const CONNECT: u8 = 0x83;
const WRITTEN: u8 = 0x84;

struct Writer(Vec<u8>);

impl Writer {
    fn new(kind: u8) -> Writer {
        let mut w = Writer(Vec::new());
        w.0.extend_from_slice(MAGIC);
        w.0.extend_from_slice(&VERSION.to_le_bytes());
        w.0.push(kind);
        w
    }
    fn u8(&mut self, v: u8) {
        self.0.push(v);
    }
    fn u16(&mut self, v: u16) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn u64(&mut self, v: u64) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn bytes(&mut self, v: &[u8]) {
        self.u64(v.len() as u64);
        self.0.extend_from_slice(v);
    }
    fn headers(&mut self, hs: &[Header]) {
        self.u64(hs.len() as u64);
        for h in hs {
            self.bytes(&h.name);
            self.bytes(&h.value);
        }
    }
    /// The frame: the payload behind its length.
    fn frame(self) -> Vec<u8> {
        assert!(
            self.0.len() <= MAX_PAYLOAD,
            "a network process message of {} bytes is over the protocol's limit",
            self.0.len()
        );
        let mut f = (self.0.len() as u32).to_le_bytes().to_vec();
        f.extend(self.0);
        f
    }
}

/// Why a payload did not decode.
#[derive(Debug, PartialEq, Eq)]
pub struct Malformed(pub String);

struct Reader<'a> {
    b: &'a [u8],
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], Malformed> {
        if self.b.len() < n {
            return Err(Malformed(format!(
                "the payload ends {} bytes short",
                n - self.b.len()
            )));
        }
        let (head, rest) = self.b.split_at(n);
        self.b = rest;
        Ok(head)
    }
    fn u8(&mut self) -> Result<u8, Malformed> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Result<u16, Malformed> {
        Ok(u16::from_le_bytes(
            self.take(2)?.try_into().expect("two bytes"),
        ))
    }
    fn u64(&mut self) -> Result<u64, Malformed> {
        Ok(u64::from_le_bytes(
            self.take(8)?.try_into().expect("eight bytes"),
        ))
    }
    fn bytes(&mut self) -> Result<Vec<u8>, Malformed> {
        let n = self.u64()?;
        let n = usize::try_from(n).map_err(|_| Malformed(format!("a byte string of {n} bytes")))?;
        Ok(self.take(n)?.to_vec())
    }
    fn string(&mut self) -> Result<String, Malformed> {
        String::from_utf8(self.bytes()?)
            .map_err(|_| Malformed("a string field is not UTF-8".to_owned()))
    }
    fn headers(&mut self) -> Result<Vec<Header>, Malformed> {
        let n = self.u64()?;
        // Each header is at least its two 8-byte lengths, which bounds a count before anything is allocated.
        if n > (self.b.len() / 16) as u64 {
            return Err(Malformed(format!("{n} headers in {} bytes", self.b.len())));
        }
        (0..n)
            .map(|_| {
                Ok(Header {
                    name: self.bytes()?,
                    value: self.bytes()?,
                })
            })
            .collect()
    }
    /// The magic, the version and the kind byte.
    fn open(b: &'a [u8]) -> Result<(Reader<'a>, u8), Malformed> {
        let mut r = Reader { b };
        if r.take(4)? != MAGIC {
            return Err(Malformed("no ACNP magic".to_owned()));
        }
        let v = r.u16()?;
        if v != VERSION {
            return Err(Malformed(format!(
                "protocol version {v}, where this side speaks {VERSION}"
            )));
        }
        let kind = r.u8()?;
        Ok((r, kind))
    }
    fn end(self) -> Result<(), Malformed> {
        if self.b.is_empty() {
            Ok(())
        } else {
            Err(Malformed(format!(
                "{} bytes follow the message",
                self.b.len()
            )))
        }
    }
}

impl ToProcess {
    pub fn encode(&self) -> Vec<u8> {
        match self {
            ToProcess::Send {
                id,
                partition,
                request: r,
                proxy,
                peer,
            } => {
                let mut w = Writer::new(SEND);
                w.u64(*id);
                w.bytes(partition.as_bytes());
                match proxy {
                    Some(p) => {
                        w.u8(1);
                        w.bytes(p.as_bytes());
                    }
                    None => w.u8(0),
                }
                w.bytes(peer.as_bytes());
                w.bytes(r.method.as_bytes());
                w.bytes(r.url.as_bytes());
                w.headers(&r.headers);
                match &r.body {
                    Some(b) => {
                        w.u8(1);
                        w.bytes(b);
                    }
                    None => w.u8(0),
                }
                w.u16(r.priority_weight);
                w.frame()
            }
            ToProcess::Connected { id, socket } => {
                let mut w = Writer::new(CONNECTED);
                w.u64(*id);
                match socket {
                    Ok(b) => {
                        w.u8(1);
                        w.bytes(b);
                    }
                    Err(why) => {
                        w.u8(0);
                        w.bytes(why.as_bytes());
                    }
                }
                w.frame()
            }
        }
    }

    pub fn decode(payload: &[u8]) -> Result<ToProcess, Malformed> {
        let (mut r, kind) = Reader::open(payload)?;
        let m = match kind {
            SEND => {
                let id = r.u64()?;
                let partition = r.string()?;
                let proxy = match r.u8()? {
                    0 => None,
                    1 => Some(r.string()?),
                    b => return Err(Malformed(format!("a proxy flag of {b}"))),
                };
                let peer = r.string()?;
                let method = r.string()?;
                let url = r.string()?;
                let headers = r.headers()?;
                let body = match r.u8()? {
                    0 => None,
                    1 => Some(r.bytes()?),
                    b => return Err(Malformed(format!("a body flag of {b}"))),
                };
                let priority_weight = r.u16()?;
                ToProcess::Send {
                    id,
                    partition,
                    request: Request {
                        method,
                        url,
                        headers,
                        body,
                        priority_weight,
                    },
                    proxy,
                    peer,
                }
            }
            CONNECTED => ToProcess::Connected {
                id: r.u64()?,
                socket: match r.u8()? {
                    1 => Ok(r.bytes()?),
                    0 => Err(r.string()?),
                    b => return Err(Malformed(format!("a connection flag of {b}"))),
                },
            },
            k => return Err(Malformed(format!("zone message kind {k:#x}"))),
        };
        r.end()?;
        Ok(m)
    }
}

impl FromProcess {
    pub fn id(&self) -> u64 {
        match self {
            FromProcess::Reply { id, .. }
            | FromProcess::Error { id, .. }
            | FromProcess::Connect { id }
            | FromProcess::Written { id } => *id,
        }
    }

    pub fn encode(&self) -> Vec<u8> {
        match self {
            FromProcess::Reply { id, reply } => {
                let mut w = Writer::new(REPLY);
                w.u64(*id);
                w.u16(reply.status);
                w.u8(match reply.protocol {
                    Protocol::Http10 => 0,
                    Protocol::Http11 => 1,
                    Protocol::H2 => 2,
                });
                w.headers(&reply.headers);
                w.headers(&reply.trailers);
                w.bytes(&reply.body);
                w.frame()
            }
            FromProcess::Error { id, error } => {
                let mut w = Writer::new(ERROR);
                w.u64(*id);
                let (k, why) = match error {
                    SendError::Refused(why) => (1, why),
                    SendError::Network(why) => (2, why),
                };
                w.u8(k);
                w.bytes(why.as_bytes());
                w.frame()
            }
            FromProcess::Connect { id } => {
                let mut w = Writer::new(CONNECT);
                w.u64(*id);
                w.frame()
            }
            FromProcess::Written { id } => {
                let mut w = Writer::new(WRITTEN);
                w.u64(*id);
                w.frame()
            }
        }
    }

    pub fn decode(payload: &[u8]) -> Result<FromProcess, Malformed> {
        let (mut r, kind) = Reader::open(payload)?;
        let m = match kind {
            REPLY => {
                let id = r.u64()?;
                let status = r.u16()?;
                if !(100..=999).contains(&status) {
                    return Err(Malformed(format!("a status of {status}")));
                }
                let protocol = match r.u8()? {
                    0 => Protocol::Http10,
                    1 => Protocol::Http11,
                    2 => Protocol::H2,
                    p => return Err(Malformed(format!("protocol {p}"))),
                };
                let headers = r.headers()?;
                let trailers = r.headers()?;
                let body = r.bytes()?;
                FromProcess::Reply {
                    id,
                    reply: Reply {
                        status,
                        protocol,
                        headers,
                        trailers,
                        body,
                    },
                }
            }
            ERROR => {
                let id = r.u64()?;
                let k = r.u8()?;
                let why = r.string()?;
                let error = match k {
                    1 => SendError::Refused(why),
                    2 => SendError::Network(why),
                    k => return Err(Malformed(format!("error kind {k}"))),
                };
                FromProcess::Error { id, error }
            }
            CONNECT => FromProcess::Connect { id: r.u64()? },
            WRITTEN => FromProcess::Written { id: r.u64()? },
            k => return Err(Malformed(format!("process message kind {k:#x}"))),
        };
        r.end()?;
        Ok(m)
    }
}

/// The framing: a u32 length (apiclient_sandbox::frame).
pub const LEN_BYTES: usize = 4;

/// A reader of either side's frames, as they arrive or from a stream.
pub fn frames() -> apiclient_sandbox::frame::FrameBuffer {
    apiclient_sandbox::frame::FrameBuffer::new(LEN_BYTES, MAX_PAYLOAD as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn payload(frame: &[u8]) -> &[u8] {
        assert_eq!(
            u32::from_le_bytes(frame[..4].try_into().unwrap()) as usize,
            frame.len() - 4
        );
        &frame[4..]
    }

    #[test]
    fn round_trips() {
        let h = |n: &str, v: &str| Header {
            name: n.into(),
            value: v.into(),
        };
        let to = [
            ToProcess::Send {
                id: 7,
                partition: "https://example.com".into(),
                request: Request {
                    method: "POST".into(),
                    url: "https://example.com/a".into(),
                    headers: vec![h("content-type", "text/plain"), h("x-empty", "")],
                    body: Some(b"\0body".to_vec()),
                    priority_weight: 220,
                },
                proxy: Some("http://127.0.0.1:3128".into()),
                peer: "127.0.0.1:3128".into(),
            },
            ToProcess::Connected {
                id: 7,
                socket: Ok(vec![]),
            },
            ToProcess::Connected {
                id: 8,
                socket: Err("refused".into()),
            },
        ];
        for m in to {
            assert_eq!(ToProcess::decode(payload(&m.encode())), Ok(m));
        }
        let from = [
            FromProcess::Reply {
                id: 7,
                reply: Reply {
                    status: 200,
                    protocol: Protocol::H2,
                    headers: vec![h("set-cookie", "a=1")],
                    trailers: vec![],
                    body: vec![0, 1, 2],
                },
            },
            FromProcess::Error {
                id: 9,
                error: SendError::Network("reset".into()),
            },
            FromProcess::Connect { id: 8 },
            FromProcess::Written { id: 8 },
        ];
        for m in from {
            assert_eq!(FromProcess::decode(payload(&m.encode())), Ok(m));
        }
    }

    /// Truncation at every length, a trailing byte, another version and an unknown kind are each refused.
    #[test]
    fn refusals() {
        let m = FromProcess::Reply {
            id: 1,
            reply: Reply {
                status: 204,
                protocol: Protocol::Http11,
                headers: vec![],
                trailers: vec![],
                body: vec![],
            },
        };
        let p = m.encode()[4..].to_vec();
        for n in 0..p.len() {
            assert!(
                FromProcess::decode(&p[..n]).is_err(),
                "a payload cut to {n} bytes decoded"
            );
        }
        let mut longer = p.clone();
        longer.push(0);
        assert!(FromProcess::decode(&longer).is_err());
        let mut other = p.clone();
        other[4] = 1;
        assert!(FromProcess::decode(&other).is_err());
        let mut kind = p;
        kind[6] = 0x99;
        assert!(FromProcess::decode(&kind).is_err());
        assert!(
            ToProcess::decode(&m.encode()[4..]).is_err(),
            "a process message decoded as a zone message"
        );
    }
}
