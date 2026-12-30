//! What of the D-Bus Specification (version 0.43) a program needs to call a service of the person's own bus: the EXTERNAL authentication, calls
//! with their answers, and signals.

use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::time::{Duration, Instant};

/// How long an answer may take, a service that has to start first in it: the default of the reference library.
const ANSWER: Duration = Duration::from_secs(25);
/// The longest message taken: above what any answer that is asked for here has.
const LONGEST: usize = 1 << 20;
/// How deep values may stand in each other: "Valid Signatures" has 32 of arrays and as many of structs, and a variant counts to both.
const DEEPEST: usize = 64;

#[derive(Debug)]
pub enum Failed {
    /// Nobody has that name, and nobody is started for it.
    Absent,
    Said(String),
}

impl From<std::io::Error> for Failed {
    fn from(why: std::io::Error) -> Failed {
        Failed::Said(match why.kind() {
            std::io::ErrorKind::WouldBlock => "it does not answer".to_owned(),
            _ => why.to_string(),
        })
    }
}

/// A value of the types that are said here. One of another type is read past as `Other`.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Byte(u8),
    Bool(bool),
    Number(u32),
    Text(String),
    Path(String),
    Other,
    /// With the signature of what is in it.
    Array(String, Vec<Value>),
    Struct(Vec<Value>),
    Entry(Box<[Value; 2]>),
    Variant(Box<Value>),
}

impl Value {
    pub fn text(&self) -> Option<&str> {
        match self {
            Value::Text(text) | Value::Path(text) => Some(text),
            Value::Variant(of) => of.text(),
            _ => None,
        }
    }

    pub fn number(&self) -> Option<u32> {
        match self {
            Value::Number(number) => Some(*number),
            Value::Variant(of) => of.number(),
            _ => None,
        }
    }

    pub fn parts(&self) -> Option<&[Value]> {
        match self {
            Value::Struct(parts) => Some(parts),
            _ => None,
        }
    }

    pub fn bytes(&self) -> Option<Vec<u8>> {
        let Value::Array(_, all) = self else {
            return None;
        };
        let byte = |of: &Value| match of {
            Value::Byte(byte) => Some(*byte),
            _ => None,
        };
        all.iter().map(byte).collect()
    }

    pub fn of_bytes(bytes: &[u8]) -> Value {
        Value::Array(
            "y".to_owned(),
            bytes.iter().map(|of| Value::Byte(*of)).collect(),
        )
    }

    pub fn paths<const N: usize>(all: [&str; N]) -> Value {
        Value::Array("o".to_owned(), all.map(|of| Value::Path(of.into())).into())
    }

    fn entries<const N: usize>(all: [(&str, Value); N], of: &str) -> Value {
        let entry = |(name, value): (&str, Value)| {
            Value::Entry(Box::new([Value::Text(name.to_owned()), value]))
        };
        Value::Array(format!("{{s{of}}}"), all.map(entry).into())
    }

    pub fn texts<const N: usize>(all: [(&str, &str); N]) -> Value {
        Value::entries(all.map(|(name, of)| (name, Value::Text(of.into()))), "s")
    }

    pub fn properties<const N: usize>(all: [(&str, Value); N]) -> Value {
        Value::entries(
            all.map(|(name, of)| (name, Value::Variant(Box::new(of)))),
            "v",
        )
    }

    fn signature(&self) -> String {
        match self {
            Value::Byte(_) => "y".to_owned(),
            Value::Bool(_) => "b".to_owned(),
            Value::Number(_) => "u".to_owned(),
            Value::Text(_) => "s".to_owned(),
            Value::Path(_) => "o".to_owned(),
            Value::Other => unreachable!("one that was read past is not said again"),
            Value::Array(of, _) => format!("a{of}"),
            Value::Struct(parts) => format!("({})", signature(parts)),
            Value::Entry(of) => format!("{{{}}}", signature(&of[..])),
            Value::Variant(_) => "v".to_owned(),
        }
    }

