//! A picture that is as another but for some of its transforms and how much some of its groups show: Chrome's compositor changes these two of a
//! property tree without another paint.

use super::{Item, List, Node, Picture};
use crate::matrix::Matrix;
use crate::path::{Path, Rect};
use std::collections::HashMap;
use std::ops::Deref;
use std::sync::{Mutex, PoisonError};

/// The matrix of some transforms of a list, and the opacity of some of its groups.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Moves {
    pub matrices: Vec<(u32, Matrix)>,
    pub opacities: Vec<(u32, f32)>,
}

impl Moves {
    /// Those of a later moment on top of these.
    pub fn follow(&mut self, later: Moves) {
        self.matrices
            .retain(|(at, _)| later.matrices.iter().all(|(other, _)| other != at));
        self.opacities
            .retain(|(at, _)| later.opacities.iter().all(|(other, _)| other != at));
        self.matrices.extend(later.matrices);
        self.opacities.extend(later.opacities);
    }

    /// The list with these in it. Its items stay the other's.
    pub fn of(&self, list: &List) -> List {
        let mut list = list.clone();
        for (at, matrix) in &self.matrices {
            list.transforms[*at as usize].matrix = *matrix;
        }
        for (at, opacity) in &self.opacities {
            list.groups[*at as usize].opacity = *opacity;
        }
        list
    }
}

/// The rectangle around each item in the picture, or none where all of that may be in it.
pub fn all_bounds(list: &List) -> Vec<Option<Rect>> {
    list.items.iter().map(|of| bounds(list, of)).collect()
}

/// The rectangle around an item in the picture.
fn bounds(list: &List, item: &Item) -> Option<Rect> {
    let matrix = list.matrix(item.transform);
    Path::rect(item.shape.bounds()?).mapped(&matrix).bounds()
}

impl<L: Deref<Target = List>> Picture<L> {
    /// The picture of a list that these moves made of this one's. What was made for its items stays.
    pub fn moved(&self, list: L, moves: &Moves) -> Picture<L> {
        // A parent stands before what is in it.
        let mut is_moved = vec![false; list.transforms.len()];
        for (at, of) in list.transforms.iter().enumerate() {
            let around = of.parent.is_some_and(|parent| is_moved[parent as usize]);
            is_moved[at] = around || moves.matrices.iter().any(|(own, _)| *own as usize == at);
        }
        let is_in = |of: Node| of.is_some_and(|of| is_moved[of as usize]);
        let mut around = self.bounds.clone();
        for (own, item) in around.iter_mut().zip(&list.items) {
            if is_in(item.transform) {
                *own = bounds(&list, item);
            }
        }
        let has_other_clips = list.clips.iter().any(|clip| is_in(clip.transform));
        let regions = match has_other_clips {
            true => HashMap::new(),
            false => self
                .regions
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone(),
        };
        let made = self
            .made
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        Picture {
            filters: Self::filters_of(&list),
            backdrops: Self::behind_all(&list, self.area),
            extents: list.extents(&around),
            bounds: around,
            list,
            area: self.area,
            album: self.album.clone(),
            drawn: self.drawn.clone(),
            is_swatch: self.is_swatch,
            regions: Mutex::new(regions),
            made: Mutex::new(made),
        }
    }
}
