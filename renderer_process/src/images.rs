//! The images that the visit was answered with: their files, which the drawing thread makes pixels of when it draws them first.
//!
//! Residual. Not covered: `image-orientation: none`, and an animation, whose first picture stands. The next diff builds: the frames of an
//! animation as moments of the page's clock. Absence shows as: a picture that does not move where Chrome's does.

use crate::{film_pictures, vectors};
use apiclient_images::{Decode, End, Goal, Image, Step};
use raster::Pixel;
use raster::image::Pixels;
use raster::list::List;
use renderer_base::dfail;
use renderer_faces::Shared;
use renderer_page::drawing::Drawings;
use renderer_page::{FilmPicture, ImageFile};
use renderer_solver::Images;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::task::Poll;

/// What an image is made of.
#[derive(Clone, PartialEq, Eq, Hash)]
struct File {
    bytes: Arc<[u8]>,
    /// The fragment of its address, of an SVG.
    drawn: Option<Arc<str>>,
}

/// Each once, the first of them the image that is called 1.
#[derive(Default)]
struct Kept {
    names: HashMap<File, u32>,
    all: Vec<File>,
    /// The pictures of glyphs, by their own names: their numbers and sizes, or none for those that are none.
    glyphs: HashMap<(usize, usize), Glyph>,
}

/// With the picture, whose name is another's once it is gone.
type Glyph = (fonts::Picture, Option<(u32, [u32; 2])>);

impl Kept {
    fn name(&mut self, file: File) -> u32 {
        if let Some(known) = self.names.get(&file) {
            return *known;
        }
        self.all.push(file.clone());
        let name = u32::try_from(self.all.len()).expect("files that are in memory");
        self.names.insert(file, name);
        name
    }
}

/// The files. Where the page is not drawn those of an SVG alone are kept, of which it may want another part.
pub struct Files {
    kept: Mutex<Kept>,
    is_drawn: bool,
    faces: Shared,
    /// What reads an SVG, once there is one.
    drawings: OnceLock<Drawings>,
    /// What canvases have of films.
    pub films: film_pictures::Pictures,
}

/// Work of one step of a decode, which nothing waits behind here.
const STEP: usize = 1 << 20;

/// Whether an image lies on its side: Exif 2.32 §4.6.5 "Orientation".
fn is_turned(image: &Image) -> bool {
    matches!(image.exif.orientation, Some(5..=8))
}

/// The size that an image is shown in, or none for bytes that are none.
fn size(file: &Arc<[u8]>) -> Option<[u32; 2]> {
    let mut decode = Decode::new(file.clone(), Goal::Header);
    let end = loop {
        match decode.step(&mut { STEP }, &mut []) {
            Step::Rest => {}
            Step::Sized => unreachable!("a decode of the header alone draws nothing"),
            Step::Ended(end) => break end,
        }
    };
    if let End::Unbuilt(what) = end {
        dfail!(what);
    }
    let image = decode.image()?;
    let own = (image.width, image.height);
    let (width, height) = image.density_corrected.unwrap_or(own);
    Some(match is_turned(&image) {
        true => [height, width],
        false => [width, height],
    })
}

/// The first picture of a file, as it is to be seen, and whether all its bytes are there. What was not drawn where they end too soon lets
/// everything through.
fn pixels(file: Arc<[u8]>) -> Option<(Pixels, bool)> {
    let mut decode = Decode::new(file, Goal::FirstFrame);
    let mut rgba = Vec::new();
    let end = loop {
        match decode.step(&mut { STEP }, &mut rgba) {
            Step::Rest => {}
            Step::Sized => {
                let image = decode.image().expect("it has a size");
                rgba.resize(image.width as usize * image.height as usize * 4, 0);
            }
            Step::Ended(end) => break end,
        }
    };
    let image = decode.image()?;
    let (own, _) = rgba.as_chunks::<4>();
    let size = [image.width, image.height].map(|side| side as usize);
    let (width, height) = match is_turned(&image) {
        true => (size[1], size[0]),
        false => (size[0], size[1]),
    };
    let at = |x: usize, y: usize| -> Pixel {
        let (right, below) = (width - 1 - x, height - 1 - y);
        let [x, y] = match image.exif.orientation {
            Some(2) => [right, y],
            Some(3) => [right, below],
            Some(4) => [x, below],
            Some(5) => [y, x],
            Some(6) => [y, right],
            Some(7) => [below, right],
            Some(8) => [below, x],
            _ => [x, y],
        };
        own[y * size[0] + x]
    };
    let all = (0..height).flat_map(|y| (0..width).map(move |x| (x, y)));
    let all = all.map(|(x, y)| at(x, y)).collect();
    let size = [width, height].map(|side| i32::try_from(side).expect("a side of a decode"));
    let pixels = match image.is_multiplied {
        true => Pixels::multiplied(size, all),
        false => Pixels::of(size, all),
    };
    Some((pixels, end == End::Done))
}

