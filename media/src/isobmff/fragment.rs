//! ISO/IEC 14496-12 §8.8 Movie Fragments: the samples that come behind a movie box, a part at a time. What is refused is what Chrome 159 refuses of a
//! MediaSource's bytes (`media/formats/mp4/{box_definitions,track_run_iterator}.cc`).

use super::movie::Trak;
use super::{Boxes, find};
use crate::number;
use crate::track::Sample;

/// §8.8.3 Track Extends Box: what the samples of a track have where their fragment says nothing.
#[derive(Clone, Copy, Default)]
struct Usual {
    duration: u32,
    size: u32,
    flags: u32,
}

/// Why the bytes are none that a player takes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Refused(pub &'static str);

/// The samples of what is in a movie fragment box that begins at `at`: of each track that it has, by its number, in the order of the file. `movie`: what is
/// in the movie box, and its tracks.
pub fn samples(
    fragment: &[u8],
    at: u64,
    (movie, tracks): (&[u8], &[Trak<'_>]),
) -> Result<Vec<(u32, Vec<Sample>)>, Refused> {
    let mut all = Vec::new();
    for (_, part) in Boxes(fragment).filter(|(name, _)| *name == b"traf") {
        let header =
            find(part, &[b"tfhd"]).ok_or(Refused("a track fragment without its header"))?;
        let id =
            number(header, 4, 4).ok_or(Refused("a track fragment header that is cut off"))? as u32;
        let extends = Boxes(movie).filter(|(name, _)| *name == b"mvex");
        let mut extends = extends.flat_map(|(_, more)| Boxes(more));
        let extends = extends
            .find(|(name, more)| *name == b"trex" && number(more, 4, 4) == Some(id.into()))
            .ok_or(Refused(
                "a fragment of a track that the movie does not extend",
            ))?
            .1;
        let Some(trak) = tracks.iter().find(|of| of.track.id == id) else {
            // Of a codec that nobody plays.
            continue;
        };
        let usual = usual(header, extends)?;
        let samples = of_track(part, at, usual, trak)?;
        all.push((id, samples));
    }
    Ok(all)
}

/// §8.8.7 Track Fragment Header Box.
fn usual(header: &[u8], extends: &[u8]) -> Result<Usual, Refused> {
    let flags = number(header, 0, 4).unwrap_or(0);
    if flags & 1 != 0 {
        return Err(Refused("a track fragment with a base offset of its own"));
    }
    let extended = |at| number(extends, at, 4).unwrap_or(0) as u32;
    let mut usual = Usual {
        duration: extended(12),
        size: extended(16),
        flags: extended(20),
    };
    let mut at = 8 + if flags & 2 != 0 { 4 } else { 0 };
    // 0 stands for what the movie says, but for the flags.
    for (bit, of) in [
        (0x8, &mut usual.duration),
        (0x10, &mut usual.size),
        (0x20, &mut usual.flags),
    ] {
        if flags & bit != 0 {
            let said =
                number(header, at, 4).ok_or(Refused("a track fragment header that is cut off"))?;
            at += 4;
            if said != 0 || bit == 0x20 {
                *of = said as u32;
            }
        }
    }
    Ok(usual)
}

fn of_track(part: &[u8], at: u64, usual: Usual, trak: &Trak<'_>) -> Result<Vec<Sample>, Refused> {
    const CUT: Refused = Refused("a run of samples that is cut off");
    let time = find(part, &[b"tfdt"]).ok_or(Refused("a track fragment without its time"))?;
    let wide = if time.first() == Some(&1) { 8 } else { 4 };
    let time = number(time, 4, wide).ok_or(Refused("a time that is cut off"))?;
    // §8.8.12: a number without a sign, of which Chrome takes the bits.
    let mut decoded = time as i64;
    // §8.6.4 Independent and Disposable Samples Box: a byte for each sample.
    let depends = find(part, &[b"sdtp"]).and_then(|of| of.get(4..));
    let (mut all, mut next) = (Vec::new(), at);
    for (_, run) in Boxes(part).filter(|(name, _)| *name == b"trun") {
        let flags = number(run, 0, 4).ok_or(CUT)?;
        let count = number(run, 4, 4).ok_or(CUT)?;
        let mut head = 8;
        let mut takes = |bit| -> Result<Option<u64>, Refused> {
            if flags & bit == 0 {
                return Ok(None);
            }
            head += 4;
            number(run, head - 4, 4).map(Some).ok_or(CUT)
        };
        let (place, first) = (takes(1)?, takes(4)?);
        if let Some(place) = place {
            next = at.wrapping_add_signed(i64::from(place as u32 as i32));
        }
        let fields = [0x100, 0x200, 0x400, 0x800].map(|bit| flags & bit != 0);
        let wide = 4 * fields.iter().filter(|has| **has).count();
        let rows = run.get(head..).ok_or(CUT)?;
        let fits = match wide {
            // Nothing stands for each of these, so their bytes bound them, and there are no more where they have none.
            0 if usual.size == 0 => count == 0,
            0 => count <= u64::from(u32::MAX / usual.size),
            wide => usize::try_from(count).is_ok_and(|count| count <= rows.len() / wide),
        };
        if !fits {
            return Err(CUT);
        }
        for i in 0..count as usize {
            let mut cells = rows.get(i * wide..).unwrap_or(&[]);
            let mut cell = |has: bool, usual: u32| match cells.split_first_chunk::<4>() {
                Some((own, rest)) if has => {
                    cells = rest;
                    u32::from_be_bytes(*own)
                }
                _ => usual,
            };
            let duration = cell(fields[0], usual.duration);
            let length = cell(fields[1], usual.size);
            let own = cell(fields[2], usual.flags);
            let offset = cell(fields[3], 0) as i32;
            let own = first.filter(|_| i == 0).map_or(own, |first| first as u32);
            // §8.8.3.1: what the sample depends on, and "sample_is_non_sync_sample".
            let on = match own >> 24 & 3 {
                0 => depends
                    .and_then(|of| of.get(all.len()))
                    .map_or(0, |of| of >> 4 & 3),
                on => on as u8,
            };
            if on == 3 {
                return Err(Refused("a sample whose dependency is no known one"));
            }
            let is_others = on == 1 && trak.track.codec.is_video();
            all.push(Sample {
                at: next,
                length,
                decoded,
                shown: decoded
                    .saturating_add(offset.into())
                    .saturating_sub(trak.skips),
                duration,
                is_sync: own & 0x1_0000 == 0 && !is_others,
            });
            next = next.saturating_add(length.into());
            decoded = decoded
                .checked_add(duration.into())
                .ok_or(Refused("times without end"))?;
        }
    }
    Ok(all)
}
