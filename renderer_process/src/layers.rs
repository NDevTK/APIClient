//! What of a picture goes by in the window together, and what stands still in it: css-position-3 §2.1 Containing Blocks of Positioned Boxes,
//! "fixed". The person's window moves each layer by itself, so a page that is scrolled needs no other picture for that.
//!
//! Residual. Not covered: a group with an opacity that has some of both, all of which goes with what is first in it, what is above the
//! last layer that a frame may have, a box that sticks, and an area inside of the page that scrolls. The next diff builds: a layer for each scroll area with the map that moves it. Absence shows
//! as: a header that jumps back as a page is scrolled whose scripts keep it from drawing.

use apiclient_messages::picture::{LAYERS, STEPS};
use raster::list::{Item, List};
use std::ops::Range;

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Layer {
    pub is_still: bool,
    /// Those of the picture's items that it has.
    pub items: Range<usize>,
    /// The group whose backdrop is all that they are, where there is something below it that moves by itself.
    pub backdrop: Option<u32>,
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
    let backdrop = |item: &Item| {
        let group = roots[item.group? as usize];
        let steps = list.groups[group].backdrop.as_ref()?.filters.steps.len();
        (steps <= STEPS).then_some(group as u32)
    };
    let mut all = vec![Layer {
        is_still: false,
        items: 0..0,
        backdrop: None,
    }];
    for (number, item) in list.items.iter().enumerate() {
        let is_still = is_still(item);
        let count = all.len();
        // Behind the last one there may be a picture. The first has all that is below what is in it.
        let is_apart = count > 1 || is_still;
        let backdrop = backdrop(item).filter(|_| is_apart);
        let last = all.last_mut().expect("the first is there");
        let backdrop =
            backdrop.filter(|own| last.backdrop == Some(*own) || count + 1 < LAYERS as usize);
        let is_same = last.is_still == is_still && last.backdrop == backdrop;
        if is_same || count == LAYERS as usize {
            last.items.end = number + 1;
        } else {
            all.push(Layer {
                is_still,
                items: number..number + 1,
                backdrop,
            });
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use raster::filter::{Backdrop, Filter, Filters};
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
            backdrop: None,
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
        let seen = |all: Vec<Layer>| -> Vec<_> {
            let all = all.into_iter();
            all.map(|of| (of.is_still, of.items.start, of.items.end, of.backdrop))
                .collect()
        };
        let wanted = [
            (false, 0, 0, None),
            (true, 0, 2, None),
            (false, 2, 4, None),
            (true, 4, 6, None),
        ];
        assert_eq!(seen(all), wanted);
        // A filter of what is below is one where that is not of one layer.
        let mut list = list;
        list.groups[0].backdrop = Some(Box::new(Backdrop {
            filters: Filters {
                transform: None,
                steps: vec![Filter::Blur(1.0)],
            },
            shape: Shape::Rect(Rect::new(0.0, 0.0, 1.0, 1.0)),
        }));
        list.items.push(item(Some(1), None));
        let all = layers(&list, Some(0));
        let wanted = [
            (false, 0, 0, None),
            (true, 0, 2, None),
            (false, 2, 4, None),
            (true, 4, 6, Some(0)),
            (true, 6, 7, None),
        ];
        assert_eq!(seen(all), wanted);
        list.items.drain(..4);
        list.items[0].transform = None;
        let all = layers(&list, Some(0));
        assert_eq!(seen(all), [(false, 0, 2, None), (true, 2, 3, None)]);
    }
}
