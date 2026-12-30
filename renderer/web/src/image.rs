//! HTML §4.8.3 The img element, and §4.8.4 Images: what one asks for and has the answer of. Its pixels are a decoder's outside of the
//! renderer, whose answer is the size.

use crate::address::{self, Resolved};
use crate::given::Given;
use crate::member::{Act, Built, FACTORY, ReadsImage, Thread, does, steps, thread, web};
use crate::picture_document;
use crate::rendering;
use crate::request::{self, How, ImageFile, Request, Use, request};
use crate::script::{self, attribute_of, trimmed};
use crate::security_policy;
use crate::source_set::{self, Selected};
use crate::window::{self, Window};
use crate::{element, exception, platform, tasks, view};
use renderer_css::hints;
use renderer_css::style::Style;
use renderer_css::value::Item;
use renderer_css::value_text::between_commas;
use renderer_dom::node::{self, Changes, Node};
use renderer_dom::{Kind, QName, Space, Tree, attributes};
use renderer_heap::{Mem, Ref, Value, record};
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, C, D, Machine, Next, Step};
use renderer_js::map::Map;
use renderer_js::need;
use renderer_js::object::{ObjectValue, Row, tag};
use renderer_js::property::{self, Key};
use renderer_js::store::{Name, Store};
use renderer_js::text;
use renderer_layout::tree::Natural;

record! {
    /// What an element that shows an image keeps of it.
    pub struct Loader = 124 {
        gap: u16,
        /// The number of its last update: the microtask of one before that does nothing.
        turn: u32,
        /// "Current request". Chrome 159 has it be the new one as soon as that is asked for.
        content: Ref<Request>,
        /// The request whose image is in its box, which is the one before until the answer of the next is there.
        shown: Ref<Request>,
        /// Since when that is there, by the clock of the path: a file that came before it was asked for is there from then on.
        since: f64,
        /// "Current pixel density", a number.
        density: Value,
        /// Whether an update waits for its microtask that has an address: the image is not "completely available" then.
        waits: Value,
    }
}

fn is_image(purpose: Use) -> bool {
    matches!(purpose, Use::Image | Use::LazyImage)
}

fn loader(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>) -> Option<Ref<Loader>> {
    let key = thread(interpreter).image;
    let kept = interpreter.own_name(mem, r, key)?;
    kept.value.as_handle::<{ tag::STATE }, _>()
}

fn keep(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>) -> Ref<Loader> {
    let (new, of) = mem.make::<Loader>(0);
    (of.density, of.waits) = (Value::int(1), Value::FALSE);
    let key = thread(interpreter).image;
    let new_value = Value::handle::<{ tag::STATE }, _>(new);
    platform::keep(interpreter, mem, r, key, new_value);
    new
}

/// Whether the element may show an image that an attribute names: an img, an `<input type=image>`, a video by its `poster`, or an `image` in a
/// drawing.
pub fn may_show(mem: &Mem, r: Ref<Node>) -> bool {
    let node = mem.get(r);
    let names = [Name::IMG, Name::INPUT, Name::VIDEO].map(QName::html);
    node.is_a(Kind::Element)
        && (names.contains(&node.name()) || node.name() == QName::svg(Name::IMAGE))
}

/// An attribute of the element changed: the "relevant mutations" of an image, and those of a source in a picture.
pub fn changed(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>, name: QName) {
    let store: &Store = interpreter.store;
    let names: &[&str] = match mem.get(r).name() {
        of if of == QName::html(Name::IMG) => &["src", "srcset", "sizes", "crossorigin"],
        of if of == QName::html(Name::INPUT) => &["src", "type"],
        of if of == QName::html(Name::VIDEO) => &["poster"],
        of if of == QName::html(Name::SOURCE) => &["srcset", "sizes", "media", "type"],
        of if of == QName::svg(Name::IMAGE) => &["href", "crossorigin"],
        _ => return,
    };
    let is_old = names.contains(&"href") && name.is_link(store);
    if name == QName::plain(store.name("loading")) && !is_lazy(interpreter, mem, r) {
        // One that waited to come near waits no more.
        let waits = loader(interpreter, mem, r).and_then(|kept| mem.get(kept).content.some());
        if let Some(waits) = waits.filter(|of| request::is_waited_for(mem, *of)) {
            request::ask(interpreter, mem, waits);
        }
        return;
    }
    if !is_old && !names.iter().any(|of| QName::plain(store.name(of)) == name) {
        return;
    }
    let parent = mem.get(r).parent();
    if may_show(mem, r) {
        update(interpreter, mem, r);
    } else if source_set::is_choice(mem, parent, r) {
        for image in source_set::images(mem, parent) {
            update(interpreter, mem, image);
        }
    }
}

/// A node went into a parent, or is to look anew since it left one: a source or an image of a picture.
pub fn moved(interpreter: &mut Interpreter<'_>, mem: &mut Mem, parent: Ref<Node>, r: Ref<Node>) {
    if !source_set::is_choice(mem, parent, r) {
        return;
    }
    if may_show(mem, r) {
        return update(interpreter, mem, r);
    }
    for image in source_set::images(mem, parent) {
        update(interpreter, mem, image);
    }
}

