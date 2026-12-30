//! The style sheets of the page's document and the styles that they give its elements: HTML §4.2.4 The link element, for `stylesheet`,
//! and §4.2.6 The style element. A link's request is a record; which sheets hold is found in the tree at each change, and with it all
//! that follows is derived, and goes on from what stood before the change (docs/renderer-design.md §13).
//!
//! Residual. Not covered: alternative sheets by their title. The next diff builds: the sets of sheets by their titles. Absence shows as: a
//! page with a sheet that the person may choose is styled by it at once.

use crate::boxes::{Layouts, Making};
use crate::frames;
use crate::member::thread;
use crate::picker::suggestions;
use crate::request::{self, How, Request, Use, request};
use crate::select::Answers;
use crate::state::States;
use crate::style::tokenized;
use crate::stylesheet::Adopted;
use crate::tree::is_connected;
use crate::visit::{Bounds, Window};
use crate::{address, body, css, document, fonts, imports, media};
use crate::{platform, scheme, script, stylesheet, svg_files, tasks, window};
use ::fonts::Face;
use encoding::Encoding;
use renderer_base::hash::Seeded;
use renderer_base::text::Sought;
use renderer_base::{Text, Work};
use renderer_css::cascade::Origin;
use renderer_css::compute::{Environment, Fonts, Shares, Wide};
use renderer_css::containers;
use renderer_css::counter_style::CounterStyles;
use renderer_css::keyframes;
use renderer_css::matching::Matching;
use renderer_css::media::Media;
use renderer_css::motion;
use renderer_css::numeric::Unit;
use renderer_css::pseudo::Element as Pseudo;
use renderer_css::recalc::{Moved, Past, Told};
use renderer_css::resolver::{Maker, Resolver, Said};
use renderer_css::rules::{InLayer, Rules, Used};
use renderer_css::scheme::Schemes;
use renderer_css::scopes::Scopes;
use renderer_css::selector::Selectors;
use renderer_css::sheet::{Reader, Sheet};
use renderer_css::stand::Stands;
use renderer_css::style::{Computed, Style};
use renderer_dom::keyed;
use renderer_dom::node::{self, Change, Changes, Node};
use renderer_dom::{Ids, Kind, QName, Tree, attributes, flag, shadow};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_html::encoding as sniffed;
use renderer_js::interpret::Interpreter;
use renderer_js::object::{Object, Row, tag};
use renderer_js::property;
use renderer_js::store::{Name, Store};
use renderer_js::text;
use renderer_layout::fields::Part;
use renderer_layout::lines::There;
use renderer_layout::style::{PageFaces, TextStyle};
use std::collections::HashMap;
use std::ops::Range;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::task::Poll;
use url::Base;

/// The place in memory of a sheet, which its rules keep, what its addresses are relative to, where its rules stand, and what
/// brought it.
type Place = (usize, Option<Arc<Base>>, Range<u32>, Arc<[InLayer]>, u32);

/// The rules of a document, with what makes styles of them, by the sheets that they are of.
struct Set {
    sheets: Vec<Place>,
    environment: Environment,
    rules: Arc<Rules>,
    maker: Arc<Mutex<Maker>>,
}

/// What a thread read, of any document.
#[derive(Default)]
pub struct Read {
    /// Sheets by their texts and whether their document is in quirks mode.
    sheets: HashMap<(Sought, bool), Arc<Sheet>, Seeded>,
    /// The rows of sheets that were used last.
    sets: Vec<Set>,
    /// Those that register a property each: see `css::sheet_of`.
    pub properties: HashMap<Text, Arc<Sheet>, Seeded>,
    /// The browser's own sheet. Its rows are found by its place, so all have the one.
    own: Option<Arc<Sheet>>,
    /// The browser's rules alone, and those of shadow trees.
    browser: Option<Arc<Rules>>,
    trees: HashMap<OfTree, Arc<Rules>, Seeded>,
    /// What the units of fonts are, by the page's own faces, which stand before those of the system.
    fonts: HashMap<Arc<PageFaces>, Arc<Fonts>, Seeded>,
    layouts: Option<Arc<Mutex<Layouts>>>,
}

/// The places of its sheets in memory, and the size and the zoom of the window.
type OfTree = (Vec<Place>, [u32; 2], u64);

/// Texts and rows kept. A page that makes more has them read again.
const SHEETS: usize = 1 << 14;
const SETS: usize = 8;
const TREES: usize = 1 << 12;

/// A node, and what changed of it.
type Changed = (Ref<Node>, Change);

/// The styles of a world's document, as of one change of it.
pub struct Styled {
    document: Ref<Node>,
    /// It is one of `staged`.
    is_staged: bool,
    seen: u32,
    rules: Arc<Rules>,
    /// Those with the rules of the shadow trees.
    scopes: Scopes,
    trees: Vec<Within>,
    maker: Arc<Mutex<Maker>>,
    resolver: Mutex<Resolver>,
    pub boxes: Making,
    /// The address that those of the sheets of `style` elements are relative to.
    base: Option<Arc<Base>>,
    is_quirky: bool,
    pub schemes: Schemes,
    /// The window that its media queries were asked of.
    sizes: Window,
    /// The elements that have or may have a sheet.
    owners: Arc<[Ref<Node>]>,
    given: Arc<[Given]>,
    /// The page's own faces.
    faces: Arc<PageFaces>,
    fonts: Arc<Fonts>,
    /// The sheets that the document has adopted, whose array a script writes without a change of the document.
    adopted: Adopted,
    /// `Changes::of_tree` of the document, and what the ids in it name by then.
    tree: u32,
    ids: Mutex<Ids>,
    /// Its canvas elements, those of its shadow trees among them.
    canvases: Arc<OnceLock<Vec<Ref<Node>>>>,
    /// Its fields that name a `datalist`, each with whether that had an option as its boxes were made, by which it has an arrow or none.
    arrows: Mutex<Vec<(Ref<Node>, bool)>>,
}

/// An element of the document that has a sheet which imports none, and what it gives: that is so until something of the element is noted as
/// changed, be it that it came into the tree. Of an import that another element asked for nothing is noted at this one.
type Given = (Ref<Node>, Arc<[Used]>);

/// What is known of the sheets of a tree without a look at it: its elements that may have one, and what some of them give.
#[derive(Default)]
struct Known {
    owners: Option<Vec<Ref<Node>>>,
    given: HashMap<Ref<Node>, Arc<[Used]>, Seeded>,
}

/// The sheets of a tree.
struct Sheets {
    /// Behind the browser's own.
    used: Vec<Used>,
    owners: Vec<Ref<Node>>,
    given: Vec<Given>,
}

/// The sheets of a shadow tree: see the same of `Styled`.
#[derive(Clone)]
struct Within {
    root: Ref<Node>,
    rules: Arc<Rules>,
    owners: Arc<[Ref<Node>]>,
    adopted: Adopted,
}

/// What no panic of another thread left half done: a step that panicked ends its instance.
fn held<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn is_link(mem: &Mem, r: Ref<Node>) -> bool {
    match mem.get(r).is_a(Kind::Element) {
        true => mem.get(r).name() == QName::html(Name::LINK),
        false => is_instruction(mem, r),
    }
}

/// Associating Style Sheets with XML documents 1.0 §3 The xml-stylesheet processing instruction: whether it may be one by its place, which
/// is outside of the root. What it says are "pseudo-attributes", of the names of a link's.
pub fn is_instruction(mem: &Mem, r: Ref<Node>) -> bool {
    let node = mem.get(r);
    let is_top = |r: Ref<Node>| mem.get(r).is_a(Kind::Document);
    node.is_a(Kind::ProcessingInstruction) && node.parent().some().is_some_and(is_top)
}

/// The value of an attribute, or of a pseudo-attribute.
pub fn said(store: &Store, mem: &Mem, r: Ref<Node>, name: &str) -> Option<Value> {
    if mem.get(r).is_a(Kind::Element) {
        return attributes::get(mem, r, QName::plain(store.name(name)));
    }
    let data = text::whole(store, mem, mem.get(r).data()).to_string();
    let mut rest = data.trim_ascii_start();
    while let Some((of, behind)) = rest.split_once('=') {
        let behind = behind.trim_ascii_start();
        let quote = behind.chars().next().filter(|c| matches!(c, '"' | '\''))?;
        let (value, next) = behind[1..].split_once(quote)?;
        if of.trim_ascii() == name {
            let value = [
                ("&lt;", "<"),
                ("&gt;", ">"),
                ("&quot;", "\""),
                ("&apos;", "'"),
                ("&amp;", "&"),
            ]
            .iter()
            .fold(value.to_owned(), |value, (from, to)| {
                value.replace(from, to)
            });
            return Some(Value::name(store.name(&value).0));
        }
        rest = next.trim_ascii_start();
    }
    None
}

/// HTML §4.6.8.23 Link type "stylesheet", "alternative style sheet": the document has it aside. One that a script took `disabled` from is
/// "explicitly enabled", and is none.
fn is_alternative(store: &Store, mem: &Mem, r: Ref<Node>) -> bool {
    if !is_link(mem, r) {
        return false;
    }
    let is_aside = match mem.get(r).is_a(Kind::Element) {
        true => {
            let rel = word(store, mem, r, "rel").unwrap_or_default();
            rel.split_ascii_whitespace().any(|word| word == "alternate")
        }
        false => word(store, mem, r, "alternate").as_deref() == Some("yes"),
    };
    is_aside && !is_enabled(store, mem, r)
}

