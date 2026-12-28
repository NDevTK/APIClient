//! HTML §14.2 Parsing XML documents, as Chrome 159 does it: with the crate `xml`, whose grammar this is, and Blink's XMLDocumentParserRs
//! above it. A document that is not well formed has what came before the fault, behind a page that says so.
//!
//! Residual. Not covered: where an unknown in the text goes, which is read as the text that it held. The next diff builds texts that are
//! cut from the source. Absence shows as a path that does not know what of a document came from the attacker.
#![forbid(unsafe_code)]

mod declaration;
mod doctype;
mod lexer;
mod place;
mod reader;
mod tag;
mod tree;

use crate::lexer::{Lexer, Position, State as Lexing};
pub use crate::place::Place;
use crate::reader::{Buffer, Reader, Seen, State, Written};
use renderer_base::Work;
use renderer_dom::{Node, Tree};
use renderer_heap::{Kind, List, Mem, Ref, Value, record};
use renderer_js::store::Store;
use renderer_js::text::{self, Laying};

/// Why a parser rests.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Rest {
    /// The work given is done.
    Quantum,
    /// The world is to be traced before the next step.
    Full,
    /// A script element has ended, which is prepared before the parser goes on, as HTML §14.2 has it.
    Script(Ref<Node>),
    /// An element of the name of `Parser::held` is to be made by the constructor that a script defined for it, and `Parser::insert_held`
    /// to be told.
    Custom,
    /// The input so far is read: more of it goes on, or `Parser::close`.
    Input,
    /// The tree is whole.
    Done,
}

pub const KINDS: &[Kind] = &[Kind::of::<Parser>(), Kind::of::<Beside>()];

/// The numbers and the short texts of a reader that rests, in the order of `Step::load`.
const NUMBERS: usize = 19;
const STATE: usize = 12;
const SEEN: usize = 14;
const TEXTS: usize = 10;

record! {
    /// A parser that rests. The fields are those of `Reader`, which says what they are.
    pub struct Parser = 98 {
        is_closed: u8,
        is_done: u8,
        /// How many texts of `coming` were taken, and how much of `source` was read.
        next: u32,
        leaf_text: Value,
        buffer: Value,
        /// The characters that wait before the input.
        queue: Value,
        /// The text at hand, laid flat by `laying` if it was in pieces.
        source: Value,
        laying: Value,
        at: u32,
        /// Whether the document is one of a window, so that its scripts run.
        is_shown: u16,
        /// Whether what is read are the nodes of a part of a document, which stand in the first `current`.
        is_fragment: u16,
        document: Ref<Node>,
        current: Ref<Node>,
        leaf: Ref<Node>,
        numbers: List<u32>,
        /// The short texts.
        texts: List<Value>,
        attributes: List<Value>,
        open: List<Value>,
        spaces: List<Value>,
        entities: List<Value>,
        defaults: List<Value>,
        /// The input that nobody read.
        coming: List<Value>,
        /// See `Parser::take_made`.
        made: List<Value>,
        /// See `Parser::take_ended`.
        ended: List<Value>,
        /// Nothing, or a `Beside`.
        beside: Ref<Beside>,
    }
}

record! {
    /// What few parsers have.
    pub struct Beside = 100 {
        gap: u16,
        gap2: u32,
        /// The element that stands for the custom one that `Rest::Custom` asks for, and where that goes.
        held: Ref<Node>,
        held_into: Ref<Node>,
        /// See `Parser::take_declaration` and `Parser::unbound`.
        declaration: Value,
        unbound: Value,
    }
}

/// How `Parser::is_done` says that the text was not well formed.
const WRONG: u8 = 2;

/// How many units of the input a step has at hand.
const WINDOW: usize = 1024;

impl Parser {
    /// A parser of a whole document, which has no input yet. `is_shown`: whether it is one of a window, so that its scripts run.
    pub fn new(mem: &mut Mem, document: Ref<Node>, is_shown: bool) -> Ref<Parser> {
        let (r, new) = mem.make::<Parser>(0);
        new.is_shown = is_shown.into();
        (new.document, new.current) = (document, document);
        (new.leaf_text, new.buffer, new.queue) = (Value::HOLE, Value::HOLE, Value::HOLE);
        (new.source, new.laying) = (Value::HOLE, Value::HOLE);
        r
    }

