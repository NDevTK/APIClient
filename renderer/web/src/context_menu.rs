//! What the menu of the browser is for: Blink's ContextMenuController. The page hears `contextmenu` first, and where it keeps nothing back who
//! runs it hears what the place is good for. That one shows a menu with words of its own, and what the person chose there comes back.
//!
//! Residual. Not covered: a video and a sound, a link or an image that is kept as a file, and on Windows the menu key and the button, which
//! ask as they are let go. The next diffs build: downloads by the menu; and which system it is. Absence shows as: a menu over a video that is the one of the page.

use crate::activation;
use crate::address::{self, Resolved};
use crate::canvas::picture;
use crate::editing::clipboard;
use crate::editing::frame_selection;
use crate::editing::selection_controller;
use crate::editing::steps::{self, Place};
use crate::member::web;
use crate::request::{Aim, Disposition};
use crate::state::States;
use crate::target::OUTSIDE;
use crate::visit::{Act, Copied, Happened, Keys, Pointer, happened};
use crate::{frames, history, image, keys, pace, page_focus, pointer, tasks, typing, view, window};
use raster::image::Pixels;
use renderer_dom::attributes;
use renderer_dom::focus as kept;
use renderer_dom::node::{self, Node};
use renderer_dom::shadow;
use renderer_dom::{Kind, QName, Tree};
use renderer_heap::{Mem, Ref, Value};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, C, D, Early, Next, OWN, Step};
use renderer_js::need;
use renderer_js::object::ObjectValue;
use renderer_js::text;

/// What is there that the menu may be for.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Asked {
    /// Where it was asked for, in the window of the document, and whether by a key.
    pub at: [f64; 2],
    pub is_by_key: bool,
    /// Where the link leads, and what the image is.
    pub link: Option<String>,
    pub image: Option<String>,
    /// It is on a text that is selected and that may be copied.
    pub has_text: bool,
    /// It is a field that the person writes in, with whether there is anything in it.
    pub field: Option<bool>,
}

/// What the person chose in the menu that is for the page to do.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Choice {
    Copies,
    Cuts,
    SelectsAll,
    OpensLink,
    OpensImage,
    OpensLinkApart,
    CopiesImage,
}

const CHOICES: [Choice; 7] = [
    Choice::Copies,
    Choice::Cuts,
    Choice::SelectsAll,
    Choice::OpensLink,
    Choice::OpensImage,
    Choice::OpensLinkApart,
    Choice::CopiesImage,
];

/// The link that an element is in.
pub fn link(s: &Step<'_, '_>, at: Ref<Node>) -> Option<Value> {
    let store = s.interpreter.store;
    let mut around = std::iter::successors(Some(at), |r| shadow::flat_parent(store, s.mem, *r));
    around.find_map(|r| activation::link(store, s.mem, r))
}

/// The address of a link against the base of its document, if it is one.
pub fn resolved(s: &mut Step<'_, '_>, href: Value) -> Option<Value> {
    let document = window::document(s.interpreter, s.mem);
    match address::resolve(s.interpreter, s.mem, document, href) {
        Resolved::Is(to) => Some(to),
        Resolved::Bad => None,
    }
}

/// The address of the image that an element shows.
pub fn image_of(s: &mut Step<'_, '_>, at: Ref<Node>) -> Option<Value> {
    let states = States {
        store: s.interpreter.store,
        mem: s.mem,
    };
    let is_one = image::may_show(s.mem, at) && !states.is_one(at, &["video"]);
    if !is_one {
        return None;
    }
    let request = image::request_of(s.interpreter, s.mem, at)?;
    let of = s.mem.get(request);
    (of.answer != Value::HOLE).then_some(of.address)
}

/// The pixels of the image that an element shows, as large as it is by itself. None where it has none here.
fn pixels_of(s: &mut Step<'_, '_>, at: Ref<Node>) -> Early<Option<Pixels>> {
    let of = match image::content(s.interpreter, s.mem, at) {
        image::Content::Shows(size, file) if file != 0 && !size.contains(&0) => {
            picture::of_file(s.mem, size, file)
        }
        _ => return Ok(None),
    };
    Ok(Some(picture::ready(s, of)?.as_ref().clone()))
}

