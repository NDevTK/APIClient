//! The engine process protocol, version 2: the production ABI (engine/host/qjs_abi.h, as abi.rs calls it)
//! carried between the zone and one sandboxed engine process over a unix stream socket. A frame is a u64
//! little-endian payload length and the payload; a payload is the magic `ACEP`, the version as a u16, a kind
//! byte and the kind's fields, an integer little-endian and a byte string its u64 length and its bytes.
//!
//! The zone sends one call at a time and the process answers it with exactly one answer of the call's type,
//! after any number of `Output` events. The process sends nothing else and never asks the zone anything, so
//! a read another instance must answer is a notice the engine posts at the end of a step (qjs_host_notices)
//! and suspends on, never a blocking request on this channel. The process asserts on the zone's frames, which
//! this codebase computed; the zone refuses the process's frames as input, since the process runs page code.

use std::io::{ErrorKind, Read};

const MAGIC: &[u8; 4] = b"ACEP";
pub const VERSION: u16 = 2;

/// engine/build.mjs's WASM_ADDRESS_BYTES (the link's -sMAXIMUM_MEMORY). An answer is a copy of bytes in the
/// instance's memory, so its payload cannot exceed it; a larger length is malformed.
pub const ENGINE_HEAP_MAX: u64 = 262_144 * 65_536;
/// The largest payload the zone reads: an answer or an output record, with its framing fields.
pub const MAX_FROM_ENGINE: u64 = ENGINE_HEAP_MAX + 64;

/// The operands of qjs_init after the document, in the header's order (abi.rs's InitFacts).
pub const INIT_FACTS: usize = 18;

/// A message from the zone to the engine process.
#[derive(Debug, PartialEq, Eq)]
pub enum Call {
    /// The compiled module (wasmtime's serialization, made by the zone); answered by `Ready`.
    Module(Vec<u8>),
    Init {
        html: Vec<u8>,
        facts: Vec<Vec<u8>>,
    },
    Load,
    SetReferenced(bool),
    SetArrival(Vec<u8>),
    Begin {
        recipes: Vec<u8>,
        writer: Vec<u8>,
    },
    Step,
    Pending,
    HostRequests,
    HostNotices,
    Result,
    ResultNext,
    Teardown,
    SetAttackerSite(Vec<u8>),
    SetBinaryDigest(Vec<u8>),
    ReceiveCookies(Vec<u8>),
    /// qjs_request over a pending line's identity (abi.rs's RequestIdentity, in its order).
    Request([Vec<u8>; IDENTITY]),
    /// qjs_provide: the identity, `how`, `reach`, the reply record's JSON, and its body, None for a network
    /// error.
    Provide {
        identity: [Vec<u8>; IDENTITY],
        how: Vec<u8>,
        reach: Vec<u8>,
        reply: Vec<u8>,
        body: Option<Vec<u8>>,
    },
    /// qjs_decline: the pending line, verbatim, and the zone's reason.
    Decline {
        line: Vec<u8>,
        reason: Vec<u8>,
    },
    EmitPartial(bool),
}

/// The fields of a request's identity on a qjs_pending line (main.c's qjs_request and qjs_provide).
pub const IDENTITY: usize = 7;

/// What a call is answered with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnswerType {
    Ready,
    I32,
    Bytes,
    Unit,
}

impl Call {
    pub fn answer_type(&self) -> AnswerType {
        match self {
            Call::Module(_) => AnswerType::Ready,
            Call::Init { .. } | Call::Load | Call::Step => AnswerType::I32,
            Call::Pending
            | Call::HostRequests
            | Call::HostNotices
            | Call::Result
            | Call::ResultNext
            | Call::Request(_) => AnswerType::Bytes,
            Call::SetReferenced(_)
            | Call::SetArrival(_)
            | Call::Begin { .. }
            | Call::Teardown
            | Call::SetAttackerSite(_)
            | Call::SetBinaryDigest(_)
            | Call::ReceiveCookies(_)
            | Call::Provide { .. }
            | Call::Decline { .. }
            | Call::EmitPartial(_) => AnswerType::Unit,
        }
    }
}