/// What a page gets for the picture that another program has on the clipboard: its file if that is a PNG, and one made of its pixels for
/// another kind.
pub fn png_of(file: &[u8]) -> Option<Vec<u8>> {
    if file.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Some(file.to_vec());
    }
    let (of, _) = pixels(file.into())?;
    let is_opaque = of.pixels.iter().all(|pixel| pixel[3] == 255);
    Some(raster::png::encoded(of.size, &of.pixels, is_opaque))
}

impl Files {
    pub fn new(is_drawn: bool, faces: Shared) -> Files {
        Files {
            kept: Mutex::default(),
            is_drawn,
            faces,
            drawings: OnceLock::new(),
            films: film_pictures::Pictures::default(),
        }
    }

    fn kept(&self) -> MutexGuard<'_, Kept> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn drawings(&self) -> &Drawings {
        self.drawings
            .get_or_init(|| Drawings::new(self.faces.clone()))
    }

    /// The image of a file, which has a number from now on. None for bytes that are none. `drawn`: the fragment of its address, of an
    /// SVG.
    pub fn read(&self, file: Vec<u8>, drawn: Option<&str>) -> Option<ImageFile> {
        self.named(File {
            bytes: file.into(),
            drawn: drawn.map(Arc::from),
        })
    }

    fn named(&self, file: File) -> Option<ImageFile> {
        let image = match &file.drawn {
            Some(fragment) => self.drawings().image(&file.bytes, fragment)?,
            None => ImageFile {
                bytes: file.bytes.len() as u64,
                ..ImageFile::of(size(&file.bytes)?, 0)
            },
        };
        let is_kept = self.is_drawn || file.drawn.is_some();
        let name = if is_kept { self.kept().name(file) } else { 0 };
        Some(ImageFile { name, ..image })
    }

    /// The number and the size of a glyph's picture.
    pub fn glyph(&self, of: &fonts::Picture) -> Option<(u32, [u32; 2])> {
        if let Some((_, known)) = self.kept().glyphs.get(&of.name()) {
            return *known;
        }
        let file: Arc<[u8]> = of.png().into();
        let size = size(&file).filter(|_| self.is_drawn);
        let mut kept = self.kept();
        let own = size.map(|size| {
            let name = kept.name(File {
                bytes: file,
                drawn: None,
            });
            (name, size)
        });
        kept.glyphs.insert(of.name(), (of.clone(), own));
        own
    }

    /// What another fragment names in the SVG that an image is of.
    pub fn part(&self, name: u32, fragment: &str) -> Option<ImageFile> {
        let file = self.get(name)?;
        self.named(File {
            drawn: Some(fragment.into()),
            ..file
        })
    }

    fn get(&self, name: u32) -> Option<File> {
        let at = (name as usize).checked_sub(1)?;
        self.kept().all.get(at).cloned()
    }

    pub fn is_vector(&self, name: u32) -> bool {
        self.get(name).is_some_and(|file| file.drawn.is_some())
    }

    /// What an SVG shows in a size.
    pub fn draw(&self, name: u32, size: [f32; 2]) -> Option<List> {
        let File { bytes, drawn } = self.get(name)?;
        self.drawings().draw(&bytes, &drawn?, size)
    }

    /// Those of an SVG are as many as it is large by itself, for a canvas: `Vectors` draws what a page shows of one.
    pub fn pixels(&self, name: u32) -> Option<Pixels> {
        let File { bytes, drawn } = self.get(name).filter(|_| self.is_drawn)?;
        let Some(fragment) = drawn else {
            return pixels(bytes).map(|of| of.0);
        };
        let size = self.drawings().image(&bytes, &fragment)?.size;
        let size = size.map(|side| (side.round() as i32).max(1));
        let list = self.draw(name, size.map(|side| side as f32))?;
        Some(vectors::pixels(&list, size))
    }
}

/// The files as a page asks for them.
pub struct Asked(pub Arc<Files>);

impl Images for Asked {
    fn read(&self, file: Vec<u8>, drawn: Option<&str>) -> Option<ImageFile> {
        self.0.read(file, drawn)
    }

    fn part(&self, image: u32, fragment: &str) -> Option<ImageFile> {
        self.0.part(image, fragment)
    }

