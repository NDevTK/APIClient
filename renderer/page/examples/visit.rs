//! Loads a saved document as a visit does, with its scripts inline, and says how each script ended. `visit <file> [name=text]...`
//! gives the sources their texts. A script that comes to what is not built ends there, and the page goes on with the next. No
//! request is answered with anything, and five seconds of the page's clock are enough.

use renderer_base::Work;
use renderer_heap::{Value, World};
use renderer_html::Parser;
use renderer_js::interpret::Rest as Script;
use renderer_js::text;
use renderer_page::{Answer, Pages, Rest};

fn main() {
    let mut given = std::env::args().skip(1);
    let file = given.next().expect("a file");
    let given: Vec<String> = given.collect();
    let sources = given.iter().filter_map(|given| given.split_once('='));
    let sources: Vec<(&str, &str)> = sources.collect();
    let markup = std::fs::read(&file).expect("a file that is read");
    let store = renderer_page::store();
    let mut pages = Pages::new(&store);
    pages.prints_errors = true;
    let heap = renderer_page::heap(1 << 31);
    let mut world = World::new(&heap);
    pages.open(&mut world, &sources);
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
            Rest::Quantum | Rest::Script(Script::Quantum) => None,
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
            Rest::Script(Script::Read { text, entry }) => {
                renderer_js::read(&store, &mut world, text, entry, u32::MAX >> 1).err()
            }
            Rest::Script(Script::Gap(what)) => Some(what),
            Rest::Script(Script::Fork { likely, .. }) => {
                let path = Pages::path(&world);
                world.mem.edit(path).answer(likely.unwrap_or(true));
                None
            }
            Rest::Script(rest) => panic!("a page without questions rests at {rest:?}"),
            Rest::Write { .. } | Rest::Fired(_) => None,
            Rest::Ask(asked) => {
                let address = text::whole(&store, &world.mem, asked.address);
                println!("Asks {:?} {address}", asked.purpose);
                pages.answer(&mut world, asked.id, Answer::Failed);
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
            Rest::Input => panic!("the document was given whole"),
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
