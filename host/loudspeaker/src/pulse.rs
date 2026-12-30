//! The sound server of a Linux desktop, PulseAudio or PipeWire in its place, by PulseAudio's native protocol over the socket that it has for the person: src/pulsecore/protocol-native.c
//! and src/pulse/stream.c of PulseAudio have what stands in each message.
//!
//! Residual. Not covered: a system without such a server, whose devices ALSA has for one program each. The next diff builds: writing to /dev/snd by the kernel's own calls.
//! Absence shows as: `@NOSOUND` with "no server" on a machine where `aplay` is heard.

use std::collections::VecDeque;
use std::io::{ErrorKind, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use super::Device;
use sound::Pair;

const RATE: u32 = 48_000;
/// Bytes of a sample of both channels.
const FRAME: usize = 8;
/// How much the server has ahead of what is heard, in samples, as Chrome 159 has it have, and how much less than that it asks for at the least.
const BEFORE: u32 = 3072;
const LEAST: u32 = RATE / 100;
/// How often it is asked how far it is.
const ASKS: Duration = Duration::from_millis(250);
/// An answer that comes so soon says it exactly, and so often one is waited for before the first sound.
const SOON: Duration = Duration::from_millis(1);
const TRIES: usize = 8;
/// How long nothing may come of it.
const PATIENCE: Duration = Duration::from_secs(5);

/// The version of the protocol whose messages are written here: that of PulseAudio 0.9.11, which every later server speaks too.
const VERSION: u32 = 13;

/// The commands, by their numbers in src/pulsecore/native-common.h.
mod command {
    pub const ERROR: u32 = 0;
    pub const REPLY: u32 = 2;
    pub const CREATE_PLAYBACK_STREAM: u32 = 3;
    pub const AUTH: u32 = 8;
    pub const SET_CLIENT_NAME: u32 = 9;
    pub const GET_PLAYBACK_LATENCY: u32 = 14;
    pub const REQUEST: u32 = 61;
    pub const PLAYBACK_STREAM_KILLED: u32 = 64;
}

/// None, where the protocol has a number.
const NOBODY: u32 = u32::MAX;

/// A message as src/pulsecore/tagstruct.c writes it: each value behind a letter that says what it is.
struct Says(Vec<u8>);

impl Says {
    fn new(command: u32, tag: u32) -> Says {
        Says(Vec::new()).number(command).number(tag)
    }

    fn letter(mut self, letter: u8, bytes: &[u8]) -> Says {
        self.0.push(letter);
        self.0.extend_from_slice(bytes);
        self
    }

    fn number(self, of: u32) -> Says {
        self.letter(b'L', &of.to_be_bytes())
    }

    fn truth(self, of: bool) -> Says {
        self.letter(if of { b'1' } else { b'0' }, &[])
    }

    fn text(self, of: &str) -> Says {
        self.letter(b't', of.as_bytes()).zero()
    }

    fn zero(mut self) -> Says {
        self.0.push(0);
        self
    }

    fn bytes(self, of: &[u8]) -> Says {
        let mut own = self.letter(b'x', &(of.len() as u32).to_be_bytes());
        own.0.extend_from_slice(of);
        own
    }

    /// Names and what they are for, each of which ends in a zero.
    fn names(self, all: &[(&str, &str)]) -> Says {
        let all = all.iter().fold(self.letter(b'P', &[]), |own, (name, of)| {
            let of = [of.as_bytes(), &[0]].concat();
            own.text(name).number(of.len() as u32).bytes(&of)
        });
        all.letter(b'N', &[])
    }
}

/// The numbers of a message, up to the first value that is of another kind than those which are read here.
struct Hears<'a>(&'a [u8]);