/// The address that the element names, and the density of the image there.
fn selected(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Node>) -> Selected {
    let store = interpreter.store;
    let get = |name: &str| attributes::get(mem, r, QName::plain(store.name(name)));
    let of = |address: Option<Value>| Selected {
        address: address.unwrap_or(Value::HOLE),
        density: None,
        sides: r,
    };
    match mem.get(r).name() {
        name if name == QName::html(Name::IMG) => source_set::select(interpreter, mem, r, None),
        name if name == QName::html(Name::VIDEO) => of(get("poster")),
        name if name.space() == Space::Svg => of(script::source_of(store, mem, r)),
        _ => {
            let is_one = get("type").is_some_and(|kind| trimmed(store, mem, kind) == "image");
            of(get("src").filter(|_| is_one))
        }
    }
}

/// Whose a "list of available images" is: of an image that is there every document of the origin has the entry, and of a request the one
/// that asked, whose realm runs, since the next has a policy of its own that the answer goes by.
#[derive(Clone, Copy)]
enum Of {
    All,
    Document,
}

/// What a list has of an image: its size, or a hole for one that is under way or failed, and who asked for it first.
fn listed(
    interpreter: &Interpreter<'_>,
    mem: &Mem,
    of: Of,
    (address, how): (Value, How),
) -> Option<(Value, Ref<Request>)> {
    let images = Images::of(interpreter, mem);
    let list = match of {
        Of::All => images.all,
        Of::Document => images.own,
    };
    let key = key_of(interpreter.store, mem, address, how);
    let found = Map::get(interpreter.store, mem, list.some()?, key)?;
    Some((found.value, request::request(found.beside)))
}

/// By what the image of an address is listed that was asked for so.
fn key_of(store: &Store, mem: &Mem, address: Value, how: How) -> Value {
    named_so(store, &text::whole(store, mem, address).to_string(), how)
}

fn named_so(store: &Store, address: &str, how: How) -> Value {
    let How {
        mode, credentials, ..
    } = how;
    Value::name(store.name(&format!("{mode} {credentials} {address}")).0)
}

/// The address of a request without its fragment, and that.
fn parts(store: &Store, mem: &Mem, r: Ref<Request>) -> (String, String) {
    let address = text::whole(store, mem, mem.get(r).address).to_string();
    let (file, fragment) = address.split_once('#').unwrap_or((&address, ""));
    (file.to_owned(), fragment.to_owned())
}

/// Who asked for the file of the image, if that is an image or under way still for the same document: HTML has each ask for itself, and
/// Chrome 159 one for all of a document, whatever fragment each names, and none for two.
pub fn asked_by(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Request>,
) -> Option<Ref<Request>> {
    let (file, _) = parts(interpreter.store, mem, r);
    let file = (text::of_str(mem, &file), mem.get(r).how());
    if let Some((_, first)) = listed(interpreter, mem, Of::All, file) {
        return Some(first);
    }
    let (image, first) = listed(interpreter, mem, Of::Document, file)?;
    (image != Value::HOLE || mem.get(first).answer == Value::HOLE).then_some(first)
}

/// Who decodes the images of the page, if anyone does.
pub fn reads<'a>(interpreter: &'a Interpreter<'_>) -> Option<&'a ReadsImage> {
    let thread = interpreter.thread.downcast_ref::<Thread>()?;
    thread.images.as_deref()
}

/// The answer of `other` as this request has it, whose address may name another part of the same file.
pub fn part(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    (r, other): (Ref<Request>, Ref<Request>),
    answer: Value,
) -> Value {
    let store = interpreter.store;
    let ((_, own), (_, others)) = (parts(store, mem, r), parts(store, mem, other));
    let row = answer.as_handle::<{ tag::STATE }, Row>();
    let Some(row) = row.filter(|_| own != others) else {
        return answer;
    };
    let whole = ImageFile::read(mem, *mem.get(row).cells);
    let loaded = ImageFile::loaded(mem, *mem.get(row).cells);
    match reads(interpreter).filter(|_| whole.sides.is_some()) {
        Some(reads) => {
            let part = reads.part(whole.name, &own);
            part.map_or(Value::NULL, |part| request::image(mem, &part, loaded))
        }
        None => answer,
    }
}

/// Notes that its document asked for it. `is_first`: it is sent, and nobody asked for its file before.
pub fn begins(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Request>, is_first: bool) {
    for address in addresses(interpreter, mem, r) {
        let found = listed(interpreter, mem, Of::Document, (address, mem.get(r).how()));
        if is_first || found.is_none() {
            note(interpreter, mem, (r, Of::Document), address, Value::HOLE);
        }
    }
}

/// Notes the image that came, by its address and by its file.
pub fn list(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Request>, answer: Value) {
    if answer == Value::NULL {
        return;
    }
    let row = answer.as_handle::<{ tag::STATE }, Row>();
    let is_alone = row.is_some_and(|row| ImageFile::read(mem, *mem.get(row).cells).is_alone);
    // Of what says `no-store` Chrome 159 has each document ask for itself.
    let of = match is_alone {
        true => Of::Document,
        false => Of::All,
    };
    for address in addresses(interpreter, mem, r) {
        note(interpreter, mem, (r, of), address, answer);
    }
}

/// The address of a request, and that of its file where it is another.
fn addresses(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Request>) -> Vec<Value> {
    let (file, fragment) = parts(interpreter.store, mem, r);
    let mut all = vec![mem.get(r).address];
    if !fragment.is_empty() {
        all.push(text::of_str(mem, &file));
    }
    all
}