    fn glyph(&self, of: &fonts::Picture) -> Option<(u32, [u32; 2])> {
        self.0.glyph(of)
    }

    fn pixels(&self, image: u32) -> Option<Pixels> {
        self.0.pixels(image)
    }

    fn whole(&self, file: Vec<u8>) -> Option<Pixels> {
        let (pixels, is_whole) = pixels(file.into())?;
        is_whole.then_some(pixels)
    }

    fn played(&self, file: &[u8]) -> Option<media::Facts> {
        media::facts(file)
    }

    fn film(&self, of: FilmPicture, goes_on: bool) -> Option<Poll<Option<u64>>> {
        self.0.is_drawn.then(|| self.0.films.shown(of, goes_on))
    }

    fn film_pixels(&self, of: FilmPicture) -> Poll<Option<Pixels>> {
        self.0.films.takes(of)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two pixels beside each other, red and blue, as a PNG with each orientation.
    #[test]
    fn a_picture_is_turned_as_its_file_says() {
        const RED: Pixel = [255, 0, 0, 255];
        const BLUE: Pixel = [0, 0, 255, 255];
        for (orientation, size, expected) in [
            (1, [2, 1], [RED, BLUE]),
            (2, [2, 1], [BLUE, RED]),
            (3, [2, 1], [BLUE, RED]),
            (4, [2, 1], [RED, BLUE]),
            (5, [1, 2], [RED, BLUE]),
            (6, [1, 2], [RED, BLUE]),
            (7, [1, 2], [BLUE, RED]),
            (8, [1, 2], [BLUE, RED]),
        ] {
            let file: Arc<[u8]> = png(orientation).into();
            assert_eq!(super::size(&file), Some(size.map(|side| side as u32)));
            let (own, _) = pixels(file).expect("an image");
            assert_eq!(
                (own.size, &own.pixels[..]),
                (size, &expected[..]),
                "{orientation}"
            );
        }
    }

    #[test]
    fn a_file_that_was_made_has_its_pixels() {
        let size = [70, 90];
        let pixel =
            |at: i32| raster::premultiplied([at as u8, (at / 70) as u8, 7, (at % 256) as u8]);
        for is_opaque in [false, true] {
            let all = (0..size[0] * size[1]).map(pixel);
            let all: Vec<Pixel> = all
                .map(|[r, g, b, a]| [r, g, b, if is_opaque { 255 } else { a }])
                .collect();
            let mut of = raster::png::Encoder::new([70, 90], is_opaque);
            for rows in all.chunks(70 * 40) {
                of.rows(rows);
            }
            let file = of.file().expect("it has every row");
            let (own, is_whole) = pixels(file[..].into()).expect("an image");
            assert!(is_whole && own.size == size && own.pixels == all);
            let cut = pixels(file[..file.len() / 2].into()).expect("an image");
            assert!(!cut.1);
        }
        assert!(png_of(b"BM").is_none());
    }

    fn png(orientation: u8) -> Vec<u8> {
        let mut file = b"\x89PNG\r\n\x1a\n".to_vec();
        let mut chunk = |kind: &[u8; 4], data: &[u8]| {
            file.extend((data.len() as u32).to_be_bytes());
            let sum = [kind, data].concat();
            file.extend(&sum);
            file.extend(crc(&sum).to_be_bytes());
        };
        chunk(b"IHDR", &[0, 0, 0, 2, 0, 0, 0, 1, 8, 2, 0, 0, 0]);
        let exif = [
            b"MM\0*\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0".as_slice(),
            &[orientation, 0, 0, 0, 0, 0, 0],
        ];
        chunk(b"eXIf", &exif.concat());
        // zlib with one stored block: RFC 1950 and RFC 1951 §3.2.4.
        let row = [0, 255, 0, 0, 0, 0, 255];
        let (mut a, mut b) = (1u32, 0u32);
        for byte in row {
            a += u32::from(byte);
            b += a;
        }
        let sum = (b << 16 | a).to_be_bytes();
        chunk(
            b"IDAT",
            &[&[0x78, 1, 1, 7, 0, 0xF8, 0xFF][..], &row, &sum].concat(),
        );
        chunk(b"IEND", b"");
        file
    }

    fn crc(bytes: &[u8]) -> u32 {
        !bytes.iter().fold(!0, |mut crc, byte| {
            crc ^= u32::from(*byte);
            for _ in 0..8 {
                crc = crc >> 1 ^ (0xEDB8_8320 & (crc & 1).wrapping_neg());
            }
            crc
        })
    }
}
