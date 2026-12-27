//! CSS 2 Appendix E on inline boxes: those that are painted by themselves, since they are positioned or make a stacking context. The lines
//! of a block container are divided among them: each has the pieces that are in it and in no such box within it.

use crate::fragment::Line;
use crate::place::Laid;
use crate::stacking::is_apart;
use crate::tree::{Inline, Item, ShownId};

/// One of these boxes, or all that is in none.
#[derive(Default, Debug)]
pub struct Part {
    /// The item that it begins with.
    pub item: u32,
    /// Those directly in it, by their numbers, in the order of the document.
    pub within: Vec<u32>,
    /// Its pieces, each by its line and its place there.
    pub pieces: Vec<[u32; 2]>,
}

/// The parts of the lines of one box. The first is what is in none of the others.
#[derive(Debug)]
pub struct Apart {
    pub all: Vec<Part>,
    /// As in `Lines`.
    pub decorations: Vec<Option<u32>>,
}

/// What of a text is apart, or none where nothing is. `kids`: what its items show.
pub fn divided(
    laid: Laid<'_>,
    inline: &Inline,
    kids: &[Option<ShownId>],
    lines: &[Line],
) -> Option<Vec<Part>> {
    let is_one = |(item, kid): (&Item, &Option<ShownId>)| match (item, kid) {
        (Item::Open(own, _), Some(kid)) => {
            let style = laid.boxes.shown(*kid).style.as_deref();
            style.is_some_and(|style| is_apart(laid.store, style, own.position))
        }
        _ => false,
    };
    let first = inline.items.iter().zip(kids).position(is_one)?;
    let mut all = vec![Part::default()];
    // Of each item the part, and of the inline boxes that are open those around them.
    let (mut of, mut open, mut now) = (vec![0; first], Vec::new(), 0);
    for (item, kid) in inline.items.iter().zip(kids).skip(first) {
        if matches!(item, Item::Open(..)) {
            open.push(now);
            if is_one((item, kid)) {
                let new = all.len() as u32;
                all[now as usize].within.push(new);
                all.push(Part {
                    item: of.len() as u32,
                    ..Part::default()
                });
                now = new;
            }
        }
        of.push(now);
        if matches!(item, Item::Close) {
            // One that began ahead of the first of these is in none.
            now = open.pop().unwrap_or(0);
        }
    }
    for (row, line) in lines.iter().enumerate() {
        for (place, piece) in line.pieces.iter().enumerate() {
            let part = of[piece.item as usize] as usize;
            all[part].pieces.push([row as u32, place as u32]);
        }
    }
    Some(all)
}
