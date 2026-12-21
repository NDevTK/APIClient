//! The DNS socket process's protocol, version 1: the zone drives sockets it opened and the process alone reads and
//! writes (docs/net-stack-design.md §4 step 12). A frame is a u32 little-endian length and a message: the magic
//! `ACDS`, the version as a u16, a kind byte, the socket's id as a u64 and the kind's fields; an integer is
//! little-endian, and a message's last field, where it is bytes, runs to its end.
//!
//! One read and one write are out on a socket at a time. A Close drops the socket and its answers, so an answer for
//! an id the zone closed crossed it on the way. The process asserts on the zone's messages, and the zone reads the
//! process's as input.

/// The largest message either side writes: a DNS message over TCP is under 64 KiB.
pub const MAX_PAYLOAD: usize = 1 << 17;
/// The width of a frame's length.
pub const LEN_BYTES: usize = 4;
/// The longest message a Read asks for: RFC 1035 §4.2.2's two-octet length bounds it.
pub const MAX_READ: usize = 1 << 16;

const MAGIC: &[u8; 4] = b"ACDS";
const VERSION: u16 = 1;

const OPEN: u8 = 1;
const WRITE: u8 = 2;
const READ: u8 = 3;
const CLOSE: u8 = 4;
const WROTE: u8 = 0x81;
const DID_READ: u8 = 0x82;

/// What a handed socket is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SocketKind {
    Datagram,
    Stream,
}

/// A message from the zone. An Open's socket arrives beside its frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ToProcess {
    /// The connected socket `id`, `handed` being its hand-off's bytes (apiclient_sandbox::socket).
    Open {
        id: u64,
        kind: SocketKind,
        handed: Vec<u8>,
    },
    /// Writes `bytes`: one datagram, or the front of them on a stream. Wrote answers it.
    Write { id: u64, bytes: Vec<u8> },
    /// Reads at most `size` octets. DidRead answers it.
    Read { id: u64, size: u32 },
    /// Closes the socket; nothing out on it is answered.
    Close { id: u64 },
}

/// A message from the process.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FromProcess {
    /// The Write's result: the octets written, or a net error.
    Wrote { id: u64, rv: i32 },
    /// The Read's result: the octets read, none at a stream's end, or a net error.
    DidRead {
        id: u64,
        result: Result<Vec<u8>, i32>,
    },
}

/// A message that is not one of these.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Malformed(pub String);

fn frame(kind: u8, id: u64, fields: &[&[u8]]) -> Vec<u8> {
    let size = MAGIC.len() + 2 + 1 + 8 + fields.iter().map(|f| f.len()).sum::<usize>();
    assert!(size <= MAX_PAYLOAD, "a DNS socket message of {size} bytes");
    let mut out = Vec::with_capacity(LEN_BYTES + size);
    out.extend_from_slice(
        &u32::try_from(size)
            .expect("at most MAX_PAYLOAD")
            .to_le_bytes(),
    );
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&VERSION.to_le_bytes());
    out.push(kind);
    out.extend_from_slice(&id.to_le_bytes());
    for field in fields {
        out.extend_from_slice(field);
    }
    out
}

/// A payload's kind, id and fields.
fn open_payload(payload: &[u8]) -> Result<(u8, u64, &[u8]), Malformed> {
    let bad = |why: &str| Malformed(format!("{why} in a message of {} bytes", payload.len()));
    let rest = payload
        .strip_prefix(MAGIC)
        .and_then(|p| p.strip_prefix(&VERSION.to_le_bytes()))
        .ok_or_else(|| bad("no magic and version 1"))?;
    let (&kind, rest) = rest.split_first().ok_or_else(|| bad("no kind"))?;
    let (id, fields) = rest.split_first_chunk().ok_or_else(|| bad("no id"))?;
    Ok((kind, u64::from_le_bytes(*id), fields))
}

fn i32_field(fields: &[u8]) -> Result<(i32, &[u8]), Malformed> {
    let (value, rest) = fields
        .split_first_chunk()
        .ok_or_else(|| Malformed("a result cut short".to_owned()))?;
    Ok((i32::from_le_bytes(*value), rest))
}

impl ToProcess {
    pub fn encode(&self) -> Vec<u8> {
        match self {
            ToProcess::Open { id, kind, handed } => frame(
                OPEN,
                *id,
                &[&[u8::from(*kind == SocketKind::Stream)], handed],
            ),
            ToProcess::Write { id, bytes } => frame(WRITE, *id, &[bytes]),
            ToProcess::Read { id, size } => frame(READ, *id, &[&size.to_le_bytes()]),
            ToProcess::Close { id } => frame(CLOSE, *id, &[]),
        }
    }

