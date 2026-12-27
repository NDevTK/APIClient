//! Pictures of a page where something becomes another: tiles that are kept are those of the new picture.

use raster::Tile;
use raster::filter::{Backdrop, Filter, Filters};
use raster::list::{
    Clip, Group, Item, List, Node, Paint, Part, Picture, Place, Run, Shape, Swatch, Transform,
};
use raster::matrix::Matrix;
use raster::mode::Mode;
use raster::path::{Area, Rect};
use raster::pattern::Pattern;
use raster::shared::Shared;
use std::sync::Arc;

const AREA: Area = Area {
    left: 0,
    top: 0,
    right: 200,
    bottom: 160,
};

const TILE: i32 = 20;

/// The transforms of the things that stand on the page, of what is blurred on it, of the dialog's ground and of the dialog.
const THINGS: u32 = 0;
const DIALOG: u32 = 3;

fn rect([left, top, width, height]: [f32; 4]) -> Shape {
    Shape::Rect(Rect::new(left, top, left + width, top + height))
}

fn item([transform, clip, group]: [Node; 3], at: [f32; 4], color: [u8; 4]) -> Run {
    let place = Place {
        transform,
        clip,
        group,
    };
    let item = Item {
        shape: rect(at),
        paint: Paint::Color(color),
        mode: Mode::SrcOver,
    };
    let part = Arc::new(Part::from_iter([item]));
    Run { place, part }
}

/// Has the seventh thing painted so.
fn painted(list: &mut List, paint: Paint) {
    let part = list.runs[6].part.changed(|item| item.paint = paint.clone());
    list.runs[6].part = Arc::new(part);
}

fn filters(transform: u32, steps: Vec<Filter>) -> Filters {
    Filters {
        transform: Some(transform),
        steps,
    }
}

/// Things in rows, one of them cut and one of them blurred, a ground over all that blurs it, and a dialog on that.
fn page() -> List {
    let shift = |x, y| Transform {
        parent: None,
        matrix: Matrix::shift(x, y),
    };
    let group = |opacity| Group {
        parent: None,
        opacity,
        begins_below: false,
        mode: Mode::SrcOver,
        clip: None,
        is_light: false,
        filters: None,
        backdrop: None,
    };
    let mut list = List {
        transforms: vec![
            shift(1.5, 2.0),
            shift(110.0, 90.0),
            shift(0.0, 0.0),
            shift(60.0, 50.0),
        ],
        clips: vec![Clip {
            parent: None,
            transform: Some(THINGS),
            shape: rect([0.0, 0.0, 170.0, 15.5]),
        }],
        groups: vec![
            Group {
                filters: Some(Box::new(filters(1, vec![Filter::Blur(1.0)]))),
                ..group(0.7)
            },
            Group {
                backdrop: Some(Box::new(Backdrop {
                    filters: filters(2, vec![Filter::Blur(2.0)]),
                    shape: rect([0.0, 0.0, 200.0, 160.0]),
                })),
                ..group(1.0)
            },
        ],
        runs: Shared::default(),
        swatches: Shared::default(),
    };
    for at in 0..12_u8 {
        let [x, y] = [at % 4, at / 4].map(|at| f32::from(at) * 45.0);
        let clip = (at < 4).then_some(0);
        let color = [at * 20, 255 - at * 20, 90, 200];
        let own = item([Some(THINGS), clip, None], [x, y, 30.0, 25.5], color);
        list.runs.push(own);
    }
    let blurred = item(
        [Some(1), None, Some(0)],
        [0.0, 0.0, 12.0, 9.0],
        [0, 0, 0, 255],
    );
    let ground = item(
        [Some(2), None, Some(1)],
        [0.0, 0.0, 200.0, 160.0],
        [0, 0, 0, 90],
    );
    let dialog = item([Some(DIALOG), None, None], [0.0, 0.0, 41.0, 33.0], [255; 4]);
    list.runs.extend([blurred, ground, dialog]);
    list
}