/// The own name under which a link has whether it is "explicitly enabled".
const ENABLED: &str = "explicitly enabled";

fn is_enabled(store: &Store, mem: &Mem, r: Ref<Node>) -> bool {
    let key = platform::own_name(store, ENABLED);
    property::kept(store, mem, r, key).is_some()
}

/// cssom-1 §6.2.2: the name of the "preferred CSS style sheet set": the first title that the sheets of the document have.
///
/// Residual. Not covered: `Default-Style`, and titles in the order in which their sheets came to be. The next diff builds: the name as state
/// of the document, which both set. Absence shows as: a page whose script puts a titled sheet before its others changes over to that.
fn preferred(interpreter: &mut Interpreter<'_>, mem: &Mem, owners: &[Ref<Node>]) -> Option<String> {
    owners.iter().find_map(|r| {
        let may = !is_link(mem, *r) || is_sheet(interpreter, mem, *r);
        let store = interpreter.store;
        // As in Chrome 159 one that is explicitly enabled says nothing for the others.
        let is_one = may && !is_alternative(store, mem, *r) && !is_enabled(store, mem, *r);
        is_one.then(|| title(store, mem, *r)).flatten()
    })
}

fn title(store: &Store, mem: &Mem, r: Ref<Node>) -> Option<String> {
    let title = said(store, mem, r, "title")?;
    let title = text::whole(store, mem, title).to_string();
    (!title.is_empty()).then_some(title)
}

/// HTML §4.6.8.23 Link type "stylesheet": whether the link names a sheet that is to be loaded.
fn is_sheet(interpreter: &Interpreter<'_>, mem: &Mem, r: Ref<Node>) -> bool {
    let of = |name| word(interpreter.store, mem, r, name);
    let rel = match mem.get(r).is_a(Kind::Element) {
        true => of("rel").unwrap_or_default(),
        false if mem.get(r).name() != QName::plain(interpreter.store.name("xml-stylesheet")) => {
            return false;
        }
        false => "stylesheet".to_owned(),
    };
    let has = |of: &str| rel.split_ascii_whitespace().any(|word| word == of);
    has("stylesheet")
        && of("disabled").is_none()
        && is_css(of("type"))
        && of("href").is_some_and(|href| !href.is_empty())
}

fn is_css(kind: Option<String>) -> bool {
    kind.is_none_or(|kind| kind.is_empty() || kind == "text/css")
}

/// The attribute's value in lower case.
fn word(store: &Store, mem: &Mem, r: Ref<Node>, name: &str) -> Option<String> {
    let value = said(store, mem, r, name)?;
    let text = text::whole(store, mem, value).to_string();
    Some(text.trim_ascii().to_ascii_lowercase())
}

/// Whether the `media` of a link or a style element holds.
pub fn applies(interpreter: &Interpreter<'_>, mem: &Mem, r: Ref<Node>) -> bool {
    let store = interpreter.store;
    let Some(media) = said(store, mem, r, "media") else {
        return true;
    };
    let text = text::whole(store, mem, media);
    let media = tokenized(&text, |text| Media::read(store, text, 0..text.end()));
    media.matches(&media::machine(window::sizes(interpreter, mem)))
}

/// What a link asks for that is read ahead, and how: one whose `media` does not hold is asked for behind it, as in Chrome 159.
pub fn ahead(interpreter: &Interpreter<'_>, mem: &Mem, r: Ref<Node>) -> Option<(Value, How)> {
    let store = interpreter.store;
    let is_one = is_sheet(interpreter, mem, r) && applies(interpreter, mem, r);
    let is_one = is_one && !is_alternative(interpreter.store, mem, r);
    let href = attributes::get(mem, r, QName::plain(store.name("href"))).filter(|_| is_one)?;
    let how = How::of_element(word(store, mem, r, "crossorigin").as_deref());
    Some((href, how))
}

/// Whether a change of what is around the node, or of one of its attributes, may load a sheet.
pub fn may_load(mem: &Mem, r: Ref<Node>) -> bool {
    let node = mem.get(r);
    node.is_a(Kind::Element) && is_link(mem, r)
}

/// The attributes whose change has a link load its sheet again.
pub fn changed(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>, name: QName) {
    let names = ["rel", "href", "type", "disabled", "crossorigin"];
    let is = |of: &&str| QName::plain(interpreter.store.name(of)) == name;
    if !may_load(mem, r) {
        return;
    }
    let store: &Store = interpreter.store;
    let is_on = is(&"disabled") && said(store, mem, r, "disabled").is_none();
    if is_on && !is_enabled(store, mem, r) {
        let key = platform::own_name(store, ENABLED);
        platform::keep(interpreter, mem, r, key, Value::TRUE);
    }
    if names.iter().any(is) && is_connected(mem, r) {
        loads(interpreter, mem, r, [false, true]);
    }
}

/// "Fetch and process the linked resource" of a link element that is connected. `by_parser`: the parser made it, so scripts that the
/// parser meets behind it wait for its sheet.
pub fn load(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>, by_parser: bool) {
    loads(interpreter, mem, r, [by_parser, false]);
}

/// The own name under which a link has the request whose sheet holds until the one that was asked for behind it is answered.
const BEFORE: &str = "sheet before";

/// `stands`: it stood there already, so that its sheet holds as long as the other one is on its way.
fn loads(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Node>,
    [by_parser, stands]: [bool; 2],
) {
    if mem.get(r).owner() != window::document(interpreter, mem) {
        return;
    }
    let key = thread(interpreter).request;
    let mut before = Value::NULL;
    let is_one = is_sheet(interpreter, mem, r);
    if let Some(old) = interpreter.own_name(mem, r, key) {
        let store: &Store = interpreter.store;
        let old = request(old.value);
        if stands && is_one {
            before = match mem.get(old).answer {
                Value::HOLE => held_before(store, mem, r).map_or(Value::NULL, request::value),
                Value::FALSE => Value::NULL,
                _ => request::value(old),
            };
        }
        let is_out = mem.get(old).answer == Value::HOLE;
        if is_out {
            request::cancel(interpreter, mem, old);
        }
        if imports::leaves(interpreter, mem, old) || is_out {
            goes(interpreter, mem, old);
        }
        if before == Value::NULL {
            // What came for the element before holds no longer.
            mem.edit(old).answer = Value::FALSE;
            stylesheet::forget(store, mem, r);
        }
        Changes::note(mem, r);
        let key = platform::own_name(store, BEFORE);
        platform::keep(interpreter, mem, r, key, before);
    }
    if !is_one {
        return;
    }
    let store: &Store = interpreter.store;
    let href = said(store, mem, r, "href");
    let how = How::of_element(word(store, mem, r, "crossorigin").as_deref());
    let is_aside = is_alternative(interpreter.store, mem, r);
    let blocks = by_parser && !is_aside && applies(interpreter, mem, r);
    let purpose = purpose(interpreter, mem, blocks);
    let href = href.expect("it names a sheet");
    let Some(new) = request::ask_for(interpreter, mem, purpose, r, href, how) else {
        return script::fail(interpreter, mem, r);
    };

    waits(interpreter, mem, new);
    platform::keep(interpreter, mem, r, key, request::value(new));
    if mem.get(r).is_a(Kind::Element) {
        mem.edit(r).set_flag(flag::ASKED_SHEET, true);
    }
    if !request::at_once(interpreter, mem, new) && !request::is_known(interpreter, mem, new) {
        halts(interpreter, mem, new);
    }
    if how == How::of_element(None) {
        let address = text::whole(store, mem, mem.get(new).address).to_string();
        imports::list(interpreter, mem, &address, new);
    }
}

fn held_before(store: &Store, mem: &Mem, r: Ref<Node>) -> Option<Ref<Request>> {
    let kept = property::kept(store, mem, r, platform::own_name(store, BEFORE))?;
    (kept != Value::NULL).then(|| request(kept))
}

/// The document waits for the sheet of this request, with its load event and, for one of the parser's, with its scripts.
pub fn waits(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Request>) {
    let (all, purpose) = (tasks::of(interpreter, mem), mem.get(r).purpose());
    mem.edit(all).sheet_begins(purpose);
}

/// That of a sheet that an element is there for, by whether scripts of the parser wait for it.
pub fn purpose(interpreter: &Interpreter<'_>, mem: &Mem, blocks: bool) -> Use {
    let document = window::document(interpreter, mem);
    match blocks {
        false => Use::Style,
        true if document::body(mem, document).is_none() => Use::RenderBlockingStyle,
        true => Use::BlockingStyle,
    }
}

/// Behind a sheet that stands in the body, and does not come at once, the parser reads nothing until no script would wait: HTML §4.2.7
/// "Interactions of styling and scripting" has the scripts alone wait, and Chrome 159 the parser too, which the page sees in a timer
/// meanwhile and in the event of the sheet, which comes before what follows.
///
/// Residual: what `document.write` writes behind such a sheet is read at once. The diff that lets a parser rest inside a write ends that;
/// until then a script finds elements there that Chrome has not made yet.
pub fn halts(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Request>) {
    if mem.get(r).purpose() == Use::BlockingStyle {
        let all = tasks::of(interpreter, mem);
        mem.edit(all).halts = 1;
    }
}

