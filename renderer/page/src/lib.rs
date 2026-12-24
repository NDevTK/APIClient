//! A document that runs: its parser and its scripts in one world, one at a time. What a page is lies in the world's records and
//! on its stack, so it rests anywhere, a fork copies it and any thread goes on with it.
//!
//! Residual: there is one document, its inline scripts and `document.write`. The diff that joins the event loop runs what waits
//! for its turn, and scripts with a `src` are fetched then; until then such a script does nothing, and a page ends with its parser.
#![forbid(unsafe_code)]

pub mod source;

use renderer_base::{Text, Work};
use renderer_compile::compiler;
use renderer_dom::{Kind as NodeKind, Node};
use renderer_heap::{Heap, Kind, Ref, Value, World, record};
use renderer_html::{Html, Parser, Place, Start};
use renderer_js::interpret::{self, Interpreter};
use renderer_js::machine;
use renderer_js::store::{Name, Store};
use renderer_js::text;
use renderer_js::unknown::{Path, example};
use std::sync::Arc;

record! {
    /// What the world's anchor names, and nothing beside it is held outside of the world.
    pub struct Page = 20 {
        /// 1 while the script runs that makes the page's own objects, before the parser begins.
        begins: u8,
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

/// The records of this crate.
pub const KINDS: &[Kind] = &[Kind::of::<Page>()];

/// A heap for pages, of so many bytes at most.
pub fn heap(ceiling: usize) -> Arc<Heap> {
    let kinds = [
        renderer_js::KINDS,
        renderer_dom::KINDS,
        renderer_html::KINDS,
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
    /// A script writes this text into the document, for a driver that asked with [`Pages::asks_writes`]. The parser stands where
    /// the text goes, and gets it when the page goes on.
    Write {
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
    html: Html<'s>,
    /// Whether a page rests at each write.
    pub asks_writes: bool,
}

impl<'s> Pages<'s> {
    pub fn new(store: &'s Store) -> Pages<'s> {
        Pages {
            store,
            interpreter: Interpreter::new(store),
            html: Html::new(store),
            asks_writes: false,
        }
    }

    /// Opens a page in an empty world. `sources`: what `window.name` and the parts of `location` hold, by these names.
    ///
    /// Residual: they are read once, before the first script, since the engine has no getters yet. The diff that binds the
    /// Location interface reads each where a script does; until then a driver that asks for sources sees a read of each on every
    /// page.
    pub fn open(&mut self, world: &mut World, sources: &[(&str, &str)]) {
        let path = self.interpreter.path(&mut world.mem);
        let document = Node::document(&mut world.mem);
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
        (new.begins, new.path, new.document, new.parser) = (1, path, document, parser);
        world.set_anchor(page);
        // HTML §7.2.2.1 Accessing related windows: of a page that is in no other, every name is its own window.
        //
        // Residual: they are values that a page can replace. The diff that binds the Window interface makes them getters.
        let mut own = "var window = this, self = this, frames = this, parent = this, top = this,
            document = { write: write }, location = {}, name;"
            .to_owned();
        for (source, text) in sources {
            let place = source.strip_prefix("window.").unwrap_or(source);
            own += &format!("{place} = unknown({source:?}, {text:?});");
        }
        let code = compiler::compile(self.store, &own).expect("the page's own script is read");
        self.interpreter
            .enter(&mut world.mem, &mut world.stack, path, code);
    }

    /// Where the parser would stand behind this text, if the script on top of the stack wrote it. Only for a fork that nothing
    /// goes on with: scripts in the text do not run.
    pub fn place_behind(&mut self, world: &mut World, text: Value) -> Place {
        let parser = Self::parser(world);
        Parser::write(&mut world.mem, parser, text);
        loop {
            match self
                .html
                .parse(&mut world.mem, parser, &mut Work::new(1 << 20))
            {
                renderer_html::Rest::Input | renderer_html::Rest::Done => break,
                renderer_html::Rest::Script(_) => Self::script_ran(world),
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
        match self.html.parse(&mut world.mem, parser, work) {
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

    /// HTML §4.12.1.1 "prepare the script element", for a classic inline one, which runs at once.
    fn start(&mut self, world: &mut World, node: Ref<Node>) {
        let mem = &mut world.mem;
        let mut source: Vec<u16> = Vec::new();
        let mut child = mem.get(node).first();
        while !child.is_none() {
            if mem.get(child).is(NodeKind::Text) {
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
            Err(_) => {
                let page = world.anchor::<Page>();
                world.mem.edit(page).thrown += 1;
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
                let threw = matches!(rest, interpret::Rest::Thrown(_));
                world.mem.edit(page).thrown += u32::from(threw);
                // HTML §8.1.4.3 "clean up after running script": the jobs run before anything else does.
                let (mem, stack) = (&mut world.mem, &mut world.stack);
                if self.interpreter.enter_job(mem, stack, path) {
                    return None;
                }
                let page = world.mem.edit(page);
                if std::mem::take(&mut page.begins) == 0 {
                    Self::script_ran(world);
                }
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
                let Some(text) = written else {
                    // Residual: a number or an object is written as its text once ToString is a machine that a native calls.
                    machine::answer(&mut world.stack, Value::UNDEFINED);
                    return None;
                };
                let page = world.anchor::<Page>();
                world.mem.edit(page).written = text;
                let parser = Self::parser(world);
                self.asks_writes.then_some(Rest::Write { parser, text })
            }
            interpret::Rest::Host { value, .. } => {
                machine::answer(&mut world.stack, Value::UNDEFINED);
                Some(Rest::Fired(value))
            }
            rest => Some(Rest::Script(rest)),
        }
    }
}