    fn beside(mem: &Mem, r: Ref<Parser>) -> Option<&Beside> {
        mem.get(r).beside.some().map(|beside| mem.get(beside))
    }

    /// HTML §14.4 Parsing XML fragments: a parser of what comes into the node `into`, whose document it is for. `spaces` are the names of
    /// the prefixes and namespaces that hold there, one behind the other and the innermost last; the empty name is the default's prefix.
    pub fn fragment(mem: &mut Mem, into: Ref<Node>, spaces: &[Value]) -> Ref<Parser> {
        let document = mem.get(into).owner();
        let r = Parser::new(mem, document, false);
        let spaces = List::default().extend(mem, spaces.iter().copied());
        // No end tag has the name of the element that stands around the text: it has none.
        let none = Value::name(renderer_js::store::Name::EMPTY.0);
        let around = renderer_dom::node::value(into);
        let count = Value::number(spaces.len().into());
        let open = List::default().extend(mem, [around, none, none, none, count]);
        let mut numbers = [0; NUMBERS];
        (numbers[STATE], numbers[SEEN]) = (State::Content as u32, Seen::Element as u32);
        let numbers = List::default().extend(mem, numbers);
        let of = mem.edit(r);
        (of.current, of.is_fragment) = (into, 1);
        (of.spaces, of.open, of.numbers) = (spaces, open, numbers);
        r
    }

    /// The element whose name, attributes and `is` value the custom one is to have.
    pub fn held(mem: &Mem, r: Ref<Parser>) -> Ref<Node> {
        Parser::beside(mem, r).map_or(Ref::NONE, |of| of.held)
    }

    /// The parser that rested with `Rest::Custom` gets the element.
    pub fn insert_held(mem: &mut Mem, r: Ref<Parser>, new: Ref<Node>) {
        let beside = mem.edit(mem.get(r).beside);
        let held = std::mem::replace(&mut beside.held, Ref::NONE);
        let into = std::mem::replace(&mut beside.held_into, Ref::NONE);
        let of = mem.edit(r);
        if of.current == held {
            of.current = new;
        }
        let made = std::mem::take(&mut of.made).push(mem, renderer_dom::node::value(new));
        mem.edit(r).made = made;
        if mem.get(new).parent().is_none() {
            renderer_dom::node::append(mem, into, new);
        }
    }

    /// The XML declaration as a serializer writes it, once it is read. None where there is none, or it was asked for before.
    pub fn take_declaration(mem: &mut Mem, r: Ref<Parser>) -> Option<Value> {
        let of = mem.get(r);
        let is_read = of.numbers.get(mem, SEEN as u32) >= Some(Seen::Declaration as u32);
        let beside = of.beside.some().filter(|_| is_read)?;
        let declaration = &mut mem.edit(beside).declaration;
        Some(std::mem::replace(declaration, Value::HOLE)).filter(|of| *of != Value::HOLE)
    }

    /// What Chrome 159 says of a fragment's attribute whose prefix nothing declares, if that ended it.
    pub fn unbound(mem: &Mem, r: Ref<Parser>) -> Option<Value> {
        let said = Parser::beside(mem, r)?.unbound;
        Some(said).filter(|said| *said != Value::HOLE)
    }

    /// Adds `text` to the end of the input.
    pub fn feed(mem: &mut Mem, r: Ref<Parser>, text: Value) {
        debug_assert!(mem.get(r).is_closed == 0, "input behind the input's end");
        let coming = std::mem::take(&mut mem.edit(r).coming).push(mem, text);
        mem.edit(r).coming = coming;
    }

    /// No more input comes.
    pub fn close(mem: &mut Mem, r: Ref<Parser>) {
        mem.edit(r).is_closed = 1;
    }

