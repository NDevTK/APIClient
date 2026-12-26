//! From a text to code, as one machine that rests at the quantum: the text is looked up in the store by its content,
//! read and planned if it is not there, and then one function's code is made. The others' are made when they are called.
//!
//! What a step is charged keeps the thread's quantum only. The path that evaluates a text is charged `cost` for all of
//! it, whether or not another path had it read before, so its clock is a function of the path alone.

use crate::around;
use crate::emit::State;
use crate::lexer::{SyntaxError, Unit};
use crate::parser::Parser;
use crate::plan::Planner;
use renderer_base::{Text, Work};
use renderer_content::source::{self, Digest, Entry};
use renderer_content::store::Store;
use renderer_content::tree::Tree;
use std::sync::Arc;

/// What a step of the compiler came to.
#[derive(Debug)]
pub enum Step {
    /// The work given is used up; step again.
    More,
    /// The code of this number stands in the store.
    Done(u32),
    /// An early error, which the page sees.
    Wrong(SyntaxError),
    /// The text needs what is not built.
    Gap(Gap),
}

/// A part of the language the compiler does not build yet, and where the text needs it.
#[derive(Debug, Clone, Copy)]
pub struct Gap {
    pub at: u32,
    pub what: &'static str,
}

enum Reading {
    Bytes(Box<Parser<u8>>),
    Units(Box<Parser<u16>>),
}

enum Stage {
    Digest(Digest),
    /// Compares the text with the last of the sources that may be it, from the unit `at` on.
    Compare {
        digest: u64,
        sources: Vec<u32>,
        at: usize,
    },
    Read {
        digest: u64,
        reading: Reading,
    },
    Plan {
        digest: u64,
        tree: Box<Tree>,
        planner: Planner,
    },
    /// Makes the code of this number.
    Emit {
        code: u32,
        state: Box<State>,
    },
}

pub struct Compiler {
    /// Missing once the text is a source of the store.
    text: Option<(Arc<Text>, Entry)>,
    stage: Stage,
}

/// How many units of a text a path evaluates for a unit of work. Reading one took 0.11 to 0.2 microseconds on the scripts of react.dev
/// (`syntax sources`, 2026-12-26), where a unit of work takes half of one, and the paths that evaluate a text read it once for all.
const UNITS_PER_WORK: u64 = 4;

/// What a path is charged when it evaluates a text of `length` units.
pub fn cost(length: usize) -> u64 {
    1 + length as u64 / UNITS_PER_WORK
}

impl Compiler {
    /// Makes the code of a text's top level.
    pub fn text(text: Arc<Text>, entry: Entry) -> Compiler {
        Compiler {
            text: Some((text, entry)),
            stage: Stage::Digest(Digest::default()),
        }
    }

    /// Makes the code of a function whose text was read.
    pub fn function(store: &Store, code: u32) -> Compiler {
        let (_, function) = store.source_of(code);
        let state = Box::new(State::new(function));
        Compiler {
            text: None,
            stage: Stage::Emit { code, state },
        }
    }

    /// Goes on until the code stands in the store, the text is refused or the work is done.
    pub fn step(&mut self, store: &Store, work: &mut Work) -> Step {
        while !work.is_done() {
            match self.go_on(store, work) {
                Ok(None) => {}
                Ok(Some(step)) => return step,
                Err(error) => return Step::Wrong(error),
            }
        }
        Step::More
    }

