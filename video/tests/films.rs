//! Small films of our own beside what ffmpeg 6.1 makes of them (`ffmpeg -i <film> -fps_mode passthrough -f framecrc -`, with libdav1d for AV1): a sum of all samples of each picture.

use media::track::{Codec, Sample};
use video::{Budget, Decoder, Frame, Work};

/// Adler-32 as `framecrc` has it, which begins at 0.
fn sum(frame: &Frame) -> u32 {
    let (mut one, mut other) = (0u32, 0u32);
    for plane in 0..3 {
        let [wide, high] = [0, 1].map(|of| match plane {
            0 => 1,
            _ => 1 << frame.halves[of],
        });
        let [left, right, top, bottom] = frame.crop.map(|of| of as usize);
        // A column or row that is half of one is one.
        let end = (frame.width - right).div_ceil(wide);
        let mut adds = |byte: u8| {
            one = (one + u32::from(byte)) % 65521;
            other = (other + one) % 65521;
        };
        for row in top / high..(frame.height - bottom).div_ceil(high) {
            let columns = left / wide..end;
            match frame.depth {
                8 => (frame.row::<u8>(plane, row)[columns].iter()).for_each(|of| adds(*of)),
                _ => {
                    let row = frame.row::<u16>(plane, row)[columns].iter();
                    row.flat_map(|of| of.to_le_bytes()).for_each(&mut adds);
                }
            }
        }
    }
    other << 16 | one
}

fn read(film: &[u8]) -> (Decoder, Vec<Sample>) {
    let (track, samples) = media::samples(film, Codec::is_video).expect("a film");
    let budget = Budget::new(1 << 28);
    let decoder = match &track.codec {
        Codec::Avc(record) => Decoder::h264(record, budget).expect("its parameters"),
        Codec::Vp9 => Decoder::vp9(budget),
        Codec::Av1(_) => Decoder::av1(budget),
        _ => panic!("a film that is decoded here"),
    };
    (decoder, samples)
}

fn bytes<'a>(film: &'a [u8], of: &Sample) -> &'a [u8] {
    &film[of.at as usize..][..of.length as usize]
}

fn check(film: &[u8], sums: &str) {
    let (mut decoder, samples) = read(film);
    let mut shown: Vec<(i64, u32)> = Vec::new();
    for of in &samples {
        let (frame, works) = decoder.begins(bytes(film, of)).expect("a picture");
        for work in works {
            work.run().expect("a whole one");
        }
        shown.push((of.shown, sum(&frame)));
    }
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

/// VP9 of two passes: frames that are not shown, two references for a block, and each size of block and transform.
#[test]
fn a_film_of_vp9_is_what_ffmpeg_makes_of_it() {
    let film = include_bytes!("films/vp9.webm");
    check(film, include_str!("films/vp9.txt"));
}

/// The transform without loss, of an odd number of columns and rows.
#[test]
fn a_film_of_vp9_without_loss_is_what_ffmpeg_makes_of_it() {
    let film = include_bytes!("films/lossless.webm");
    check(film, include_str!("films/lossless.txt"));
}

/// AV1 with frames that are not shown, motion of the whole frame, each of the filters, and grain.
#[test]
fn a_film_of_av1_is_what_ffmpeg_makes_of_it() {
    let film = include_bytes!("films/av1.webm");
    check(film, include_str!("films/av1.txt"));
}

/// Ten bits for a sample, chroma that is not halved, the tools for screens, and an odd number of columns and rows.
#[test]
fn a_film_of_av1_with_ten_bits_is_what_ffmpeg_makes_of_it() {
    let film = include_bytes!("films/deep.mp4");
    check(film, include_str!("films/deep.txt"));
}

/// Works that run beside each other wait for what they take from one another.
#[test]
fn pictures_that_are_made_beside_each_other_are_the_same() {
    for (film, sums) in [
        (
            &include_bytes!("films/arithmetic.mp4")[..],
            include_str!("films/arithmetic.txt"),
        ),
        (
            include_bytes!("films/vp9.webm"),
            include_str!("films/vp9.txt"),
        ),
        (
            include_bytes!("films/av1.webm"),
            include_str!("films/av1.txt"),
        ),
    ] {
        let (mut decoder, samples) = read(film);
        let mut frames = Vec::new();
        std::thread::scope(|scope| {
            for of in &samples {
                let (frame, works) = decoder.begins(bytes(film, of)).expect("a picture");
                for work in works {
                    scope.spawn(move || Work::run(work).expect("a whole one"));
                }
                frames.push((of.shown, frame));
            }
        });
        frames.sort_by_key(|of| of.0);
        let shown: Vec<String> = frames
            .iter()
            .map(|of| format!("0x{:08x}", sum(&of.1)))
            .collect();
        assert_eq!(shown, sums.lines().collect::<Vec<_>>());
    }
}

/// Any byte of a film may be another: what comes of that is a picture or an error.
#[test]
fn a_broken_film_ends_nothing() {
    let mut seed = 1u32;
    for (film, rounds) in [
        (&include_bytes!("films/arithmetic.mp4")[..], 300),
        (include_bytes!("films/vp9.webm"), 300),
        (include_bytes!("films/av1.webm"), 40),
        (include_bytes!("films/deep.mp4"), 40),
    ] {
        for _ in 0..rounds {
            let (mut decoder, samples) = read(film);
            for of in samples.iter().take(6) {
                let mut own = bytes(film, of).to_vec();
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let place = seed as usize % own.len();
                own[place] ^= 1 << (seed >> 29);
                if let Ok((_, works)) = decoder.begins(&own) {
                    works.into_iter().for_each(|of| _ = of.run());
                }
            }
        }
    }
}