fn note(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    (r, of): (Ref<Request>, Of),
    address: Value,
    size: Value,
) {
    let key = key_of(interpreter.store, mem, address, mem.get(r).how());
    let Images { all, own } = Images::of(interpreter, mem);
    let list = match of {
        Of::All => all,
        Of::Document => own,
    };
    let all = list.some().unwrap_or_else(|| {
        let new = Map::new(mem);
        match of {
            Of::All => {
                let site = window::site(interpreter, mem);
                mem.edit(site).images = new;
            }
            Of::Document => {
                let frames = rendering::of(interpreter, mem);
                mem.edit(frames).images = new;
            }
        }
        new
    });
    match Map::find(interpreter.store, mem, all, key) {
        Some(at) => Map::set(mem, all, at, size, request::value(r)),
        None => {
            Map::add(interpreter.store, mem, all, key, size, request::value(r));
        }
    }
}

/// HTML §4.8.4.3.5 "update the image data" up to its microtask, of an element whose attributes changed or that was made with some.
///
/// Residual. Not covered: `sizes=auto`, which asks how wide the image is. The next diff builds: an update behind the layout of a lazy
/// image. Absence shows as: a lazy image that is chosen by what its `sizes` says behind the word.
pub fn update(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>) {
    let store: &Store = interpreter.store;
    let kept = loader(interpreter, mem, r);
    let document = window::document(interpreter, mem);
    if mem.get(r).owner() != document {
        // It was taken by a document that is not shown.
        if let Some(kept) = kept {
            leave(interpreter, mem, kept);
            let of = mem.edit(kept);
            of.turn += 1;
            (of.content, of.shown, of.waits) = (Ref::NONE, Ref::NONE, Value::FALSE);
        }
        return;
    }
    let to = selected(interpreter, mem, r);
    let kept = match kept {
        Some(kept) => kept,
        None if to.address == Value::HOLE => return,
        None => keep(interpreter, mem, r),
    };
    let density = to.density.map_or(mem.get(kept).density, Value::number);
    let of = mem.edit(kept);
    let was = std::mem::replace(&mut of.density, density);
    (of.turn, of.waits) = (of.turn + 1, Value::FALSE);
    let turn = of.turn;
    if set_sides(interpreter, mem, r, to.sides) || was != density {
        Changes::note(mem, r);
    }
    let machine = web(store).image_updates;
    let given = [Value::object(r), Value::number(turn.into()), to.address];
    if to.address == Value::HOLE || trimmed(store, mem, to.address).is_empty() {
        leave(interpreter, mem, kept);
        let of = mem.edit(kept);
        of.content = Ref::NONE;
        if std::mem::replace(&mut of.shown, Ref::NONE).some().is_some() {
            Changes::note(mem, r);
        }
        let is_named = to.address != Value::HOLE;
        if is_named && attribute_of(interpreter, mem, r, "srcset").is_none() {
            interpreter.queue_machine(mem, machine, given);
        }
        return;
    }
    if let Resolved::Is(address) = address::resolve(interpreter, mem, document, to.address) {
        let how = how(interpreter, mem, r);
        let found = [Of::All, Of::Document].map(|of| listed(interpreter, mem, of, (address, how)));
        let is_there = |found: &(Value, _)| found.0 != Value::HOLE;
        // In Chrome 159 a policy judges one that is there too, which then goes the way of the others.
        let found = found.into_iter().flatten().find(is_there);
        let found = found.map(|(size, _)| {
            let new = Request::new(interpreter, mem, address, how);
            let of = mem.edit(new);
            of.set_purpose(Use::Image);
            (of.element, of.answer) = (r, size);
            new
        });
        if let Some(new) =
            found.filter(|new| !security_policy::would_violate(interpreter, mem, *new))
        {
            leave(interpreter, mem, kept);
            let now = tasks::time(interpreter, mem);
            let of = mem.edit(kept);
            (of.content, of.shown, of.since) = (new, new, now);
            Changes::note(mem, r);
            script::waits(interpreter, mem, Use::Image, new);
            tasks::queue(interpreter, mem, web(store).loaded, [request::value(new)]);
            return;
        }
    }
    mem.edit(kept).waits = Value::TRUE;
    let place = security_policy::stands_here(interpreter, mem);
    let [r, turn, address] = given;
    interpreter.queue_machine(mem, machine, [r, turn, address, place]);
}

/// Has the element take its "dimension attribute source". Whether that is another one than before.
fn set_sides(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Node>,
    sides: Ref<Node>,
) -> bool {
    let key = hints::sides_key(interpreter.store);
    let new = Value::object(sides);
    match interpreter.own_name(mem, r, key) {
        Some(kept) if kept.value == new => return false,
        Some(_) => {
            interpreter.delete(mem, r, Key::Name(key));
        }
        None if sides == r => return false,
        None => {}
    }
    platform::keep(interpreter, mem, r, key, new);
    true
}

/// "Create a potential-CORS request" by the attribute `crossorigin`.
fn how(interpreter: &Interpreter<'_>, mem: &Mem, r: Ref<Node>) -> How {
    let crossorigin = attribute_of(interpreter, mem, r, "crossorigin");
    let crossorigin = crossorigin.map(|v| trimmed(interpreter.store, mem, v));
    How::of_element(crossorigin.as_deref())
}