/// Draws a tile of all of it, by itself.
fn drawn(picture: &Picture<&List>, count: usize, part: Area) -> Tile {
    let mut tile = Tile::new(picture.drawn_for(&(0..count), part));
    tile.pixels.fill([255; 4]);
    picture.draw(&mut tile);
    tile.part(part)
}

/// How many tiles are kept as the page becomes another, and of how many what is below the dialog's ground.
fn kept(change: impl FnOnce(&mut List)) -> [usize; 2] {
    kept_from(|_| (), change)
}

/// The same from a page that was changed before.
fn kept_from(first: impl FnOnce(&mut List), change: impl FnOnce(&mut List)) -> [usize; 2] {
    let (mut before, mut after) = (page(), page());
    first(&mut before);
    change(&mut after);
    let [old, new] = [&before, &after].map(|list| Picture::new(list, AREA));
    let [others, items] = [&before, &after].map(|list| 0..list.runs.len());
    let changes = new.changes(&items, (&old, &others));
    let [was, group] = [(&old, &others), (&new, &items)].map(|(of, items)| of.last_backdrop(items));
    let below = group
        .zip(was)
        .and_then(|(group, was)| new.changes_below((group, &items), (&old, was, &others)));
    let mut kept = [0; 2];
    for at in 0..(AREA.right / TILE) * (AREA.bottom / TILE) {
        let [left, top] = [at % (AREA.right / TILE), at / (AREA.right / TILE)].map(|at| at * TILE);
        let part = Area {
            left,
            top,
            right: left + TILE,
            bottom: top + TILE,
        };
        let own = drawn(&new, items.len(), part);
        let changed = new.changed_part(&old, &changes, part);
        kept[0] += usize::from(changed.is_none());
        // Beside what changed it is as before, and that alone is as in all of the tile.
        let mut parts = drawn(&old, others.len(), part);
        if let Some(changed) = changed {
            assert_eq!(changed.meet(part), changed);
            parts.put(&drawn(&new, items.len(), changed));
        }
        assert!(own.pixels == parts.pixels, "{part:?}");
        let is_same = |of| !new.is_changed(&old, of, part);
        let of = match (group, was) {
            (Some(_), Some(was)) if below.as_ref().is_some_and(is_same) => {
                kept[1] += 1;
                old.below(was, &others, part, [255; 4])
            }
            (Some(group), _) => new.below(group, &items, part, [255; 4]),
            _ => continue,
        };
        let group = group.expect("just seen");
        assert!(new.over(group, &items, of).pixels == own.pixels, "{part:?}");
    }
    kept
}

#[test]
fn a_tile_that_nothing_changed_in_is_kept() {
    let all = 80;
    assert_eq!(kept(|_| ()), [all; 2]);
    let moved = |by| {
        move |list: &mut List| list.transforms[DIALOG as usize].matrix = Matrix::shift(by, 50.0)
    };
    let [tiles, below] = kept(moved(64.0));
    assert!((60..80).contains(&tiles) && below == all, "{tiles} {below}");
    // What is below the ground shows further.
    let [tiles, below] = kept(|list| painted(list, Paint::Color([1, 2, 3, 255])));
    assert!(
        (50..80).contains(&tiles) && tiles == below,
        "{tiles} {below}"
    );
    // Another thing before those that are as before, with nodes of its own.
    let [tiles, below] = kept(|list| {
        list.transforms.insert(0, list.transforms[0].clone());
        list.clips
            .iter_mut()
            .for_each(|of| of.transform = of.transform.map(|at| at + 1));
        for group in &mut list.groups {
            let backdrop = group.backdrop.as_mut().map(|of| &mut of.filters);
            for of in group.filters.as_deref_mut().into_iter().chain(backdrop) {
                of.transform = of.transform.map(|at| at + 1);
            }
        }
        list.runs
            .iter_mut()
            .for_each(|of| of.place.transform = of.place.transform.map(|at| at + 1));
        list.runs.insert(
            0,
            item([Some(0), None, None], [100.0, 30.0, 9.0, 9.0], [9; 4]),
        );
    });
    assert!(
        (50..80).contains(&tiles) && tiles == below,
        "{tiles} {below}"
    );
    let [tiles, below] = kept(|list| drop(list.runs.remove(12)));
    assert!(
        (50..80).contains(&tiles) && tiles == below,
        "{tiles} {below}"
    );
    // The four that are cut.
    let [tiles, below] = kept(|list| list.clips[0].shape = rect([0.0, 0.0, 100.0, 9.0]));
    assert!(
        (40..70).contains(&tiles) && tiles == below,
        "{tiles} {below}"
    );
    let [tiles, _] = kept(|list| list.groups[0].opacity = 0.2);
    assert!((50..80).contains(&tiles), "{tiles}");
    // The ground is another, and so is all that it blurs or nothing of that.
    assert_eq!(kept(|list| list.groups[1].opacity = 0.2), [0, all]);
    let blur = |list: &mut List| {
        let backdrop = list.groups[1].backdrop.as_mut().expect("it has one");
        backdrop.filters.steps = vec![Filter::Blur(3.0)];
    };
    assert_eq!(kept(blur), [0; 2]);
    assert_eq!(kept(|list| drop(list.runs.remove(13))), [0; 2]);
}

