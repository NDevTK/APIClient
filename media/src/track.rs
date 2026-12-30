//! What a file has for a decoder: its tracks, and where each sample of a track lies and when it is shown. Whoever decodes reads no container.

/// The codec of a track, with what the container has of it for the decoder.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Codec {
    /// ISO/IEC 14496-15 §5.3.3.1 AVCDecoderConfigurationRecord, as it stands.
    Avc(Box<[u8]>),
    Vp8,
    Vp9,
    /// AV1 Codec ISO Media File Format Binding §2.3 AV1 Codec Configuration Box, as it stands.
    Av1(Box<[u8]>),
    /// ISO/IEC 14496-3 §1.6.2.1 AudioSpecificConfig.
    Aac(Box<[u8]>),
    Mp3,
    /// RFC 7845 §5.1 Identification Header, with its first eight letters.
    Opus(Box<[u8]>),
    /// Matroska codec specifications, A_VORBIS: the three packets that a stream of it begins with, behind their count and the sizes of two.
    Vorbis(Box<[u8]>),
    /// Encapsulation of FLAC in ISOBMFF §3.3.2 FLAC Specific Box.
    Flac(Box<[u8]>),
    /// The format chunk of a WAVE file, whose samples are not coded.
    Pcm(Box<[u8]>),
}

impl Codec {
    pub fn is_video(&self) -> bool {
        matches!(
            self,
            Codec::Avc(_) | Codec::Vp8 | Codec::Vp9 | Codec::Av1(_)
        )
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Track {
    pub id: u32,
    pub codec: Codec,
    /// Whether its samples are encrypted, which nothing here plays.
    pub is_encrypted: bool,
    /// How many units of its times a second has, which are 1 at least.
    pub scale: u32,
    /// The size of a picture as it is coded, or none of sound.
    pub coded: Option<[u32; 2]>,
}

/// What a decoder takes at once: a picture, or some of a sound.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Sample {
    /// Its first byte, and how many it has.
    pub at: u64,
    pub length: u32,
    /// When it is decoded and when it is shown, and for how long, in the units of its track.
    pub decoded: i64,
    pub shown: i64,
    pub duration: u32,
    /// Whether a decoder can begin with it.
    pub is_sync: bool,
}

/// The time in microseconds, in which Chrome counts: what is less than one is cut off.
pub fn micros(units: i64, scale: u32) -> i64 {
    let micros = i128::from(units) * 1_000_000 / i128::from(scale.max(1));
    i64::try_from(micros).unwrap_or(if units < 0 { i64::MIN } else { i64::MAX })
}
