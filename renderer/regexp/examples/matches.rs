//! `matches <text> <pattern> <flags>`: finds every match of the pattern in the file's text, over and over for a fifth of a second,
//! and writes how many there are, and the processor time in milliseconds and the work that finding them all once took. ../bench/compare.mjs runs it beside the C engine.

use renderer_base::{Text, Work};
use renderer_regexp::{Compiler, Match, Outcome, Step};

/// The processor time of this process, in milliseconds.
fn processor() -> f64 {
    let stat = std::fs::read_to_string("/proc/self/schedstat")
        .expect("Linux states the time a process ran");
    let run = stat.split(' ').next().and_then(|n| n.parse::<f64>().ok());
    run.expect("nanoseconds") / 1e6
}

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [file, pattern, flags] = &arguments[..] else {
        panic!("matches <text> <pattern> <flags>")
    };
    let text = Text::from(std::fs::read_to_string(file).expect("the text").as_str());
    let mut compiler = Compiler::new(pattern.as_str().into(), flags.as_str().into());
    let program = match compiler.step(&mut Work::new(1 << 30)) {
        Step::Done(program) => program,
        step => panic!("{step:?}"),
    };
    let (begun, mut found, mut charged) = (processor(), 0, 0);
    let mut times = 0_u32;
    // Linux counts a process's time at its ticks, a few milliseconds apart.
    while processor() - begun < 200.0 {
        times += 1;
        let mut at = 0;
        while at as usize <= text.len() {
            let mut search = Match::new(Vec::new(), at);
            let outcome = loop {
                let mut work = Work::new(1 << 16);
                let outcome = search.step(&program, &text, &mut work);
                charged += work.charged();
                if outcome != Outcome::More {
                    break outcome;
                }
            };
            if outcome == Outcome::None {
                break;
            }
            found += 1;
            let (begin, end) = search.group(0).expect("a match has bounds");
            at = end + u32::from(begin == end);
        }
    }
    let once = (processor() - begun) / f64::from(times);
    println!("{} {once} {}", found / times, charged / u64::from(times));
}
