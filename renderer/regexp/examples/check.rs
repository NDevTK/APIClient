//! Reads lines of a pattern and its flags, `<pattern>\t<flags>`, each unit of the pattern as four hexadecimal digits, and
//! writes a line for each: the message of its error, its units written the same, or an empty line for a pattern that is one.
//! Every pattern is read in one go and with a rest after every unit of work, which must not differ. ../tests/chrome.mjs
//! compares the lines with Chrome's.

use renderer_base::{Text, Work};
use renderer_regexp::{Compiler, Step};
use std::io::{BufRead, Write};

fn read(pattern: &Text, flags: &Text, quantum: u32) -> (Step, u64) {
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

fn main() -> std::io::Result<()> {
    let mut out = std::io::BufWriter::new(std::io::stdout().lock());
    for line in std::io::stdin().lock().lines() {
        let line = line?;
        let (digits, flags) = line
            .split_once('\t')
            .expect("a pattern, a tab and its flags");
        let units: Vec<u16> = (0..digits.len() / 4)
            .map(|i| {
                u16::from_str_radix(&digits[i * 4..i * 4 + 4], 16).expect("four hexadecimal digits")
            })
            .collect();
        let (pattern, flags) = (Text::from_units(&units), Text::from(flags));
        let whole = read(&pattern, &flags, 1 << 30);
        assert_eq!(
            whole,
            read(&pattern, &flags, 1),
            "{line}: a rest changes the answer"
        );
        if let Step::Wrong(error) = whole.0 {
            for unit in error.message(&pattern, &flags).units() {
                write!(out, "{unit:04x}")?;
            }
        }
        writeln!(out)?;
    }
    Ok(())
}