/// "Abort the image request" that the element has. Chrome leaves the promises of decode() pending where nothing takes its place.
fn leave(interpreter: &mut Interpreter<'_>, mem: &mut Mem, kept: Ref<Loader>) {
    let Some(old) = mem.get(kept).content.some() else {
        return;
    };
    if mem.get(old).answer == Value::HOLE {
        let (all, purpose) = (tasks::of(interpreter, mem), mem.get(old).purpose());
        request::cancel(interpreter, mem, old);
        mem.edit(all).images -= u32::from(purpose == Use::Image);
    }
}

/// The microtask of the update with the number in `B` of the element in `A`, for the address in `C`, and in `D` where the update began.
pub fn updates(s: &mut Step<'_, '_>) -> Next {
    let (r, to) = (s.object(A), s.at(C));
    let kept = loader(s.interpreter, s.mem, r).expect("who queued it has one");
    let is_last = Value::number(s.mem.get(kept).turn.into()) == s.at(B);
    if !is_last {
        return Next::Return(Value::UNDEFINED);
    }
    s.mem.edit(kept).waits = Value::FALSE;
    security_policy::comes_from(s.interpreter, s.at(D));
    if trimmed(s.interpreter.store, s.mem, to).is_empty() {
        script::fail(s.interpreter, s.mem, r);
        return Next::Return(Value::UNDEFINED);
    }
    let (interpreter, mem) = (&mut *s.interpreter, &mut *s.mem);
    let (document, how) = (mem.get(r).owner(), how(interpreter, mem, r));
    let old = mem.get(kept).content.some();
    if let (Some(old), Resolved::Is(address)) =
        (old, address::resolve(interpreter, mem, document, to))
    {
        let of = mem.get(old);
        let whole = |v| text::whole(interpreter.store, mem, v);
        let is_same = of.how() == how && whole(of.address) == whole(address);
        if is_same && of.answer == Value::HOLE {
            return Next::Return(Value::UNDEFINED);
        }
    }
    leave(interpreter, mem, kept);
    if let Some(old) = old {
        let decodes = std::mem::take(&mut mem.edit(old).decodes);
        for promise in Vec::from_iter(decodes.iter(mem)) {
            refuse(interpreter, mem, promise);
        }
    }
    let is_lazy = is_lazy(interpreter, mem, r);
    let new = match is_lazy {
        true => request::of_element(interpreter, mem, Use::LazyImage, r, to, how),
        false => script::ask(interpreter, mem, (Use::Image, false), r, to),
    };
    match new {
        Some(new) if is_lazy => rendering::waits_near(interpreter, mem, new),
        None if is_lazy => script::fail(interpreter, mem, r),
        _ => {}
    }
    let new = match new {
        Some(new) => new,
        None => {
            let new = Request::new(interpreter, mem, to, how);
            mem.edit(new).answer = Value::NULL;
            mem.edit(kept).shown = new;
            Changes::note(mem, r);
            new
        }
    };
    mem.edit(kept).content = new;
    Next::Return(Value::UNDEFINED)
}

/// HTML §2.5.7 "will lazy load element steps".
pub fn is_lazy(interpreter: &Interpreter<'_>, mem: &Mem, r: Ref<Node>) -> bool {
    if !mem.get(r).name().is_html() {
        return false;
    }
    let loading = attribute_of(interpreter, mem, r, "loading");
    loading.is_some_and(|v| trimmed(interpreter.store, mem, v) == "lazy")
}

/// Whether the request is the one that its element has: else the event of its answer is not fired.
pub fn is_content(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Request>) -> bool {
    let (purpose, element) = (mem.get(r).purpose(), mem.get(r).element);
    if !is_image(purpose) {
        return true;
    }
    let kept = loader(interpreter, mem, element);
    let is_video = mem.get(element).name() == QName::html(Name::VIDEO);
    !is_video && kept.is_some_and(|kept| mem.get(kept).content == r)
}

/// What an image element has for a canvas.
pub enum Content {
    /// It has no address, or no answer yet.
    Comes,
    Broken,
    /// The pixels of its file, and the number of that.
    Shows([i32; 2], u32),
}

pub fn content(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>) -> Content {
    let answer = request_of(interpreter, mem, r).map(|of| mem.get(of).answer);
    let row = match answer {
        None | Some(Value::HOLE | Value::FALSE) => return Content::Comes,
        Some(answer) => answer.as_handle::<{ tag::STATE }, Row>(),
    };
    let Some(row) = row else {
        return Content::Broken;
    };
    let cell = |at: u32| mem.get(row).cells.get(mem, at).and_then(Value::as_number);
    let number = |at: u32| cell(at).expect("request::image gives it one");
    Content::Shows([number(0) as i32, number(1) as i32], number(2) as u32)
}

/// The request whose image the element has.
pub fn request_of(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Node>,
) -> Option<Ref<Request>> {
    let kept = loader(interpreter, mem, r)?;
    mem.get(kept).content.some()
}

/// §4.8.4.1 "density-corrected natural width and height" of the image that an element has.
pub fn natural_size(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Node>,
) -> Option<[f64; 2]> {
    let kept = loader(interpreter, mem, r)?;
    corrected(mem, kept, mem.get(kept).content)
}

/// The request that an image waits for or has the answer of, if it asked.
fn image_request(call: &mut Call<'_, '_>) -> Option<Ref<Request>> {
    let kept = loader(call.interpreter, call.mem, call.this_node())?;
    call.mem.get(kept).content.some()
}

