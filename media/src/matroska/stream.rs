//! The WebM Byte Stream Format of Media Source Extensions: a file whose bytes come one part behind the other, each read as soon as it is whole. What is refused is
//! what Chrome 159 refuses (`media/formats/webm/{webm_stream_parser,webm_cluster_parser}.cc`).

use super::{
    BLOCK, BLOCK_GROUP, CLUSTER, DURATION, HEADER, INFO, LONG, REFERENCE, SCALE, SEGMENT,
    SIMPLE_BLOCK, TIMESTAMP, TRACKS, block, find, float, head, tracks, unsigned,
};
use crate::track::{Codec, Track};
use std::ops::Range;

/// The bytes are none that a player takes: what Chrome says of them, if it does.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Refused(pub Option<String>);

const REFUSED: Refused = Refused(None);

fn says(why: &str) -> Refused {
    Refused(Some(why.to_owned()))
}

/// SeekHead, Void, CRC-32, Cues, Chapters, Tags and Attachments, which say nothing that is needed.
const OTHERS: [u64; 7] = [
    0x114D_9B74,
    0xEC,
    0xBF,
    0x1C53_BB6B,
    0x1043_A770,
    0x1254_C367,
    0x1941_A469,
];
/// SilentTracks, Position, PrevSize and EncryptedBlock, of a cluster.
const WITHIN: [u64; 4] = [0x5854, 0xA7, 0xAB, 0xAF];

/// A cluster that is not at its end.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Cluster {
    /// Its Timestamp, once that came, and the time of its last block from there.
    pub time: Option<i64>,
    pub last: i64,
    /// Where it ends, if it says so.
    pub end: Option<u64>,
}

/// A track, and what is said of its frames together.
pub struct Own {
    pub track: Track,
    number: u64,
    /// DefaultDuration, and CodecDelay: so much earlier is what comes of a frame heard than the frame begins. In microseconds.
    pub usual: Option<i64>,
    pub delay: i64,
}

/// What the head of a segment says, by the bytes of `Part::Head`.
pub struct Head {
    /// TimestampScale
    scale: i64,
    pub tracks: Vec<Own>,
    /// In seconds, or infinite.
    pub duration: f64,
}

/// A frame of one of the tracks, by its place among them. The times are in microseconds.
pub struct Frame {
    pub track: usize,
    pub shown: i64,
    pub duration: Option<i64>,
    pub is_sync: bool,
    pub bytes: Range<usize>,
}

pub enum Part {
    /// Nothing that somebody needs.
    Other,
    /// The information and the tracks of a segment, which is these bytes.
    Head(Range<usize>),
    Frame(Frame),
    /// A cluster ends before what comes next.
    End,
}

/// The first video and the first sound of the tracks in these bytes, which is what Chrome takes.
pub fn head_of(bytes: &[u8]) -> Head {
    let info = find(bytes, INFO).unwrap_or(&[]);
    let scale = find(info, SCALE).and_then(unsigned);
    let scale = scale.and_then(|of| i64::try_from(of).ok());
    let scale = scale.unwrap_or(1_000_000).max(1);
    let units = find(info, DURATION).and_then(float);
    let units = units.filter(|units| *units > 0.0);
    let mut all: Vec<Own> = Vec::new();
    for of in tracks(bytes) {
        let is_video = of.track.codec.is_video();
        if all.iter().any(|of| of.track.codec.is_video() == is_video) {
            continue;
        }
        // As many whole units as fit in it.
        let usual = of.usual.map(|usual| usual / scale * scale / 1000);
        all.push(Own {
            track: of.track,
            number: of.number,
            usual: usual.filter(|of| *of > 0),
            delay: of.delay / 1000,
        });
    }
    Head {
        scale,
        tracks: all,
        duration: units.map_or(f64::INFINITY, |of| (of * scale as f64 / 1e3).trunc() / 1e6),
    }
}

