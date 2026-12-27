//! The SVG images of a page: each is drawn in the size that it is seen in, as a list that is laid in the place of the image. One that is
//! repeated is drawn once, and its pixels are repeated, as SkPictureShader has it.

use crate::images::Files;
use raster::Tile;
use raster::image::{Pixels, Source, Stretched};
use raster::list::{Group, Item, List, Paint, Picture, Place, Run, Shape};
use raster::matrix::Matrix;
use raster::mode::Mode;
use raster::path::{Area, Rect};
use raster::repeat::{Motif, Repeated};
use std::collections::HashMap;
use std::sync::Arc;

/// A file by its name, and a size by the bits of its sides.
type Drawn = (u32, [u32; 2]);

/// What was made of such images for a list and the one before it.
struct Made<T> {
    now: HashMap<Drawn, Arc<T>>,
    before: HashMap<Drawn, Arc<T>>,
}

impl<T> Default for Made<T> {
    fn default() -> Made<T> {
        Made {
            now: HashMap::new(),
            before: HashMap::new(),
        }
    }
}

impl<T> Made<T> {
    fn turn(&mut self) {
        self.before = std::mem::take(&mut self.now);
    }

    /// None for one that waits for a font: it is asked again with the next list.
    fn get(&mut self, key: Drawn, make: impl FnOnce() -> Option<T>) -> Option<Arc<T>> {
        let known = self.now.get(&key).cloned();
        let known = known.or_else(|| self.before.remove(&key));
        let made = known.or_else(|| make().map(Arc::new))?;
        self.now.insert(key, made.clone());
        Some(made)
    }
}

#[derive(Default)]
pub struct Vectors {
    lists: Made<List>,
    pixels: Made<Pixels>,
}

fn sides(of: Rect) -> [f32; 2] {
    [of.right - of.left, of.bottom - of.top]
}

/// How large the whole image is where a part of it is drawn over this rectangle, and where its corner is.
fn whole(of: &Stretched, to: Rect) -> ([f32; 2], [f32; 2]) {
    let (own, part) = (sides(to), sides(of.from));
    let by = [0, 1].map(|axis: usize| own[axis] / part[axis]);
    let size = [0, 1].map(|axis: usize| of.size[axis] * by[axis]);
    (
        size,
        [to.left - of.from.left * by[0], to.top - of.from.top * by[1]],
    )
}

/// What a list shows in so many pixels.
pub fn pixels(list: &List, size: [i32; 2]) -> Pixels {
    let area = Area {
        left: 0,
        top: 0,
        right: size[0],
        bottom: size[1],
    };
    let mut tile = Tile::new(area);
    Picture::new(list, area).draw(&mut tile);
    Pixels::multiplied(size, tile.take())
}

/// The number of an image that is an SVG file.
fn vector(files: &Files, of: &Stretched) -> Option<u32> {
    match of.image {
        Source::Named(name) => files.is_vector(name).then_some(name),
        Source::Own(_) => None,
    }
}

impl Vectors {
    fn list(&mut self, files: &Files, name: u32, size: [f32; 2]) -> Option<Arc<List>> {
        let key = (name, size.map(f32::to_bits));
        self.lists.get(key, || files.draw(name, size))
    }

    /// The list with what its images of such files show.
    pub fn laid(&mut self, files: &Files, mut list: List) -> List {
        self.lists.turn();
        self.pixels.turn();
        for swatch in 0..list.swatches.len() {
            list.swap(swatch);
            list = self.filled(files, list);
            list.swap(swatch);
        }
        self.filled(files, list)
    }

