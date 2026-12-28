//! What of a page is drawn as selected, from its selection and its boxes: css-pseudo-4 §3 Highlight Pseudo-elements.

use renderer_base::hash::Seeded;
use renderer_dom::focus;
use renderer_dom::{Kind, Node, Tree, shadow};
use renderer_heap::{Mem, Ref};
use renderer_js::interpret::Interpreter;
use renderer_js::store::Store;
use renderer_layout::caret_flow::{Place, Walk};
use renderer_layout::place::Laid;
use renderer_paint::{Chosen, Highlight, Selected, color};
use renderer_web::editing::frame_selection;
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

/// What the person looks for, in the order of the document.
pub fn adds_found(laid: Laid<'_>, parts: &[Part], to: &mut Selected) {
    for part in parts {
        let is_there = shadow::includes(laid.mem, laid.document(), part.of);
        let Some((inline, units)) = laid.units_of(part.of, part.units).filter(|_| is_there) else {
            continue;
        };
        let highlight = match part.is_active {
            true => Highlight::FOUND_NOW,
            false => Highlight::FOUND,
        };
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
