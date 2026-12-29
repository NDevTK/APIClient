//! From a pattern and its flags to its program.

use crate::Program;
use crate::emit::Emitter;
use crate::error::SyntaxError;
use crate::syntax::{Parser, Read};
use renderer_base::{Text, Work};
use std::task::Poll;

/// What a step came to.
#[derive(Debug, PartialEq, Eq)]
pub enum Step {
    /// The work given is used up; step again.
    More,
    Done(Program),
    Wrong(SyntaxError),
}

/// A pattern and its flags that are read for no more than whether they are a pattern: ECMAScript §13.2.7.1 Static Semantics: Early Errors.
#[derive(Debug)]
pub struct Checker(Parser);

impl Checker {
    pub fn new(pattern: Text, flags: Text) -> Checker {
        Checker(Parser::new(pattern, flags))
    }

    /// Goes on until the work is used up or the answer stands.
    pub fn step(&mut self, work: &mut Work) -> Poll<Result<(), SyntaxError>> {
        match self.0.step(work) {
            Read::More => Poll::Pending,
            Read::Done(_) => Poll::Ready(Ok(())),
            Read::Wrong(error) => Poll::Ready(Err(error)),
        }
    }
}

/// A pattern that is being compiled.
#[derive(Debug)]
pub struct Compiler {
    phase: Phase,
    group: Option<u32>,
}

#[derive(Debug)]
enum Phase {
    Read(Box<Parser>),
    Write(Box<Emitter>),
}

impl Compiler {
    pub fn new(pattern: Text, flags: Text) -> Compiler {
        Compiler::taking(pattern, flags, None)
    }

    /// Of a pattern whose match has this capturing group, where one is given: of the alternatives around the group only its own
    /// stand, and what repeats it runs at least once. It matches where the pattern does with the group, and maybe where the
    /// pattern goes another way first.
    pub fn taking(pattern: Text, flags: Text, group: Option<u32>) -> Compiler {
        let parser = Parser::new(pattern, flags);
        Compiler {
            phase: Phase::Read(parser.into()),
            group,
        }
    }

    /// Goes on until the work is used up or the program stands. Nothing is left to step after an error or a program.
    pub fn step(&mut self, work: &mut Work) -> Step {
        if let Phase::Read(parser) = &mut self.phase {
            match parser.step(work) {
                Read::More => return Step::More,
                Read::Wrong(error) => return Step::Wrong(error),
                Read::Done(syntax) => {
                    self.phase = Phase::Write(Emitter::new(syntax, self.group).into());
                }
            }
        }
        let Phase::Write(emitter) = &mut self.phase else {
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
