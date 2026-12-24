//! From a pattern and its flags to its program.

use crate::Program;
use crate::emit::Emitter;
use crate::error::SyntaxError;
use crate::syntax::{Parser, Read};
use renderer_base::{Text, Work};

/// What a step came to.
#[derive(Debug, PartialEq, Eq)]
pub enum Step {
    /// The work given is used up; step again.
    More,
    Done(Program),
    Wrong(SyntaxError),
}

/// A pattern that is being compiled.
#[derive(Debug)]
pub struct Compiler(Phase);

#[derive(Debug)]
enum Phase {
    Read(Box<Parser>),
    Write(Box<Emitter>),
}

impl Compiler {
    pub fn new(pattern: Text, flags: Text) -> Compiler {
        Compiler(Phase::Read(Parser::new(pattern, flags).into()))
    }

    /// Goes on until the work is used up or the program stands. Nothing is left to step after an error or a program.
    pub fn step(&mut self, work: &mut Work) -> Step {
        if let Phase::Read(parser) = &mut self.0 {
            match parser.step(work) {
                Read::More => return Step::More,
                Read::Wrong(error) => return Step::Wrong(error),
                Read::Done(syntax) => self.0 = Phase::Write(Emitter::new(syntax).into()),
            }
        }
        let Phase::Write(emitter) = &mut self.0 else {
            unreachable!("a pattern that is read is written next")
        };
        while !work.is_done() {
            if let Some(program) = emitter.step(work) {
                return Step::Done(program);
            }
        }
        Step::More
    }
}