/// The next part, in the bytes that begin at `at`, and how many of these are behind us with it. None where it is not whole yet.
pub fn next(
    cluster: &mut Option<Cluster>,
    of: Option<&Head>,
    bytes: &[u8],
    at: u64,
) -> Result<Option<(Part, usize)>, Refused> {
    if cluster.is_some_and(|of| of.end.is_some_and(|end| at >= end)) {
        return ends(cluster);
    }
    let Some((id, begin, size)) = head(bytes) else {
        // No head is as long.
        return if bytes.len() < 12 {
            Ok(None)
        } else {
            Err(REFUSED)
        };
    };
    let end = |size: u64| usize::try_from(size).ok()?.checked_add(begin);
    let whole = size.and_then(end).filter(|end| *end <= bytes.len());
    let Some(own) = cluster else {
        return match id {
            SEGMENT => Ok(Some((Part::Other, begin))),
            CLUSTER if of.is_some() => {
                *cluster = Some(Cluster {
                    time: None,
                    last: i64::MIN,
                    end: size.map(|size| at.saturating_add(begin as u64).saturating_add(size)),
                });
                Ok(Some((Part::Other, begin)))
            }
            INFO => {
                let Some(end) = whole else { return Ok(None) };
                // The tracks stand right behind it.
                let Some((id, begin, size)) = head(&bytes[end..]) else {
                    return Ok(None);
                };
                let size = size.filter(|_| id == TRACKS).ok_or(REFUSED)?;
                let size = usize::try_from(size).map_err(|_| REFUSED)?;
                let all = (end + begin).saturating_add(size);
                Ok((all <= bytes.len()).then_some((Part::Head(0..all), all)))
            }
            CLUSTER => Err(says("Found Cluster element before Info.")),
            _ if id == HEADER || OTHERS.contains(&id) => match size {
                Some(_) => Ok(whole.map(|end| (Part::Other, end))),
                None => Err(REFUSED),
            },
            _ => Err(says(&format!("Unexpected element ID 0x{id:x}"))),
        };
    };
    if !matches!(id, TIMESTAMP | SIMPLE_BLOCK | BLOCK_GROUP) && !WITHIN.contains(&id) {
        // One that says nothing of its end is there as something begins that is no part of one.
        let is_behind = own.end.is_none();
        let is_other = matches!(id, HEADER | SEGMENT | CLUSTER | INFO | TRACKS);
        if is_behind && (is_other || OTHERS[3..].contains(&id) || id == OTHERS[0]) {
            return ends(cluster);
        }
        if ![0xEC, 0xBF].contains(&id) {
            return Err(REFUSED);
        }
    }
    if size.is_none() {
        return Err(REFUSED);
    }
    let Some(end) = whole else { return Ok(None) };
    let content = &bytes[begin..end];
    let part = match id {
        TIMESTAMP => {
            let time = unsigned(content).and_then(|of| i64::try_from(of).ok());
            if own.time.is_some() || time.is_none() {
                return Err(REFUSED);
            }
            own.time = time;
            None
        }
        SIMPLE_BLOCK => frame(own, of, content, None)?,
        BLOCK_GROUP => {
            let within = find(content, BLOCK);
            let within = within.ok_or_else(|| says("Block missing from BlockGroup."))?;
            frame(own, of, within, Some(content))?
        }
        _ => None,
    };
    let part = part.map_or(Part::Other, |mut of| {
        let from = bytes.as_ptr() as usize;
        let within = match id {
            BLOCK_GROUP => find(content, BLOCK).unwrap_or(content),
            _ => content,
        };
        let from = within.as_ptr() as usize - from;
        of.bytes = from + of.bytes.start..from + of.bytes.end;
        Part::Frame(of)
    });
    Ok(Some((part, end)))
}

fn ends(cluster: &mut Option<Cluster>) -> Result<Option<(Part, usize)>, Refused> {
    let of = cluster.take().and_then(|of| of.time);
    of.map(|_| Some((Part::End, 0))).ok_or(REFUSED)
}

/// The frame of a block, whose bytes are in `within`. `group`: what is said of it beside it.
fn frame(
    cluster: &mut Cluster,
    of: Option<&Head>,
    within: &[u8],
    group: Option<&[u8]>,
) -> Result<Option<Frame>, Refused> {
    let flags = within.get(3).copied().unwrap_or(0);
    if within.first().is_some_and(|of| of & 0x80 == 0) {
        return Err(says("TrackNumber over 127 not supported"));
    }
    if flags & 6 != 0 {
        let lacing = flags >> 1 & 3;
        return Err(says(&format!("Lacing {lacing} is not supported yet.")));
    }
    let (number, time, _, frames) = block(within).ok_or(REFUSED)?;
    let &[[from, to]] = &frames[..] else {
        return Err(REFUSED);
    };
    let begin = cluster.time;
    let begin = begin.ok_or_else(|| says("Got a block before cluster timecode."))?;
    if time < cluster.last {
        return Err(says(
            "Got a block with a timecode before the previous block.",
        ));
    }
    let of = of.ok_or(REFUSED)?;
    let Some(track) = of.tracks.iter().position(|of| of.number == number) else {
        // Of a second one of its kind, or of a codec that nobody plays.
        return Ok(None);
    };
    cluster.last = time;
    let micros = |units: i64| Some(units.checked_mul(of.scale)?.div_euclid(1000));
    let shown = begin.checked_add(time).and_then(micros).ok_or(REFUSED)?;
    let own = &of.tracks[track];
    let said = group.and_then(|of| find(of, LONG)).and_then(unsigned);
    let said = said.and_then(|of| micros(i64::try_from(of).ok()?));
    let duration = match &own.track.codec {
        Codec::Opus(_) => opus(&within[from..to]),
        _ => None,
    };
    Ok(Some(Frame {
        track,
        shown,
        duration: duration.or(said).or(own.usual),
        is_sync: match group {
            Some(group) => find(group, REFERENCE).is_none(),
            None => flags & 0x80 != 0,
        } || !own.track.codec.is_video(),
        bytes: from..to,
    }))
}

/// RFC 6716 §3.1 The TOC Byte: how long a packet of Opus is, in microseconds.
fn opus(packet: &[u8]) -> Option<i64> {
    let first = *packet.first()?;
    let one = match first >> 3 {
        of @ 0..12 => [10_000, 20_000, 40_000, 60_000][usize::from(of % 4)],
        of @ 12..16 => [10_000, 20_000][usize::from(of % 2)],
        of => [2_500, 5_000, 10_000, 20_000][usize::from(of % 4)],
    };
    let count = match first & 3 {
        0 => 1,
        1 | 2 => 2,
        _ => i64::from(packet.get(1)? & 0x3F),
    };
    (count > 0).then_some(one * count)
}
