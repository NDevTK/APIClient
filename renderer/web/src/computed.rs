//! cssom-1 §7.2 Extensions to the Window Interface: getComputedStyle(), whose object says at each use what the element's style is then.
//!
//! Residual. Not covered: the tracks of a grid and the box of a pseudo-element, for which the computed value is said and a gap; the pseudo-elements
//! that are named by an argument; a charge or a question for a member of the object that goes by the style alone and finds a change; and what
//! Object.getOwnPropertyDescriptor() says of the size of a box whose face is not there yet. The next diffs build: each of the boxes with its
//! layout; the names in `Resolver::pseudo`; the styles in `box_ready`; and a [[GetOwnProperty]] of an exotic object as a machine. Absence shows
//! as: `width` that is `auto`, `::highlight(a)` without a style, and a page that turns a class and reads a colour in a loop taking far longer
//! than its work.

use crate::animation::{self, css};
use crate::frames;
use crate::given::Given;
use crate::member::{Built, steps, thread};
use crate::select::Answers;
use crate::sheets::{self, Styled};
use crate::state::States;
use crate::tree::is_connected;
use crate::{boxes, platform, style, window};
use renderer_base::Work;
use renderer_css::block::Of;
use renderer_css::pseudo::{Element as Pseudo, group};
use renderer_css::resolved::{self, Resolved, Used};
use renderer_css::style::Style;
use renderer_dom::node::{Changes, Node};
use renderer_dom::raised;
use renderer_dom::{Tree, shadow};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{Early, Next, Step};
use renderer_js::need;
use renderer_js::object::{Object, ObjectValue, Row};
use renderer_js::store::Store;
use renderer_js::text;
use renderer_layout::lines::There;
use std::sync::Arc;

pub const WINDOW: &[Built] = &[steps("getComputedStyle", 1, get)];

/// What a computed style is of: the element, and a pseudo-element of it, or one that there is not.
#[derive(Clone, Copy)]
pub struct Subject {
    element: Ref<Node>,
    pseudo: Option<Option<Pseudo>>,
}

impl Subject {
    fn is_backdrop(self) -> bool {
        self.pseudo == Some(Some(Pseudo::Backdrop))
    }

    pub fn of(element: Ref<Node>) -> Subject {
        Subject {
            element,
            pseudo: None,
        }
    }
}

/// §7.2 step 3: what the second argument names. A name without a colon is that of an older one, or none and the element is meant.
fn pseudo(name: &str) -> Option<Option<Pseudo>> {
    let old = ["before", "after", "first-line", "first-letter"];
    let name = name.to_ascii_lowercase();
    match name.strip_prefix("::") {
        Some(name) => match Pseudo::named(name, false) {
            // As in Chrome 159 a part of a control has no style that is said, but by its name in a standard: the element is meant.
            Some(part) if part.name() != name => None,
            other => Some(other),
        },
        None => {
            let word = name.strip_prefix(':').unwrap_or(&name);
            match old.contains(&word) {
                true => Some(Pseudo::named(word, false)),
                false => name.starts_with(':').then_some(None),
            }
        }
    }
}

/// The work of one step, which the question paid for: see `Work::rest`.
const PIECE: u32 = 1 << 15;
/// What a change costs behind which a style is asked for: whom it reaches, and their styles.
const CHANGE: u64 = 16;

/// Has the style of an element of the page's document made, or what the machine is to do before it asks again.
pub fn ready(s: &mut Step<'_, '_>, element: Ref<Node>) -> Early<Arc<Styled>> {
    frames::measures(s)?;
    animation::tick(s.interpreter, s.mem);
    let document = window::document(s.interpreter, s.mem);
    let mut styled = sheets::styled(s.interpreter, s.mem);
    if !styled.has_style(element) {
        styled = sheets::alone(s.interpreter, s.mem, styled);
    }
    if let Some(changes) = Changes::come(s.mem, document, false) {
        s.work.charge(u64::from(changes) * CHANGE);
    }
    let answers = Answers::new(s.interpreter.store, s.mem);
    let style = styled.style(&answers, element, None, &mut Work::new(PIECE));
    // Behind a question the styles are made again, by what the path has for an answer then.
    if let Err(question) = answers.settled() {
        sheets::forget(s.mem);
        return Err(Next::Ask(question));
    }
    if style.is_pending() {
        s.work.rest();
        return Err(Next::More);
    }
    if sheets::measures(s.interpreter, &styled) == There::Comes {
        return Err(Next::Outside);
    }
    if styled.is_old() {
        return Err(Next::More);
    }
    let answers = Answers::new(s.interpreter.store, s.mem);
    let goes_by_size = styled.goes_by_size(&answers, element);
    if !styled.boxes.is_done() && goes_by_size {
        boxes::styles_ready(s)?;
    }
    Ok(css::settled(s.interpreter, s.mem))
}