/// It does no longer.
pub fn goes(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Request>) {
    let (all, purpose) = (tasks::of(interpreter, mem), mem.get(r).purpose());
    mem.edit(all).sheet_ends(purpose);
}

/// The sheet is there with all that it imports, or is not to come: scripts run again, and the load event waits until the element has heard.
/// A parser that waits itself goes on behind that event too.
pub fn holds_no_script(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Request>) {
    let (all, purpose) = (tasks::of(interpreter, mem), mem.get(r).purpose());
    if purpose != Use::Style && mem.get(all).halts == 0 {
        mem.edit(all).sheet_ends(purpose);
        mem.edit(all).sheet_begins(Use::Style);
        mem.edit(r).set_purpose(Use::Style);
    }
}

/// The request of a link was answered: the sheet holds from now on, and the element hears of it in a task.
pub fn answered(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Request>, answer: Value) {
    let sheet = match answer {
        Value::NULL => Value::NULL,
        reply => {
            let reply = body::of(reply);
            if body::is_taken(mem, reply) {
                // css-syntax-3 §3.2 "environment encoding": that of the sheet that imports it, or of the document.
                let by = mem.get(r).by.some().map(|by| mem.get(by).answer);
                let by = by.and_then(|by| by.as_handle::<{ tag::STATE }, Row>());
                let around = match by {
                    Some(sheet) => encoding(mem, sheet),
                    None => request::encoding_for(interpreter, mem, r),
                };
                let store = interpreter.store;
                let (mut text, of) =
                    body::text_of(store, mem, reply, sniffed::Kind::Css, Some(around));
                if !is_text_css(interpreter, mem, r, reply) {
                    // One of another type is there for Chrome 159, and is empty.
                    text = Value::name(Name::EMPTY.0);
                }
                let address = body::address(store, mem, reply);
                let is_far = Value::boolean(body::is_opaque(mem, reply));
                let cells = [text, address, Value::int(of.number().into()), is_far];
                let sheet = List::default().extend(mem, cells);
                Row::value(Row::of(mem, sheet))
            } else {
                Value::NULL
            }
        }
    };
    let of = mem.edit(r);
    of.answer = sheet;
    let (element, is_own) = (of.element, of.purpose() != Use::Import);
    if is_own {
        // It has another sheet than the one until now.
        stylesheet::forget(interpreter.store, mem, element);
    }
    Changes::note(mem, element);
}

/// Whether the reply is a style sheet by its type: in quirks mode one of the document's own origin is, whatever it says.
fn is_text_css(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Request>,
    reply: Ref<body::Response>,
) -> bool {
    let (store, headers) = (interpreter.store, body::headers(mem, reply));
    let kind = crate::headers::Headers::get(store, mem, headers, "content-type");
    let kind = kind.map_or(String::new(), |kind| {
        text::whole(store, mem, kind).to_string()
    });
    let kind = kind.split(';').next().unwrap_or("").trim_ascii();
    if kind.is_empty() || kind.eq_ignore_ascii_case("text/css") {
        return true;
    }
    let document = mem.get(mem.get(r).element).owner();
    let address = text::whole(store, mem, mem.get(r).address).to_string();
    let origin = text::whole(store, mem, window::origin(interpreter, mem)).to_string();
    let rest = address.strip_prefix(&*origin);
    // A service worker may have answered with one of another.
    mem.get(document).has(flag::QUIRKS)
        && !body::is_opaque(mem, reply)
        && rest.is_some_and(|rest| rest.starts_with('/'))
}

/// Whether its text is a sheet.
pub fn is_style(mem: &Mem, r: Ref<Node>) -> bool {
    is_owner(mem, r) && !is_link(mem, r)
}

/// Whether the element may have a sheet. Of links it is those that asked for one: a page may have hundreds for its scripts.
pub fn is_owner(mem: &Mem, r: Ref<Node>) -> bool {
    let node = mem.get(r);
    if !node.is_a(Kind::Element) {
        return is_instruction(mem, r);
    }
    match node.name() {
        name if name == QName::html(Name::LINK) => node.has(flag::ASKED_SHEET),
        name => [QName::html(Name::STYLE), QName::svg(Name::STYLE)].contains(&name),
    }
}

/// The elements of a document or a shadow root that have or may have a sheet, in the order of the tree.
pub fn owners(mem: &Mem, scope: Ref<Node>) -> Vec<Ref<Node>> {
    let next = |at: &Ref<Node>| node::after(mem, scope, *at).map(|(next, _)| next);
    let all = std::iter::successors(Some(scope), next);
    all.filter(|r| is_owner(mem, *r)).collect()
}

/// The same as a script asks for them, one after the other as a rule: a document remembers which may be some while its tree is the same. A link
/// becomes one without a change of that.
pub fn owners_again(mem: &mut Mem, scope: Ref<Node>) -> Vec<Ref<Node>> {
    if !mem.get(scope).is_a(Kind::Document) {
        return owners(mem, scope);
    }
    let all = keyed::listed(mem, scope, keyed::OWNERS, |mem| {
        let next = |at: &Ref<Node>| node::after(mem, scope, *at).map(|(next, _)| next);
        let is_link = |r: Ref<Node>| mem.get(r).name() == QName::html(Name::LINK);
        let may_be =
            |r: &Ref<Node>| is_owner(mem, *r) || mem.get(*r).is_a(Kind::Element) && is_link(*r);
        std::iter::successors(Some(scope), next)
            .filter(may_be)
            .collect()
    });
    all.into_iter().filter(|r| is_owner(mem, *r)).collect()
}

/// The text of the sheet that the element has, what its addresses are relative to and the number of its encoding, both holes for those of
/// the document, and whether it is of another origin that lets no script read it. None where it has none, or none yet.
pub fn own(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>) -> Option<[Value; 4]> {
    let store: &Store = interpreter.store;
    if !is_link(mem, r) {
        let is_one = is_css(word(store, mem, r, "type"));
        let is_one = is_one && node::refused(mem, r, Name::EMPTY).is_none();
        let text = is_one.then(|| script::child_text(store, mem, r).ok());
        return Some([text.flatten()?, Value::HOLE, Value::HOLE, Value::FALSE]);
    }
    let key = thread(interpreter).request;
    let kept = interpreter.own_name(mem, r, key)?;
    let own = request(kept.value);
    let asked = match mem.get(own).answer {
        Value::HOLE => held_before(store, mem, r)?,
        _ => own,
    };
    let asked = mem.get(asked);
    if asked.answer == Value::NULL {
        // One that nobody gave, or that a policy blocked, is there for Chrome 159, and is empty.
        let encoding = Value::int(Encoding::UTF_8.number().into());
        let empty = Value::name(Name::EMPTY.0);
        return Some([empty, asked.address, encoding, Value::FALSE]);
    }
    let sheet = asked.answer.as_handle::<{ tag::STATE }, Row>()?;
    let cells = *mem.get(sheet).cells;
    Some([0, 1, 2, 3].map(|i| cells.get(mem, i).expect("what `answered` put there")))
}

/// The encoding of a sheet that came, by its `Row`.
pub fn encoding(mem: &Mem, sheet: Ref<Row>) -> Encoding {
    let number = mem.get(sheet).cells.get(mem, 2);
    of_number(number.expect("what `answered` put there"))
}

fn of_number(v: Value) -> Encoding {
    Encoding::of_number(v.as_int().expect("a number of an encoding") as u8)
}

/// The address that a link's sheet was asked for by, which is all that a script learns of where it is.
pub fn asked(interpreter: &mut Interpreter<'_>, mem: &Mem, r: Ref<Node>) -> Option<Value> {
    let key = thread(interpreter).request;
    let kept = property::kept(interpreter.store, mem, r, key)?;
    Some(mem.get(request(kept)).address)
}

/// Where the imports of an element's sheet begin. `address`, `encoding`: those of `own`.
pub fn from(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Node>,
    [address, encoding]: [Value; 2],
) -> imports::From<'static> {
    let store: &Store = interpreter.store;
    let key = thread(interpreter).request;
    let by = interpreter
        .own_name(mem, r, key)
        .filter(|_| is_link(mem, r))
        .map(|kept| request(kept.value));
    let document = mem.get(r).owner();
    let (base, encoding) = match address {
        Value::HOLE => (
            address::base_of(interpreter, mem, document),
            node::encoding(mem, document),
        ),
        address => (address, of_number(encoding)),
    };
    let of = |v| text::whole(store, mem, v).to_string();
    imports::From {
        texts: &[],
        quirks: false,
        base: Base::of(&of(base), encoding).map(Arc::new),
        address: by.map(|by| of(mem.get(by).address)),
        by: by.unwrap_or(Ref::NONE),
    }
}

/// What a text says as a sheet, read once by a thread.
pub fn parsed(interpreter: &mut Interpreter<'_>, text: &Text, quirks: bool) -> Arc<Sheet> {
    let store: &Store = interpreter.store;
    let read = &mut thread(interpreter).sheets.sheets;
    if read.len() >= SHEETS {
        read.clear();
    }
    read.entry((Sought(text.clone()), quirks))
        .or_insert_with_key(|(text, quirks)| Arc::new(whole(store, &text.0, *quirks)))
        .clone()
}

fn browsers(interpreter: &mut Interpreter<'_>) -> Arc<Sheet> {
    let store: &Store = interpreter.store;
    let own = &mut thread(interpreter).sheets.own;
    own.get_or_insert_with(|| renderer_css::browser_sheet::read(store))
        .clone()
}