impl Hears<'_> {
    fn some<const N: usize>(&mut self, letter: u8) -> Option<[u8; N]> {
        let (own, rest) = self.0.split_first()?;
        let (value, rest) = rest.split_first_chunk::<N>()?;
        if *own != letter {
            return None;
        }
        self.0 = rest;
        Some(*value)
    }

    fn number(&mut self) -> Option<u32> {
        self.some(b'L').map(u32::from_be_bytes)
    }

    /// A time in microseconds.
    fn micros(&mut self) -> Option<u64> {
        self.some(b'U').map(u64::from_be_bytes)
    }

    fn signed(&mut self) -> Option<i64> {
        self.some(b'r').map(i64::from_be_bytes)
    }

    fn truth(&mut self) -> Option<bool> {
        let is = *self.0.first()?;
        self.some::<0>(is)?;
        Some(is == b'1')
    }

    /// Seconds and microseconds of a day's clock.
    fn time(&mut self) -> Option<[u8; 8]> {
        self.some(b'T')
    }
}

/// Where the server may be: src/pulse/client-conf.c and src/pulsecore/core-util.c.
fn place() -> Option<PathBuf> {
    if let Some(server) = std::env::var_os("PULSE_SERVER") {
        let server = server.to_str()?;
        // One of several is told by a machine's name in braces before it.
        let own = server
            .split(' ')
            .map(|of| of.rsplit('}').next().unwrap_or(of));
        let mut own = own.map(|of| of.strip_prefix("unix:").unwrap_or(of));
        return own.find(|of| of.starts_with('/')).map(PathBuf::from);
    }
    let dir = std::env::var_os("PULSE_RUNTIME_PATH").map(PathBuf::from);
    let dir =
        dir.or_else(|| Some(PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?).join("pulse")));
    dir.map(|dir| dir.join("native"))
}

/// What says to a server of another person's that this one may. One of the same person's looks at who they are, and at nothing of this.
fn cookie() -> [u8; 256] {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let named = std::env::var_os("PULSE_COOKIE").map(PathBuf::from);
    let own = home.iter().flat_map(|home| {
        [
            home.join(".config/pulse/cookie"),
            home.join(".pulse-cookie"),
        ]
    });
    let mut all = named
        .into_iter()
        .chain(own)
        .filter_map(|of| std::fs::read(of).ok());
    all.find_map(|of| of.try_into().ok()).unwrap_or([0; 256])
}

pub struct Pulse {
    stream: UnixStream,
    /// What came and is no whole message yet.
    came: Vec<u8>,
    tag: u32,
    /// The number of the stream of sound.
    channel: u32,
    /// How many samples it wants, and how many it had.
    wanted: usize,
    had: u64,
    /// When the first sample of all was heard, as it looks from the last answer.
    began: Option<Instant>,
    /// The question of how far it is, by its tag until it is answered, and when it was asked.
    asked: Option<(u32, Instant)>,
    /// What came while something else was waited for.
    waits: VecDeque<Vec<u8>>,
}

/// What a message without a stream of sound says of itself where its channel stands.
const CONTROL: u32 = u32::MAX;
const HEAD: usize = 20;

pub fn open() -> Result<Pulse, String> {
    let place = place().ok_or("no server is named")?;
    let stream = UnixStream::connect(&place)
        .map_err(|why| format!("no server at {}: {why}", place.display()))?;
    on(stream)
}

