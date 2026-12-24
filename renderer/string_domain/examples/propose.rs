//! Reads patterns, `<pattern>\t<flags>` a line with each unit of the pattern as four hexadecimal digits, and proposes a text
//! for each of the two answers, which the matcher then has to give: writes both, the work and the time, and at the end what
//! stayed without an answer.

use renderer_base::{Text, Work};
use renderer_regexp::{Compiler, Match, Outcome, Step};
use renderer_string_domain::{Alphabet, Answer, Search, Test};
use std::io::BufRead;
use std::sync::Arc;
use std::time::Instant;

/// Work a search is given here before it is counted as one without an answer.
const MOST: u32 = 1 << 22;

fn main() -> std::io::Result<()> {
    let mut count = [0_u32; 4];
    for line in std::io::stdin().lock().lines() {
        let line = line?;
        let (digits, flags) = line
            .split_once('\t')
            .expect("a pattern, a tab and its flags");
        let units =
            (0..digits.len() / 4).map(|i| u16::from_str_radix(&digits[i * 4..i * 4 + 4], 16));
        let pattern = Text::from_units(
            &units
                .collect::<Result<Vec<_>, _>>()
                .expect("hexadecimal digits"),
        );
        let mut compiler = Compiler::new(pattern.clone(), flags.into());
        let program = match compiler.step(&mut Work::new(1 << 30)) {
            Step::Done(program) => Arc::new(program),
            step => panic!("{pattern}: {step:?}"),
        };
        for yes in [true, false] {
            let mut search = Search::new(Alphabet::any(), [(Test::Pattern(program.clone()), yes)]);
            let (mut work, begun) = (Work::new(MOST), Instant::now());
            let answer = search.step(&mut work);
            let kind = match &answer {
                _ if search.held() == 0 => 3,
                Answer::Text(_) => 0,
                Answer::None | Answer::Unproven => 1,
                Answer::More => 2,
            };
            count[kind] += 1;
            if let (0, Answer::Text(text)) = (kind, &answer) {
                let found = Match::new(Vec::new(), 0).step(&program, text, &mut Work::new(1 << 30));
                assert_eq!(found == Outcome::Found, yes, "/{pattern}/{flags} on {text}");
            }
            let text = if let Answer::Text(text) = &answer {
                format!("{:?}", text.to_string())
            } else {
                format!("{answer:?}")
            };
            let time = begun.elapsed().as_micros();
            println!(
                "{yes:5} {:8} work {time:7} us  /{pattern}/{flags}  {text}",
                work.charged()
            );
        }
    }
    println!(
        "{count:?}: with a text, proven to have none, not known after {MOST} work, with a back reference"
    );
    Ok(())
}
