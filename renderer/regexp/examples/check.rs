//! Answers questions about patterns, one a line, a line each; ../tests/chrome.mjs compares the answers with Chrome's.
//!
//! `<pattern>\t<flags>` asks what is wrong with the pattern: the message of its error, or nothing. `<pattern>\t<flags>\t<text>\t<at>`
//! asks for the match from there on: the bounds of the whole match and of each group, `-` for a group without, or `none`.
//! A pattern, a text and a message are written as their units, each as four hexadecimal digits. Every question is answered in
//! one go and, but for a long search, again with a rest after every unit of work, each step by a copy of what the last one
//! left; both must be the same.

use renderer_base::{Text, Work};
use renderer_regexp::{Compiler, Match, Outcome, Program, Step};
use std::fmt::Write as _;
use std::io::{BufRead, Write};

fn compile(pattern: &Text, flags: &Text, quantum: u32) -> (Step, u64) {
    let mut compiler = Compiler::new(pattern.clone(), flags.clone());
    let mut charged = 0;
    loop {
        let mut work = Work::new(quantum);
        let step = compiler.step(&mut work);
        charged += work.charged();
        if step != Step::More {
            return (step, charged);
        }
    }
}

/// `None` where the search is longer than `most`: a pattern can take a time without end, in Chrome too.
fn search(
    program: &Program,
    text: &Text,
    at: u32,
    quantum: u32,
    most: u64,
) -> Option<(String, u64)> {
    let mut search = Match::new(Vec::new(), at);
    let mut charged = 0;
    loop {
        let mut work = Work::new(quantum);
        let mut next = search.clone();
        let outcome = next.step(program, text, &mut work);
        search = next;
        charged += work.charged();
        match outcome {
            Outcome::More if charged > most => return None,
            Outcome::More => {}
            Outcome::None => return Some(("none".into(), charged)),
            Outcome::Found => break,
        }
    }
    let mut answer = String::new();
    for group in 0..=program.groups {
        match search.group(group) {
            Some((begin, end)) => write!(answer, "{begin},{end} "),
            None => write!(answer, "- "),
        }
        .expect("a string is written to");
    }
    Some((answer.trim_end().into(), charged))
}

fn text(digits: &str) -> Text {
    let units = (0..digits.len() / 4).map(|i| u16::from_str_radix(&digits[i * 4..i * 4 + 4], 16));
    Text::from_units(
        &units
            .collect::<Result<Vec<_>, _>>()
            .expect("four hexadecimal digits a unit"),
    )
}

fn main() -> std::io::Result<()> {
    let mut out = std::io::BufWriter::new(std::io::stdout().lock());
    for line in std::io::stdin().lock().lines() {
        let line = line?;
        let fields: Vec<&str> = line.split('\t').collect();
        let (pattern, flags) = (text(fields[0]), Text::from(fields[1]));
        let whole = compile(&pattern, &flags, 1 << 30);
        assert!(
            whole == compile(&pattern, &flags, 1),
            "{line}: a rest changes the program or its charge"
        );
        match (whole.0, &fields[2..]) {
            (Step::Wrong(error), _) => {
                for unit in error.message(&pattern, &flags).units() {
                    write!(out, "{unit:04x}")?;
                }
            }
            (Step::Done(program), [searched, at]) => {
                let (searched, at) = (text(searched), at.parse().expect("a number"));
                let answer = search(&program, &searched, at, 1 << 16, 1 << 23);
                if let Some(answer) = answer.as_ref().filter(|answer| answer.1 < 1 << 12) {
                    let rested = search(&program, &searched, at, 1, u64::MAX);
                    assert!(
                        rested.as_ref() == Some(answer),
                        "{line}: a rest changes the match or its charge"
                    );
                }
                write!(out, "{}", answer.map_or("long".into(), |answer| answer.0))?;
            }
            _ => {}
        }
        writeln!(out)?;
    }
    Ok(())
}
