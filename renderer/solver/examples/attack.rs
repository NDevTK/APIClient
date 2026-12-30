//! Seeks attacks on a saved page: `attack <file> <address> [<work>]` says each finding as it comes, with its steps, and what was not
//! sought after as much work, in millions of units and in turns as long as the product's. No request is answered. With a finding stands how much
//! of the work until then was the string domain's, and how many paths had ended.

#[path = "../../layout/tests/common/ahem.rs"]
mod ahem;

use renderer_solver::{Answer, Came, Destination, Explorer, Visit, Waits};

/// How much work the product gives each turn: `QUANTUM` of renderer_process.
const QUANTUM: u32 = 1000;

fn main() {
    let mut given = std::env::args().skip(1);
    let (Some(file), Some(address)) = (given.next(), given.next()) else {
        panic!("a file and an address");
    };
    let most = given.next().map_or(20, |of| of.parse().expect("a number"));
    let most: u64 = most * 1_000_000;
    let markup = std::fs::read(&file).expect("a file that is read");
    let store = renderer_page::store();
    let visit = [("location.href", &address[..])];
    let markup = String::from_utf8_lossy(&markup);
    let mut explorer = Explorer::new(&store, &markup, &Visit::of(&visit));
    explorer.measures_with(Box::new(ahem::Ahem::read()));
    let mut done = 0;
    while done < most {
        let waits = explorer.turn(QUANTUM);
        done += explorer.spent();
        for finding in explorer.findings.drain(..) {
            let (searches, runs) = (explorer.sought.0, explorer.ended.len());
            println!(
                "found at {done}, {searches} of it in searches, behind {runs} paths: {:?} {:?}",
                finding.sink, finding.steps
            );
        }
        for ask in explorer.asks() {
            // The scripts of a page wait for its style sheets.
            let came = match ask.sent.destination {
                Destination::Style => Came::Answer {
                    answer: Answer::Failed,
                    took: 0.0,
                },
                _ => Came::Unsent,
            };
            explorer.came(ask.number, came);
        }
        if matches!(waits, Waits::Nothing | Waits::Again(4..)) {
            break;
        }
    }
    let gaps = explorer.ended.iter().filter_map(|end| end.gap);
    let gaps: std::collections::BTreeSet<&str> = gaps.collect();
    for gap in gaps {
        println!("gap {gap}");
    }
    for of in &explorer.attacked {
        let body = of.sent.body.as_deref().map(String::from_utf8_lossy);
        println!(
            "sent: {} {} {body:?} {:?}",
            of.sent.method, of.sent.address, of.steps
        );
    }
    for (what, on) in explorer.unsought() {
        println!("not sought: {what} ({on})");
    }
    for (what, is_visits) in explorer.threw {
        println!("threw {what}, on the visit: {is_visits}");
    }
}