    pub fn decode(payload: &[u8]) -> Result<Self, Malformed> {
        let (kind, id, fields) = open_payload(payload)?;
        Ok(match kind {
            OPEN => {
                let (kind, handed) = match fields {
                    [0, handed @ ..] => (SocketKind::Datagram, handed),
                    [1, handed @ ..] => (SocketKind::Stream, handed),
                    _ => return Err(Malformed("an Open of no socket kind".to_owned())),
                };
                ToProcess::Open {
                    id,
                    kind,
                    handed: handed.to_vec(),
                }
            }
            WRITE if !fields.is_empty() => ToProcess::Write {
                id,
                bytes: fields.to_vec(),
            },
            READ => match <[u8; 4]>::try_from(fields).map(u32::from_le_bytes) {
                Ok(size) if (1..=MAX_READ).contains(&(size as usize)) => {
                    ToProcess::Read { id, size }
                }
                _ => return Err(Malformed(format!("a Read of size {fields:?}"))),
            },
            CLOSE if fields.is_empty() => ToProcess::Close { id },
            _ => return Err(Malformed(format!("kind {kind} with these fields"))),
        })
    }
}

impl FromProcess {
    pub fn encode(&self) -> Vec<u8> {
        match self {
            FromProcess::Wrote { id, rv } => frame(WROTE, *id, &[&rv.to_le_bytes()]),
            FromProcess::DidRead {
                id,
                result: Ok(bytes),
            } => frame(DID_READ, *id, &[&0i32.to_le_bytes(), bytes]),
            FromProcess::DidRead {
                id,
                result: Err(error),
            } => {
                assert!(*error < 0, "a read's error {error} is no net error");
                frame(DID_READ, *id, &[&error.to_le_bytes()])
            }
        }
    }

    pub fn decode(payload: &[u8]) -> Result<Self, Malformed> {
        let (kind, id, fields) = open_payload(payload)?;
        let (rv, rest) = i32_field(fields)?;
        Ok(match kind {
            WROTE if rest.is_empty() => FromProcess::Wrote { id, rv },
            DID_READ if rv == 0 && rest.len() <= MAX_READ => FromProcess::DidRead {
                id,
                result: Ok(rest.to_vec()),
            },
            DID_READ if rv < 0 && rest.is_empty() => FromProcess::DidRead {
                id,
                result: Err(rv),
            },
            _ => {
                return Err(Malformed(format!(
                    "kind {kind} with the result {rv} and {} bytes",
                    rest.len()
                )));
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every message decodes to itself, and to nothing with an octet cut from its fixed part or its magic changed.
    #[test]
    fn messages_round_trip() {
        let to_process = [
            ToProcess::Open {
                id: 1,
                kind: SocketKind::Datagram,
                handed: Vec::new(),
            },
            ToProcess::Open {
                id: 2,
                kind: SocketKind::Stream,
                handed: vec![9; 3],
            },
            ToProcess::Write {
                id: 1,
                bytes: b"query".to_vec(),
            },
            ToProcess::Read { id: 1, size: 513 },
            ToProcess::Close { id: 1 },
        ];
        for m in to_process {
            let f = m.encode();
            let (length, payload) = f.split_first_chunk().unwrap();
            assert_eq!(u32::from_le_bytes(*length) as usize, payload.len());
            assert_eq!(ToProcess::decode(payload), Ok(m));
            assert!(ToProcess::decode(&payload[..14]).is_err());
            assert!(ToProcess::decode(&payload[1..]).is_err());
        }
        let from_process = [
            FromProcess::Wrote { id: 7, rv: 32 },
            FromProcess::Wrote { id: 7, rv: -101 },
            FromProcess::DidRead {
                id: 7,
                result: Ok(Vec::new()),
            },
            FromProcess::DidRead {
                id: 7,
                result: Ok(b"reply".to_vec()),
            },
            FromProcess::DidRead {
                id: 7,
                result: Err(-102),
            },
        ];
        for m in from_process {
            let f = m.encode();
            let payload = &f[LEN_BYTES..];
            assert_eq!(FromProcess::decode(payload), Ok(m));
            assert!(FromProcess::decode(&payload[..18]).is_err());
            assert!(FromProcess::decode(&payload[1..]).is_err());
        }
    }

    /// What the process may not state: a pending read, a read error with bytes, and a message of the other side.
    #[test]
    fn a_dishonest_process_is_refused() {
        for payload in [
            frame(DID_READ, 1, &[&1i32.to_le_bytes(), b"x"]),
            frame(DID_READ, 1, &[&(-1i32).to_le_bytes(), b"x"]),
            frame(DID_READ, 1, &[&0i32.to_le_bytes(), &vec![0; MAX_READ + 1]]),
            frame(WROTE, 1, &[&5i32.to_le_bytes(), b"x"]),
            ToProcess::Read { id: 1, size: 1 }.encode(),
        ] {
            assert!(FromProcess::decode(&payload[LEN_BYTES..]).is_err());
        }
    }
}
