//! HTML §7.5.6 "Loading media documents" of a picture, as Chrome 159 makes one, which is Blink's ImageDocument: the picture in the middle of
//! the window, no larger than that until a click shows all of it, and in a frame as it is. The bytes are those that the navigation
//! brought, and nobody is asked for them again.

use crate::body::{self, Response};
use crate::element;
use crate::event;
use crate::frames;
use crate::image;
use crate::platform;
use crate::request::{Reply, Request};
use crate::view;
use crate::window;
use renderer_content::store::Name;
use renderer_dom::node::{self, Node};
use renderer_dom::{Changes, QName, Tree};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, Next, OWN, Step};
use renderer_js::need;
use renderer_js::object::Row;
use renderer_js::property;
use renderer_js::store::Store;
use renderer_js::text;

/// Under which such a document keeps a `Row`: the reply that brought it, whether its picture is to be no larger than the window, and
/// whether it was made smaller.
const KEPT: &str = "picture";
const REPLY: u32 = 0;
const FITS: u32 = 1;
const IS_SMALL: u32 = 2;

fn kept(store: &Store, mem: &Mem, document: Ref<Node>) -> Option<Ref<Row>> {
    let key = platform::own_name(store, KEPT);
    property::kept(store, mem, document, key).map(Row::at)
}

fn is(mem: &Mem, row: Ref<Row>, at: u32) -> bool {
    mem.get(row).cells.get(mem, at) == Some(Value::TRUE)
}

/// What the parser of the document that runs reads, which this reply brought. The template is the tree that Blink hides from scripts.
pub fn begins(interpreter: &mut Interpreter<'_>, mem: &mut Mem, reply: Value) -> String {
    let document = window::document(interpreter, mem);
    let address = text::whole(interpreter.store, mem, node::address(mem, document)).to_string();
    let row = List::default().extend(mem, [reply, Value::TRUE, Value::FALSE]);
    let row = Row::value(Row::of(mem, row));
    let key = platform::own_name(interpreter.store, KEPT);
    platform::keep(interpreter, mem, document, key, row);
    let address = address.replace('&', "&amp;").replace('"', "&quot;");
    let is_top = frames::is_top(interpreter, mem);
    let (ground, middle) = match is_top {
        true => (
            " background-color: rgb(14, 14, 14);",
            "<template shadowrootmode=\"closed\"><div style=\"display: flex; flex-direction: column; align-items: flex-start; \
             min-width: min-content; height: 100%; width: 100%\"><slot></slot></div></template>",
        ),
        false => ("", ""),
    };
    format!(
        "<html style=\"height: 100%;\"><head><meta name=\"viewport\" content=\"width=device-width, minimum-scale=0.1\"></head>\
         <body style=\"margin: 0px; height: 100%;{ground}\">{middle}<img style=\"{}\" src=\"{address}\"></body></html>",
        look(is_top, "")
    )
}

/// ImageDocument::UpdateImageStyle, with one of its cursors or none.
fn look(is_top: bool, cursor: &str) -> String {
    let (cursor, ground) = match is_top {
        true => (
            format!("margin: auto;{cursor}"),
            "background-color: hsl(0, 0%, 90%);transition: background-color 300ms;",
        ),
        false => (String::new(), ""),
    };
    format!("display: block;-webkit-user-select: none;{cursor}{ground}")
}

/// The reply that brought the document, where this is the request for its picture.
pub fn reply(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Request>) -> Option<Reply> {
    let store = interpreter.store;
    let document = window::document(interpreter, mem);
    let row = kept(store, mem, document)?;
    let whole = |mem: &Mem, v| text::whole(store, mem, v);
    if whole(mem, mem.get(r).address) != whole(mem, node::address(mem, document)) {
        return None;
    }
    let of = mem.get(row).cells.get(mem, REPLY).expect("inside the row");
    let of: Ref<Response> = body::of(of);
    let bytes = body::bytes_of(store, mem, of);
    Some(Reply {
        body: body::bytes(store, mem, bytes),
        ..Reply::default()
    })
}

/// How large the picture of the image is, how much of that the window shows, and the image, where it is that of such a document.
struct Shown {
    row: Ref<Row>,
    size: [f64; 2],
    scale: f64,
}

fn shown(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>) -> Option<Shown> {
    let document = window::document(interpreter, mem);
    let row = kept(interpreter.store, mem, document)?;
    if mem.get(r).name() != QName::html(Name::IMG) {
        return None;
    }
    let size = image::natural_size(interpreter, mem, r)?;
    let view = window::sizes(interpreter, mem).view.map(f64::from);
    let by = |axis: usize| view[axis] / size[axis];
    Some(Shown {
        row,
        size,
        scale: by(0).min(by(1)),
    })
}

