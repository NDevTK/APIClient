//! What of a picture goes by in the window together, and what stands still in it: css-position-3 §2.1 Containing Blocks of Positioned Boxes,
//! "fixed". The person's window moves each layer by itself, so a page that is scrolled needs no other picture for that.
//!
//! Residual. Not covered: a group with an opacity that has some of both, all of which goes with what is first in it, what is above the
//! last layer that a frame may have, a box that sticks, and an area inside of the page that scrolls. The next diff builds: a layer for each scroll area with the map that moves it. Absence shows
//! as: a header that jumps back as a page is scrolled whose scripts keep it from drawing.

use apiclient_messages::picture::LAYERS;
use raster::list::{Item, List};
use std::ops::Range;

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Layer {
    pub is_still: bool,
    /// Those of the picture's items that it has.
    pub items: Range<usize>,
}

/// The layers of a picture from below, the first of which goes by. `still`: the transform that all is in which does not.
pub fn layers(list: &List, still: Option<u32>) -> Vec<Layer> {
    let mut stands: Vec<bool> = Vec::with_capacity(list.transforms.len());
    for (number, of) in list.transforms.iter().enumerate() {
        let around = of.parent.is_some_and(|parent| stands[parent as usize]);
        stands.push(around || still == Some(number as u32));
    }
    // The first group that is around each, and whether what is first in it stands still.
    let mut roots: Vec<usize> = Vec::with_capacity(list.groups.len());
    for (number, of) in list.groups.iter().enumerate() {
        roots.push(of.parent.map_or(number, |parent| roots[parent as usize]));
    }
    let mut groups: Vec<Option<bool>> = vec![None; list.groups.len()];
    let mut is_still = |item: &Item| {
        let own = item.transform.is_some_and(|of| stands[of as usize]);
        match item.group {
            None => own,
            Some(group) => *groups[roots[group as usize]].get_or_insert(own),
        }
    };
    let mut all = vec![Layer {
        is_still: false,
        items: 0..0,
    }];
    for (number, item) in list.items.iter().enumerate() {
        let is_still = is_still(item);
        let last = all.last_mut().expect("the first is there");
        if last.is_still == is_still || all.len() == LAYERS as usize {
            all.last_mut().expect("just seen").items.end = number + 1;
        } else {
            let items = number..number + 1;
            all.push(Layer { is_still, items });
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use raster::list::{Group, Paint, Shape, Transform};
    use raster::matrix::Matrix;
    use raster::mode::Mode;
    use raster::path::Rect;

    fn item(transform: Option<u32>, group: Option<u32>) -> Item {
        Item {
            transform,
            clip: None,
            group,
            shape: Shape::Rect(Rect::new(0.0, 0.0, 1.0, 1.0)),
            paint: Paint::Color([0; 4]),
            mode: Mode::SrcOver,
        }
    }

    #[test]
    fn what_stands_still_is_a_layer_of_its_own() {
        let transform = |parent| Transform {
            parent,
            matrix: Matrix::IDENTITY,
        };
        let group = |parent| Group {
            parent,
            opacity: 0.5,
            begins_below: false,
            is_light: false,
            filters: None,
            mode: Mode::SrcOver,
            clip: None,
        };
        let list = List {
            transforms: vec![transform(None), transform(Some(0)), transform(None)],
            groups: vec![group(None), group(Some(0))],
            items: vec![
                item(Some(0), None),
                item(Some(1), None),
                item(None, None),
                item(Some(2), None),
                item(Some(1), Some(1)),
                item(None, Some(0)),
            ],
            ..List::default()
        };
        let all = layers(&list, Some(0));
        let all: Vec<_> = all
            .into_iter()
            .map(|of| (of.is_still, of.items.start, of.items.end))
            .collect();
        let wanted = [(false, 0, 0), (true, 0, 2), (false, 2, 4), (true, 4, 6)];
        assert_eq!(all, wanted);
    }
}