    /// Throws away what it has not read, and reads nothing more.
    pub fn stops(mem: &mut Mem, r: Ref<Parser>) {
        let of = mem.edit(r);
        (of.is_closed, of.is_done) = (1, 1);
        (of.coming, of.next) = (List::default(), 0);
        (of.source, of.laying) = (Value::HOLE, Value::HOLE);
    }

    /// The next text of the input, laid flat. Whether there is one, or none where the work is done first.
    fn text(store: &Store, mem: &mut Mem, r: Ref<Parser>, work: &mut Work) -> Option<bool> {
        if mem.get(r).source == Value::HOLE {
            let of = mem.get(r);
            let Some(text) = of.coming.get(mem, of.next) else {
                let of = mem.edit(r);
                (of.coming, of.next) = (List::default(), 0);
                return Some(false);
            };
            let of = mem.edit(r);
            (of.source, of.at) = (text, 0);
            of.next += 1;
        }
        let Some(pieces) = text::in_pieces(store, mem, mem.get(r).source) else {
            return Some(true);
        };
        if mem.get(r).laying == Value::HOLE {
            let laying = text::lay(store, mem, pieces);
            mem.edit(r).laying = Value::handle::<{ renderer_js::object::tag::STATE }, _>(laying);
        }
        let laying = mem.get(r).laying;
        let laying = laying.as_handle::<{ renderer_js::object::tag::STATE }, Laying>();
        let laying = laying.expect("just made");
        while !work.is_done() {
            match text::lay_next(store, mem, pieces, laying) {
                Some(units) => work.charge(units.into()),
                None => {
                    mem.edit(r).laying = Value::HOLE;
                    return Some(true);
                }
            }
        }
        None
    }

    /// The nodes that ask for something or may be more than their name and attributes say, since this was asked
    /// last: `made` of the web's element.rs is for each.
    pub fn take_made(mem: &mut Mem, r: Ref<Parser>) -> Vec<Ref<Node>> {
        let made = *mem.get(r).made;
        if made.is_empty() {
            return Vec::new();
        }
        mem.edit(r).made = List::default();
        let get = |at| made.get(mem, at).map(renderer_dom::node::of_value);
        (0..made.len()).filter_map(get).collect()
    }

    /// The svg elements inside of others that ended since this was asked last, for each of which it rests.
    pub fn take_ended(mem: &mut Mem, r: Ref<Parser>) -> Vec<Ref<Node>> {
        let ended = *mem.get(r).ended;
        if ended.is_empty() {
            return Vec::new();
        }
        mem.edit(r).ended = List::default();
        let get = |at| ended.get(mem, at).map(renderer_dom::node::of_value);
        (0..ended.len()).filter_map(get).collect()
    }

    /// Whether what it read is not well formed.
    pub fn is_wrong(mem: &Mem, r: Ref<Parser>) -> bool {
        mem.get(r).is_done == WRONG
    }

    pub fn document(mem: &Mem, r: Ref<Parser>) -> Ref<Node> {
        mem.get(r).document
    }

    /// Goes on with the parser until it rests.
    pub fn parse(store: &Store, mem: &mut Mem, r: Ref<Parser>, work: &mut Work) -> Rest {
        if mem.get(r).is_done != 0 {
            return Rest::Done;
        }
        let mut reader = load(store, mem, r);
        let rest = reader.goes(r, work);
        let is_done = match rest {
            Rest::Done if reader.is_wrong => WRONG,
            rest => u8::from(rest == Rest::Done),
        };
        save(reader, r);
        mem.edit(r).is_done = is_done;
        rest
    }
}

