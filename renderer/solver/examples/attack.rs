//! Seeks attacks on a saved page: `attack <file> <address>` says each finding with its steps, and what was not sought. No request is
//! answered.

#[path = "../../layout/tests/common/ahem.rs"]
mod ahem;

use renderer_solver::{Came, Explorer, Visit, Waits};

fn main() {
    let mut given = std::env::args().skip(1);
    let (Some(file), Some(address)) = (given.next(), given.next()) else {
        panic!("a file and an address");
    };
    let markup = std::fs::read(&file).expect("a file that is read");
    let store = renderer_page::store();
    let visit = [("location.href", &address[..])];
    let markup = String::from_utf8_lossy(&markup);
    let mut explorer = Explorer::new(&store, &markup, &Visit::of(&visit));
    explorer.measures_with(Box::new(ahem::Ahem::read()));
    for _ in 0..10_000 {
        let waits = explorer.turn(10_000);
        for ask in explorer.asks() {
            explorer.came(ask.number, Came::Unsent);
        }
        if matches!(waits, Waits::Nothing | Waits::Again(4..)) {
            break;
        }
    }
    for finding in &explorer.findings {
        println!("found {:?} {:?}", finding.sink, finding.steps);
    }
    let gaps = explorer.ended.iter().filter_map(|end| end.gap);
    let gaps: std::collections::BTreeSet<&str> = gaps.collect();
    for gap in gaps {
        println!("gap {gap}");
    }
    for what in explorer.unsought() {
        println!("not sought: {what}");
    }
    for (what, is_visits) in explorer.threw {
        println!("threw {what}, on the visit: {is_visits}");
    }
}