/// The size that an answer says.
fn answered_size(mem: &Mem, of: Ref<Request>) -> Option<[f64; 2]> {
    let answer = mem.get(of.some()?).answer;
    let size = *mem.get(answer.as_handle::<{ tag::STATE }, Row>()?).cells;
    let side = |i| size.get(mem, i).and_then(Value::as_number);
    Some([side(0)?, side(1)?])
}

/// Whether an answer is an SVG file.
fn is_drawing(mem: &Mem, of: Ref<Request>) -> bool {
    ImageFile::of_answer(mem, of).is_some_and(|file| file.sides.is_some())
}

/// HTML §4.8.4.1 "density-corrected natural width and height".
fn corrected(mem: &Mem, kept: Ref<Loader>, of: Ref<Request>) -> Option<[f64; 2]> {
    let density = mem.get(kept).density.as_number().expect("a number");
    Some(answered_size(mem, of)?.map(|side| side / density))
}

/// An image that a style names: it is asked for once, with a request of its own that delays the load event as others do. `sheet`: the
/// request of the style sheet that names it.
pub fn of_style(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    address: &str,
    by_cors: bool,
    sheet: Ref<Request>,
) {
    let how = How::of_element(by_cors.then_some("anonymous"));
    let address = text::of_str(mem, address);
    let own = listed(interpreter, mem, Of::Document, (address, how));
    if let Some((_, first)) = own.or_else(|| listed(interpreter, mem, Of::All, (address, how))) {
        let of = mem.get(first);
        let is_new = of.purpose() != Use::Backdrop && of.is_in_style == 0;
        let is_there = of.answer != Value::HOLE;
        if is_new {
            mem.edit(first).is_in_style = 1;
        }
        // The page may have been painted without it before the style asked.
        if is_new && is_there {
            is_in_style(interpreter, mem);
        }
        return;
    }
    let new = Request::new(interpreter, mem, address, how);
    let of = mem.edit(new);
    of.set_purpose(Use::Backdrop);
    of.by = sheet;
    request::ask(interpreter, mem, new);
    script::waits(interpreter, mem, Use::Backdrop, new);
}

/// One of these was answered.
pub fn style_answered(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Request>) {
    debug_assert_eq!(mem.get(r).purpose(), Use::Backdrop);
    let all = tasks::of(interpreter, mem);
    mem.edit(all).images -= 1;
    is_in_style(interpreter, mem);
}

/// An image came that a style names: what shows it is drawn again, in each document that has it by the list of the origin.
pub fn is_in_style(interpreter: &Interpreter<'_>, mem: &mut Mem) {
    let site = window::site(interpreter, mem);
    mem.edit(site).pictured += 1;
}

/// How often the document of this window had other images in its styles, or another picture in one of its frames.
pub fn pictures(mem: &Mem, window: &Window) -> u32 {
    let frames = mem.get(mem.get(window.tasks).frames);
    mem.get(window.site).pictured.wrapping_add(frames.pictured)
}

/// The lists that a document reads: that of its origin, and its own.
#[derive(Clone, Copy)]
pub struct Images {
    all: Ref<Map>,
    own: Ref<Map>,
}

impl Images {
    /// That of the document whose realm runs.
    pub fn of(interpreter: &Interpreter<'_>, mem: &Mem) -> Images {
        Images {
            all: mem.get(window::site(interpreter, mem)).images,
            own: mem.get(rendering::of(interpreter, mem)).images,
        }
    }
}

/// What is listed of the image of this address that was asked for by CORS or not: what it has, and who asked first.
fn entry(
    store: &Store,
    mem: &Mem,
    images: Images,
    (address, by_cors): (&str, bool),
) -> Option<(Value, Value)> {
    let how = How::of_element(by_cors.then_some("anonymous"));
    let key = named_so(store, address, how);
    let of = |list: Ref<Map>| Map::get(store, mem, list.some()?, key);
    // One that the document itself asked for is there when that request is answered, whoever else had it before.
    if let Some(found) = of(images.own) {
        return Some((mem.get(request::request(found.beside)).answer, found.beside));
    }
    of(images.all).map(|found| (found.value, found.beside))
}

/// The image of this address that was asked for by CORS or not, once it is there.
pub fn named(store: &Store, mem: &Mem, images: Images, address: (&str, bool)) -> Option<ImageFile> {
    let (found, _) = entry(store, mem, images, address)?;
    let cells = *mem.get(found.as_handle::<{ tag::STATE }, Row>()?).cells;
    Some(ImageFile::read(mem, cells))
}

/// Whether an image that was asked for so has no answer yet.
pub fn comes(store: &Store, mem: &Mem, images: Images, address: (&str, bool)) -> bool {
    let is_asked = |of: &(Value, Value)| request::request(of.1);
    let first = entry(store, mem, images, address).as_ref().map(is_asked);
    first.is_some_and(|first| mem.get(first).answer == Value::HOLE)
}

/// The width and the height of the box that the image of an element makes. `key`: `Thread::image`.
///
/// Chrome 159 has them in 64ths of a pixel: the width, the height by it, and the width by that.
pub fn shown_size(store: &Store, mem: &Mem, r: Ref<Node>, key: Name) -> Option<[f64; 2]> {
    let kept = property::kept(store, mem, r, key)?;
    let kept: Ref<Loader> = kept.as_handle::<{ tag::STATE }, _>()?;
    let [width, height] = answered_size(mem, mem.get(kept).shown)?;
    let [across, _] = corrected(mem, kept, mem.get(kept).shown)?;
    if width == 0.0 || height == 0.0 {
        return Some([0.0; 2]);
    }
    let down = ((across * 64.0).round() * height / width).floor();
    Some([(down * width / height).floor() / 64.0, down / 64.0])
}