/// The image has its picture, or none: ImageDocument::UpdateTitle, and its size where that is known from now on.
pub fn is_answered(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>) {
    let Some(of) = shown(interpreter, mem, r) else {
        return;
    };
    let store: &Store = interpreter.store;
    let document = window::document(interpreter, mem);
    let head = crate::document::head(mem, document);
    if let Some(head) = head.some() {
        let address = text::whole(store, mem, node::address(mem, document)).to_string();
        let title = format!("{} ({}×{})", name(&address), of.size[0], of.size[1]);
        let title = text::of_str(mem, &title);
        let title = node::text(mem, document, title);
        let name = QName::html(Name::TITLE);
        let new = node::element(store, mem, document, name, Ref::NONE, 0);
        node::append(mem, new, title);
        node::append(mem, head, new);
        Changes::note_tree(mem, head);
    }
    fits(interpreter, mem, r, &of);
}

/// What the address calls the picture: the last part of its path, or its host.
fn name(address: &str) -> String {
    let behind = address.split_once("://").map_or(address, |(_, of)| of);
    let end = behind.find(['?', '#']).unwrap_or(behind.len());
    let mut parts = behind[..end].split('/');
    let host = parts.next().unwrap_or_default();
    let last = parts.next_back().filter(|last| !last.is_empty());
    let bytes = url::percent::decode(last.unwrap_or(host).as_bytes(), false);
    String::from_utf8_lossy(&bytes).into_owned()
}

/// ImageDocument::WindowSizeChanged.
fn fits(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>, of: &Shown) {
    if !frames::is_top(interpreter, mem) {
        return;
    }
    let (wants, was_small) = (is(mem, of.row, FITS), is(mem, of.row, IS_SMALL));
    let is_large = of.scale < 1.0;
    let cursor = match (is_large, wants) {
        (false, _) => "",
        (true, true) => "cursor: zoom-in;",
        (true, false) => "cursor: zoom-out;",
    };
    let style = text::of_str(mem, &look(true, cursor));
    element::change_of(interpreter, mem, r, QName::plain(Name::STYLE), Some(style));
    if !wants && !was_small || wants && !was_small && !is_large {
        return;
    }
    let by = if is_large && wants { of.scale } else { 1.0 };
    for (name, side) in [("width", of.size[0]), ("height", of.size[1])] {
        let name = QName::plain(interpreter.store.name(name));
        let side = text::of_str(mem, &format!("{}", (side * by).floor()));
        element::change_of(interpreter, mem, r, name, Some(side));
    }
    let is_small = Value::boolean(is_large && wants);
    let row = mem.get(of.row).cells;
    row.set(mem, IS_SMALL, is_small);
}

/// The window has another size.
pub fn is_resized(interpreter: &mut Interpreter<'_>, mem: &mut Mem) {
    let document = window::document(interpreter, mem);
    if kept(interpreter.store, mem, document).is_none() {
        return;
    }
    let body = crate::document::body(mem, document).some();
    let is_image = |r: &Ref<Node>| mem.get(*r).name() == QName::html(Name::IMG);
    let elements = body.into_iter().flat_map(|body| node::children(mem, body));
    let mut images = elements.filter(|r| mem.get(*r).is_a(renderer_dom::Kind::Element));
    let image = images.find(is_image);
    drop(images);
    if let Some(r) = image
        && let Some(of) = shown(interpreter, mem, r)
    {
        fits(interpreter, mem, r, &of);
    }
}

/// Whether a click on the element does something to the picture of such a document.
pub fn is_zoomed(interpreter: &Interpreter<'_>, mem: &Mem, r: Ref<Node>) -> bool {
    mem.get(r).name() == QName::html(Name::IMG)
        && frames::is_top(interpreter, mem)
        && kept(interpreter.store, mem, mem.get(r).owner()).is_some()
}

/// ImageDocument::ImageClicked: the click in `B` on the image in `A` shows all of the picture, with the place that was clicked in the
/// middle of the window, or as much as fits there again.
pub fn click(s: &mut Step<'_, '_>) -> Next {
    const X: usize = OWN;
    const Y: usize = OWN + 1;
    let r = s.object(A);
    let Some(of) = shown(s.interpreter, s.mem, r) else {
        return Next::Return(Value::UNDEFINED);
    };
    if s.stage() == 0 {
        if of.scale >= 1.0 {
            return Next::Return(Value::UNDEFINED);
        }
        let corner = need!(view::rect_of(s, r)).unwrap_or_default();
        let event = s.object(B);
        for (axis, name) in ["clientX", "clientY"].into_iter().enumerate() {
            let at = event::member(s.mem, event, Home::MouseEvent, name);
            let at = at.as_number().unwrap_or(0.0) - corner[axis];
            let half = f64::from(window::sizes(s.interpreter, s.mem).view[axis]) / 2.0;
            s.set_number([X, Y][axis], at / of.scale - half);
        }
        let wants = !is(s.mem, of.row, FITS);
        let row = s.mem.get(of.row).cells;
        row.set(s.mem, FITS, Value::boolean(wants));
        fits(s.interpreter, s.mem, r, &of);
        if wants {
            return Next::Return(Value::UNDEFINED);
        }
        s.enter(1);
    }
    let to = [s.number(X), s.number(Y)];
    need!(view::go_to(s, to, "instant"));
    Next::Return(Value::UNDEFINED)
}