/// What a mask leaves is another in its group alone, wherever the mask is.
#[test]
fn a_mask_changes_what_is_masked() {
    let masked = |by: f32| {
        move |list: &mut List| {
            let group = |parent, mode| Group {
                parent,
                opacity: 1.0,
                begins_below: false,
                mode,
                clip: None,
                is_light: false,
                filters: None,
                backdrop: None,
            };
            list.groups.truncate(0);
            list.groups
                .extend([group(None, Mode::SrcOver), group(Some(0), Mode::DstIn)]);
            list.runs.truncate(12);
            list.runs.push(item(
                [None, None, Some(0)],
                [40.0, 30.0, 50.0, 20.0],
                [9, 90, 200, 255],
            ));
            list.runs.push(item(
                [None, None, Some(1)],
                [40.0, 30.0, by, 20.0],
                [0, 0, 0, 255],
            ));
        }
    };
    let [tiles, _] = kept_from(masked(20.0), masked(26.0));
    // Those that the group is in, of two pixels more on each side.
    assert_eq!(tiles, 80 - 4 * 2);
}

/// What a pattern repeats is no item, and those that are painted with it change with it.
#[test]
fn a_pattern_changes_with_what_it_repeats() {
    let painted = |color: u8| {
        move |list: &mut List| {
            let own = item([Some(0), None, None], [0.0, 0.0, 2.0, 3.0], [color; 4]);
            list.swatches.push(Swatch {
                transforms: vec![Transform {
                    parent: None,
                    matrix: Matrix::IDENTITY,
                }],
                clips: Vec::new(),
                groups: Vec::new(),
                runs: vec![own].into(),
            });
            self::painted(
                list,
                Paint::Pattern(Box::new(Pattern {
                    swatch: 0,
                    size: [4.0, 5.0],
                    matrix: Matrix::IDENTITY,
                    alpha: 0.5,
                })),
            );
        }
    };
    assert_eq!(kept_from(painted(200), painted(200)), [80; 2]);
    let [tiles, below] = kept_from(painted(200), painted(100));
    assert!(
        (50..80).contains(&tiles) && tiles == below,
        "{tiles} {below}"
    );
}

/// A clip of the page within one that the painter made, which stands behind those of the page.
#[test]
fn a_clip_may_stand_before_its_parent() {
    let nested = |list: &mut List| {
        list.clips[0].parent = Some(1);
        list.clips.push(Clip {
            parent: None,
            transform: None,
            shape: rect([0.0, 0.0, 90.0, 160.0]),
        });
    };
    assert_eq!(kept_from(nested, nested), [80; 2]);
    let changes = [
        // It is cut by the outer one now, by another one, and by none.
        kept(nested),
        kept_from(nested, |list| {
            nested(list);
            list.clips[1].shape = rect([0.0, 0.0, 60.0, 160.0]);
        }),
        kept_from(nested, |_| ()),
    ];
    for [tiles, below] in changes {
        assert!(
            (40..79).contains(&tiles) && tiles == below,
            "{tiles} {below}"
        );
    }
}