/// Whether an element is an `img` whose image is none and does not come: HTMLImageElement::ResetLayoutDisposition. `has_text`: whether it
/// says something in place of it, by which one that never had an address is missing or not (ImageLoader::NoImageResourceToLoad).
pub fn is_missing(store: &Store, mem: &Mem, r: Ref<Node>, key: Name, has_text: bool) -> bool {
    if mem.get(r).name() != QName::html(Name::IMG) {
        return false;
    }
    let kept = property::kept(store, mem, r, key);
    let kept: Option<Ref<Loader>> = kept.and_then(|kept| kept.as_handle::<{ tag::STATE }, _>());
    let Some(kept) = kept else {
        return has_text;
    };
    let of = mem.get(kept);
    let is_none = |of: Ref<Request>| matches!(mem.get(of).answer, Value::NULL | Value::FALSE);
    of.waits != Value::TRUE && of.content.some().is_none_or(is_none)
}

/// What an `<input type=image>` without an image has in its place, by why it has none. None while one is on its way.
pub fn why_none(store: &Store, mem: &Mem, r: Ref<Node>, key: Name) -> Option<&'static str> {
    let kept = property::kept(store, mem, r, key);
    let kept: Option<Ref<Loader>> = kept.and_then(|kept| kept.as_handle::<{ tag::STATE }, _>());
    let of = kept.map(|kept| mem.get(kept));
    if of.is_some_and(|of| of.waits == Value::TRUE) {
        return None;
    }
    match of.and_then(|of| of.content.some()) {
        None => Some("the text of an `<input type=image>` that names no image"),
        Some(asked) => (mem.get(asked).answer != Value::HOLE)
            .then_some("the text of an `<input type=image>` whose image was refused or is broken"),
    }
}

/// The image that an element shows, and its density. `key`: `Thread::image`.
pub fn shown(store: &Store, mem: &Mem, r: Ref<Node>, key: Name) -> Option<(ImageFile, f64)> {
    let kept = property::kept(store, mem, r, key)?;
    let kept: Ref<Loader> = kept.as_handle::<{ tag::STATE }, _>()?;
    let file = ImageFile::of_answer(mem, mem.get(kept).shown)?;
    let density = mem.get(kept).density.as_number().expect("a number");
    Some((file, density))
}

/// The image of a video's `poster`, once that is there. `key`: `Thread::image`.
pub fn poster(store: &Store, mem: &Mem, r: Ref<Node>, key: Name) -> Option<ImageFile> {
    let kept = property::kept(store, mem, r, key)?;
    let kept: Ref<Loader> = kept.as_handle::<{ tag::STATE }, _>()?;
    ImageFile::of_answer(mem, mem.get(kept).content).filter(|of| of.name != 0)
}

/// A picture as `largest_paint` weighs it.
pub struct Painted {
    pub address: Value,
    /// When it was there, by the clock of its path.
    pub loaded: f64,
    pub size: [f64; 2],
    /// How many bytes its file has.
    pub bytes: f64,
    /// Whether it is as good in any size.
    pub is_drawing: bool,
    /// Which layer of the ground it is, or none of the element's own.
    pub layer: Option<usize>,
}

/// The pictures that an element with this style has painted: its own, and those of its ground.
pub fn painted(
    store: &Store,
    mem: &Mem,
    (r, key): (Ref<Node>, Name),
    images: Images,
    style: &Style,
) -> Vec<Painted> {
    let of = |address: Value, answer: Value, layer: Option<usize>, since: Option<f64>| {
        let cells = *mem.get(answer.as_handle::<{ tag::STATE }, Row>()?).cells;
        let file = ImageFile::read(mem, cells);
        Some(Painted {
            address,
            loaded: since.unwrap_or_else(|| ImageFile::loaded(mem, cells)),
            size: file.size,
            bytes: file.bytes as f64,
            is_drawing: file.sides.is_some(),
            layer,
        })
    };
    let own = || {
        let kept = property::kept(store, mem, r, key)?;
        let kept: Ref<Loader> = kept.as_handle::<{ tag::STATE }, _>()?;
        let kept = mem.get(kept);
        let shown = mem.get(kept.shown.some()?);
        match shown.purpose() {
            // A video has no picture yet.
            Use::Media => None,
            _ => of(shown.address, shown.answer, None, Some(kept.since)),
        }
    };
    let value = style.named("background-image");
    let layers = between_commas(value.items());
    let named = layers
        .iter()
        .enumerate()
        .filter_map(|(layer, items)| match items {
            [Item::Url(at)] => {
                let address = value.values().texts[*at as usize].to_string();
                let (found, _) = entry(store, mem, images, (&address, false))?;
                of(
                    Value::name(store.name(&address).0),
                    found,
                    Some(layer),
                    None,
                )
            }
            _ => None,
        });
    own().into_iter().chain(named).collect()
}