/// cssom-1 §6.2 "final CSS style sheets" of a document or a shadow root, but for those that are disabled and those whose media do not
/// hold, behind the browser's own, and all elements that may have one.
///
/// Residual: the media of a sheet that a script made are not asked.
///
fn sheets(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    scope: Ref<Node>,
    base: Option<&Arc<Base>>,
    Known {
        owners,
        given: known,
    }: Known,
) -> Sheets {
    let store: &Store = interpreter.store;
    let document = match mem.get(scope).is_a(Kind::Document) {
        true => scope,
        false => mem.get(scope).owner(),
    };
    let quirks = mem.get(document).has(flag::QUIRKS);
    let browser = browsers(interpreter);
    let mut used = vec![Used::whole(Origin::Browser, browser, None)];
    let machine = media::machine(window::sizes(interpreter, mem));
    let (mut alone, mut given) = (0, Vec::new());
    let owners = owners.unwrap_or_else(|| self::owners(mem, scope));
    let is_document = scope == document;
    let preferred = match is_document {
        true => preferred(interpreter, mem, &owners),
        false => None,
    };
    for r in &owners {
        // Of a shadow tree no sheet has a title.
        let is_other = is_document
            && !is_enabled(store, mem, *r)
            && match title(store, mem, *r) {
                None => is_alternative(interpreter.store, mem, *r),
                title => title != preferred,
            };
        if is_other {
            continue;
        }
        if let Some(own) = known.get(r) {
            used.extend(own.iter().cloned());
            given.push((*r, own.clone()));
            continue;
        }
        let Some([text, address, encoding, _]) =
            own(interpreter, mem, *r).filter(|_| applies(interpreter, mem, *r))
        else {
            continue;
        };
        let object = stylesheet::kept(store, mem, *r, text);
        if object.is_some_and(|object| stylesheet::is_disabled(mem, object)) {
            continue;
        }
        let pieces = object.and_then(|object| stylesheet::pieces(store, mem, object));
        let texts = pieces.unwrap_or_else(|| vec![text::whole(store, mem, text)]);
        let from = imports::From {
            texts: &texts,
            quirks,
            ..from(interpreter, mem, *r, [address, encoding])
        };
        let whole = imports::follow(interpreter, mem, from, &machine, (None, &mut alone));
        let has_imports = |used: &Used| !used.sheet.imports.is_empty();
        if !whole.used.iter().any(has_imports) {
            given.push((*r, whole.used.iter().cloned().collect()));
        }
        used.extend(whole.used);
    }
    let Adopted {
        sheets, registered, ..
    } = Adopted::of(store, mem, scope);
    for r in sheets {
        if stylesheet::is_disabled(mem, r) {
            continue;
        }
        let [text, address] = stylesheet::source(mem, r);
        let pieces = stylesheet::pieces(store, mem, r);
        let texts = pieces.unwrap_or_else(|| vec![text::whole(store, mem, text)]);
        // Its imports are left out.
        let base = match address {
            Value::HOLE => base.cloned(),
            address => {
                let address = text::whole(store, mem, address).to_string();
                Base::of(&address, node::encoding(mem, document)).map(Arc::new)
            }
        };
        for text in texts {
            let sheet = parsed(interpreter, &text, false);
            used.push(Used::whole(Origin::Author, sheet, base.clone()));
        }
    }
    // css-properties-values-api-1 §2: what a script registers goes before each `@property`, whose last one counts.
    for of in registered.chunks(css::CELLS) {
        let sheet = css::sheet_of(interpreter, mem, of);
        used.push(Used::whole(Origin::Author, sheet, None));
    }
    Sheets {
        used,
        owners,
        given,
    }
}

fn whole(store: &Store, text: &Text, quirks: bool) -> Sheet {
    let (mut reader, work) = (Reader::new(quirks), &mut Work::new(u32::MAX));
    let sheet = match text {
        Text::Latin1(units) => reader.step(&units[..], store, work),
        Text::Units(units) => reader.step(&units[..], store, work),
    };
    match sheet {
        Poll::Ready(sheet) => sheet,
        Poll::Pending => panic!("a text of 2^32 units"),
    }
}

/// What a world has of the styles of its documents: those that were asked last, or, where they are made again from none, what they were.
#[derive(Clone)]
enum Of {
    /// With what as many hold as worlds have these styles: who asks a style holds that as well, and is no world.
    Now(Arc<Styled>, Arc<()>),
    Before(Arc<Past>),
}

/// The derived answer of a world: each document that a window shows and that was asked has one.
struct All(Vec<(Ref<Node>, Of)>);

/// Takes them all out, so that what only this world has is taken over and not copied.
fn taken(mem: &mut Mem) -> Vec<(Ref<Node>, Of)> {
    let all = mem.derived::<All>();
    mem.forget_derived();
    let all = all.map(|all| Arc::try_unwrap(all).map_or_else(|all| all.0.clone(), |all| all.0));
    all.unwrap_or_default()
}

/// Each canvas of these trees and of the shadow trees in them that is not among all yet.
fn canvases_in(store: &Store, mem: &Mem, mut open: Vec<Ref<Node>>, all: &mut Vec<Ref<Node>>) {
    let name = QName::html(store.name("canvas"));
    while let Some(root) = open.pop() {
        let next = |at: &Ref<Node>| node::after(mem, root, *at).map(|next| next.0);
        for r in std::iter::successors(Some(root), next) {
            if mem.get(r).name() == name && !all.contains(&r) {
                all.push(r);
            }
            open.extend(node::shadow(mem, r).some());
        }
    }
}

/// The styles are made again, by what the path has for an answer then.
pub fn forget(mem: &mut Mem) {
    let mut all = taken(mem);
    for (_, of) in &mut all {
        if let Of::Now(old, _) = of {
            let past = held(&old.resolver).past();
            *of = Of::Before(Arc::new(past));
        }
    }
    mem.keep_derived(Arc::new(All(all)));
}

/// What a park of the world has beside it: for each document that has styles how they stand to those of the last style change event.
#[derive(Clone, Default, Debug)]
pub struct Beside(pub Vec<(Ref<Node>, Stands)>);

/// Whether the path is between two pieces of the layout of a document: a park lets go of the boxes that are made, so it waits for the last.
pub fn is_between(mem: &Mem) -> bool {
    let all = mem.derived::<All>();
    let mut all = all.iter().flat_map(|all| &all.0);
    all.any(|(document, of)| match of {
        Of::Now(styled, _) => mem.stands(*document) && styled.boxes.is_between(),
        Of::Before(_) => false,
    })
}

/// Asked before the world is parked, which it changes nothing of.
pub fn beside(interpreter: &mut Interpreter<'_>, mem: &mut Mem) -> Beside {
    let all = mem.derived::<All>();
    let all = all.iter().flat_map(|all| &all.0).map(|(of, _)| *of);
    let all = all.filter(|of| mem.stands(*of) && window::showing(mem, *of).is_some());
    let all: Vec<Ref<Node>> = all.collect();
    let of = |document: Ref<Node>| {
        let stands = frames::within_that_of(interpreter, mem, document, |interpreter, mem| {
            mem.without_trace(|mem| {
                let styled = styled(interpreter, mem);
                let answers = Answers::new(interpreter.store, mem);
                let (resolver, mut maker) = (held(&styled.resolver).clone(), held(&styled.maker));
                let of = styled.matching(&answers);
                let mut stands = resolver.stands(&mut maker, &styled.scopes, of, document);
                if answers.settled().is_ok() {
                    stands.pending.clear();
                }
                stands
            })
        });
        (document, stands)
    };
    Beside(all.into_iter().map(of).collect())
}

/// The same once the world of the park runs, before anything goes on in it.
pub fn back(interpreter: &mut Interpreter<'_>, mem: &mut Mem, beside: &Beside) {
    // One of a window that is gone may have been collected with it.
    let there = beside.0.iter().filter(|(of, _)| mem.stands(*of));
    let there: Vec<_> = there.collect();
    for (document, stands) in there {
        frames::within_that_of(interpreter, mem, *document, |interpreter, mem| {
            let styled = styled(interpreter, mem);
            let answers = Answers::new(interpreter.store, mem);
            let (mut resolver, mut maker) = (held(&styled.resolver), held(&styled.maker));
            let of = styled.matching(&answers);
            resolver.stand_again(&mut maker, &styled.scopes, of, *document, stands);
        });
    }
}

