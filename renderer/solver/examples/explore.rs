//! Explores a saved document as the solver does and says how its paths ended: `explore <file> [name=text]... [@<list>] [<work>]`,
//! with the sources and the list of `visit`, and as much work in millions of units, in turns as long as the product's. What the list does not name fails, and what is only a forced path's does not leave.

#[path = "../../layout/tests/common/ahem.rs"]
mod ahem;

use renderer_page::Visit;
use renderer_solver::record::Runs;
use renderer_solver::{Answer, Came, Explorer, Reply, Waits};
use std::collections::{BTreeMap, HashMap};

/// How much work the product gives each turn: `QUANTUM` of renderer_process.
const QUANTUM: u32 = 1000;

/// A text of a record, with what stands for each part that no example is known of.
fn whole(runs: &Runs) -> String {
    let runs = runs.iter();
    let texts = runs.map(|run| run.text.as_deref().unwrap_or("{unknown}"));
    texts.collect()
}

/// It ends as the product does where memory ends.
#[global_allocator]
static MEMORY: renderer_heap::Counting = renderer_heap::Counting;

fn main() {
    let mut given = std::env::args().skip(1);
    let file = given.next().expect("a file");
    let (mut sources, mut files, mut most) = (Vec::new(), HashMap::new(), u64::MAX);
    for given in given {
        if let Some(list) = given.strip_prefix('@') {
            let list = std::fs::read_to_string(list).expect("a list that is read");
            let pairs = list.lines().filter_map(|line| line.split_once('\t'));
            files.extend(pairs.map(|(address, file)| (address.to_owned(), file.to_owned())));
        } else if let Some((name, text)) = given.split_once('=') {
            sources.push((name.to_owned(), text.to_owned()));
        } else {
            most = given.parse::<u64>().expect("a number") * 1_000_000;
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
    let (mut taken, mut done, mut count) = (0, 0, 0);
    while done < most {
        taken += 1;
        let waits = explorer.turn(QUANTUM);
        done += explorer.spent();
        let asks = explorer.asks();
        let is_idle = asks.is_empty()
            && matches!(
                waits,
                Waits::Nothing | Waits::Answers | Waits::Time(_) | Waits::Again(4..)
            );
        if waits == Waits::Full {
            println!("its paths take all memory at {done}");
            break;
        }
        for ask in asks {
            let body = files
                .get(&ask.sent.address)
                .map(|file| std::fs::read(file).expect("a file that is read"));
            let answer = body.map_or(Answer::Failed, |body| {
                let is_sheet = ask
                    .sent
                    .address
                    .split('?')
                    .next()
                    .is_some_and(|of| of.ends_with(".css"));
                let kind = if is_sheet {
                    "text/css"
                } else {
                    "text/javascript"
                };
                let kind = ("content-type".to_owned(), kind.to_owned());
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
        for record in explorer.records.drain(..) {
            count += 1;
            let needs = record.needs.len();
            let (method, address) = (whole(&record.method), whole(&record.address));
            println!("record at {done}: {method} {address}, {needs} needs");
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
    let [[arms, served], [acts, tried]] = explorer.arms();
    println!("{arms} arms, {served} served; {acts} acts, {tried} done");
    println!("{} functions called", explorer.called);
    println!("{count} records, {done} work");
}
