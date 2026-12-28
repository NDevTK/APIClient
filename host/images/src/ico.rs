//! Icons and cursors (Microsoft's ICO and CUR files), as Chrome 159 has them from Skia's SkIcoRustCodec: the image is as wide as the widest of
//! a file's pictures and as high as the highest, and what is seen, at its left and top, is the largest of them. Each is a PNG file or a bitmap
//! with a mask of its own.
//!
//! Residual. Not covered: the other pictures, which a tab's icon is chosen from by its size. The next diff builds: a picture by its number,
//! with the tab's icon. Absence shows as: a small icon that is a large one made small.

use std::sync::Arc;
use std::task::{Poll, ready};

use crate::color::Conversion;
use crate::{End, Image, bmp, png};

const HEADER: usize = 6;
const ENTRY: usize = 16;

pub fn is(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0, 0, 1, 0]) || bytes.starts_with(&[0, 0, 2, 0])
}

/// What the directory says of a picture.
#[derive(Clone, Copy)]
struct Entry {
    size: [u32; 2],
    bits: u32,
    at: usize,
    len: usize,
}

impl Entry {
    fn read(of: &[u8], is_cursor: bool) -> Entry {
        let word = |at| u32::from_le_bytes([of[at], of[at + 1], of[at + 2], of[at + 3]]) as usize;
        let side = |of: u8| if of == 0 { 256 } else { u32::from(of) };
        let bits = match (u16::from_le_bytes([of[6], of[7]]), of[2]) {
            // A cursor has its hot spot there.
            _ if is_cursor => 0,
            // As many as the numbers of its colours need.
            (0, 0) => 8,
            (0, colors) => u32::from(colors - 1)
                .checked_ilog2()
                .map_or(0, |most| most + 1),
            (stated, _) => stated.into(),
        };
        Entry {
            size: [side(of[0]), side(of[1])],
            bits,
            at: word(12),
            len: word(8),
        }
    }
}

enum File {
    Png(Box<png::Reader>),
    Bitmap(Box<bmp::Reader>, Arc<[u8]>),
}

/// A picture whose header is read.
struct Picture {
    file: File,
    size: [u32; 2],
    /// The one that the directory says.
    stated: [u32; 2],
    /// By what it is the one that is seen: whether it is no larger than that, how large it is, and its bits.
    rank: (bool, u64, u32),
}

pub struct Reader {
    bytes: Arc<[u8]>,
    is_cursor: bool,
    /// Those of the directory by their places, and how many of them were looked at.
    entries: Vec<Entry>,
    next: usize,
    /// The one that is being opened, with how many entries are of it.
    opens: Option<(File, usize)>,
    best: Option<Picture>,
    /// How many pictures there are.
    count: usize,
    /// Whether some of a picture is missing.
    is_cut: bool,
    size: [u32; 2],
    is_begun: bool,
}

impl Reader {
    pub fn new(bytes: Arc<[u8]>) -> Reader {
        Reader {
            bytes,
            is_cursor: false,
            entries: Vec::new(),
            next: 0,
            opens: None,
            best: None,
            count: 0,
            is_cut: false,
            size: [0; 2],
            is_begun: false,
        }
    }

    /// Reads the directory.
    fn begins(&mut self) -> Result<(), End> {
        let bytes = &self.bytes;
        let header: &[u8; HEADER] = bytes.first_chunk().ok_or(End::Incomplete)?;
        let count = usize::from(u16::from_le_bytes([header[4], header[5]]));
        if count == 0 {
            return Err(End::Corrupt("a directory of no picture"));
        }
        self.is_cursor = header[2] == 2;
        let entries = bytes[HEADER..]
            .get(..count * ENTRY)
            .ok_or(End::Incomplete)?;
        let entries = entries.chunks(ENTRY);
        self.entries = entries.map(|of| Entry::read(of, self.is_cursor)).collect();
        self.entries.sort_by_key(|of| of.at);
        for of in &self.entries {
            self.size = [0, 1].map(|side| self.size[side].max(of.size[side]));
        }
        Ok(())
    }