/// The styles of the page's document as it is now.
pub fn styled(interpreter: &mut Interpreter<'_>, mem: &mut Mem) -> Arc<Styled> {
    let document = window::document(interpreter, mem);
    let seen = Changes::count(mem, document);
    let sizes = window::sizes(interpreter, mem);
    let is_now = |old: &Arc<Styled>| (old.seen, old.sizes) == (seen, sizes) && !old.fonts.is_old();
    if let Some(all) = mem.derived::<All>()
        && let Some((_, Of::Now(old, _))) = all.0.iter().find(|(of, _)| *of == document)
        && is_now(old)
    {
        return old.clone();
    }
    let adopted = Adopted::of(interpreter.store, mem, document);
    let mut all = taken(mem);
    all.retain(|(of, what)| {
        let is_staged = matches!(what, Of::Now(of, _) if of.is_staged);
        mem.stands(*of) && (is_staged || window::showing(mem, *of).is_some())
    });
    let own = all.iter().position(|(of, _)| *of == document);
    let (old, mut before) = match own.map(|own| all.swap_remove(own).1) {
        Some(Of::Now(old, _)) => (Some(old), None),
        Some(Of::Before(past)) => (None, Some(past)),
        None => (None, None),
    };
    let sound = old
        .as_ref()
        .filter(|old| old.sizes == sizes && !old.boxes.took_examples());
    let told = sound.map(|old| Changes::told(mem, document, old.seen));
    let mut changed = told.is_some().then(Vec::new);
    // Apart those of which no more is another than their own style.
    let (mut restyled, mut animated, mut pointed) = (Vec::new(), Vec::new(), Vec::new());
    for (r, what) in told.into_iter().flatten() {
        let others = changed.get_or_insert_default();
        match what {
            Change::Style => restyled.push(r),
            Change::Animated => animated.push(r),
            Change::Pointed => pointed.push(r),
            _ => others.push((r, what)),
        }
    }
    let tree = Changes::of_tree(mem, document);
    // The other trees may be gone, and have others in their places.
    let is_styled = changed.as_ref().is_some_and(Vec::is_empty);
    let ids = old.as_ref().filter(|old| old.tree == tree || is_styled);
    let canvases = match (&old, &changed) {
        _ if ids.is_some() => ids.expect("it is there").canvases.clone(),
        (Some(old), Some(changed)) => Arc::new(old.canvases_since(interpreter.store, mem, changed)),
        _ => Arc::default(),
    };
    let ids = ids.map_or(Ids::default(), |old| held(&old.ids).of(document));
    let base = address::base_of(interpreter, mem, document);
    let base = text::whole(interpreter.store, mem, base).to_string();
    // Nothing in a sheet goes by the fragment, which a page may change often.
    let base = base.split('#').next().expect("a first part");
    let base = Base::of(base, node::encoding(mem, document));
    let is_quirky = mem.get(document).has(flag::QUIRKS);
    let schemes = scheme::of_page(interpreter.store, mem, document, sizes.prefers_dark);
    let faces = fonts::of_page(interpreter, mem);
    let fonts = fonts_of(interpreter, &faces);
    // Those that may go on under other rules.
    let near = changed.as_ref().zip(old.as_ref()).filter(|(_, old)| {
        old.base.as_deref() == base.as_ref()
            && old.is_quirky == is_quirky
            && old.schemes == schemes
            && old.fonts == fonts
            && !held(&old.resolver).is_full()
    });
    let stand = near.filter(|(changed, old)| {
        old.adopted == adopted
            && !old.has_other_sheets(mem, None, (&old.owners, &old.adopted.sheets), changed)
    });
    let (rules, maker, base, owners, given) = match stand {
        Some((_, old)) => (
            old.rules.clone(),
            old.maker.clone(),
            old.base.clone(),
            old.owners.clone(),
            old.given.clone(),
        ),
        None => {
            let base = base.map(Arc::new);
            let known = near.map(|(changed, old)| old.known(mem, changed));
            let known = known.unwrap_or_default();
            let sheets = sheets(interpreter, mem, document, base.as_ref(), known);
            let environment = Environment {
                viewport: sizes.viewport(),
                zoom: sizes.zoom,
                scale: sizes.scale,
                quirks: is_quirky,
                base: base.clone(),
                fonts: fonts.clone(),
                schemes,
                ..Environment::default()
            };
            let near = near.map(|(_, old)| &**old);
            let (rules, maker) = set(interpreter, &sheets.used, environment, (sizes, near));
            (
                rules,
                maker,
                base,
                sheets.owners.into(),
                sheets.given.into(),
            )
        }
    };
    let by = near.filter(|(_, old)| !Arc::ptr_eq(&old.rules, &rules));
    let by = by.map(|(_, old)| rules.since(&old.rules));
    let is_kept = near.is_some() && by.as_ref().is_none_or(Option::is_some);
    let by = by.flatten();
    let old = match old {
        Some(old) if is_kept => Some(old),
        Some(old) => {
            before = Some(Arc::new(held(&old.resolver).past()));
            None
        }
        None => None,
    };
    let mut trees = match node::has_shadows(mem, document) {
        true => {
            let from = (document, base.as_ref());
            let old = changed.as_deref().zip(old.as_deref());
            within(interpreter, mem, from, sizes, old)
        }
        false => Vec::new(),
    };
    let files = svg_files::documents(interpreter, mem);
    let files = files
        .into_iter()
        .map(|root| of_file(interpreter, mem, root, sizes));
    trees.extend(files.collect::<Vec<_>>());
    let layouts = &mut thread(interpreter).sheets.layouts;
    // Each text is another where its face is.
    let kept = old.as_ref().filter(|old| old.faces == faces);
    let boxes = Making::new(layouts, kept.map(|old| &old.boxes));
    let mut scopes = match &old {
        Some(old) => {
            let mut scopes = old.scopes.clone();
            scopes.exchange(rules.clone());
            scopes
        }
        None => Scopes::new(rules.clone()),
    };
    let mut others = Vec::new();
    if let Some(browser) = &thread(interpreter).sheets.browser {
        let is_there = |root| trees.iter().any(|of| of.root == root);
        scopes.keep(is_there);
        for of in &trees {
            if let Some(renewed) = scopes.put(of.root, browser, &of.rules) {
                others.push((of.root, renewed));
            }
        }
    }
    let mut arrows = old
        .as_ref()
        .map_or(Vec::new(), |old| held(&old.arrows).clone());
    let resolver = match changed.zip(old) {
        Some((mut changed, old)) => {
            let states = States {
                store: interpreter.store,
                mem,
            };
            if old.tree != tree {
                let others = suggestions::turned(states, &mut arrows);
                changed.extend(others.into_iter().map(|r| (r, Change::State)));
            }
            let mut resolver = match Arc::try_unwrap(old) {
                Ok(old) => old
                    .resolver
                    .into_inner()
                    .unwrap_or_else(PoisonError::into_inner),
                Err(old) => held(&old.resolver).clone(),
            };
            if scopes.asks(interpreter.store.name("style")) {
                changed.extend(restyled.drain(..).map(|r| (r, Change::Style)));
            }
            resolver.changed(changed.into_iter().map(|(r, _)| r));
            resolver.restyled(restyled.into_iter().chain(animated));
            resolver.pointed((interpreter.store, mem), &scopes, document, pointed);
            if let Some(by) = &by {
                resolver.exchange(mem, &scopes, document, by);
            }
            for (root, renewed) in others {
                resolver.restyles(mem, root, renewed);
            }
            resolver
        }
        None => {
            let mut new = Resolver::new(mem.heap(), interpreter.store);
            new.set_past(before);
            new
        }
    };
    let new = Arc::new(Styled {
        document,
        is_staged: false,
        sizes,
        seen,
        rules,
        scopes,
        trees,
        maker,
        resolver: Mutex::new(resolver),
        boxes,
        base,
        is_quirky,
        schemes,
        owners,
        given,
        faces,
        fonts,
        adopted,
        tree,
        ids: Mutex::new(ids),
        canvases,
        arrows: Mutex::new(arrows),
    });
    all.push((document, Of::Now(new.clone(), Arc::default())));
    mem.keep_derived(Arc::new(All(all)));
    new
}

/// The same as `styled`, which this is, for who makes the style of an element that had none or takes what a change moved. Worlds share the styles from a
/// fork on, and what is made and taken there says which animations begin, so one that is not alone with them goes on with its own: else that
/// went by what other paths did before.
pub fn alone(interpreter: &mut Interpreter<'_>, mem: &mut Mem, styled: Arc<Styled>) -> Arc<Styled> {
    let mut all = taken(mem);
    let of = all.iter_mut().find(|(of, _)| *of == styled.document);
    let Some((_, Of::Now(own, held_by))) = of else {
        unreachable!("the world has these styles");
    };
    debug_assert!(Arc::ptr_eq(own, &styled), "they are those of now");
    if Arc::strong_count(held_by) > 1 {
        *own = Arc::new(styled.apart(&mut thread(interpreter).sheets.layouts));
        *held_by = Arc::default();
    }
    let own = own.clone();
    mem.keep_derived(Arc::new(All(all)));
    own
}

/// The window of a document that nobody sees: CreateStagingDocumentForMarkupSanitization, which tells markup nothing of the real one.
const STAGE: [u32; 2] = [800, 600];

