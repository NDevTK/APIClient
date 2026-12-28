//! The tracks of an animated file (ISO/IEC 14496-12 §8.3 "Track Structure"), as far as the first picture of each needs them.

use std::ops::Range;

use super::boxes::Boxes;
use super::properties::Properties;

#[derive(Default)]
pub struct Track {
    pub id: u32,
    pub size: [u32; 2],
    /// The track whose alpha this one is, and the one whose alpha this one's colours are multiplied by.
    pub auxiliary_of: Option<u32>,
    pub multiplied_by: Option<u32>,
    pub properties: Properties,
    is_coded: bool,
    first_chunk: Option<u64>,
    first_size: Option<u32>,
    pub samples: u32,
    /// Whether its edits say to begin anew at the end.
    pub repeats: bool,
}

impl Track {
    /// Where its first sample is in the file.
    pub fn first(&self) -> Option<Range<usize>> {
        let at = usize::try_from(self.first_chunk?).ok()?;
        Some(at..at.checked_add(self.first_size? as usize)?)
    }

    /// Whether it is one of pictures that can be decoded.
    fn is_picture(&self) -> bool {
        self.is_coded && self.id != 0 && self.samples > 0
    }
}

/// The track of the colours and that of their alpha, of a `moov` box.
pub fn read(mut of: Boxes) -> Option<(Track, Option<Track>)> {
    let mut tracks = Vec::new();
    of.each(|of| {
        if of.name == *b"trak" {
            let mut track = Track::default();
            track.read(of.of)?;
            tracks.push(track);
        }
        Some(())
    })?;
    let is_color = |of: &Track| of.is_picture() && of.auxiliary_of.is_none();
    let color = tracks.iter().position(is_color)?;
    let color = tracks.swap_remove(color);
    let is_its =
        |of: &Track| of.is_picture() && of.properties.is_alpha && of.auxiliary_of == Some(color.id);
    let alpha = tracks.iter().position(is_its);
    let alpha = alpha.map(|at| tracks.swap_remove(at));
    Some((color, alpha))
}

impl Track {
    /// Reads the boxes of a track, and those within them that hold others.
    fn read(&mut self, mut of: Boxes) -> Option<()> {
        of.each(|of| {
            let (name, mut of) = (of.name, of.of);
            match &name {
                b"mdia" | b"minf" | b"stbl" | b"edts" => return self.read(of),
                b"tkhd" => {
                    let (version, _) = of.version()?;
                    let long = if version == 1 { 8 } else { 4 };
                    of.take(2 * long)?;
                    self.id = of.u32()?;
                    of.take(4 + long + 8 + 8 + 36)?;
                    self.size = [of.u32()? >> 16, of.u32()? >> 16];
                }
                b"tref" => of.each(|mut of| {
                    let to = of.of.u32()?;
                    match &of.name {
                        b"auxl" => self.auxiliary_of = Some(to),
                        b"prem" => self.multiplied_by = Some(to),
                        _ => (),
                    }
                    Some(())
                })?,
                b"elst" => self.repeats = of.version()?.1 & 1 == 1,
                b"stsd" => {
                    of.version()?;
                    let _count = of.u32()?;
                    let entry = of.whole()?;
                    self.is_coded = entry.name == *b"av01";
                    if self.is_coded {
                        let mut of = entry.of;
                        // VisualSampleEntry, whose boxes are named as an item's properties are.
                        of.take(78)?;
                        of.each(|of| {
                            self.properties.add(&of, true)?;
                            Some(())
                        })?;
                    }
                }
                b"stco" | b"co64" => {
                    of.version()?;
                    if of.u32()? > 0 {
                        self.first_chunk = Some(of.number(if name == *b"co64" { 8 } else { 4 })?);
                    }
                }
                b"stsz" => {
                    of.version()?;
                    let all = of.u32()?;
                    self.samples = of.u32()?;
                    self.first_size = match all {
                        0 if self.samples > 0 => Some(of.u32()?),
                        all => Some(all),
                    };
                }
                _ => (),
            }
            Some(())
        })
    }
}
