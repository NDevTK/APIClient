//! Loads a saved document as a visit does and says how each script ended. `visit <file> [name=text]... [@<list>]` gives the
//! sources their texts, and a list says which file holds the script of an address: a line for each, with a tab between the two.
//! A script that comes to what is not built ends there, and the page goes on with the next. Any other request fails, and five
//! seconds of the page's clock are enough.

#[path = "../../layout/tests/common/ahem.rs"]
mod ahem;

use renderer_base::Work;
use renderer_heap::{Value, World};
use renderer_html::Parser;
use renderer_js::interpret::Rest as Script;
use renderer_page::{Answer, Pages, Reply, Rest, Visit};

fn main() {
    let mut given = std::env::args().skip(1);
    let file = given.next().expect("a file");
    let given: Vec<String> = given.collect();
    let lists = given.iter().filter_map(|given| given.strip_prefix('@'));
    let lists: Vec<String> = lists
        .map(|list| std::fs::read_to_string(list).expect("a list that is read"))
        .collect();
    let files = lists.iter().flat_map(|list| list.lines());
    let files: Vec<(&str, &str)> = files.filter_map(|line| line.split_once('\t')).collect();
    let given: Vec<&String> = given
        .iter()
        .filter(|given| !given.starts_with('@'))
        .collect();
    let sources = given.iter().filter_map(|given| given.split_once('='));
    let sources: Vec<(&str, &str)> = sources.collect();
    let markup = std::fs::read(&file).expect("a file that is read");
    let store = renderer_page::asked_store();
    let mut pages = Pages::new(&store);
    pages.measures_with(Box::new(ahem::Ahem::read()));
    pages.prints_errors = true;
    let heap = renderer_page::heap(1 << 31);
    let mut world = World::new(&heap);
    pages.open(&mut world, &Visit::of(&sources));
    let parser = Pages::parser(&world);
    let markup = store.name(&String::from_utf8_lossy(&markup));
    Parser::feed(&mut world.mem, parser, Value::name(markup.0));
    Parser::close(&mut world.mem, parser);
    let (mut done, mut waited) = (0, 0.0);
    loop {
        let mut work = Work::new(1 << 20);
        let rest = pages.run(&mut world, &mut work);
        done += work.charged();
        let gap = match rest {
            Rest::Frame
            | Rest::Between
            | Rest::Quantum
            | Rest::Turn(_)
            | Rest::Script(Script::Quantum) => None,
            Rest::Full | Rest::Script(Script::Full) => {
                world.collect();
                assert!(heap.has_room(), "the page takes 2 GB");
                None
            }
            Rest::Script(Script::Missing(code)) => {
                renderer_js::make(&store, code, u32::MAX >> 1).err()
            }
            Rest::Script(Script::Pattern(id)) => {
                renderer_js::pattern::make(&store, id, u32::MAX >> 1);
                None
            }
            Rest::Script(Script::Read { text, entry, .. }) => {
                renderer_js::read(&store, &mut world, text, entry, u32::MAX >> 1).err()
            }
            Rest::Script(Script::Gap(what)) => Some(what),
            Rest::Script(Script::Fork { likely, .. }) => {
                let path = Pages::path(&world);
                world.mem.edit(path).answer(likely.unwrap_or(true));
                None
            }
            Rest::Script(rest) => panic!("a page without questions rests at {rest:?}"),
            Rest::Write { .. }
            | Rest::Goes { .. }
            | Rest::Leaves(_)
            | Rest::Fired(_)
            | Rest::Acts(_)
            | Rest::Whose(_)
            | Rest::Gave => None,
            Rest::Ask(asked) => {
                let address = pages.sent(&world, asked).address;
                let answer = match files.iter().find(|file| file.0 == address) {
                    Some((_, file)) => Answer::Reply(Reply {
                        url: address,
                        status: 200,
                        headers: vec![("content-type".to_owned(), "text/javascript".to_owned())],
                        body: std::fs::read(file).expect("a file that is read").into(),
                        ..Reply::default()
                    }),
                    None => {
                        println!("Nobody has {:?} {address}", asked.purpose);
                        Answer::Failed
                    }
                };
                pages.answer(&mut world, asked.id, asked.id, answer);
                None
            }
            // A page that waits for nothing but time after its load event goes on without end.
            Rest::Waits { requests: 0, time } => {
                waited += time.unwrap_or(0.0);
                if waited > 5000.0 {
                    break;
                }
                None
            }
            Rest::Waits { .. } => None,
            Rest::Missed(what) => {
                println!("Missed {what}");
                None
            }
            Rest::Left => {
                panic!("the document was given whole, and nobody asked the page to go")
            }
            Rest::Done => break,
        };
        for line in pages.interpreter.printed.drain(..) {
            println!("{line}");
        }
        if let Some(gap) = gap {
            println!("Gap {gap}");
            pages.abandon(&mut world);
        }
    }
    for line in pages.interpreter.printed.drain(..) {
        println!("{line}");
    }
    println!("Done after {done} units of work, {} MB", world.held() >> 20);
}