    /// The next of the pictures, all of whose bytes are there. Entries of one place have one, which ends where the next one's place is.
    fn next(&mut self, work: &mut usize) -> Option<(File, usize)> {
        while let Some(first) = self.entries.get(self.next) {
            let rest = &self.entries[self.next..];
            let count = rest.iter().take_while(|of| of.at == first.at).count();
            *work = work.saturating_sub(count);
            let all = self.bytes.len();
            if first.at >= all {
                self.is_cut = true;
                return None;
            }
            let end = rest.get(count).map(|of| of.at).filter(|end| *end <= all);
            let bytes = &self.bytes[first.at..end.unwrap_or(all)];
            // Of one that ends with the file the directory says whether it is whole.
            let is_there = |of: &Entry| end.is_some() || of.len <= bytes.len();
            self.is_cut |= !rest[..count].iter().all(is_there);
            if !rest[..count].iter().any(is_there) {
                self.next += count;
                continue;
            }
            *work = work.saturating_sub(bytes.len());
            let own: Arc<[u8]> = bytes.into();
            let file = match self.bytes[first.at..].starts_with(b"\x89PNG\r\n\x1A\n") {
                true => File::Png(Box::new(png::Reader::new(own))),
                false => File::Bitmap(Box::new(bmp::Reader::new(own.clone(), true)), own),
            };
            return Some((file, count));
        }
        None
    }

    pub fn open(&mut self, work: &mut usize) -> Poll<Result<Image, End>> {
        if self.entries.is_empty()
            && let Err(end) = self.begins()
        {
            return Poll::Ready(Err(end));
        }
        loop {
            if self.opens.is_none() {
                self.opens = self.next(work);
            }
            let Some((file, count)) = &mut self.opens else {
                break;
            };
            let opened = ready!(match file {
                File::Png(of) => of.open(work),
                File::Bitmap(of, _) => of.open(),
            });
            let count = *count;
            let (file, _) = self.opens.take().expect("it was just opened");
            let of = &self.entries[self.next..][..count];
            self.next += count;
            let image = match opened {
                Ok(image) => image,
                Err(end) => {
                    self.is_cut |= end == End::Incomplete;
                    continue;
                }
            };
            let size = [image.width, image.height];
            let at = self.next - count;
            let end = self.entries.get(self.next).map(|of| of.at);
            let left = self.bytes.len() - self.entries[at].at;
            let is_whole = end.is_some_and(|end| end <= self.bytes.len());
            let of = of.iter().filter(|of| is_whole || of.len <= left);
            let rank = |of: &Entry| {
                let fits = size[0] <= of.size[0] && size[1] <= of.size[1];
                (fits, u64::from(size[0]) * u64::from(size[1]), of.bits)
            };
            self.count += of.clone().count();
            // Of equals the first.
            let first = of
                .rev()
                .max_by_key(|of| rank(of))
                .expect("one of them is whole");
            let (rank, stated) = (rank(first), first.size);
            if self.best.as_ref().is_none_or(|best| rank > best.rank) {
                self.best = Some(Picture {
                    file,
                    size,
                    stated,
                    rank,
                });
            }
            if *work == 0 {
                return Poll::Pending;
            }
        }
        let fits = self.best.as_ref().is_some_and(|of| of.rank.0);
        if self.is_cut && (self.is_cursor || !fits) {
            return Poll::Ready(Err(End::Incomplete));
        }
        if self.best.is_none() {
            return Poll::Ready(Err(End::Corrupt("no picture that is one")));
        }
        let [width, height] = self.size;
        let image = Image {
            width,
            height,
            frames: 1,
            ..Image::default()
        };
        Poll::Ready(Ok(image))
    }

    /// The colours of one that is smaller than the image are taken for sRGB's.
    pub fn to_srgb(&self) -> &[Conversion] {
        match &self.best {
            Some(of) if of.size == self.size => match &of.file {
                File::Png(png) => png.to_srgb(),
                File::Bitmap(bitmap, _) => bitmap.to_srgb(),
            },
            _ => &[],
        }
    }

    pub fn draw(&mut self, work: &mut usize, rgba: &mut [u8], stride: usize) -> Poll<End> {
        let of = self.best.as_mut().expect("an open reader");
        // One of several is seen in the size that the directory says. Where that is the image's it may be smaller, and one alone has to be of that.
        let is_stated = of.stated == self.size || self.count > 1 && of.size == of.stated;
        let is_stated = is_stated && of.rank.0;
        if !is_stated || of.size.contains(&0) {
            return Poll::Ready(End::Corrupt(
                "a picture of another size than its directory says",
            ));
        }
        match &mut of.file {
            File::Png(png) => {
                if !self.is_begun
                    && let Err(end) = ready!(png.next_frame(work))
                {
                    return Poll::Ready(end);
                }
                self.is_begun = true;
                png.draw(work, rgba, stride)
            }
            File::Bitmap(bitmap, bytes) => {
                let end = ready!(bitmap.draw(work, rgba, stride));
                bmp::mask(bytes, of.size.map(|side| side as usize), rgba, stride);
                Poll::Ready(end)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn as_chrome() {
        crate::as_chrome(include_str!("ico/testdata/cases.txt"));
    }
}
