//! css-backgrounds-4 §2.1 `background-clip: text`: backgrounds that are seen through the texts of their boxes. The background is painted long
//! before them, so its place in the list waits for what each text says of itself as it is painted, as BoxPainterBase::PaintFillLayer has it
//! with a group that leaves what a second one in it covers.
//!
//! As in Chrome 159 nothing that cuts, blurs or fades a text in the box does so here, and nothing out of the flow is there.
//!
//! Residual. Not covered: a text that is turned beside the box, which Chrome 159 has at a place of no use, and what is out of the flow of a box
//! with blocks in it, which it has. The next diff builds: the second. Absence shows as: a word of such a page that is not seen.

use crate::paint::In;
use raster::list::{Item, Paint, Place, Run, Shape};
use raster::mode::Mode;
use raster::path::Rect;
use raster::shared::Shared;
use renderer_layout::tree::ShownId;
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Default)]
pub struct Through {
    grounds: Vec<Ground>,
    /// Those of a box, one for each layer and each of its parts.
    of: HashMap<ShownId, Vec<usize>>,
}

struct Ground {
    /// The group that leaves what is in it, and the clip of the box.
    place: In,
    /// How many runs of the list come before those.
    before: usize,
    /// All that the group has is in it.
    area: Rect,
    texts: Vec<Item>,
}

impl Through {
    /// An inline box has another part, in the next line, and the texts that come are in that.
    pub fn goes_on(&mut self, of: ShownId) {
        self.of.remove(&of);
    }

    pub fn begins(&mut self, of: ShownId, place: In, area: Rect, before: usize) {
        self.of.entry(of).or_default().push(self.grounds.len());
        self.grounds.push(Ground {
            place,
            before,
            area,
            texts: Vec::new(),
        });
    }

    /// Takes what is drawn of a text in these boxes. Whether any of them has it.
    pub fn takes(
        &mut self,
        boxes: &[ShownId],
        transform: Option<u32>,
        shapes: &[(Shape, Paint)],
    ) -> bool {
        let mut is_there = false;
        let bounds = shapes.iter().filter_map(|(shape, _)| shape.bounds());
        let Some(bounds) = bounds.reduce(Rect::with) else {
            return false;
        };
        for of in boxes.iter().filter_map(|of| self.of.get(of)).flatten() {
            let Ground {
                place, area, texts, ..
            } = &mut self.grounds[*of];
            let (space, _) = *place;
            if space.transform != transform || area.meet(bounds).is_empty() {
                continue;
            }
            is_there = true;
            texts.extend(shapes.iter().map(|(shape, paint)| Item {
                shape: shape.clone(),
                paint: paint.clone(),
                mode: Mode::SrcOver,
            }));
        }
        is_there
    }

    /// Puts all of them into the list. `befores`: other places in it, each by how many runs come before it.
    pub fn fill<'a>(
        mut self,
        runs: &mut Shared<Run>,
        befores: impl Iterator<Item = &'a mut usize>,
    ) {
        self.grounds.retain(|of| !of.texts.is_empty());
        if self.grounds.is_empty() {
            return;
        }
        for before in befores {
            let count = self.grounds.partition_point(|of| of.before <= *before);
            *before += count;
        }
        let mut own = std::mem::take(runs).into_iter();
        let mut done = 0;
        for of in self.grounds {
            runs.extend(own.by_ref().take(of.before - done));
            done = of.before;
            let (space, clip) = of.place;
            runs.push(Run {
                place: Place {
                    transform: space.transform,
                    clip,
                    group: space.group,
                },
                part: Arc::new(of.texts.into_iter().collect()),
            });
        }
        runs.extend(own);
    }
}