    /// The same but for what is in its swatches.
    fn filled(&mut self, files: &Files, list: List) -> List {
        let vector_of = |item: &Item| match &item.paint {
            Paint::Image(of) => vector(files, of),
            Paint::Repeated(of) => match &of.motif {
                Motif::Image(of) => vector(files, of),
                Motif::Gradient(..) => None,
            },
            _ => None,
        };
        let has_one = |run: &Run| {
            run.part.names_images() && run.part.iter().any(|of| vector_of(of).is_some())
        };
        if !list.runs.iter().any(has_one) {
            return list;
        }
        let mut new = List {
            runs: Vec::with_capacity(list.runs.len()).into(),
            ..list
        };
        for run in list.runs {
            if !has_one(&run) {
                new.runs.push(run);
                continue;
            }
            for item in run.part.iter().cloned() {
                let vector = vector_of(&item);
                self.puts(files, &mut new, (run.place, item), vector);
            }
        }
        new
    }

    /// Puts an item behind the others of a list, or what the image shows that it is of, by its number.
    fn puts(
        &mut self,
        files: &Files,
        new: &mut List,
        (place, item): (Place, Item),
        vector: Option<u32>,
    ) {
        match (vector, item.paint, item.shape) {
            (Some(name), Paint::Image(of), Shape::Rect(to)) => {
                let (size, [left, top]) = whole(&of, to);
                let Some(inner) = self.list(files, name, size) else {
                    return;
                };
                let mut group = place.group;
                if of.alpha < 255 || item.mode != Mode::SrcOver {
                    new.groups.push(Group {
                        parent: group,
                        opacity: f32::from(of.alpha) / 255.0,
                        begins_below: false,
                        is_light: false,
                        filters: None,
                        backdrop: None,
                        mode: item.mode,
                        clip: place.clip,
                    });
                    group = Some(new.groups.len() as u32 - 1);
                }
                let place = Place { group, ..place };
                let matrix = Matrix::shift(left, top);
                new.lay(List::clone(&inner), place, Shape::Rect(to), matrix);
            }
            (Some(name), Paint::Repeated(of), shape) => {
                let Repeated { tile, step, motif } = *of;
                let Motif::Image(motif) = motif else {
                    unreachable!("it is one of an image");
                };
                let size = sides(tile).map(|side| (side.round() as i32).max(1));
                let own = size.map(|side| side as f32);
                let Some(list) = self.list(files, name, own) else {
                    return;
                };
                let key = (name, own.map(f32::to_bits));
                let made = self.pixels.get(key, || Some(pixels(&list, size)));
                let motif = Motif::Image(Stretched {
                    image: Source::Own(made.expect("it was just made")),
                    size: own,
                    from: Rect::new(0.0, 0.0, own[0], own[1]),
                    ..motif
                });
                let paint = Paint::Repeated(Box::new(Repeated { tile, step, motif }));
                new.put(
                    place,
                    Item {
                        shape,
                        paint,
                        ..item
                    },
                );
            }
            (name, paint, shape) => {
                debug_assert!(name.is_none(), "an image is drawn over a rectangle");
                new.put(
                    place,
                    Item {
                        shape,
                        paint,
                        ..item
                    },
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use raster::image::Album;
    use raster::list::{Swatch, Transform};
    use raster::pattern::Pattern;
    use renderer_faces::Shared;

    const FILE: &[u8] = b"<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 2 1'><rect width='1' height='1' fill='red'/></svg>";

    fn item(shape: Rect, paint: Paint) -> List {
        let item = Item {
            shape: Shape::Rect(shape),
            paint,
            mode: Mode::SrcOver,
        };
        let mut list = List::default();
        list.put(Place::default(), item);
        list
    }

    /// Whether each of these pixels is red and not empty.
    fn reds(files: &Arc<Files>, list: &List, places: [[i32; 2]; 4]) -> [bool; 4] {
        let area = Area {
            left: 0,
            top: 0,
            right: 20,
            bottom: 20,
        };
        let mut tile = Tile::new(area);
        let files = files.clone();
        let album = Album::new(Box::new(move |image| files.pixels(image)));
        Picture::with_images(list, area, Arc::new(album)).draw(&mut tile);
        places.map(|[x, y]| match tile.pixels[(y * 20 + x) as usize] {
            [255, 0, 0, 255] => true,
            [0, 0, 0, 0] => false,
            other => panic!("{other:?} at {x},{y}"),
        })
    }

    #[test]
    fn a_drawing_stands_in_the_place_of_its_image() {
        let files = Arc::new(Files::new(true, Shared::default()));
        let image = files.read(FILE.to_vec(), Some("")).expect("an image");
        assert_eq!(image.size, [300.0, 150.0]);
        assert_eq!(
            files.read(b"<svg/>".to_vec(), Some("")),
            None,
            "it is of no namespace"
        );
        let mut vectors = Vectors::default();
        // The right half of one that is 16 by 8 in whole.
        let of = Stretched {
            image: Source::Named(image.name),
            size: [300.0, 150.0],
            from: Rect::new(75.0, 0.0, 300.0, 150.0),
            is_smooth: true,
            alpha: 255,
        };
        let alone = Paint::Image(Box::new(of.clone()));
        let alone = vectors.laid(&files, item(Rect::new(4.0, 2.0, 16.0, 10.0), alone));
        let places = [[3, 5], [4, 5], [7, 9], [8, 5]];
        assert_eq!(reds(&files, &alone, places), [false, true, true, false]);
        let of = Stretched {
            from: Rect::new(0.0, 0.0, 300.0, 150.0),
            ..of
        };
        let whole = Paint::Image(Box::new(of.clone()));
        let motif = Motif::Image(of);
        let tile = Rect::new(0.0, 0.0, 4.0, 2.0);
        let paint = Paint::Repeated(Box::new(Repeated {
            tile,
            step: [4.0, 2.0],
            motif,
        }));
        let all = vectors.laid(&files, item(Rect::new(0.0, 0.0, 20.0, 20.0), paint));
        assert_eq!(
            reds(&files, &all, [[1, 1], [2, 1], [9, 13], [11, 13]]),
            [true, false, true, false]
        );
        // The same within what a pattern repeats each four pixels.
        let mut list = item(
            Rect::new(0.0, 0.0, 20.0, 20.0),
            Paint::Pattern(Box::new(Pattern {
                swatch: 0,
                size: [4.0, 2.0],
                matrix: Matrix::shift(1.0, 0.0),
                alpha: 1.0,
            })),
        );
        let mut shown = item(Rect::new(0.0, 0.0, 4.0, 2.0), whole);
        shown.runs[0].place.transform = Some(0);
        list.swatches.push(Swatch {
            transforms: vec![Transform {
                parent: None,
                matrix: Matrix::IDENTITY,
            }],
            clips: Vec::new(),
            groups: Vec::new(),
            runs: shown.runs,
        });
        let all = vectors.laid(&files, list);
        assert_eq!(
            reds(&files, &all, [[1, 1], [2, 1], [9, 13], [11, 13]]),
            [true, true, true, false]
        );
    }

    /// As sprites of icons are written.
    #[test]
    fn a_fragment_names_what_is_seen() {
        const FILE: &str = "<svg xmlns='http://www.w3.org/2000/svg' width='20' height='20'>\
             <style>svg>[id]{display:none}svg>[id]:target{display:inline}</style>\
             <rect id='a' width='5' height='5' fill='red'/><g id='b'><rect x='10' width='5' height='5' fill='red'/></g>\
             <rect y='10' width='5' height='5' fill='red'/><view id='c' viewBox='5 5 20 20'/></svg>";
        let files = Arc::new(Files::new(true, Shared::default()));
        let whole = files.read(FILE.into(), Some("a")).expect("an image");
        let seen = |name: u32| {
            let list = files.draw(name, [20.0; 2]).expect("it is drawn");
            reds(&files, &list, [[2, 2], [12, 2], [2, 12], [2, 7]])
        };
        assert_eq!(seen(whole.name), [true, false, true, false]);
        let part = |fragment| files.part(whole.name, fragment).expect("an image").name;
        assert_eq!(seen(part("b")), [false, true, true, false]);
        assert_eq!(seen(part("")), [false, false, true, false]);
        assert_eq!(seen(part("c")), [false; 4]);
        assert_eq!(part("a"), whole.name);
    }
}
