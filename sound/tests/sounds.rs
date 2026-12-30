//! Small sounds that ffmpeg wrote, beside what ffmpeg makes of them. Of each channel the text has for each 512 samples a sum in which each of seven that follow each other counts
//! otherwise.

use media::isobmff::{movie, outer};
use media::track::Codec;
use sound::aac::{Aac, Config};
use sound::flac::Flac;
use sound::mp3::Mp3;
use sound::opus::Opus;
use sound::vorbis::Vorbis;
use sound::{Sound, Wrong};

const LAYER_THREE: &[u8] = include_bytes!("sounds/layer3.mp3");
const LC: &[u8] = include_bytes!("sounds/lc.mp4");
/// 64 kilobits a second by the transform alone, and 24 with a voice's lower half.
const OPUS: &[u8] = include_bytes!("sounds/opus.webm");
const VOICE: &[u8] = include_bytes!("sounds/voice.webm");
const VORBIS: &[u8] = include_bytes!("sounds/vorbis.webm");
const FLAC: &[u8] = include_bytes!("sounds/flac.flac");

/// The frames of a sound of 64 kilobits a second and 44100 samples, each of which says whether it has a byte more.
fn frames_of_mp3(sound: &[u8]) -> Vec<&[u8]> {
    let mut rest = sound;
    let mut all = Vec::new();
    while rest.len() > 4 {
        let (own, more) = rest.split_at((208 + usize::from(rest[2] >> 1 & 1)).min(rest.len()));
        all.push(own);
        rest = more;
    }
    all
}

fn frames_of_mp4(film: &[u8]) -> (Config, Vec<&[u8]>) {
    let (_, content) = outer(film, b"moov").next().expect("its movie");
    let track = movie::tracks(content).next().expect("a track");
    let Codec::Aac(config) = &track.track.codec else {
        panic!("a sound of AAC");
    };
    let samples = track.samples().expect("its samples");
    let samples = samples.map(|of| &film[of.at as usize..][..of.length as usize]);
    (Config::read(config).expect("one of LC"), samples.collect())
}

/// What the decoder of a file is to know, and its frames.
fn frames_of(file: &[u8]) -> (Codec, Vec<&[u8]>) {
    let (track, samples) = media::sound(file).expect("a sound");
    let samples = samples
        .iter()
        .map(|of| &file[of.at as usize..][..of.length as usize]);
    (track.codec, samples.collect())
}

/// Each sum is no further than `near` from that of ffmpeg.
fn check(sounds: impl Iterator<Item = Result<Sound, Wrong>>, rate: u32, sums: &str, near: f64) {
    let mut all = [Vec::new(), Vec::new()];
    for sound in sounds {
        let sound = sound.expect("a frame");
        assert_eq!((sound.rate, sound.channels.len()), (rate, 2));
        for (all, own) in all.iter_mut().zip(sound.channels) {
            all.extend(own);
        }
    }
    let sums = sums
        .lines()
        .map(|line| line.split(' ').map(|of| of.parse::<f64>().expect("a sum")));
    let mut count = 0;
    for (at, line) in sums.enumerate() {
        for (wanted, own) in line.zip(&all) {
            let own = own[512 * at..][..512]
                .iter()
                .zip((512 * at..).map(|at| 1 + at % 7));
            let own: f64 = own.map(|(of, by)| f64::from(*of) * by as f64).sum();
            let own = own / 512.0 * 1e6;
            assert!((own - wanted).abs() < near, "{at}: {own} is not {wanted}");
            count += 1;
        }
    }
    assert!(count > 80, "{count}");
}

#[test]
fn a_sound_of_layer_three_is_what_ffmpeg_makes_of_it() {
    let mut decoder = Mp3::new();
    let frames = frames_of_mp3(LAYER_THREE).into_iter();
    check(
        frames.map(|of| decoder.decode(of)),
        44100,
        include_str!("sounds/layer3.txt"),
        2.0,
    );
}