    fn write(&self, to: &mut Vec<u8>) {
        match self {
            Value::Byte(byte) => to.push(*byte),
            Value::Bool(is) => write_number(u32::from(*is), to),
            Value::Number(number) => write_number(*number, to),
            Value::Text(text) | Value::Path(text) => {
                write_number(text.len() as u32, to);
                to.extend_from_slice(text.as_bytes());
                to.push(0);
            }
            Value::Other => unreachable!("one that was read past is not said again"),
            Value::Array(of, all) => {
                write_number(0, to);
                let at = to.len();
                // The padding before the first one is there without any, and no part of the length.
                align(alignment(of.as_bytes()[0]), to);
                let first = to.len();
                all.iter().for_each(|of| of.write(to));
                let length = (to.len() - first) as u32;
                to[at - 4..at].copy_from_slice(&length.to_le_bytes());
            }
            Value::Struct(parts) => {
                align(8, to);
                parts.iter().for_each(|of| of.write(to));
            }
            Value::Entry(of) => {
                align(8, to);
                of.iter().for_each(|of| of.write(to));
            }
            Value::Variant(of) => {
                write_signature(&of.signature(), to);
                of.write(to);
            }
        }
    }
}

fn signature(of: &[Value]) -> String {
    of.iter().map(Value::signature).collect()
}

fn align(to: usize, bytes: &mut Vec<u8>) {
    bytes.resize(bytes.len().next_multiple_of(to), 0);
}

fn write_number(number: u32, to: &mut Vec<u8>) {
    align(4, to);
    to.extend_from_slice(&number.to_le_bytes());
}

fn write_signature(of: &str, to: &mut Vec<u8>) {
    to.push(u8::try_from(of.len()).expect("ours are short"));
    to.extend_from_slice(of.as_bytes());
    to.push(0);
}

fn alignment(of: u8) -> usize {
    match of {
        b'n' | b'q' => 2,
        b'b' | b'i' | b'u' | b'h' | b's' | b'o' | b'a' => 4,
        b'x' | b't' | b'd' | b'(' | b'{' => 8,
        _ => 1,
    }
}

/// Values from the bytes of a message, by the signature. None where they are not of the form.
struct Reading<'b> {
    bytes: &'b [u8],
    at: usize,
}

impl<'b> Reading<'b> {
    fn take(&mut self, count: usize) -> Option<&'b [u8]> {
        let taken = self.bytes.get(self.at..self.at.checked_add(count)?)?;
        self.at += count;
        Some(taken)
    }

    fn align(&mut self, to: usize) {
        self.at = self.at.next_multiple_of(to);
    }

    fn number(&mut self) -> Option<u32> {
        self.align(4);
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }

    fn string(&mut self, length: usize) -> Option<String> {
        let text = self.take(length)?.to_vec();
        self.take(1)?;
        String::from_utf8(text).ok()
    }

    fn signature(&mut self) -> Option<String> {
        let length = self.take(1)?[0];
        self.string(length.into())
    }

    /// The value whose type `of` begins with, and what of `of` is behind that.
    fn value<'s>(&mut self, of: &'s [u8], depth: usize) -> Option<(Value, &'s [u8])> {
        let (&kind, rest) = of.split_first()?;
        if depth > DEEPEST {
            return None;
        }
        self.align(alignment(kind));
        let value = match kind {
            b'y' => Value::Byte(self.take(1)?[0]),
            b'b' => Value::Bool(self.number()? != 0),
            b'n' | b'q' => self.take(2).map(|_| Value::Other)?,
            b'u' => Value::Number(self.number()?),
            b'i' | b'h' => self.take(4).map(|_| Value::Other)?,
            b'x' | b't' | b'd' => self.take(8).map(|_| Value::Other)?,
            b's' | b'o' => {
                let length = self.number()? as usize;
                let text = self.string(length)?;
                match kind {
                    b's' => Value::Text(text),
                    _ => Value::Path(text),
                }
            }
            b'g' => Value::Text(self.signature()?),
            b'v' => {
                let of = self.signature()?;
                let (value, rest) = self.value(of.as_bytes(), depth + 1)?;
                if !rest.is_empty() {
                    return None;
                }
                Value::Variant(Box::new(value))
            }
            b'a' => {
                let length = self.number()? as usize;
                let (of, rest) = rest.split_at(type_length(rest)?);
                self.align(alignment(of[0]));
                let end = self.at.checked_add(length)?;
                let mut all = Vec::new();
                while self.at < end {
                    all.push(self.value(of, depth + 1)?.0);
                }
                let of = String::from_utf8(of.to_vec()).ok()?;
                return (self.at == end).then_some((Value::Array(of, all), rest));
            }
            b'(' | b'{' => {
                let end = if kind == b'(' { b')' } else { b'}' };
                let (mut parts, mut rest) = (Vec::new(), rest);
                while *rest.first()? != end {
                    let part;
                    (part, rest) = self.value(rest, depth + 1)?;
                    parts.push(part);
                }
                if parts.is_empty() {
                    // It is no type, and an array of it would not end.
                    return None;
                }
                let value = match kind {
                    b'(' => Value::Struct(parts),
                    _ => Value::Entry(Box::new(parts.try_into().ok()?)),
                };
                return Some((value, &rest[1..]));
            }
            _ => return None,
        };
        Some((value, rest))
    }

    fn values(&mut self, mut of: &[u8]) -> Option<Vec<Value>> {
        let mut all = Vec::new();
        while !of.is_empty() {
            let value;
            (value, of) = self.value(of, 0)?;
            all.push(value);
        }
        Some(all)
    }
}

