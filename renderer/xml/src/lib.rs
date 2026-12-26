//! HTML §14.2 Parsing XML documents, as Chrome 159 does it: with the crate `xml`, whose grammar this is, and Blink's XMLDocumentParserRs
//! above it. A document that is not well formed has what came before the fault, behind a page that says so.
//!
//! Residual. Not covered: a document that runs scripts, as one that is navigated to does; a fragment (HTML §14.4 Parsing XML fragments);
//! and where an unknown in the text goes, which is read as the text that it held. The next diffs build: a rest at the end of a script
//! element, as `renderer_html::Rest::Script`; the namespaces of a context element; and texts cut from the source. Absence shows as: a gap
//! that says "the markup of an XML document", and a path that does not know what of a document came from the attacker.
#![forbid(unsafe_code)]

mod declaration;
mod doctype;
mod lexer;
mod reader;
mod tag;
mod tree;

use crate::lexer::{Lexer, Position, State as Lexing};
use crate::reader::{Buffer, Reader, Seen, State, Written};
use renderer_base::Work;
use renderer_dom::Node;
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
    /// The input so far is read: more of it goes on, or `Parser::close`.
    Input,
    /// The tree is whole.
    Done,
}

pub const KINDS: &[Kind] = &[Kind::of::<Parser>()];

/// The numbers and the short texts of a reader that rests, in the order of `Step::load`.
const NUMBERS: usize = 19;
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
        gap: u32,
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
    }
}

/// How `Parser::is_done` says that the text was not well formed.
const WRONG: u8 = 2;

/// How many units of the input a step has at hand.
const WINDOW: usize = 1024;

impl Parser {
    /// A parser of a whole document, which has no input yet and in which no script runs.
    pub fn new(mem: &mut Mem, document: Ref<Node>) -> Ref<Parser> {
        let (r, new) = mem.make::<Parser>(0);
        (new.document, new.current) = (document, document);
        (new.leaf_text, new.buffer, new.queue) = (Value::HOLE, Value::HOLE, Value::HOLE);
        (new.source, new.laying) = (Value::HOLE, Value::HOLE);
        r
    }

    /// Adds `text` to the end of the input.
    pub fn feed(mem: &mut Mem, r: Ref<Parser>, text: Value) {
        debug_assert!(mem.get(r).is_closed == 0, "input behind the input's end");
        let coming = mem.get(r).coming.push(mem, text);
        mem.edit(r).coming = coming;
    }

    /// No more input comes.
    pub fn close(mem: &mut Mem, r: Ref<Parser>) {
        mem.edit(r).is_closed = 1;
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
            if (self.mem.get(r).next, at, units[0]) == (1, 0, 0xFEFF) {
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
        }
    }
}

fn load<'a>(store: &'a Store, mem: &'a mut Mem, r: Ref<Parser>) -> Reader<'a> {
    let of = mem.get(r);
    let n =
        std::array::from_fn::<u32, NUMBERS, _>(|at| of.numbers.get(mem, at as u32).unwrap_or(0));
    let texts = of.texts;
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
        state: State::of(n[12] as u8),
        back: State::of(n[13] as u8),
        seen: Seen::of(n[14] as u8),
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
        attributes: of.attributes,
        open: of.open,
        spaces: of.spaces,
        entities: of.entities,
        defaults: of.defaults,
        document: of.document,
        current: of.current,
        leaf: of.leaf,
        leaf_text: of.leaf_text,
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
}