/// The state of the object: the element, the names of its attributes, and the pseudo-element's text or null.
fn get(s: &mut Step<'_, '_>) -> Next {
    let element = s.given(0).as_object().expect("an element");
    if s.stage() == 0 {
        let document = s.mem.get(element).owner();
        if window::showing(s.mem, document).is_some() && is_connected(s.mem, element) {
            need!(frames::step_in(s, document, |s| ready(s, element)));
        }
        return s.to(1);
    }
    let given = s.given(1);
    let given = if text::is_text(given) {
        given
    } else {
        Value::NULL
    };
    let names = style::names_of_realm(s.interpreter, s.mem);
    let state = List::default().extend(s.mem, [Value::object(element), names, given]);
    let state = Row::value(Row::of(s.mem, state));
    let r = platform::make(s.interpreter, s.mem, Home::CSSStyleDeclaration, state);
    Next::Return(Value::object(r))
}

/// Whether the text of a property waits for the boxes of the element's document, which are not made: it goes by the machine `text_ready` then.
pub fn waits(interpreter: &mut Interpreter<'_>, mem: &mut Mem, subject: Subject, of: Of) -> bool {
    let document = mem.get(subject.element).owner();
    let asks = matches!(of, Of::Property(property) if resolved::asks_for_box(property.name()));
    if !asks || window::showing(mem, document).is_none() || !is_connected(mem, subject.element) {
        return false;
    }
    frames::within_that_of(interpreter, mem, document, |interpreter, mem| {
        let is_top = frames::is_top(interpreter, mem);
        // Without fonts nothing is measured, and nothing comes.
        let has_faces = thread(interpreter).faces.is_some();
        has_faces && !(is_top && sheets::styled(interpreter, mem).boxes.is_done())
    })
}

/// The text of a property once what it goes by is there, or what the machine is to do before it asks again.
pub fn text_ready(s: &mut Step<'_, '_>, subject: Subject, of: Of) -> Early<Value> {
    if waits(s.interpreter, s.mem, subject, of) {
        let document = s.mem.get(subject.element).owner();
        frames::step_in(s, document, boxes::ready)?;
    }
    Ok(text(s.interpreter, s.mem, subject, of))
}

/// Whose style the object is, or none for that of a style attribute.
pub fn subject(store: &Store, mem: &Mem, r: Ref<Object>) -> Option<Subject> {
    let cells = *mem.get(Row::at(platform::state(mem, r))).cells;
    let given = cells.get(mem, 2).filter(|given| *given != Value::HOLE)?;
    let element = cells.get(mem, 0).and_then(ObjectValue::as_object);
    Some(Subject {
        element: element.expect("a style is an element's"),
        pseudo: match given {
            Value::NULL => None,
            name => pseudo(&text::whole(store, mem, name).to_string()),
        },
    })
}

/// What `ask` finds in the style, or none where there is no style: of an element of no window, and of a pseudo-element that there is not.
fn with<R>(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    of: Subject,
    laid: Option<Option<Used>>,
    ask: impl FnOnce(&mut Asked<'_>) -> R,
) -> Option<R> {
    let Subject { element, pseudo } = of;
    let document = window::document(interpreter, mem);
    debug_assert!(
        mem.get(element).owner() == document
            || window::showing(mem, mem.get(element).owner()).is_none(),
        "a style is asked for in the window of its element"
    );
    let is_shown = mem.get(element).owner() == document
        && is_connected(mem, element)
        && shadow::is_flat(interpreter.store, mem, element);
    if !is_shown || pseudo == Some(None) {
        return None;
    }
    let styled = css::settled_for(interpreter, mem, element);
    let answers = Answers::new(interpreter.store, mem);
    let mut asked = Asked {
        styled: &styled,
        answers: &answers,
        store: interpreter.store,
        subject: of,
        laid,
        gap: None,
    };
    let answer = ask(&mut asked);
    if let Some(gap) = asked.gap {
        boxes::missed(interpreter, gap);
    }
    Some(answer)
}

struct Asked<'a> {
    styled: &'a Styled,
    answers: &'a Answers<'a>,
    store: &'a Store,
    subject: Subject,
    /// Where the boxes of the document are made, what that of the element has.
    laid: Option<Option<Used>>,
    /// What it asked for that is not built.
    gap: Option<&'static str>,
}