/// How long the one whole type is that a signature begins with.
fn type_length(of: &[u8]) -> Option<usize> {
    let (mut at, mut open) = (0, 0usize);
    loop {
        match of.get(at)? {
            b'(' | b'{' => open += 1,
            b')' | b'}' => open = open.checked_sub(1)?,
            b'a' => {
                at += 1;
                continue;
            }
            _ => {}
        }
        at += 1;
        if open == 0 {
            return Some(at);
        }
    }
}

/// "Header Fields", by their numbers.
const PATH: u8 = 1;
const INTERFACE: u8 = 2;
const MEMBER: u8 = 3;
const ERROR_NAME: u8 = 4;
const REPLY_SERIAL: u8 = 5;
const DESTINATION: u8 = 6;
const SIGNATURE: u8 = 8;

/// "Message Types".
const CALL: u8 = 1;
const RETURN: u8 = 2;
const ERROR: u8 = 3;
const SIGNAL: u8 = 4;

struct Message {
    kind: u8,
    /// The number of the call that it answers.
    answers: Option<u32>,
    path: Option<String>,
    member: Option<String>,
    error: Option<String>,
    values: Vec<Value>,
}

pub struct Bus {
    stream: UnixStream,
    serial: u32,
    /// Signals that came while an answer was waited for.
    signals: Vec<Message>,
}

impl Bus {
    /// The bus of the person's login session. None where there is none.
    pub fn of_person() -> Option<Bus> {
        let mut bus = Bus {
            stream: stream()?,
            serial: 0,
            signals: Vec::new(),
        };
        bus.begins().ok()?;
        Some(bus)
    }

    /// "Authentication Protocol" with EXTERNAL, the user of this process as the socket says it, and "org.freedesktop.DBus.Hello".
    fn begins(&mut self) -> Result<(), Failed> {
        self.waits(ANSWER)?;
        // SAFETY: it takes nothing and never fails.
        let user = unsafe { libc::geteuid() }.to_string();
        let user: String = user.bytes().map(|of| format!("{of:02x}")).collect();
        write!(self.stream, "\0AUTH EXTERNAL {user}\r\n")?;
        let mut said = Vec::new();
        while !said.ends_with(b"\r\n") {
            let mut byte = [0];
            if self.stream.read(&mut byte)? == 0 || said.len() > 512 {
                return Err(Failed::Absent);
            }
            said.extend_from_slice(&byte);
        }
        if !said.starts_with(b"OK ") {
            return Err(Failed::Absent);
        }
        self.stream.write_all(b"BEGIN\r\n")?;
        self.of_bus("Hello", &[]).map(|_| ())
    }

    fn of_bus(&mut self, call: &str, with: &[Value]) -> Result<Vec<Value>, Failed> {
        let bus = "org.freedesktop.DBus";
        self.call(bus, "/org/freedesktop/DBus", &format!("{bus}.{call}"), with)
    }

    fn waits(&self, long: Duration) -> std::io::Result<()> {
        self.stream.set_read_timeout(Some(long))?;
        self.stream.set_write_timeout(Some(long))
    }

