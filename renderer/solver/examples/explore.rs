//! Explores a saved document as the solver does and says how its paths ended: `explore <file> [name=text]... [@<list>] [<turns>]`,
//! with the sources and the list of `visit`. What the list does not name fails, and what is only a forced path's does not leave.

#[path = "../../layout/tests/common/ahem.rs"]
mod ahem;

use renderer_page::Visit;
use renderer_solver::{Answer, Came, Explorer, Reply, Waits};
use std::collections::{BTreeMap, HashMap};

fn main() {
    let mut given = std::env::args().skip(1);
    let file = given.next().expect("a file");
    let (mut sources, mut files, mut turns) = (Vec::new(), HashMap::new(), u32::MAX);
    for given in given {
        if let Some(list) = given.strip_prefix('@') {
            let list = std::fs::read_to_string(list).expect("a list that is read");
            let pairs = list.lines().filter_map(|line| line.split_once('\t'));
            files.extend(pairs.map(|(address, file)| (address.to_owned(), file.to_owned())));
        } else if let Some((name, text)) = given.split_once('=') {
            sources.push((name.to_owned(), text.to_owned()));
        } else {
            turns = given.parse().expect("a number of turns");
        }
    }
    let sources: Vec<(&str, &str)> = sources
        .iter()
        .map(|(name, text)| (&name[..], &text[..]))
        .collect();
    let markup = std::fs::read(&file).expect("a file that is read");
    let store = renderer_page::store();
    let mut explorer = Explorer::new(
        &store,
        &String::from_utf8_lossy(&markup),
        &Visit::of(&sources),
    );
    explorer.measures_with(Box::new(ahem::Ahem::read()));
    let mut taken = 0;
    while taken < turns {
        taken += 1;
        let waits = explorer.turn(1 << 20);
        let asks = explorer.asks();
        let is_idle =
            asks.is_empty() && matches!(waits, Waits::Nothing | Waits::Answers | Waits::Again(4..));
        for ask in asks {
            let body = files
                .get(&ask.sent.address)
                .map(|file| std::fs::read(file).expect("a file that is read"));
            let answer = body.map_or(Answer::Failed, |body| {
                let kind = ("content-type".to_owned(), "text/javascript".to_owned());
                Answer::Reply(Reply {
                    status: 200,
                    body,
                    url: ask.sent.address.clone(),
                    headers: vec![kind],
                    ..Reply::default()
                })
            });
            let is_sent =
                !ask.marks.forced && !ask.marks.pinned || files.contains_key(&ask.sent.address);
            explorer.came(
                ask.number,
                if is_sent {
                    Came::Answer { answer, took: 5.0 }
                } else {
                    Came::Unsent
                },
            );
        }
        for (threw, is_visits) in explorer.threw.drain(..) {
            println!("threw {threw}, on the visit: {is_visits}");
        }
        if is_idle {
            break;
        }
    }
    let mut gaps = BTreeMap::new();
    for end in &explorer.ended {
        if end.thrown > 0 || end.gap.is_some() {
            println!(
                "{} threw, gap {:?}, {} answers given, with {:?}",
                end.thrown, end.gap, end.given, end.held
            );
        }
        *gaps.entry(end.gap.unwrap_or("none")).or_insert(0) += 1;
    }
    println!(
        "{taken} turns, {} paths ended, {:?}",
        explorer.ended.len(),
        explorer.counts
    );
    for (gap, count) in gaps {
        println!("{count} with the gap {gap}");
    }
    for (words, is_visits) in explorer.assumed() {
        println!("assumed: {words}, on the visit: {is_visits}");
    }
    println!("{} records", explorer.records.len());
}