impl Asked<'_> {
    fn style_of(&self, element: Ref<Node>, pseudo: Option<Pseudo>) -> Arc<Style> {
        self.styled.whole_style(self.answers, element, pseudo)
    }

    fn style(&self) -> Arc<Style> {
        self.style_of(self.subject.element, self.subject.pseudo.flatten())
    }

    /// The styles of the elements around the subject's own box, the nearest first.
    fn around(&self) -> impl Iterator<Item = Arc<Style>> {
        let States { store, mem } = self.answers.states;
        let parent = move |r: Ref<Node>| shadow::around(store, mem, r);
        let Subject { element, pseudo } = self.subject;
        let first = match pseudo {
            Some(_) => Some(element),
            None => parent(element),
        };
        std::iter::successors(first, move |r| parent(*r)).map(|r| self.style_of(r, None))
    }

    fn text(&mut self, name: &str) -> Vec<u16> {
        let style = self.style();
        // A part of a scroll bar has none.
        let is_box = |of: Pseudo| of.groups() & group::SCROLLBAR == 0;
        let mut has_box = resolved::asks_for_box(name)
            && self.subject.pseudo.flatten().is_none_or(is_box)
            && style.makes_box()
            && self.around().all(|style| !style.hides());
        let of = self.subject;
        has_box &= !of.is_backdrop() || raised::is_on_top(self.answers.states.mem, of.element);
        let (mut used, mut in_lines) = (None, false);
        if let Some(found) = self
            .laid
            .take()
            .filter(|_| has_box && (of.pseudo.is_none() || of.is_backdrop()))
        {
            (has_box, in_lines) = (found.is_some(), found.is_none());
            used = found;
        }
        let resolved = Resolved {
            store: self.store,
            style: &style,
            registered: &self.styled.rules().registered,
            is_item: !style.hides()
                && self.around().next().is_some_and(|style| style.blockifies)
                && self.around().all(|style| !style.hides()),
            has_box,
            used,
            in_lines,
        };
        if has_box && resolved.needs_box(name) {
            self.gap = Some("a computed style that says what an element's box has");
        }
        resolved.text(name)
    }
}

/// The text of a property, empty where there is no style.
pub fn text(interpreter: &mut Interpreter<'_>, mem: &mut Mem, subject: Subject, of: Of) -> Value {
    let store = interpreter.store;
    let name = match of {
        Of::Property(property) => property.name().to_owned(),
        Of::Custom(name) => store.text(name).to_string(),
    };
    let document = mem.get(subject.element).owner();
    let units = frames::within_that_of(interpreter, mem, document, |interpreter, mem| {
        let laid = match resolved::asks_for_box(&name) {
            true => boxes::used(interpreter, mem, subject.element, subject.is_backdrop()),
            false => None,
        };
        with(interpreter, mem, subject, laid, |asked| asked.text(&name))
    });
    text::of_units(mem, &units.unwrap_or_default())
}

/// How many properties the style has: each longhand and some shorthands, and behind them the element's custom properties.
pub fn count(interpreter: &mut Interpreter<'_>, mem: &mut Mem, subject: Subject) -> u32 {
    let names = resolved::names().len();
    let custom = |asked: &mut Asked<'_>| asked.style().custom().len();
    let document = mem.get(subject.element).owner();
    let count = frames::within_that_of(interpreter, mem, document, |interpreter, mem| {
        with(interpreter, mem, subject, None, |asked| {
            names + custom(asked)
        })
    });
    count.unwrap_or(0) as u32
}

pub fn item(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    subject: Subject,
    index: u32,
) -> Option<Value> {
    let (store, index) = (interpreter.store, index as usize);
    let document = mem.get(subject.element).owner();
    let ask = |asked: &mut Asked<'_>| {
        let names = resolved::names();
        if let Some(name) = names.get(index) {
            return Some(store.name(name));
        }
        // In the order of their texts. In Chrome 159 it follows from the places of a hash table, and says nothing.
        let mut custom = asked.style().custom();
        custom.sort_by_cached_key(|name| store.text(*name).to_string());
        custom.get(index - names.len()).copied()
    };
    let name = frames::within_that_of(interpreter, mem, document, |interpreter, mem| {
        with(interpreter, mem, subject, None, ask)
    });
    Some(Value::name(name??.0))
}

/// Why no member writes it.
pub fn refusal(store: &Store, of: Option<Of>) -> String {
    let why = "These styles are computed, and therefore";
    let name = match of {
        Some(Of::Property(property)) => property.name().to_owned(),
        Some(Of::Custom(name)) => store.text(name).to_string(),
        None => return format!("{why} read-only."),
    };
    format!("{why} the '{name}' property is read-only.")
}