/// Whether an element with this style may have another picture of these without a change of its own, since one is on its way.
pub fn awaits(
    store: &Store,
    mem: &Mem,
    (r, key): (Ref<Node>, Name),
    images: Images,
    style: &Style,
) -> bool {
    let kept = property::kept(store, mem, r, key);
    let kept: Option<Ref<Loader>> = kept.and_then(|kept| kept.as_handle::<{ tag::STATE }, _>());
    let is_coming = kept.map(|kept| mem.get(kept)).is_some_and(|of| {
        let answer = of.content.some().map(|content| mem.get(content).answer);
        let is_none = matches!(answer, None | Some(Value::NULL | Value::FALSE));
        let is_there = of.content == of.shown && answer != Some(Value::HOLE);
        of.waits == Value::TRUE || !is_none && !is_there
    });
    let value = style.named("background-image");
    is_coming
        || value.items().iter().any(|item| match item {
            Item::Url(at) => {
                let address = value.values().texts[*at as usize].to_string();
                let address = (&address[..], false);
                entry(store, mem, images, address).is_none() || comes(store, mem, images, address)
            }
            _ => false,
        })
}

/// What an `image` in a drawing shows, or none while it comes. `key`: `Thread::image`.
pub fn in_drawing(store: &Store, mem: &Mem, r: Ref<Node>, key: Name) -> Option<Natural> {
    if let Some((file, _)) = shown(store, mem, r, key) {
        return Some(file.natural());
    }
    let kept: Ref<Loader> = property::kept(store, mem, r, key)?.as_handle::<{ tag::STATE }, _>()?;
    let content = mem.get(mem.get(kept).content.some()?).answer;
    let is_broken = matches!(content, Value::NULL | Value::FALSE);
    is_broken.then(Natural::broken)
}

/// What Chrome 159 has for `width` and `height` of an image without a box: the size as it is in the file.
fn own_size(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>) -> Option<[f64; 2]> {
    let kept = loader(interpreter, mem, r)?;
    answered_size(mem, mem.get(kept).content)
}

/// A video has its own size from now on, where its poster had one: `r` is answered with that.
pub fn shows(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    element: Ref<Node>,
    r: Ref<Request>,
) {
    let kept = match loader(interpreter, mem, element) {
        Some(kept) => kept,
        None => keep(interpreter, mem, element),
    };
    let of = mem.edit(kept);
    (of.shown, of.density) = (r, Value::int(1));
}

/// The width or the height of the image that came, or 0.
fn natural(call: &mut Call<'_, '_>, i: usize) -> f64 {
    let kept = loader(call.interpreter, call.mem, call.this_node());
    let size = kept.and_then(|kept| {
        let content = call.mem.get(kept).content;
        let side = corrected(call.mem, kept, content)?[i];
        // As in Chrome 159.
        Some(match is_drawing(call.mem, content) {
            true => (side + 0.5).floor(),
            false => side.trunc(),
        })
    });
    size.unwrap_or(0.0)
}

/// HTML §4.8.3, the getters of `width` and `height`: those of its box, or of an image without one what the attribute says or its own.
fn side(s: &mut Step<'_, '_>, name: &str, axis: usize) -> Next {
    let r = s.this_node();
    if let Some(side) = need!(view::image_side(s, axis)) {
        return Next::Return(Value::number(side));
    }
    let given = attribute_of(s.interpreter, s.mem, r, name);
    let given = given.map(|given| trimmed(s.interpreter.store, s.mem, given));
    let digits = given.map(|given| {
        let end = given.find(|c: char| !c.is_ascii_digit());
        given[..end.unwrap_or(given.len())].to_owned()
    });
    let given = digits.and_then(|digits| digits.parse::<f64>().ok());
    let own = own_size(s.interpreter, s.mem, r).map_or(0.0, |size| size[axis]);
    Next::Return(Value::number(given.unwrap_or(own)))
}

fn set_side(call: &mut Call<'_, '_>, name: &str) -> Result<Value, Stop> {
    let (this, given) = (call.this_node(), call.given(0));
    let given = given.as_number().filter(|given| *given <= 2147483647.0);
    let text = renderer_js::operate::to_text(call.mem, Value::number(given.unwrap_or(0.0)));
    let name = QName::plain(call.store().name(name));
    element::change(call, this, name, Some(text));
    Ok(Value::UNDEFINED)
}

/// The microtask of decode() for the promise in `A` of the element in `B`. An image whose `src` is set behind the call has a request of
/// its own only behind this, and Chrome refuses the promise too. `C` is true for the task that tells of the answer to the request in `B`.
///
/// An image of vectors and one of pixels are both decoded where their answer came, so what is left is to tell of it.
pub fn decode(s: &mut Step<'_, '_>) -> Next {
    let promise = s.at(A);
    let asked = match s.at(C) == Value::TRUE {
        true => Some(request(s.at(B))),
        false => {
            let kept = loader(s.interpreter, s.mem, s.object(B));
            kept.and_then(|kept| s.mem.get(kept).content.some())
        }
    };
    match asked.map(|asked| (asked, s.mem.get(asked).answer)) {
        Some((asked, Value::HOLE)) => {
            let decodes = std::mem::take(&mut s.mem.edit(asked).decodes).push(s.mem, promise);
            s.mem.edit(asked).decodes = decodes;
            Next::Return(Value::UNDEFINED)
        }
        None | Some((_, Value::NULL | Value::FALSE)) => {
            let error = undecoded(s.interpreter, s.mem);
            s.run_last(Machine::Settle, [promise, error, Value::TRUE])
        }
        Some(_) if s.at(C) == Value::TRUE => {
            s.run_last(Machine::Settle, [promise, Value::UNDEFINED, Value::FALSE])
        }
        Some((asked, _)) => {
            let given = [promise, request::value(asked), Value::TRUE];
            tasks::queue(s.interpreter, s.mem, web(s.interpreter.store).decode, given);
            Next::Return(Value::UNDEFINED)
        }
    }
}

