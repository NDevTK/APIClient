//! RFC 6716 Definition of the Opus Audio Codec, with RFC 8251, and the header that its files have (RFC 7845 §5.1).

mod celt;
mod packet;
mod range;
mod silk;

use crate::{Sound, Wrong};
use celt::{Celt, Frame};
use packet::{Kind, Mode, frames};
use range::Range;
use silk::Silk;

/// RFC 7845 §5.1 Identification Header: how the channels come from streams of one or two.
pub struct Opus {
    streams: Vec<Stream>,
    /// Which channel of all streams each is, or none.
    channels: Vec<Option<usize>>,
    gain: f32,
}

/// 2.5 ms, over which one way of coding goes over into another.
const FADE: usize = 120;

struct Stream {
    channels: usize,
    silk: Silk,
    celt: Celt,
    /// The mode of the last frame, and whether its end was coded for the next one too (§4.5.1).
    last: Option<Mode>,
    is_prepared: bool,
    fade: [f32; FADE],
}

/// How many samples the decoder makes before the sound begins, by its header.
pub fn delay(record: &[u8]) -> Option<u16> {
    let own = record.strip_prefix(b"OpusHead")?.get(2..4)?;
    Some(u16::from_le_bytes(own.try_into().ok()?))
}

/// How many samples a packet has, or none of one that is broken.
pub fn long(packet: &[u8]) -> Option<usize> {
    let (kind, frames, _) = frames(packet, true).or_else(|| frames(packet, false))?;
    Some(kind.long * frames.len())
}

impl Opus {
    pub fn new(record: &[u8]) -> Result<Opus, Wrong> {
        let own = record.strip_prefix(b"OpusHead").ok_or(Wrong::Broken)?;
        let ([version, count, _, _, _, _, _, _, gain @ .., family], rest) =
            own.split_first_chunk::<11>().ok_or(Wrong::Broken)?;
        let count = usize::from(*count);
        if version >> 4 != 0 || count == 0 {
            return Err(Wrong::Broken);
        }
        // §5.1.1 Channel Mapping
        let (streams, both, channels) = match family {
            0 if count <= 2 => (1, count - 1, (0..count).map(Some).collect()),
            1 if count <= 8 => {
                let ([streams, both], table) = rest.split_first_chunk().ok_or(Wrong::Broken)?;
                let [streams, both] = [streams, both].map(|of| usize::from(*of));
                let table = table.get(..count).ok_or(Wrong::Broken)?;
                let is_one = |of: &u8| *of == 255 || usize::from(*of) < streams + both;
                if streams == 0 || both > streams || !table.iter().all(is_one) {
                    return Err(Wrong::Broken);
                }
                let of = |of: &u8| (*of != 255).then_some(usize::from(*of));
                (streams, both, table.iter().map(of).collect())
            }
            0 | 1 => return Err(Wrong::Broken),
            _ => return Err(Wrong::Unknown("channels that are no loudspeakers'")),
        };
        let gain = f64::from(i16::from_le_bytes(*gain)) / 256.0;
        Ok(Opus {
            streams: (0..streams)
                .map(|at| Stream::new(1 + usize::from(at < both)))
                .collect(),
            channels,
            gain: math::pow(10.0, gain / 20.0) as f32,
        })
    }

    /// The samples of a packet, 48000 a second.
    pub fn decode(&mut self, packet: &[u8]) -> Result<Sound, Wrong> {
        let mut rest = packet;
        let last = self.streams.len() - 1;
        let mut all = Vec::with_capacity(2 * self.streams.len());
        for (at, stream) in self.streams.iter_mut().enumerate() {
            let (kind, frames, more) = frames(rest, at == last).ok_or(Wrong::Broken)?;
            rest = more;
            let mut own = vec![Vec::new(); stream.channels];
            for frame in frames {
                for (all, own) in own.iter_mut().zip(stream.decode(&kind, frame)) {
                    all.extend(own);
                }
            }
            all.extend(own);
        }
        let count = all[0].len();
        if all.iter().any(|of| of.len() != count) {
            return Err(Wrong::Broken);
        }
        let channel = |of: &Option<usize>| match of {
            Some(at) if self.gain == 1.0 => all[*at].clone(),
            Some(at) => all[*at].iter().map(|of| of * self.gain).collect(),
            None => vec![0.0; count],
        };
        Ok(Sound {
            rate: 48000,
            channels: crate::placed(self.channels.iter().map(channel).collect()),
        })
    }
}

impl Stream {
    fn new(channels: usize) -> Stream {
        Stream {
            channels,
            silk: Silk::new(),
            celt: Celt::new(channels),
            last: None,
            is_prepared: false,
            fade: celt::window(),
        }
    }