    /// The method `call`, its interface before its name, of the object `path` of `service`, and what it answers.
    pub fn call(
        &mut self,
        service: &str,
        path: &str,
        call: &str,
        with: &[Value],
    ) -> Result<Vec<Value>, Failed> {
        self.serial += 1;
        let (interface, member) = call
            .rsplit_once('.')
            .expect("a call has its interface before its name");
        let mut body = Vec::new();
        with.iter().for_each(|of| of.write(&mut body));
        let mut head = vec![b'l', CALL, 0, 1];
        write_number(body.len() as u32, &mut head);
        write_number(self.serial, &mut head);
        write_number(0, &mut head);
        let first = head.len();
        let mut field = |number, of: &str, value: &dyn Fn(&mut Vec<u8>)| {
            align(8, &mut head);
            head.push(number);
            write_signature(of, &mut head);
            value(&mut head);
        };
        field(PATH, "o", &|to| Value::Path(path.to_owned()).write(to));
        let texts = [
            (INTERFACE, interface),
            (MEMBER, member),
            (DESTINATION, service),
        ];
        for (number, text) in texts {
            field(number, "s", &|to| Value::Text(text.to_owned()).write(to));
        }
        let own = signature(with);
        if !own.is_empty() {
            field(SIGNATURE, "g", &|to| write_signature(&own, to));
        }
        let length = (head.len() - first) as u32;
        head[first - 4..first].copy_from_slice(&length.to_le_bytes());
        align(8, &mut head);
        head.extend_from_slice(&body);
        self.stream.write_all(&head)?;
        let until = Instant::now() + ANSWER;
        loop {
            let message = self.hears(until)?;
            match message.kind {
                SIGNAL => self.signals.push(message),
                RETURN if message.answers == Some(self.serial) => return Ok(message.values),
                ERROR if message.answers == Some(self.serial) => {
                    let name = message.error.unwrap_or_default();
                    let is_absent = name.starts_with("org.freedesktop.DBus.Error.Spawn")
                        || name == "org.freedesktop.DBus.Error.ServiceUnknown"
                        || name == "org.freedesktop.DBus.Error.NameHasNoOwner";
                    let why = message.values.first().and_then(Value::text);
                    return Err(match is_absent {
                        true => Failed::Absent,
                        false => Failed::Said(why.unwrap_or(&name).to_owned()),
                    });
                }
                _ => {}
            }
        }
    }

    /// Signals of this interface are to come from now on.
    pub fn listens(&mut self, interface: &str) -> Result<(), Failed> {
        let rule = format!("type='signal',interface='{interface}'");
        self.of_bus("AddMatch", &[Value::Text(rule)]).map(|_| ())
    }

    /// The next signal of that name from the object `path`, within `long`.
    pub fn signal(&mut self, path: &str, name: &str, long: Duration) -> Result<Vec<Value>, Failed> {
        let is_it = |of: &Message| {
            of.kind == SIGNAL
                && of.path.as_deref() == Some(path)
                && of.member.as_deref() == Some(name)
        };
        if let Some(at) = self.signals.iter().position(is_it) {
            return Ok(self.signals.remove(at).values);
        }
        let until = Instant::now() + long;
        loop {
            let message = self.hears(until)?;
            if is_it(&message) {
                return Ok(message.values);
            }
        }
    }

    fn hears(&mut self, until: Instant) -> Result<Message, Failed> {
        let odd = || Failed::Said("the bus said what is no message".to_owned());
        let left = until.saturating_duration_since(Instant::now());
        self.waits(left.max(Duration::from_millis(1)))?;
        // "Message Format": 12 bytes, the length of the fields, the fields up to a multiple of 8, and the body.
        let mut bytes = vec![0; 16];
        self.stream.read_exact(&mut bytes)?;
        if bytes[0] != b'l' {
            return Err(odd());
        }
        let mut from = Reading {
            bytes: &bytes,
            at: 4,
        };
        let mut length = || from.number().map(|of| of as usize).ok_or_else(odd);
        let (body, _, fields) = (length()?, length()?, length()?);
        let begin = fields.checked_add(16).ok_or_else(odd)?.next_multiple_of(8);
        let whole = begin.checked_add(body).filter(|of| *of <= LONGEST);
        bytes.resize(whole.ok_or_else(odd)?, 0);
        self.stream.read_exact(&mut bytes[16..])?;
        message(&bytes, begin).ok_or_else(odd)
    }
}