/// Says who this is and what it has, and is given a stream of sound.
fn on(stream: UnixStream) -> Result<Pulse, String> {
    let why = |why: std::io::Error| why.to_string();
    stream.set_read_timeout(Some(PATIENCE)).map_err(why)?;
    stream.set_write_timeout(Some(PATIENCE)).map_err(why)?;
    let mut own = Pulse {
        stream,
        came: Vec::new(),
        tag: 0,
        channel: 0,
        wanted: 0,
        had: 0,
        began: None,
        asked: None,
        waits: VecDeque::new(),
    };
    let tag = own.next();
    let version = Says::new(command::AUTH, tag)
        .number(VERSION)
        .bytes(&cookie());
    own.asks(tag, version)?;
    let tag = own.next();
    let names = [
        ("application.name", "APIClient"),
        ("application.process.binary", "apiclient-host"),
    ];
    own.asks(tag, Says::new(command::SET_CLIENT_NAME, tag).names(&names))?;
    let tag = own.next();
    let bytes = |samples: u32| samples * FRAME as u32;
    /// PA_SAMPLE_FLOAT32LE, and PA_VOLUME_NORM.
    const FLOATS: u8 = 5;
    const NORMAL: u32 = 0x10000;
    let [r0, r1, r2, r3] = RATE.to_be_bytes();
    let create = Says::new(command::CREATE_PLAYBACK_STREAM, tag)
        .letter(b'a', &[FLOATS, 2, r0, r1, r2, r3])
        // The left channel and the right one.
        .letter(b'm', &[2, 1, 2])
        // Any device, by neither number nor name.
        .number(NOBODY)
        .letter(b'N', &[])
        // It may have as much as it likes, is to have so much, begins at once, and asks for so much at the least.
        .number(NOBODY)
        .truth(false)
        .number(bytes(BEFORE))
        .number(0)
        .number(bytes(LEAST))
        .number(0)
        .letter(b'v', &[2])
        .numbers([NORMAL; 2]);
    // No remapping, no mixing, and a format, a pace and channels that the device chooses; that it does not move, and a pace that is another later.
    let create = (0..7).fold(create, |of, _| of.truth(false));
    // That it is silent at first; and that `BEFORE` is meant with what the device has.
    let create = create.truth(false).truth(true);
    let create = create.names(&[("media.name", "Playback"), ("media.role", "video")]);
    let reply = own.asks(tag, create)?;
    let mut reply = Hears(&reply);
    let mut number = || reply.number().ok_or("the stream has no number".to_owned());
    (own.channel, _) = (number()?, number()?);
    let wanted = number()? as usize / FRAME;
    // The first sound comes behind a little silence, by which it is known when it will be heard.
    own.takes(&[Pair::default(); LEAST as usize])?;
    own.wanted = wanted.saturating_sub(LEAST as usize);
    for _ in 0..TRIES {
        let (tag, now) = (own.next(), Instant::now());
        let reply = own.asks(tag, own.how_far(tag))?;
        own.asked = Some((0, now));
        own.is_at(Hears(&reply), now);
        if now.elapsed() < SOON {
            break;
        }
    }
    Ok(own)
}

impl Says {
    /// Numbers whose letter stood before all of them.
    fn numbers(mut self, all: [u32; 2]) -> Says {
        all.iter()
            .for_each(|of| self.0.extend_from_slice(&of.to_be_bytes()));
        self
    }
}

impl Pulse {
    fn next(&mut self) -> u32 {
        self.tag += 1;
        self.tag
    }

    fn sends(&mut self, channel: u32, bytes: &[u8]) -> Result<(), String> {
        let mut head = [0; HEAD];
        head[..4].copy_from_slice(&(bytes.len() as u32).to_be_bytes());
        head[4..8].copy_from_slice(&channel.to_be_bytes());
        let all = [&head[..], bytes].concat();
        self.stream
            .write_all(&all)
            .map_err(|why| format!("the server takes nothing: {why}"))
    }

