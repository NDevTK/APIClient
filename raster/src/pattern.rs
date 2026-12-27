//! A shape filled with a picture of a list of its own that is repeated: SkPictureShader, which draws one of it as large as it is on the screen
//! and has the pixels go on in both directions.

use crate::image::{Album, Pixels};
use crate::list::{List, Paint, Picture, Run, Swatch};
use crate::matrix::Matrix;
use crate::path::Area;
use crate::shared::Shared;
use crate::tile::Tile;
use crate::tiled::Tiled;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

#[derive(Clone, PartialEq, Debug)]
pub struct Pattern {
    /// Which one of `List::swatches`.
    pub swatch: u32,
    /// How much of it is seen, from its origin on.
    pub size: [f32; 2],
    /// What maps it to the coordinates of the item.
    pub matrix: Matrix,
    pub alpha: f32,
}

/// The swatches that were drawn, by their numbers and how many pixels they have.
pub(crate) type Drawn = Arc<Mutex<HashMap<(u32, [i32; 2]), Arc<Pixels>>>>;

impl Pattern {
    /// How many pixels one has on each side, where any: SkPictureShader::CachedImageInfo::Make. `matrix` leads to the screen.
    fn sides(&self, matrix: &Matrix) -> Option<[i32; 2]> {
        let whole = matrix.after(&self.matrix);
        let long = |x: f32, y: f32| (x * x + y * y).sqrt();
        let mut by = [long(whole.a, whole.b), long(whole.c, whole.d)];
        if by.iter().any(|by| !by.is_finite() || *by <= NOTHING) {
            let area = (whole.a * whole.d - whole.b * whole.c).abs();
            let side = if area.is_finite() && area > NOTHING {
                area.sqrt()
            } else {
                1.0
            };
            by = [side; 2];
        }
        let mut size = [self.size[0] * by[0], self.size[1] * by[1]];
        const LARGEST: f32 = 2048.0 * 2048.0;
        let area = size[0] * size[1];
        if area > LARGEST {
            let less = (LARGEST / area).sqrt();
            size = size.map(|side| side * less);
        }
        let size = size.map(|side| side.ceil() as i32);
        size.iter().all(|side| *side > 0).then_some(size)
    }

    fn tiled(&self, image: Arc<Pixels>) -> Tiled {
        let by = [0, 1].map(|axis| self.size[axis] / image.size[axis] as f32);
        Tiled {
            repeats: [true; 2],
            matrix: self.matrix.after(&Matrix::scale(by[0], by[1])),
            is_smooth: true,
            alpha: 255,
            image,
        }
    }
}

/// SK_ScalarNearlyZero.
const NOTHING: f32 = 1.0 / 4096.0;

/// The picture that a pattern repeats on a screen to which this matrix leads. None where nothing of it shows.
pub(crate) fn tiled(
    of: &Pattern,
    matrix: &Matrix,
    list: &List,
    (drawn, album): (&Drawn, &Arc<Album>),
) -> Option<Tiled> {
    let key = (of.swatch, of.sides(matrix)?);
    let get = |key| {
        let drawn = drawn.lock().unwrap_or_else(PoisonError::into_inner);
        drawn.get(&key).cloned()
    };
    // The patterns within a swatch are of those behind it, and drawn first.
    let mut open = vec![(key, of.size)];
    while let Some(&(key, size)) = open.last() {
        if get(key).is_some() {
            open.pop();
            continue;
        }
        let (number, sides) = key;
        let by = [0, 1].map(|axis| sides[axis] as f32 / size[axis]);
        let own = list.swatches[number as usize].scaled(Matrix::scale(by[0], by[1]));
        let ready = open.len();
        for (place, item) in own.items() {
            if let Paint::Pattern(of) = &item.paint {
                debug_assert!(of.swatch > number, "one within another stands behind it");
                let sides = of.sides(&own.matrix(place.transform));
                let key = sides.map(|sides| (of.swatch, sides));
                let missing = key.filter(|key| get(*key).is_none());
                open.extend(missing.map(|key| (key, of.size)));
            }
        }
        if open.len() > ready {
            continue;
        }
        let area = Area {
            left: 0,
            top: 0,
            right: sides[0],
            bottom: sides[1],
        };
        let mut tile = Tile::new(area);
        Picture::of_swatch(&own, area, album.clone(), drawn.clone()).draw(&mut tile);
        let pixels = Arc::new(Pixels::multiplied(sides, tile.take()));
        let mut drawn = drawn.lock().unwrap_or_else(PoisonError::into_inner);
        drawn.insert(key, pixels);
        open.pop();
    }
    get(key).map(|pixels| of.tiled(pixels))
}

impl Swatch {
    /// What it shows once all of it goes through a matrix.
    fn scaled(&self, by: Matrix) -> List {
        let mut own = List {
            transforms: self.transforms.clone(),
            clips: self.clips.clone(),
            groups: self.groups.clone(),
            runs: self.runs.clone(),
            swatches: Shared::default(),
        };
        let root = own.transforms.first_mut().expect("one that all is in");
        root.matrix = by.after(&root.matrix);
        own
    }
}

impl List {
    /// Exchanges the page of the list with one of its swatches, whose patterns are found as those of the page.
    pub fn swap(&mut self, swatch: usize) {
        let of = &mut self.swatches[swatch];
        std::mem::swap(&mut self.transforms, &mut of.transforms);
        std::mem::swap(&mut self.clips, &mut of.clips);
        std::mem::swap(&mut self.groups, &mut of.groups);
        std::mem::swap(&mut self.runs, &mut of.runs);
    }

    /// Puts the swatches of a list whose runs are `runs` behind its own.
    pub(crate) fn adopt(&mut self, swatches: Vec<Swatch>, runs: &mut Shared<Run>) {
        if swatches.is_empty() {
            return;
        }
        let first = self.swatches.len() as u32;
        self.swatches.extend(swatches);
        let new = self.swatches[first as usize..].iter_mut();
        for runs in new.map(|of| &mut of.runs).chain([runs]) {
            for run in runs.iter_mut().filter(|run| run.part.names_swatches()) {
                let part = run.part.changed(|item| {
                    if let Paint::Pattern(of) = &mut item.paint {
                        of.swatch += first;
                    }
                });
                run.part = Arc::new(part);
            }
        }
    }
}
