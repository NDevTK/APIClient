//! What is below the last backdrop of a picture, drawn by itself: who draws several pictures with the same below it has that once.

use super::{List, Picture, squares};
use crate::path::Area;
use crate::tile::{Pixel, Tile};
use std::ops::{Deref, Range};

/// What a group with a backdrop is drawn on, in some area: the picture below it, and what its own begins as.
#[derive(Clone)]
pub struct Below {
    picture: Tile,
    layer: Tile,
}

impl Below {
    /// That of a part of its area.
    pub fn piece(&self, area: Area) -> Below {
        Below {
            picture: self.picture.piece(area),
            layer: self.layer.piece(area),
        }
    }
}

impl<L: Deref<Target = List>> Picture<L> {
    /// The group whose backdrop is the last among some runs, where that can be drawn by itself: `below` and then `over` give the picture that
    /// `draw_runs` gives. So who has several pictures with the same below it draws that once.
    pub fn last_backdrop(&self, runs: &Range<usize>) -> Option<u32> {
        let all = self.backdrops.iter().enumerate();
        let all = all.filter_map(|(at, of)| Some((of.as_ref()?.first, at)));
        let (_, at) = all.filter(|(first, _)| runs.contains(first)).max()?;
        let group = &self.list.groups[at];
        let is_one = squares(self.area, self.area).len() == 1;
        let is_plain = group.parent.is_none() && group.filters.is_none();
        (is_one && is_plain).then_some(at as u32)
    }

    /// Of some runs, on a ground, those below such a group with what its backdrop makes of them.
    pub fn below(&self, group: u32, runs: &Range<usize>, area: Area, ground: Pixel) -> Below {
        let behind = self.behind(group).expect("it has a backdrop");
        let of = &self.list.groups[group as usize];
        let mut picture = Tile::new(self.drawn_for(runs, area));
        picture.pixels.fill(ground);
        self.draw_runs(runs.start..behind.first, &mut picture);
        let mut layer = match of.begins_below {
            true => picture.piece(area),
            false => Tile::new(area),
        };
        let shape = &of.backdrop.as_ref().expect("it has a backdrop").shape;
        let origin = [self.area.left, self.area.top];
        behind.lay(shape, Some(&picture), &mut layer, origin);
        Below {
            picture: picture.piece(area),
            layer,
        }
    }

    /// The runs from that group on, drawn over what is below it.
    pub fn over(&self, group: u32, runs: &Range<usize>, below: Below) -> Tile {
        let behind = self.behind(group).expect("it has a backdrop");
        let Below { mut picture, layer } = below;
        let square = (self.area, [self.area.left, self.area.top]);
        let numbers = behind.first..runs.end;
        self.draw_square(numbers, square, &mut picture, (false, vec![(group, layer)]));
        picture
    }
}
