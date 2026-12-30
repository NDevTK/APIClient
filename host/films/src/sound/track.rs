//! The samples of a film's sound by their places, decoded as they are asked for, with two channels whatever it has.

use std::collections::VecDeque;

use apiclient_messages::films::{Coding, Does};
use media::track::Codec;
use sound::aac::{Aac, Config};
use sound::mp3::Mp3;
use sound::pcm::Pcm;
use sound::{Sound, Wrong};

use super::Pair;
use crate::strip::{Head, Held, Strip, shots};

enum Decoder {
    Aac(Box<Aac>),
    Mp3(Box<Mp3>),
    Pcm(Pcm),
}

impl Decoder {
    fn new(head: &Head) -> Result<Decoder, Wrong> {
        match head.coding {
            Coding::Aac => {
                Config::read(&head.record).map(|of| Decoder::Aac(Box::new(Aac::new(of))))
            }
            Coding::Mp3 => Ok(Decoder::Mp3(Box::new(Mp3::new()))),
            Coding::Pcm => Pcm::new(&head.record).map(Decoder::Pcm),
            Coding::Avc | Coding::Other => Err(Wrong::Unknown("a coding of sound")),
        }
    }

    fn decode(&mut self, bytes: &[u8]) -> Result<Sound, Wrong> {
        match self {
            Decoder::Aac(own) => own.decode(bytes),
            Decoder::Mp3(own) => own.decode(bytes),
            Decoder::Pcm(own) => Ok(own.decode(bytes)),
        }
    }

    /// How many frames before one it begins with, of which that one may be made too.
    fn before(&self) -> usize {
        match self {
            Decoder::Aac(_) => 2,
            // As far as the lines of a frame of 32 kilobits a second may lie in those before.
            Decoder::Mp3(_) => 8,
            Decoder::Pcm(_) => 0,
        }
    }
}

/// Chromium's ChannelMixingMatrix for two channels: what is in the middle, behind or low goes to both or to its side, by half its power.
fn two(sound: &Sound) -> Vec<Pair> {
    const HALF: f32 = std::f32::consts::FRAC_1_SQRT_2;
    let count = sound.channels.first().map_or(0, Vec::len);
    let of = |channel: usize, at: usize| sound.channels[channel].get(at).copied().unwrap_or(0.0);
    let all = sound.channels.len();
    let sample = |at: usize| {
        if all < 3 {
            return [of(0, at), of(all - 1, at)];
        }
        let mut both = HALF * of(2, at);
        let mut rest = 3;
        // The low one is there with six channels and more.
        if all >= 6 {
            both += HALF * of(3, at);
            rest = 4;
        }
        let mut own = [of(0, at) + both, of(1, at) + both];
        if (all - rest) % 2 == 1 {
            let behind = HALF * of(all - 1, at);
            own = own.map(|of| of + behind);
        }
        for channel in rest..all - (all - rest) % 2 {
            own[(channel - rest) % 2] += HALF * of(channel, at);
        }
        own
    };
    (0..count).map(sample).collect()
}

#[derive(Default)]
pub struct Track {
    strip: Strip,
    /// With the number of the head that it is for.
    decoder: Option<(u32, Decoder)>,
    /// Which sample it takes next.
    next: usize,
    /// What is decoded: from which place on, and how many a second has.
    ready: VecDeque<Pair>,
    from: i64,
    rate: u32,
}

impl Track {
    /// That of the first sound in a file, if it has one that is decoded here.
    pub fn of_file(file: Held) -> Track {
        let mut own = Track::default();
        if let Some((track, samples)) = media::sound(&file) {
            let (coding, record) = match &track.codec {
                Codec::Aac(record) => (Coding::Aac, record.clone()),
                Codec::Mp3 => (Coding::Mp3, Box::default()),
                Codec::Pcm(record) => (Coding::Pcm, record.clone()),
                _ => return own,
            };
            if u32::try_from(samples.len()).is_ok() {
                let shots = shots(&track, &samples);
                own.strip = Strip::of_file(Head { coding, record }, shots, file);
            }
        }
        own
    }

    pub fn does(&mut self, does: &Does) {
        if self.strip.does(does) {
            self.forgets();
        }
    }

    /// Nothing is decoded that is asked for next.
    pub fn forgets(&mut self) {
        self.ready.clear();
        (self.rate, self.next) = (0, 0);
    }

    pub fn is_empty(&self) -> bool {
        self.strip.all().is_empty()
    }

    /// How many samples a second it has, once something is decoded.
    pub fn rate(&mut self, time: f64) -> Option<u32> {
        if self.rate == 0 {
            self.begins(time);
        }
        (self.rate != 0).then_some(self.rate)
    }

    /// Decodes from what is heard at a time in seconds on.
    fn begins(&mut self, time: f64) {
        self.ready.clear();
        self.rate = 0;
        let all = self.strip.all();
        let micros = (time * 1e6) as i64;
        let at = all
            .partition_point(|of| of.shown <= micros)
            .saturating_sub(1);
        self.decoder = None;
        self.next = at;
        self.prepares();
        let before = self.decoder.as_ref().map_or(0, |(_, of)| of.before());
        self.next = at.saturating_sub(before);
        while self.rate == 0 && self.next < self.strip.all().len() {
            self.decodes();
        }
    }