    fn go_on(&mut self, store: &Store, work: &mut Work) -> Result<Option<Step>, SyntaxError> {
        let text = || self.text.as_ref().expect("a text that is read");
        let next = match &mut self.stage {
            Stage::Digest(digest) => {
                if !digest.step(&text().0, work) {
                    return Ok(None);
                }
                let digest = digest.value();
                Stage::Compare {
                    digest,
                    sources: store.sources_of(digest),
                    at: 0,
                }
            }
            Stage::Compare {
                digest,
                sources,
                at,
            } => {
                let (text, entry) = text();
                if let Some(&candidate) = sources.last() {
                    let known = store.source(candidate);
                    let same = if known.entry == *entry {
                        source::compare(&known.text, text, at, work)
                    } else {
                        Some(false)
                    };
                    match same {
                        None => {}
                        Some(false) => {
                            sources.pop();
                            *at = 0;
                        }
                        Some(true) => self.top_level(store, candidate),
                    }
                    return Ok(None);
                }
                let (text, entry) = (text.clone(), entry.clone());
                let reading = match &*text {
                    Text::Latin1(_) => Reading::Bytes(Box::new(Parser::new(text, entry))),
                    Text::Units(_) => Reading::Units(Box::new(Parser::new(text, entry))),
                };
                let digest = *digest;
                Stage::Read { digest, reading }
            }
            Stage::Read { digest, reading } => {
                let tree = match reading {
                    Reading::Bytes(parser) => read(parser, store, work)?,
                    Reading::Units(parser) => read(parser, store, work)?,
                };
                let Some(tree) = tree else {
                    return Ok(None);
                };
                Stage::Plan {
                    digest: *digest,
                    tree: Box::new(tree),
                    planner: Planner::default(),
                }
            }
            Stage::Plan {
                digest,
                tree,
                planner,
            } => {
                if planner.is_new() {
                    around::declare(store, &text().1, tree)?;
                }
                match planner.step(tree, work) {
                    Ok(None) => {}
                    Ok(Some(plan)) => {
                        let (text, entry) = text().clone();
                        let tree = std::mem::take(&mut **tree);
                        let source = store.put_source(*digest, text, entry, tree, plan);
                        self.top_level(store, source);
                    }
                    Err((at, what)) => return Ok(Some(Step::Gap(Gap { at, what }))),
                }
                return Ok(None);
            }
            Stage::Emit { code, state } => {
                let code = *code;
                if store.made(code).is_none() {
                    let (source, _) = store.source_of(code);
                    match state.step(store, source, work) {
                        Ok(None) => return Ok(None),
                        Ok(Some(made)) => store.put_code(code, made),
                        Err(what) => {
                            let at = state.place();
                            return Ok(Some(Step::Gap(Gap { at, what })));
                        }
                    }
                }
                return Ok(Some(Step::Done(code)));
            }
        };
        self.stage = next;
        Ok(None)
    }

    /// Goes on with the code of a source's top level.
    fn top_level(&mut self, store: &Store, source: u32) {
        *self = Compiler::function(store, store.source(source).first_code);
    }
}

fn read<U: Unit>(
    parser: &mut Parser<U>,
    store: &Store,
    work: &mut Work,
) -> Result<Option<Tree>, SyntaxError> {
    let done = parser.step(store, work)?;
    Ok(done.then(|| parser.take_tree()))
}

/// Whether the text is one of the language, in one go. The store keeps nothing of it but its names.
pub fn is_program(store: &Store, text: Arc<Text>, entry: Entry) -> bool {
    fn reads<U: Unit>(mut parser: Parser<U>, store: &Store) -> bool {
        loop {
            match parser.step(store, &mut Work::new(u32::MAX)) {
                Ok(false) => {}
                read => return read.is_ok(),
            }
        }
    }
    match &*text {
        Text::Latin1(_) => reads(Parser::<u8>::new(text, entry), store),
        Text::Units(_) => reads(Parser::<u16>::new(text, entry), store),
    }
}

/// Makes the code of a script's top level without a rest and returns its number.
pub fn compile(store: &Store, source: &str) -> Result<u32, SyntaxError> {
    let mut compiler = Compiler::text(Arc::new(Text::from(source)), Entry::Script);
    loop {
        match compiler.step(store, &mut Work::new(u32::MAX)) {
            Step::More => {}
            Step::Done(code) => return Ok(code),
            Step::Wrong(error) => return Err(error),
            Step::Gap(gap) => return Err(SyntaxError::new(gap.at as usize, gap.what)),
        }
    }
}