impl Reader<'_> {
    fn goes(&mut self, r: Ref<Parser>, work: &mut Work) -> Rest {
        let mut units = [0; WINDOW];
        loop {
            // What waits comes before the input.
            if !self.lexer.queue.is_empty()
                && let (_, Some(rest)) = self.reads(&[], work)
            {
                return rest;
            }
            match Parser::text(self.store, self.mem, r, work) {
                None => return Rest::Quantum,
                Some(true) => {}
                Some(false) if self.mem.get(r).is_closed == 0 => return Rest::Input,
                Some(false) => {
                    if let Err(wrong) = self.end() {
                        self.says(&wrong);
                    }
                    return Rest::Done;
                }
            }
            let (source, at) = (self.mem.get(r).source, self.mem.get(r).at);
            let count = text::len(self.store, self.mem, source) - at;
            let count = count.min(WINDOW as u32) as usize;
            if count == 0 {
                self.mem.edit(r).source = Value::HOLE;
                continue;
            }
            text::read(self.store, self.mem, source, at, &mut units[..count]);
            // XML §4.3.3: a byte order mark is no part of the document.
            let is_mark = (self.mem.get(r).next, at, units[0]) == (1, 0, 0xFEFF);
            if is_mark && !self.is_fragment {
                self.mem.edit(r).at = 1;
                continue;
            }
            // A pair whose second half is in the next window is read with that.
            let is_cut = count == WINDOW && (0xD800..0xDC00).contains(&units[count - 1]);
            let (read, rest) = self.reads(&units[..count - usize::from(is_cut)], work);
            self.mem.edit(r).at += read;
            if let Some(rest) = rest {
                return rest;
            }
        }
    }

    /// Reads these units, or the characters that wait where there are none. How many were read, and why it rests if it does.
    fn reads(&mut self, units: &[u16], work: &mut Work) -> (u32, Option<Rest>) {
        let mut read = 0;
        loop {
            work.charge(std::mem::take(&mut self.walked));
            if work.is_done() {
                return (read, Some(Rest::Quantum));
            }
            if self.mem.full() {
                return (read, Some(Rest::Full));
            }
            work.charge(1);
            let c = match self.lexer.waiting() {
                Some(c) => Some(c),
                None => {
                    let rest = &units[read as usize..];
                    let Some(c) = char::decode_utf16(rest.iter().copied()).next() else {
                        return (read, None);
                    };
                    let c = c.unwrap_or(char::REPLACEMENT_CHARACTER);
                    read += if c.len_utf16() == 2 { 2 } else { 1 };
                    self.lexer.reads(c)
                }
            };
            if let Some(c) = c
                && let Err(wrong) = self.takes(c)
            {
                self.says(&wrong);
                return (read, Some(Rest::Done));
            }
            if let Some(rest) = self.stopped.take() {
                return (read, Some(rest));
            }
        }
    }
}

fn load<'a>(store: &'a Store, mem: &'a mut Mem, r: Ref<Parser>) -> Reader<'a> {
    // The reader has the lists until `save` gives them back.
    let of = mem.edit(r);
    let [attributes, open, spaces, entities, defaults, made, ended] = [
        &mut of.attributes,
        &mut of.open,
        &mut of.spaces,
        &mut of.entities,
        &mut of.defaults,
        &mut of.made,
        &mut of.ended,
    ]
    .map(std::mem::take);
    let of = mem.get(r);
    let n =
        std::array::from_fn::<u32, NUMBERS, _>(|at| of.numbers.get(mem, at as u32).unwrap_or(0));
    let texts = *of.texts;
    let string = |at: usize| match texts.get(mem, at as u32) {
        Some(text) => text::whole(store, mem, text).to_string(),
        None => String::new(),
    };
    let position = |at: usize| Position {
        row: n[at],
        column: n[at + 1],
    };
    let written = |at: usize| Written {
        prefix: string(at),
        local: string(at + 1),
    };
    let queue = match of.queue {
        Value::HOLE => String::new(),
        queue => text::whole(store, mem, queue).to_string(),
    };
    let beside = Parser::beside(mem, r)
        .map_or((Ref::NONE, Ref::NONE, Value::HOLE, Value::HOLE), |of| {
            (of.held, of.held_into, of.declaration, of.unbound)
        });
    Reader {
        store,
        lexer: Lexer {
            state: Lexing::of(n[0] as u8),
            back: Lexing::of(n[1] as u8),
            length: n[2] as u8,
            depth: n[3] as u8,
            is_inside: n[4] != 0,
            was_return: n[5] != 0,
            at: position(6),
            head: position(8),
            queue: queue.chars().collect(),
        },
        attribute_at: position(10),
        state: State::of(n[STATE] as u8),
        back: State::of(n[13] as u8),
        seen: Seen::of(n[SEEN] as u8),
        quote: tree::quote_of(n[15]),
        is_eleven: n[16] != 0,
        is_alone: n[17] != 0,
        knows_html: n[18] != 0,
        buffer: Buffer {
            before: Some(of.buffer).filter(|of| *of != Value::HOLE),
            own: String::new(),
        },
        name: string(0),
        reference: string(1),
        target: string(2),
        element: written(3),
        attribute: written(5),
        doctype: [string(7), string(8), string(9)],
        attributes,
        open,
        spaces,
        entities,
        defaults,
        document: of.document,
        current: of.current,
        leaf: of.leaf,
        leaf_text: of.leaf_text,
        is_shown: of.is_shown != 0,
        made,
        ended,
        is_fragment: of.is_fragment != 0,
        held: beside.0,
        held_into: beside.1,
        declaration: beside.2,
        unbound: beside.3,
        stopped: None,
        walked: 0,
        is_wrong: false,
        mem,
    }
}