fn message(bytes: &[u8], begin: usize) -> Option<Message> {
    let mut message = Message {
        kind: bytes[1],
        answers: None,
        path: None,
        member: None,
        error: None,
        values: Vec::new(),
    };
    let mut from = Reading { bytes, at: 12 };
    let length = from.number()? as usize;
    let mut own = String::new();
    while from.at < 16 + length {
        from.align(8);
        let field = from.take(1)?[0];
        let of = from.signature()?;
        if field == REPLY_SERIAL && of == "u" {
            message.answers = Some(from.number()?);
            continue;
        }
        let (value, _) = from.value(of.as_bytes(), 0)?;
        let text = value.text().map(str::to_owned);
        match field {
            PATH => message.path = text,
            MEMBER => message.member = text,
            ERROR_NAME => message.error = text,
            SIGNATURE => own = text?,
            _ => {}
        }
    }
    let mut body = Reading {
        bytes: &bytes[begin..],
        at: 0,
    };
    message.values = body.values(own.as_bytes())?;
    Some(message)
}

/// "Well-known Message Bus Instances": DBUS_SESSION_BUS_ADDRESS, or the socket that systemd has for the user.
fn stream() -> Option<UnixStream> {
    let named = std::env::var("DBUS_SESSION_BUS_ADDRESS").ok();
    let address = named.or_else(|| {
        let dir = std::env::var("XDG_RUNTIME_DIR").ok()?;
        Some(format!("unix:path={dir}/bus"))
    })?;
    address.split(';').find_map(|one| {
        let own = one.strip_prefix("unix:")?;
        own.split(',').find_map(|part| {
            let (name, value) = part.split_once('=')?;
            let value = unescaped(value)?;
            match name {
                "path" => UnixStream::connect(value).ok(),
                "abstract" => {
                    use std::os::linux::net::SocketAddrExt;
                    let at = std::os::unix::net::SocketAddr::from_abstract_name(value).ok()?;
                    UnixStream::connect_addr(&at).ok()
                }
                _ => None,
            }
        })
    })
}

/// "Server Addresses": a byte that is no letter of theirs stands as "%" and two digits.
fn unescaped(text: &str) -> Option<String> {
    let mut parts = text.split('%');
    let mut out = parts.next()?.as_bytes().to_vec();
    for part in parts {
        out.push(u8::from_str_radix(part.get(..2)?, 16).ok()?);
        out.extend_from_slice(&part.as_bytes()[2..]);
    }
    String::from_utf8(out).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A value goes over the wire and comes back, and no cut of its bytes is taken for one.
    #[test]
    fn values_round_trip() {
        let all = [
            Value::Byte(7),
            Value::texts([("a", "b"), ("cc", "dd")]),
            Value::properties([("x", Value::Bool(true)), ("y", Value::paths(["/p", "/q"]))]),
            Value::Struct(vec![Value::Path("/s".into()), Value::of_bytes(b"abc")]),
            Value::Array("{sv}".into(), Vec::new()),
            Value::Variant(Box::new(Value::Text("text".into()))),
            Value::Variant(Box::new(Value::Number(1))),
        ];
        let mut bytes = Vec::new();
        all.iter().for_each(|of| of.write(&mut bytes));
        let of = signature(&all);
        assert_eq!(of, "ya{ss}a{sv}(oay)a{sv}vv");
        let read = |bytes: &[u8]| Reading { bytes, at: 0 }.values(of.as_bytes());
        assert_eq!(read(&bytes).as_deref(), Some(&all[..]));
        for cut in 0..bytes.len() {
            assert_eq!(read(&bytes[..cut]), None, "{cut} of {}", bytes.len());
        }
    }

    /// Variants in variants, and arrays of nothing, end.
    #[test]
    fn a_deep_or_empty_value_is_refused() {
        let deep: Vec<u8> = b"\x01v\0".repeat(1000);
        assert_eq!(
            Reading {
                bytes: &deep,
                at: 0
            }
            .values(b"v"),
            None
        );
        assert_eq!(
            Reading {
                bytes: &[0; 8],
                at: 0
            }
            .values(b"a"),
            None
        );
        assert_eq!(
            Reading {
                bytes: &[1, 0, 0, 0, 0],
                at: 0
            }
            .values(b"a()"),
            None
        );
    }

    #[test]
    fn an_address_has_its_escapes_read() {
        assert_eq!(unescaped("/tmp/a%20b").as_deref(), Some("/tmp/a b"));
        assert_eq!(unescaped("%2"), None);
    }
}
