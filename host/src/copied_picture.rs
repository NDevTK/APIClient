//! The picture that a page copies: its rows as they come, of which the zone makes a file and bitmap of its own, so that no other program gets a byte
//! that a renderer wrote for a decoder. Each piece is made part of the file as it comes, for the window's thread does nothing long at once, and what
//! one act of the person's lets a page have made is counted.

use std::time::Instant;

use apiclient_messages::visit::{PICTURE, Rows};
use apiclient_window::clipboard::{HAS_BITMAPS, Picture};
use raster::png::Encoder;

use crate::solving::Root;

#[derive(Default)]
pub struct CopiedPicture {
    under: Option<Under>,
    /// The last act of the person's that a picture was copied for, and how many bytes of pixels there were by it.
    spent: Option<(Instant, usize)>,
}

struct Under {
    root: Root,
    size: [u32; 2],
    /// How many rows are there.
    rows: u32,
    encoder: Encoder,
    /// Those of a bitmap, where the system has such.
    pixels: Vec<[u8; 4]>,
}

impl CopiedPicture {
    /// Takes the next rows of a document's picture, for what the person did at this moment, or says why they are none.
    pub fn takes(&mut self, root: Root, act: Instant, of: &Rows) -> Result<(), &'static str> {
        let under = self.under.take();
        let [width, height] = of.size.map(|side| side as usize);
        let whole = width.checked_mul(height).and_then(|all| all.checked_mul(4));
        if !whole.is_some_and(|whole| (1..=PICTURE).contains(&whole)) {
            return Err("a picture of no size that is copied");
        }
        let (pixels, rest) = of.pixels.as_chunks::<4>();
        let rows = pixels.len() / width;
        let is_whole = rest.is_empty() && rows > 0 && pixels.len() % width == 0;
        if !is_whole || of.from as usize + rows > height {
            return Err("rows that are none of the picture's");
        }
        let spent = self.spent.filter(|spent| spent.0 == act);
        let spent = spent.map_or(0, |spent| spent.1) + of.pixels.len();
        // As much again as the largest one, which a page copies anew.
        if spent > 2 * PICTURE {
            return Err("more pictures than one act of the person's is for");
        }
        self.spent = Some((act, spent));
        let mut under = match under {
            _ if of.from == 0 => Under {
                root,
                size: of.size,
                rows: 0,
                encoder: Encoder::new(of.size, of.is_opaque),
                pixels: Vec::new(),
            },
            Some(under) if (under.root, under.size, under.rows) == (root, of.size, of.from) => {
                under
            }
            _ => return Err("rows of a picture that has not come so far"),
        };
        under.encoder.rows(pixels);
        under.rows += rows as u32;
        if HAS_BITMAPS {
            under.pixels.extend(pixels);
        }
        self.under = Some(under);
        Ok(())
    }

    /// The picture of the document, once all its rows are there.
    pub fn taken(&mut self, root: Root) -> Option<Picture> {
        let under = self.under.take_if(|under| under.root == root)?;
        Some(Picture {
            file: under.encoder.file()?,
            bitmap: HAS_BITMAPS.then_some((under.size, under.pixels)),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::solving::PageId;
    use apiclient_messages::{Bytes, Document};
    use std::time::Duration;

    fn of_page(number: u64) -> Root {
        (PageId::for_test(number), Document(1))
    }

    fn rows(size: [u32; 2], from: u32, count: usize) -> Rows {
        Rows {
            size,
            is_opaque: false,
            from,
            pixels: Bytes::new(vec![9; count * size[0] as usize * 4]).expect("it is short"),
        }
    }

    #[test]
    fn a_picture_comes_whole_or_not_at_all() {
        let [one, other] = [1, 2].map(of_page);
        let now = Instant::now();
        let mut of = CopiedPicture::default();
        assert!(of.taken(one).is_none());
        assert!(of.takes(one, now, &rows([3, 4], 0, 3)).is_ok());
        assert!(of.taken(one).is_none(), "a row is missing");
        assert!(
            of.takes(one, now, &rows([3, 4], 3, 1)).is_err(),
            "it was let go"
        );
        assert!(of.takes(one, now, &rows([3, 4], 0, 3)).is_ok());
        assert!(of.takes(one, now, &rows([3, 4], 3, 1)).is_ok());
        assert!(of.taken(other).is_none(), "it is another's");
        let made = of.taken(one).expect("it is whole");
        assert!(made.file.starts_with(b"\x89PNG"));
        assert_eq!(made.bitmap.is_some(), HAS_BITMAPS);
    }

    #[test]
    fn what_is_no_part_of_a_picture_is_refused() {
        let (one, now) = (of_page(1), Instant::now());
        for wrong in [
            rows([0, 4], 0, 1),
            rows([3, 0], 0, 1),
            rows([u32::MAX, u32::MAX], 0, 0),
            rows([1 << 14, 1 << 12], 0, 1),
            rows([3, 4], 0, 0),
            rows([3, 4], 0, 5),
            rows([3, 4], u32::MAX, 1),
            rows([3, 4], 1, 1),
            Rows {
                pixels: Bytes::new(vec![0; 13]).expect("it is short"),
                ..rows([3, 4], 0, 1)
            },
        ] {
            let size = wrong.size;
            let is_ok = CopiedPicture::default().takes(one, now, &wrong).is_ok();
            assert!(!is_ok, "{size:?} from {}", wrong.from);
        }
        let mut of = CopiedPicture::default();
        assert!(of.takes(one, now, &rows([3, 4], 0, 1)).is_ok());
        assert!(
            of.takes(one, now, &rows([2, 4], 1, 1)).is_err(),
            "another size"
        );
    }

    #[test]
    fn an_act_is_for_so_many_pictures() {
        let (one, now) = (of_page(1), Instant::now());
        let piece = rows([1 << 9, 1 << 9], 0, 1 << 9);
        let mut of = CopiedPicture {
            under: None,
            spent: Some((now, 2 * PICTURE - piece.pixels.len())),
        };
        assert!(of.takes(one, now, &piece).is_ok());
        assert!(of.takes(one, now, &piece).is_err());
        assert!(of.takes(one, now + Duration::from_secs(1), &piece).is_ok());
    }
}
