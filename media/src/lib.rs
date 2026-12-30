//! What a file of sound or video says of itself, read from its container and never from its samples: ISO/IEC 14496-12 (MP4), Matroska
//! (RFC 9559, WebM), Ogg (RFC 3533), MPEG audio (ISO/IEC 11172-3), ADTS (ISO/IEC 13818-7), FLAC (RFC 9639) and WAVE.
//!
//! The bytes are a stranger's. A field that is cut off or that nothing follows ends the reading there, and nothing here is as deep as the
//! file wants it.

pub mod flac;
pub mod isobmff;
pub mod matroska;
mod mpeg;
pub mod ogg;
mod riff;
pub mod track;

/// What is known of a file before a sample of it is decoded.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Facts {
    /// In seconds, or infinite where the file does not say.
    pub duration: f64,
    /// The width and height at which its video is shown, or none for sound alone.
    pub size: Option<[u32; 2]>,
    /// How that video is coded.
    pub pictures: Option<Pictures>,
    pub has_sound: bool,
}

/// A coding of pictures.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pictures {
    H264,
    Vp8,
    Vp9,
    Av1,
}

/// Reads them, or none where the bytes are no container that Chrome knows. One of nothing that Chrome plays has neither a size nor sound.
pub fn facts(bytes: &[u8]) -> Option<Facts> {
    isobmff::facts(bytes)
        .or_else(|| matroska::facts(bytes))
        .or_else(|| ogg::facts(bytes))
        .or_else(|| riff::facts(bytes))
        .or_else(|| flac::facts(bytes))
        .or_else(|| mpeg::facts(bytes))
}

/// The first sound of a file, and where its samples are in that, or none of a file without any or of a kind of which nobody here plays the sound.
pub fn sound(bytes: &[u8]) -> Option<(track::Track, Vec<track::Sample>)> {
    samples(bytes, |of| !of.is_video())
        .or_else(|| riff::samples(bytes))
        .or_else(|| flac::samples(bytes))
        .or_else(|| mpeg::samples(bytes))
}

/// The first track of a file with a coding like that, whose samples are named one by one in it, and where these are.
pub fn samples(
    bytes: &[u8],
    is_one: impl Fn(&track::Codec) -> bool,
) -> Option<(track::Track, Vec<track::Sample>)> {
    isobmff::samples(bytes, &is_one).or_else(|| matroska::samples(bytes, is_one))
}

/// The number in `count` bytes there, the highest first.
fn number(bytes: &[u8], at: usize, count: usize) -> Option<u64> {
    let field = bytes.get(at..at.checked_add(count)?)?;
    let more = |all: u64, byte: &u8| all << 8 | u64::from(*byte);
    Some(field.iter().fold(0, more))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_no_media_has_no_facts() {
        for bytes in [
            &b""[..],
            b"<!DOCTYPE html>",
            b"RIFF",
            b"OggS",
            &[0x1A, 0x45, 0xDF, 0xA3],
            &[0; 64],
        ] {
            assert_eq!(facts(bytes), None);
        }
    }

    /// Each start of a file is read without a panic.
    #[test]
    fn a_file_may_end_anywhere() {
        let sizes = [(b"ftyp", 16u32), (b"moov", 124), (b"mvhd", 116)];
        let mut file = Vec::new();
        for (name, size) in sizes {
            file.extend(size.to_be_bytes());
            file.extend(name);
            if name == b"ftyp" {
                file.extend(b"isom\0\0\0\0");
            }
        }
        file.extend([0; 108]);
        for end in 0..file.len() {
            let _ = facts(&file[..end]);
        }
    }
}