/// Writes the reader back into its record.
fn save(mut reader: Reader<'_>, r: Ref<Parser>) {
    let texts = [
        &reader.name,
        &reader.reference,
        &reader.target,
        &reader.element.prefix,
        &reader.element.local,
        &reader.attribute.prefix,
        &reader.attribute.local,
        &reader.doctype[0],
        &reader.doctype[1],
        &reader.doctype[2],
    ];
    let texts: [String; TEXTS] = texts.map(String::clone);
    let texts = match texts.iter().all(String::is_empty) {
        true => List::default(),
        false => {
            let texts = texts.map(|of| reader.text(&of));
            List::default().extend(reader.mem, texts)
        }
    };
    let queue: String = reader.lexer.queue.iter().collect();
    let queue = match queue.is_empty() {
        true => Value::HOLE,
        false => reader.text(&queue),
    };
    let buffer = match reader.is_empty() {
        true => Value::HOLE,
        false => reader.take(),
    };
    let lexer = &reader.lexer;
    let numbers: [u32; NUMBERS] = [
        lexer.state as u32,
        lexer.back as u32,
        lexer.length.into(),
        lexer.depth.into(),
        lexer.is_inside.into(),
        lexer.was_return.into(),
        lexer.at.row,
        lexer.at.column,
        lexer.head.row,
        lexer.head.column,
        reader.attribute_at.row,
        reader.attribute_at.column,
        reader.state as u32,
        reader.back as u32,
        reader.seen as u32,
        tree::quote_number(reader.quote),
        reader.is_eleven.into(),
        reader.is_alone.into(),
        reader.knows_html.into(),
    ];
    let numbers = List::default().extend(reader.mem, numbers);
    let of = reader.mem.edit(r);
    of.numbers = numbers;
    (of.texts, of.queue, of.buffer) = (texts, queue, buffer);
    (of.attributes, of.open, of.spaces) = (reader.attributes, reader.open, reader.spaces);
    (of.entities, of.defaults) = (reader.entities, reader.defaults);
    (of.current, of.leaf, of.leaf_text) = (reader.current, reader.leaf, reader.leaf_text);
    (of.made, of.ended) = (reader.made, reader.ended);
    let is_plain =
        reader.held.is_none() && [reader.declaration, reader.unbound] == [Value::HOLE; 2];
    if of.beside.is_none() && !is_plain {
        let beside = reader.mem.make::<Beside>(0).0;
        reader.mem.edit(r).beside = beside;
    }
    if let Some(beside) = reader.mem.get(r).beside.some() {
        let of = reader.mem.edit(beside);
        (of.held, of.held_into) = (reader.held, reader.held_into);
        (of.declaration, of.unbound) = (reader.declaration, reader.unbound);
    }
}
