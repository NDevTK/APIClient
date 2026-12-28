//! Paint Timing §4.1 "mark paint timing": the frame that first shows something of the page, and the one that first shows a text or a picture.
//! A frame of a document that did not come so far looks for both among what has a style.
//!
//! Residual. Not covered: the texts of fields, a video without its first frame, and what lies outside of the window or has no size. The next diff builds: the marks from the picture that is painted. Absence shows as: a page of nothing but a field, that has no
//! `first-contentful-paint`.

use crate::boxes;
use crate::canvas;
use crate::image;
use crate::member::thread;
use crate::performance;
use crate::rendering;
use crate::select::Answers;
use crate::sheets;
use crate::window;
use renderer_css::numeric::Unit;
use renderer_css::pseudo::Element as Pseudo;
use renderer_css::style::Style;
use renderer_css::value::Item;
use renderer_dom::node::{self, Node};
use renderer_dom::shadow;
use renderer_dom::{Kind, QName, Tree};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{Next, OWN, Step};
use renderer_js::map::Map;
use renderer_js::object::{ObjectValue, Row};
use renderer_js::store::{Name, Store};
use renderer_js::text;
use renderer_layout::style::word;
use renderer_layout::tree::Pictured;

/// How far a document came: `rendering::Frames::painted`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Debug)]
#[repr(u16)]
pub enum Painted {
    Nothing = 0,
    Something,
    Content,
}

/// Whether the next frame may be the one that shows more than was seen. Without a face nothing is painted.
pub fn waits(interpreter: &mut Interpreter<'_>, mem: &Mem) -> bool {
    let of = mem.get(rendering::of(interpreter, mem));
    of.painted < Painted::Content as u16 && thread(interpreter).faces.is_some()
}

/// How many nodes are looked at in one step.
const PIECE: usize = 64;

/// The machine of a frame that looks for them.
pub fn marks(s: &mut Step<'_, '_>) -> Next {
    /// The nodes that are still to be looked at, the last one first, and whether something was seen.
    const WAITS: usize = OWN;
    const SEEN: usize = OWN + 1;
    if s.stage() == 0 {
        if let Err(next) = boxes::styles_ready(s) {
            return next;
        }
        let document = window::document(s.interpreter, s.mem);
        let first = crate::node::document_element(s.mem, document).some();
        let waits = List::default().extend(s.mem, first.map(Value::object));
        let waits = Row::value(Row::of(s.mem, waits));
        s.set(WAITS, waits);
        s.set(SEEN, Value::FALSE);
        return s.to(1);
    }
    let styled = sheets::styled(s.interpreter, s.mem);
    let row = s.row(WAITS);
    let mut waits: Vec<Value> = s.mem.get(row).cells.iter(s.mem).collect();
    let mut is_content = false;
    for _ in 0..PIECE {
        let Some(r) = waits.pop().map(node::of_value).filter(|_| !is_content) else {
            break;
        };
        s.work.charge(1);
        let store = s.interpreter.store;
        let answers = Answers::new(store, s.mem);
        let style = styled.whole_style(&answers, r, None);
        let is_clear = style
            .named("opacity")
            .number()
            .is_some_and(|of| of.0 == 0.0);
        if word(&style, "display") == "none" || is_clear {
            continue;
        }
        let is_seen = word(&style, "visibility") == "visible";
        let has_text = |r: Ref<Node>| {
            let data = s.mem.get(r).data();
            let all = text::whole(store, s.mem, data);
            !all.to_string().trim().is_empty()
        };
        let children: Vec<Ref<Node>> = shadow::flat_children(store, s.mem, r).collect();
        let is_text = |r: &Ref<Node>| s.mem.get(*r).is_a(Kind::Text) && has_text(*r);
        is_content = is_seen && children.iter().any(is_text);
        let elements = children.iter().rev();
        let elements = elements.filter(|r| s.mem.get(**r).is_a(Kind::Element));
        waits.extend(elements.map(|r| Value::object(*r)));
        if is_seen && !is_content {
            let pseudo = |of| styled.whole_style(&answers, r, Some(of));
            let kids = [Pseudo::Before, Pseudo::After].map(pseudo);
            let images = boxes::images(s.interpreter, s.mem);
            let of = (store, &*s.mem);
            is_content = names_picture(of, images, &style)
                || kids.iter().any(|kid| is_shown(of, images, kid))
                || is_picture(s.interpreter, s.mem, r);
        }
        if is_seen && has_ground(&style) {
            s.set(SEEN, Value::TRUE);
        }
    }
    if !is_content && !waits.is_empty() {
        let waits = List::default().extend(s.mem, waits);
        s.mem.edit(row).cells = waits;
        return Next::More;
    }
    let now = match is_content {
        true => Painted::Content,
        false if s.at(SEEN) == Value::TRUE => Painted::Something,
        false => Painted::Nothing,
    };
    let of = rendering::of(s.interpreter, s.mem);
    let was = s.mem.get(of).painted;
    if now as u16 > was {
        s.mem.edit(of).painted = now as u16;
        for (step, name) in [
            (Painted::Something, "first-paint"),
            (Painted::Content, "first-contentful-paint"),
        ] {
            if was < step as u16 && now >= step {
                performance::paints(s.interpreter, s.mem, name);
            }
        }
    }
    Next::Return(Value::UNDEFINED)
}

/// Whether the box of an element of the style has a ground of its own.
fn has_ground(style: &Style) -> bool {
    let color = match style.named("background-color").items() {
        [Item::Color(color)] => color[3] != 0,
        _ => false,
    };
    color || word(style, "background-image") != "none"
}

/// Whether the ground or the border of a style has a picture that is there.
fn names_picture((store, mem): (&Store, &Mem), images: Ref<Map>, style: &Style) -> bool {
    let has = |name: &str| {
        let value = style.named(name);
        value.items().iter().any(|item| match item {
            Item::Url(at) => {
                let address = value.values().texts[*at as usize].to_string();
                let found = boxes::image(store, mem, images, (&address, false));
                found.is_some_and(|found| found.shows != Pictured::Nothing)
            }
            _ => false,
        })
    };
    has("background-image") || has("border-image-source")
}

/// Whether what the style of a pseudo-element puts there is a text or has a picture.
fn is_shown(of: (&Store, &Mem), images: Ref<Map>, style: &Style) -> bool {
    let content = style.named("content");
    let has_text = |item: &Item| match item {
        Item::String(at) => !content.values().texts[*at as usize]
            .to_string()
            .trim()
            .is_empty(),
        _ => false,
    };
    let is_there = !matches!(word(style, "content"), "none" | "normal") && !style.hides();
    let is_clear = style.named("opacity").number() == Some((0.0, Unit::Number));
    let is_seen = is_there && !is_clear && word(style, "visibility") == "visible";
    is_seen && (content.items().iter().any(has_text) || names_picture(of, images, style))
}

/// Whether the element shows a picture that is there, or a drawing.
fn is_picture(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>) -> bool {
    let name = mem.get(r).name();
    if name == QName::html(Name::IMG) {
        image::natural_size(interpreter, mem, r).is_some()
    } else if name == QName::html(Name::CANVAS) {
        canvas::is_drawn(interpreter, mem, r)
    } else {
        name == QName::svg(Name::SVG) && node::children(mem, r).next().is_some()
    }
}
