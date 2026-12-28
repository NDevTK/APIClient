//! What of a page is drawn as selected, from its selection and its boxes: css-pseudo-4 §3 Highlight Pseudo-elements; and its caret.

use renderer_base::hash::Seeded;
use renderer_dom::focus;
use renderer_dom::{Kind, Node, Tree, shadow};
use renderer_heap::{Mem, Ref};
use renderer_js::interpret::Interpreter;
use renderer_js::store::Store;
use renderer_layout::caret_flow::{Place, Walk, Within};
use renderer_layout::lines::{Faces, There};
use renderer_layout::place::Laid;
use renderer_layout::style::word;
use renderer_paint::{Caret, Chosen, Highlight, Selected, color};
use renderer_web::boxes::View;
use renderer_web::editing::frame_selection;
use renderer_web::editing::steps;
use renderer_web::editing::text_finder::Part;
use renderer_web::select::Answers;
use renderer_web::sheets::Styled;
use std::cmp::Ordering;
use std::collections::HashMap;

/// The colours of an element's texts by the rules about it and those about what is around it, or none where none is.
fn highlight(
    (store, mem, styled, answers): (&Store, &Mem, &Styled, &Answers<'_>),
    of: Ref<Node>,
    known: &mut HashMap<Ref<Node>, Option<Highlight>, Seeded>,
) -> Option<Highlight> {
    let above = |r: &Ref<Node>| shadow::flat_parent(store, mem, *r);
    let around = std::iter::successors(Some(of), above);
    let is_new = |r: &Ref<Node>| mem.get(*r).is_a(Kind::Element) && !known.contains_key(r);
    let new: Vec<Ref<Node>> = around.take_while(is_new).collect();
    let mut found = above(new.last().unwrap_or(&of)).and_then(|above| *known.get(&above)?);
    for r in new.into_iter().rev() {
        if let Some((style, [has_ink, has_ground])) = styled.selection(answers, r) {
            let around = found.unwrap_or(Highlight {
                ground: None,
                ink: None,
                is_low: false,
                line: 0,
            });
            let ground = color(&style, "background-color");
            found = Some(Highlight {
                ink: if has_ink {
                    color(&style, "color")
                } else {
                    around.ink
                },
                ground: if has_ground { ground } else { around.ground },
                is_low: false,
                line: 0,
            });
        }
        known.insert(r, found);
    }
    *known.get(&of)?
}

/// From where to where the selection of the page goes, if anything of it is drawn. Of a field that has not the focus it is not.
pub fn ends(interpreter: &Interpreter<'_>, mem: &Mem, document: Ref<Node>) -> Option<[Place; 2]> {
    let state = frame_selection::found(interpreter, mem)?;
    let [anchor, focus] = frame_selection::places(interpreter, mem, state)?;
    let is_hidden = match anchor {
        Place::Field(field, _) => focus::focused(mem, document) != Some(field),
        Place::Tree(_) => false,
    };
    match frame_selection::order(mem, anchor, focus) {
        _ if is_hidden => None,
        Ordering::Equal => None,
        Ordering::Less => Some([anchor, focus]),
        Ordering::Greater => Some([focus, anchor]),
    }
}

/// The caret at a place, by the boxes and the faces, if one is drawn there.
pub fn caret(view: &View<'_>, place: Place, faces: &mut dyn Faces) -> Result<Option<Caret>, There> {
    let laid = view.laid();
    let mut walk = steps::walk(laid, laid.document(), Some(place));
    let Some(shape) = walk.shape(place, faces)? else {
        return Ok(None);
    };
    let style = view.style(shape.of);
    let place = match shape.within {
        Within::Lines(lined) => renderer_paint::Place::lines(lined.inline, lined.lines),
        Within::Box(r) => Some(renderer_paint::Place::Box(r)),
    };
    let own = color(&style, "caret-color");
    let is_auto = word(&style, "caret-color") == "auto";
    let ink = if is_auto { color(&style, "color") } else { own };
    Ok(place.zip(ink).map(|(place, color)| Caret {
        place,
        area: shape.area,
        color,
        blinks: word(&style, "caret-animation") != "manual",
    }))
}

/// What the person looks for, or composes, in the order of the document. `of`: how a part looks, and the one that they are at.
pub fn adds(laid: Laid<'_>, parts: &[Part], of: [Highlight; 2], to: &mut Selected) {
    for part in parts {
        let is_there = shadow::includes(laid.mem, laid.document(), part.of);
        let Some((inline, units)) = laid.units_of(part.of, part.units).filter(|_| is_there) else {
            continue;
        };
        let highlight = of[usize::from(part.is_active)];
        let chosen = Chosen {
            units,
            goes_on: false,
            highlight,
        };
        to.found(inline, chosen);
    }
}

/// What lies between two places, the first in the tree's order.
pub fn selected(
    laid: Laid<'_>,
    root: Ref<Node>,
    (styled, answers): (&Styled, &Answers<'_>),
    ends: [Place; 2],
) -> Selected {
    let page = (laid.store, laid.mem, styled, answers);
    let mut known = HashMap::default();
    let mut selected = Selected::default();
    for part in Walk::new(laid, root).between(ends) {
        let highlight = highlight(page, part.of, &mut known).unwrap_or(Highlight::DEFAULT);
        match part.lines {
            Some((inline, units)) => selected.text(
                inline,
                Chosen {
                    units,
                    goes_on: part.goes_on,
                    highlight,
                },
            ),
            None => selected.element(part.of, highlight),
        }
    }
    selected
}
