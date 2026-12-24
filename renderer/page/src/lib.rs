//! A document that runs: its parser and its scripts in one world, one at a time. What a page is lies in the world's records and
//! on its stack, so it rests anywhere, a fork copies it and any thread goes on with it.
//!
//! Residual: there is one document, its inline scripts and `document.write`. The diff that joins the event loop runs what waits
//! for its turn, and scripts with a `src` are fetched then; until then such a script does nothing, and a page ends with its parser.
#![forbid(unsafe_code)]

mod script;
pub mod source;

use renderer_base::{Text, Work};
use renderer_compile::compiler;
use renderer_dom::{Kind as NodeKind, Node, Tree as _};
use renderer_heap::{Heap, Kind, Ref, Value, World, record};
use renderer_html::{Parser, Place, Start};
use renderer_js::interpret::{self, Interpreter};
use renderer_js::machine;
use renderer_js::store::{Name, Store};
use renderer_js::text;
use renderer_js::unknown::{Path, example};
use renderer_web::markup;
use std::sync::Arc;

record! {
    /// What the world's anchor names, and nothing beside it is held outside of the world.
    pub struct Page = 20 {
        gap: u8,
        /// 1 while the parser reads what the script on top of the stack writes.
        parses: u8,
        /// How many scripts threw what nothing caught.
        thrown: u32,
        path: Ref<Path>,
        document: Ref<Node>,
        parser: Ref<Parser>,
        /// The text a script writes, while the driver that asked for it looks, or a hole.
        written: Value,
    }
}

/// A store of what pages name, with the interfaces of the web.
pub fn store() -> Store {
    Store::with(renderer_web::tables())
}

/// The records of this crate.
pub const KINDS: &[Kind] = &[Kind::of::<Page>()];

/// A heap for pages, of so many bytes at most.
pub fn heap(ceiling: usize) -> Arc<Heap> {
    let kinds = [
        renderer_js::KINDS,
        renderer_dom::KINDS,
        renderer_html::KINDS,
        renderer_web::KINDS,
        KINDS,
    ];
    Heap::new(&kinds.concat(), ceiling)
}

/// Why a page rests.
#[derive(Clone, Debug, PartialEq)]
pub enum Rest {
    /// A script rests, for a reason of its own that ends no script.
    Script(interpret::Rest),
    /// The parser's work is done, or the world is to be traced before its next step.
    Quantum,
    Full,
    /// A script gives a parser this text, for a driver that asked with [`Pages::asks_writes`]: `document.write()` that of the
    /// page, and the member of this name one of a fragment, whose scripts do not run. The parser stands where the text goes, and
    /// gets it when the page goes on.
    Write {
        sink: Name,
        parser: Ref<Parser>,
        text: Value,
    },
    /// The program that an attack brings called `fired` with this.
    Fired(Value),
    /// The parser has read what it has: more of the document goes to [`Parser::feed`], or [`Parser::close`].
    Input,
    Done,
}

/// What a thread needs to run pages, nothing of any one of them.
pub struct Pages<'s> {
    pub store: &'s Store,
    pub interpreter: Interpreter<'s>,
    /// Whether a page rests at each write.
    pub asks_writes: bool,
    /// Whether what a script throws that nothing catches is printed.
    pub prints_errors: bool,
    /// What scripts threw that nothing caught, on whatever path, until the driver takes it.
    pub threw: Vec<String>,
}