/// A text as it stands in markup.
pub fn quoted(of: &str) -> String {
    let of = of.replace('&', "&amp;").replace('"', "&quot;");
    of.replace('<', "&lt;").replace('>', "&gt;")
}

/// URLToImageMarkup, for hosts of markup that are to show the image from where it is.
pub fn markup_of(s: &Step<'_, '_>, at: Ref<Node>, address: Value) -> String {
    let store = s.interpreter.store;
    let quoted = |of: Value| quoted(&text::whole(store, s.mem, of).to_string());
    let alt = attributes::get(s.mem, at, QName::plain(store.name("alt"))).map(quoted);
    let alt = alt.filter(|alt| !alt.is_empty());
    let alt = alt.map_or_else(String::new, |alt| format!(" alt=\"{alt}\""));
    format!("<img src=\"{}\"{alt}/>", quoted(address))
}

/// The machine that a `contextmenu` leads to which the page did not cancel: `A` is what it was fired at, `B` and `C` the place in the window,
/// and `D` whether a key asked.
pub fn opens(s: &mut Step<'_, '_>) -> Next {
    let (at, point) = (s.object(A), [s.number(B), s.number(C)]);
    let is_by_key = s.at(D) == Value::TRUE;
    let done = Next::Return(Value::UNDEFINED);
    if !s.mem.get(at).is_a(Kind::Element) {
        return done;
    }
    let store = s.interpreter.store;
    let is_selected = is_by_key || need!(selection_controller::is_on_selected(s, at, point));
    let state = frame_selection::of_page(s.interpreter, s.mem);
    let is_range = frame_selection::is_range(s.interpreter, s.mem, state);
    let states = States { store, mem: s.mem };
    let is_open = typing::is_open(states, at);
    let field = is_open.then(|| !states.written_in(at).is_empty());
    let is_secret = states.is_input(at, &["password"]);
    let whole = |mem: &Mem, of: Value| text::whole(store, mem, of).to_string();
    let link = link(s, at).and_then(|href| resolved(s, href));
    let link = link.map(|to| whole(s.mem, to));
    let image = image_of(s, at).map(|to| whole(s.mem, to));
    let site = window::site(s.interpreter, s.mem);
    s.mem.edit(site).menu = at;
    let asked = Asked {
        at: point,
        is_by_key,
        link,
        image,
        has_text: is_selected && is_range && !is_secret,
        field,
    };
    happened(s.interpreter, s.mem, || Happened::Menu(asked));
    done
}

/// Where a key asks for the menu: at the beginning of what is selected or at the caret of a field, in the middle of what has the focus, or in
/// the corner of the window, in whole pixels; and what hears of it. Measured in Chrome 159.
fn place_of_key(s: &mut Step<'_, '_>) -> Early<([f64; 2], Ref<Node>)> {
    let document = window::document(s.interpreter, s.mem);
    let state = frame_selection::of_page(s.interpreter, s.mem);
    let focused = kept::focused(s.mem, document);
    let is_range = frame_selection::is_range(s.interpreter, s.mem, state);
    let places = frame_selection::places(s.interpreter, s.mem, state);
    let places = places.filter(|[at, _]| is_range || matches!(at, Place::Field(..)));
    let first = places.map(
        |[one, other]| match frame_selection::order(s.mem, one, other) {
            std::cmp::Ordering::Greater => other,
            _ => one,
        },
    );
    let of_text = match first {
        Some(first) => steps::corner(s, first)?,
        None => None,
    };
    let of_text = of_text.map(|at| at.map(f64::round));
    let of_box = match focused.filter(|_| of_text.is_none()) {
        Some(r) => view::rect_of(s, r)?,
        None => None,
    };
    let middle =
        of_box.map(|[left, top, wide, high]| [left + wide / 2.0, top + high / 2.0].map(f64::floor));
    let at = of_text.or(middle).unwrap_or([1.0; 2]);
    let on = match focused {
        Some(r) => r,
        None => view::on_top(s, at)?.map_or_else(|| keys::target(s), |top| top.element),
    };
    Ok((at, on))
}