/// The styles of a document that no window shows, by its own sheets alone, as what is pasted has them where it is read: see
/// `editing::sanitized`. Nothing is asked for that a sheet names.
pub fn staged(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    document: Ref<Node>,
) -> Arc<Styled> {
    let seen = Changes::count(mem, document);
    if let Some(all) = mem.derived::<All>()
        && let Some((_, Of::Now(old, _))) = all.0.iter().find(|(of, _)| *of == document)
        && old.seen == seen
    {
        return old.clone();
    }
    let sizes = Window {
        view: STAGE,
        bounds: Bounds {
            at: [0; 2],
            size: STAGE,
        },
        screen: STAGE,
        ..Window::default()
    };
    let is_quirky = mem.get(document).has(flag::QUIRKS);
    let schemes = scheme::of_page(interpreter.store, mem, document, false);
    let faces = Arc::<PageFaces>::default();
    let fonts = fonts_of(interpreter, &faces);
    let sheets = sheets(interpreter, mem, document, None, Known::default());
    let environment = Environment {
        viewport: sizes.viewport(),
        zoom: sizes.zoom,
        scale: sizes.scale,
        quirks: is_quirky,
        fonts: fonts.clone(),
        schemes,
        ..Environment::default()
    };
    let (rules, maker) = set(interpreter, &sheets.used, environment, (sizes, None));
    let boxes = Making::new(&mut thread(interpreter).sheets.layouts, None);
    let resolver = Resolver::new(mem.heap(), interpreter.store);
    let new = Arc::new(Styled {
        document,
        is_staged: true,
        sizes,
        seen,
        scopes: Scopes::new(rules.clone()),
        rules,
        trees: Vec::new(),
        maker,
        resolver: Mutex::new(resolver),
        boxes,
        base: None,
        is_quirky,
        schemes,
        owners: sheets.owners.into(),
        given: sheets.given.into(),
        faces,
        fonts,
        adopted: Adopted::of(interpreter.store, mem, document),
        tree: Changes::of_tree(mem, document),
        ids: Mutex::new(Ids::default()),
        canvases: Arc::default(),
        arrows: Mutex::default(),
    });
    let mut all = taken(mem);
    all.retain(|(of, _)| *of != document);
    all.push((document, Of::Now(new.clone(), Arc::default())));
    mem.keep_derived(Arc::new(All(all)));
    new
}

/// Has the rules of the browser alone ready, behind which those of a tree stand.
fn make_browsers(interpreter: &mut Interpreter<'_>, sizes: Window) {
    if thread(interpreter).sheets.browser.is_none() {
        let sheet = browsers(interpreter);
        let used = Used::whole(Origin::Browser, sheet, None);
        let rules = Rules::new(&[used], &media::machine(sizes));
        thread(interpreter).sheets.browser = Some(Arc::new(rules));
    }
}

/// The rules of the document of a file that `use` elements name: see `svg_files`.
fn of_file(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    root: Ref<Node>,
    sizes: Window,
) -> Within {
    make_browsers(interpreter, sizes);
    let address = text::whole(interpreter.store, mem, node::address(mem, root)).to_string();
    let base = Base::of(&address, node::encoding(mem, root)).map(Arc::new);
    let Sheets {
        mut used, owners, ..
    } = sheets(interpreter, mem, root, base.as_ref(), Known::default());
    used.remove(0);
    Within {
        root,
        rules: tree_rules(interpreter, used, sizes),
        owners: owners.into(),
        adopted: Adopted::of(interpreter.store, mem, root),
    }
}

/// The shadow trees that are connected to the document, with the sheets of each. `old`: what was there before these nodes changed.
fn within(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    (document, base): (Ref<Node>, Option<&Arc<Base>>),
    sizes: Window,
    old: Option<(&[Changed], &Styled)>,
) -> Vec<Within> {
    make_browsers(interpreter, sizes);
    // Each root with what is known of it.
    let mut all: Vec<(Ref<Node>, Option<Within>)> = Vec::new();
    let mut open = match old {
        None => vec![document],
        Some((changed, old)) => {
            let kept = old.trees.iter();
            let kept = kept.filter(|of| mem.stands(of.root));
            // Those of files are `of_file`'s.
            let kept = kept.filter(|of| !mem.get(of.root).is_a(Kind::Document));
            let kept = kept.filter(|of| is_connected(mem, mem.get(of.root).host()));
            for of in kept {
                let known = (&of.owners[..], &of.adopted.sheets[..]);
                let is_same = !old.has_other_sheets(mem, Some(of.root), known, changed)
                    && of.adopted == Adopted::of(interpreter.store, mem, of.root);
                all.push((of.root, is_same.then(|| of.clone())));
            }
            changed.iter().map(|(r, _)| *r).collect()
        }
    };
    while let Some(at) = open.pop() {
        let root = node::shadow(mem, at)
            .some()
            .filter(|_| is_connected(mem, at));
        if let Some(root) = root.filter(|root| !all.iter().any(|(known, _)| known == root)) {
            all.push((root, None));
            open.push(root);
        }
        // What had a style stood there before.
        let stood = |r: &Ref<Node>| old.is_some_and(|(_, old)| held(&old.resolver).has(*r));
        open.extend(node::children(mem, at).filter(|r| !stood(r)));
    }
    let made = |(root, known): (Ref<Node>, Option<Within>)| {
        known.unwrap_or_else(|| {
            let Sheets {
                mut used, owners, ..
            } = sheets(interpreter, mem, root, base, Known::default());
            used.remove(0);
            Within {
                root,
                rules: tree_rules(interpreter, used, sizes),
                owners: owners.into(),
                adopted: Adopted::of(interpreter.store, mem, root),
            }
        })
    };
    all.into_iter().map(made).collect()
}

fn place(used: &Used) -> Place {
    let base = used.base.clone();
    let sheet = Arc::as_ptr(&used.sheet) as usize;
    (
        sheet,
        base,
        used.rules.clone(),
        used.layers.clone(),
        used.from,
    )
}

/// The rules of the sheets of a shadow tree, which many trees may share.
fn tree_rules(interpreter: &mut Interpreter<'_>, used: Vec<Used>, window: Window) -> Arc<Rules> {
    let trees = &mut thread(interpreter).sheets.trees;
    if trees.len() >= TREES {
        trees.clear();
    }
    let places: Vec<Place> = used.iter().map(place).collect();
    let made = || Arc::new(Rules::new(&used, &media::machine(window)));
    trees
        .entry((places, window.view, window.zoom.to_bits()))
        .or_insert_with(made)
        .clone()
}

/// How many sets of a page's own faces are kept.
const FONTS: usize = 1 << 8;

fn fonts_of(interpreter: &mut Interpreter<'_>, faces: &Arc<PageFaces>) -> Arc<Fonts> {
    let all = &mut thread(interpreter).sheets.fonts;
    if all.len() >= FONTS && !all.contains_key(faces) {
        all.clear();
    }
    all.entry(faces.clone()).or_default().clone()
}

/// Measures the fonts by whose units the document has values, by which its styles are made again. Whether they are there: one that is not is
/// asked for.
pub fn measures(interpreter: &mut Interpreter<'_>, styled: &Styled) -> There {
    let asked = match styled.fonts.is_old() {
        true => Vec::new(),
        false => styled.fonts.asked(),
    };
    if asked.is_empty() {
        return There::Yes;
    }
    let store: &Store = interpreter.store;
    let initial = held(&styled.maker).initial().clone();
    let of = thread(interpreter);
    let (mut found, mut there) = (Vec::new(), There::Yes);
    for face in asked {
        let style = TextStyle::with_face(store, &initial, &face, &styled.faces);
        let shares = match &mut of.faces {
            None => Shares::default(),
            Some(faces) => match faces.there(&style, &[]) {
                There::Yes => faces
                    .first(&style)
                    .map_or_else(Shares::default, |of| shares(&of)),
                There::Never => Shares::default(),
                There::Comes => {
                    there = There::Comes;
                    continue;
                }
            },
        };
        found.push((face, shares));
    }
    if !found.is_empty() {
        let new = Arc::new(styled.fonts.with(found));
        of.sheets.fonts.insert(styled.faces.clone(), new);
    }
    there
}

/// css-values-4 §6.1.1, of its size: a font that has no such character or measure is as one that says nothing.
fn shares(face: &Face) -> Shares {
    let metrics = face.metrics();
    let of = |units: f32| f64::from(units / metrics.units_per_em);
    let wide = |c: char| {
        face.glyph(c).map(|glyph| Wide {
            units: face.advance(glyph).max(0.0) as u32,
            per_em: metrics.units_per_em as u32,
        })
    };
    let default = Shares::default();
    Shares {
        ex: metrics.x_height.map_or(default.ex, of),
        cap: of(metrics.cap_height.unwrap_or(metrics.ascent)),
        ch: wide('0').unwrap_or(default.ch),
        ic: wide('\u{6C34}').unwrap_or(default.ic),
    }
}

/// The rules of some sheets for a document, which begin with the browser's, and what makes styles of them: what did for those before, where they are for the same page and
/// differ by selectors alone, so that a style that says the same is the same.
fn set(
    interpreter: &mut Interpreter<'_>,
    used: &[Used],
    environment: Environment,
    (sizes, near): (Window, Option<&Styled>),
) -> (Arc<Rules>, Arc<Mutex<Maker>>) {
    make_browsers(interpreter, sizes);
    let sheets: Vec<_> = used.iter().map(place).collect();
    let store = interpreter.store;
    let read = &mut thread(interpreter).sheets;
    let before = match (near, &read.browser) {
        (Some(near), _) => &near.rules,
        (None, browser) => browser.as_ref().expect("they were just made"),
    };
    // What a path is charged goes by the rows that its rules lie in, so those of another that lie otherwise are not the same.
    let rows = Rules::rows_after(before, used);
    let sets = &mut read.sets;
    let is = |set: &Set| {
        set.sheets == sheets
            && set.environment == environment
            && set.rules.rows().eq(rows.iter().copied())
    };
    let set = match sets.iter().position(is) {
        Some(at) => sets.remove(at),
        None => {
            sets.truncate(SETS - 1);
            let rules = Arc::new(Rules::after(before, used, &media::machine(sizes)));
            let near = near.filter(|old| rules.since(&old.rules).is_some());
            let maker = near.map(|old| old.maker.clone()).unwrap_or_else(|| {
                let new = Maker::new(store, &rules, environment.clone());
                Arc::new(Mutex::new(new))
            });
            Set {
                sheets,
                environment,
                rules,
                maker,
            }
        }
    };
    let found = (set.rules.clone(), set.maker.clone());
    sets.insert(0, set);
    found
}