/// A message from the engine process to the zone.
#[derive(Debug, PartialEq, Eq)]
pub enum Event {
    Ready,
    I32(i32),
    Bytes(Vec<u8>),
    Unit,
    /// Bytes the instance wrote to its stdout (1) or stderr (2), check.h's records among them.
    Output {
        stream: u8,
        bytes: Vec<u8>,
    },
}

impl Event {
    pub fn answer_type(&self) -> Option<AnswerType> {
        match self {
            Event::Ready => Some(AnswerType::Ready),
            Event::I32(_) => Some(AnswerType::I32),
            Event::Bytes(_) => Some(AnswerType::Bytes),
            Event::Unit => Some(AnswerType::Unit),
            Event::Output { .. } => None,
        }
    }
}

const MODULE: u8 = 1;
const INIT: u8 = 2;
const LOAD: u8 = 3;
const SET_REFERENCED: u8 = 4;
const SET_ARRIVAL: u8 = 5;
const BEGIN: u8 = 6;
const STEP: u8 = 7;
const PENDING: u8 = 8;
const HOST_REQUESTS: u8 = 9;
const HOST_NOTICES: u8 = 10;
const RESULT: u8 = 11;
const RESULT_NEXT: u8 = 12;
const TEARDOWN: u8 = 13;
const SET_ATTACKER_SITE: u8 = 14;
const SET_BINARY_DIGEST: u8 = 15;
const RECEIVE_COOKIES: u8 = 16;
const REQUEST: u8 = 17;
const PROVIDE: u8 = 18;
const DECLINE: u8 = 19;
const EMIT_PARTIAL: u8 = 20;
const READY: u8 = 0x81;
const ANSWER_I32: u8 = 0x82;
const ANSWER_BYTES: u8 = 0x83;
const ANSWER_UNIT: u8 = 0x84;
const OUTPUT: u8 = 0x85;

struct Writer(Vec<u8>);

impl Writer {
    fn new(kind: u8) -> Writer {
        let mut w = Writer(vec![0; 8]);
        w.0.extend_from_slice(MAGIC);
        w.0.extend_from_slice(&VERSION.to_le_bytes());
        w.0.push(kind);
        w
    }
    fn u8(&mut self, v: u8) {
        self.0.push(v);
    }
    fn u64(&mut self, v: u64) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn bytes(&mut self, v: &[u8]) {
        self.u64(v.len() as u64);
        self.0.extend_from_slice(v);
    }
    /// The frame: the payload behind its length, which `new` reserved.
    fn frame(mut self) -> Vec<u8> {
        let n = (self.0.len() - 8) as u64;
        self.0[..8].copy_from_slice(&n.to_le_bytes());
        self.0
    }
}

/// Why a frame was refused.
#[derive(Debug, PartialEq, Eq)]
pub struct Malformed(pub String);

