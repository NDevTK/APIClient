//! HTML §4.8.11.3 MIME types and RFC 6381, the "codecs" parameter: what a type says is in a file, and whether that is played. The rules for the names are
//! those of Chrome 159 (`media/base/{mime_util_internal,video_codec_string_parsers}.cc`), on Linux.
//!
//! Residual. Not covered: the playlists of HTTP Live Streaming, which Chrome plays by an element alone. The next diff builds: their reading, for a
//! path of the element. Absence shows as: `canPlayType` that says no to them, and a page that fills a MediaSource by a script of its own.

use media::Pictures;

/// What a codec's name says, without how it was made.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Family {
    H264,
    Vp8,
    Vp9,
    /// Its profiles from 1 on, which have more than 8 bits for a sample or another sampling than 4:2:0.
    Vp9Deep,
    Av1,
    Aac,
    Mp3,
    Opus,
    Flac,
    Vorbis,
    Pcm,
}

/// Those that are decoded in this browser, or whose sound at least has its time. It has a line more with each decoder.
pub const DECODED: &[Family] = &[
    Family::H264,
    Family::Vp9,
    Family::Av1,
    Family::Aac,
    Family::Mp3,
    Family::Opus,
    Family::Flac,
    Family::Vorbis,
    Family::Pcm,
];

const SOUNDS: [Family; 6] = [
    Family::Aac,
    Family::Mp3,
    Family::Opus,
    Family::Flac,
    Family::Vorbis,
    Family::Pcm,
];

/// All that Chrome 159 decodes everywhere, for a test that asks what it says.
pub const ALL: &[Family] = &[
    Family::H264,
    Family::Vp8,
    Family::Vp9,
    Family::Vp9Deep,
    Family::Av1,
    Family::Aac,
    Family::Mp3,
    Family::Opus,
    Family::Flac,
    Family::Vorbis,
    Family::Pcm,
];

impl From<Pictures> for Family {
    fn from(of: Pictures) -> Family {
        match of {
            Pictures::H264 => Family::H264,
            Pictures::Vp8 => Family::Vp8,
            Pictures::Vp9 => Family::Vp9,
            Pictures::Av1 => Family::Av1,
        }
    }
}

impl Family {
    pub fn is_video(self) -> bool {
        use Family::*;
        matches!(self, H264 | Vp8 | Vp9 | Vp9Deep | Av1)
    }
}

/// How sure a name is.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Sure {
    /// It says too little: no profile, or no level that is known.
    Vague,
    /// A profile that a decoder may not have.
    Rare,
    Whole,
}

fn two(digits: &str) -> Option<u32> {
    let is_two = digits.len() == 2 && digits.bytes().all(|byte| byte.is_ascii_digit());
    digits.parse().ok().filter(|_| is_two)
}

/// ISO/IEC 14496-15 Annex E: "avc1." and three numbers of two digits.
fn h264(profile: &str) -> Option<Sure> {
    let is_hex = profile.len() == 6 && profile.bytes().all(|byte| byte.is_ascii_hexdigit());
    let number = u32::from_str_radix(profile, 16).ok().filter(|_| is_hex)?;
    let is_level =
        matches!(number & 0xFF, 9..=13 | 20..=22 | 30..=32 | 40..=42 | 50..=52 | 60..=62);
    Some(match number >> 16 {
        0x42 | 0x4D | 0x58 | 0x64 | 0x6E if is_level => Sure::Whole,
        0x42 | 0x4D | 0x58 | 0x64 | 0x6E | 0x7A | 0xF4 => Sure::Rare,
        _ => return None,
    })
}

/// VP Codec ISO Media File Format Binding, "Codecs Parameter String".
fn vp9(rest: &str) -> Option<Sure> {
    let all: Option<Vec<u32>> = rest.split('.').map(two).collect();
    let all = all.filter(|all| (3..=8).contains(&all.len()))?;
    let is_level = matches!(all[1], 10 | 11 | 20 | 21 | 30 | 31 | 40 | 41 | 50..=52 | 60..=62);
    (all[0] <= 3 && is_level && matches!(all[2], 8 | 10 | 12)).then_some(Sure::Whole)
}