impl Styled {
    fn apart(&self, layouts: &mut Option<Arc<Mutex<Layouts>>>) -> Styled {
        Styled {
            document: self.document,
            is_staged: self.is_staged,
            seen: self.seen,
            rules: self.rules.clone(),
            scopes: self.scopes.clone(),
            trees: self.trees.clone(),
            maker: self.maker.clone(),
            resolver: Mutex::new(held(&self.resolver).clone()),
            boxes: Making::new(layouts, Some(&self.boxes)),
            base: self.base.clone(),
            is_quirky: self.is_quirky,
            schemes: self.schemes,
            sizes: self.sizes,
            owners: self.owners.clone(),
            given: self.given.clone(),
            faces: self.faces.clone(),
            fonts: self.fonts.clone(),
            adopted: self.adopted.clone(),
            tree: self.tree,
            ids: Mutex::new(held(&self.ids).of(self.document)),
            canvases: self.canvases.clone(),
            arrows: Mutex::new(held(&self.arrows).clone()),
        }
    }

    /// Whether the element has a style, be it one that a change reaches.
    pub fn has_style(&self, element: Ref<Node>) -> bool {
        held(&self.resolver).has(element)
    }

    /// A font was measured that it asked for, by which the document has other styles.
    pub fn is_old(&self) -> bool {
        self.fonts.is_old()
    }

    /// It has a value by the units of a font that was not measured.
    pub fn asks_fonts(&self) -> bool {
        !self.fonts.is_old() && !self.fonts.asked().is_empty()
    }

    /// The boxes of a field that names a `datalist` are made, with an arrow or without.
    pub fn has_arrow(&self, field: Ref<Node>, is_one: bool) {
        let mut arrows = held(&self.arrows);
        match arrows.iter_mut().find(|(of, _)| *of == field) {
            Some(of) => of.1 = is_one,
            None => arrows.push((field, is_one)),
        }
    }

    /// The element of an id in the tree of another: `getElementById`.
    pub fn named(&self, answers: &Answers<'_>, near: Ref<Node>, id: &str) -> Option<Ref<Node>> {
        let States { store, mem } = answers.states;
        held(&self.ids).find(store, mem, near, id)
    }

    pub fn canvases(&self, store: &Store, mem: &Mem) -> &[Ref<Node>] {
        self.canvases.get_or_init(|| {
            let mut all = Vec::new();
            canvases_in(store, mem, vec![self.document], &mut all);
            all
        })
    }

    /// Those that there are once these nodes changed, if it was asked for them: one that is new stands in what had no style.
    fn canvases_since(
        &self,
        store: &Store,
        mem: &Mem,
        changed: &[Changed],
    ) -> OnceLock<Vec<Ref<Node>>> {
        let Some(known) = self.canvases.get() else {
            return OnceLock::new();
        };
        let is_there = |r: &Ref<Node>| mem.stands(*r) && is_connected(mem, *r);
        let mut all: Vec<Ref<Node>> = known.iter().copied().filter(is_there).collect();
        let resolver = held(&self.resolver);
        let changed = changed.iter().map(|(r, _)| *r).filter(is_there);
        let new = changed.flat_map(|r| {
            let inside = node::children(mem, r).filter(|r| !resolver.has(*r));
            inside.chain(node::shadow(mem, r).some())
        });
        canvases_in(store, mem, new.collect(), &mut all);
        all.into()
    }

    pub fn document(&self) -> Ref<Node> {
        self.document
    }

    pub fn rules(&self) -> &Rules {
        &self.rules
    }

    /// What is known of the document's sheets still, once these changed.
    fn known(&self, mem: &Mem, changed: &[Changed]) -> Known {
        let all = self.given.iter().filter(|(r, _)| mem.stands(*r));
        let mut all: HashMap<_, _, Seeded> = all.cloned().collect();
        for (r, _) in changed {
            all.remove(r);
            // The text of a style element is one of its children.
            if mem.stands(*r) {
                all.remove(&mem.get(*r).parent());
            }
        }
        Known {
            owners: self.owners_now(mem, changed),
            given: all,
        }
    }

    /// The elements of the document that may have a sheet, where those that came stand behind the others and these as they did, which is seen
    /// without a walk of the document.
    fn owners_now(&self, mem: &Mem, changed: &[Changed]) -> Option<Vec<Ref<Node>>> {
        let is_there = |r: &Ref<Node>| mem.stands(*r) && is_connected(mem, *r);
        let in_document = |r: &Ref<Node>| is_there(r) && shadow::tree_of(mem, *r).is_none();
        let all = self.owners.iter().copied();
        let mut all: Vec<Ref<Node>> = all.filter(in_document).collect();
        let resolver = held(&self.resolver);
        for (r, what) in changed.iter().filter(|(r, _)| in_document(r)) {
            if *what != Change::Tree {
                // The sheet of a link came.
                if is_owner(mem, *r) && !all.contains(r) {
                    all.push(*r);
                }
                continue;
            }
            let mut open = vec![*r];
            while let Some(at) = open.pop() {
                if is_owner(mem, at) && !all.contains(&at) {
                    all.push(at);
                }
                // What had a style stood there before.
                let new = node::children(mem, at).filter(|r| !resolver.has(*r));
                let new: Vec<_> = new.collect();
                open.extend(new.into_iter().rev());
            }
        }
        let is_in_order = |two: &[Ref<Node>]| shadow::precedes(mem, two[0], two[1]);
        all.windows(2).all(is_in_order).then_some(all)
    }

    /// Whether the changes of these nodes may be of a sheet, or of which elements have one, of the document or of the shadow tree of the
    /// root.
    fn has_other_sheets(
        &self,
        mem: &Mem,
        root: Option<Ref<Node>>,
        (owners, adopted): (&[Ref<Node>], &[Ref<Object>]),
        changed: &[Changed],
    ) -> bool {
        // A sheet that a script made says so by the document it was made in.
        if !adopted.is_empty() && changed.iter().any(|(r, _)| *r == self.document) {
            return true;
        }
        let is_of = |r: Ref<Node>| Some(r) == root || shadow::tree_of(mem, r) == root;
        let changed = changed.iter().filter(|(r, _)| is_of(*r));
        let changed: HashMap<Ref<Node>, Change, Seeded> = changed.copied().collect();
        let resolver = held(&self.resolver);
        let is_reached = |r: &Ref<Node>| {
            if !mem.stands(*r) {
                return true;
            }
            // It stands elsewhere only where the children of what it is in are others.
            let mut around = std::iter::successors(Some(*r), |r| mem.get(*r).parent().some());
            let is_moved = around.any(|r| changed.get(&r) == Some(&Change::Tree));
            is_moved || changed.contains_key(r) || !is_connected(mem, *r)
        };
        // An element with a style stood there before, and what is in it.
        let may_have = |r: &Ref<Node>| {
            let mut open = vec![*r];
            while let Some(at) = open.pop() {
                if is_owner(mem, at) {
                    return true;
                }
                open.extend(node::children(mem, at).filter(|r| !resolver.has(*r)));
            }
            false
        };
        let holds = |r: &Ref<Node>| owners.contains(&mem.get(*r).parent());
        owners.iter().any(is_reached) || changed.keys().any(|r| holds(r) || may_have(r))
    }

    /// `Resolver::take_told`, once all changes are followed up.
    pub fn told(&self, answers: &Answers<'_>, work: &mut Work) -> Poll<Option<Told>> {
        let (mut resolver, mut maker) = (held(&self.resolver), held(&self.maker));
        let of = self.matching(answers);
        let step = resolver.follow(&mut maker, &self.scopes, of, work);
        step.map(|()| resolver.take_told())
    }

    /// See `Resolver::resize`, in pixels.
    pub fn resize(&self, element: Ref<Node>, size: Option<containers::Size>) {
        held(&self.resolver).resize(element, size);
    }

    /// See `Resolver::goes_by_size`.
    pub fn goes_by_size(&self, answers: &Answers<'_>, element: Ref<Node>) -> bool {
        self.whole_style(answers, element, None);
        held(&self.resolver).goes_by_size(self.matching(answers), element)
    }

    /// Has what the changes reach made again.
    pub fn follow(&self, answers: &Answers<'_>, work: &mut Work) -> Poll<()> {
        let (mut resolver, mut maker) = (held(&self.resolver), held(&self.maker));
        let of = self.matching(answers);
        resolver.follow(&mut maker, &self.scopes, of, work)
    }

    /// See `Resolver::length`.
    pub fn length(&self, answers: &Answers<'_>, element: Ref<Node>, unit: Unit) -> Option<f64> {
        self.whole_style(answers, element, None);
        let (resolver, maker) = (held(&self.resolver), held(&self.maker));
        resolver.length(&maker, self.matching(answers), element, unit)
    }

    /// See `Maker::custom`.
    pub fn custom(&self, style: &Style, name: Name) -> Computed {
        held(&self.maker).custom(style, name)
    }