    /// Has the decoder of the next sample.
    fn prepares(&mut self) {
        let Some(of) = self.strip.all().get(self.next) else {
            return;
        };
        let (number, head) = self.strip.find(of.name).head;
        if self.decoder.as_ref().map(|(own, _)| *own) != Some(number) {
            let new = head.and_then(|head| Decoder::new(head).ok());
            self.decoder = new.map(|new| (number, new));
        }
    }

    /// Decodes one more. What is no sound is silent, for as long as its place says.
    fn decodes(&mut self) {
        self.prepares();
        let of = self.strip.all()[self.next];
        self.next += 1;
        let found = self.strip.find(of.name);
        let decoder = self.decoder.as_mut().map(|(_, of)| of);
        let sound = decoder.zip(found.bytes).map(|(of, bytes)| of.decode(bytes));
        let Some(Ok(sound)) = sound else {
            return;
        };
        if sound.rate == 0 || sound.channels.is_empty() {
            return;
        }
        if self.rate != sound.rate {
            self.ready.clear();
            self.rate = sound.rate;
        }
        let place = (i128::from(of.shown) * i128::from(sound.rate) + 500_000).div_euclid(1_000_000);
        let place = place as i64;
        let ends = self.from + self.ready.len() as i64;
        /// Its times are whole microseconds, so that a sample that follows another may be this far from it.
        const NEAR: i64 = 2;
        /// More that is missing is no gap, but another place.
        const GAP: i64 = 1 << 20;
        match place - ends {
            _ if self.ready.is_empty() => self.from = place,
            gap if gap.abs() <= NEAR => {}
            gap @ 0..GAP => self.ready.extend((0..gap).map(|_| [0.0; 2])),
            _ => {
                self.ready.clear();
                self.from = place;
            }
        }
        self.ready.extend(two(&sound));
    }

    /// The samples from a place on, silent where there are none. Half a second before them stays, since the mixer may ask for some once more.
    pub fn reads(&mut self, from: i64, to: &mut [Pair]) {
        let first = from.max(0);
        let there = self.from + self.ready.len() as i64;
        let is_near = (self.from..=there + i64::from(self.rate) / 4).contains(&first);
        // Behind the last one there is nothing to look for.
        let is_over = first >= self.from && self.next >= self.strip.all().len();
        if !is_near && !is_over {
            self.begins(first as f64 / f64::from(self.rate.max(1)));
        }
        let ends = from + to.len() as i64;
        while self.from + (self.ready.len() as i64) < ends && self.next < self.strip.all().len() {
            self.decodes();
        }
        for (at, to) in (from..).zip(to) {
            let own = usize::try_from(at - self.from).ok();
            let own = own.and_then(|own| self.ready.get(own)).copied();
            *to = own.unwrap_or_default();
        }
        let old = from - self.from - i64::from(self.rate) / 2;
        let old = usize::try_from(old).unwrap_or(0);
        let old = old.min(self.ready.len());
        self.ready.drain(..old);
        self.from += old as i64;
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// 0.6 seconds of 44100 samples, in AAC.
    pub const SOUND: &[u8] = include_bytes!("../../../../sound/tests/sounds/lc.mp4");
    const LAYER_THREE: &[u8] = include_bytes!("../../../../sound/tests/sounds/layer3.mp3");

    fn size(of: &[Pair]) -> f32 {
        of.iter().map(|of| of[0] * of[0] + of[1] * of[1]).sum()
    }

    #[test]
    fn a_place_has_the_same_sound_whichever_was_asked_for_before() {
        for file in [SOUND, LAYER_THREE] {
            let mut track = Track::of_file(Box::new(file));
            assert_eq!(track.rate(0.0), Some(44100));
            let mut all = vec![Pair::default(); 30000];
            track.reads(0, &mut all);
            assert!(size(&all[4000..20000]) > 100.0);
            for from in [20000, 3000, 12345, 12000, 0] {
                let mut some = [Pair::default(); 500];
                track.reads(from, &mut some);
                let wanted = &all[from as usize..][..500];
                let apart = some.iter().zip(wanted);
                let apart = apart.map(|(a, b)| (a[0] - b[0]).abs().max((a[1] - b[1]).abs()));
                let most = apart.fold(0.0, f32::max);
                assert!(most < 1e-4, "{from}: {most}");
            }
            let mut none = [[1.0; 2]; 100];
            track.reads(60000, &mut none);
            assert_eq!(size(&none), 0.0);
        }
    }

    #[test]
    fn what_is_behind_goes_to_its_side() {
        let sound = |count: usize| Sound {
            rate: 48000,
            channels: (0..count).map(|of| vec![(of + 1) as f32]).collect(),
        };
        let near = |own: Pair, wanted: Pair| {
            assert!(
                (own[0] - wanted[0]).abs() + (own[1] - wanted[1]).abs() < 1e-4,
                "{own:?}"
            );
        };
        const H: f32 = std::f32::consts::FRAC_1_SQRT_2;
        near(two(&sound(1))[0], [1.0, 1.0]);
        near(two(&sound(2))[0], [1.0, 2.0]);
        near(two(&sound(3))[0], [1.0 + 3.0 * H, 2.0 + 3.0 * H]);
        near(two(&sound(4))[0], [1.0 + 7.0 * H, 2.0 + 7.0 * H]);
        near(two(&sound(6))[0], [1.0 + 12.0 * H, 2.0 + 13.0 * H]);
    }
}