#[test]
fn a_sound_of_aac_is_what_ffmpeg_makes_of_it() {
    let (config, frames) = frames_of_mp4(LC);
    let mut decoder = Aac::new(config);
    check(
        frames.into_iter().map(|of| decoder.decode(of)),
        44100,
        include_str!("sounds/lc.txt"),
        2.0,
    );
}

fn opus(file: &[u8]) -> (Opus, Vec<&[u8]>) {
    match frames_of(file) {
        (Codec::Opus(record), frames) => (Opus::new(&record).expect("its header"), frames),
        (codec, _) => panic!("{codec:?}"),
    }
}

/// ffmpeg has the samples of libopus in 16 bits.
#[test]
fn a_sound_of_opus_is_what_libopus_makes_of_it() {
    for (file, sums) in [
        (OPUS, include_str!("sounds/opus.txt")),
        (VOICE, include_str!("sounds/voice.txt")),
    ] {
        let (mut decoder, frames) = opus(file);
        check(
            frames.into_iter().map(|of| decoder.decode(of)),
            48000,
            sums,
            9.0,
        );
    }
}

fn vorbis() -> (Box<[u8]>, Vec<&'static [u8]>) {
    match frames_of(VORBIS) {
        (Codec::Vorbis(record), frames) => (record, frames),
        (codec, _) => panic!("{codec:?}"),
    }
}

#[test]
fn a_sound_of_vorbis_is_what_ffmpeg_makes_of_it() {
    let (record, frames) = vorbis();
    let mut decoder = Vorbis::new(&record).expect("its headers");
    let sums = include_str!("sounds/vorbis.txt");
    check(
        frames.into_iter().map(|of| decoder.decode(of)),
        44100,
        sums,
        2.0,
    );
}

fn flac() -> (Flac, Vec<&'static [u8]>) {
    match frames_of(FLAC) {
        (Codec::Flac(info), frames) => (Flac::new(&info).expect("its information"), frames),
        (codec, _) => panic!("{codec:?}"),
    }
}

#[test]
fn a_sound_of_flac_is_what_it_was() {
    let (decoder, frames) = flac();
    let sums = include_str!("sounds/flac.txt");
    let sounds = frames.into_iter().map(|of| decoder.decode(of));
    check(sounds, 44100, sums, 0.51);
}

/// Any bit of a frame may be another: what comes of that is a sound or an error.
#[test]
fn a_broken_sound_ends_nothing() {
    let mut seed = 1u32;
    let mut damaged = |frame: &[u8]| {
        let mut frame = frame.to_vec();
        for _ in 0..3 {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let at = seed as usize % frame.len();
            frame[at] ^= 1 << (seed >> 29);
        }
        frame
    };
    let (mut config, aac) = frames_of_mp4(LC);
    let mut mp3 = Mp3::new();
    for is_doubled in [false, true] {
        config.doubled = is_doubled.then_some(88200);
        let mut decoder = Aac::new(config.clone());
        for _ in 0..20 {
            for frame in &aac {
                _ = decoder.decode(&damaged(frame));
            }
            for frame in frames_of_mp3(LAYER_THREE) {
                _ = mp3.decode(&damaged(frame));
            }
        }
    }
    for file in [OPUS, VOICE] {
        let (mut decoder, frames) = opus(file);
        for frame in (0..20).flat_map(|_| &frames) {
            _ = decoder.decode(&damaged(frame));
        }
    }
    let (decoder, frames) = flac();
    for frame in (0..200).flat_map(|_| &frames) {
        _ = decoder.decode(&damaged(frame));
    }
    let (record, frames) = vorbis();
    for _ in 0..200 {
        if let Ok(mut decoder) = Vorbis::new(&damaged(&record)) {
            for frame in &frames {
                _ = decoder.decode(&damaged(frame));
            }
        }
    }
}
