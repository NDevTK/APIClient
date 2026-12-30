//! Small films of our own beside what ffmpeg 6.1 makes of them (`ffmpeg -i <film> -f framecrc -`): a sum of all samples of each picture.

use media::track::Codec;
use video::Budget;
use video::h264::{Decoder, Frame};

/// Adler-32 as `framecrc` has it, which begins at 0.
fn sum(frame: &Frame) -> u32 {
    let (mut one, mut other) = (0u32, 0u32);
    for (i, plane) in frame.planes.iter().enumerate() {
        let part = if i == 0 { 1 } else { 2 };
        let [left, right, top, bottom] = frame.crop.map(|of| of as usize / part);
        let (width, height) = (frame.width / part, frame.height / part);
        for row in plane
            .samples
            .chunks(plane.stride)
            .take(height - bottom)
            .skip(top)
        {
            for of in &row[left..width - right] {
                one = (one + u32::from(*of)) % 65521;
                other = (other + one) % 65521;
            }
        }
    }
    other << 16 | one
}

fn check(film: &[u8], sums: &str) {
    let mut at = 0;
    let movie = loop {
        let long = u32::from_be_bytes(film[at..at + 4].try_into().expect("a box")) as usize;
        if &film[at + 4..at + 8] == b"moov" {
            break &film[at + 8..at + long];
        }
        at += long;
    };
    let mut tracks = media::isobmff::movie::tracks(movie);
    let film_track = tracks.next().expect("a track");
    let Codec::Avc(record) = &film_track.track.codec else {
        panic!("a film of H.264");
    };
    let mut decoder = Decoder::new(record, Budget::new(1 << 28)).expect("its parameters");
    let samples = film_track.samples().expect("its samples");
    let mut shown: Vec<(i64, u32)> = samples
        .map(|of| {
            let bytes = &film[of.at as usize..][..of.length as usize];
            (of.shown, sum(&decoder.decode(bytes).expect("a picture")))
        })
        .collect();
    shown.sort_unstable();
    let shown: Vec<String> = shown.iter().map(|of| format!("0x{:08x}", of.1)).collect();
    assert_eq!(shown, sums.lines().collect::<Vec<_>>());
}

/// CABAC, pictures of all three kinds with four references, blocks of 8x8 and lists of scales of their own, and a size that is no whole macroblocks.
#[test]
fn a_film_of_the_high_profile_is_what_ffmpeg_makes_of_it() {
    let film = include_bytes!("films/arithmetic.mp4");
    check(film, include_str!("films/arithmetic.txt"));
}

/// CAVLC, three slices in each picture, direct motion by time, and intra blocks that read none that moves.
#[test]
fn a_film_of_the_main_profile_is_what_ffmpeg_makes_of_it() {
    let film = include_bytes!("films/lengths.mp4");
    check(film, include_str!("films/lengths.txt"));
}

/// Any byte of a film may be another: what comes of that is a picture or an error.
#[test]
fn a_broken_film_ends_nothing() {
    let film = include_bytes!("films/arithmetic.mp4");
    let at = film
        .windows(4)
        .position(|of| of == b"mdat")
        .expect("its samples")
        + 4;
    let movie = film
        .windows(4)
        .position(|of| of == b"moov")
        .expect("its movie")
        + 4;
    let tracks = media::isobmff::movie::tracks(&film[movie..]).next();
    let track = tracks.expect("a track");
    let Codec::Avc(record) = &track.track.codec else {
        panic!("a film of H.264");
    };
    let samples: Vec<_> = track.samples().expect("its samples").collect();
    let mut seed = 1u32;
    for _ in 0..300 {
        let mut film = film.to_vec();
        for _ in 0..4 {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let place = at + seed as usize % (film.len() - at);
            film[place] ^= 1 << (seed >> 29);
        }
        let mut decoder = Decoder::new(record, Budget::new(1 << 28)).expect("its parameters");
        for of in samples.iter().take(6) {
            _ = decoder.decode(&film[of.at as usize..][..of.length as usize]);
        }
    }
}