/// AV1 Codec ISO Media File Format Binding §5 Codecs Parameter String.
fn av1(rest: &str) -> Option<Sure> {
    let mut parts = rest.split('.');
    let (profile, level, depth) = (parts.next()?, parts.next()?, parts.next()?);
    let tier = level.strip_suffix(['M', 'H'])?;
    let is_level = two(tier).is_some_and(|level| level <= 23 || level == 31);
    let is_rest = parts.zip([1, 3, 2, 2, 2, 1]).all(|(part, digits)| {
        part.len() == digits && part.bytes().all(|byte| byte.is_ascii_digit())
    });
    let is_one = matches!(profile, "0" | "1" | "2") && matches!(two(depth), Some(8 | 10 | 12));
    (is_one && is_level && is_rest).then_some(Sure::Whole)
}

/// What a name in "codecs" stands for.
fn codec(name: &str) -> Option<(Family, Sure)> {
    let (head, rest) = name
        .split_once('.')
        .map_or((name, None), |(a, b)| (a, Some(b)));
    let known = match (head, rest) {
        ("avc1" | "avc3", None) => (Family::H264, Sure::Vague),
        ("avc1" | "avc3", Some(rest)) => (Family::H264, h264(rest)?),
        ("vp8", None | Some("0")) => (Family::Vp8, Sure::Whole),
        ("vp9", None | Some("0")) => (Family::Vp9, Sure::Whole),
        ("vp09", Some(rest)) if rest.starts_with("00") => (Family::Vp9, vp9(rest)?),
        ("vp09", Some(rest)) => (Family::Vp9Deep, vp9(rest)?),
        ("av01", Some(rest)) => (Family::Av1, av1(rest)?),
        ("mp4a", Some("40")) => (Family::Aac, Sure::Vague),
        ("mp4a", Some("40.2" | "40.02" | "40.5" | "40.05" | "40.29" | "66" | "67" | "68")) => {
            (Family::Aac, Sure::Whole)
        }
        ("mp4a", Some("69" | "6B")) | ("mp3", None) => (Family::Mp3, Sure::Whole),
        ("opus" | "Opus", None) => (Family::Opus, Sure::Whole),
        ("flac" | "fLaC", None) => (Family::Flac, Sure::Whole),
        ("vorbis", None) => (Family::Vorbis, Sure::Whole),
        ("1", None) => (Family::Pcm, Sure::Whole),
        _ => return None,
    };
    Some(known)
}

/// What a type says.
struct Kind {
    /// In lower case.
    essence: String,
    /// The names in its "codecs".
    codecs: Vec<String>,
    /// It has a parameter beside that.
    has_more: bool,
}

/// None for what is no type.
fn parsed(kind: &str) -> Option<Kind> {
    let (essence, mut rest) = kind.split_once(';').unwrap_or((kind, ""));
    let (mut codecs, mut has_more) = (None, false);
    while !rest.trim().is_empty() {
        let end = rest.find([';', '=']).unwrap_or(rest.len());
        let name = rest[..end].trim().to_ascii_lowercase();
        let Some(value) = rest[end..].strip_prefix('=') else {
            rest = rest[end..].strip_prefix(';').unwrap_or("");
            continue;
        };
        let value = value.trim_start();
        let (value, behind) = match value.strip_prefix('"') {
            Some(quoted) => quoted.split_once('"')?,
            None => value.split_at(value.find(';').unwrap_or(value.len())),
        };
        let behind = behind.trim_start();
        rest = match behind.strip_prefix(';') {
            Some(more) => more,
            None if behind.is_empty() => "",
            None => return None,
        };
        match &name[..] {
            "codecs" => _ = codecs.get_or_insert(value.trim()),
            _ => has_more = true,
        }
    }
    let codecs = codecs.filter(|all| !all.is_empty());
    let codecs = codecs.map(|all| all.split(',').map(|of| of.trim().to_owned()).collect());
    Some(Kind {
        essence: essence.trim().to_ascii_lowercase(),
        codecs: codecs.unwrap_or_default(),
        has_more,
    })
}

