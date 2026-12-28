//! The HTML parser (html.spec.whatwg.org §13.2) as one machine on the renderer's heap. A parser is a record: what it has
//! read, where it stands and the tree it builds are the world's, so it rests between any two units of its input, a fork
//! copies it and a park keeps it.
#![forbid(unsafe_code)]

mod body;
pub mod encoding;
mod entities;
mod foreign;
mod gather;
mod inert;
mod kinds;
mod modes;
mod names;
mod place;
mod state;
mod tokenizer;
mod tree;
mod unit;

pub use place::Place;
pub use state::{Parser, Start};

use gather::Source;
use names::Names;
use renderer_base::{Text, Work};
use renderer_dom::Node;
use renderer_heap::{Heap, Kind, List, Mem, Ref, Value};
use renderer_js::object::tag;
use renderer_js::store::Store;
use renderer_js::text::{self, Laying, PIECE};
use state::{Step, flag};
use std::sync::Arc;

/// What HTML has the entity of this name stand for, which is one that a document of XHTML may use: HTML §14.2 Parsing XML documents.
pub fn entity(name: &str) -> Option<String> {
    let mut found = entities::Match::new();
    let all = name.bytes().chain(*b";").enumerate();
    let is_one = all.fold(true, |is_one, (at, c)| is_one && found.take(at, c));
    (is_one && usize::from(found.length) == name.len() + 1).then(|| found.characters().collect())
}

/// Why a parser rests.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Rest {
    /// The work given is done, or an iframe was made, whose own document comes before what is behind it, or an element that may have
    /// a style sheet, for which the parser may have to wait.
    Quantum,
    /// The world is to be traced before the next step.
    Full,
    /// The input so far is read, up to the insertion point while a script runs: more of it goes on, or `Parser::close`.
    Input,
    /// HTML §13.2.6.4.8, at a script's end tag: this element is to be prepared. The insertion point stands before the next
    /// unit until `Parser::script_ran`, and what `Parser::write` puts there is read by a call to `parse` before that.
    Script(Ref<Node>),
    /// HTML §13.2.6.1 "create an element for a token", of an element that a script defined: its constructor is to run, and
    /// `Html::insert_held` gives the parser what that made.
    Custom,
    /// HTML §13.2.7 The end: the tree is whole.
    Done,
}

/// The records of this crate.
pub const KINDS: &[Kind] = &[Kind::of::<Parser>(), Kind::of::<state::Tree>()];

/// A heap of the records a parser needs.
pub fn heap(ceiling: usize) -> Arc<Heap> {
    Heap::new(
        &[renderer_js::KINDS, renderer_dom::KINDS, KINDS].concat(),
        ceiling,
    )
}

/// What a thread needs to run parsers, nothing of any one of them.
pub struct Html {
    names: Names,
    /// The units at hand of a text that is not the store's.
    window: Vec<u16>,
}

/// Units of a text of script that are at hand at once.
const WINDOW: u32 = 1024;

impl Html {
    pub fn new(store: &Store) -> Html {
        Html {
            names: Names::new(store),
            window: Vec::new(),
        }
    }

    /// A parser of a fragment that goes into `context` (HTML §13.4 Parsing HTML fragments), which has no input yet.
    pub fn fragment(
        &mut self,
        store: &Store,
        mem: &mut Mem,
        context: Ref<Node>,
        start: Start,
    ) -> Ref<Parser> {
        let r = Parser::new(mem, start);
        let mut step = Step::load(store, &mut self.names, mem, r);
        step.context = context;
        step.begin_fragment();
        step.save();
        r
    }

    /// The parser that rested with `Rest::Custom` gets the element, which goes in the place of `Parser::held`.
    pub fn insert_held(&mut self, store: &Store, mem: &mut Mem, r: Ref<Parser>, new: Ref<Node>) {
        let mut step = Step::load(store, &mut self.names, mem, r);
        step.insert_held(new);
        step.save();
    }

    /// Goes on with the parser `r` until it rests.
    pub fn parse(&mut self, store: &Store, mem: &mut Mem, r: Ref<Parser>, work: &mut Work) -> Rest {
        let mut step = Step::load(store, &mut self.names, mem, r);
        let rest = if step.has(flag::DONE) {
            Rest::Done
        } else {
            step.run(&mut self.window, work)
        };
        step.save();
        rest
    }
}

