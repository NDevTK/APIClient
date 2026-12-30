//! Beside ffprobe 6.1: `testdata/<name>.txt` has a line for each packet of the file, with the number of its track, when it is shown and decoded, its
//! length, its place and whether it is a key frame. ffmpeg made the files, of a test picture and a sine.

use super::{Boxes, fragment, movie};
use crate::track::{Codec, Sample};

const WHOLE: &[u8] = include_bytes!("../testdata/whole.mp4");
const PIECES: &[u8] = include_bytes!("../testdata/pieces.mp4");

/// Every sample of the file, by the numbers of the tracks. `at` stands before each box, whose own first byte is 8 before what is in it.
fn all(bytes: &[u8]) -> Result<Vec<(u32, Sample)>, fragment::Refused> {
    let (mut all, mut has) = (Vec::new(), None);
    for (name, content) in Boxes(bytes) {
        let at = content.as_ptr().addr() - bytes.as_ptr().addr() - 8;
        let (movie, tracks) = has.get_or_insert((content, Vec::new()));
        match name {
            b"moov" => {
                *movie = content;
                *tracks = movie::tracks(content).collect();
                for of in tracks.iter() {
                    let id = of.track.id;
                    all.extend(
                        of.samples()
                            .into_iter()
                            .flatten()
                            .take(1000)
                            .map(|of| (id, of)),
                    );
                }
            }
            b"moof" => {
                for (id, of) in fragment::samples(content, at as u64, (movie, tracks))? {
                    all.extend(of.into_iter().map(|of| (id, of)));
                }
            }
            _ => {}
        }
    }
    all.sort_by_key(|(id, _)| *id);
    Ok(all)
}

#[test]
fn the_samples_are_those_that_ffprobe_finds() {
    let (whole, pieces) = (
        include_str!("../testdata/whole.txt"),
        include_str!("../testdata/pieces.txt"),
    );
    for (bytes, wanted) in [(WHOLE, whole), (PIECES, pieces)] {
        let said = all(bytes)
            .expect("a good file")
            .into_iter()
            .map(|(id, of)| {
                let is_key = if of.is_sync { "K" } else { "_" };
                let Sample {
                    shown,
                    decoded,
                    length,
                    at,
                    ..
                } = of;
                format!("{id} {shown} {decoded} {length} {at} {is_key}\n")
            });
        assert_eq!(said.collect::<String>(), wanted);
    }
}

#[test]
fn a_sample_is_as_long_as_the_next_one_is_behind_it() {
    for bytes in [WHOLE, PIECES] {
        for pair in all(bytes).expect("a good file").windows(2) {
            let [(a, one), (b, next)] = pair else {
                unreachable!("two each");
            };
            assert!(a != b || one.decoded + i64::from(one.duration) == next.decoded);
        }
    }
}

#[test]
fn a_track_says_what_its_decoder_is_to_know() {
    let movie = super::find(WHOLE, &[b"moov"]).expect("a movie");
    let tracks: Vec<_> = movie::tracks(movie).map(|of| of.track).collect();
    let [video, sound] = &tracks[..] else {
        panic!("two tracks");
    };
    assert!(matches!(&video.codec, Codec::Avc(of) if of[..2] == [1, 100]));
    assert_eq!((video.scale, video.coded), (10240, Some([64, 48])));
    assert!(matches!(&sound.codec, Codec::Aac(of) if of[..2] == [0x15, 0x88]));
    assert_eq!((sound.scale, sound.coded), (8000, None));
}

/// Nor is there a panic where any one byte is another.
#[test]
fn a_file_may_end_anywhere() {
    for bytes in [WHOLE, PIECES] {
        for end in 0..bytes.len() {
            _ = all(&bytes[..end]);
        }
        let mut other = bytes.to_vec();
        for at in 0..bytes.len() {
            for bit in [0xFF, 0x80, 1] {
                other[at] ^= bit;
                _ = all(&other);
                other[at] ^= bit;
            }
        }
    }
}

/// A box of this name.
fn boxed(name: &[u8; 4], content: &[u8]) -> Vec<u8> {
    let size = (content.len() as u32 + 8).to_be_bytes();
    [&size[..], name, content].concat()
}

fn numbers(of: &[u32]) -> Vec<u8> {
    of.iter().flat_map(|of| of.to_be_bytes()).collect()
}

/// Four thousand million samples in a few bytes take no memory, and one sees the last there is.
#[test]
fn a_table_may_say_more_samples_than_there_can_be() {
    let table = [
        boxed(b"stts", &numbers(&[0, 1, u32::MAX, 1])),
        boxed(b"stsz", &numbers(&[0, 1, u32::MAX])),
        boxed(b"stsc", &numbers(&[0, 2, 1, 2, 1, 2, u32::MAX, 1])),
        boxed(b"stco", &numbers(&[0, 2, 100, 7])),
    ];
    let table = table.concat();
    let samples = super::tables::Samples::of(&table, 0).expect("a table");
    let some: Vec<_> = samples.take(4).map(|of| (of.at, of.decoded)).collect();
    assert_eq!(some, [(100, 0), (101, 1), (7, 2), (8, 3)]);
}