    /// §4.3 of 2.5 ms and more, up to the band that the sound's width has.
    fn celt(
        &mut self,
        range: &mut Range<'_>,
        kind: &Kind,
        long: usize,
        first: usize,
    ) -> Vec<Vec<f32>> {
        let frame = Frame {
            size: (long / 120).ilog2() as usize,
            channels: kind.channels,
            bands: first..[13, 17, 17, 19, 21][kind.wide],
        };
        self.celt.decode(range, &frame)
    }

    /// The samples of a frame, of each channel of the stream.
    ///
    /// Residual. Not covered: §4.4 Packet Loss Concealment, which a frame of no bytes asks for (its sender had nothing to say), and the end of one mode where the next frame is of
    /// another without a word of that. The next diff builds: the last sound over again, ever less loud. Absence shows as: full silence between two words of a voice, and a click where
    /// a file goes from one mode to another that no encoder of today writes.
    fn decode(&mut self, kind: &Kind, bytes: &[u8]) -> Vec<Vec<f32>> {
        if bytes.len() < 2 {
            return vec![vec![0.0; kind.long]; self.channels];
        }
        let mode = kind.mode;
        let mut range = Range::new(bytes);
        let mut voice = Vec::new();
        if mode != Mode::Celt {
            if self.last == Some(Mode::Celt) {
                self.silk = Silk::new();
            }
            let pace = [8, 12, 16, 16, 16][kind.wide];
            voice = self
                .silk
                .decode(&mut range, kind.channels, pace, kind.long / 48);
        }
        // §4.5.1 Transition Side Information (Redundancy)
        let more = if mode == Mode::Hybrid { 20 } else { 0 };
        let mut again: Option<(bool, &[u8])> = None;
        if mode != Mode::Celt
            && range.tell() + 17 + more <= range.size()
            && (mode == Mode::Silk || range.bit(12))
        {
            let is_first = range.bit(1);
            let size = match mode {
                Mode::Hybrid => range.uniform(256) as usize + 2,
                _ => bytes.len() - range.tell().div_ceil(8),
            };
            if let Some(left) = bytes
                .len()
                .checked_sub(size)
                .filter(|left| 8 * left >= range.tell())
            {
                range.shortens(size);
                again = Some((is_first, &bytes[left..]));
            }
        }
        let before = match again {
            Some((true, bytes)) => Some(self.celt(&mut Range::new(bytes), kind, 240, 0)),
            _ => None,
        };
        let mut all = match mode {
            Mode::Silk => vec![vec![0.0; kind.long]; self.channels],
            _ => {
                if self.last.is_some_and(|last| last != mode) && !self.is_prepared {
                    self.celt.resets();
                }
                self.celt(
                    &mut range,
                    kind,
                    kind.long,
                    if mode == Mode::Celt { 0 } else { 17 },
                )
            }
        };
        if mode == Mode::Silk
            && self.last == Some(Mode::Hybrid)
            && !(before.is_some() && self.is_prepared)
        {
            // What the last frame has yet of the upper bands.
            let rest = self.celt(&mut Range::new(&[0xFF; 2]), kind, 120, 0);
            for (all, rest) in all.iter_mut().zip(rest) {
                all[..FADE].copy_from_slice(&rest);
            }
        }
        for (at, all) in all.iter_mut().enumerate() {
            if let Some(voice) = voice.get(at.min(voice.len().saturating_sub(1))) {
                all.iter_mut()
                    .zip(voice)
                    .for_each(|(all, voice)| *all += f32::from(*voice) / 32768.0);
            }
        }
        if let Some(before) = &before {
            for (all, before) in all.iter_mut().zip(before) {
                all[..FADE].copy_from_slice(&before[..FADE]);
                let was = before[FADE..].to_vec();
                fades(&self.fade, &was, &mut all[FADE..], true);
            }
        }
        if let Some((false, bytes)) = again {
            self.celt.resets();
            let next = self.celt(&mut Range::new(bytes), kind, 240, 0);
            for (all, next) in all.iter_mut().zip(next) {
                fades(
                    &self.fade,
                    &next[FADE..],
                    &mut all[kind.long - FADE..],
                    false,
                );
            }
        }
        self.last = Some(mode);
        self.is_prepared = matches!(again, Some((false, _)));
        all
    }
}

/// Goes over 2.5 ms from another sound to this one, or from this one to the other.
fn fades(by: &[f32; FADE], other: &[f32], to: &mut [f32], is_from: bool) {
    for ((to, other), by) in to.iter_mut().zip(other).zip(by) {
        let by = by * by;
        let by = if is_from { by } else { 1.0 - by };
        *to = by * *to + (1.0 - by) * other;
    }
}