impl Step<'_> {
    fn run(&mut self, window: &mut Vec<u16>, work: &mut Work) -> Rest {
        loop {
            if self.source == Value::HOLE && !self.next_text() {
                self.emit_characters(NOTHING);
                if !self.marks.is_empty() || !self.has(flag::CLOSED) {
                    return Rest::Input;
                }
                self.end();
                work.charge(std::mem::take(&mut self.walked));
                return Rest::Done;
            }
            if !self.lay_flat(work) {
                return Rest::Quantum;
            }
            let (rest, more) = self.read_source(window, work);
            match rest {
                None if more => {}
                None => (self.source, self.base) = (Value::HOLE, 0),
                Some(Rest::Script(script)) => {
                    self.set_insertion_point();
                    return Rest::Script(script);
                }
                Some(rest) => return rest,
            }
        }
    }

    /// Takes the text that comes next, if there is one before the insertion point.
    fn next_text(&mut self) -> bool {
        let behind = self
            .marks
            .len()
            .checked_sub(1)
            .and_then(|i| self.marks.get(self.mem, i));
        if self.ahead.len() > behind.unwrap_or(0) {
            let last = self.ahead.len() - 1;
            self.source = self.ahead.get(self.mem, last).expect("inside the list");
            self.ahead = std::mem::take(&mut self.ahead).cut(self.mem, last);
            return true;
        }
        if behind.is_some() {
            return false;
        }
        let Some(text) = self.coming.get(self.mem, self.next) else {
            (self.coming, self.next) = (List::default(), 0);
            return false;
        };
        self.source = text;
        self.coming.set(self.mem, self.next, Value::HOLE);
        self.next += 1;
        true
    }

    /// Lays the text that is read flat, if it is in pieces. Whether it is.
    fn lay_flat(&mut self, work: &mut Work) -> bool {
        let Some(pieces) = text::in_pieces(self.store, self.mem, self.source) else {
            return true;
        };
        if self.laying == Value::HOLE {
            let laying = text::lay(self.store, self.mem, pieces);
            self.laying = Value::handle::<{ tag::STATE }, _>(laying);
        }
        let laying = self.laying.as_handle::<{ tag::STATE }, Laying>();
        let laying = laying.expect("just made");
        while !work.is_done() {
            match text::lay_next(self.store, self.mem, pieces, laying) {
                Some(units) => work.charge(units.into()),
                None => {
                    self.laying = Value::HOLE;
                    return true;
                }
            }
        }
        false
    }

    /// Reads the text at hand, and whether there is more of it behind what was read.
    fn read_source(&mut self, window: &mut Vec<u16>, work: &mut Work) -> (Option<Rest>, bool) {
        let source = self.source;
        let marked = text::has_parts(self.store, self.mem, source);
        if let Some((name, start, length)) = text::content(self.store, self.mem, source) {
            let store = self.store;
            let part = start as usize..(start + length) as usize;
            let text = Value::name(name.0);
            let rest = match store.text(name) {
                Text::Latin1(bytes) => {
                    let units = &bytes[part];
                    self.read_to_end(
                        Source {
                            text,
                            base: start,
                            units,
                            content: true,
                            marked,
                            length,
                        },
                        work,
                    )
                }
                Text::Units(units) => {
                    let units = &units[part];
                    self.read_to_end(
                        Source {
                            text,
                            base: start,
                            units,
                            content: true,
                            marked,
                            length,
                        },
                        work,
                    )
                }
            };
            return (rest, false);
        }
        let length = text::len(self.store, self.mem, source);
        window.resize((length - self.base).min(WINDOW) as usize, 0);
        for (i, piece) in window.chunks_mut(PIECE).enumerate() {
            let at = self.base + (i * PIECE) as u32;
            text::read(self.store, self.mem, source, at, piece);
        }
        let rest = self.read_to_end(
            Source {
                text: source,
                base: self.base,
                units: &window[..],
                content: false,
                marked,
                length,
            },
            work,
        );
        if rest.is_none() {
            self.base += window.len() as u32;
        }
        (rest, self.base < length)
    }

    fn read_to_end<U: unit::Unit>(
        &mut self,
        source: Source<'_, U>,
        work: &mut Work,
    ) -> Option<Rest> {
        let rest = self.read(source, work);
        if rest.is_none() {
            self.text.spill(self.store, self.mem, source);
            self.part.spill(self.store, self.mem, source);
            self.raw.spill(self.store, self.mem, source);
            self.at = 0;
        }
        rest
    }

    /// HTML §13.2.6.4.8: the insertion point goes before the next unit, so what is left of the text waits behind it.
    fn set_insertion_point(&mut self) {
        let (from, length) = (
            self.base + self.at,
            text::len(self.store, self.mem, self.source),
        );
        if from < length {
            let left = text::cut(self.store, self.mem, self.source, from, length - from);
            self.ahead = std::mem::take(&mut self.ahead).push(self.mem, left);
        }
        (self.source, self.base, self.at) = (Value::HOLE, 0, 0);
        self.marks = std::mem::take(&mut self.marks).push(self.mem, self.ahead.len());
    }
}

/// The source between two texts.
pub(crate) const NOTHING: Source<'static, u8> = Source {
    text: Value::name(0),
    base: 0,
    units: &[],
    content: true,
    marked: false,
    length: 0,
};