/// "canPlayType", of a browser that has these decoders.
pub fn can_play(kind: &str, decodes: &[Family]) -> &'static str {
    use Family::*;
    let Some(Kind {
        essence, codecs, ..
    }) = parsed(kind)
    else {
        return "";
    };
    let holds: &[Family] = match &essence[..] {
        "video/mp4" => &[H264, Vp9, Vp9Deep, Av1, Aac, Mp3, Opus, Flac],
        "audio/mp4" => &[Aac, Mp3, Opus, Flac],
        "video/x-m4v" | "video/3gpp" => &[H264, Aac],
        "audio/x-m4a" => &[Aac],
        "video/webm" => &[Vp8, Vp9, Vp9Deep, Av1, Opus, Vorbis],
        "audio/webm" => &[Opus, Vorbis],
        "video/ogg" => &[Vp8, Opus, Flac, Vorbis],
        // The first says which kind it is of where the type does not name codecs.
        "application/ogg" => &[Vorbis, Opus, Flac, Vp8],
        "audio/ogg" => &[Vorbis, Opus, Flac],
        "audio/mpeg" | "audio/mp3" | "audio/x-mp3" => &[Mp3],
        "audio/aac" => &[Aac],
        "audio/flac" => &[Flac],
        "audio/wav" | "audio/x-wav" => &[Pcm],
        "video/x-matroska" | "video/matroska" => ALL,
        "audio/x-matroska" | "audio/matroska" => &SOUNDS,
        _ => return "",
    };
    // These say by themselves what is in them, and all but the first take no name for it.
    let is_whole = matches!(
        &essence[..],
        "audio/mpeg" | "audio/mp3" | "audio/x-mp3" | "audio/aac" | "audio/flac"
    );
    if codecs.is_empty() {
        let is_video = holds[0].is_video();
        let mut same = holds.iter().filter(|of| of.is_video() == is_video);
        return match (same.any(|of| decodes.contains(of)), is_whole) {
            (true, true) => "probably",
            (true, false) => "maybe",
            _ => "",
        };
    }
    if is_whole && essence != "audio/mpeg" {
        return "";
    }
    // The names of VP9 that say nothing of a profile are WebM's.
    let is_bare = |name: &str| name.starts_with("vp9") && essence != "video/webm";
    let mut least = Sure::Whole;
    for name in &codecs {
        match codec(name).filter(|(family, _)| holds.contains(family) && !is_bare(name)) {
            Some((family, sure)) if decodes.contains(&family) => least = least.min(sure),
            _ => return "",
        }
    }
    if least == Sure::Whole {
        "probably"
    } else {
        "maybe"
    }
}

/// Media Capabilities §2.1.4 "valid MIME type", for `decodingInfo`: one with no parameter but "codecs". Whether it is played, or none for one that is
/// not valid.
pub fn is_played(kind: &str, is_video: bool, decodes: &[Family]) -> Option<bool> {
    let of = parsed(kind)?;
    let is_kind = of
        .essence
        .starts_with(if is_video { "video/" } else { "audio/" });
    if !is_kind && !of.essence.starts_with("application/") || of.has_more {
        return None;
    }
    let is_one = of.codecs.len() == 1 || of.codecs.is_empty() && !is_video;
    Some(is_one && can_play(kind, decodes) == "probably")
}

/// Whose bytes a SourceBuffer is given.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Container {
    Mp4,
    Webm,
}

/// Media Source Extensions §3.2 "isTypeSupported": what the type says that a SourceBuffer is to be given, or none for one that is not taken.
///
/// Residual. Not covered: an MPEG transport stream, and bare MPEG and ADTS sound, whose bytes nobody here cuts into frames. The next diff
/// builds: their frames in the crate `media`. Absence shows as: a no to them, and a player that takes MP4 where it has it.
pub fn taken(kind: &str, decodes: &[Family]) -> Option<(Container, Vec<Family>)> {
    use Family::*;
    let Kind {
        essence, codecs, ..
    } = parsed(kind)?;
    let (container, is_video) = match &essence[..] {
        "video/mp4" => (Container::Mp4, true),
        "audio/mp4" => (Container::Mp4, false),
        "video/webm" => (Container::Webm, true),
        "audio/webm" => (Container::Webm, false),
        _ => return None,
    };
    let taken = |name: &String| {
        let (family, sure) = codec(name)?;
        let is_webm = container == Container::Webm;
        let is_one = match family {
            // The names with a profile that says nothing are for `canPlayType` alone.
            Vp8 | Vp9 | Vp9Deep | Av1 if is_webm => is_video && !name.ends_with(".0"),
            Opus | Vorbis if is_webm => true,
            _ if is_webm => false,
            H264 | Av1 => is_video,
            Vp9 | Vp9Deep => is_video && name.starts_with("vp09"),
            Aac => !matches!(&name[..], "mp4a.66" | "mp4a.68"),
            Opus | Flac => true,
            _ => false,
        };
        (is_one && sure > Sure::Vague && decodes.contains(&family)).then_some(family)
    };
    let all: Option<Vec<Family>> = codecs.iter().map(taken).collect();
    let all = all.filter(|all| !all.is_empty())?;
    Some((container, all))
}