impl<'s> Pages<'s> {
    pub fn new(store: &'s Store) -> Pages<'s> {
        Pages {
            store,
            interpreter: Interpreter::new(store),
            asks_writes: false,
            prints_errors: false,
            threw: Vec::new(),
        }
    }

    /// Opens a page in an empty world. `sources`: what `window.name` and the parts of `location` hold, by these names.
    pub fn open(&mut self, world: &mut World, sources: &[(&str, &str)]) {
        let path = self.interpreter.path(&mut world.mem);
        let document = renderer_web::open(&mut self.interpreter, &mut world.mem, sources);
        let parser = Parser::new(
            &mut world.mem,
            Start {
                document,
                scripting: true,
                keeps_mode: false,
                shadow_roots: true,
            },
        );
        let (page, new) = world.mem.make::<Page>(0);
        (new.path, new.document, new.parser) = (path, document, parser);
        world.set_anchor(page);
    }

    /// Where the parser of a [`Rest::Write`] would stand behind this text. Only for a fork that nothing goes on with: scripts in
    /// the text do not run.
    pub fn place_behind(&mut self, world: &mut World, parser: Ref<Parser>, text: Value) -> Place {
        if parser == Self::parser(world) {
            Parser::write(&mut world.mem, parser, text);
        } else {
            Parser::feed(&mut world.mem, parser, text);
        }
        let html = markup::html(&mut self.interpreter);
        loop {
            match html.parse(self.store, &mut world.mem, parser, &mut Work::new(1 << 20)) {
                renderer_html::Rest::Input | renderer_html::Rest::Done => break,
                renderer_html::Rest::Script(_) => Parser::script_ran(&mut world.mem, parser),
                renderer_html::Rest::Quantum | renderer_html::Rest::Full => {}
            }
        }
        Parser::place(&world.mem, parser)
    }

    pub fn path(world: &World) -> Ref<Path> {
        world.mem.get(world.anchor::<Page>()).path
    }

    pub fn parser(world: &World) -> Ref<Parser> {
        world.mem.get(world.anchor::<Page>()).parser
    }

    /// How many scripts threw what nothing caught.
    pub fn thrown(world: &World) -> u32 {
        world.mem.get(world.anchor::<Page>()).thrown
    }

    /// Goes on until the page rests.
    pub fn run(&mut self, world: &mut World, work: &mut Work) -> Rest {
        loop {
            let page = world.anchor::<Page>();
            if world.mem.get(page).written != Value::HOLE {
                let page = world.mem.edit(page);
                page.parses = 1;
                let (parser, text) = (page.parser, std::mem::take(&mut page.written));
                Parser::write(&mut world.mem, parser, text);
            }
            let rest = if world.stack.size() == 0 || world.mem.get(page).parses != 0 {
                self.parse(world, work)
            } else {
                self.script(world, work)
            };
            if let Some(rest) = rest {
                return rest;
            }
        }
    }

    fn script_ran(world: &mut World) {
        let parser = Self::parser(world);
        Parser::script_ran(&mut world.mem, parser);
    }

    fn parses(&self, world: &mut World, yes: bool) {
        let page = world.anchor::<Page>();
        world.mem.edit(page).parses = u8::from(yes);
    }

    /// The parser goes on, with the script that wrote on the stack if one did.
    fn parse(&mut self, world: &mut World, work: &mut Work) -> Option<Rest> {
        let parser = Self::parser(world);
        let html = markup::html(&mut self.interpreter);
        match html.parse(self.store, &mut world.mem, parser, work) {
            renderer_html::Rest::Quantum => Some(Rest::Quantum),
            renderer_html::Rest::Full => Some(Rest::Full),
            renderer_html::Rest::Script(node) => {
                self.start(world, node);
                None
            }
            renderer_html::Rest::Input if world.stack.size() > 0 => {
                // HTML §8.4.3 document.write(): all that was written is read, and the script goes on.
                self.parses(world, false);
                machine::answer(&mut world.stack, Value::UNDEFINED);
                None
            }
            renderer_html::Rest::Input => Some(Rest::Input),
            renderer_html::Rest::Done => Some(Rest::Done),
        }
    }

    /// HTML §4.12.1.1 Processing model, "prepare the script element", for a classic inline one, which runs at once.
    fn start(&mut self, world: &mut World, node: Ref<Node>) {
        if !script::is_classic_inline(self.store, &world.mem, node) {
            return Self::script_ran(world);
        }
        let mem = &mut world.mem;
        let mut source: Vec<u16> = Vec::new();
        let mut child = mem.get(node).first();
        while !child.is_none() {
            if mem.get(child).is_a(NodeKind::Text) {
                source.extend(text::whole(self.store, mem, mem.get(child).data()).units());
            }
            child = mem.get(child).next();
        }
        let source = Text::from_units(&source).to_string();
        match compiler::compile(self.store, &source) {
            Ok(code) => {
                self.parses(world, false);
                let path = Self::path(world);
                self.interpreter
                    .enter(&mut world.mem, &mut world.stack, path, code);
            }
            Err(error) => {
                self.threw.push(format!("SyntaxError: {}", error.reason));
                let page = world.anchor::<Page>();
                world.mem.edit(page).thrown += 1;
                if self.prints_errors {
                    let line = format!("Uncaught {error:?}");
                    self.interpreter.printed.push(line);
                }
                Self::script_ran(world);
            }
        }
    }

    fn script(&mut self, world: &mut World, work: &mut Work) -> Option<Rest> {
        let path = Self::path(world);
        let rest = self
            .interpreter
            .run(&mut world.mem, &mut world.stack, path, work);
        match rest {
            interpret::Rest::Done(_) | interpret::Rest::Thrown(_) => {
                let page = world.anchor::<Page>();
                if let interpret::Rest::Thrown(error) = rest {
                    let what = self.interpreter.show(&world.mem, error);
                    if self.prints_errors {
                        self.interpreter.printed.push(format!("Uncaught {what}"));
                    }
                    self.threw.push(what);
                    world.mem.edit(page).thrown += 1;
                }
                // HTML §8.1.4.3 "clean up after running script": the jobs run before anything else does.
                let (mem, stack) = (&mut world.mem, &mut world.stack);
                if self.interpreter.enter_job(mem, stack, path) {
                    return None;
                }
                Self::script_ran(world);
                None
            }
            interpret::Rest::Host {
                call: Name::WRITE,
                value: Value::HOLE,
                threw,
                ..
            } => {
                // What the script wrote had a script, which has run.
                let page = world.anchor::<Page>();
                world.mem.edit(page).thrown += u32::from(threw);
                Self::script_ran(world);
                self.parses(world, true);
                None
            }
            interpret::Rest::Host {
                call: Name::WRITE,
                value,
                ..
            } => {
                let written = example(&world.mem, value).filter(|v| text::is_text(*v));
                let text = written.expect("document.write() gives its arguments as one text");
                let page = world.anchor::<Page>();
                world.mem.edit(page).written = text;
                let parser = Self::parser(world);
                self.asks_writes.then_some(Rest::Write {
                    sink: Name::WRITE,
                    parser,
                    text,
                })
            }
            interpret::Rest::Host { call, value, .. } => {
                machine::answer(&mut world.stack, Value::UNDEFINED);
                if let Some((parser, text)) = markup::asked(&world.mem, value) {
                    let sink = call;
                    return self
                        .asks_writes
                        .then_some(Rest::Write { sink, parser, text });
                }
                Some(Rest::Fired(value))
            }
            rest => Some(Rest::Script(rest)),
        }
    }
}