struct Reader<'a> {
    b: &'a [u8],
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: u64) -> Result<&'a [u8], Malformed> {
        if (self.b.len() as u64) < n {
            return Err(Malformed(format!(
                "the payload ends {} bytes short",
                n - self.b.len() as u64
            )));
        }
        let (head, rest) = self.b.split_at(n as usize);
        self.b = rest;
        Ok(head)
    }
    fn u8(&mut self) -> Result<u8, Malformed> {
        Ok(self.take(1)?[0])
    }
    fn u64(&mut self) -> Result<u64, Malformed> {
        Ok(u64::from_le_bytes(
            self.take(8)?.try_into().expect("eight bytes"),
        ))
    }
    fn bytes(&mut self) -> Result<Vec<u8>, Malformed> {
        let n = self.u64()?;
        Ok(self.take(n)?.to_vec())
    }
    fn identity(&mut self) -> Result<[Vec<u8>; IDENTITY], Malformed> {
        let mut id: [Vec<u8>; IDENTITY] = Default::default();
        for f in &mut id {
            *f = self.bytes()?;
        }
        Ok(id)
    }

    fn open(b: &'a [u8]) -> Result<(Reader<'a>, u8), Malformed> {
        let mut r = Reader { b };
        if r.take(4)? != MAGIC {
            return Err(Malformed("no ACEP magic".to_owned()));
        }
        let v = u16::from_le_bytes(r.take(2)?.try_into().expect("two bytes"));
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

impl Call {
    pub fn encode(&self) -> Vec<u8> {
        let bare = |k| Writer::new(k).frame();
        let one = |k, b: &[u8]| {
            let mut w = Writer::new(k);
            w.bytes(b);
            w.frame()
        };
        match self {
            Call::Module(m) => {
                let mut w = Writer::new(MODULE);
                w.bytes(m);
                w.frame()
            }
            Call::Init { html, facts } => {
                assert!(
                    facts.len() == INIT_FACTS,
                    "qjs_init takes {INIT_FACTS} facts after the document, not {}",
                    facts.len()
                );
                let mut w = Writer::new(INIT);
                w.bytes(html);
                for f in facts {
                    w.bytes(f);
                }
                w.frame()
            }
            Call::Load => bare(LOAD),
            Call::SetReferenced(r) => {
                let mut w = Writer::new(SET_REFERENCED);
                w.u8(u8::from(*r));
                w.frame()
            }
            Call::SetArrival(a) => {
                let mut w = Writer::new(SET_ARRIVAL);
                w.bytes(a);
                w.frame()
            }
            Call::Begin { recipes, writer } => {
                let mut w = Writer::new(BEGIN);
                w.bytes(recipes);
                w.bytes(writer);
                w.frame()
            }
            Call::Step => bare(STEP),
            Call::Pending => bare(PENDING),
            Call::HostRequests => bare(HOST_REQUESTS),
            Call::HostNotices => bare(HOST_NOTICES),
            Call::Result => bare(RESULT),
            Call::ResultNext => bare(RESULT_NEXT),
            Call::Teardown => bare(TEARDOWN),
            Call::SetAttackerSite(b) => one(SET_ATTACKER_SITE, b),
            Call::SetBinaryDigest(b) => one(SET_BINARY_DIGEST, b),
            Call::ReceiveCookies(b) => one(RECEIVE_COOKIES, b),
            Call::Request(id) => {
                let mut w = Writer::new(REQUEST);
                for f in id {
                    w.bytes(f);
                }
                w.frame()
            }
            Call::Provide {
                identity,
                how,
                reach,
                reply,
                body,
            } => {
                let mut w = Writer::new(PROVIDE);
                for f in identity {
                    w.bytes(f);
                }
                w.bytes(how);
                w.bytes(reach);
                w.bytes(reply);
                match body {
                    None => w.u8(0),
                    Some(b) => {
                        w.u8(1);
                        w.bytes(b);
                    }
                }
                w.frame()
            }
            Call::Decline { line, reason } => {
                let mut w = Writer::new(DECLINE);
                w.bytes(line);
                w.bytes(reason);
                w.frame()
            }
            Call::EmitPartial(whole) => {
                let mut w = Writer::new(EMIT_PARTIAL);
                w.u8(u8::from(*whole));
                w.frame()
            }
        }
    }

    pub fn decode(p: &[u8]) -> Result<Call, Malformed> {
        let (mut r, kind) = Reader::open(p)?;
        let c = match kind {
            MODULE => Call::Module(r.bytes()?),
            INIT => {
                let html = r.bytes()?;
                let facts = (0..INIT_FACTS)
                    .map(|_| r.bytes())
                    .collect::<Result<_, _>>()?;
                Call::Init { html, facts }
            }
            LOAD => Call::Load,
            SET_REFERENCED => match r.u8()? {
                0 => Call::SetReferenced(false),
                1 => Call::SetReferenced(true),
                b => return Err(Malformed(format!("a referenced flag of {b}"))),
            },
            SET_ARRIVAL => Call::SetArrival(r.bytes()?),
            BEGIN => Call::Begin {
                recipes: r.bytes()?,
                writer: r.bytes()?,
            },
            STEP => Call::Step,
            PENDING => Call::Pending,
            HOST_REQUESTS => Call::HostRequests,
            HOST_NOTICES => Call::HostNotices,
            RESULT => Call::Result,
            RESULT_NEXT => Call::ResultNext,
            TEARDOWN => Call::Teardown,
            SET_ATTACKER_SITE => Call::SetAttackerSite(r.bytes()?),
            SET_BINARY_DIGEST => Call::SetBinaryDigest(r.bytes()?),
            RECEIVE_COOKIES => Call::ReceiveCookies(r.bytes()?),
            REQUEST => Call::Request(r.identity()?),
            PROVIDE => Call::Provide {
                identity: r.identity()?,
                how: r.bytes()?,
                reach: r.bytes()?,
                reply: r.bytes()?,
                body: match r.u8()? {
                    0 => None,
                    1 => Some(r.bytes()?),
                    b => return Err(Malformed(format!("a body flag of {b}"))),
                },
            },
            DECLINE => Call::Decline {
                line: r.bytes()?,
                reason: r.bytes()?,
            },
            EMIT_PARTIAL => match r.u8()? {
                0 => Call::EmitPartial(false),
                1 => Call::EmitPartial(true),
                b => return Err(Malformed(format!("a whole flag of {b}"))),
            },
            k => return Err(Malformed(format!("a call of kind {k:#x}"))),
        };
        r.end()?;
        Ok(c)
    }
}

impl Event {
    pub fn encode(&self) -> Vec<u8> {
        match self {
            Event::Ready => Writer::new(READY).frame(),
            Event::I32(v) => {
                let mut w = Writer::new(ANSWER_I32);
                w.0.extend_from_slice(&v.to_le_bytes());
                w.frame()
            }
            Event::Bytes(b) => {
                let mut w = Writer::new(ANSWER_BYTES);
                w.bytes(b);
                w.frame()
            }
            Event::Unit => Writer::new(ANSWER_UNIT).frame(),
            Event::Output { stream, bytes } => {
                let mut w = Writer::new(OUTPUT);
                w.u8(*stream);
                w.bytes(bytes);
                w.frame()
            }
        }
    }

    pub fn decode(p: &[u8]) -> Result<Event, Malformed> {
        let (mut r, kind) = Reader::open(p)?;
        let e = match kind {
            READY => Event::Ready,
            ANSWER_I32 => Event::I32(i32::from_le_bytes(
                r.take(4)?.try_into().expect("four bytes"),
            )),
            ANSWER_BYTES => Event::Bytes(r.bytes()?),
            ANSWER_UNIT => Event::Unit,
            OUTPUT => {
                let stream = r.u8()?;
                if stream != 1 && stream != 2 {
                    return Err(Malformed(format!("output on stream {stream}")));
                }
                Event::Output {
                    stream,
                    bytes: r.bytes()?,
                }
            }
            k => return Err(Malformed(format!("an event of kind {k:#x}"))),
        };
        r.end()?;
        Ok(e)
    }
}

/// One frame's payload from `r`, None at a clean end before a frame starts. A length over `max` is refused
/// before anything is allocated, and the payload is read as it arrives, so a peer cannot make this side
/// reserve memory for bytes it never sends.
pub fn read_frame(
    r: &mut impl Read,
    max: u64,
) -> std::io::Result<Option<Result<Vec<u8>, Malformed>>> {
    let mut len = [0u8; 8];
    let mut got = 0;
    while got < 8 {
        match r.read(&mut len[got..]) {
            Ok(0) if got == 0 => return Ok(None),
            Ok(0) => {
                return Ok(Some(Err(Malformed(
                    "the stream ended inside a frame's length".to_owned(),
                ))));
            }
            Ok(n) => got += n,
            Err(e) if e.kind() == ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    let n = u64::from_le_bytes(len);
    if n > max {
        return Ok(Some(Err(Malformed(format!(
            "a frame of {n} bytes, over the {max} its sender can hold"
        )))));
    }
    let mut payload = Vec::new();
    let read = r.take(n).read_to_end(&mut payload)?;
    if read as u64 != n {
        return Ok(Some(Err(Malformed(format!(
            "the stream ended {} bytes into a {n}-byte frame",
            read
        )))));
    }
    Ok(Some(Ok(payload)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn payload(frame: &[u8]) -> Vec<u8> {
        read_frame(&mut &frame[..], u64::MAX)
            .expect("a slice reads")
            .expect("a frame")
            .expect("well formed")
    }

    #[test]
    fn every_message_round_trips() {
        let calls = [
            Call::Module(vec![1, 2, 3]),
            Call::Init {
                html: b"<p>".to_vec(),
                facts: (0..INIT_FACTS).map(|i| vec![i as u8; i]).collect(),
            },
            Call::Load,
            Call::SetReferenced(true),
            Call::SetArrival(b"navigate".to_vec()),
            Call::Begin {
                recipes: vec![],
                writer: b"w".to_vec(),
            },
            Call::Step,
            Call::Pending,
            Call::HostRequests,
            Call::HostNotices,
            Call::Result,
            Call::ResultNext,
            Call::Teardown,
            Call::SetAttackerSite(b"attacker.test".to_vec()),
            Call::SetBinaryDigest(vec![b'a'; 64]),
            Call::ReceiveCookies(b"[]".to_vec()),
            Call::Request(Default::default()),
            Call::Provide {
                identity: Default::default(),
                how: b"sent".to_vec(),
                reach: b"observed".to_vec(),
                reply: b"null".to_vec(),
                body: None,
            },
            Call::Provide {
                identity: Default::default(),
                how: b"sent".to_vec(),
                reach: b"observed".to_vec(),
                reply: b"{}".to_vec(),
                body: Some(vec![]),
            },
            Call::Decline {
                line: b"GET".to_vec(),
                reason: b"blocked-signal:provenance=forced".to_vec(),
            },
            Call::EmitPartial(false),
        ];
        for c in calls {
            assert_eq!(Call::decode(&payload(&c.encode())), Ok(c));
        }
        let events = [
            Event::Ready,
            Event::I32(-3),
            Event::Bytes(b"{}".to_vec()),
            Event::Unit,
            Event::Output {
                stream: 2,
                bytes: b"@GAP".to_vec(),
            },
        ];
        for e in events {
            assert_eq!(Event::decode(&payload(&e.encode())), Ok(e));
        }
    }

    /// What a compromised engine process could send is refused with an error, never a panic.
    #[test]
    fn malformed_events_are_refused() {
        let good = payload(&Event::Bytes(b"abc".to_vec()).encode());
        let mut bad_magic = good.clone();
        bad_magic[0] = b'X';
        let mut bad_version = good.clone();
        bad_version[4] = 9;
        let mut trailing = good.clone();
        trailing.push(0);
        let mut long_string = good.clone();
        long_string[7..15].copy_from_slice(&u64::MAX.to_le_bytes());
        let mut bad_stream = payload(
            &Event::Output {
                stream: 1,
                bytes: vec![],
            }
            .encode(),
        );
        bad_stream[7] = 3;
        let mut bad_kind = good.clone();
        bad_kind[6] = 0x7f;
        for p in [
            &bad_magic,
            &bad_version,
            &trailing,
            &long_string,
            &bad_stream,
            &bad_kind,
            &good[..good.len() - 1].to_vec(),
            &vec![],
        ] {
            assert!(Event::decode(p).is_err(), "{p:?} decoded");
        }
        // A length over what the sender can hold is refused before anything is read or reserved.
        let huge = (MAX_FROM_ENGINE + 1).to_le_bytes();
        assert!(matches!(
            read_frame(&mut &huge[..], MAX_FROM_ENGINE),
            Ok(Some(Err(_)))
        ));
        // A stream that ends inside a frame is refused; one that ends between frames is the end.
        assert!(matches!(
            read_frame(&mut &[5u8, 0, 0, 0, 0, 0, 0, 0, 1][..], MAX_FROM_ENGINE),
            Ok(Some(Err(_)))
        ));
        assert!(matches!(
            read_frame(&mut &[1u8, 0][..], MAX_FROM_ENGINE),
            Ok(Some(Err(_)))
        ));
        assert!(matches!(
            read_frame(&mut &[][..], MAX_FROM_ENGINE),
            Ok(None)
        ));
    }
}