    /// The next message, or none where none came within `patience`.
    fn hears(&mut self, patience: Duration) -> Result<Option<Vec<u8>>, String> {
        /// No message of a server's is longer.
        const LARGEST: usize = 1 << 20;
        let until = Instant::now() + patience;
        loop {
            if let Some(head) = self.came.first_chunk::<HEAD>() {
                let field =
                    |at: usize| u32::from_be_bytes(head[at..at + 4].try_into().expect("four"));
                let (size, channel) = (field(0) as usize, field(4));
                if size > LARGEST {
                    return Err("a message of the server is too long".to_owned());
                }
                if self.came.len() >= HEAD + size {
                    let own = self.came.drain(..HEAD + size).skip(HEAD).collect();
                    if channel == CONTROL {
                        return Ok(Some(own));
                    }
                    continue;
                }
            }
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Ok(None);
            }
            let set = self.stream.set_read_timeout(Some(left));
            set.map_err(|why| why.to_string())?;
            let mut bytes = [0; 4096];
            match self.stream.read(&mut bytes) {
                Ok(0) => return Err("the server has gone".to_owned()),
                Ok(count) => self.came.extend_from_slice(&bytes[..count]),
                Err(why) if matches!(why.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
                    return Ok(None);
                }
                Err(why) if why.kind() == ErrorKind::Interrupted => {}
                Err(why) => return Err(why.to_string()),
            }
        }
    }

    /// Says something, and waits for what is said to it.
    fn asks(&mut self, tag: u32, says: Says) -> Result<Vec<u8>, String> {
        self.sends(CONTROL, &says.0)?;
        loop {
            let heard = self.hears(PATIENCE)?.ok_or("the server does not answer")?;
            let mut own = Hears(&heard);
            match (own.number(), own.number()) {
                (Some(command::REPLY), Some(of)) if of == tag => return Ok(own.0.to_vec()),
                (Some(command::ERROR), Some(of)) if of == tag => {
                    return Err(format!("the server refuses {}: {:?}", tag, own.number()));
                }
                _ => self.waits.push_back(heard),
            }
        }
    }

    fn how_far(&self, tag: u32) -> Says {
        let says = Says::new(command::GET_PLAYBACK_LATENCY, tag).number(self.channel);
        // The time of the day goes there and comes back.
        says.letter(b'T', &[0; 8])
    }

    /// Takes what the server says by itself, or to `GET_PLAYBACK_LATENCY`.
    fn takes_word(&mut self, heard: &[u8]) -> Result<(), String> {
        let mut own = Hears(heard);
        let (command, tag) = (own.number(), own.number());
        match command {
            Some(command::REQUEST) => {
                if own.number() == Some(self.channel) {
                    self.wanted += own.number().unwrap_or(0) as usize / FRAME;
                }
            }
            Some(command::PLAYBACK_STREAM_KILLED) => {
                return Err("the server ended the sound".to_owned());
            }
            Some(command::REPLY) => {
                if let Some((_, asked)) = self.asked.filter(|(of, _)| Some(*of) == tag) {
                    self.asked = Some((0, asked));
                    self.is_at(own, asked);
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// How far the server is: how long what it has takes, and how much came to it and was read of that.
    fn is_at(&mut self, mut own: Hears<'_>, asked: Instant) {
        let (Some(device), Some(_)) = (own.micros(), own.micros()) else {
            return;
        };
        let is_known = own.truth().is_some() && own.time().is_some() && own.time().is_some();
        let (Some(written), Some(read)) = (own.signed(), own.signed()) else {
            return;
        };
        if !is_known {
            return;
        }
        let seconds = |bytes: i64| bytes as f64 / (f64::from(RATE) * FRAME as f64);
        // What is written now would be heard after so long, and the first of all was that much and its own time before.
        let late = device as f64 / 1e6 + seconds(written - read);
        // It said so at some time since it was asked.
        let unsure = asked.elapsed() / 2;
        let now = asked + unsure;
        let apart = late - seconds(written);
        let far = Duration::from_secs_f64(apart.abs().min(3600.0));
        let began = match apart > 0.0 {
            true => now + far,
            false => now.checked_sub(far).unwrap_or(now),
        };
        // What was thought before is still so, as far as this answer allows it.
        let least = began.checked_sub(unsure).unwrap_or(began);
        self.began = Some(self.began.unwrap_or(began).clamp(least, began + unsure));
    }

    /// When the next sample will be heard.
    fn when(&self) -> Instant {
        let gone = Duration::from_secs_f64(self.had as f64 / f64::from(RATE));
        match self.began {
            Some(began) => began + gone,
            None => Instant::now() + Duration::from_secs_f64(f64::from(BEFORE) / f64::from(RATE)),
        }
    }
}

impl Device for Pulse {
    fn rate(&self) -> u32 {
        RATE
    }

    fn wants(&mut self) -> Result<Option<(usize, Instant)>, String> {
        let mut last = Instant::now();
        loop {
            while let Some(heard) = self.waits.pop_front() {
                self.takes_word(&heard)?;
            }
            let is_due = self
                .asked
                .is_none_or(|(tag, at)| tag == 0 && at.elapsed() > ASKS);
            if is_due {
                let (tag, now) = (self.next(), Instant::now());
                self.sends(CONTROL, &self.how_far(tag).0)?;
                self.asked = Some((tag, now));
            }
            if self.wanted >= LEAST as usize {
                let count = std::mem::take(&mut self.wanted).min(RATE as usize / 4);
                return Ok(Some((count, self.when())));
            }
            match self.hears(Duration::from_millis(500))? {
                Some(heard) => {
                    self.waits.push_back(heard);
                    last = Instant::now();
                }
                None if last.elapsed() > PATIENCE => {
                    return Err("the server wants nothing".to_owned());
                }
                None => {}
            }
        }
    }

    fn takes(&mut self, samples: &[Pair]) -> Result<(), String> {
        /// A message has no more than src/pulsecore/pstream.c takes at once.
        const PART: usize = 60 * 1024 / FRAME;
        for part in samples.chunks(PART) {
            let bytes: Vec<u8> = part
                .iter()
                .flatten()
                .flat_map(|of| of.to_le_bytes())
                .collect();
            self.sends(self.channel, &bytes)?;
        }
        self.had += samples.len() as u64;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A server that has what it is told, by the letters of the protocol.
    fn has(stream: &mut UnixStream) -> (u32, Vec<u8>) {
        let mut head = [0; HEAD];
        stream.read_exact(&mut head).expect("a head");
        let field = |at: usize| u32::from_be_bytes(head[at..at + 4].try_into().expect("four"));
        let mut bytes = vec![0; field(0) as usize];
        stream.read_exact(&mut bytes).expect("a message");
        (field(4), bytes)
    }

    fn says(stream: &mut UnixStream, says: Says) {
        let size = (says.0.len() as u32).to_be_bytes();
        let head = [size, [0xff; 4], [0; 4], [0; 4], [0; 4]].concat();
        stream
            .write_all(&[head, says.0].concat())
            .expect("it is there");
    }

    fn command(bytes: &[u8]) -> (u32, u32) {
        let mut own = Hears(bytes);
        (
            own.number().expect("a command"),
            own.number().expect("a tag"),
        )
    }

    #[test]
    fn a_server_gets_what_it_asks_for() {
        let (own, mut server) = UnixStream::pair().expect("two ends");
        let serves = std::thread::spawn(move || {
            for wanted in [
                command::AUTH,
                command::SET_CLIENT_NAME,
                command::CREATE_PLAYBACK_STREAM,
            ] {
                let (_, bytes) = has(&mut server);
                let (command, tag) = command(&bytes);
                assert_eq!(command, wanted);
                // The stream's number, that of its place in the device, and how much it wants.
                let reply = Says::new(command::REPLY, tag);
                says(&mut server, reply.number(7).number(1).number(4800 * 8));
            }
            let (channel, first) = has(&mut server);
            assert_eq!((channel, first), (7, vec![0; 480 * 8]));
            let (_, asked) = has(&mut server);
            let (of, tag) = command(&asked);
            assert_eq!(of, command::GET_PLAYBACK_LATENCY);
            // All that was written has been read, and the device has a fifth of a second.
            let reply = Says::new(command::REPLY, tag);
            let reply = reply
                .letter(b'U', &200_000u64.to_be_bytes())
                .letter(b'U', &[0; 8]);
            let reply = reply
                .truth(true)
                .letter(b'T', &[0; 8])
                .letter(b'T', &[0; 8]);
            let reply = reply
                .letter(b'r', &3840i64.to_be_bytes())
                .letter(b'r', &3840i64.to_be_bytes());
            says(&mut server, reply);
            let (channel, first) = has(&mut server);
            assert_eq!((channel, first.len()), (7, 4320 * 8));
            assert_eq!(first[4..8], 0.5f32.to_le_bytes());
            says(
                &mut server,
                Says::new(command::REQUEST, NOBODY)
                    .number(7)
                    .number(960 * 8),
            );
            server
        });
        let mut own = on(own).expect("a stream");
        let (count, _) = own.wants().expect("it is there").expect("it wants some");
        assert_eq!(count, 4320);
        own.takes(&vec![[0.25, 0.5]; count]).expect("it takes them");
        let (count, at) = own.wants().expect("it is there").expect("it wants more");
        assert_eq!(count, 960);
        let left = at.saturating_duration_since(Instant::now()).as_secs_f64();
        assert!((0.2..0.3).contains(&left), "{left}");
        drop(serves.join().expect("the server saw what it has to"));
        assert!(own.wants().is_err(), "it has gone");
    }
}
