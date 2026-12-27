//! What of a picture goes by in the window together, and what stands still in it: css-position-3 §2.1 Containing Blocks of Positioned Boxes,
//! "fixed". The person's window moves each layer by itself, so a page that is scrolled needs no other picture for that.
//!
//! What takes more layers than a frame may have, or more filtering than the window does for one, is drawn into one picture with all that is
//! below it. That stands still, and is drawn again as the page is scrolled.
//!
//! Residual. Not covered: a group with an opacity that has some of both, all of which goes with what is first in it, a box that sticks, and
//! an area inside of the page that scrolls. The next diff builds: a layer for each scroll area with the map that moves it. Absence shows
//! as: a header that jumps back as a page is scrolled whose scripts keep it from drawing.

use apiclient_messages::picture::{FILTERED, LAYERS, STEPS};
use raster::filter::Filter;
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

/// The layers of a picture, from below.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Layers {
    pub all: Vec<Layer>,
    /// The first has things of both kinds and stands still: it is the page as it is scrolled, and another where it is scrolled further.
    pub is_flat: bool,
}

/// `still`: the transform that all is in which does not go by. `cost`: what the backdrop of a group costs the window.
pub fn layers(list: &List, still: Option<u32>, cost: impl Fn(u32) -> u64) -> Layers {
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
    let root = |item: &Item| Some(roots[item.group? as usize] as u32);
    let has_backdrop = |group: &u32| list.groups[*group as usize].backdrop.is_some();
    let fits = |group: u32| {
        let own = list.groups[group as usize].backdrop.as_ref();
        own.is_some_and(|own| {
            let steps = &own.filters.steps;
            steps.len() <= STEPS && steps.iter().all(Filter::is_function)
        })
    };
    let (mut is_flat, mut spent) = (false, 0);
    let mut all = vec![Layer {
        is_still: false,
        items: 0..0,
        backdrop: None,
    }];
    // The group that the item before is in.
    let mut before = None;
    for (number, item) in list.items.iter().enumerate() {
        let is_still = is_still(item);
        let group = root(item);
        let last_group = std::mem::replace(&mut before, group);
        let is_one = group.is_some() && last_group == group;
        // What is below it is in the same picture where there is one layer that moves with it.
        let is_apart = all.len() > 1 || is_still != all[0].is_still;
        let backdrop = group.filter(|group| is_apart && has_backdrop(group));
        let last = all.last_mut().expect("the first is there");
        if is_one || last.is_still == is_still && last.backdrop == backdrop {
            last.items.end = number + 1;
            continue;
        }
        let more = backdrop.map_or(0, &cost);
        if all.len() == LAYERS as usize
            || backdrop.is_some_and(|of| !fits(of) || spent + more > FILTERED)
        {
            (is_flat, spent) = (true, 0);
            all = vec![Layer {
                is_still: true,
                items: 0..number + 1,
                backdrop: None,
            }];
            continue;
        }
        spent += more;
        all.push(Layer {
            is_still,
            items: number..number + 1,
            backdrop,
        });
    }
    Layers { all, is_flat }
}

#[cfg(test)]
mod tests {
    use super::*;
    use raster::filter::{Backdrop, Filters};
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
            ]
            .into(),
            ..List::default()
        };
        let all = layers(&list, Some(0), |_| 1);
        let seen = |of: Layers| -> Vec<_> {
            let all = of.all.into_iter();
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
        let all = layers(&list, Some(0), |_| 1);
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
        let all = layers(&list, Some(0), |_| 1);
        assert_eq!(seen(all), [(false, 0, 2, None), (true, 2, 3, None)]);
    }

    /// Where the window would filter too much, what is below is one picture with it.
    #[test]
    fn what_is_too_much_for_the_window_is_drawn_into_one_picture() {
        let transform = Transform {
            parent: None,
            matrix: Matrix::IDENTITY,
        };
        let backdrop = Backdrop {
            filters: Filters {
                transform: None,
                steps: vec![Filter::Blur(1.0)],
            },
            shape: Shape::Rect(Rect::new(0.0, 0.0, 1.0, 1.0)),
        };
        let group = Group {
            parent: None,
            opacity: 1.0,
            begins_below: false,
            is_light: false,
            filters: None,
            backdrop: Some(Box::new(backdrop)),
            mode: Mode::SrcOver,
            clip: None,
        };
        // Each has two items, as one with a mask does.
        let items = (0..5).flat_map(|of| [of, of]);
        let mut items: Vec<_> = items
            .map(|of| item((of % 2 == 0).then_some(0), Some(of)))
            .collect();
        items.insert(0, item(None, None));
        let list = List {
            transforms: vec![transform],
            groups: vec![group; 5],
            items: items.into(),
            ..List::default()
        };
        let seen = |cost: u64| {
            let of = layers(&list, Some(0), |_| cost);
            let spent = of.all.iter().filter(|of| of.backdrop.is_some()).count() as u64 * cost;
            assert!(spent <= FILTERED);
            let of_layer = |of: Layer| (of.is_still, of.items, of.backdrop);
            (
                of.is_flat,
                of.all.into_iter().map(of_layer).collect::<Vec<_>>(),
            )
        };
        let (is_flat, all) = seen(FILTERED / 5);
        assert!(!is_flat && all.len() == 6);
        let wanted = vec![
            (true, 0..7, None),
            (false, 7..9, Some(3)),
            (true, 9..11, Some(4)),
        ];
        assert_eq!(seen(FILTERED / 2), (true, wanted));
        // The third stands still and goes with all that is below it, and then the last does.
        assert_eq!(seen(FILTERED + 1), (true, vec![(true, 0..11, None)]));
    }
}