/// The machine of the key of the menu, and of Shift with F10.
pub fn by_key(s: &mut Step<'_, '_>) -> Next {
    const AT: usize = OWN;
    const LEFT: usize = OWN + 1;
    const TOP: usize = OWN + 2;
    const GOT: usize = OWN + 3;
    if s.stage() == 0 {
        let (at, on) = need!(place_of_key(s));
        s.set(AT, Value::object(on));
        s.set_number(LEFT, at[0]);
        s.set_number(TOP, at[1]);
        let act = Pointer {
            number: 0,
            act: Act::Move,
            at,
            screen: at,
            moved: [0.0; 2],
            buttons: 0,
            keys: Keys::default(),
        };
        let event = pointer::event_of(s, "contextmenu", &act, Value::NULL);
        let given = [event, Value::object(on), Value::int(OUTSIDE)];
        return s.run(web(s.interpreter.store).dispatch, given, GOT, 1);
    }
    if s.at(GOT) == Value::FALSE {
        return Next::Return(Value::UNDEFINED);
    }
    let given = [s.at(AT), s.at(LEFT), s.at(TOP), Value::TRUE];
    s.run_last(web(s.interpreter.store).menu_opens, given)
}

/// The person chose this in the menu that was shown for the page last.
pub fn queue(interpreter: &mut Interpreter<'_>, mem: &mut Mem, choice: Choice) {
    let machine = web(interpreter.store).menu_does;
    let at = CHOICES.iter().position(|of| *of == choice);
    let given = [Value::int(at.expect("one of them") as i32)];
    if !matches!(
        choice,
        Choice::OpensLink | Choice::OpensLinkApart | Choice::OpensImage | Choice::CopiesImage
    ) {
        return page_focus::in_focused(interpreter, mem, |interpreter, mem| {
            tasks::queue_of_person(interpreter, mem, machine, given);
            pace::is_awaited(interpreter, mem);
        });
    }
    let of = mem.get(window::site(interpreter, mem)).menu.some();
    let realm = of.and_then(|of| node::realm_of(mem, mem.get(of).owner()));
    if let Some(realm) = realm {
        frames::within(interpreter, mem, realm, |interpreter, mem| {
            tasks::queue_of_person(interpreter, mem, machine, given);
            pace::is_awaited(interpreter, mem);
        });
    }
}

/// The task of that: `A` is which of `CHOICES`.
pub fn does(s: &mut Step<'_, '_>) -> Next {
    let store = s.interpreter.store;
    let choice = CHOICES[s.at(A).as_int().expect("`queue` gave one") as usize];
    match choice {
        Choice::Copies | Choice::Cuts => {
            let is_cut = Value::boolean(choice == Choice::Cuts);
            s.run_last(web(store).copies, [is_cut, Value::FALSE])
        }
        Choice::SelectsAll => {
            let at = keys::target(s);
            s.run_last(web(store).selects_all, [Value::object(at)])
        }
        Choice::CopiesImage => {
            let site = window::site(s.interpreter, s.mem);
            let at = s.mem.get(site).menu;
            let Some(to) = image_of(s, at) else {
                return Next::Return(Value::UNDEFINED);
            };
            let picture = need!(pixels_of(s, at));
            let clip = Copied {
                text: None,
                html: Some(markup_of(s, at, to)),
                picture,
                custom: Vec::new(),
            };
            clipboard::puts(s.interpreter, s.mem, clip);
            Next::Return(Value::UNDEFINED)
        }
        Choice::OpensLink | Choice::OpensLinkApart | Choice::OpensImage => {
            let site = window::site(s.interpreter, s.mem);
            let at = s.mem.get(site).menu;
            let to = match choice {
                Choice::OpensImage => image_of(s, at),
                _ => link(s, at).and_then(|href| resolved(s, href)),
            };
            let Some(to) = to else {
                return Next::Return(Value::UNDEFINED);
            };
            let aim = Aim {
                window: "_blank".to_owned(),
                is_alone: true,
                stands: match choice {
                    Choice::OpensLinkApart => Disposition::Window,
                    _ => Disposition::Behind,
                },
                is_of_link: true,
                ..Aim::default()
            };
            history::follow(s, to, aim, (Value::object(at), true))
        }
    }
}