fn undecoded(interpreter: &mut Interpreter<'_>, mem: &mut Mem) -> Value {
    let message = "The source image cannot be decoded.";
    Value::object(exception::object(
        interpreter,
        mem,
        "EncodingError",
        message,
    ))
}

fn refuse(interpreter: &mut Interpreter<'_>, mem: &mut Mem, promise: Value) {
    let error = undecoded(interpreter, mem);
    interpreter.queue_machine(mem, Machine::Settle, [promise, error, Value::TRUE]);
}

/// The request was answered: its image is in the element's box from now on, and the promises of decode() are settled ahead of the event,
/// as Chrome has it.
pub fn answered(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Request>) {
    let element = mem.get(r).element;
    let kept = loader(interpreter, mem, element);
    if let Some(kept) = kept.filter(|kept| mem.get(*kept).content == r) {
        let now = tasks::time(interpreter, mem);
        // A video whose size is known has that and not its poster's.
        let shown = mem.get(kept).shown;
        let has_film = shown
            .some()
            .is_some_and(|of| mem.get(of).purpose() == Use::Media);
        let of = mem.edit(kept);
        of.since = now;
        if !has_film {
            of.shown = r;
        }
        Changes::note(mem, element);
        picture_document::is_answered(interpreter, mem, element);
    }
    let decodes = std::mem::take(&mut mem.edit(r).decodes);
    for promise in Vec::from_iter(decodes.iter(mem)) {
        let given = [promise, request::value(r), Value::TRUE];
        tasks::queue(interpreter, mem, web(interpreter.store).decode, given);
    }
}

/// HTML §4.10.5.4: `width` and `height` of an input element, which has an image where its type says so.
fn input_side(s: &mut Step<'_, '_>, name: &str, axis: usize) -> Next {
    let r = s.this_node();
    let kind = attribute_of(s.interpreter, s.mem, r, "type");
    if kind.is_none_or(|kind| trimmed(s.interpreter.store, s.mem, kind) != "image") {
        return Next::Return(Value::int(0));
    }
    side(s, name, axis)
}

const DECODE: Built = does("decode", |call| {
    let promise = call.interpreter.new_promise(call.mem);
    let decode = web(call.interpreter.store).decode;
    let this = Value::object(call.this_node());
    (call.interpreter).queue_machine(call.mem, decode, [promise, this]);
    Ok(promise)
});

/// SVG 2 §12.6.1 Interface SVGImageElement, but for its attributes.
pub const IN_DRAWING: &[Built] = &[DECODE];

pub const INPUT: &[Built] = &[
    Built {
        name: "width",
        does: Act::Steps(0, |s| input_side(s, "width", 0)),
        sets: Some(Act::Now(|call| set_side(call, "width"))),
    },
    Built {
        name: "height",
        does: Act::Steps(0, |s| input_side(s, "height", 1)),
        sets: Some(Act::Now(|call| set_side(call, "height"))),
    },
];

/// The members of an img element that do not reflect, and `Image`.
pub const MEMBERS: &[Built] = &[
    does(FACTORY, |call| {
        let (store, document) = (
            call.interpreter.store,
            window::document(call.interpreter, call.mem),
        );
        let name = QName::html(Name::IMG);
        let r = node::element(store, call.mem, document, name, Ref::NONE, 0);
        for (i, name) in ["width", "height"].into_iter().enumerate() {
            if call.given(i) != Value::HOLE {
                let text = renderer_js::operate::to_text(call.mem, call.given(i));
                let name = QName::plain(call.store().name(name));
                attributes::set(store, call.mem, r, name, text);
            }
        }
        platform::made(call, r)
    }),
    Built {
        name: "width",
        does: Act::Steps(0, |s| side(s, "width", 0)),
        sets: Some(Act::Now(|call| set_side(call, "width"))),
    },
    Built {
        name: "height",
        does: Act::Steps(0, |s| side(s, "height", 1)),
        sets: Some(Act::Now(|call| set_side(call, "height"))),
    },
    steps("x", 0, view::image_at::<0>),
    steps("y", 0, view::image_at::<1>),
    does("naturalWidth", |call| Ok(Value::number(natural(call, 0)))),
    does("naturalHeight", |call| Ok(Value::number(natural(call, 1)))),
    DECODE,
    does("complete", |call| {
        let kept = loader(call.interpreter, call.mem, call.this_node());
        let is_whole = |of: Ref<Request>| call.mem.get(of).answer != Value::HOLE;
        Ok(Value::boolean(kept.is_none_or(|kept| {
            let of = call.mem.get(kept);
            of.waits != Value::TRUE && of.content.some().is_none_or(is_whole)
        })))
    }),
    // "The current request's current URL", which Chrome 159 does not tell before the answer.
    does("currentSrc", |call| {
        let asked = image_request(call);
        let asked = asked.filter(|asked| call.mem.get(*asked).answer != Value::HOLE);
        let address = asked.map(|asked| call.mem.get(asked).address);
        Ok(address.unwrap_or(Value::name(Name::EMPTY.0)))
    }),
];