    /// See `Maker::is_continuous`.
    pub fn is_continuous(
        &self,
        store: &Store,
        name: Name,
        ends: [&Computed; 2],
        current: &Computed,
    ) -> bool {
        held(&self.maker).is_continuous(store, name, ends, current)
    }

    /// See `Resolver::said`.
    pub fn said(&self, element: Ref<Node>) -> Said {
        held(&self.resolver).said(&self.scopes, element)
    }

    /// See `Resolver::over`.
    pub fn over(&self, answers: &Answers<'_>, r: Ref<Node>, text: Text) -> Option<Arc<Style>> {
        let (resolver, mut maker) = (held(&self.resolver), held(&self.maker));
        resolver.over(&mut maker, &self.scopes, self.matching(answers), r, text)
    }

    /// See `Resolver::moved`.
    pub fn moved(&self, answers: &Answers<'_>, r: Ref<Node>) -> Option<Arc<Style>> {
        let (resolver, mut maker) = (held(&self.resolver), held(&self.maker));
        resolver.moved(&mut maker, &self.scopes, self.matching(answers), r)
    }

    /// The style by the second declarations of what is in something that has the first.
    pub fn nested(&self, store: &Store, [outer, own]: [Text; 2]) -> Arc<Style> {
        let mut maker = held(&self.maker);
        let outer = maker.alone(store, None, None, outer);
        maker.alone(store, Some(&outer), None, own)
    }

    /// That of a part of a control in these states, in a box that has the other style.
    pub fn part(
        &self,
        answers: &Answers<'_>,
        element: Ref<Node>,
        (part, states): (&Part, u16),
        around: &Arc<Style>,
    ) -> Arc<Style> {
        let (resolver, mut maker) = (held(&self.resolver), held(&self.maker));
        let name = part.name.0.with(answers.states.store.name(part.name.1).0);
        let of = self.matching(answers);
        resolver.pseudo_in(
            &mut maker,
            &self.scopes,
            of,
            (element, around),
            (name, states, part.own.as_ref()),
        )
    }

    /// See `Resolver::within`.
    pub fn within(&self, states: States<'_>, element: Option<Ref<Node>>, text: Text) -> Arc<Style> {
        let (resolver, mut maker) = (held(&self.resolver), held(&self.maker));
        resolver.within(&mut maker, (states.store, states.mem), element, text)
    }

    /// Each element that is shown has its style: what there was before has no more use.
    pub fn forget_past(&self) {
        held(&self.resolver).set_past(None);
    }

    pub fn faces(&self) -> &Arc<PageFaces> {
        &self.faces
    }

    pub fn counters(&self) -> &CounterStyles {
        &self.rules.counters
    }

    /// Whether a rule may name an image or has a face.
    pub fn names(&self) -> bool {
        let of = |rules: &Rules| rules.names_images || !rules.faces.is_empty();
        of(&self.rules) || self.trees.iter().any(|tree| of(&tree.rules))
    }

    /// Whether a rule has something move.
    pub fn moves(&self) -> bool {
        self.rules.moves || self.trees.iter().any(|of| of.rules.moves)
    }

    /// See `Resolver::keyframes`.
    pub fn keyframes(
        &self,
        States { store, mem }: States<'_>,
        element: Ref<Node>,
        name: Name,
    ) -> Option<Vec<keyframes::Frame>> {
        held(&self.resolver).keyframes(&self.scopes, (store, mem), element, name)
    }

    pub fn has_moved(&self) -> bool {
        held(&self.resolver).has_moved()
    }

    /// See `Resolver::take_moved`.
    pub fn take_moved(&self, mem: &Mem) -> Vec<Moved> {
        held(&self.resolver).take_moved(mem)
    }

    pub fn put_back(&self, moved: Moved) {
        held(&self.resolver).put_back(moved);
    }

    pub fn animated_in(&self, mem: &Mem, element: Ref<Node>) -> Vec<Moved> {
        held(&self.resolver).animated_in(mem, element)
    }

    /// Whether an element is in the document, and none that it is in, nor itself, is `display: none`, but for those of `staying`. One that
    /// is so by an animation of its own alone counts as shown: that would end itself.
    pub fn is_shown(
        &self,
        States { store, mem }: States<'_>,
        element: Ref<Node>,
        staying: &[Ref<Node>],
    ) -> bool {
        let resolver = held(&self.resolver);
        let mut own = std::iter::successors(Some(element), |r| shadow::around(store, mem, *r));
        let is_none = |r: Ref<Node>| {
            let is_none = |style: &Arc<Style>| match r == element {
                true => motion::is_none(style),
                false => motion::hides(store, mem, r, style),
            };
            resolver.shown(r).is_some_and(is_none)
                && (r != element || resolver.plain(r).is_some_and(is_none))
                && !staying.contains(&r)
        };
        is_connected(mem, element) && !own.any(is_none)
    }

    fn matching<'a>(&self, answers: &'a Answers<'_>) -> Matching<'a> {
        static NONE: OnceLock<Selectors> = OnceLock::new();
        let States { store, mem } = answers.states;
        Matching {
            store,
            mem,
            selectors: NONE.get_or_init(Selectors::default),
            sheet: 0,
            elements: answers,
            host: Ref::NONE,
            scope: Ref::NONE,
            html: node::is_html_document(mem, self.document),
            quirks: self.is_quirky,
        }
    }

    /// The style of an element of the document, or of a pseudo-element of it. `answers`: what the path says of unknown attributes.
    pub fn style(
        &self,
        answers: &Answers<'_>,
        element: Ref<Node>,
        pseudo: Option<Pseudo>,
        work: &mut Work,
    ) -> Poll<Arc<Style>> {
        let of = self.matching(answers);
        let (mut resolver, mut maker) = (held(&self.resolver), held(&self.maker));
        let style = resolver.style(&mut maker, &self.scopes, of, element, work);
        match pseudo {
            Some(pseudo) if style.is_ready() => {
                Poll::Ready(resolver.pseudo(&mut maker, &self.scopes, of, element, (pseudo, 0)))
            }
            _ => style,
        }
    }

    /// css-pseudo-4 §3.5 Cascading and Per-Element Highlight Styles: the style of the `::selection` of an element that has its own, with whether a
    /// rule about it says the colour of the text and that of the ground. None where none is about it.
    pub fn selection(
        &self,
        answers: &Answers<'_>,
        element: Ref<Node>,
    ) -> Option<(Arc<Style>, [bool; 2])> {
        let (resolver, mut maker) = (held(&self.resolver), held(&self.maker));
        let name = Pseudo::Selection;
        if !resolver.has_pseudo(element, name) {
            return None;
        }
        let said = resolver.declares(&self.scopes, element, name, ["color", "background-color"]);
        let of = self.matching(answers);
        let style = resolver.pseudo(&mut maker, &self.scopes, of, element, (name, 0));
        Some((style, said))
    }

    /// Whether a rule is about this pseudo-element of an element that has its style.
    pub fn has_pseudo(&self, element: Ref<Node>, pseudo: Pseudo) -> bool {
        held(&self.resolver).has_pseudo(element, pseudo)
    }

    /// The style of it in these of `pseudo::state`, if a rule is about it then.
    pub fn pseudo_in(
        &self,
        answers: &Answers<'_>,
        element: Ref<Node>,
        (pseudo, states): (Pseudo, u16),
    ) -> Option<Arc<Style>> {
        let (resolver, mut maker) = (held(&self.resolver), held(&self.maker));
        if !resolver.has_pseudo_in(element, pseudo, states) {
            return None;
        }
        let of = self.matching(answers);
        let around = resolver.shown(element).expect("the element's style");
        let name = ((pseudo, 0), states, None);
        Some(resolver.pseudo_in(&mut maker, &self.scopes, of, (element, around), name))
    }

    /// Whether a rule declares the `content` of this pseudo-element of an element that has its style.
    pub fn has_content(&self, element: Ref<Node>, pseudo: Pseudo) -> bool {
        held(&self.resolver).has_content(&self.scopes, element, pseudo)
    }

    /// The style of that, whose text is in an element that has the other style.
    pub fn letter(
        &self,
        answers: &Answers<'_>,
        element: Ref<Node>,
        around: &Arc<Style>,
    ) -> Arc<Style> {
        let (resolver, mut maker) = (held(&self.resolver), held(&self.maker));
        let (of, name) = (self.matching(answers), ((Pseudo::FirstLetter, 0), 0, None));
        resolver.pseudo_in(&mut maker, &self.scopes, of, (element, around), name)
    }

    /// See `Resolver::within`.
    pub fn style_in(
        &self,
        answers: &Answers<'_>,
        element: Ref<Node>,
        around: &Arc<Style>,
    ) -> Arc<Style> {
        self.whole_style(answers, element, None);
        let (resolver, mut maker) = (held(&self.resolver), held(&self.maker));
        resolver.copied(
            &mut maker,
            &self.scopes,
            self.matching(answers),
            element,
            around,
        )
    }

    /// `style` in one go.
    pub fn whole_style(
        &self,
        answers: &Answers<'_>,
        element: Ref<Node>,
        pseudo: Option<Pseudo>,
    ) -> Arc<Style> {
        loop {
            let work = &mut Work::new(u32::MAX);
            if let Poll::Ready(style) = self.style(answers, element, pseudo, work) {
                return style;
            }
        }
    }
}
